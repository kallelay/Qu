//! `qu build`: a script as a program of its own.
//!
//! The program is a copy of the `qu` that is running, or of the one for another
//! system (`build_target.rs`), with the scripts and the files they need behind
//! it. No compiler is needed:
//!
//! ```text
//! qu | files | scripts, names and check sums | check sum of those, lengths, magic
//! ```
//!
//! The system loads the first part and ignores what follows. Every `qu` looks
//! for the magic at its own end when it starts (`carried`); all words on the
//! command line then belong to the script.
//!
//! The scripts are read from there at every start. The files are written once
//! into a folder of this user (`unpack`), because a page, another program and
//! a library all want real files.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use qu_interp::bytes_ops::sha256_bytes;
use qu_interp::program_ops::{plain_name, set_built, Built};
use qu_interp::Interp;
use qu_lexer::Tok;

use crate::build_target::{self, System};
use crate::pe;

/// The last bytes of a built program.
const MAGIC: &[u8; 8] = b"QUPACK1\0";
/// Check sum, two lengths and the magic.
const END: u64 = 32 + 8 + 8 + 8;

/// Every `qu` has this text in it, and `qu build` writes "built" over "plain"
/// in the copy. So a `qu` for another system can be asked whether it knows this
/// layout, and a program whose end got lost knows that something is missing.
static MARK: [u8; 26] = *b"[qu build layout 1: plain]";
const MARK_WORD: usize = 20;

fn mark() -> [u8; 26] {
    // SAFETY: a plain read of a static. Volatile, because the compiler must not
    // take the bytes for known: `qu build` changes them in the file.
    unsafe { std::ptr::read_volatile(&MARK) }
}

/// Is this running program one that `qu build` made?
pub fn is_built() -> bool {
    mark()[MARK_WORD..].starts_with(b"built")
}

/// Turn a copy of `qu` into the first part of a built program.
fn mark_as_built(qu: &mut [u8]) -> Result<(), String> {
    let mut plain = mark();
    plain[MARK_WORD..MARK_WORD + 5].copy_from_slice(b"plain");
    let mut places = find_all(qu, &plain);
    if places.is_empty() {
        plain[MARK_WORD..MARK_WORD + 5].copy_from_slice(b"built");
        places = find_all(qu, &plain);
        return Err(if places.is_empty() {
            "the `qu` to begin with is older than 0.4.53 or no `qu` at all".to_string()
        } else {
            "the `qu` to begin with is a program made with `qu build` itself; a plain `qu` is needed".to_string()
        });
    }
    // A Mac does not start a program whose signed part was changed. There a
    // program without its end is just `qu`.
    if qu.starts_with(&[0xcf, 0xfa, 0xed, 0xfe]) {
        return Ok(());
    }
    for at in places {
        qu[at + MARK_WORD..at + MARK_WORD + 5].copy_from_slice(b"built");
    }
    Ok(())
}

fn find_all(b: &[u8], text: &[u8]) -> Vec<usize> {
    (0..b.len().saturating_sub(text.len() - 1)).filter(|&i| b[i] == text[0] && b[i..].starts_with(text)).collect()
}

const OPTIONS: &str = "-o <output>, --with <file or folder>, --icon <file.ico>, --name <text>, --version <1.2.3>, --target <system>, --qu <file>, --console and --no-console";

// ------------------------------------------------------------ what is inside

/// What a built program carries.
#[derive(Debug)]
pub struct Carried {
    /// What the program is called.
    name: String,
    /// Name and text, the one to run first.
    scripts: Vec<(String, String)>,
    files: Vec<File>,
    /// Where the first file begins in the program.
    at: u64,
    /// Check sum of everything above, so also of the check sums of the files.
    sum: [u8; 32],
}

#[derive(Clone, PartialEq, Debug)]
struct File {
    name: String,
    len: u64,
    sum: [u8; 32],
}

impl File {
    /// The time that the unpacked file gets, made from its check sum. A file
    /// that somebody changed has another one, which is seen without reading
    /// all of them at every start. In whole pairs of seconds: some disks know
    /// no more.
    fn time(&self) -> std::time::SystemTime {
        let n = u32::from_le_bytes(self.sum[..4].try_into().unwrap()) % 90_000_000;
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_577_836_800 + 2 * u64::from(n))
    }
}

/// What the program `exe` carries; `Ok(None)` for a `qu` that is just `qu`.
pub fn carried(exe: &Path) -> Result<Option<Carried>, String> {
    let damaged = || "this program is damaged: the file was changed, or copied only in part".to_string();
    let read = || -> std::io::Result<Option<([u8; END as usize], Vec<u8>, u64)>> {
        let mut f = std::fs::File::open(exe)?;
        let Some(end) = f.metadata()?.len().checked_sub(END) else { return Ok(None) };
        let mut last = [0u8; END as usize];
        f.seek(SeekFrom::Start(end))?;
        f.read_exact(&mut last)?;
        if &last[48..] != MAGIC {
            return Ok(None);
        }
        let number = |at: usize| u64::from_le_bytes(last[at..at + 8].try_into().unwrap());
        // no more than there is: the lengths come out of the file
        let head_at = end.checked_sub(number(32));
        let Some((head_at, files_at)) = head_at.and_then(|h| Some((h, h.checked_sub(number(40))?))) else {
            return Ok(Some((last, Vec::new(), 0)));
        };
        let mut head = vec![0u8; (end - head_at) as usize];
        f.seek(SeekFrom::Start(head_at))?;
        f.read_exact(&mut head)?;
        Ok(Some((last, head, files_at)))
    };
    let Some((last, head, at)) = read().map_err(|e| format!("cannot read {}: {e}", exe.display()))? else { return Ok(None) };
    let sum: [u8; 32] = last[..32].try_into().unwrap();
    if sha256_bytes(&head) != sum {
        return Err(damaged());
    }
    let (name, scripts, files) = decode(&head).filter(|(_, scripts, _)| !scripts.is_empty()).ok_or_else(damaged)?;
    Ok(Some(Carried { name, scripts, files, at, sum }))
}

fn put_text(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, rest) = b.split_at_checked(n)?;
    *b = rest;
    Some(head)
}

fn take_u64(b: &mut &[u8]) -> Option<u64> {
    Some(u64::from_le_bytes(take(b, 8)?.try_into().ok()?))
}

fn take_text(b: &mut &[u8]) -> Option<String> {
    let n = usize::try_from(take_u64(b)?).ok()?;
    String::from_utf8(take(b, n)?.to_vec()).ok()
}

/// Name, scripts and the list of files. Lengths are little-endian and names
/// have forward slashes on every system: a program for one can be made on
/// another.
fn encode(name: &str, scripts: &[(String, String)], files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    put_text(&mut out, name);
    out.extend_from_slice(&(scripts.len() as u64).to_le_bytes());
    for (name, text) in scripts {
        put_text(&mut out, name);
        put_text(&mut out, text);
    }
    out.extend_from_slice(&(files.len() as u64).to_le_bytes());
    for (name, bytes) in files {
        put_text(&mut out, name);
        out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(&sha256_bytes(bytes));
    }
    out
}

#[allow(clippy::type_complexity)]
fn decode(mut b: &[u8]) -> Option<(String, Vec<(String, String)>, Vec<File>)> {
    let name = take_text(&mut b)?;
    let count = take_u64(&mut b)?;
    let scripts = (0..count).map(|_| Some((take_text(&mut b)?, take_text(&mut b)?))).collect::<Option<_>>()?;
    let count = take_u64(&mut b)?;
    let file = |b: &mut &[u8]| Some(File { name: take_text(b)?, len: take_u64(b)?, sum: take(b, 32)?.try_into().ok()? });
    let files = (0..count).map(|_| file(&mut b)).collect::<Option<_>>()?;
    b.is_empty().then_some((name, scripts, files))
}

/// The end of a program with that head.
fn last_bytes(head: &[u8], files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = sha256_bytes(head).to_vec();
    out.extend_from_slice(&(head.len() as u64).to_le_bytes());
    out.extend_from_slice(&files.iter().map(|(_, b)| b.len() as u64).sum::<u64>().to_le_bytes());
    out.extend_from_slice(MAGIC);
    out
}

// --------------------------------------------------------- a program starts

/// Run what the program `exe` carries.
pub fn run(exe: &Path, carried: Carried, args: Vec<String>) -> Result<(), String> {
    let (mut files, mut lock) = (None, None);
    if !carried.files.is_empty() {
        let base = qu_interp::app_window::own_data_folder().ok_or("the system names no folder of this user (LOCALAPPDATA or HOME) for the files of this program")?;
        let base = base.join("programs");
        // once more: a newer version may just be clearing the folder away
        let (folder, held) = unpack(exe, &carried, &base).or_else(|_| unpack(exe, &carried, &base))?;
        (files, lock) = (Some(folder), Some(held));
    }
    set_built(Built { name: carried.name, files, lock });
    let mut scripts = carried.scripts;
    let (name, first) = scripts.remove(0);

    let mut it = Interp::new();
    it.script_args = args;
    // Its own folder stays "beside the script" for an `import` that is not
    // inside.
    it.set_script_path(exe);
    it.set_bundled_sources(&folder_of(exe), scripts.into_iter().collect());
    crate::stream_stdout(&mut it, false);
    let result = crate::run_traced(&mut it, &first, &name).and_then(|_| it.show_forms().map_err(|e| e.to_string()));
    it.drain_out(true);
    crate::warn_unrun_timers(&it, &result);
    // `exit(3)` ends the program with that code and is no error.
    if let Some(code) = it.exit_code {
        std::process::exit(code);
    }
    result
}

/// In the folder of an unpacked program: the program it belongs to. Locked
/// while that program runs.
const OWNER: &str = ".program";

/// Write the files of the program into a folder of their own below `base`,
/// those that are not there yet. Returns that folder and the lock that keeps
/// it. The name of the folder depends on where the program lies and on what is
/// in it: another copy and another version each have their own.
fn unpack(exe: &Path, carried: &Carried, base: &Path) -> Result<(PathBuf, std::fs::File), String> {
    let own = std::fs::canonicalize(exe).unwrap_or_else(|_| exe.to_path_buf()).to_string_lossy().into_owned();
    let id = sha256_bytes(&[own.as_bytes(), &carried.sum].concat());
    let id: String = id[..8].iter().map(|b| format!("{b:02x}")).collect();
    let stem: String = exe.file_stem().unwrap_or_default().to_string_lossy().chars().take(40).collect();
    let folder = base.join(format!("{stem}-{id}"));
    let failed = |what: &Path, e: std::io::Error| format!("the files of this program cannot be written to {}: {e}", what.display());

    std::fs::create_dir_all(&folder).map_err(|e| failed(&folder, e))?;
    let owner = folder.join(OWNER);
    if std::fs::read_to_string(&owner).ok().as_ref() != Some(&own) {
        std::fs::write(&owner, &own).map_err(|e| failed(&owner, e))?;
    }
    let lock = std::fs::File::open(&owner).map_err(|e| failed(&owner, e))?;
    // A disk without locks: the folder is only less protected then.
    let _ = lock.lock_shared();

    let found = listing(&folder, &carried.files);
    let there = |f: &File| found.get(&f.name).is_some_and(|(len, time)| *len == f.len && *time == f.time());
    let mut at = carried.at;
    let mut missing = Vec::new();
    for (n, file) in carried.files.iter().enumerate() {
        if !there(file) {
            missing.push((n, file, at));
        }
        at = at.saturating_add(file.len);
    }
    if missing.is_empty() {
        return Ok((folder, lock));
    }
    forget_others(base, &folder, &own);
    let mut program = std::fs::File::open(exe).map_err(|e| format!("cannot read {}: {e}", exe.display()))?;
    // One after another: with eight threads it took five times as long on
    // Windows.
    for (n, file, at) in missing {
        write_file(&mut program, at, file, n, &folder)?;
    }
    Ok((folder, lock))
}

/// The files that lie in the folders of `files`, with one question per
/// folder: one per file takes 0.3 ms on Windows, at every start.
fn listing(folder: &Path, files: &[File]) -> std::collections::HashMap<String, (u64, std::time::SystemTime)> {
    let parents: std::collections::BTreeSet<&str> = files.iter().map(|f| f.name.rsplit_once('/').map_or("", |(d, _)| d)).collect();
    let mut found = std::collections::HashMap::new();
    for parent in parents {
        for entry in std::fs::read_dir(folder.join(parent)).into_iter().flatten().flatten() {
            let (Ok(m), Ok(name)) = (entry.metadata(), entry.file_name().into_string()) else { continue };
            if let (true, Ok(time)) = (m.is_file(), m.modified()) {
                found.insert(if parent.is_empty() { name } else { format!("{parent}/{name}") }, (m.len(), time));
            }
        }
    }
    found
}

/// Write file number `n`, which lies at `at` in the program, into `folder`.
fn write_file(program: &mut std::fs::File, at: u64, file: &File, n: usize, folder: &Path) -> Result<(), String> {
    let failed = |what: &Path, e: std::io::Error| format!("the files of this program cannot be written to {}: {e}", what.display());
    if plain_name(&file.name).as_ref() != Some(&file.name) || file.name.is_empty() {
        return Err(format!("this program is damaged: it has a file called `{}`", file.name));
    }
    let mut bytes = Vec::new();
    let read = program.seek(SeekFrom::Start(at)).and_then(|_| program.take(file.len).read_to_end(&mut bytes));
    if read.is_err() || sha256_bytes(&bytes) != file.sum {
        return Err(format!("this program is damaged: `{}` in it is not what it was", file.name));
    }
    let path = folder.join(&file.name);
    std::fs::create_dir_all(folder_of(&path)).map_err(|e| failed(&path, e))?;
    // Under another name first: a second start at the same moment must not
    // see half a file.
    let half = folder.join(format!(".half-{}-{n}", std::process::id()));
    let put = || {
        let mut f = std::fs::File::create(&half)?;
        f.write_all(&bytes)?;
        // A disk that keeps no times: the file is written at every start.
        let _ = f.set_modified(file.time());
        Ok(())
    };
    let written = put().and_then(|_| {
        std::fs::rename(&half, &path).or_else(|e| {
            // somebody made it read-only
            let mut may = std::fs::metadata(&path)?.permissions();
            if !may.readonly() {
                return Err(e);
            }
            #[allow(clippy::permissions_set_readonly_false)]
            may.set_readonly(false);
            std::fs::set_permissions(&path, may)?;
            std::fs::rename(&half, &path)
        })
    });
    if let Err(e) = written {
        let _ = std::fs::remove_file(&half);
        // the other start may have been faster and be using it
        if !std::fs::read(&path).is_ok_and(|b| sha256_bytes(&b) == file.sum) {
            return Err(failed(&path, e));
        }
    }
    Ok(())
}

/// Clear away what older versions of this program left, and what belongs to
/// programs that are gone. Not the folder of one that is running.
fn forget_others(base: &Path, now: &Path, own: &str) {
    let Ok(folders) = std::fs::read_dir(base) else { return };
    for folder in folders.flatten().map(|f| f.path()).filter(|f| f != now) {
        let Ok(owner) = std::fs::read_to_string(folder.join(OWNER)) else { continue };
        if owner != own && Path::new(&owner).exists() {
            continue;
        }
        let Ok(lock) = std::fs::File::open(folder.join(OWNER)) else { continue };
        if lock.try_lock().is_err() {
            continue;
        }
        // What tells its owner goes last: when something cannot be removed now,
        // the next start tries again.
        for inner in std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|f| f.path()) {
            if inner.is_dir() {
                let _ = std::fs::remove_dir_all(&inner);
            } else if inner.file_name().is_some_and(|n| n != OWNER) {
                let _ = std::fs::remove_file(&inner);
            }
        }
        if std::fs::read_dir(&folder).is_ok_and(|left| left.count() == 1) {
            drop(lock);
            let _ = std::fs::remove_dir_all(&folder);
        }
    }
}

// ------------------------------------------------------- which scripts go in

/// Every script that `entry` imports, and those they import, each named as
/// seen from the folder of `entry`, which comes first.
///
/// The words are read and not the syntax tree: an `import` may stand in an
/// `if` or a loop. One that never runs is taken in as well, which does no
/// harm; one that is missing would.
fn collect_scripts(entry: &Path) -> Result<Vec<(String, String)>, String> {
    let root = folder_of(entry);
    let name = entry.file_name().map(|n| n.to_string_lossy().to_string()).ok_or_else(|| format!("{} has no file name", entry.display()))?;
    let mut out: Vec<(String, String)> = Vec::new();
    // "lib/m.qu" and "lib/M.qu" are one script where they are one file. The
    // program finds it under both names, and runs it once.
    let mut seen: HashSet<(String, PathBuf)> = HashSet::new();
    let mut queue: Vec<(PathBuf, String)> = vec![(entry.to_path_buf(), name.clone())];
    while let Some((path, key)) = queue.pop() {
        let real = std::fs::canonicalize(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if !seen.insert((key.to_lowercase(), real)) {
            continue;
        }
        let src = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        qu_syntax::parse(&src).map_err(|e| format!("parse error at {key}:{}:{}: {}", e.span.line, e.span.col, e.msg))?;
        let dir = folder_of(&path);
        for w in qu_lexer::lex(&src).windows(2) {
            // `import r"x.qu"` is no import of a file, see the parser
            let (Tok::Keyword("import"), Tok::Str(imported)) = (&w[0].tok, &w[1].tok) else { continue };
            let full = dir.join(imported);
            // the same function finds it again when the program runs
            let Some(k) = Interp::bundle_key(&root, &full) else {
                return Err(format!(
                    "import \"{imported}\" in {} resolves to {}, which is not reachable \
                     from the project directory {} -- move it under the project, or \
                     build from a directory that contains both",
                    path.display(),
                    full.display(),
                    root.display()
                ));
            };
            queue.push((full, k));
        }
        out.push((key, src));
    }
    let first = out.iter().position(|(k, _)| *k == name).unwrap_or(0);
    out.swap(0, first);
    Ok(out)
}

fn folder_of(path: &Path) -> PathBuf {
    path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf()
}

// --------------------------------------------------------- which files go in

/// The files for the program: what `open_app` shows, what `program_file`
/// names, and what `--with` adds.
struct Collected {
    /// Folder of the script; the names are as seen from there.
    root: PathBuf,
    /// Never taken in: the program that is being made, when it was made before.
    not: PathBuf,
    /// The program is for a system where "A.txt" and "a.txt" are one file.
    one_case: bool,
    files: BTreeMap<String, PathBuf>,
    /// Which file on this disk a name stands for.
    real: HashMap<String, PathBuf>,
    /// One line for each thing that was taken in.
    said: Vec<String>,
    /// What may be missing when the program runs.
    notes: Vec<String>,
    /// The same for names that lie nowhere beside the script: `--with` may
    /// still bring them.
    missing: Vec<(String, String)>,
}

impl Collected {
    fn new(root: PathBuf, not: PathBuf, one_case: bool) -> Collected {
        Collected { root, not, one_case, files: BTreeMap::new(), real: HashMap::new(), said: Vec::new(), notes: Vec::new(), missing: Vec::new() }
    }

    fn note(&mut self, text: String) {
        if !self.notes.contains(&text) {
            self.notes.push(text);
        }
    }

    /// Does `path` lie in the folder of the script, also when links are followed?
    fn below(&self, path: &Path) -> bool {
        match (std::fs::canonicalize(&self.root), std::fs::canonicalize(path)) {
            (Ok(root), Ok(p)) => p.starts_with(root),
            _ => false,
        }
    }

    fn file(&mut self, name: &str, path: &Path) -> Result<(), String> {
        let real = std::fs::canonicalize(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if std::fs::canonicalize(&self.not).is_ok_and(|not| not == real) {
            if made_by_build(path) {
                return Ok(());
            }
            return Err(format!("{} goes into the program and would be replaced by it: give the program another name with -o", path.display()));
        }
        // Too long for a file system, or a name that only this one allows: said
        // now, not when the program starts on another PC.
        let long = name.split('/').any(|part| part.len() > 240);
        if plain_name(name).as_deref() != Some(name) || long {
            return Err(format!("the name of {} cannot be used in a program: {}", path.display(), if long { "it is too long" } else { "it has a `\\` in it" }));
        }
        let key = if self.one_case { name.to_lowercase() } else { name.to_string() };
        if let Some(other) = self.real.get(&key).filter(|o| **o != real) {
            let shown = |p: &Path| p.display().to_string().trim_start_matches(r"\\?\").to_string();
            return Err(format!("two files would have the name `{name}` in the program: {} and {}. Rename one of them", shown(other), shown(&real)));
        }
        self.real.insert(key, real);
        self.files.insert(name.to_string(), path.to_path_buf());
        Ok(())
    }

    /// A file, or a folder with everything in it except hidden files (which
    /// `open_app` never shows). "" is the program itself.
    fn add(&mut self, name: &str, path: &Path) -> Result<(), String> {
        let failed = |e: std::io::Error| format!("cannot read {}: {e}", path.display());
        if !std::fs::metadata(path).map_err(failed)?.is_dir() {
            return self.file(name, path);
        }
        for entry in std::fs::read_dir(path).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let inner = entry.file_name().to_string_lossy().into_owned();
            if inner.starts_with('.') || inner == "Thumbs.db" || inner == "desktop.ini" {
                continue;
            }
            // a link to a folder may lead back to this one
            if entry.file_type().map_err(failed)?.is_symlink() && entry.path().is_dir() {
                self.note(format!("{} is a link to another folder and was left out", entry.path().display()));
                continue;
            }
            self.add(&joined(name, &inner), &entry.path())?;
        }
        Ok(())
    }

    /// Take in `path` and say so as `what`.
    fn add_and_say(&mut self, what: &str, name: &str, path: &Path) -> Result<(), String> {
        let before = self.files.len();
        self.add(name, path)?;
        self.say(what, self.files.len() - before);
        // An empty folder is no file, and the program has only files.
        if path.is_dir() && !self.files.keys().any(|k| name.is_empty() || k.starts_with(&format!("{name}/"))) {
            self.note(format!("the folder `{what}` has no files and is not in the program"));
        }
        Ok(())
    }

    fn say(&mut self, what: &str, count: usize) {
        match count {
            0 => {}
            1 => self.said.push(what.to_string()),
            n => self.said.push(format!("{what} ({n} files)")),
        }
    }

    /// `--with`: a file or folder below the script keeps the name it has as
    /// seen from there, one from somewhere else its own.
    fn with(&mut self, given: &str) -> Result<(), String> {
        let path = Path::new(given);
        let real = std::fs::canonicalize(path).map_err(|e| format!("--with {given}: {e}"))?;
        let root = std::fs::canonicalize(&self.root).map_err(|e| format!("cannot read {}: {e}", self.root.display()))?;
        let name = match real.strip_prefix(&root) {
            Ok(rest) => rest.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("/"),
            Err(_) => real.file_name().ok_or_else(|| format!("--with {given}: this is a whole drive"))?.to_string_lossy().into_owned(),
        };
        self.add_and_say(given, &name, path)
    }

    /// The file or folder that `call("name")` in a script means, under the name
    /// that the script uses: on Linux "Data" is not "data".
    fn named(&mut self, call: &str, given: &str) -> Option<(String, PathBuf)> {
        let path = self.root.join(given);
        let name = plain_name(given).filter(|n| !n.is_empty());
        let why = if Path::new(given).is_absolute() {
            "names a full path, so it is not in the program"
        } else if name.is_none() && plain_name(given).is_some() {
            "names the folder of the script itself, which was left out; `--with` takes in what is needed"
        } else if !path.exists() {
            "names nothing that lies beside the script, so it is not in the program"
        } else if name.is_none() || !self.below(&path) {
            "leads out of the folder of the script, so it is not in the program"
        } else {
            return Some((name?, path));
        };
        let note = format!("{call}(\"{given}\") {why}");
        match name {
            Some(name) if !path.exists() => self.missing.push((name, note)),
            _ => self.note(note),
        }
        None
    }

    /// When everything is taken in: what is still missing.
    fn note_missing(&mut self) {
        for (name, note) in std::mem::take(&mut self.missing) {
            if !self.files.keys().any(|k| *k == name || k.starts_with(&format!("{name}/"))) {
                self.note(note);
            }
        }
    }

    /// The page `page` and the files it names, not the whole folder it lies in:
    /// that is mostly the folder of the script, with everything else in it.
    /// `site` is the folder that a name like "/style.css" is seen from.
    fn page(&mut self, page: &str, site: &str) -> Result<(), String> {
        let before = self.files.len();
        let folder = parent(page);
        let mut queue = vec![page.to_string()];
        // every window asks for it, whether the page names it or not
        let icon = joined(site, "favicon.ico");
        if self.root.join(&icon).is_file() {
            queue.push(icon);
        }
        let mut seen = HashSet::new();
        while let Some(name) = queue.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            let path = self.root.join(&name);
            self.file(&name, &path)?;
            let ending = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if !matches!(ending.as_str(), "html" | "htm" | "css" | "js" | "mjs" | "svg" | "json" | "webmanifest") {
                continue;
            }
            let text = std::fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            let mut text = String::from_utf8_lossy(&text).into_owned();
            // in a page, "a&amp;b.png" is the file "a&b.png"
            if matches!(ending.as_str(), "html" | "htm" | "svg") && text.contains('&') {
                for (written, meant) in [("&quot;", "%22"), ("&#39;", "%27"), ("&apos;", "%27"), ("&lt;", "%3C"), ("&gt;", "%3E"), ("&amp;", "&")] {
                    text = text.replace(written, meant);
                }
            }
            let mut find = |given: &str| {
                let given = given.split(['?', '#']).next().unwrap_or("");
                let given = qu_interp::serve_ops::percent_decode(given, false)?;
                let from: &[&str] = if given.starts_with('/') { &[site] } else { &[parent(&name), folder] };
                let given = given.trim_start_matches('/');
                from.iter().find_map(|f| {
                    let file = plain_name(&joined(f, given))?;
                    let inside = site.is_empty() || file.starts_with(&format!("{site}/"));
                    let path = self.root.join(&file);
                    (inside && path.is_file() && self.below(&path)).then_some(file)
                })
            };
            queue.extend(names_in(&text).iter().filter_map(|n| find(n)));
            let missing: Vec<String> = wanted_in(&text, &ending).into_iter().filter(|n| find(n).is_none()).collect();
            for m in missing {
                self.note(format!("{name} names `{m}`, which is not there"));
            }
        }
        self.say(if page.is_empty() { site } else { page }, self.files.len() - before);
        Ok(())
    }

    /// Look through the scripts for pages and files they name.
    fn from_scripts(&mut self, scripts: &[(String, String)]) -> Result<(), String> {
        let mut done = HashSet::new();
        for call in scripts.iter().flat_map(|(_, src)| calls_in(src)) {
            if !done.insert(call.clone()) {
                continue;
            }
            match call {
                Call::File(Given::Text(name)) => {
                    if let Some((plain, path)) = self.named("program_file", &name) {
                        let ending = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
                        if path.is_file() && matches!(ending.as_str(), "html" | "htm") {
                            self.page(&plain, parent(&plain))?;
                        } else {
                            self.add_and_say(&name, &plain, &path)?;
                        }
                    }
                }
                Call::File(Given::Calculated) => {
                    self.note("program_file(...) with a calculated name: only what `--with` adds is in the program".into());
                }
                Call::App(Given::Calculated, _) => {
                    self.note("open_app(...) with a calculated folder: what it shows is only in the program if `program_file` or `--with` names it".into());
                }
                Call::App(Given::Text(dir), page) => {
                    if plain_name(&dir).is_some_and(|n| n.is_empty()) {
                        self.own_page(page)?;
                    } else if let Some((name, path)) = self.named("open_app", &dir) {
                        if path.is_file() {
                            self.page(&name, parent(&name))?;
                        } else {
                            self.add_and_say(&dir, &name, &path)?;
                        }
                    }
                }
            }
        }
        self.note_reads(scripts);
        Ok(())
    }

    /// `read_csv("data.csv")` reads beside the program, wherever it lies then.
    fn note_reads(&mut self, scripts: &[(String, String)]) {
        for (call, name) in scripts.iter().flat_map(|(_, src)| reads_in(src)) {
            if Path::new(&name).is_relative() && self.root.join(&name).is_file() {
                self.note(format!("{call}(\"{name}\") reads in the folder that the program is started in; {call}(program_file(\"{name}\")) takes the file along"));
            }
        }
    }

    /// `open_app(page=...)`: a page in the folder of the script.
    fn own_page(&mut self, page: Option<Given>) -> Result<(), String> {
        let given = match page {
            None => "index.html".to_string(),
            Some(Given::Text(p)) => p,
            Some(Given::Calculated) => {
                self.note("open_app(page=...) with a calculated page: only what `--with` adds is in the program".into());
                return Ok(());
            }
        };
        let page = given.split(['?', '#']).next().unwrap_or("").trim_start_matches('/');
        let page = qu_interp::serve_ops::percent_decode(page, false).filter(|p| !p.is_empty()).unwrap_or_else(|| "index.html".into());
        match self.named("open_app", &page) {
            Some((name, path)) if path.is_dir() => self.page(&joined(&name, "index.html"), ""),
            Some((name, _)) => self.page(&name, ""),
            None => Ok(()),
        }
    }
}

fn joined(folder: &str, name: &str) -> String {
    if folder.is_empty() { name.to_string() } else { format!("{folder}/{name}") }
}

/// "a/b.css" -> "a", "b.css" -> ""
fn parent(name: &str) -> &str {
    name.rfind('/').map_or("", |i| &name[..i])
}

/// An argument: written out, or something that is only known when it runs.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Given {
    Text(String),
    Calculated,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Call {
    /// `program_file(name)`
    File(Given),
    /// `open_app(folder, page=)`
    App(Given, Option<Given>),
}

/// The calls of `open_app` and `program_file` in a script, also those in the
/// braces of a text: `"{read_text(program_file('a.txt'))}"`.
fn calls_in(src: &str) -> Vec<Call> {
    let words: Vec<Tok> = qu_lexer::lex(src).into_iter().map(|w| w.tok).collect();
    let own = defined_in(&words);
    let words: Vec<Tok> = words.into_iter().filter(|t| !matches!(t, Tok::Newline)).collect();
    let mut out = Vec::new();
    for (i, w) in words.iter().enumerate() {
        if let Tok::Str(s) = w {
            code_in(s).iter().for_each(|code| out.append(&mut calls_in(code)));
        }
        let Tok::Ident(name) = w else { continue };
        let file = match name.as_str() {
            "program_file" => true,
            "open_app" => false,
            _ => continue,
        };
        // a function of the script's own, a method of something else, or an
        // option called like that
        let before = i.checked_sub(1).map(|b| &words[b]);
        if own.contains(name) || matches!(before, Some(Tok::Op("."))) || matches!(words.get(i + 1), Some(Tok::Op("="))) {
            continue;
        }
        if words.get(i + 1) != Some(&Tok::Op("(")) {
            // `map(program_file, names)`
            out.push(if file { Call::File(Given::Calculated) } else { Call::App(Given::Calculated, None) });
            continue;
        }
        let args = arguments(&words[i + 2..]);
        let by_name = if file { "name" } else { "folder" };
        let first = args.iter().find(|a| a.0.as_deref().is_none_or(|n| n == by_name)).map(|a| a.1.clone());
        out.push(if file {
            Call::File(first.unwrap_or(Given::Calculated))
        } else {
            Call::App(first.unwrap_or(Given::Text(".".into())), args.into_iter().find(|a| a.0.as_deref() == Some("page")).map(|a| a.1))
        });
    }
    out
}

/// The files that a script reads by a name written out: `read_csv("a.csv")`.
fn reads_in(src: &str) -> Vec<(String, String)> {
    let words: Vec<Tok> = qu_lexer::lex(src).into_iter().map(|w| w.tok).collect();
    let reads = |n: &str| n.starts_with("read") || n.starts_with("load") || n == "imread";
    words
        .windows(3)
        .filter_map(|w| match w {
            [Tok::Ident(call), Tok::Op("("), name @ (Tok::Str(_) | Tok::RawStr(_))] if reads(call) => match given(std::slice::from_ref(name)) {
                Given::Text(name) => Some((call.clone(), name)),
                Given::Calculated => None,
            },
            _ => None,
        })
        .collect()
}

/// An argument as it stands in the script.
fn given(value: &[Tok]) -> Given {
    match value {
        [Tok::Str(s)] => Interp::plain_text(s).map_or(Given::Calculated, Given::Text),
        [Tok::RawStr(s)] => Given::Text(s.clone()),
        _ => Given::Calculated,
    }
}

/// The names of functions that a script defines: `function f(x)`, `f(x) = 2*x`.
fn defined_in(words: &[Tok]) -> HashSet<String> {
    let mut out = HashSet::new();
    for (i, w) in words.iter().enumerate() {
        let (Tok::Ident(name), Some(Tok::Op("("))) = (w, words.get(i + 1)) else { continue };
        let before = i.checked_sub(1).map(|b| &words[b]);
        let mut depth = 0;
        let end = words[i + 1..].iter().position(|w| {
            match w {
                Tok::Op("(") => depth += 1,
                Tok::Op(")") => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let short = matches!(before, None | Some(Tok::Newline)) && end.is_some_and(|e| words.get(i + 2 + e) == Some(&Tok::Op("=")));
        if short || before == Some(&Tok::Keyword("function")) {
            out.insert(name.clone());
        }
    }
    out
}

/// The arguments of a call whose first one begins here: name and value.
fn arguments(words: &[Tok]) -> Vec<(Option<String>, Given)> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    for (i, w) in words.iter().enumerate() {
        let end = depth == 0 && matches!(w, Tok::Op(")" | ",") | Tok::Eof);
        if end {
            let (name, value) = match &words[start..i] {
                [Tok::Ident(n), Tok::Op("="), value @ ..] => (Some(n.clone()), value),
                value => (None, value),
            };
            match value {
                [] => {}
                // `open_app(program_file("app"))`
                [Tok::Ident(f), Tok::Op("("), value @ .., Tok::Op(")")] if f == "program_file" => out.push((name, given(value))),
                value => out.push((name, given(value))),
            }
            start = i + 1;
            if !matches!(w, Tok::Op(",")) {
                break;
            }
        }
        match w {
            Tok::Op("(" | "[" | "{") => depth += 1,
            Tok::Op(")" | "]" | "}") => depth -= 1,
            _ => {}
        }
    }
    out
}

/// What stands in the braces of a text. `{{` is a brace that is meant.
fn code_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix('{') {
            rest = after;
            continue;
        }
        let mut depth = 1;
        let end = rest.char_indices().find(|(_, c)| {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let Some((end, _)) = end else { break };
        out.push(rest[..end].replace("\\\"", "\""));
        rest = &rest[end + 1..];
    }
    out
}

/// Everything in a page, a style or a script that may be the name of a file:
/// what stands in quotes or brackets, and the parts of such a list. Too many
/// do no harm, only names of files that exist are used.
fn names_in(text: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut take = |s: &str| {
        let s = s.trim().trim_matches(['"', '\'']);
        if !s.is_empty() && s.len() < 300 && !s.contains("//") && !s.contains(['\n', '\\', '{', '<']) {
            out.insert(s.to_string());
        }
    };
    for mark in ["\"", "'", "`"] {
        for piece in text.split(mark) {
            take(piece);
            // srcset="a.png 1x, b.png 2x"
            if piece.len() < 2000 && piece.contains(',') {
                piece.split([',', ' ']).for_each(&mut take);
            }
        }
    }
    text.split("url(").skip(1).filter_map(|s| s.split_once(')')).for_each(|(s, _)| take(s));
    // src=picture.png, without quotes
    text.split(['=', '>', ' ', '\n']).filter(|s| s.contains('.')).for_each(take);
    out
}

/// The names that a page or a style surely means as files: `src=`, `href=`
/// and `url(...)`.
fn wanted_in(text: &str, ending: &str) -> Vec<String> {
    let mut found: Vec<&str> = Vec::new();
    let page = matches!(ending, "html" | "htm" | "svg");
    if page {
        for mark in [" src=", " href="] {
            for piece in text.split(mark).skip(1) {
                let quote = piece.chars().next().filter(|c| matches!(c, '"' | '\''));
                found.extend(match quote {
                    Some(q) => piece[1..].split(q).next(),
                    None => piece.split([' ', '>', '\n']).next(),
                });
            }
        }
    }
    if page || ending == "css" {
        found.extend(text.split("url(").skip(1).filter_map(|s| s.split_once(')')).map(|(s, _)| s.trim().trim_matches(['"', '\''])));
    }
    let file = |s: &&str| {
        let name = s.split(['?', '#']).next().unwrap_or("");
        let last = name.rsplit('/').next().unwrap_or("");
        s.len() < 300 && last.contains('.') && !name.contains([':', '{', '$', '<', '\n', '+']) && !name.starts_with("//") && !name.starts_with("/_qu/")
    };
    found.into_iter().filter(file).map(str::to_string).collect()
}

// ------------------------------------------------------------------ building

struct Wanted {
    script: String,
    output: Option<String>,
    target: Option<String>,
    qu: Option<String>,
    console: Option<bool>,
    with: Vec<String>,
    icon: Option<String>,
    name: Option<String>,
    version: Option<String>,
}

fn read_options(args: &[String]) -> Result<Wanted, String> {
    let mut script = None;
    let mut output = None;
    let (mut console, mut with, mut icon, mut name, mut version) = (None, Vec::new(), None, None, None);
    let (mut target, mut qu) = (None, None);
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        let mut value = |what: &str| rest.next().cloned().ok_or(format!("{a} expects {what}"));
        match a.as_str() {
            "-o" | "--output" => output = Some(value("a path argument")?),
            "--with" => with.push(value("a file or a folder")?),
            "--icon" => icon = Some(value("an .ico file")?),
            "--name" => name = Some(value("the name of the program")?),
            "--version" => version = Some(value("a version like 1.2.3")?),
            "--target" => target = Some(value("a system, like linux")?),
            "--qu" => qu = Some(value("the qu program of the other system")?),
            "--console" => console = Some(true),
            "--no-console" => console = Some(false),
            flag if flag.starts_with('-') => return Err(format!("build has no option `{flag}` -- it has {OPTIONS}")),
            _ if script.is_none() => script = Some(a.clone()),
            other => return Err(format!("build makes a program of one script; `{other}` is one too many (a file for the program is added with `--with {other}`)")),
        }
    }
    let script = script.ok_or("expected a file path")?;
    // Windows shows nothing at all when the texts are too long together
    if name.as_ref().is_some_and(|n: &String| n.is_empty() || n.chars().count() > 100 || n.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || n.starts_with('.')) {
        return Err("--name expects at most 100 characters that a file name can have as well: the program's settings are kept under it".into());
    }
    Ok(Wanted { script, output, target, qu, console, with, icon, name, version })
}

/// "1.2" -> 1.2.0.0
fn version_numbers(s: &str) -> Result<[u16; 4], String> {
    let mut out = [0; 4];
    let parts: Vec<&str> = s.split('.').collect();
    let bad = || format!("--version expects one to four numbers like 1.2.3, got `{s}`");
    if parts.len() > 4 {
        return Err(bad());
    }
    for (o, p) in out.iter_mut().zip(parts) {
        *o = p.parse().map_err(|_| bad())?;
    }
    Ok(out)
}

pub fn cmd_build(args: &[String]) -> Result<(), String> {
    let want = read_options(args)?;
    let version_text = want.version.as_deref().unwrap_or("1.0.0");
    let version = version_numbers(version_text)?;
    let entry = Path::new(&want.script);
    let scripts = collect_scripts(entry)?;

    let mut program = build_target::qu_for(want.target.as_deref(), want.qu.as_deref())?;
    let system = System::of(&program);
    mark_as_built(&mut program)?;
    let shown = want.output.clone().unwrap_or_else(|| default_output(&want.script, system.map_or(cfg!(windows), System::is_windows)));
    let output = Path::new(&shown);
    let begin = want.qu.as_ref().map(PathBuf::from).or_else(|| std::env::current_exe().ok());
    may_replace(output, begin.as_deref())?;

    let linux = system.map_or(cfg!(target_os = "linux"), |s| !s.is_windows());
    let mut inside = Collected::new(folder_of(entry), output.to_path_buf(), !linux);
    inside.from_scripts(&scripts)?;
    for w in &want.with {
        inside.with(w)?;
    }
    inside.note_missing();
    let icon = find_icon(&want, entry, &mut inside)?;

    let mut size = 0;
    let mut files = Vec::new();
    for (name, path) in &inside.files {
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        size += bytes.len() as u64;
        if size > 2_000_000_000 {
            return Err("the files for the program are larger than 2 GB together, which no program can carry".into());
        }
        files.push((name.clone(), bytes));
    }

    // The name its settings and its stored pages belong to: the same in every
    // version, whatever the file is called.
    let stem = entry.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = want.name.clone().unwrap_or(stem);
    let look = pe::Look {
        icon: icon.as_ref().map(|(_, bytes)| bytes.as_slice()),
        name: &name,
        version,
        version_text,
        file: &output.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
    };
    let dressed = pe::dress(&program, &look).map_err(|e| format!("{}: {e}", icon.as_ref().map_or("the icon", |(from, _)| from)))?;
    match dressed {
        Some(new) => program = new,
        None if want.icon.is_some() || want.name.is_some() || want.version.is_some() => {
            inside.note("only a Windows program has an icon, a name and a version of its own; they were left out".into());
        }
        None => {}
    }
    let console = want.console.unwrap_or_else(|| !opens_a_window(&scripts));
    let bare = !console && qu_interp::console::without_console(&mut program);
    let head = encode(&name, &scripts, &files);
    let end = last_bytes(&head, &files);
    let parts = [&program[..]].into_iter().chain(files.iter().map(|(_, b)| &b[..])).chain([&head[..], &end[..]]);
    write_program(output, parts)?;

    // Which modules and files are inside is the one thing that tells whether
    // the program will run on another PC.
    match scripts.len() - 1 {
        0 => println!("wrote {shown}"),
        1 => println!("wrote {shown} (1 imported module bundled)"),
        n => println!("wrote {shown} ({n} imported modules bundled)"),
    }
    for s in &inside.said {
        println!("  inside: {s}");
    }
    if size >= 1_000_000 {
        println!("  files together: {:.1} MB", size as f64 / 1e6);
    }
    if let Some((from, _)) = &icon {
        println!("  icon: {from}");
    }
    let foreign = system.is_some() && system != System::here();
    if foreign || want.qu.is_some() {
        println!("  for {}", match system {
            Some(System::Windows(_)) => "Windows",
            _ => "Linux; there it needs `chmod +x` once if it was copied from Windows",
        });
    } else {
        println!("  interpreter: {}", crate::stub_profile());
    }
    if bare {
        let why = if want.console.is_some() { "" } else { ": the program opens a window of its own (--console keeps it)" };
        println!("  no console window{why}");
    }
    for n in &inside.notes {
        eprintln!("  note: {n}");
    }
    if cfg!(debug_assertions) && !foreign && want.qu.is_none() {
        // The program inherits this from whichever `qu` was on the PATH, and
        // nothing in it shows: a loop took 519 ms instead of 83 ms.
        eprintln!("  warning: this is a DEBUG build of qu, so the artifact ships a debug");
        eprintln!("           interpreter and will run markedly slower. Build with a");
        eprintln!("           release qu (bash tools/build_qu.sh) to avoid this.");
    }
    Ok(())
}

/// The icon: the one asked for, else `<script>.ico` beside the script, else
/// the `favicon.ico` of the page, which is what its window shows as well.
fn find_icon(want: &Wanted, entry: &Path, inside: &mut Collected) -> Result<Option<(String, Vec<u8>)>, String> {
    if let Some(path) = &want.icon {
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        return Ok(Some((path.clone(), bytes)));
    }
    let own = entry.with_extension("ico");
    let page = inside.files.iter().filter(|(name, _)| name.rsplit('/').next() == Some("favicon.ico"));
    let found = if own.is_file() { Some(own) } else { page.min_by_key(|(name, _)| name.matches('/').count()).map(|(_, path)| path.clone()) };
    let Some(path) = found else { return Ok(None) };
    let shown = path.display().to_string();
    // Nobody asked for this one, so one that cannot be used is no error.
    match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| pe::check_icon(&b).map(|_| b)) {
        Ok(bytes) => Ok(Some((shown, bytes))),
        Err(e) => {
            inside.note(format!("{shown} is not the icon of the program: {e}"));
            Ok(None)
        }
    }
}

/// Was this file made by `qu build`, also by one before 0.4.53?
fn made_by_build(path: &Path) -> bool {
    let mut last = [0u8; 8];
    let read = std::fs::File::open(path).and_then(|mut f| {
        f.seek(SeekFrom::End(-8))?;
        f.read_exact(&mut last)
    });
    read.is_ok() && [MAGIC, b"QUBUILD\0", b"QUBUNDL\0"].contains(&&last)
}

/// A program replaces the one that was built before, and nothing else: the
/// script or its data after `-o` is a slip, and would be lost.
fn may_replace(output: &Path, begin: Option<&Path>) -> Result<(), String> {
    let mut first = [0u8; 4];
    let read = std::fs::File::open(output).and_then(|mut f| f.read(&mut first));
    // not there, empty, or a folder, which the system refuses
    let Ok(1..) = read else { return Ok(()) };
    let begins = |with: &[u8]| first.starts_with(with);
    if !(begins(b"MZ") || begins(b"\x7fELF") || begins(&[0xcf, 0xfa, 0xed, 0xfe])) {
        return Err(format!("{} is there already and is no program, so it is not replaced: give the program another name with -o, or delete that file first", output.display()));
    }
    let same = |a: &Path, b: &Path| std::fs::canonicalize(a).ok().zip(std::fs::canonicalize(b).ok()).is_some_and(|(a, b)| a == b);
    if begin.is_some_and(|b| same(b, output)) {
        return Err(format!("{} is the `qu` that the program is made of: give the program another name with -o", output.display()));
    }
    Ok(())
}

/// How long a program that has just ended may still be held; up to 0.6 s was
/// measured with sixteen builds at once.
const WAIT_FOR_PROGRAM: std::time::Duration = std::time::Duration::from_secs(5);

/// Puts `new` in the place of `old`. Windows holds a program for a moment
/// after its end, so build, run, build again was refused now and then.
fn replace_soon(new: &Path, old: &Path) -> std::io::Result<()> {
    let start = std::time::Instant::now();
    loop {
        match std::fs::rename(new, old) {
            Err(e) if cfg!(windows) && e.kind() == std::io::ErrorKind::PermissionDenied && old.is_file() && start.elapsed() < WAIT_FOR_PROGRAM => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            done => return done,
        }
    }
}

/// Under another name first, so that a failed build leaves the old program.
fn write_program<'a>(output: &Path, parts: impl Iterator<Item = &'a [u8]>) -> Result<(), String> {
    let half = output.with_file_name(format!(".half-{}", std::process::id()));
    let done = (|| {
        let mut f = std::fs::File::create(&half)?;
        for p in parts {
            f.write_all(p)?;
        }
        drop(f);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&half)?.permissions().mode();
            std::fs::set_permissions(&half, std::fs::Permissions::from_mode(mode | 0o755))?;
        }
        replace_soon(&half, output)
    })();
    done.map_err(|e: std::io::Error| {
        let _ = std::fs::remove_file(&half);
        let running = if output.is_file() && e.kind() == std::io::ErrorKind::PermissionDenied { " -- is it still running?" } else { "" };
        format!("cannot write {}: {e}{running}", output.display())
    })
}

/// Whether a program shows a window of its own and asks nothing in the
/// console, so that the console beside it is only in the way.
fn opens_a_window(files: &[(String, String)]) -> bool {
    let scripts: Vec<Vec<Tok>> = files.iter().map(|(_, src)| qu_lexer::lex(src).into_iter().map(|w| w.tok).collect()).collect();
    // functions of the program's own with these names open no window
    let own: HashSet<String> = scripts.iter().flat_map(|words| defined_in(words)).collect();
    let mut window = false;
    for words in &scripts {
        for (i, w) in words.windows(2).enumerate() {
            let (Tok::Ident(name), Tok::Op("(")) = (&w[0], &w[1]) else { continue };
            if own.contains(name) || (i > 0 && words[i - 1] == Tok::Op(".")) {
                continue;
            }
            match name.as_str() {
                "open_app" | "Frame" => window = true,
                "read_input" => return false,
                _ => {}
            }
        }
    }
    window
}

/// `<dir>/name.qu` -> `<dir>/name.exe` for Windows, `<dir>/name` elsewhere.
fn default_output(input: &str, windows: bool) -> String {
    let p = Path::new(input);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("a");
    let base = match p.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => format!("{}/{stem}", dir.display()),
        _ => stem.to_string(),
    };
    if windows {
        format!("{base}.exe")
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("qu_build_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Windows holds a program for a moment after its end.
    #[cfg(windows)]
    #[test]
    fn a_program_that_is_still_held_is_waited_for() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = temp("held");
        let old = dir.join("tool.exe");
        put(old.clone(), "old");
        let hold = || std::fs::OpenOptions::new().read(true).share_mode(1).open(&old).unwrap();
        let held = hold();
        let wait = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            drop(held);
        });
        write_program(&old, [b"new".as_slice()].into_iter()).unwrap();
        wait.join().unwrap();
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "new");

        // One that does not let go is an error, and stays as it was.
        let held = hold();
        let why = write_program(&old, [b"third".as_slice()].into_iter()).unwrap_err();
        drop(held);
        assert!(why.contains("is it still running?"), "{why}");
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "new");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing half-written stays");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn put(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn collected(root: &Path, src: &str) -> Collected {
        let mut c = Collected::new(root.to_path_buf(), root.join("a.exe"), true);
        c.from_scripts(&[("a.qu".into(), src.into())]).unwrap();
        c.note_missing();
        c
    }

    fn names(c: &Collected) -> Vec<&str> {
        c.files.keys().map(|k| k.as_str()).collect()
    }

    #[test]
    fn a_program_with_a_window_needs_no_console() {
        let opens = |src: &str| opens_a_window(&[("a.qu".into(), src.into())]);
        assert!(opens("f = Frame(\"x\")\nf.show()"));
        assert!(opens("open_app(\"page\", api=h)"));
        assert!(!opens("# open_app(\"page\")\nprint(\"Frame(1)\")"));
        assert!(!opens("n = read_input(\"How many? \")\nf = Frame(\"x\")"));
        assert!(!opens("function Frame(x)\n    return x + 1\nend\nprint(Frame(1))"));
        assert!(!opens("Frame(x) = x + 1\nprint(Frame(1))\nm.open_app(\"x\")"));
        assert!(opens_a_window(&[("a.qu".into(), "import \"b\"".into()), ("b.qu".into(), "Frame(\"x\")".into())]));
    }

    #[test]
    fn wrong_words_on_the_command_line_are_refused() {
        let ask = |a: &[&str]| read_options(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>()).err().unwrap_or_default();
        assert!(ask(&["x.qu", "--consol"]).contains("--console"));
        assert!(ask(&["x.qu", "data.csv"]).contains("--with data.csv"));
        assert!(ask(&["x.qu", "--with"]).contains("a file or a folder"));
        assert!(ask(&[]).contains("file path"));
        assert_eq!(version_numbers("1.2").unwrap(), [1, 2, 0, 0]);
        assert!(version_numbers("1.2-beta").is_err() && version_numbers("1.2.3.4.5").is_err() && version_numbers("70000").is_err());
    }

    /// A program with those files, written the way `qu build` does it.
    fn program(exe: &Path, scripts: &[(String, String)], files: &[(String, Vec<u8>)]) -> Vec<u8> {
        let head = encode("tool", scripts, files);
        let mut bytes = b"the program itself".to_vec();
        files.iter().for_each(|(_, b)| bytes.extend_from_slice(b));
        bytes.extend_from_slice(&head);
        bytes.extend_from_slice(&last_bytes(&head, files));
        std::fs::write(exe, &bytes).unwrap();
        bytes
    }

    fn some_files() -> (Vec<(String, String)>, Vec<(String, Vec<u8>)>) {
        (
            vec![("tool.qu".to_string(), "print(1)".to_string()), ("lib/a.qu".into(), "x = 1".into())],
            vec![("app/index.html".to_string(), b"<html>".to_vec()), ("app/empty.txt".into(), vec![]), ("data.bin".into(), vec![9; 5000])],
        )
    }

    #[test]
    fn what_goes_in_comes_out() {
        let dir = temp("format");
        let exe = dir.join("tool.exe");
        let (scripts, files) = some_files();
        program(&exe, &scripts, &files);
        let got = carried(&exe).unwrap().unwrap();
        assert_eq!((&got.scripts, got.name.as_str()), (&scripts, "tool"));
        let base = dir.join("programs");
        let (folder, lock) = unpack(&exe, &got, &base).unwrap();
        for (name, bytes) in &files {
            assert_eq!(&std::fs::read(folder.join(name)).unwrap(), bytes, "{name}");
        }
        // a file that got lost or was cut off comes back, also a read-only one
        std::fs::write(folder.join("data.bin"), "x").unwrap();
        let mut may = std::fs::metadata(folder.join("data.bin")).unwrap().permissions();
        may.set_readonly(true);
        std::fs::set_permissions(folder.join("data.bin"), may).unwrap();
        std::fs::remove_file(folder.join("app/index.html")).unwrap();
        assert_eq!(unpack(&exe, &got, &base).unwrap().0, folder);
        for (name, bytes) in &files {
            assert_eq!(&std::fs::read(folder.join(name)).unwrap(), bytes, "{name}");
        }

        // The next version has its own folder. The one of this version stays as
        // long as it runs, and that of a program somewhere else always.
        let elsewhere = dir.join("elsewhere.exe");
        std::fs::write(&elsewhere, "x").unwrap();
        let other = base.join("tool-0000");
        put(other.join(OWNER), elsewhere.to_str().unwrap());
        program(&exe, &scripts, &files[..1]);
        let next = carried(&exe).unwrap().unwrap();
        let (newer, _held) = unpack(&exe, &next, &base).unwrap();
        assert!(newer != folder && newer.is_dir() && folder.join("data.bin").is_file());
        drop(lock);
        std::fs::remove_file(newer.join("app/index.html")).unwrap();
        unpack(&exe, &next, &base).unwrap();
        assert!(!folder.exists() && other.is_dir());
        // that other program is gone
        std::fs::remove_file(&elsewhere).unwrap();
        std::fs::remove_file(newer.join("app/index.html")).unwrap();
        unpack(&exe, &next, &base).unwrap();
        assert!(!other.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_damaged_program_says_so() {
        let dir = temp("damaged");
        let exe = dir.join("tool.exe");
        let (scripts, files) = some_files();
        let good = program(&exe, &scripts, &files);
        let head_at = good.len() - END as usize - encode("tool", &scripts, &files).len();
        // the list or a length: no panic, no huge memory
        for at in [head_at, head_at + 30, good.len() - 24, good.len() - 16] {
            let mut bad = good.clone();
            bad[at..at + 8].copy_from_slice(&u64::MAX.to_le_bytes());
            std::fs::write(&exe, &bad).unwrap();
            assert!(carried(&exe).unwrap_err().contains("damaged"), "{at}");
        }
        // one byte of a file: seen before anything is shown
        let mut bad = good.clone();
        bad[head_at - 1] = 8;
        std::fs::write(&exe, &bad).unwrap();
        let got = carried(&exe).unwrap().unwrap();
        assert!(unpack(&exe, &got, &dir.join("programs")).unwrap_err().contains("data.bin"));
        // a `qu` that carries nothing
        for plain in [&b"short"[..], &[7; 500]] {
            std::fs::write(&exe, plain).unwrap();
            assert!(carried(&exe).unwrap().is_none());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_program_knows_that_it_was_built() {
        assert!(!is_built());
        let mut copy = [b"MZ..".to_vec(), mark().to_vec(), b"....".to_vec()].concat();
        mark_as_built(&mut copy).unwrap();
        assert!(copy.windows(26).any(|w| w == b"[qu build layout 1: built]"));
        // not a second time: the files of that program would stay in it
        assert!(mark_as_built(&mut copy).unwrap_err().contains("plain `qu`"));
        assert!(mark_as_built(&mut b"MZ".to_vec()).unwrap_err().contains("older than 0.4.53"));
        let mut mac = [vec![0xcf, 0xfa, 0xed, 0xfe], mark().to_vec()].concat();
        let before = mac.clone();
        mark_as_built(&mut mac).unwrap();
        assert_eq!(mac, before);
    }

    #[test]
    fn the_folder_of_a_page_goes_in_without_hidden_files() {
        let dir = temp("folder");
        for f in ["app/index.html", "app/img/a b.png", "app/.git/config", "app/Thumbs.db", "secret.txt", "data/t.csv"] {
            put(dir.join(f), "x");
        }
        let c = collected(&dir, "h = r => program_file(\"data/t.csv\")\nopen_app(\"app\", api=h)");
        assert_eq!(names(&c), ["app/img/a b.png", "app/index.html", "data/t.csv"]);
        assert_eq!(c.said, ["data/t.csv", "app (2 files)"]);
        assert!(c.notes.is_empty(), "{:?}", c.notes);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_single_page_brings_the_files_it_names() {
        let dir = temp("page");
        put(dir.join("tool.html"), "<link href='css/a.css'><script src=\"a.js?v=2\"></script><img src=logo.svg><a href=\"https://x.org/secret.txt\">x</a>");
        put(dir.join("css/a.css"), "body { background: url(../bg.png) } @font-face { src: url('f.woff2') }");
        put(dir.join("a.js"), "import x from './lib/b.mjs'; fetch(`points.json`)");
        for f in ["lib/b.mjs", "points.json", "bg.png", "css/f.woff2", "logo.svg", "secret.txt", "a.qu"] {
            put(dir.join(f), "x");
        }
        let all = ["a.js", "bg.png", "css/a.css", "css/f.woff2", "lib/b.mjs", "logo.svg", "points.json", "tool.html"];
        assert_eq!(names(&collected(&dir, "open_app(\"tool.html\")")), all);
        assert_eq!(names(&collected(&dir, "open_app(api=h, page=\"tool.html?a=1\")")), all);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_page_names_files_in_every_way_a_page_can() {
        let dir = temp("names");
        put(dir.join("app/tool.html"), "<img src=\"a&amp;b.png\"><link href=\"/style.css\"><img src=\"gr%C3%BC%C3%9Fe.png\"><img src=\"gone.png\"><img src=\"{{x}}.png\"><a href=\"mailto:a@b.de\">x</a><script src=\"/_qu/app.js\"></script>");
        for f in ["app/style.css", "app/grüße.png", "app/favicon.ico", "app/other.txt", "app/a&b.png", "style.css"] {
            put(dir.join(f), "x");
        }
        let c = collected(&dir, "open_app(\"app/tool.html\")");
        assert_eq!(names(&c), ["app/a&b.png", "app/favicon.ico", "app/grüße.png", "app/style.css", "app/tool.html"]);
        assert_eq!(c.notes.len(), 1, "{:?}", c.notes);
        assert!(c.notes[0].contains("gone.png"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_call_is_read_as_the_script_means_it() {
        let text = |s: &str| Given::Text(s.into());
        let one = |src: &str| {
            let mut c = calls_in(src);
            assert_eq!(c.len(), 1, "{src}: {c:?}");
            c.remove(0)
        };
        assert_eq!(one("program_file(\"a.csv\")"), Call::File(text("a.csv")));
        assert_eq!(one("program_file(name=\"a.csv\")"), Call::File(text("a.csv")));
        assert_eq!(one("open_app(folder=\"app\")"), Call::App(text("app"), None));
        assert_eq!(one(r#"program_file("data\\a.csv")"#), Call::File(text("data\\a.csv")));
        assert_eq!(one("program_file(\"a{{1}}.csv\")"), Call::File(text("a{1}.csv")));
        assert_eq!(calls_in("open_app(program_file(\"app\"))")[0], Call::App(text("app"), None));
        assert!(calls_in("program_file(x) = x\nprogram_file(\"a.csv\")").is_empty());
        assert_eq!(one("print(\"in it: {read_text(program_file('a.csv'))}\")"), Call::File(text("a.csv")));
        assert_eq!(one("program_file(\"app\" + lang + \"/index.html\")"), Call::File(Given::Calculated));
        assert_eq!(one("program_file(\"d{n}.csv\")"), Call::File(Given::Calculated));
        assert_eq!(one("x = map(program_file, names)"), Call::File(Given::Calculated));
        assert_eq!(one("open_app()"), Call::App(text("."), None));
        assert_eq!(one("open_app(page=p)"), Call::App(text("."), Some(Given::Calculated)));
        assert_eq!(one("open_app(\n    \"app\",\n    api=r => f(r, [1, 2]),\n    page=\"b.html\")"), Call::App(text("app"), Some(text("b.html"))));
        assert!(calls_in("function program_file(x)\n    return x\nend\nm.open_app(\"x\")\n# open_app(\"y\")\nprint(\"{{open_app('z')}}\")").is_empty());
    }

    #[test]
    fn two_files_never_share_a_name() {
        let dir = temp("same");
        for f in ["in/data.csv", "other/data.csv", "in/lib/a.txt", "other/lib/A.txt"] {
            put(dir.join(f), f);
        }
        let mut c = collected(&dir.join("in"), "program_file(\"data.csv\")\nprogram_file(\"./data.csv\")\nprogram_file(\"lib\")");
        assert_eq!(names(&c), ["data.csv", "lib/a.txt"]);
        // the same file twice is no trouble
        c.with(dir.join("in/data.csv").to_str().unwrap()).unwrap();
        let why = c.with(dir.join("other/data.csv").to_str().unwrap()).unwrap_err();
        assert!(why.contains("`data.csv`") && why.contains("other"), "{why}");
        assert!(c.with(dir.join("other/lib").to_str().unwrap()).unwrap_err().contains("lib/A.txt"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_cannot_be_taken_in_is_said() {
        let dir = temp("notes");
        put(dir.join("in/a.qu"), "x");
        put(dir.join("out/index.html"), "x");
        std::fs::create_dir_all(dir.join("in/empty")).unwrap();
        let c = collected(
            &dir.join("in"),
            "open_app(folder)\nopen_app(\"gone\")\nopen_app(\"../out\")\nprogram_file(\"d_{n}.csv\")\nm.open_app(\"x\")\nopen_app(page=p)\nprogram_file(\"empty\")\nprogram_file(\".\")",
        );
        assert!(c.files.is_empty() && c.said.is_empty());
        let parts = ["calculated folder", "leads out", "calculated name", "calculated page", "`empty` has no files", "folder of the script itself", "\"gone\""];
        assert_eq!(c.notes.len(), parts.len(), "{:?}", c.notes);
        for (note, part) in c.notes.iter().zip(parts) {
            assert!(note.contains(part), "{note}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_from_elsewhere_keeps_its_own_name() {
        let dir = temp("with");
        put(dir.join("in/a.qu"), "x");
        put(dir.join("lib/pdfium.dll"), "x");
        put(dir.join("in/a.exe"), "MZ the program before 0.4.53 QUBUNDL\0");
        let mut c = collected(&dir.join("in"), "");
        let with = |c: &mut Collected, p: &str| c.with(dir.join(p).to_str().unwrap());
        with(&mut c, "lib/pdfium.dll").unwrap();
        with(&mut c, "lib").unwrap();
        assert_eq!(names(&c), ["lib/pdfium.dll", "pdfium.dll"]);
        assert!(with(&mut c, "nothing").is_err());
        // a file that --with brings is not missing
        c.from_scripts(&[("a.qu".into(), "program_file(\"pdfium.dll\")\nprogram_file(\"none.dll\")".into())]).unwrap();
        c.note_missing();
        assert!(c.notes.len() == 1 && c.notes[0].contains("none.dll"), "{:?}", c.notes);
        // everything beside the script, by its name there; the program never
        // carries itself
        with(&mut c, "in").unwrap();
        assert_eq!(names(&c), ["a.qu", "lib/pdfium.dll", "pdfium.dll"]);
        // a program from somewhere else is not lost under it
        put(dir.join("in/a.exe"), "MZ another program");
        assert!(with(&mut c, "in").unwrap_err().contains("another name"));
        let long = format!("{}.txt", "x".repeat(238));
        assert!(c.file(&long, &dir.join("in/a.qu")).unwrap_err().contains("too long"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
