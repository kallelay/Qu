//! Creating and appending to archives.
//!
//! Output always goes to a temporary file next to the destination and is
//! renamed into place at the end, so a failure never leaves a half-written
//! archive under the real name, and an existing archive is replaced only
//! when the caller said `overwrite=true`.

use crate::extract::Row;
use crate::read::{Archive, Mode};
use crate::safe::{dup_key, safe_rel};
use crate::{codec, kind_from_ext, parse_format, thousands, Codec, Kind, Res};
use std::fs::File;
use std::io::{self, BufWriter, Cursor, Read, Write};
use std::path::{Path, PathBuf};

/// What the caller wants stored.
pub enum SourceSpec {
    /// A file or folder on disk (`shown` is how the script spelled it).
    Path { path: PathBuf, shown: String },
    /// An in-memory member.
    Data { name: String, bytes: Vec<u8> },
}

pub enum SourceKind {
    File(PathBuf),
    Dir,
    Data(Vec<u8>),
}

/// One concrete member to write.
pub struct Source {
    pub name: String,
    pub kind: SourceKind,
    pub mtime: Option<f64>,
    pub mode: Option<u32>,
    pub size: u64,
}

#[derive(Clone, Debug, Default)]
pub struct WriteOpts {
    pub format: Option<String>,
    pub level: Option<i32>,
    pub overwrite: bool,
    /// Member names are made relative to this folder instead of being the
    /// bare file/folder name.
    pub base: Option<PathBuf>,
}

fn mtime_of(m: &std::fs::Metadata) -> Option<f64> {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64())
}

fn mode_of(m: &std::fs::Metadata) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(m.permissions().mode() & 0o7777)
    }
    #[cfg(not(unix))]
    {
        Some(if m.permissions().readonly() { 0o444 } else { 0o644 })
    }
}

fn walk_dir(dir: &Path, name: &str, out: &mut Vec<Source>, skip: &[PathBuf], warnings: &mut Vec<String>) -> Res<()> {
    let md = std::fs::metadata(dir).map_err(|e| format!("could not read folder `{}`: {e}", dir.display()))?;
    if !name.is_empty() {
        out.push(Source { name: format!("{name}/"), kind: SourceKind::Dir, mtime: mtime_of(&md), mode: mode_of(&md), size: 0 });
    }
    let mut kids: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("could not list folder `{}`: {e}", dir.display()))?
        .filter_map(|r| r.ok())
        .collect();
    kids.sort_by_key(|k| k.file_name());
    for k in kids {
        let p = k.path();
        let fname = k.file_name().to_string_lossy().into_owned();
        let sub = if name.is_empty() { fname.clone() } else { format!("{name}/{fname}") };
        let lm = std::fs::symlink_metadata(&p).map_err(|e| format!("could not read `{}`: {e}", p.display()))?;
        if lm.file_type().is_symlink() {
            warnings.push(format!("archive: skipped symbolic link `{}` (links are never followed or stored)", p.display()));
            continue;
        }
        if skip.iter().any(|s| same_file(s, &p)) {
            continue;
        }
        if lm.is_dir() {
            walk_dir(&p, &sub, out, skip, warnings)?;
        } else {
            out.push(Source { name: sub, kind: SourceKind::File(p), mtime: mtime_of(&lm), mode: mode_of(&lm), size: lm.len() });
        }
    }
    Ok(())
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Turn the caller's specs into the flat member list, checking every name.
pub fn expand(specs: &[SourceSpec], wo: &WriteOpts, skip: &[PathBuf], warnings: &mut Vec<String>) -> Res<Vec<Source>> {
    let mut out: Vec<Source> = Vec::new();
    let base = match &wo.base {
        Some(b) => Some(std::fs::canonicalize(b).map_err(|e| format!("base=\"{}\" is not a folder I can read: {e}", b.display()))?),
        None => None,
    };
    for s in specs {
        match s {
            SourceSpec::Data { name, bytes } => {
                out.push(Source { name: name.clone(), kind: SourceKind::Data(bytes.clone()), mtime: None, mode: Some(0o644), size: bytes.len() as u64 });
            }
            SourceSpec::Path { path, shown } => {
                let lm = std::fs::symlink_metadata(path).map_err(|e| format!("source `{shown}` could not be read: {e}"))?;
                if lm.file_type().is_symlink() {
                    warnings.push(format!("archive: skipped symbolic link `{shown}` (links are never followed or stored)"));
                    continue;
                }
                let canon = std::fs::canonicalize(path).map_err(|e| format!("source `{shown}` could not be read: {e}"))?;
                let name = match &base {
                    Some(b) => {
                        let rel = canon.strip_prefix(b).map_err(|_| {
                            format!("source `{shown}` is not inside base=\"{}\", so it has no name relative to it", b.display())
                        })?;
                        rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
                    }
                    None => canon.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                };
                if name.is_empty() && !lm.is_dir() {
                    return Err(format!("source `{shown}` has no name to store under; pass a file or folder, or use data={{...}}"));
                }
                if skip.iter().any(|s| same_file(s, &canon)) {
                    continue;
                }
                if lm.is_dir() {
                    walk_dir(&canon, &name, &mut out, skip, warnings)?;
                } else {
                    out.push(Source { name, kind: SourceKind::File(canon), mtime: mtime_of(&lm), mode: mode_of(&lm), size: lm.len() });
                }
            }
        }
    }
    // Names must be safe to unpack and unique.
    let mut seen = std::collections::HashSet::new();
    for s in &out {
        let comps = safe_rel(&s.name).map_err(|why| {
            format!("archive: the member name \"{}\" is not allowed ({why}); member names must be relative paths without `..`", s.name)
        })?;
        if comps.is_empty() {
            return Err(format!("archive: the member name \"{}\" is empty", s.name));
        }
        if !seen.insert(dup_key(&comps)) {
            return Err(format!(
                "archive: two sources would be stored as \"{}\"; rename one (use data={{...}} with distinct names, or base= to keep folders apart)",
                comps.join("/")
            ));
        }
    }
    Ok(out)
}

fn tmp_path(dest: &Path) -> PathBuf {
    let mut n = dest.file_name().map(|s| s.to_os_string()).unwrap_or_default();
    n.push(format!(".qu-tmp-{}", std::process::id()));
    dest.with_file_name(n)
}

fn open_source<'a>(s: &'a Source) -> io::Result<Box<dyn Read + 'a>> {
    Ok(match &s.kind {
        SourceKind::File(p) => Box::new(io::BufReader::new(File::open(p)?)),
        SourceKind::Data(b) => Box::new(Cursor::new(b.as_slice())),
        SourceKind::Dir => Box::new(io::empty()),
    })
}

fn dest_kind(dest: &Path, shown: &str, format: &Option<String>) -> Res<Kind> {
    if let Some(f) = format {
        return parse_format(f);
    }
    kind_from_ext(dest).ok_or_else(|| {
        format!(
            "cannot tell what to create from the name `{shown}`; end it in .zip, .7z, .tar, .tar.gz, .tar.bz2, .tar.xz, .tar.zst, \
             or pass format=\"...\" (one of: {})",
            crate::FORMAT_NAMES
        )
    })
}

fn rows_of(sources: &[Source], dest_shown: &str, status: &str) -> Vec<Row> {
    sources
        .iter()
        .map(|s| Row {
            member: s.name.clone(),
            dest: dest_shown.to_string(),
            status: status.to_string(),
            reason: String::new(),
            size: Some(s.size),
        })
        .collect()
}

fn civil(t: f64) -> (i64, u32, u32, u32, u32, u32) {
    crate::civil_from_unix(t as i64)
}

fn write_zip(out: File, sources: &[Source], level: Option<i32>) -> Res<File> {
    use zip::write::SimpleFileOptions;
    let (method, lvl) = match level {
        Some(0) => (zip::CompressionMethod::Stored, None),
        Some(l) if (1..=9).contains(&l) => (zip::CompressionMethod::Deflated, Some(l as i64)),
        None => (zip::CompressionMethod::Deflated, None),
        Some(l) => return Err(format!("level={l} is outside zip's range 0..9 (0 stores without compressing; default 6)")),
    };
    let mut z = zip::ZipWriter::new(out);
    for s in sources {
        let mut opts = SimpleFileOptions::default().compression_method(method).compression_level(lvl);
        if s.size >= 0xFFFF_FFFF {
            opts = opts.large_file(true);
        }
        if let Some(m) = s.mode {
            opts = opts.unix_permissions(m & 0o7777);
        }
        if let Some(t) = s.mtime {
            let (y, mo, d, h, mi, se) = civil(t);
            if (1980..=2107).contains(&y) {
                if let Ok(dt) = zip::DateTime::from_date_and_time(y as u16, mo as u8, d as u8, h as u8, mi as u8, se as u8) {
                    opts = opts.last_modified_time(dt);
                }
            }
        }
        match &s.kind {
            SourceKind::Dir => z.add_directory(s.name.clone(), opts).map_err(|e| format!("zip: could not add folder \"{}\": {e}", s.name))?,
            _ => {
                z.start_file(s.name.clone(), opts).map_err(|e| format!("zip: could not add \"{}\": {e}", s.name))?;
                let mut r = open_source(s).map_err(|e| format!("could not read source for \"{}\": {e}", s.name))?;
                io::copy(&mut r, &mut z).map_err(|e| format!("zip: could not write \"{}\": {e}", s.name))?;
            }
        }
    }
    z.finish().map_err(|e| format!("zip: could not finish the archive: {e}"))
}

fn tar_header(s: &Source) -> tar::Header {
    let mut h = tar::Header::new_gnu();
    h.set_size(s.size);
    h.set_mode(s.mode.unwrap_or(if matches!(s.kind, SourceKind::Dir) { 0o755 } else { 0o644 }));
    h.set_mtime(s.mtime.unwrap_or(0.0).max(0.0) as u64);
    h.set_entry_type(if matches!(s.kind, SourceKind::Dir) { tar::EntryType::Directory } else { tar::EntryType::Regular });
    h
}

fn write_tar(out: File, sources: &[Source]) -> Res<File> {
    let mut b = tar::Builder::new(BufWriter::new(out));
    for s in sources {
        let mut h = tar_header(s);
        let mut r = open_source(s).map_err(|e| format!("could not read source for \"{}\": {e}", s.name))?;
        b.append_data(&mut h, &s.name, &mut r).map_err(|e| format!("tar: could not add \"{}\": {e}", s.name))?;
    }
    let w = b.into_inner().map_err(|e| format!("tar: could not finish the archive: {e}"))?;
    w.into_inner().map_err(|e| format!("tar: could not flush the archive: {}", e.error()))
}

fn write_7z(tmp: &Path, sources: &[Source], level: Option<i32>) -> Res<()> {
    use sevenz_rust2::encoder_options::{EncoderOptions, Lzma2Options};
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, EncoderConfiguration, EncoderMethod};
    let lvl = match level {
        None => 6,
        Some(l) if (0..=9).contains(&l) => l as u32,
        Some(l) => return Err(format!("level={l} is outside 7z's range 0..9 (default 6)")),
    };
    let mut w = ArchiveWriter::create(tmp).map_err(|e| format!("7z: could not create the archive: {e}"))?;
    w.set_content_methods(vec![EncoderConfiguration::new(EncoderMethod::LZMA2).with_options(EncoderOptions::Lzma2(Lzma2Options::from_level(lvl)))]);
    for s in sources {
        match &s.kind {
            SourceKind::Dir => {
                w.push_archive_entry::<&[u8]>(ArchiveEntry::new_directory(s.name.trim_end_matches('/')), None)
                    .map_err(|e| format!("7z: could not add folder \"{}\": {e}", s.name))?;
            }
            _ => {
                let r = open_source(s).map_err(|e| format!("could not read source for \"{}\": {e}", s.name))?;
                w.push_archive_entry(ArchiveEntry::new_file(&s.name), Some(r))
                    .map_err(|e| format!("7z: could not add \"{}\": {e}", s.name))?;
            }
        }
    }
    w.finish().map_err(|e| format!("7z: could not finish the archive: {e}"))?;
    Ok(())
}

fn finalize(tmp: &Path, dest: &Path, shown: &str) -> Res<()> {
    std::fs::rename(tmp, dest).map_err(|e| {
        let _ = std::fs::remove_file(tmp);
        format!("could not move the finished archive into place at `{shown}`: {e}")
    })
}

/// Build a brand-new archive at `dest`.
pub fn create(dest: &Path, shown: &str, specs: &[SourceSpec], wo: &WriteOpts, warnings: &mut Vec<String>) -> Res<Vec<Row>> {
    let kind = dest_kind(dest, shown, &wo.format)?;
    if dest.exists() && !wo.overwrite {
        return Err(format!(
            "archive: `{shown}` already exists and nothing is ever overwritten silently; pass overwrite=true to replace it, \
             or append_entry(\"{shown}\", ...) to add to it"
        ));
    }
    let tmp = tmp_path(dest);
    let skip = vec![dest.to_path_buf(), tmp.clone()];
    let sources = expand(specs, wo, &skip, warnings)?;
    if sources.is_empty() {
        return Err("archive: there is nothing to store (no files found in the sources)".into());
    }
    let result = build(kind, &tmp, &sources, wo.level);
    match result {
        Ok(()) => finalize(&tmp, dest, shown)?,
        Err(m) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("archive: {m}"));
        }
    }
    Ok(rows_of(&sources, shown, "added"))
}

fn build(kind: Kind, tmp: &Path, sources: &[Source], level: Option<i32>) -> Res<()> {
    let mk = |p: &Path| File::create(p).map_err(|e| format!("could not create `{}`: {e}", p.display()));
    match kind {
        Kind::Zip => {
            write_zip(mk(tmp)?, sources, level)?;
        }
        Kind::SevenZ => write_7z(tmp, sources, level)?,
        Kind::Tar(None) => {
            write_tar(mk(tmp)?, sources)?;
        }
        Kind::Tar(Some(c)) => {
            codec::check_level(c, level)?;
            let raw = tmp.with_extension("tar-raw");
            let r = write_tar(mk(&raw)?, sources).and_then(|_| {
                let mut src = io::BufReader::new(File::open(&raw).map_err(|e| e.to_string())?);
                let mut dst = BufWriter::new(mk(tmp)?);
                codec::compress_stream(c, &mut src, &mut dst, level)?;
                dst.flush().map_err(|e| e.to_string())
            });
            let _ = std::fs::remove_file(&raw);
            r?;
        }
        Kind::Single(c) => {
            if sources.len() != 1 || matches!(sources[0].kind, SourceKind::Dir) {
                return Err(format!(
                    "a {} file holds exactly one file, but {} sources were given; compress them into a tar.{} (or zip) instead",
                    c.name(),
                    sources.len(),
                    c.ext()
                ));
            }
            let mut src = open_source(&sources[0]).map_err(|e| format!("could not read the source: {e}"))?;
            let mut dst = BufWriter::new(mk(tmp)?);
            codec::compress_stream(c, &mut *src, &mut dst, level)?;
            dst.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn norm_name(s: &str) -> String {
    s.replace('\\', "/").trim_start_matches("./").trim_end_matches('/').to_string()
}

/// Add members to an existing zip or tar family archive.
pub fn append(ar: &mut Archive, specs: &[SourceSpec], wo: &WriteOpts, warnings: &mut Vec<String>) -> Res<Vec<Row>> {
    let shown = ar.shown.clone();
    let dest = ar.path.clone();
    let existing = ar.entries()?; // also proves the archive is readable and complete
    let tmp = tmp_path(&dest);
    let skip = vec![dest.clone(), tmp.clone()];
    let sources = expand(specs, wo, &skip, warnings)?;
    if sources.is_empty() {
        return Err("append_entry: there is nothing to add".into());
    }
    let have: std::collections::HashSet<String> = existing.iter().map(|e| norm_name(&e.name)).collect();
    let mut rows = Vec::new();
    let mut add: Vec<&Source> = Vec::new();
    let mut replace: std::collections::HashSet<String> = std::collections::HashSet::new();
    for s in &sources {
        let n = norm_name(&s.name);
        if have.contains(&n) {
            if wo.overwrite {
                replace.insert(n);
                add.push(s);
            } else {
                rows.push(Row {
                    member: s.name.clone(),
                    dest: shown.clone(),
                    status: "skipped".into(),
                    reason: "a member with this name exists (overwrite=false)".into(),
                    size: Some(s.size),
                });
            }
        } else {
            add.push(s);
        }
    }
    let owned: Vec<Source> = add
        .iter()
        .map(|s| Source {
            name: s.name.clone(),
            kind: match &s.kind {
                SourceKind::File(p) => SourceKind::File(p.clone()),
                SourceKind::Dir => SourceKind::Dir,
                SourceKind::Data(b) => SourceKind::Data(b.clone()),
            },
            mtime: s.mtime,
            mode: s.mode,
            size: s.size,
        })
        .collect();
    if owned.is_empty() {
        return Ok(rows);
    }
    match ar.kind {
        Kind::Zip => {
            let res = append_zip(&dest, &tmp, &owned, &replace, wo.level);
            if let Err(m) = res {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("append_entry: {m}"));
            }
        }
        Kind::Tar(c) => {
            if c.is_some() {
                warnings.push(format!(
                    "append_entry: `{shown}` is a compressed tar, so adding to it rewrites the whole archive (this may take a while for a big one)"
                ));
            }
            let raw = tmp.with_extension("tar-raw");
            let r = append_tar(ar, &raw, &owned, &replace).and_then(|_| match c {
                None => std::fs::rename(&raw, &tmp).map_err(|e| e.to_string()),
                Some(c) => {
                    let mut src = io::BufReader::new(File::open(&raw).map_err(|e| e.to_string())?);
                    let mut dst = BufWriter::new(File::create(&tmp).map_err(|e| e.to_string())?);
                    codec::compress_stream(c, &mut src, &mut dst, wo.level)?;
                    dst.flush().map_err(|e| e.to_string())
                }
            });
            let _ = std::fs::remove_file(&raw);
            if let Err(m) = r {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("append_entry: {m}"));
            }
        }
        Kind::SevenZ => {
            return Err(format!(
                "append_entry: `{shown}` is a 7z archive and 7z cannot be appended to in place (solid blocks). \
                 Unpack it with extract(...) and build a new one with archive(...), or use zip or tar for archives that grow"
            ))
        }
        Kind::Single(c) => {
            return Err(format!(
                "append_entry: `{shown}` is a single {} file, not an archive, so there is nothing to append to; \
                 use archive(\"x.tar.{}\", ...) to hold several files",
                c.name(),
                c.ext()
            ))
        }
    }
    finalize(&tmp, &dest, &shown)?;
    rows.extend(rows_of(&owned, &shown, "added"));
    Ok(rows)
}

fn append_zip(dest: &Path, tmp: &Path, new: &[Source], replace: &std::collections::HashSet<String>, level: Option<i32>) -> Res<()> {
    if replace.is_empty() {
        // Cheap path: copy, then append in place on the copy.
        std::fs::copy(dest, tmp).map_err(|e| format!("could not copy the archive: {e}"))?;
        let f = std::fs::OpenOptions::new().read(true).write(true).open(tmp).map_err(|e| e.to_string())?;
        let mut z = zip::ZipWriter::new_append(f).map_err(|e| format!("could not open the zip for appending: {e}"))?;
        add_to_zip(&mut z, new, level)?;
        z.finish().map_err(|e| e.to_string())?;
        return Ok(());
    }
    let mut old = zip::ZipArchive::new(io::BufReader::new(File::open(dest).map_err(|e| e.to_string())?)).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(File::create(tmp).map_err(|e| e.to_string())?);
    for i in 0..old.len() {
        let zf = old.by_index_raw(i).map_err(|e| e.to_string())?;
        let n = norm_name(&String::from_utf8_lossy(zf.name_raw()));
        if replace.contains(&n) {
            continue;
        }
        z.raw_copy_file(zf).map_err(|e| format!("could not copy an existing member: {e}"))?;
    }
    add_to_zip(&mut z, new, level)?;
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn add_to_zip<W: Write + io::Seek>(z: &mut zip::ZipWriter<W>, new: &[Source], level: Option<i32>) -> Res<()> {
    use zip::write::SimpleFileOptions;
    let (method, lvl) = match level {
        Some(0) => (zip::CompressionMethod::Stored, None),
        Some(l) if (1..=9).contains(&l) => (zip::CompressionMethod::Deflated, Some(l as i64)),
        None => (zip::CompressionMethod::Deflated, None),
        Some(l) => return Err(format!("level={l} is outside zip's range 0..9")),
    };
    for s in new {
        let mut opts = SimpleFileOptions::default().compression_method(method).compression_level(lvl);
        if s.size >= 0xFFFF_FFFF {
            opts = opts.large_file(true);
        }
        if let Some(m) = s.mode {
            opts = opts.unix_permissions(m & 0o7777);
        }
        match &s.kind {
            SourceKind::Dir => z.add_directory(s.name.clone(), opts).map_err(|e| e.to_string())?,
            _ => {
                z.start_file(s.name.clone(), opts).map_err(|e| e.to_string())?;
                let mut r = open_source(s).map_err(|e| e.to_string())?;
                io::copy(&mut r, z).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

fn append_tar(ar: &mut Archive, raw_out: &Path, new: &[Source], replace: &std::collections::HashSet<String>) -> Res<()> {
    let kind = ar.kind;
    let mut b = tar::Builder::new(BufWriter::new(File::create(raw_out).map_err(|e| e.to_string())?));
    // Copy every old member that is not being replaced, streaming.
    let mut copy_err: Option<String> = None;
    let path = ar.path.clone();
    {
        let f = File::open(&path).map_err(|e| e.to_string())?;
        let stream: Box<dyn Read> = match kind {
            Kind::Tar(Some(c)) => codec::decoder(c, Box::new(io::BufReader::new(f))).map_err(|e| e.to_string())?,
            _ => Box::new(io::BufReader::new(f)),
        };
        let mut old = tar::Archive::new(stream);
        for ent in old.entries().map_err(|e| e.to_string())? {
            let mut ent = ent.map_err(|e| e.to_string())?;
            use tar::EntryType as T;
            if matches!(ent.header().entry_type(), T::XGlobalHeader | T::XHeader | T::GNULongName | T::GNULongLink) {
                continue;
            }
            let p = ent.path().map_err(|e| e.to_string())?.into_owned();
            let n = norm_name(&p.to_string_lossy());
            if replace.contains(&n) {
                continue;
            }
            let mut h = ent.header().clone();
            if let Err(e) = b.append_data(&mut h, &p, &mut ent) {
                copy_err = Some(format!("could not copy member \"{n}\": {e}"));
                break;
            }
        }
    }
    if let Some(m) = copy_err {
        return Err(m);
    }
    for s in new {
        let mut h = tar_header(s);
        let mut r = open_source(s).map_err(|e| e.to_string())?;
        b.append_data(&mut h, &s.name, &mut r).map_err(|e| format!("tar: could not add \"{}\": {e}", s.name))?;
    }
    let w = b.into_inner().map_err(|e| e.to_string())?;
    w.into_inner().map_err(|e| e.error().to_string())?;
    Ok(())
}

/// Check every member of an archive reads back cleanly (CRC for zip/7z,
/// stream integrity for the rest). One row per member; never aborts on a
/// bad member, only on an unreadable archive.
pub fn verify(ar: &mut Archive) -> Res<Vec<(String, String, String, Option<u64>)>> {
    let entries = ar.entries()?;
    let mut out: Vec<(String, String, String, Option<u64>)> = Vec::new();
    for e in &entries {
        if e.kind != crate::read::EntryKind::File {
            out.push((e.name.clone(), "ok".into(), format!("{}, nothing to check", e.kind.label()), e.size));
            continue;
        }
        let mut sel = std::collections::HashSet::new();
        sel.insert(e.index);
        let mut n = 0u64;
        let r = ar.walk(Mode::Data, Some(&sel), &mut |ent, rd| {
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let k = rd.read(&mut buf).map_err(|er| format!("{er}\u{1}{}", ent.name))?;
                if k == 0 {
                    break;
                }
                n += k as u64;
            }
            Ok(())
        });
        match r {
            Ok(()) => out.push((e.name.clone(), "ok".into(), format!("{} bytes read, checksum ok", thousands(n)), Some(n))),
            Err(m) => out.push((e.name.clone(), "failed".into(), ar.finish_err(m), e.size)),
        }
    }
    Ok(out)
}

#[allow(dead_code)]
fn _unused(_: Codec) {}
