//! `pick_file` and `pick_folder` (v0.4.52): the system's own dialogs.
//!
//! Windows: the common item dialog, called directly. macOS: `choose file` of
//! AppleScript. Elsewhere: `zenity`, or `kdialog` when there is none. A page
//! shown with `open_app` can ask its Qu program for a path this way, which a
//! browser alone never tells it.

use std::path::{Path, PathBuf};

use super::*;
use crate::serve_ops::{check_options, flag, text};

/// What the dialog asks for.
pub(crate) struct Ask {
    pub title: Option<String>,
    /// Endings without the dot; empty = all files.
    pub types: Vec<String>,
    pub folder: Option<PathBuf>,
    /// Suggested file name.
    pub name: Option<String>,
    pub save: bool,
    pub many: bool,
    pub directory: bool,
    /// The window the dialog belongs to and lies in front of; 0 = none.
    pub owner: isize,
}

pub fn pick_file(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const WHO: &str = "pick_file";
    check_options(WHO, style, &["title", "types", "folder", "name", "save", "many"])?;
    if arg_get(args, 0).is_some() {
        return e(format!("{WHO}: everything is named, e.g. {WHO}(types=\"csv\", title=\"Measurement\")"));
    }
    let save = flag(WHO, style, "save")?;
    let many = flag(WHO, style, "many")?;
    if save && many {
        return e(format!("{WHO}: save=true asks for one file; leave out many="));
    }
    let ask = Ask {
        title: text(WHO, style, "title")?,
        types: match style_entry(style, "types") {
            None => Vec::new(),
            Some((_, v)) => types(v)?,
        },
        folder: folder(WHO, style)?,
        name: text(WHO, style, "name")?,
        save,
        many,
        directory: false,
        owner: owner(interp),
    };
    let got = show(interp, WHO, ask)?;
    if many {
        return Ok(Value::List(Arc::new(got.into_iter().map(path_value).collect())));
    }
    Ok(got.into_iter().next().map_or(Value::Nothing, path_value))
}

pub fn pick_folder(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const WHO: &str = "pick_folder";
    check_options(WHO, style, &["title", "folder"])?;
    if arg_get(args, 0).is_some() {
        return e(format!("{WHO}: everything is named, e.g. {WHO}(title=\"Results go to\")"));
    }
    let ask = Ask {
        title: text(WHO, style, "title")?,
        types: Vec::new(),
        folder: folder(WHO, style)?,
        name: None,
        save: false,
        many: false,
        directory: true,
        owner: owner(interp),
    };
    Ok(show(interp, WHO, ask)?.into_iter().next().map_or(Value::Nothing, path_value))
}

fn path_value(p: PathBuf) -> Value {
    Value::Str(p.to_string_lossy().into_owned().into())
}

fn owner(interp: &Interp) -> isize {
    interp.server.as_ref().map_or(0, |live| crate::app_window::front_window(live.browser))
}

/// `"csv"`, `".csv"`, `"*.csv"` or a list of them.
fn types(v: &Value) -> R<Vec<String>> {
    let one = |v: &Value| match v {
        Value::Str(s) => {
            let t = s.trim_start_matches('*').trim_start_matches('.').to_string();
            if t.is_empty() || !t.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '+')) {
                return e(format!("pick_file: `{s}` is not a file ending such as \"csv\""));
            }
            Ok(t)
        }
        other => e(format!("pick_file: types= is \"csv\" or [\"csv\", \"txt\"], found {}", other.type_name())),
    };
    match v {
        Value::List(items) => items.iter().map(one).collect(),
        v => Ok(vec![one(v)?]),
    }
}

fn folder(who: &str, style: &[(String, Value)]) -> R<Option<PathBuf>> {
    let Some(name) = text(who, style, "folder")? else { return Ok(None) };
    let name = crate::qfs::normalize_os_path(&name);
    let full = std::path::absolute(&*name).unwrap_or_else(|_| PathBuf::from(&*name));
    if !full.is_dir() {
        return e(format!("{who}: folder=\"{name}\" is not a folder"));
    }
    Ok(Some(full))
}

/// Show it and wait. No path: it was cancelled.
fn show(interp: &mut Interp, who: &str, mut ask: Ask) -> R<Vec<PathBuf>> {
    if interp.nobody_to_ask {
        // It would wait for ever, as in a notebook that runs by itself.
        return e(format!("{who}: this program runs without a user who could choose; write the path into the program"));
    }
    interp.drain_out(true);
    loop {
        let got = dialog::show(&ask).map_err(|m| EvalError { msg: format!("{who}: {m}") })?;
        let full: Vec<PathBuf> = got.iter().map(|p| with_ending(p.clone(), &ask)).collect();
        // The dialog asked before overwriting "result", but not "result.csv".
        if full == got || !full.iter().any(|p| p.exists()) {
            return Ok(full);
        }
        ask.name = full[0].file_name().map(|n| n.to_string_lossy().into_owned());
        ask.folder = full[0].parent().map(Path::to_path_buf).or(ask.folder);
    }
}

/// A name typed without an ending gets the first of `types=`.
fn with_ending(path: PathBuf, ask: &Ask) -> PathBuf {
    match ask.types.first() {
        Some(ending) if ask.save && path.extension().is_none() => {
            let mut full = path.into_os_string();
            full.push(".");
            full.push(ending);
            full.into()
        }
        _ => path,
    }
}

/// `*.csv;*.txt`
fn patterns(types: &[String]) -> String {
    types.iter().map(|t| format!("*.{t}")).collect::<Vec<_>>().join(";")
}

#[cfg(windows)]
mod dialog {
    //! COM by hand: three interfaces, eleven methods. The methods are taken
    //! by their place in the interface's table, which never changes.
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    type Object = *mut c_void;
    type Hresult = i32;

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    #[repr(C)]
    struct FilterSpec {
        name: *const u16,
        pattern: *const u16,
    }

    const OPEN_DIALOG: Guid = Guid(0xDC1C5A9C, 0xE88A, 0x4DDE, [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7]);
    const SAVE_DIALOG: Guid = Guid(0xC0B4E2F3, 0xBA21, 0x4773, [0x8D, 0xBA, 0x33, 0x5E, 0xC9, 0x46, 0xEB, 0x8B]);
    const I_OPEN_DIALOG: Guid = Guid(0xD57C7288, 0xD4AD, 0x4768, [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60]);
    const I_SAVE_DIALOG: Guid = Guid(0x84BCCD23, 0x5FDE, 0x4CDB, [0xAE, 0xA4, 0xAF, 0x64, 0xB8, 0x3D, 0x78, 0xAB]);
    const I_SHELL_ITEM: Guid = Guid(0x43826D1E, 0xE718, 0x42EE, [0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE]);

    const RELEASE: usize = 2;
    const SHOW: usize = 3;
    const SET_FILE_TYPES: usize = 4;
    const SET_OPTIONS: usize = 9;
    const GET_OPTIONS: usize = 10;
    const SET_FOLDER: usize = 12;
    const SET_FILE_NAME: usize = 15;
    const SET_TITLE: usize = 17;
    const GET_RESULT: usize = 20;
    const SET_DEFAULT_EXTENSION: usize = 22;
    const GET_RESULTS: usize = 27;
    const ITEM_DISPLAY_NAME: usize = 5;
    const LIST_COUNT: usize = 7;
    const LIST_ITEM: usize = 8;

    const NO_CHANGE_DIR: u32 = 0x8;
    const PICK_FOLDERS: u32 = 0x20;
    const FILE_SYSTEM_ONLY: u32 = 0x40;
    const MANY: u32 = 0x200;
    const FILE_SYSTEM_PATH: u32 = 0x8005_8000;
    const CANCELLED: Hresult = 0x8007_04C7u32 as i32;

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, kind: u32) -> Hresult;
        fn CoUninitialize();
        fn CoCreateInstance(class: *const Guid, outer: Object, context: u32, interface: *const Guid, out: *mut Object) -> Hresult;
        fn CoTaskMemFree(memory: *mut c_void);
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SHCreateItemFromParsingName(path: *const u16, context: Object, interface: *const Guid, out: *mut Object) -> Hresult;
    }

    /// One reference to a COM object, given back when it goes.
    struct Com(Object);

    impl Drop for Com {
        fn drop(&mut self) {
            // SAFETY: a `Com` holds one reference to a live object.
            unsafe { method::<extern "system" fn(Object) -> u32>(self.0, RELEASE)(self.0) };
        }
    }

    /// # Safety
    /// `object` is a live COM object and `F` the type of the method at `place`.
    unsafe fn method<F: Copy>(object: Object, place: usize) -> F {
        let table = *(object as *const *const usize);
        std::mem::transmute_copy(&*table.add(place))
    }

    fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain([0]).collect()
    }

    fn check(code: Hresult, what: &str) -> Result<(), String> {
        if code < 0 {
            return Err(format!("the dialog could not be shown ({what}: 0x{:08X})", code as u32));
        }
        Ok(())
    }

    pub fn show(ask: &Ask) -> Result<Vec<PathBuf>, String> {
        // The dialog wants a thread set up its way, which Qu's own may not be.
        std::thread::scope(|s| {
            s.spawn(|| {
                // SAFETY: COM is set up for this thread, used on it, and given
                // back after `on_thread` has dropped all its objects.
                unsafe {
                    check(CoInitializeEx(std::ptr::null_mut(), 0x2 | 0x4), "CoInitializeEx")?;
                    let got = on_thread(ask);
                    CoUninitialize();
                    got
                }
            })
            .join()
            .unwrap_or_else(|_| Err("the dialog could not be shown".into()))
        })
    }

    /// # Safety
    /// COM is set up on this thread.
    unsafe fn on_thread(ask: &Ask) -> Result<Vec<PathBuf>, String> {
        type SetText = extern "system" fn(Object, *const u16) -> Hresult;
        type GetObject = extern "system" fn(Object, *mut Object) -> Hresult;
        let (class, interface) = if ask.save { (&SAVE_DIALOG, &I_SAVE_DIALOG) } else { (&OPEN_DIALOG, &I_OPEN_DIALOG) };
        let mut raw: Object = std::ptr::null_mut();
        check(CoCreateInstance(class, std::ptr::null_mut(), 1, interface, &mut raw), "CoCreateInstance")?;
        let dialog = Com(raw);
        let d = dialog.0;

        let mut options = 0u32;
        check(method::<extern "system" fn(Object, *mut u32) -> Hresult>(d, GET_OPTIONS)(d, &mut options), "GetOptions")?;
        options |= NO_CHANGE_DIR | FILE_SYSTEM_ONLY;
        if ask.directory {
            options |= PICK_FOLDERS;
        }
        if ask.many {
            options |= MANY;
        }
        check(method::<extern "system" fn(Object, u32) -> Hresult>(d, SET_OPTIONS)(d, options), "SetOptions")?;
        if let Some(title) = &ask.title {
            check(method::<SetText>(d, SET_TITLE)(d, wide(title).as_ptr()), "SetTitle")?;
        }
        if let Some(name) = &ask.name {
            check(method::<SetText>(d, SET_FILE_NAME)(d, wide(name).as_ptr()), "SetFileName")?;
        }
        if let Some(first) = ask.types.first() {
            let pattern = patterns(&ask.types);
            let texts = [wide(&pattern), wide(&pattern), wide("*.*"), wide("*.*")];
            let list = [
                FilterSpec { name: texts[0].as_ptr(), pattern: texts[1].as_ptr() },
                FilterSpec { name: texts[2].as_ptr(), pattern: texts[3].as_ptr() },
            ];
            let set = method::<extern "system" fn(Object, u32, *const FilterSpec) -> Hresult>(d, SET_FILE_TYPES);
            check(set(d, 2, list.as_ptr()), "SetFileTypes")?;
            if ask.save {
                check(method::<SetText>(d, SET_DEFAULT_EXTENSION)(d, wide(first).as_ptr()), "SetDefaultExtension")?;
            }
        }
        if let Some(folder) = &ask.folder {
            let mut item: Object = std::ptr::null_mut();
            let made = SHCreateItemFromParsingName(wide(plain(folder)).as_ptr(), std::ptr::null_mut(), &I_SHELL_ITEM, &mut item);
            check(made, "folder=")?;
            let item = Com(item);
            check(method::<extern "system" fn(Object, Object) -> Hresult>(d, SET_FOLDER)(d, item.0), "SetFolder")?;
        }

        let code = method::<extern "system" fn(Object, isize) -> Hresult>(d, SHOW)(d, ask.owner);
        if code == CANCELLED {
            return Ok(Vec::new());
        }
        check(code, "Show")?;

        let mut found = Vec::new();
        if ask.many {
            let mut raw: Object = std::ptr::null_mut();
            check(method::<GetObject>(d, GET_RESULTS)(d, &mut raw), "GetResults")?;
            let list = Com(raw);
            let mut n = 0u32;
            check(method::<extern "system" fn(Object, *mut u32) -> Hresult>(list.0, LIST_COUNT)(list.0, &mut n), "GetCount")?;
            for i in 0..n {
                let mut item: Object = std::ptr::null_mut();
                let get = method::<extern "system" fn(Object, u32, *mut Object) -> Hresult>(list.0, LIST_ITEM);
                check(get(list.0, i, &mut item), "GetItemAt")?;
                found.push(path_of(&Com(item))?);
            }
        } else {
            let mut item: Object = std::ptr::null_mut();
            check(method::<GetObject>(d, GET_RESULT)(d, &mut item), "GetResult")?;
            found.push(path_of(&Com(item))?);
        }
        Ok(found)
    }

    /// The shell does not take the `\\?\` form of a path.
    fn plain(p: &Path) -> String {
        let s = p.to_string_lossy();
        s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
    }

    /// # Safety
    /// `item` is a shell item.
    unsafe fn path_of(item: &Com) -> Result<PathBuf, String> {
        let mut text: *mut u16 = std::ptr::null_mut();
        let get = method::<extern "system" fn(Object, u32, *mut *mut u16) -> Hresult>(item.0, ITEM_DISPLAY_NAME);
        check(get(item.0, FILE_SYSTEM_PATH, &mut text), "GetDisplayName")?;
        let len = (0..).take_while(|&i| *text.add(i) != 0).count();
        let path = std::ffi::OsString::from_wide(std::slice::from_raw_parts(text, len));
        CoTaskMemFree(text.cast());
        Ok(path.into())
    }
}

#[cfg(not(windows))]
mod dialog {
    use super::*;
    use std::process::Command;

    pub fn show(ask: &Ask) -> Result<Vec<PathBuf>, String> {
        if cfg!(target_os = "macos") {
            return run("osascript", &["-e".to_string(), apple_script(ask)]);
        }
        match run("zenity", &zenity(ask)) {
            Err(m) if m.is_empty() => run("kdialog", &kdialog(ask)).map_err(|m| {
                if m.is_empty() {
                    "needs zenity or kdialog to show a dialog, and neither is installed".to_string()
                } else {
                    m
                }
            }),
            other => other,
        }
    }

    /// An empty error: there is no such program.
    fn run(program: &str, args: &[String]) -> Result<Vec<PathBuf>, String> {
        let out = match Command::new(program).args(args).output() {
            Ok(out) => out,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Err(String::new()),
            Err(err) => return Err(format!("could not start {program}: {err}")),
        };
        let said = String::from_utf8_lossy(&out.stderr);
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect());
        }
        // Cancelled: osascript says -128, the others end with 1 and say nothing of it.
        let cancelled = if program == "osascript" { said.contains("-128") } else { out.status.code() == Some(1) && !said.contains("display") };
        if cancelled {
            return Ok(Vec::new());
        }
        Err(format!("{program}: {}", said.trim()))
    }
}

/// The dialog in AppleScript, answering one path per line.
#[cfg(any(target_os = "macos", test))]
fn apple_script(ask: &Ask) -> String {
    let quote = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let mut s = String::from(match (ask.directory, ask.save) {
        (true, _) => "choose folder",
        (_, true) => "choose file name",
        _ => "choose file",
    });
    if let Some(t) = &ask.title {
        s += &format!(" with prompt {}", quote(t));
    }
    if !ask.save && !ask.directory && !ask.types.is_empty() {
        s += &format!(" of type {{{}}}", ask.types.iter().map(|t| quote(t)).collect::<Vec<_>>().join(", "));
    }
    if let (true, Some(n)) = (ask.save, &ask.name) {
        s += &format!(" default name {}", quote(n));
    }
    if let Some(f) = &ask.folder {
        s += &format!(" default location (POSIX file {})", quote(&f.to_string_lossy()));
    }
    if ask.many {
        s += " with multiple selections allowed";
        return format!("set picked to {s}\nset answer to \"\"\nrepeat with f in picked\nset answer to answer & POSIX path of f & linefeed\nend repeat\nanswer");
    }
    format!("POSIX path of ({s})")
}

#[cfg(not(any(target_os = "macos", windows, test)))]
fn apple_script(_: &Ask) -> String {
    String::new()
}

/// Folder and suggested name as one path, the way both programs take them.
#[cfg(any(not(windows), test))]
fn start(ask: &Ask) -> Option<String> {
    let name = ask.name.clone().unwrap_or_default();
    match &ask.folder {
        Some(f) => Some(format!("{}/{name}", f.display())),
        None if name.is_empty() => None,
        None => Some(name),
    }
}

#[cfg(any(not(windows), test))]
fn zenity(ask: &Ask) -> Vec<String> {
    let mut a = vec!["--file-selection".to_string()];
    if ask.directory {
        a.push("--directory".into());
    }
    if ask.save {
        a.extend(["--save".into(), "--confirm-overwrite".into()]);
    }
    if ask.many {
        a.extend(["--multiple".into(), "--separator=\n".into()]);
    }
    a.extend(ask.title.iter().map(|t| format!("--title={t}")));
    a.extend(start(ask).map(|s| format!("--filename={s}")));
    if !ask.types.is_empty() {
        a.push(format!("--file-filter={}", patterns(&ask.types).replace(';', " ")));
        a.push("--file-filter=*".into());
    }
    a
}

#[cfg(any(not(windows), test))]
fn kdialog(ask: &Ask) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    a.extend(ask.title.iter().flat_map(|t| ["--title".to_string(), t.clone()]));
    if ask.many {
        a.extend(["--multiple".into(), "--separate-output".into()]);
    }
    a.push(if ask.directory { "--getexistingdirectory" } else if ask.save { "--getsavefilename" } else { "--getopenfilename" }.into());
    a.push(start(ask).unwrap_or_else(|| ".".into()));
    if !ask.types.is_empty() {
        a.push(patterns(&ask.types).replace(';', " "));
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask() -> Ask {
        Ask { title: Some("Say \"x\"".into()), types: vec!["csv".into(), "txt".into()], folder: None, name: None, save: false, many: false, directory: false, owner: 0 }
    }

    /// Without the check this one opens a dialog and waits.
    #[test]
    fn without_a_user_there_is_an_error_and_no_dialog() {
        let mut it = Interp::new();
        it.nobody_to_ask = true;
        for call in ["pick_file()", "pick_file(save=true)", "pick_folder()"] {
            let msg = it.run(call).unwrap_err().msg;
            assert!(msg.contains("runs without a user"), "{call}: {msg}");
        }
    }

    #[test]
    fn endings_are_taken_in_every_spelling_and_nothing_else() {
        for s in ["csv", ".csv", "*.csv"] {
            assert_eq!(types(&Value::Str(s.into())).unwrap(), ["csv"]);
        }
        assert!(types(&Value::Str("*".into())).is_err());
        assert!(types(&Value::Str("a\" of type".into())).is_err());
        assert!(types(&Value::Num(1.0)).is_err());
    }

    #[test]
    fn a_saved_name_without_an_ending_gets_one() {
        let mut a = ask();
        a.save = true;
        assert_eq!(with_ending("out/result".into(), &a), PathBuf::from("out/result.csv"));
        assert_eq!(with_ending("out/result.dat".into(), &a), PathBuf::from("out/result.dat"));
        a.save = false;
        assert_eq!(with_ending("out/result".into(), &a), PathBuf::from("out/result"));
    }

    #[test]
    fn the_other_systems_are_asked_in_their_words() {
        let mut a = ask();
        assert_eq!(apple_script(&a), r#"POSIX path of (choose file with prompt "Say \"x\"" of type {"csv", "txt"})"#);
        assert_eq!(zenity(&a), ["--file-selection", "--title=Say \"x\"", "--file-filter=*.csv *.txt", "--file-filter=*"]);
        assert_eq!(kdialog(&a), ["--title", "Say \"x\"", "--getopenfilename", ".", "*.csv *.txt"]);
        a.save = true;
        a.name = Some("a.csv".into());
        a.folder = Some("/data".into());
        assert!(apple_script(&a).starts_with(r#"POSIX path of (choose file name with prompt "Say \"x\"" default name "a.csv" default location"#));
        assert!(zenity(&a).contains(&"--filename=/data/a.csv".to_string()));
        assert!(kdialog(&a).contains(&"/data/a.csv".to_string()));
    }
}
