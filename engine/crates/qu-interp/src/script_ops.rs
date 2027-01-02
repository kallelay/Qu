//! `run_script("plot.qu")`: a Qu script run from a Qu program, with nothing of
//! the one left in the other, and its figures as data.
//!
//! The script runs in a second Qu that stays open for the next one (`qu
//! kernel`), so only the first call pays for the start of a process. Several
//! at a time, from `spawn`ed functions, get one each.

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value as Json};

use crate::serve_ops::{check_options, flag, text};
use crate::{arg_get, display_value, e, style_entry, text_arg, EvalError, Interp, Value, R};

const WHO: &str = "run_script";

/// Open Qus that wait for a script. More than this are not kept.
const KEPT: usize = 4;
static IDLE: Mutex<Vec<Kernel>> = Mutex::new(Vec::new());
static PROGRAM: OnceLock<PathBuf> = OnceLock::new();

/// Set for the second Qu: `qu` with this in its environment is a kernel, also
/// when it is a program made with `qu build`.
pub const KERNEL_ENV: &str = "QU_RUN_SCRIPT_KERNEL";

/// The program that can be `qu kernel`: the one that is running, said by the
/// command line. A library in another program looks for `qu` on the PATH.
pub fn set_program(path: PathBuf) {
    let _ = PROGRAM.set(path);
}

struct Kernel {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    /// The end of what it wrote to stderr: the story of a crash.
    said: Arc<Mutex<String>>,
}

impl Drop for Kernel {
    fn drop(&mut self) {
        // With its input closed it ends by itself; a busy one does not.
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            #[cfg(unix)]
            let _ = Command::new("kill").args(["-9", "--", &format!("-{}", self.child.id())]).stderr(Stdio::null()).status();
            crate::proc_ops::kill_tree(self.child.id());
            let _ = self.child.wait();
        }
        #[cfg(windows)]
        ctrl_c::forget(self.child.id());
    }
}

impl Kernel {
    fn take() -> R<Kernel> {
        while let Some(mut k) = IDLE.lock().unwrap().pop() {
            if matches!(k.child.try_wait(), Ok(None)) {
                return Ok(k);
            }
        }
        Kernel::start()
    }

    fn give_back(self) {
        let mut idle = IDLE.lock().unwrap();
        if idle.len() < KEPT {
            idle.push(self);
        }
    }

    fn start() -> R<Kernel> {
        let program = PROGRAM.get().cloned().unwrap_or_else(|| "qu".into());
        let mut cmd = Command::new(&program);
        cmd.arg("kernel").env(KERNEL_ENV, "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        #[cfg(unix)]
        {
            // a group of its own, so that what the script starts ends with it
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = cmd.spawn().map_err(|err| EvalError {
            msg: format!("{WHO}: could not start a second Qu (`{}`): {err}", program.display()),
        })?;
        #[cfg(windows)]
        {
            job::ends_with_this_program(&child);
            ctrl_c::also_ends(child.id());
        }
        let (input, output, errors) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let (Some(input), Some(output), Some(errors)) = (input, output, errors) else {
            return e(format!("{WHO}: the second Qu has no pipes"));
        };
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).split(b'\n') {
                let Ok(line) = line else { break };
                if send.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                    break;
                }
            }
        });
        let said = Arc::new(Mutex::new(String::new()));
        let heard = Arc::clone(&said);
        std::thread::spawn(move || {
            for line in BufReader::new(errors).split(b'\n') {
                let Ok(line) = line else { break };
                let line = String::from_utf8_lossy(&line).into_owned();
                eprintln!("{line}");
                let mut said = heard.lock().unwrap();
                said.push_str(line.trim_end());
                said.push('\n');
                let from = said.len().saturating_sub(4000);
                let from = (from..=said.len()).find(|i| said.is_char_boundary(*i)).unwrap_or(0);
                said.drain(..from);
            }
        });
        Ok(Kernel { child, input, lines, said })
    }
}

/// `run_script(path, [cwd=], [args=], [timeout=], [echo=])`, `run_script(code="...")`.
pub fn run_script(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    check_options(WHO, style, &["code", "cwd", "args", "timeout", "echo"])?;
    let echo = flag(WHO, style, "echo")?;
    let asked = text(WHO, style, "cwd")?;
    let cwd = asked.as_deref().map(crate::qfs::path);
    if let (Some(name), Some(false)) = (&asked, cwd.as_ref().map(|d| d.is_dir())) {
        return e(format!("{WHO}: cwd= `{name}` is not a folder"));
    }
    let here = std::env::current_dir().unwrap_or_default();
    let (code, file, folder) = match (arg_get(args, 0), text(WHO, style, "code")?) {
        (Some(_), Some(_)) => return e(format!("{WHO}: give the file or code=, not both")),
        (None, None) => return e(format!("{WHO}: which script? Write `run_script(\"plot.qu\")` or `run_script(code=\"...\")`")),
        (None, Some(code)) => (code, String::new(), here),
        (Some(_), None) => {
            let name = text_arg(args, 0)?;
            // like `open_app`: a part of this program lies beside it
            let real = crate::qfs::path(&name);
            let near = interp.script_folder().map(|d| d.join(&real)).filter(|p| p.is_file());
            let path = near.unwrap_or(real);
            let code = crate::qfs::read(&path).map_err(|err| EvalError { msg: format!("{WHO}: `{name}`: {err}") })?;
            let code = String::from_utf8(code).map_err(|_| EvalError { msg: format!("{WHO}: `{name}` is not UTF-8 text") })?;
            let path = std::path::absolute(&path).unwrap_or(path);
            let folder = path.parent().map(Path::to_path_buf).unwrap_or(here);
            (code.trim_start_matches('\u{feff}').to_string(), path.to_string_lossy().into_owned(), folder)
        }
    };
    let words = match style_entry(style, "args") {
        None => Vec::new(),
        Some((_, Value::List(items))) => items.iter().map(display_value).collect(),
        Some((_, Value::Vec(items))) => items.iter().map(|n| display_value(&Value::Num(*n))).collect(),
        Some((_, one)) => vec![display_value(one)],
    };
    let seconds = match style_entry(style, "timeout") {
        None => None,
        Some((_, v)) => match v.as_num() {
            Ok(s) if s > 0.0 && s < 1e9 => Some(s),
            _ => return e(format!("{WHO}: timeout= is a positive number of seconds, got {}", display_value(v))),
        },
    };
    let request = json!({ "op": "script", "code": code, "file": file, "cwd": cwd.unwrap_or(folder), "args": words, "dry_run": interp.dry_run });

    let started = Instant::now();
    let mut kernel = Kernel::take()?;
    kernel.said.lock().unwrap().clear();
    if let Err(err) = writeln!(kernel.input, "{request}").and_then(|_| kernel.input.flush()) {
        return e(format!("{WHO}: the second Qu does not listen: {err}"));
    }
    let mut output = String::new();
    let mut timed_out = false;
    let answer = loop {
        let wait = Duration::from_millis(20);
        match kernel.lines.recv_timeout(wait) {
            Ok(mut line) => {
                // What a library wrote past the interpreter without a line
                // break stands before the message on its line.
                let start = [r#"{"op":"script","success""#, r#"{"op":"out","text""#].iter().filter_map(|m| line.find(m)).min();
                if let Some(at) = start.filter(|at| *at > 0) {
                    let message = line.split_off(at);
                    if echo {
                        interp.out.push_str(&line);
                        interp.drain_out(true);
                    }
                    output.push_str(&line);
                    line = message;
                }
                let said = match serde_json::from_str::<Json>(&line) {
                    Ok(v) if v["op"] == "script" => break v,
                    Ok(v) if v["op"] == "out" => v["text"].as_str().unwrap_or_default().to_string(),
                    // written past the interpreter, by a library for example
                    _ => line + "\n",
                };
                if echo {
                    interp.out.push_str(&said);
                    interp.drain_out(true);
                }
                output.push_str(&said);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                // Ended by Ctrl+C: this program is about to end too, and must
                // not go on as if the script had failed by itself.
                #[cfg(windows)]
                ctrl_c::wait_for_the_end();
                let status = kernel.child.wait().ok().and_then(|s| s.code());
                std::thread::sleep(Duration::from_millis(50));
                let said = kernel.said.lock().unwrap().trim().to_string();
                let how = status.map_or("it was stopped".to_string(), |c| format!("code {c}"));
                let error = format!("the script ended its Qu ({how}){}{said}", if said.is_empty() { "" } else { ": " });
                break json!({ "success": false, "error": error, "again": false });
            }
        }
        // An error here drops the kernel, and with it the script.
        crate::cancel::check()?;
        if interp.interrupt.as_ref().is_some_and(|f| f.load(std::sync::atomic::Ordering::Relaxed)) {
            return e("interrupted");
        }
        if let Some(s) = seconds.filter(|s| started.elapsed().as_secs_f64() > *s) {
            timed_out = true;
            break json!({ "success": false, "error": format!("stopped after {s} s (timeout=)"), "again": false });
        }
    };
    if answer["again"] == true {
        kernel.give_back();
    }

    let words = |v: &Json| v.as_str().map_or(Value::Nothing, |s| Value::Str(s.into()));
    let mut figures = Vec::new();
    for text in answer["figures"].as_array().into_iter().flatten().filter_map(Json::as_str) {
        let figure = crate::qufig::from_str(text).map_err(|msg| EvalError { msg: format!("{WHO}: {msg}") })?;
        figures.push(crate::figure_ops::figure_value(&figure, true));
    }
    Ok(Value::Record(Arc::new(vec![
        ("ok".into(), Value::Bool(answer["success"] == true)),
        ("output".into(), Value::Str(output.into())),
        ("error".into(), words(&answer["error"])),
        ("figures".into(), Value::List(Arc::new(figures))),
        ("exit_code".into(), answer["exit"].as_f64().map_or(Value::Nothing, Value::Num)),
        ("timed_out".into(), Value::Bool(timed_out)),
        ("seconds".into(), Value::Num(started.elapsed().as_secs_f64())),
    ])))
}

/// Ctrl+C reaches the programs of one console. The second Qu has its own, so
/// what its script waits for would run on, unseen: end it all here.
#[cfg(windows)]
mod ctrl_c {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, Once};

    static KERNELS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    static PRESSED: AtomicBool = AtomicBool::new(false);

    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }

    unsafe extern "system" fn pressed(_kind: u32) -> i32 {
        PRESSED.store(true, Ordering::SeqCst);
        let kernels = KERNELS.lock().map(|k| k.clone()).unwrap_or_default();
        for pid in kernels {
            crate::proc_ops::kill_tree(pid);
        }
        0 // the next handler does what Ctrl+C does anyway
    }

    pub fn also_ends(kernel: u32) {
        static ONCE: Once = Once::new();
        // SAFETY: the handler has the signature asked for and lives for ever.
        ONCE.call_once(|| unsafe {
            SetConsoleCtrlHandler(Some(pressed), 1);
        });
        KERNELS.lock().unwrap().push(kernel);
    }

    pub fn forget(kernel: u32) {
        KERNELS.lock().unwrap().retain(|k| *k != kernel);
    }

    pub fn wait_for_the_end() {
        if PRESSED.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_secs(10));
        }
    }
}

/// A script that runs for ever must not outlive the program that started it,
/// however that one ends.
#[cfg(windows)]
mod job {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::sync::OnceLock;

    /// JOBOBJECT_EXTENDED_LIMIT_INFORMATION; only the flags are used.
    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        user_time: [i64; 2],
        flags: u32,
        working_set: [usize; 2],
        processes: u32,
        affinity: usize,
        priority: u32,
        scheduling: u32,
        io: [u64; 6],
        memory: [usize; 4],
    }
    const EXTENDED_LIMITS: i32 = 9;
    /// KILL_ON_JOB_CLOSE, and SILENT_BREAKAWAY_OK: what the script itself
    /// starts (`shell("notepad")`) is not in the job.
    const FLAGS: u32 = 0x2000 | 0x1000;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(security: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(job: *mut c_void, class: i32, info: *const c_void, len: u32) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
    }

    pub fn ends_with_this_program(child: &std::process::Child) {
        // Closed by the system when this program is gone: that is its purpose.
        static JOB: OnceLock<usize> = OnceLock::new();
        // SAFETY: `Limits` has the layout and length of the class it is
        // passed for; the handles are the job's own and that of a live child.
        unsafe {
            let job = *JOB.get_or_init(|| {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                let limits = Limits { flags: FLAGS, ..Default::default() };
                let len = std::mem::size_of::<Limits>() as u32;
                if !job.is_null() {
                    SetInformationJobObject(job, EXTENDED_LIMITS, (&limits as *const Limits).cast(), len);
                }
                job as usize
            });
            if job != 0 {
                AssignProcessToJobObject(job as *mut c_void, child.as_raw_handle().cast());
            }
        }
    }

    #[cfg(all(test, target_pointer_width = "64"))]
    #[test]
    fn the_limits_have_the_size_windows_expects() {
        assert_eq!(std::mem::size_of::<Limits>(), 144);
    }
}
