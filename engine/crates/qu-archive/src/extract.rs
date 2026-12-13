//! Unpacking an archive into a folder, with every safety check in one place.

use crate::read::{Archive, Entry, EntryKind, Mode};
use crate::safe::{bomb_error, dup_key, safe_rel, slip_error};
use crate::{thousands, Res};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct ExtractOpts {
    pub overwrite: bool,
    pub dry_run: bool,
    pub preserve_times: bool,
    pub preserve_perms: bool,
    pub allow_symlinks: bool,
    /// Packed-to-unpacked ratio limit per member; `0` switches the check off.
    pub max_ratio: f64,
}

impl Default for ExtractOpts {
    fn default() -> Self {
        ExtractOpts {
            overwrite: false,
            dry_run: false,
            preserve_times: false,
            preserve_perms: false,
            allow_symlinks: false,
            max_ratio: 0.0,
        }
    }
}

/// What the caller is asked during an extraction.
pub enum Cb<'a> {
    /// Take this member? (`true` = yes)
    Filter(&'a Entry),
    /// One selected member is done.
    Progress { done: u64, total: u64, member: &'a str, status: &'a str },
}

#[derive(Clone, Debug)]
pub struct Row {
    pub member: String,
    pub dest: String,
    pub status: String,
    pub reason: String,
    pub size: Option<u64>,
}

fn join_rel(dest: &Path, comps: &[String]) -> PathBuf {
    let mut p = dest.to_path_buf();
    for c in comps {
        p.push(c);
    }
    p
}

/// Refuse to write through a symbolic link that sits below `dest`.
fn check_ancestors(dest: &Path, comps: &[String], member: &str, shown: &str) -> Res<()> {
    let mut p = dest.to_path_buf();
    for c in &comps[..comps.len().saturating_sub(1)] {
        p.push(c);
        if let Ok(m) = std::fs::symlink_metadata(&p) {
            if m.file_type().is_symlink() {
                return Err(format!(
                    "extract: member \"{member}\" of `{shown}` would be written through the symbolic link `{}`, which can lead outside the destination. \
                     Nothing more was written; remove the link or pick a clean destination folder",
                    p.display()
                ));
            }
        }
    }
    Ok(())
}

/// Where a link made at `rel_dir` would point, resolved lexically; `None`
/// when it leaves the destination (or is absolute).
fn link_stays_inside(rel_dir: &[String], target: &str) -> bool {
    let t = target.replace('\\', "/");
    if t.starts_with('/') || (t.len() >= 2 && t.as_bytes()[1] == b':') {
        return false;
    }
    let mut depth: i64 = rel_dir.len() as i64;
    for c in t.split('/') {
        match c {
            "" | "." => {}
            ".." => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => depth += 1,
        }
    }
    true
}

struct Budget {
    total: u64,
    limit: u64,
}

fn copy_member(
    r: &mut dyn Read,
    w: &mut dyn Write,
    b: &mut Budget,
    e: &Entry,
    archive: &str,
    max_ratio: f64,
) -> Result<u64, String> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut written = 0u64;
    loop {
        let n = r.read(&mut buf).map_err(|er| format!("{er}\u{1}{}", e.name))?;
        if n == 0 {
            break;
        }
        b.total += n as u64;
        written += n as u64;
        if b.total > b.limit {
            return Err(bomb_error("extract", archive, &e.name, b.total, b.limit));
        }
        if max_ratio > 0.0 && written > (1 << 20) {
            if let Some(cs) = e.csize.filter(|c| *c > 0) {
                let ratio = written as f64 / cs as f64;
                if ratio > max_ratio {
                    return Err(format!(
                        "extract: member \"{}\" of `{archive}` expands {:.0}:1 ({} bytes from {} packed), past max_ratio = {}; \
                         stopped mid-stream, partial output removed. If the archive is trusted, raise it: max_ratio={}",
                        e.name,
                        ratio,
                        thousands(written),
                        thousands(cs),
                        max_ratio,
                        (max_ratio * 10.0).round()
                    ));
                }
            }
        }
        w.write_all(&buf[..n]).map_err(|er| format!("extract: could not write member \"{}\": {er}", e.name))?;
    }
    Ok(written)
}

/// Unpack `ar` under `dest`. `filter` is asked about each member (return
/// `true` to take it); `progress(done, total, member, status)` is called
/// after each selected member.
pub fn extract(
    ar: &mut Archive,
    dest: &Path,
    dest_shown: &str,
    eo: &ExtractOpts,
    cb: &mut dyn FnMut(Cb) -> Res<bool>,
) -> Res<Vec<Row>> {
    let shown = ar.shown.clone();
    let entries = ar.entries()?;

    // 1. Every name, selected or not: one hostile name condemns the archive.
    let mut rels: Vec<Vec<String>> = Vec::with_capacity(entries.len());
    let mut seen: HashMap<String, (usize, EntryKind)> = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        let comps = safe_rel(&e.name).map_err(|why| slip_error("extract", &shown, &e.name, dest_shown, &why))?;
        if !comps.is_empty() {
            let key = dup_key(&comps);
            if let Some((j, k)) = seen.get(&key) {
                if !(*k == EntryKind::Dir && e.kind == EntryKind::Dir) {
                    return Err(format!(
                        "extract: members \"{}\" and \"{}\" in `{shown}` both unpack to \"{}\". Nothing was extracted. \
                         Duplicate paths are how an archive swaps a file after it has been inspected; list_archive(\"{shown}\") shows both",
                        entries[*j].name,
                        e.name,
                        comps.join("/")
                    ));
                }
            } else {
                seen.insert(key, (i, e.kind));
            }
        }
        rels.push(comps);
    }

    // 2. Declared total against the budget, before touching the disk.
    let max_bytes = ar.opts.max_bytes;
    let declared: u64 = entries.iter().filter(|e| e.kind == EntryKind::File).filter_map(|e| e.size).sum();
    if declared > max_bytes {
        return Err(format!(
            "extract: `{shown}` declares {} bytes of content, past max_uncompressed_bytes = {} (limit counted across all members). \
             Nothing was extracted. If the archive is trusted, raise it: max_uncompressed_bytes={}",
            thousands(declared),
            thousands(max_bytes),
            declared
        ));
    }

    // 3. Selection.
    let mut selected: HashSet<usize> = HashSet::new();
    for (i, e) in entries.iter().enumerate() {
        if rels[i].is_empty() {
            continue;
        }
        if cb(Cb::Filter(e))? {
            selected.insert(e.index);
        }
    }
    let total_sel = selected.len() as u64;

    // 4. Dry run: the plan only.
    let mut rows: Vec<Row> = Vec::new();
    if eo.dry_run {
        for (i, e) in entries.iter().enumerate() {
            if !selected.contains(&e.index) {
                continue;
            }
            let target = join_rel(dest, &rels[i]);
            let exists = std::fs::symlink_metadata(&target).is_ok();
            let (status, reason) = match e.kind {
                EntryKind::Dir => ("would extract", ""),
                EntryKind::File if exists && !eo.overwrite => ("would skip", "exists (overwrite=false)"),
                EntryKind::File => ("would extract", ""),
                EntryKind::Link if !eo.allow_symlinks => ("would skip", "symbolic link (allow_symlinks=false)"),
                EntryKind::Link => ("would extract", "symbolic link, if it stays inside the destination"),
                EntryKind::Hardlink => ("would skip", "hard link"),
                EntryKind::Special => ("would skip", "device, FIFO or other special file (never created)"),
            };
            rows.push(Row {
                member: e.name.clone(),
                dest: target.display().to_string().replace('\\', "/"),
                status: status.into(),
                reason: reason.into(),
                size: e.size,
            });
        }
        return Ok(rows);
    }

    std::fs::create_dir_all(dest).map_err(|er| format!("extract: could not create the destination `{dest_shown}`: {er}"))?;

    // 5. The walk.
    let mut budget = Budget { total: 0, limit: max_bytes };
    let mut done = 0u64;
    let mut new_warnings: Vec<String> = Vec::new();
    let eo2 = eo.clone();
    let by_index: HashMap<usize, usize> = entries.iter().enumerate().map(|(i, e)| (e.index, i)).collect();
    let res = ar.walk(Mode::Data, Some(&selected), &mut |e, r| {
        let i = by_index[&e.index];
        let comps = &rels[i];
        let target = join_rel(dest, comps);
        let target_shown = target.display().to_string().replace('\\', "/");
        let mut row = Row { member: e.name.clone(), dest: target_shown, status: "extracted".into(), reason: String::new(), size: e.size };
        check_ancestors(dest, comps, &e.name, &shown)?;
        match e.kind {
            EntryKind::Dir => {
                if let Ok(m) = std::fs::symlink_metadata(&target) {
                    if !m.is_dir() {
                        return Err(format!(
                            "extract: directory member \"{}\" of `{shown}` collides with an existing file or link at `{}`; move it away first",
                            e.name,
                            target.display()
                        ));
                    }
                }
                std::fs::create_dir_all(&target).map_err(|er| format!("extract: could not create folder `{}`: {er}", target.display()))?;
            }
            EntryKind::Link => {
                let t: String;
                if let Some(l) = &e.link {
                    t = l.clone();
                } else {
                    let mut buf = Vec::new();
                    r.take(4096).read_to_end(&mut buf).map_err(|er| format!("{er}\u{1}{}", e.name))?;
                    t = String::from_utf8_lossy(&buf).into_owned();
                }
                if !eo2.allow_symlinks {
                    row.status = "skipped".into();
                    row.reason = format!("symbolic link to \"{t}\" (pass allow_symlinks=true to create links that stay inside the destination)");
                } else if !link_stays_inside(&comps[..comps.len().saturating_sub(1)], &t) {
                    row.status = "skipped".into();
                    row.reason = format!("symbolic link to \"{t}\" would leave the destination");
                    new_warnings.push(format!(
                        "extract: skipped symbolic link \"{}\" in {shown}: its target \"{t}\" points outside the destination folder",
                        e.name
                    ));
                } else if !cfg!(unix) {
                    row.status = "skipped".into();
                    row.reason = format!("symbolic link to \"{t}\" (links are not created on Windows)");
                } else {
                    #[cfg(unix)]
                    {
                        if std::fs::symlink_metadata(&target).is_ok() {
                            if !eo2.overwrite {
                                row.status = "skipped".into();
                                row.reason = "exists (overwrite=false)".into();
                            } else {
                                return Err(format!("extract: refusing to replace `{}` with a symbolic link", target.display()));
                            }
                        } else {
                            if let Some(p) = target.parent() {
                                let _ = std::fs::create_dir_all(p);
                            }
                            std::os::unix::fs::symlink(&t, &target)
                                .map_err(|er| format!("extract: could not create link `{}`: {er}", target.display()))?;
                        }
                    }
                }
            }
            EntryKind::Hardlink => {
                row.status = "skipped".into();
                row.reason = "hard link (not created; extract the file it points to)".into();
            }
            EntryKind::Special => {
                row.status = "skipped".into();
                row.reason = "device, FIFO or other special file (never created)".into();
                new_warnings.push(format!("extract: skipped special file \"{}\" in {shown} (devices and FIFOs are never created)", e.name));
            }
            EntryKind::File => {
                if let Ok(m) = std::fs::symlink_metadata(&target) {
                    if !eo2.overwrite {
                        row.status = "skipped".into();
                        row.reason = "exists (overwrite=false)".into();
                        done += 1;
                        cb(Cb::Progress { done, total: total_sel, member: &row.member, status: &row.status })?;
                        rows.push(row);
                        return Ok(());
                    }
                    if m.file_type().is_symlink() || m.is_dir() {
                        return Err(format!(
                            "extract: overwrite=true will not replace the {} at `{}` (member \"{}\"); remove it yourself first",
                            if m.is_dir() { "folder" } else { "symbolic link" },
                            target.display(),
                            e.name
                        ));
                    }
                    std::fs::remove_file(&target).map_err(|er| format!("extract: could not replace `{}`: {er}", target.display()))?;
                }
                if let Some(p) = target.parent() {
                    std::fs::create_dir_all(p).map_err(|er| format!("extract: could not create folder `{}`: {er}", p.display()))?;
                }
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&target)
                    .map_err(|er| format!("extract: could not create `{}`: {er}", target.display()))?;
                let before = budget.total;
                match copy_member(r, &mut f, &mut budget, e, &shown, eo2.max_ratio) {
                    Ok(n) => {
                        drop(f);
                        row.size = Some(n);
                    }
                    Err(m) => {
                        drop(f);
                        let _ = std::fs::remove_file(&target);
                        budget.total = before;
                        return Err(m);
                    }
                }
                if let Some(sz) = e.size {
                    if sz != row.size.unwrap_or(0) && ar_has_declared(e) {
                        let _ = std::fs::remove_file(&target);
                        return Err(format!(
                            "extract: member \"{}\" of `{shown}` declares {} bytes but {} came out; the archive is corrupt, nothing from this member was kept",
                            e.name,
                            thousands(sz),
                            thousands(row.size.unwrap_or(0))
                        ));
                    }
                }
                if eo2.preserve_times {
                    if let Some(t) = e.mtime {
                        let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(t.max(0.0) as u64);
                        if let Ok(fh) = std::fs::OpenOptions::new().write(true).open(&target) { let _ = fh.set_modified(when); }
                    }
                }
                if eo2.preserve_perms {
                    if let Some(mode) = e.mode {
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::PermissionsExt;
                            let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode & 0o777));
                        }
                        #[cfg(not(unix))]
                        {
                            if mode & 0o200 == 0 {
                                if let Ok(m) = std::fs::metadata(&target) {
                                    let mut p = m.permissions();
                                    p.set_readonly(true);
                                    let _ = std::fs::set_permissions(&target, p);
                                }
                            }
                        }
                    }
                }
            }
        }
        done += 1;
        cb(Cb::Progress { done, total: total_sel, member: &row.member, status: &row.status })?;
        rows.push(row);
        Ok(())
    });
    ar.warnings.extend(new_warnings);
    match res {
        Ok(()) => Ok(rows),
        Err(m) => Err(ar.finish_err(m)),
    }
}

/// Formats whose header size is a promise worth enforcing.
fn ar_has_declared(e: &Entry) -> bool {
    e.method != "tar" || e.size.is_some()
}
