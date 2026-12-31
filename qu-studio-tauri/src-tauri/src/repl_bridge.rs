//! Persistent-interpreter bridge for QuStudio's Code editor "Run" button.
//!
//! `execute_code` (see `main.rs`) writes the whole buffer to a fresh temp
//! file and spawns a brand-new one-shot `qu run <file>` process on every
//! click -- no state survives between runs, which is exactly right for
//! `qu run`/`qu diary` (real scripts/CI depend on that one-shot semantics
//! staying untouched) but wrong for an editor "Run" button, where a user
//! expects the same MATLAB/Jupyter-style persistence a notebook cell gives:
//! define `x` in one Run, use it in the next.
//!
//! This module is a SEPARATE, additive path next to `execute_code`: it
//! spawns `qu kernel` (see `qu-cli/src/main.rs`'s `cmd_kernel` doc comment
//! for the full line-delimited-JSON protocol) and keeps that ONE process
//! alive across `repl_run` calls, using its own `ReplState` rather than
//! touching `AppState`/`LiveRunState`. Nothing here changes `execute_code`
//! itself or any surface that still calls it (DSP Workbench, etc. -- see
//! this crate's `main.rs` `invoke_handler` list, where `execute_code`
//! remains registered unmodified).
//!
//! **Sessions.** Every call names a session key (`session`, default
//! `"shared"`), and each key gets its own `qu kernel` process. The frontend
//! decides the key from its "REPL: shared / per file" setting: shared mode
//! sends one key for the whole window (the original behaviour -- define `x`
//! in one file's Run, use it from another or from the terminal prompt);
//! per-file mode sends the tab's path or id, so each file runs in its own
//! interpreter and the terminal prompt talks to the active file's one.
//!
//! **Restart.** `repl_restart` kills the live child outright (rather than
//! sending it a `{"op":"restart"}` request and trusting the still-running
//! process to reset itself) so a restart can never be foiled by a wedged
//! or partially-hung interpreter -- the next `repl_run` lazily spawns a
//! completely fresh `qu kernel` process, which is as close to a guaranteed
//! clean slate as this design can get.
//!
//! **Locking.** `ReplState.inner` is a plain `std::sync::Mutex`, not an
//! async-aware one -- deliberately: every call removes its session's kernel
//! from the map and drops the guard BEFORE doing anything that awaits (the
//! write + the response read), then re-inserts it when done. The lock is
//! therefore never held across an `.await` point. Two calls racing for the
//! SAME session would find it missing and spawn a second kernel, so the
//! frontend allows one request per session at a time: Run and the terminal
//! prompt are both disabled while either is in flight (see `App.tsx`).

use crate::{find_qu_executable, ExecuteResponse, PlotVar, VariableInfo, QU_EXE_NAME};
use base64::Engine as _;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::api::process::{CommandChild, CommandEvent};
use tauri::async_runtime::Receiver;
use tauri::{Manager, State};

struct ReplKernel {
    child: CommandChild,
    rx: Receiver<CommandEvent>,
}

/// Holds the live `qu kernel` child process for this QuStudio session, if
/// one has been spawned yet -- see this module's own doc comment for why
/// one per session (not per tab) and why a plain `std::sync::Mutex`.
#[derive(Default)]
pub struct ReplState {
    inner: Mutex<HashMap<String, ReplKernel>>,
    /// Process id of each session's kernel WHILE a run is in flight. The
    /// kernel itself is out of `inner` for that time (see the locking note
    /// in the module doc), so `repl_stop` could not reach it there; this is
    /// how it finds the process to end.
    running: Mutex<HashMap<String, u32>>,
    /// Sessions whose run `repl_stop` ended on purpose, so the run's
    /// "the kernel exited" failure is reported as a stop, not an error.
    stopped: Mutex<HashSet<String>>,
    /// What each session printed since its last run of a whole file began:
    /// the terminal keeps only the newest lines, and "Save full output"
    /// writes this. Shared with the run in flight, so it can be saved then
    /// too.
    printed: Mutex<HashMap<String, Arc<Mutex<Printed>>>>,
    /// Report files that runs have written. `repl_open_report` opens these
    /// and nothing else.
    reports: Mutex<HashSet<String>>,
    /// Sessions whose kernel is out answering a request (see `claim`).
    busy: Mutex<HashSet<String>>,
}

/// One request's hold on its session, until dropped. A second request in that
/// time would find no kernel in `inner` and start another, empty one: the
/// script would run without the session's variables, which are then lost.
struct Claim<'a> {
    state: &'a ReplState,
    key: String,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        self.state.busy.lock().unwrap().remove(&self.key);
    }
}

impl ReplState {
    /// Waits for a short request (an export, a slice of a variable). A
    /// running script is not waited for: it is ended when `end_run`, and
    /// otherwise the request is refused.
    fn claim(&self, key: &str, end_run: bool) -> Result<Claim<'_>, String> {
        loop {
            if self.running.lock().unwrap().contains_key(key) {
                if !end_run {
                    return Err("a script is still running: stop it, or wait until it has finished".to_string());
                }
                if !self.stopped.lock().unwrap().contains(key) {
                    stop_run(self, key)?;
                }
            }
            if self.busy.lock().unwrap().insert(key.to_string()) {
                return Ok(Claim { state: self, key: key.to_string() });
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Where a run of `key` records what it prints. A run of a whole file
    /// starts a new record; a cell or a prompt line adds to the one there.
    fn record(&self, key: &str, whole_file: bool) -> Arc<Mutex<Printed>> {
        let mut all = self.printed.lock().unwrap();
        match all.get(key) {
            Some(p) if !whole_file && !p.lock().unwrap().closed => p.clone(),
            _ => {
                let p = Arc::new(Mutex::new(Printed::default()));
                all.insert(key.to_string(), p.clone());
                p
            }
        }
    }
}

/// Printed output, up to `KEEP_PRINTED` bytes.
#[derive(Default)]
struct Printed {
    text: String,
    cut: bool,
    /// The interpreter was restarted: it can still be saved, but the next run
    /// starts a new record.
    closed: bool,
}

impl Printed {
    fn push(&mut self, text: &str) {
        if self.cut || self.text.len() + text.len() > KEEP_PRINTED {
            self.cut = true;
        } else {
            self.text.push_str(text);
        }
    }
}

/// Most output kept for "Save full output": an endless script must not fill
/// the memory.
const KEEP_PRINTED: usize = 50 * 1024 * 1024;
/// The window gets output at most this often. One event per few lines
/// overflowed its message queue and lines in the middle never arrived.
const EMIT_EVERY: Duration = Duration::from_millis(50);
/// Most text held for one event; a script printing faster than this waits.
const EMIT_BYTES: usize = 64 * 1024;

struct Pending {
    text: String,
    /// Newlines in everything pushed so far.
    lines: u64,
    last: Option<Instant>,
    done: bool,
}

/// Gathers a run's output into few events. A thread of its own sends what is
/// waiting, so a line printed before a long calculation is not held back.
struct OutputBatch {
    shared: Arc<(Mutex<Pending>, Condvar)>,
    record: Arc<Mutex<Printed>>,
    emit: Arc<dyn Fn(&str, u64) + Send + Sync>,
    ticker: Option<std::thread::JoinHandle<()>>,
}

/// Sends what is waiting. Called with the lock held, so events keep order.
fn send_pending(p: &mut Pending, emit: &(dyn Fn(&str, u64) + Send + Sync)) {
    if p.text.is_empty() {
        return;
    }
    emit(&p.text, p.lines);
    p.text.clear();
    p.last = Some(Instant::now());
}

impl OutputBatch {
    fn new(record: Arc<Mutex<Printed>>, emit: Arc<dyn Fn(&str, u64) + Send + Sync>) -> OutputBatch {
        let shared = Arc::new((
            Mutex::new(Pending { text: String::new(), lines: 0, last: None, done: false }),
            Condvar::new(),
        ));
        let (theirs, send) = (shared.clone(), emit.clone());
        let ticker = std::thread::spawn(move || {
            let (lock, wake) = &*theirs;
            let mut p = lock.lock().unwrap();
            while !p.done {
                p = wake.wait_timeout(p, EMIT_EVERY).unwrap().0;
                if p.last.map_or(true, |t| t.elapsed() >= EMIT_EVERY) {
                    send_pending(&mut p, send.as_ref());
                }
            }
        });
        OutputBatch { shared, record, emit, ticker: Some(ticker) }
    }

    fn push(&self, text: &str) {
        self.record.lock().unwrap().push(text);
        let (lock, _) = &*self.shared;
        let wait = {
            let mut p = lock.lock().unwrap();
            p.text.push_str(text);
            p.lines += text.bytes().filter(|b| *b == b'\n').count() as u64;
            if p.text.len() < EMIT_BYTES {
                return;
            }
            p.last.map_or(Duration::ZERO, |t| EMIT_EVERY.saturating_sub(t.elapsed()))
        };
        std::thread::sleep(wait);
        send_pending(&mut lock.lock().unwrap(), self.emit.as_ref());
    }

    /// Sends the rest and returns the line count.
    fn finish(mut self) -> u64 {
        let (lock, wake) = &*self.shared;
        let lines = {
            let mut p = lock.lock().unwrap();
            p.done = true;
            send_pending(&mut p, self.emit.as_ref());
            p.lines
        };
        wake.notify_all();
        if let Some(t) = self.ticker.take() {
            let _ = t.join();
        }
        lines
    }
}

/// What a run of the persistent interpreter answers, beyond `ExecuteResponse`.
#[derive(serde::Serialize)]
pub struct ReplResponse {
    #[serde(flatten)]
    run: ExecuteResponse,
    /// Lines of output sent as events, so the window can tell it got them all.
    output_lines: u64,
    /// The files behind `reports`, in the same order.
    report_paths: Vec<String>,
    /// The interpreter is gone (stopped or crashed), its figures with it.
    ended: bool,
}

/// The session a call without one belongs to: everything, in shared mode.
const SHARED_SESSION: &str = "shared";

fn session_key(session: Option<String>) -> String {
    session.filter(|s| !s.is_empty()).unwrap_or_else(|| SHARED_SESSION.to_string())
}

/// Spawns a fresh `qu kernel` child process -- same sidecar-then-PATH-
/// fallback search `execute_code`'s own `run_qu_sidecar`/`run_qu_fallback`
/// use, just with `kernel` instead of `run <file> --emit-*` as the argv.
fn spawn_kernel() -> Result<ReplKernel, String> {
    let sidecar = tauri::api::process::Command::new_sidecar("qu")
        .map(|c| c.args(["kernel".to_string()]));
    let command = match sidecar {
        Ok(c) => c,
        Err(_) => {
            let program = find_qu_executable()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| QU_EXE_NAME.to_string());
            tauri::api::process::Command::new(program).args(["kernel".to_string()])
        }
    };
    let (rx, child) = command
        .spawn()
        .map_err(|e| format!("failed to spawn `qu kernel`: {}", e))?;
    Ok(ReplKernel { child, rx })
}

/// Sends one request object to `kernel`'s stdin (as a single JSON line) and
/// waits for its one JSON response line back -- see `cmd_kernel`'s doc
/// comment in `qu-cli` for why exactly one response line always follows
/// one request line. `Stderr` lines (e.g. a Rust panic message, which goes
/// to stderr not the JSON protocol) are logged and otherwise ignored while
/// still waiting for the real response; `Terminated`/`Error`/a closed
/// stream are reported as an `Err` so the caller can drop the dead kernel
/// and let the next call respawn a clean one.
async fn kernel_request(
    kernel: &mut ReplKernel,
    request: &serde_json::Value,
    live: Option<&OutputBatch>,
) -> Result<serde_json::Value, String> {
    let mut line = serde_json::to_string(request).map_err(|e| e.to_string())?;
    line.push('\n');
    kernel
        .child
        .write(line.as_bytes())
        .map_err(|e| format!("failed to write to `qu kernel`: {}", e))?;

    loop {
        match kernel.rx.recv().await {
            Some(CommandEvent::Stdout(resp_line)) => {
                let v: serde_json::Value = serde_json::from_str(&resp_line).map_err(|e| {
                    format!("bad response from `qu kernel`: {} (line was: {:?})", e, resp_line)
                })?;
                // A streamed run sends its output as `{"op":"out","text":..}`
                // lines before the one real response.
                if v.get("op").and_then(|o| o.as_str()) == Some("out") {
                    if let Some(batch) = live {
                        batch.push(v.get("text").and_then(|t| t.as_str()).unwrap_or(""));
                    }
                    continue;
                }
                return Ok(v);
            }
            Some(CommandEvent::Stderr(err_line)) => {
                eprintln!("qu-studio: qu kernel stderr: {}", err_line);
            }
            Some(CommandEvent::Error(e)) => {
                return Err(format!("`qu kernel` process error: {}", e));
            }
            Some(CommandEvent::Terminated(payload)) => {
                return Err(format!(
                    "`qu kernel` process exited unexpectedly (code {:?})",
                    payload.code
                ));
            }
            Some(_) => {}
            None => return Err("`qu kernel` process's output stream closed".to_string()),
        }
    }
}

fn svg_to_data_uri(svg: &str) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
    format!("data:image/svg+xml;base64,{}", encoded)
}

/// Converts a `{"op":"run",...}` response (see `cmd_kernel`'s doc comment
/// for the exact shape) into the same `ExecuteResponse` the frontend
/// already knows how to render from `execute_code` -- so `App.tsx` needs no
/// new response type, just a different Tauri command to call.
fn parse_run_response(v: serde_json::Value, elapsed_ms: f64) -> ExecuteResponse {
    let success = v.get("success").and_then(|s| s.as_bool()).unwrap_or(false);
    let output = v
        .get("output")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string();
    let error = v
        .get("error")
        .and_then(|s| s.as_str())
        .map(|s| s.to_string());
    let plots = v
        .get("plots")
        .and_then(|p| p.as_array())
        .map(|arr| arr.iter().filter_map(|s| s.as_str()).map(svg_to_data_uri).collect())
        .unwrap_or_default();
    let variables: Vec<VariableInfo> = v
        .get("variables")
        .and_then(|p| p.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    Some(VariableInfo {
                        name: item.get("name")?.as_str()?.to_string(),
                        kind: item.get("type")?.as_str()?.to_string(),
                        value: item.get("preview")?.as_str()?.to_string(),
                        system: item.get("system").and_then(|b| b.as_bool()).unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let data: Vec<PlotVar> = v
        .get("data")
        .cloned()
        .and_then(|d| serde_json::from_value(d).ok())
        .unwrap_or_default();
    ExecuteResponse {
        success,
        output,
        error,
        elapsed_ms,
        plots,
        variables,
        data,
        reports: Vec::new(),
    }
}

/// The reports a run says it wrote: (path, markup) for those still readable.
fn read_reports(v: &serde_json::Value) -> Vec<(String, String)> {
    v.get("reports")
        .and_then(|r| r.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|p| p.as_str())
                .filter_map(|p| Some((p.to_string(), std::fs::read_to_string(p).ok()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// Runs `code` against this session's persistent `qu kernel` interpreter --
/// the Code editor Run button's Tauri entry point, replacing `execute_code`
/// for that one surface. Spawns the kernel lazily on the first call, and
/// keeps it alive (state included) for every call after, until
/// `repl_restart` kills it or the whole Tauri process exits.
///
/// On any transport-level failure (bad JSON back, the process died, etc.)
/// the dead kernel is dropped and the failure is reported as an ordinary
/// unsuccessful `ExecuteResponse` rather than a hard command error -- the
/// SAME degrade-gracefully convention `execute_code` already uses, so the
/// frontend's existing error-rendering path (`error: Some(..)`) keeps
/// working unchanged. The next Run attempt transparently spawns a fresh
/// kernel (losing session state, same as an explicit Restart would) since
/// there is nothing left worth keeping once the transport itself is
/// broken.
#[allow(clippy::too_many_arguments)] // one command argument per request field
#[tauri::command]
pub async fn repl_run(
    app: tauri::AppHandle,
    code: String,
    session: Option<String>,
    cwd: Option<String>,
    file: Option<String>,
    figures: Option<String>,
    fresh_imports: Option<bool>,
    echo: Option<bool>,
    state: State<'_, ReplState>,
) -> Result<ReplResponse, String> {
    let start = Instant::now();
    let key = session_key(session);

    let _claim = state.claim(&key, false)?;
    let mut kernel = state.inner.lock().unwrap().remove(&key);
    if kernel.is_none() {
        kernel = Some(spawn_kernel()?);
    }
    let mut kernel = kernel.expect("just ensured Some above");

    // `"stream": true`: output reaches the window while the script runs
    // (`qu-run-output` events), so a long or endless script is not silent.
    // `cwd`/`file`: the folder and name of the file being run, so relative
    // paths in the script resolve next to it and a trace names the file.
    // `figures`/`fresh_imports`/`echo`: see `cmd_kernel` in qu-cli.
    let request = serde_json::json!({
        "op": "run", "code": code, "stream": true,
        "cwd": cwd.unwrap_or_default(), "file": file.unwrap_or_default(),
        "figures": figures, "fresh_imports": fresh_imports.unwrap_or(false),
        "echo": echo.unwrap_or(false),
    });
    let (window, name) = (app.clone(), key.clone());
    let record = state.record(&key, fresh_imports.unwrap_or(false));
    let batch = OutputBatch::new(record, Arc::new(move |text: &str, lines: u64| {
        let _ = window.emit_all(
            "qu-run-output",
            serde_json::json!({"session": name, "text": text, "lines": lines}),
        );
    }));
    state.running.lock().unwrap().insert(key.clone(), kernel.child.pid());
    let result = kernel_request(&mut kernel, &request, Some(&batch)).await;
    state.running.lock().unwrap().remove(&key);
    let was_stopped = state.stopped.lock().unwrap().remove(&key);
    let output_lines = batch.finish();
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;

    match result {
        // Stopped in the moment it finished: the answer came, but the kernel
        // is gone, so it must not be handed to the next run.
        Ok(resp) if !was_stopped => {
            // Success -- hand the (still-alive) kernel back for the next call.
            state.inner.lock().unwrap().insert(key, kernel);
            let (report_paths, markup): (Vec<_>, Vec<_>) = read_reports(&resp).into_iter().unzip();
            state.reports.lock().unwrap().extend(report_paths.iter().cloned());
            let mut run = parse_run_response(resp, elapsed_ms);
            run.reports = markup;
            Ok(ReplResponse { run, output_lines, report_paths, ended: false })
        }
        other => {
            // Transport failure: the kernel is unusable, so it is
            // deliberately NOT put back, and the next `repl_run` for this
            // session spawns a fresh process from scratch.
            let _ = kernel.child.kill();
            Ok(ReplResponse {
                run: ExecuteResponse {
                    success: false,
                    output: String::new(),
                    error: Some(match other {
                        Err(e) if !was_stopped => e,
                        _ => "Stopped. The interpreter was ended, so variables from earlier runs are gone.".to_string(),
                    }),
                    elapsed_ms,
                    plots: Vec::new(),
                    variables: Vec::new(),
                    data: Vec::new(),
                    reports: Vec::new(),
                },
                output_lines,
                report_paths: Vec::new(),
                ended: true,
            })
        }
    }
}

/// Writes the figures the session's interpreter holds, without running
/// anything again, so the file is what the panel shows. `count` is how many
/// of them the panel believes it shows.
#[tauri::command]
pub async fn repl_export(
    session: Option<String>,
    format: String,
    path: String,
    count: u64,
    state: State<'_, ReplState>,
) -> Result<Vec<String>, String> {
    let key = session_key(session);
    let _claim = state.claim(&key, false)?;
    let kernel = state.inner.lock().unwrap().remove(&key);
    let Some(mut kernel) = kernel else {
        return Err("the interpreter that drew these figures has ended: run the script again, then export (SVG and PNG still work)".to_string());
    };
    let request = serde_json::json!({ "op": "export", "format": format, "path": path, "count": count });
    let answer = kernel_request(&mut kernel, &request, None).await;
    match answer {
        Ok(v) => {
            state.inner.lock().unwrap().insert(key, kernel);
            export_result(&v)
        }
        Err(e) => {
            let _ = kernel.child.kill();
            Err(e)
        }
    }
}

fn export_result(v: &serde_json::Value) -> Result<Vec<String>, String> {
    if v.get("success").and_then(|s| s.as_bool()) != Some(true) {
        return Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("the export failed").to_string());
    }
    Ok(v.get("written")
        .and_then(|w| w.as_array())
        .map(|a| a.iter().filter_map(|p| p.as_str()).map(str::to_string).collect())
        .unwrap_or_default())
}

/// Writes what the session's last script printed, and what cells and prompt
/// lines after it did, to `path`. Returns true when that was too long to be
/// kept whole.
#[tauri::command]
pub async fn repl_save_output(
    session: Option<String>,
    path: String,
    state: State<'_, ReplState>,
) -> Result<bool, String> {
    let record = state.printed.lock().unwrap().get(&session_key(session)).cloned();
    save_printed(record, &path)
}

fn save_printed(record: Option<Arc<Mutex<Printed>>>, path: &str) -> Result<bool, String> {
    let nothing = || "the last script printed nothing".to_string();
    let record = record.ok_or_else(nothing)?;
    let p = record.lock().unwrap();
    if p.text.is_empty() {
        return Err(nothing());
    }
    std::fs::write(path, &p.text).map_err(|e| format!("could not write `{path}`: {e}"))?;
    Ok(p.cut)
}

/// Opens a report that a run wrote in the system's browser.
#[tauri::command]
pub fn repl_open_report(path: String, state: State<ReplState>) -> Result<(), String> {
    if !state.reports.lock().unwrap().contains(&path) {
        return Err("only a report written by a run can be opened".to_string());
    }
    if !std::path::Path::new(&path).is_file() {
        return Err(format!("`{path}` is no longer there: run the script again"));
    }
    #[cfg(target_os = "windows")]
    let program = "explorer.exe";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let program = "xdg-open";
    // explorer.exe reads `/` as the start of an option.
    let path = if cfg!(windows) { path.replace('/', "\\") } else { path };
    std::process::Command::new(program)
        .arg(&path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("could not open the report: {e}"))
}

/// A slice of one numeric variable of the session's interpreter: the Variables
/// panel shows only a preview of a large array, and this fetches the rest on
/// request (`{"op":"var"}` in `qu kernel`). `count: None` means as much as one
/// request may carry. While a run is in flight the kernel is busy, so this
/// answers with that instead of waiting behind it.
#[tauri::command]
pub async fn repl_var(
    name: String,
    start: Option<u64>,
    count: Option<u64>,
    session: Option<String>,
    state: State<'_, ReplState>,
) -> Result<serde_json::Value, String> {
    let key = session_key(session);
    let _claim = state.claim(&key, false)?;
    let kernel = state.inner.lock().unwrap().remove(&key);
    let Some(mut kernel) = kernel else {
        return Err("the interpreter has not started: run a script first".to_string());
    };
    let request = serde_json::json!({ "op": "var", "name": name, "start": start.unwrap_or(0), "count": count });
    match kernel_request(&mut kernel, &request, None).await {
        Ok(v) => {
            state.inner.lock().unwrap().insert(key, kernel);
            Ok(v)
        }
        Err(e) => {
            let _ = kernel.child.kill();
            Err(e)
        }
    }
}

/// The value of a sum that is being typed, or null: see `quick.rs` in
/// qu-interp. An error while a script runs, which the page does not show.
#[tauri::command]
pub async fn repl_quick(
    code: String,
    session: Option<String>,
    state: State<'_, ReplState>,
) -> Result<serde_json::Value, String> {
    let key = session_key(session);
    let _claim = state.claim(&key, false)?;
    let kernel = state.inner.lock().unwrap().remove(&key);
    let mut kernel = match kernel {
        Some(k) => k,
        None => spawn_kernel()?,
    };
    match kernel_request(&mut kernel, &serde_json::json!({ "op": "quick", "code": code }), None).await {
        Ok(v) => {
            state.inner.lock().unwrap().insert(key, kernel);
            Ok(v["value"].clone())
        }
        Err(e) => {
            let _ = kernel.child.kill();
            Err(e)
        }
    }
}

/// Ends the run that is in flight for `session`, if any, by ending its
/// kernel process (an interpreter stuck in a loop cannot be asked nicely).
/// The pending `repl_run` then returns a "Stopped" response, and the next
/// Run starts a fresh interpreter. A no-op when nothing is running.
#[tauri::command]
pub fn repl_stop(session: Option<String>, state: State<ReplState>) -> Result<bool, String> {
    stop_run(&state, &session_key(session))
}

fn stop_run(state: &ReplState, key: &str) -> Result<bool, String> {
    // Held until the process is ended: a run that finishes in this moment
    // then learns that its kernel is gone.
    let running = state.running.lock().unwrap();
    let Some(pid) = running.get(key).copied() else { return Ok(false) };
    // A second press of Stop comes before the run has returned, and a process
    // that is ending cannot be ended again.
    if !state.stopped.lock().unwrap().insert(key.to_string()) {
        return Ok(true);
    }
    // The pid is the kernel this module itself spawned for the run.
    // Windows: end it directly with the API (no helper process, no tree
    // walk -- `taskkill /T` took over five seconds from inside the app).
    #[cfg(windows)]
    let status: std::io::Result<std::process::ExitStatus> = {
        use std::os::windows::process::ExitStatusExt;
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut std::ffi::c_void;
            fn TerminateProcess(handle: *mut std::ffi::c_void, code: u32) -> i32;
            fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
        }
        const PROCESS_TERMINATE: u32 = 0x0001;
        // Safety: plain Win32 calls on a handle opened here and closed here.
        let ok = unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if h.is_null() {
                false
            } else {
                let r = TerminateProcess(h, 1) != 0;
                CloseHandle(h);
                r
            }
        };
        Ok(std::process::ExitStatus::from_raw(if ok { 0 } else { 1 }))
    };
    #[cfg(not(windows))]
    let status = std::process::Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status();
    let failed = match status {
        Ok(s) if s.success() => return Ok(true),
        Ok(s) => s.to_string(),
        Err(e) => e.to_string(),
    };
    // Still running: its result counts, and Stop can be tried again.
    state.stopped.lock().unwrap().remove(key);
    Err(format!("could not end the running script: {failed}"))
}

/// Kills this session's live `qu kernel` process, if any, discarding all
/// its state. A no-op (not an error) when nothing is running yet -- mirrors
/// `run_live_stop`'s own "nothing to do" tolerance. The next `repl_run`
/// lazily spawns a brand new process, so the effect a caller actually
/// observes is: every variable/function/figure defined so far is gone, and
/// the next Run starts from a completely clean interpreter.
#[tauri::command]
pub async fn repl_restart(session: Option<String>, state: State<'_, ReplState>) -> Result<(), String> {
    let key = session_key(session);
    end_session(&state, &key)?;
    if let Some(p) = state.printed.lock().unwrap().get(&key) {
        p.lock().unwrap().closed = true;
    }
    Ok(())
}

/// Ends the session's kernel, also one that is in the middle of a run.
fn end_session(state: &ReplState, key: &str) -> Result<(), String> {
    let _claim = state.claim(key, true)?;
    let kernel = state.inner.lock().unwrap().remove(key);
    if let Some(kernel) = kernel {
        let _ = kernel.child.kill();
    }
    Ok(())
}

/// Called once by a page that has just loaded. After a reload (Refresh in the
/// right-click menu) the new page numbers its tabs from 1 again: an
/// interpreter left by the page before would show one file the variables of
/// another. A script still running is ended too, because the new page has no
/// Stop for it. The shared session keeps its variables.
#[tauri::command]
pub fn repl_page_started(state: State<ReplState>) {
    page_started(&state);
}

fn page_started(state: &ReplState) {
    let running: Vec<String> = state.running.lock().unwrap().keys().cloned().collect();
    for key in running {
        let _ = stop_run(state, &key);
    }
    let of_a_tab = |key: &String| key.starts_with("qu-tab:");
    let kernels: Vec<ReplKernel> = {
        let mut inner = state.inner.lock().unwrap();
        let keys: Vec<String> = inner.keys().filter(|k| of_a_tab(k)).cloned().collect();
        keys.iter().filter_map(|k| inner.remove(k)).collect()
    };
    for kernel in kernels {
        let _ = kernel.child.kill();
    }
    state.printed.lock().unwrap().retain(|key, _| !of_a_tab(key));
}

/// Ends a session for good (its tab was closed).
#[tauri::command]
pub async fn repl_close(session: String, state: State<'_, ReplState>) -> Result<(), String> {
    let key = session_key(Some(session));
    end_session(&state, &key)?;
    state.printed.lock().unwrap().remove(&key);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch() -> (OutputBatch, Arc<Mutex<Vec<(String, u64)>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let into = seen.clone();
        let batch = OutputBatch::new(
            Arc::default(),
            Arc::new(move |t: &str, n: u64| into.lock().unwrap().push((t.to_string(), n))),
        );
        (batch, seen)
    }

    #[test]
    fn many_small_messages_become_few_events_with_nothing_lost() {
        let (batch, seen) = batch();
        let mut all = String::new();
        for i in 0..200_000 {
            let line = format!("{i}\n");
            all.push_str(&line);
            batch.push(&line);
        }
        let record = batch.record.clone();
        let lines = batch.finish();
        let printed = record.lock().unwrap();
        let seen = seen.lock().unwrap();
        assert!(seen.len() < 200, "{} events", seen.len());
        assert_eq!(seen.iter().map(|(t, _)| t.as_str()).collect::<String>(), all);
        assert_eq!(lines, 200_000);
        assert_eq!(seen.last().unwrap().1, 200_000, "the count travels with the events");
        assert_eq!(printed.text, all);
        assert!(!printed.cut);
    }

    #[test]
    fn a_line_printed_before_a_long_calculation_is_not_held_back() {
        let (batch, seen) = batch();
        batch.push("first\n");
        batch.push("second\n");
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(seen.lock().unwrap().iter().map(|(t, _)| t.as_str()).collect::<String>(), "first\nsecond\n");
        batch.finish();
    }

    #[test]
    fn saved_output_is_the_last_scripts_with_the_prompt_lines_after_it() {
        let state = ReplState::default();
        let run = |whole_file: bool, text: &str| state.record("s", whole_file).lock().unwrap().push(text);
        let path = std::env::temp_dir().join(format!("qu_studio_printed_{}.txt", std::process::id()));
        let saved = || {
            let record = state.printed.lock().unwrap().get("s").cloned();
            save_printed(record, &path.to_string_lossy()).map(|_| std::fs::read_to_string(&path).unwrap())
        };
        assert!(saved().is_err());
        run(true, "script\n");
        run(false, "prompt\n");
        assert_eq!(saved().unwrap(), "script\nprompt\n");
        run(true, "again\n");
        assert_eq!(saved().unwrap(), "again\n");
        // after a restart it can still be saved; the next run starts anew
        state.printed.lock().unwrap()["s"].lock().unwrap().closed = true;
        assert_eq!(saved().unwrap(), "again\n");
        run(false, "cell\n");
        assert_eq!(saved().unwrap(), "cell\n");
        run(true, "");
        assert!(saved().is_err(), "an empty file is not what was asked for");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_session_answers_one_request_at_a_time() {
        let state = ReplState::default();
        let first = state.claim("s", false).unwrap();
        // a short request is waited for ...
        std::thread::scope(|scope| {
            let second = scope.spawn(|| state.claim("s", false).map(|_| ()));
            std::thread::sleep(Duration::from_millis(60));
            assert!(!second.is_finished());
            drop(first);
            assert_eq!(second.join().unwrap(), Ok(()));
        });
        // ... a running script is not, and other sessions are free
        state.running.lock().unwrap().insert("s".to_string(), 0);
        assert!(state.claim("s", false).is_err());
        assert!(state.claim("t", false).is_ok());
    }

    const LONG: (&str, &[&str]) = if cfg!(windows) { ("ping", &["-n", "30", "127.0.0.1"]) } else { ("sleep", &["30"]) };

    fn long_process() -> std::process::Child {
        std::process::Command::new(LONG.0).args(LONG.1).stdout(std::process::Stdio::null()).spawn().unwrap()
    }

    #[test]
    fn a_page_that_loads_again_finds_no_interpreter_of_a_tab_and_no_run() {
        let state = ReplState::default();
        for key in ["qu-tab:/1", SHARED_SESSION] {
            let (rx, child) = tauri::api::process::Command::new(LONG.0).args(LONG.1).spawn().unwrap();
            state.inner.lock().unwrap().insert(key.to_string(), ReplKernel { child, rx });
            state.record(key, true);
        }
        let mut script = long_process();
        state.running.lock().unwrap().insert("qu-tab:/2".to_string(), script.id());
        page_started(&state);
        let left: Vec<String> = state.inner.lock().unwrap().keys().cloned().collect();
        assert_eq!(left, [SHARED_SESSION]);
        assert_eq!(state.printed.lock().unwrap().len(), 1);
        assert!(!script.wait().unwrap().success());
        let shared = state.inner.lock().unwrap().remove(SHARED_SESSION).unwrap();
        shared.child.kill().unwrap();
    }

    #[test]
    fn stop_pressed_twice_is_no_error_and_a_failed_stop_can_be_repeated() {
        let state = ReplState::default();
        let mut long = long_process();
        state.running.lock().unwrap().insert("s".to_string(), long.id());
        assert_eq!(stop_run(&state, "s"), Ok(true));
        long.wait().unwrap();
        assert_eq!(stop_run(&state, "s"), Ok(true));
        // no process has this id
        state.running.lock().unwrap().insert("t".to_string(), 0x7fff_fff3);
        assert!(stop_run(&state, "t").is_err());
        assert!(!state.stopped.lock().unwrap().contains("t"));
    }

    #[test]
    fn an_export_that_failed_gives_the_engines_reason() {
        let v = serde_json::json!({"op": "export", "success": false, "error": "no figure"});
        assert_eq!(export_result(&v), Err("no figure".to_string()));
        let v = serde_json::json!({"op": "export", "success": true, "written": ["a.pdf"]});
        assert_eq!(export_result(&v), Ok(vec!["a.pdf".to_string()]));
    }
}
