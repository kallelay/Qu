//! `qfs` -- the one door every builtin's file access goes through.
//!
//! WHY IT EXISTS. A path string in a Qu script reaches the operating system
//! from hundreds of call sites (`savefig`, `read_csv`, `copy_file`, `glob`,
//! ...). There used to be no single place that turned a script's string into
//! a path, so a convention such as Git-Bash's `/c/Users/me` (which Windows
//! does not understand) could only be fixed by touching every call site, and
//! the next convention would have meant doing it all again.
//!
//! These functions have the same names, arguments and results as their
//! `std::fs` namesakes. The only thing each one adds is a call to
//! [`normalize_os_path`] on its path arguments before handing them to the OS.
//! Nothing else about the behaviour, the errors or the return values differs,
//! which is what keeps the mechanical `std::fs::x` -> `crate::qfs::x`
//! replacement across the interpreter reviewable.
//!
//! WHAT IS TRANSLATED (Windows only; every other OS gets the string back
//! untouched):
//!
//! | script writes          | the OS is asked for |
//! |------------------------|---------------------|
//! | `/c/Users/x`           | `C:/Users/x`        |
//! | `/cygdrive/c/Users/x`  | `C:/Users/x`        |
//! | `//c/Users/x`          | `C:/Users/x`        |
//! | `/c`, `/c/`            | `C:/`               |
//!
//! The drive is one ASCII letter followed by `/` or the end of the string,
//! so `/cx` and `/cygdriveX/..` are ordinary names. Relative paths,
//! `C:/..`, `C:\..`, `\\server\share` and `\\?\C:\..` are returned as they
//! came.
//!
//! On every system a path may begin with a folder of the user (v0.4.54):
//! `~/x`, `documents:/x`, `temp:/x`, with the names of `user_folder`.
//!
//! WHAT IS DELIBERATELY NOT TRANSLATED:
//!
//! * `/tmp` (and `/usr`, `/home`, ...). In Git-Bash `/tmp` is a folder inside
//!   the MSYS install, in Cygwin another one, in WSL a Linux directory, and
//!   to Windows itself it is `\tmp` on the current drive. Four tools, four
//!   answers: there is no "right" one to pick, and guessing would silently
//!   write a file to a place the user is not looking at. Scripts that want a
//!   scratch folder should use `temp:/` or a relative path.
//! * `/mnt/c/...`. That is WSL's mount point, and a Qu running inside WSL is
//!   the Linux build, where `/mnt/c` is already real. A Windows build that is
//!   handed `/mnt/c/x` was not given a path from any shell it can see.
//! * Anything the script prints or returns. A path string is translated at
//!   the moment it is handed to the OS, never in the value the script holds,
//!   so `print(p)` shows what was typed and `p == "/c/x"` stays true.

use std::borrow::Cow;
use std::fs::{File, Metadata, ReadDir};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::compare::Watch;

/// The pure mapping, with the platform passed in so it can be tested on
/// every OS. See the module comment for the table.
pub fn normalize_os_path_for(p: &str, windows: bool) -> Cow<'_, str> {
    if !windows {
        return Cow::Borrowed(p);
    }
    let rest = if let Some(r) = p.strip_prefix("/cygdrive/") {
        r
    } else if let Some(r) = p.strip_prefix("//") {
        r
    } else if let Some(r) = p.strip_prefix('/') {
        r
    } else {
        return Cow::Borrowed(p);
    };
    let mut it = rest.chars();
    let Some(letter) = it.next() else { return Cow::Borrowed(p) };
    if !letter.is_ascii_alphabetic() {
        return Cow::Borrowed(p);
    }
    let after = it.as_str();
    if !after.is_empty() && !after.starts_with('/') {
        return Cow::Borrowed(p);
    }
    // `/c` alone is the drive's root; `/c/x` keeps its tail as typed.
    let tail = if after.is_empty() { "/" } else { after };
    Cow::Owned(format!("{}:{}", letter.to_ascii_uppercase(), tail))
}

/// [`normalize_os_path_for`] for the OS this build runs on, and the folders of
/// the user (v0.4.54): `~/x`, `documents:/x`.
pub fn normalize_os_path(p: &str) -> Cow<'_, str> {
    match in_user_folder(p) {
        Some(full) => Cow::Owned(full),
        None => normalize_os_path_for(p, cfg!(windows)),
    }
}

/// The name of a folder that `user_folder` knows, and what follows it. `~` is
/// the one of the user, as in every shell. `C:` is a drive, `http:` no folder.
fn named_folder(p: &str) -> Option<(&str, &str)> {
    let (name, rest) = match p.strip_prefix('~') {
        Some(rest) => ("home", rest),
        None => p.split_once(':').filter(|(name, _)| name.len() > 1)?,
    };
    (rest.is_empty() || rest.starts_with(['/', '\\'])).then(|| (name, rest.trim_start_matches(['/', '\\'])))
}

fn in_user_folder(p: &str) -> Option<String> {
    let (name, rest) = named_folder(p)?;
    let mut full = crate::program_ops::folder_in_path(name)?;
    if !rest.is_empty() {
        full.push(rest);
    }
    Some(full.to_string_lossy().into_owned())
}

/// Does the path begin in a folder of the user, so that it leads to the same
/// place from everywhere?
pub fn is_in_user_folder(p: &str) -> bool {
    named_folder(p).is_some_and(|(name, _)| crate::program_ops::is_folder(name))
}

/// A `Path` view of the same thing; a path that is not valid UTF-8 cannot
/// be a script's string and is passed through unchanged.
fn norm(p: &Path) -> Cow<'_, Path> {
    if elsewhere(p).is_err() {
        // No file has such a name, so nothing is asked of the other computer.
        return Cow::Owned(PathBuf::from("\0"));
    }
    match p.to_str() {
        Some(s) => match normalize_os_path(s) {
            Cow::Borrowed(_) => Cow::Borrowed(p),
            Cow::Owned(o) => Cow::Owned(PathBuf::from(o)),
        },
        None => Cow::Borrowed(p),
    }
}

/// An owned, translated path for the places that need a `Path`/`PathBuf`
/// (`.exists()`, `.is_dir()`, `.parent()`, handing to another crate).
pub fn path(p: impl AsRef<Path>) -> PathBuf {
    match may_open(p.as_ref()) {
        Ok(()) => norm(p.as_ref()).into_owned(),
        Err(_) => PathBuf::from("\0"),
    }
}

/// Say what a path that leads nowhere may have meant: a file inside the
/// program (see `qu build`), or a folder of the user.
fn explained<T>(p: &Path, got: io::Result<T>) -> io::Result<T> {
    got.map_err(|err| {
        if let Some(name) = (err.kind() == io::ErrorKind::NotFound).then(|| crate::program_ops::carried(p)).flatten() {
            return io::Error::new(err.kind(), format!("{err} -- it is inside this program, where program_file(\"{name}\") finds it"));
        }
        // "document:/x"; not "http://x"
        match p.to_str().and_then(named_folder) {
            Some((name, rest)) if !crate::program_ops::is_folder(name) && !p.to_string_lossy().contains("://") && name.chars().all(char::is_alphabetic) && !rest.is_empty() => {
                io::Error::new(err.kind(), format!("{err} -- the folders that a path can begin with are ~/, {}", crate::program_ops::folder_starts()))
            }
            _ => err,
        }
    })
}

pub fn read(p: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    may_open(p.as_ref())?;
    explained(p.as_ref(), std::fs::read(norm(p.as_ref())))
}
pub fn read_to_string(p: impl AsRef<Path>) -> io::Result<String> {
    may_open(p.as_ref())?;
    explained(p.as_ref(), std::fs::read_to_string(norm(p.as_ref())))
}
pub fn write(p: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    may_write()?;
    explained(p.as_ref(), std::fs::write(norm(p.as_ref()), contents))
}
/// For a file of our own that is gone after the call, such as the script a
/// second program is started with: it is not the script that writes it.
pub(crate) fn write_scratch(p: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    std::fs::write(p, contents)
}

thread_local! {
    static CLOSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While this lives, nothing on this thread is written, moved or deleted
/// through this module. `--sandbox` and `--dry-run` know the functions that
/// write from lists; this is for the one that is missing there.
pub(crate) struct Closed(bool);

pub(crate) fn write_nothing() -> Closed {
    Closed(CLOSED.replace(true))
}

impl Drop for Closed {
    fn drop(&mut self) {
        CLOSED.set(self.0);
    }
}

thread_local! {
    static OFFLINE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While this lives, no builtin on this thread reaches another computer or
/// opens a window: what `--sandbox` promises, asked where the connection is
/// made. The list of refused functions alone let `StreamURL` through.
pub(crate) struct Offline(bool);

pub(crate) fn stay_here() -> Offline {
    Offline(OFFLINE.replace(true))
}

impl Drop for Offline {
    fn drop(&mut self) {
        OFFLINE.set(self.0);
    }
}

/// The address for a listener that other computers may reach. With
/// `QU_LISTEN_LOCAL=1` it is the one of this PC only: the tests of Qu set it,
/// because Windows asks about the firewall for every new program that listens
/// on all addresses, and each build of a test is a new program.
pub(crate) fn every_address() -> &'static str {
    match std::env::var("QU_LISTEN_LOCAL") {
        Ok(v) if v != "0" && !v.is_empty() => "127.0.0.1",
        _ => "0.0.0.0",
    }
}

/// To be asked before every connection, listening port and window.
pub(crate) fn may_connect(who: &str) -> Result<(), super::EvalError> {
    if OFFLINE.get() {
        return Err(super::EvalError { msg: format!("sandbox: '{who}' is disabled in sandboxed execution") });
    }
    Ok(())
}

/// `\\\\server\\share\\x` asks another computer, and the name itself can carry
/// data to it. On Windows `//server/share/x` is the same.
fn elsewhere(p: &Path) -> io::Result<()> {
    if cfg!(windows) && OFFLINE.get() {
        let s = p.to_string_lossy();
        let s = normalize_os_path(&s);
        let slash = |c: Option<char>| matches!(c, Some('/' | '\\'));
        let mut c = s.chars();
        if slash(c.next()) && slash(c.next()) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "with --sandbox no path that begins with two slashes is opened: it can lead to another computer"));
        }
    }
    Ok(())
}

thread_local! {
    static WATCH: std::cell::RefCell<Option<Arc<Watch>>> = const { std::cell::RefCell::new(None) };
}

/// While this lives, `qu compare` is told which files are opened on this
/// thread, and can refuse one.
pub(crate) struct Watched(Option<Arc<Watch>>);

pub(crate) fn watched(by: Arc<Watch>) -> Watched {
    Watched(WATCH.replace(Some(by)))
}

impl Drop for Watched {
    fn drop(&mut self) {
        WATCH.replace(self.0.take());
    }
}

/// To be asked before a file or folder is opened for reading.
pub(crate) fn may_open(p: &Path) -> io::Result<()> {
    elsewhere(p)?;
    let Some(watch) = WATCH.with_borrow(Clone::clone) else { return Ok(()) };
    match std::fs::canonicalize(norm(p)) {
        Ok(file) if !watch.reads(&file) => Err(io::Error::new(io::ErrorKind::PermissionDenied, "the new version may read only the files that the old one reads")),
        _ => Ok(()),
    }
}

pub(crate) fn may_write() -> io::Result<()> {
    if CLOSED.get() {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "with --sandbox or --dry-run no file is written"));
    }
    Ok(())
}

/// Replace the file at `p` with `bytes` so that it is always either the old
/// content or the new: the bytes go to a temporary file beside it, which is
/// then renamed over it. A link keeps pointing at the same file, and
/// something that is not a regular file (a device) is written to directly.
pub fn write_replacing(p: impl AsRef<Path>, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write as _;
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    may_write()?;
    let mut target = path(p);
    let mut permissions = None;
    match std::fs::metadata(&target) {
        Ok(m) if m.is_file() => {
            permissions = Some(m.permissions());
            if std::fs::symlink_metadata(&target)?.file_type().is_symlink() {
                target = std::fs::canonicalize(&target)?;
            }
        }
        Ok(_) => return std::fs::write(&target, bytes),
        Err(_) => {}
    }
    if permissions.as_ref().is_some_and(|p| p.readonly()) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only"));
    }
    let Some(name) = target.file_name() else { return std::fs::write(&target, bytes) };
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = target.with_file_name(format!(".{}.{}.{nanos}.{serial}.tmp", name.to_string_lossy(), std::process::id()));
    let result = (|| {
        let mut h = File::create(&tmp)?;
        h.write_all(bytes)?;
        h.sync_all()?;
        drop(h);
        if let Some(p) = permissions {
            std::fs::set_permissions(&tmp, p)?;
        }
        std::fs::rename(&tmp, &target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

pub fn create_dir(p: impl AsRef<Path>) -> io::Result<()> {
    may_write()?;
    std::fs::create_dir(norm(p.as_ref()))
}
pub fn create_dir_all(p: impl AsRef<Path>) -> io::Result<()> {
    may_write()?;
    std::fs::create_dir_all(norm(p.as_ref()))
}
pub fn remove_file(p: impl AsRef<Path>) -> io::Result<()> {
    may_write()?;
    std::fs::remove_file(norm(p.as_ref()))
}
pub fn remove_dir(p: impl AsRef<Path>) -> io::Result<()> {
    may_write()?;
    std::fs::remove_dir(norm(p.as_ref()))
}
pub fn remove_dir_all(p: impl AsRef<Path>) -> io::Result<()> {
    may_write()?;
    std::fs::remove_dir_all(norm(p.as_ref()))
}
pub fn metadata(p: impl AsRef<Path>) -> io::Result<Metadata> {
    elsewhere(p.as_ref())?;
    std::fs::metadata(norm(p.as_ref()))
}
/// `metadata` of a link itself, not of what it leads to.
pub fn symlink_metadata(p: impl AsRef<Path>) -> io::Result<Metadata> {
    elsewhere(p.as_ref())?;
    std::fs::symlink_metadata(norm(p.as_ref()))
}
pub fn read_dir(p: impl AsRef<Path>) -> io::Result<ReadDir> {
    may_open(p.as_ref())?;
    std::fs::read_dir(norm(p.as_ref()))
}
pub fn canonicalize(p: impl AsRef<Path>) -> io::Result<PathBuf> {
    elsewhere(p.as_ref())?;
    std::fs::canonicalize(norm(p.as_ref()))
}
pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    may_write()?;
    std::fs::rename(norm(from.as_ref()), norm(to.as_ref()))
}
pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<u64> {
    may_write()?;
    std::fs::copy(norm(from.as_ref()), norm(to.as_ref()))
}
/// `File::open`.
pub fn file_open(p: impl AsRef<Path>) -> io::Result<File> {
    may_open(p.as_ref())?;
    explained(p.as_ref(), File::open(norm(p.as_ref())))
}
/// `File::create`.
pub fn file_create(p: impl AsRef<Path>) -> io::Result<File> {
    may_write()?;
    explained(p.as_ref(), File::create(norm(p.as_ref())))
}
pub fn exists(p: impl AsRef<Path>) -> bool {
    norm(p.as_ref()).exists()
}
pub fn is_file(p: impl AsRef<Path>) -> bool {
    norm(p.as_ref()).is_file()
}
pub fn is_dir(p: impl AsRef<Path>) -> bool {
    norm(p.as_ref()).is_dir()
}

/// `std::fs::OpenOptions` with `open` translating its path.
#[derive(Clone, Debug)]
pub struct OpenOptions(std::fs::OpenOptions, bool);

impl OpenOptions {
    pub fn new() -> Self {
        OpenOptions(std::fs::OpenOptions::new(), false)
    }
    pub fn read(&mut self, v: bool) -> &mut Self {
        self.0.read(v);
        self
    }
    pub fn write(&mut self, v: bool) -> &mut Self {
        self.0.write(v);
        self.1 |= v;
        self
    }
    pub fn append(&mut self, v: bool) -> &mut Self {
        self.0.append(v);
        self.1 |= v;
        self
    }
    pub fn truncate(&mut self, v: bool) -> &mut Self {
        self.0.truncate(v);
        self
    }
    pub fn create(&mut self, v: bool) -> &mut Self {
        self.0.create(v);
        self
    }
    pub fn create_new(&mut self, v: bool) -> &mut Self {
        self.0.create_new(v);
        self
    }
    pub fn open(&self, p: impl AsRef<Path>) -> io::Result<File> {
        if self.1 {
            may_write()?;
        }
        may_open(p.as_ref())?;
        self.0.open(norm(p.as_ref()))
    }
}

impl Default for OpenOptions {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------
// Transparent reading (v0.4.25): `read_all_text`, `read_csv`, `load` and
// `read_mat` read a compressed file or an archive member as if it were
// the plain file.
//
//   x.csv.gz  x.csv.zst  x.csv.xz  x.csv.bz2  x.csv.br
//       exactly ONE compression suffix is stripped and decoded;
//   zip://a.zip!/inner/data.csv
//       one member of a zip (or any archive `list_archive` understands).
//
// `x.tar.gz` is an archive, not a compressed file, and is refused here
// with the name of the function that unpacks it. The decompressed size is
// capped at 1 GiB; for more, `gunzip(file=..., max_uncompressed_bytes=...)`
// first.
// ---------------------------------------------------------------------

fn invalid(msg: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

/// Like [`read`], but understands compressed suffixes and `zip://` paths.
pub fn read_auto(p: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let p = p.as_ref();
    let s = match p.to_str() {
        Some(s) => s,
        None => return read(p),
    };
    if let Some(rest) = s.strip_prefix("zip://") {
        let Some((archive, member)) = rest.split_once("!/") else {
            return Err(invalid(format!(
                "`{s}` is not a member path; write it as zip://archive.zip!/folder/member.csv (the `!/` separates the archive from the member)"
            )));
        };
        let ap = path(archive);
        let mut ar = qu_archive::Archive::open(&ap, archive, qu_archive::ReadOpts::default()).map_err(invalid)?;
        let (_, bytes) = ar.read_member(Some(member)).map_err(invalid)?;
        return Ok(bytes);
    }
    let lower = s.to_ascii_lowercase();
    let Some(ext_codec) = qu_archive::codec_of_ext(&lower) else { return read(p) };
    if lower.ends_with(".tar.gz") || lower.ends_with(".tar.bz2") || lower.ends_with(".tar.xz") || lower.ends_with(".tar.zst") || lower.ends_with(".tar.br") {
        return Err(invalid(format!(
            "`{s}` is a compressed tar ARCHIVE, not one compressed file; look inside with list_archive(\"{s}\"), read one member with read_entry(\"{s}\", \"name\", as=\"text\"), or unpack it with extract(\"{s}\", \"out/\")"
        )));
    }
    let raw = read(p)?;
    let codec = match qu_archive::Codec::from_magic(&raw) {
        Some(m) => {
            if m != ext_codec {
                eprintln!(
                    "warning: {} contains a {} stream, read as {}",
                    p.file_name().and_then(|n| n.to_str()).unwrap_or(s),
                    m.long_name(),
                    m.name()
                );
            }
            m
        }
        None if ext_codec == qu_archive::Codec::Brotli => ext_codec,
        None => {
            return Err(invalid(format!(
                "`{s}` ends in .{} but its bytes are not a compressed stream (it may be plain text with a wrong name, or damaged); \
                 rename it, or read it with a name that does not end in a compression suffix",
                ext_codec.ext()
            )))
        }
    };
    qu_archive::codec::decompress_bytes(codec, &raw, 1 << 30).map_err(invalid)
}

/// Like [`read_to_string`], through [`read_auto`].
pub fn read_to_string_auto(p: impl AsRef<Path>) -> io::Result<String> {
    let b = read_auto(p)?;
    String::from_utf8(b).map_err(|e| invalid(format!("stream did not contain valid UTF-8 (first bad byte at offset {})", e.utf8_error().valid_up_to())))
}
