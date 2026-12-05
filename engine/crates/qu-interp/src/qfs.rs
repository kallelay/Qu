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
//! WHAT IS DELIBERATELY NOT TRANSLATED:
//!
//! * `/tmp` (and `/usr`, `/home`, ...). In Git-Bash `/tmp` is a folder inside
//!   the MSYS install, in Cygwin another one, in WSL a Linux directory, and
//!   to Windows itself it is `\tmp` on the current drive. Four tools, four
//!   answers: there is no "right" one to pick, and guessing would silently
//!   write a file to a place the user is not looking at. Scripts that want a
//!   scratch folder should use `getenv("TEMP")` or a relative path.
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

/// [`normalize_os_path_for`] for the OS this build runs on.
pub fn normalize_os_path(p: &str) -> Cow<'_, str> {
    normalize_os_path_for(p, cfg!(windows))
}

/// A `Path` view of the same thing; a path that is not valid UTF-8 cannot
/// be a script's string and is passed through unchanged.
fn norm(p: &Path) -> Cow<'_, Path> {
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
    norm(p.as_ref()).into_owned()
}

pub fn read(p: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    std::fs::read(norm(p.as_ref()))
}
pub fn read_to_string(p: impl AsRef<Path>) -> io::Result<String> {
    std::fs::read_to_string(norm(p.as_ref()))
}
pub fn write(p: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    std::fs::write(norm(p.as_ref()), contents)
}
pub fn create_dir(p: impl AsRef<Path>) -> io::Result<()> {
    std::fs::create_dir(norm(p.as_ref()))
}
pub fn create_dir_all(p: impl AsRef<Path>) -> io::Result<()> {
    std::fs::create_dir_all(norm(p.as_ref()))
}
pub fn remove_file(p: impl AsRef<Path>) -> io::Result<()> {
    std::fs::remove_file(norm(p.as_ref()))
}
pub fn remove_dir(p: impl AsRef<Path>) -> io::Result<()> {
    std::fs::remove_dir(norm(p.as_ref()))
}
pub fn remove_dir_all(p: impl AsRef<Path>) -> io::Result<()> {
    std::fs::remove_dir_all(norm(p.as_ref()))
}
pub fn metadata(p: impl AsRef<Path>) -> io::Result<Metadata> {
    std::fs::metadata(norm(p.as_ref()))
}
pub fn read_dir(p: impl AsRef<Path>) -> io::Result<ReadDir> {
    std::fs::read_dir(norm(p.as_ref()))
}
pub fn canonicalize(p: impl AsRef<Path>) -> io::Result<PathBuf> {
    std::fs::canonicalize(norm(p.as_ref()))
}
pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    std::fs::rename(norm(from.as_ref()), norm(to.as_ref()))
}
pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<u64> {
    std::fs::copy(norm(from.as_ref()), norm(to.as_ref()))
}
/// `File::open`.
pub fn file_open(p: impl AsRef<Path>) -> io::Result<File> {
    File::open(norm(p.as_ref()))
}
/// `File::create`.
pub fn file_create(p: impl AsRef<Path>) -> io::Result<File> {
    File::create(norm(p.as_ref()))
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
pub struct OpenOptions(std::fs::OpenOptions);

impl OpenOptions {
    pub fn new() -> Self {
        OpenOptions(std::fs::OpenOptions::new())
    }
    pub fn read(&mut self, v: bool) -> &mut Self {
        self.0.read(v);
        self
    }
    pub fn write(&mut self, v: bool) -> &mut Self {
        self.0.write(v);
        self
    }
    pub fn append(&mut self, v: bool) -> &mut Self {
        self.0.append(v);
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
        self.0.open(norm(p.as_ref()))
    }
}

impl Default for OpenOptions {
    fn default() -> Self {
        Self::new()
    }
}
