//! Where a program finds its own files, and the folders of its user (v0.4.53).
//!
//! `qu build` can put files into the program it makes. When that program
//! starts, they lie in a folder of this user (`set_built`), because a page,
//! another program and a library all want real files. `program_file` finds one
//! there, or beside the script while it is still a script, so that the same
//! line works in both.
//!
//! A built program never takes a page or a file that merely lies beside it:
//! in a folder of downloads that may be anybody's. `program_folder` is there
//! for a program that wants one from its own folder.

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use super::*;

/// A program that `qu build` made.
pub struct Built {
    /// What it is called; the data of its windows and its settings belong to
    /// this name and the folder it lies in, not to one version of it.
    pub name: String,
    /// The folder with the files that it carries.
    pub files: Option<PathBuf>,
    /// Held as long as the program runs, so that a newer version of it does not
    /// clear that folder away.
    pub lock: Option<std::fs::File>,
}

static BUILT: OnceLock<Built> = OnceLock::new();

/// Said once by a built program, before its script runs.
pub fn set_built(built: Built) {
    let _ = BUILT.set(built);
}

/// `name` with forward slashes and without `.` and `..`, so "a/../b" is "b".
/// `None` when it leads out of the folder it is seen from. `qu build` names the
/// files with this function and the program finds them with it.
pub fn plain_name(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let mut parts: Vec<String> = Vec::new();
    for part in Path::new(&name).components() {
        match part {
            Component::Normal(p) => parts.push(p.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir => drop(parts.pop()?),
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

/// The file or folder `name`, when this program carries it.
fn inside(built: &Built, name: &str) -> Option<PathBuf> {
    let name = plain_name(name).filter(|n| !n.is_empty())?;
    Some(built.files.as_ref()?.join(name)).filter(|p| p.exists())
}

/// What `open_app(name, page=)` shows, and the place that the data of its
/// window belongs to when that is another one.
pub(crate) fn surface(interp: &Interp, who: &str, name: &str, page: &str) -> R<(PathBuf, Option<PathBuf>)> {
    let Some(built) = BUILT.get() else {
        // A script is started from anywhere, its surface lies beside it: looked
        // for there first, or a folder of the same name that happens to be in
        // the current one would show another program's page.
        let beside = Path::new(name).is_relative().then(|| interp.script_folder().map(|d| d.join(name))).flatten();
        return Ok((beside.filter(|p| p.exists()).unwrap_or_else(|| name.into()), None));
    };
    let home = |rest: &Path| -> R<PathBuf> { Ok(full_path(&folder(interp, who)?.join(&built.name).join(rest))) };
    if Path::new(name).is_absolute() {
        // `open_app(program_file("app"))`
        let real = |p: &Path| std::fs::canonicalize(p).ok();
        let carried = built.files.as_deref().and_then(real).zip(real(Path::new(name))).and_then(|(f, n)| n.strip_prefix(f).map(Path::to_path_buf).ok());
        return Ok((name.into(), carried.map(|rest| home(&rest)).transpose()?));
    }
    // the folder of the script itself: only the page can say whether it is there
    let own = plain_name(name).is_some_and(|n| n.is_empty());
    let found = if own {
        let page = page.split(['?', '#']).next().unwrap_or("").trim_start_matches('/');
        let page = crate::serve_ops::percent_decode(page, false).unwrap_or_default();
        inside(built, if page.is_empty() { "index.html" } else { &page }).and(built.files.clone())
    } else {
        inside(built, name)
    };
    match found {
        Some(p) => Ok((p, Some(home(Path::new(&plain_name(name).unwrap_or_default()))?))),
        None => {
            let what = if !own { name } else if page.is_empty() { "index.html" } else { page };
            e(format!(
                "{who}: there is no `{what}` in this program -- `qu build` takes it in when the name is written out, and always with `--with`. \
                 A page that lies beside the program is shown with {who}(path_join(program_folder(), \"{what}\"))"
            ))
        }
    }
}

/// `folder` the way `canonicalize` writes it, also when it does not exist:
/// as long as the one it lies in does.
fn full_path(folder: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut at = folder;
    loop {
        if let Ok(found) = std::fs::canonicalize(if at.as_os_str().is_empty() { Path::new(".") } else { at }) {
            return rest.iter().rev().fold(found, |p, part| p.join(part));
        }
        match (at.file_name(), at.parent()) {
            (Some(name), Some(up)) => {
                rest.push(name.to_os_string());
                at = up;
            }
            _ => return folder.to_path_buf(),
        }
    }
}

fn text_value(p: &Path) -> Value {
    Value::Str(p.to_string_lossy().into_owned().into())
}

/// The folder of the script or of the built program; at the prompt the
/// current one.
fn folder(interp: &Interp, who: &str) -> R<PathBuf> {
    let near = interp.script_folder().unwrap_or(Path::new("."));
    std::path::absolute(near).map_err(|err| EvalError { msg: format!("{who}: {}: {err}", near.display()) })
}

pub fn program_folder(interp: &Interp) -> R<Value> {
    folder(interp, "program_folder").map(|p| text_value(&p))
}

pub fn program_file(interp: &Interp, args: &[Value]) -> R<Value> {
    const WHO: &str = "program_file";
    let name = text_arg(args, 0)?;
    if name.is_empty() {
        return e(format!("{WHO}: give the name of a file, e.g. {WHO}(\"data/table.csv\")"));
    }
    if Path::new(&name).is_absolute() {
        return e(format!("{WHO}: `{name}` is a full path already -- give the name as seen from the script, like \"data/table.csv\""));
    }
    if let Some(built) = BUILT.get() {
        return match inside(built, &name) {
            Some(p) => Ok(text_value(&p)),
            None => e(format!(
                "{WHO}: there is no `{name}` in this program -- `qu build` takes it in when the name is written out, and always with `--with`. \
                 For a file beside the program there is program_folder()"
            )),
        };
    }
    let near = folder(interp, WHO)?;
    let full = near.join(&name);
    if !full.exists() {
        return e(format!("{WHO}: there is no `{name}` in {}", near.display()));
    }
    Ok(text_value(&std::path::absolute(&full).unwrap_or(full)))
}

const FOLDERS: &[&str] = &["home", "documents", "desktop", "downloads", "pictures", "music", "videos", "settings", "temp"];

pub fn user_folder(interp: &Interp, args: &[Value]) -> R<Value> {
    const WHO: &str = "user_folder";
    let name = match arg_get(args, 0) {
        Some(_) => text_arg(args, 0)?.to_lowercase(),
        None => "home".to_string(),
    };
    if !FOLDERS.contains(&name.as_str()) {
        return e(format!("{WHO}: there is no folder \"{name}\" -- it knows \"{}\"", FOLDERS.join("\", \"")));
    }
    if name == "temp" {
        // without the separator that Windows puts at its end
        return Ok(text_value(&std::env::temp_dir().components().collect::<PathBuf>()));
    }
    let Some(mut found) = place(&name) else {
        return e(format!("{WHO}: this system does not say where the folder \"{name}\" is"));
    };
    if name == "settings" {
        // one folder for every program, made when it is asked for
        let script = Path::new(&interp.script_name).file_stem().map(|s| s.to_string_lossy().into_owned());
        let program = BUILT.get().map(|b| b.name.clone()).or(script).filter(|s| !s.is_empty());
        found.push(program.unwrap_or_else(|| "qu".into()));
        std::fs::create_dir_all(&found).map_err(|err| EvalError { msg: format!("{WHO}: {}: {err}", found.display()) })?;
    }
    Ok(text_value(&found))
}

/// Windows is asked: the documents may lie in OneDrive or on another drive.
#[cfg(windows)]
fn place(name: &str) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: *mut std::ffi::c_void, path: *mut *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoTaskMemFree(p: *mut std::ffi::c_void);
    }
    let id = match name {
        "home" => Guid(0x5E6C858F, 0x0E22, 0x4760, [0x9A, 0xFE, 0xEA, 0x33, 0x17, 0xB6, 0x71, 0x73]),
        "documents" => Guid(0xFDD39AD0, 0x238F, 0x46AF, [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7]),
        "desktop" => Guid(0xB4BFCC3A, 0xDB2C, 0x424C, [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41]),
        "downloads" => Guid(0x374DE290, 0x123F, 0x4565, [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B]),
        "pictures" => Guid(0x33E28130, 0x4E1E, 0x4676, [0x83, 0x5A, 0x98, 0x39, 0x5C, 0x3B, 0xC3, 0xBB]),
        "music" => Guid(0x4BD8D571, 0x6D19, 0x48D3, [0xBE, 0x97, 0x42, 0x22, 0x20, 0x08, 0x0E, 0x43]),
        "videos" => Guid(0x18989B1D, 0x99B5, 0x455B, [0x84, 0x1C, 0xAB, 0x7C, 0x74, 0xE4, 0xDD, 0xFC]),
        "settings" => Guid(0x3EB685DB, 0x65F9, 0x4CF6, [0xA0, 0x3A, 0xE3, 0xEF, 0x65, 0x72, 0x9F, 0x3D]),
        _ => return None,
    };
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: `id` and `text` live through the call. The system gives a text
    // that ends with 0 (or null when it failed) and wants it back either way.
    unsafe {
        let ok = SHGetKnownFolderPath(&id, 0, std::ptr::null_mut(), &mut text) >= 0 && !text.is_null();
        let found = ok.then(|| {
            let len = (0..).take_while(|&i| *text.add(i) != 0).count();
            PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(text, len)))
        });
        CoTaskMemFree(text.cast());
        found
    }
}

#[cfg(not(windows))]
fn place(name: &str) -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = var("HOME")?;
    if name == "home" {
        return Some(home);
    }
    if cfg!(target_os = "macos") {
        return Some(home.join(match name {
            "documents" => "Documents",
            "desktop" => "Desktop",
            "downloads" => "Downloads",
            "pictures" => "Pictures",
            "music" => "Music",
            "videos" => "Movies",
            "settings" => "Library/Application Support",
            _ => return None,
        }));
    }
    let config = var("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    if name == "settings" {
        return Some(config);
    }
    let list = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    Some(named_in(&list, name, &home).unwrap_or_else(|| {
        home.join(match name {
            "documents" => "Documents",
            "desktop" => "Desktop",
            "downloads" => "Downloads",
            "pictures" => "Pictures",
            "music" => "Music",
            _ => "Videos",
        })
    }))
}

/// The folder of that name in `user-dirs.dirs`, where a Linux desktop writes
/// what its folders are called: `XDG_DOCUMENTS_DIR="$HOME/Dokumente"`.
#[cfg(any(not(windows), test))]
fn named_in(list: &str, name: &str, home: &Path) -> Option<PathBuf> {
    let key = match name {
        "downloads" => "XDG_DOWNLOAD_DIR".to_string(),
        n => format!("XDG_{}_DIR", n.to_uppercase()),
    };
    let value = list.lines().find_map(|l| l.trim().strip_prefix(&key)?.trim_start().strip_prefix('='))?;
    let value = value.trim().trim_matches('"');
    match value.strip_prefix("$HOME") {
        Some(rest) => Some(home.join(rest.trim_start_matches('/'))),
        None => value.starts_with('/').then(|| PathBuf::from(value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_never_leaves_the_folder_of_the_program() {
        let plain = |s: &str| plain_name(s);
        assert_eq!(plain("data/a.csv").unwrap(), "data/a.csv");
        assert_eq!(plain("./data\\a.csv").unwrap(), "data/a.csv");
        assert_eq!(plain("lib/../data//a.csv").unwrap(), "data/a.csv");
        assert_eq!(plain(".").unwrap(), "");
        for out in ["../a.csv", "data/../../a.csv", "/etc/passwd"] {
            assert_eq!(plain(out), None, "{out}");
        }
        if cfg!(windows) {
            assert_eq!(plain("C:\\a.csv"), None);
            assert_eq!(plain("C:a.csv"), None);
        }
    }

    #[test]
    fn a_folder_that_is_not_there_is_written_like_one_that_is() {
        let dir = std::env::temp_dir().join(format!("qu_program_ops_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("in/data")).unwrap();
        let there = full_path(&dir.join("in/data"));
        std::fs::rename(dir.join("in/data"), dir.join("in/other")).unwrap();
        assert_eq!(full_path(&dir.join("in/data")), there);
        assert_eq!(full_path(&dir.join("in/./data")), there);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_linux_desktop_says_what_its_folders_are_called() {
        let list = "# comment\nXDG_DESKTOP_DIR=\"$HOME/Schreibtisch\"\nXDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\nXDG_DOCUMENTS_DIR=\"/data/docs\"\n";
        let home = Path::new("/home/a");
        assert_eq!(named_in(list, "desktop", home), Some("/home/a/Schreibtisch".into()));
        assert_eq!(named_in(list, "downloads", home), Some("/home/a/Downloads".into()));
        assert_eq!(named_in(list, "documents", home), Some("/data/docs".into()));
        assert_eq!(named_in(list, "music", home), None);
    }
}
