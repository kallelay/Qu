//! `serve(port)` (v0.4.47) -- serve the current folder over HTTP, optionally
//! with a JSON API handler written in Qu.
//!
//! ```text
//! serve(8080)                                  # this folder, like `python -m http.server`
//! serve(8080, "site/")                         # another folder
//! serve(8080, api=handler)                     # /api/... goes to handler(req)
//! ```
//!
//! # Rules (one sentence each)
//! * A request whose path is `prefix` or starts with `prefix/` (default
//!   `/api`, only when `api=` is given) goes to the handler; every other
//!   request is a static-file request.
//! * Static: GET/HEAD only, `index.html` for a directory, no directory
//!   listing, nothing outside the folder, no dot-files.
//! * The handler gets `req` = `{method, path, query, headers, body}` and
//!   whatever it returns is sent as plain JSON (`to_json`); if it raises, the
//!   reply is a 500 with `{"error": "..."}` and the server keeps serving.
//!
//! # Safety defaults
//! Binds 127.0.0.1 only (`open=true` binds every interface). Header block
//! capped at 16 KB, body at 1 MB, and a request must arrive within 10 s: the
//! reading happens on a short-lived thread per connection, so one slow client
//! only ever occupies its own thread, never the server. `--sandbox` denies it
//! like the other network builtins. The handler itself runs one request at a
//! time on the calling interpreter.
//!
//! # Stopping
//! `stop_server()` in a handler or a timer returns after the answer is sent;
//! `max_requests=n` returns after `n` answered requests (this is what the
//! tests use); otherwise the call serves until the process is interrupted
//! (Ctrl+C, `--max-time`). `exit()` in a handler ends the program.
//!
//! # v0.4.52
//! `open_app(folder, api=handler)` is the same server behind a window of its
//! own (`app_window.rs`): a free port, a key that only that window has, and an
//! end when the window is closed. A handler can answer anything
//! (`http_reply`, `http_file`), `page_send` reaches the open pages, `every`
//! timers run while the server waits, and binary uploads arrive as bytes.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use crate::app_window::{self, Browser, Look, Pages, Window};
use crate::{arg_get, e, int_arg, style_entry, text_arg, EvalError, Interp, Value, R};

const MAX_HEAD: usize = 16 * 1024;
pub(crate) const MAX_BODY: usize = 1024 * 1024;
/// Only the program's own page can send to `open_app`.
const MAX_APP_BODY: usize = 64 * 1024 * 1024;
const READ_DEADLINE: Duration = Duration::from_secs(10);
const MAX_READERS: usize = 64;
/// Threads that send the 503 and then read off the refused request.
const MAX_REFUSERS: usize = 8;

pub(crate) struct Request {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
    /// HTTP/1.0
    old: bool,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// Does the client use the connection again? Browsers say so. A program
    /// that reads until the end of the connection does not, and gets one.
    fn keeps(&self) -> bool {
        !self.old && self.header("connection").is_some_and(|c| c.split(',').any(|w| w.trim().eq_ignore_ascii_case("keep-alive")))
    }
}

/// What a running server shares with the functions its handlers call.
pub(crate) struct Live {
    pub(crate) stop: bool,
    pub(crate) pages: Arc<Pages>,
    /// The process that shows the window, when it is known.
    pub(crate) browser: Option<u32>,
    /// Figures the program held when it began. `figure()` in a function that
    /// is called again and again keeps only some more of them.
    pub(crate) figures: usize,
}

/// What `serve` and `open_app` have in common.
struct Site {
    who: &'static str,
    root: PathBuf,
    api: Option<Arc<crate::FuncValue>>,
    prefix: String,
    max_body: usize,
    max_requests: Option<usize>,
    pages: Arc<Pages>,
    /// `open_app`: the address requests must be meant for, and the key.
    guard: Option<Guard>,
    /// Since when the program has been at work on something: a function, a timer.
    busy: Arc<Mutex<Option<SystemTime>>>,
}

#[derive(Clone)]
pub(crate) struct Guard {
    pub(crate) port: u16,
    pub(crate) key: String,
}

/// Unread options are only reported after a builtin returns, and these may
/// run for hours: refuse unknown ones up front.
pub(crate) fn check_options(who: &str, style: &[(String, Value)], known: &[&str]) -> R<()> {
    match style.iter().find(|(k, _)| !known.contains(&k.as_str())) {
        None => Ok(()),
        Some((k, _)) => {
            let list: Vec<String> = known.iter().map(|k| format!("{k}=")).collect();
            e(format!("{who}: unknown option `{k}` -- the options are {}", list.join(", ")))
        }
    }
}

fn whole(who: &str, style: &[(String, Value)], name: &str, min: f64, max: f64) -> R<Option<usize>> {
    let Some((_, v)) = style_entry(style, name) else { return Ok(None) };
    let n = v.as_num().map_err(|m| EvalError { msg: format!("{who}: {name}= {m}") })?;
    if !(n >= min) || n > max || n.fract() != 0.0 {
        let range = if max.is_finite() { format!("from {min} to {max}") } else { format!(">= {min}") };
        return e(format!("{who}: {name}= must be a whole number {range}, got {n}"));
    }
    Ok(Some(n as usize))
}

pub(crate) fn flag(who: &str, style: &[(String, Value)], name: &str) -> R<bool> {
    match style_entry(style, name) {
        None | Some((_, Value::Nothing)) => Ok(false),
        Some((_, v)) => crate::yes_or_no(who, name, v),
    }
}

pub(crate) fn text(who: &str, style: &[(String, Value)], name: &str) -> R<Option<String>> {
    match style_entry(style, name) {
        None => Ok(None),
        Some((_, Value::Str(s))) => Ok(Some(s.to_string())),
        Some((_, other)) => e(format!("{who}: {name}= must be a string, found {}", other.type_name())),
    }
}

/// `open_app("site", answer)`, `serve(8080, answer)`: the function may stand
/// last without `api=` (v0.4.54). What nobody reads is refused.
fn take_function(who: &str, args: &[Value], style: &[(String, Value)], most: usize) -> R<(Vec<Value>, Vec<(String, Value)>)> {
    let (mut args, mut style) = (args.to_vec(), style.to_vec());
    if matches!(args.last(), Some(Value::Func(_))) {
        if style.iter().any(|(k, _)| k == "api") {
            return e(format!("{who}: the function that answers is given twice, once with api="));
        }
        style.extend(args.pop().map(|f| ("api".to_string(), f)));
    }
    if args.len() > most {
        let what = if most == 1 { "the folder" } else { "the port and the folder" };
        return e(format!("{who}: takes {what} and the function that answers, but got {} there", args[most].type_name()));
    }
    Ok((args, style))
}

fn site(who: &'static str, dir: &str, style: &[(String, Value)], max_body: usize) -> R<Site> {
    let api = match style_entry(style, "api") {
        None => None,
        Some((_, Value::Func(f))) => Some(f.clone()),
        Some((_, other)) => {
            let example = if who == "serve" { "serve(8080, api=handler)" } else { "open_app(\"app\", api=handler)" };
            return e(format!(
                "{who}: api= must be a function taking one argument (the request), found {} -- pass the function itself, e.g. {example}",
                other.type_name()
            ));
        }
    };
    let prefix = match style_entry(style, "prefix") {
        None => "/api".to_string(),
        Some((_, Value::Str(s))) => s.to_string(),
        Some((_, other)) => return e(format!("{who}: prefix= must be a string like \"/api\", found {}", other.type_name())),
    };
    if !prefix.starts_with('/') {
        return e(format!("{who}: prefix= must start with \"/\", got \"{prefix}\""));
    }
    let prefix = prefix.trim_end_matches('/').to_string();
    if prefix.is_empty() {
        return e(format!("{who}: prefix= cannot be \"/\" -- that would send every request, static files included, to the handler"));
    }
    let max_requests = whole(who, style, "max_requests", 1.0, f64::INFINITY)?;
    let max_body = whole(who, style, "max_body", 1.0, 2e9)?.unwrap_or(max_body);
    let root = std::fs::canonicalize(crate::qfs::path(dir)).map_err(|err| EvalError {
        msg: format!("{who}: cannot serve folder `{dir}`: {err}"),
    })?;
    if !root.is_dir() {
        return e(format!("{who}: `{dir}` is not a folder"));
    }
    Ok(Site { who, root, api, prefix, max_body, max_requests, pages: Arc::new(Pages::default()), guard: None, busy: Arc::default() })
}

pub fn call(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    check_options("serve", style, &["api", "prefix", "open", "max_requests", "max_body"])?;
    let (args, style) = &take_function("serve", args, style, 2)?;
    let port = int_arg(args, 0)?;
    if !(0..=65535).contains(&port) {
        return e(format!("serve: port must be 0..=65535, got {port}"));
    }
    let dir = match arg_get(args, 1) {
        Some(_) => text_arg(args, 1)?,
        None => ".".to_string(),
    };
    let open = flag("serve", style, "open")?;
    let site = site("serve", &dir, style, MAX_BODY)?;
    refuse_second(interp, "serve")?;
    let host = if open { crate::qfs::every_address() } else { "127.0.0.1" };
    if open && host == "127.0.0.1" {
        interp.out.push_str("serve: QU_LISTEN_LOCAL is set, so other computers cannot connect in spite of open=true\n");
    }
    crate::qfs::may_connect("serve")?;
    let listener = TcpListener::bind((host, port as u16)).map_err(|err| EvalError {
        msg: format!("serve: could not bind {host}:{port}: {err}"),
    })?;
    let bound = listener.local_addr().map(|a| a.port()).unwrap_or(port as u16);
    interp.out.push_str(&format!(
        "serve: serving {} on http://{host}:{bound}/{}\n",
        dir,
        if site.api.is_some() { format!("  (requests under {} go to the handler)", site.prefix) } else { String::new() }
    ));
    interp.drain_out(true);
    run(interp, listener, site, None)
}

/// `open_app(folder, [api=], ...)` -- a program with a window of its own: the
/// folder's page is the surface, the handler does the work.
pub fn open_app(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const WHO: &str = "open_app";
    check_options(WHO, style, &["api", "page", "width", "height", "hidden", "single", "browser", "prefix", "max_body", "max_requests"])?;
    let (args, style) = &take_function(WHO, args, style, 1)?;
    let mut dir = match arg_get(args, 0) {
        Some(_) => text_arg(args, 0)?,
        None => ".".to_string(),
    };
    let mut page = text(WHO, style, "page")?;
    dir = crate::qfs::normalize_os_path(&dir).into_owned();
    let (found, mut home) = crate::program_ops::surface(interp, WHO, &dir, page.as_deref().unwrap_or_default())?;
    dir = found.to_string_lossy().into_owned();
    // `open_app("tool.html")`: that page of its folder
    let file = Path::new(&dir);
    if file.is_file() {
        if page.is_some() {
            return e(format!("{WHO}: `{dir}` is a page already, so page= has nothing to add -- give the folder and page=, or the page alone"));
        }
        page = file.file_name().map(|n| pct_encode(&n.to_string_lossy()));
        dir = match file.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_string_lossy().into_owned(),
            _ => ".".to_string(),
        };
        home = home.and_then(|h| h.parent().map(Path::to_path_buf));
    }
    let page = page.unwrap_or_default();
    let page = page.trim_start_matches('/');
    if page.contains(|c: char| c.is_control() || c == '\\') || page.contains("://") {
        return e(format!("{WHO}: page= is a page of the folder, like \"index.html\" or \"index.html?name=x\", got \"{page}\""));
    }
    let width = whole(WHO, style, "width", 100.0, 20000.0)?.unwrap_or(1200) as u32;
    let height = whole(WHO, style, "height", 100.0, 20000.0)?.unwrap_or(800) as u32;
    let hidden = flag(WHO, style, "hidden")?;
    let single = flag(WHO, style, "single")?;
    let browser = browser_named(WHO, text(WHO, style, "browser")?.as_deref().unwrap_or("auto"))?;
    if hidden && matches!(browser, Browser::Default) {
        return e(format!("{WHO}: the default browser cannot be hidden -- leave out browser= or hidden="));
    }
    let mut site = site(WHO, &dir, style, MAX_APP_BODY)?;
    // What the page saves belongs to the program, not to the folder that this
    // version of it was unpacked to.
    let home = home.unwrap_or_else(|| site.root.clone());
    let start = resolve(&site.root, &format!("/{}", percent_decode(page.split(['?', '#']).next().unwrap_or(""), false).unwrap_or_default()));
    if !matches!(start, Resolved::File(_)) {
        return e(format!("{WHO}: there is no {} in `{dir}`", if page.is_empty() { "index.html" } else { page }));
    }
    refuse_second(interp, WHO)?;

    let (listener, slot) = stable_listener(WHO, &home)?;
    let running = app_window::running_file(&app_window::profile_dir(&home, 0), Path::new(&interp.script_name), page);
    if single && !hidden && slot != 0 && app_window::show_running(&running) {
        return Ok(Value::Nothing);
    }
    let port = listener.local_addr().map_err(|err| EvalError { msg: format!("{WHO}: {err}") })?.port();
    let key = app_window::secret();
    let (path, rest) = page.split_at(page.find(['?', '#']).unwrap_or(page.len()));
    let (query, anchor) = rest.split_at(rest.find('#').unwrap_or(rest.len()));
    let query = query.trim_start_matches('?');
    let url = format!(
        "http://127.0.0.1:{port}/{path}?{query}{}_qu_key={key}{anchor}",
        if query.is_empty() { "" } else { "&" }
    );
    site.guard = Some(Guard { port, key });
    let look = Look { url: &url, width, height, hidden, profile: app_window::profile_dir(&home, slot) };
    let (mut window, note) = Window::open(&browser, &look).map_err(|m| EvalError { msg: format!("{WHO}: {m}") })?;
    if !hidden && (single || slot == 0) {
        app_window::note_running(&running, window.process());
    }
    if let Some(note) = note {
        interp.out.push_str(&format!("open_app: {note}\n"));
    }
    if matches!(browser, Browser::None) {
        interp.out.push_str(&format!("open_app: {url}\n"));
    }
    interp.drain_out(true);
    run(interp, listener, site, Some(window))
}

pub(crate) fn browser_named(who: &str, name: &str) -> R<Browser> {
    Ok(match name {
        "auto" => Browser::Auto,
        "default" => Browser::Default,
        "none" => Browser::None,
        p if crate::qfs::path(p).is_file() => {
            let real = crate::qfs::path(p);
            Browser::Program(std::path::absolute(&real).unwrap_or(real))
        }
        p => return e(format!("{who}: browser= is \"auto\", \"default\", \"none\" or the path of a browser program; there is no file `{p}`")),
    })
}

/// The same folder gets the same port at every start, because a browser
/// keeps what a page saves (`localStorage`) per port. A second window of
/// the same program takes the next one, with a profile of its own: the
/// second value counts them.
pub(crate) fn stable_listener(who: &str, root: &Path) -> R<(TcpListener, u32)> {
    crate::qfs::may_connect(who)?;
    let first = 20000 + (app_window::folder_number(root) % 12000) as u16;
    for slot in 0..8u16 {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", first + slot)) {
            return Ok((l, u32::from(slot)));
        }
    }
    let l = TcpListener::bind(("127.0.0.1", 0)).map_err(|err| EvalError { msg: format!("{who}: no free port: {err}") })?;
    let port = l.local_addr().map(|a| a.port()).unwrap_or(0);
    Ok((l, u32::from(port)))
}

fn refuse_second(interp: &Interp, who: &str) -> R<()> {
    if interp.server.is_some() {
        return e(format!("{who}: this program is already running a server; a handler cannot start another one"));
    }
    Ok(())
}

/// `stop_server()` -- end the running `serve`/`open_app` after this answer.
pub fn stop_server(interp: &mut Interp) -> R<Value> {
    match &mut interp.server {
        Some(live) => {
            live.stop = true;
            Ok(Value::Nothing)
        }
        None => e("stop_server: no serve(...) or open_app(...) is running here -- call it in the api= function or in a timer"),
    }
}

/// `page_send(event, [value])` -- to every open page; how many got it.
pub fn page_send(interp: &mut Interp, args: &[Value]) -> R<Value> {
    let event = text_arg(args, 0)?;
    if event.is_empty() || event.starts_with('_') || event.contains(|c: char| c.is_control() || c.is_whitespace()) {
        return e(format!("page_send: \"{event}\" cannot be an event name -- one word, not starting with `_`"));
    }
    let data = match arg_get(args, 1) {
        Some(v) => crate::json_ops::to_json_text(v).map_err(|err| EvalError { msg: format!("page_send: {}", err.msg) })?,
        None => "null".to_string(),
    };
    match &interp.server {
        Some(live) => Ok(Value::Num(live.pages.send(&event, &data) as f64)),
        None => e("page_send: no serve(...) or open_app(...) is running here -- call it in the api= function or in a timer"),
    }
}

/// Marks the record a handler returns to answer something else than JSON.
const ANSWER: &str = "__qu_http";

/// `http_reply(body, [type=], [status=200], [headers=])`
pub fn http_reply(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const WHO: &str = "http_reply";
    check_options(WHO, style, &["type", "status", "headers"])?;
    let body = arg_get(args, 0).cloned().unwrap_or(Value::Nothing);
    let kind = text(WHO, style, "type")?;
    let (kind, body) = match (kind, body) {
        (Some(k), v @ (Value::Str(_) | Value::Nothing)) => (k, v),
        (Some(k), v) => {
            // checked here, where the mistake is, not when the answer is sent
            crate::bytes_ops::to_bytes(&v, WHO)?;
            (k, v)
        }
        (None, v @ Value::Str(_)) => ("text/plain; charset=utf-8".to_string(), v),
        (None, Value::Nothing) => (String::new(), Value::Nothing),
        (None, v) => ("application/json; charset=utf-8".to_string(), Value::Str(crate::json_ops::to_json_text(&v)?.into())),
    };
    answer(WHO, style, kind, body, "body")
}

/// `http_file(path, [type=], [download=], [status=200], [headers=])`
pub fn http_file(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const WHO: &str = "http_file";
    check_options(WHO, style, &["type", "download", "status", "headers"])?;
    let path = text_arg(args, 0)?;
    let real = crate::qfs::path(&path);
    let full = std::path::absolute(&real).unwrap_or(real);
    if !full.is_file() {
        return e(format!("{WHO}: there is no file `{path}`"));
    }
    let kind = text(WHO, style, "type")?.unwrap_or_else(|| content_type(&full).to_string());
    answer(WHO, style, kind, Value::Str(full.to_string_lossy().into_owned().into()), "file")
}

fn answer(who: &str, style: &[(String, Value)], kind: String, body: Value, what: &str) -> R<Value> {
    let status = whole(who, style, "status", 200.0, 599.0)?.unwrap_or(200);
    let mut lines: Vec<Value> = Vec::new();
    let mut add = |k: &str, v: String| -> R<()> {
        let name_ok = !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !name_ok || v.contains(|c: char| c.is_control()) {
            return e(format!("{who}: `{k}: {v}` cannot be a header"));
        }
        if ["content-length", "content-type", "connection", "transfer-encoding"].contains(&k.to_ascii_lowercase().as_str()) {
            return e(format!("{who}: the header {k} is set by the server{}", if k.eq_ignore_ascii_case("content-type") { " -- use type=" } else { "" }));
        }
        lines.push(Value::Str(format!("{k}: {v}").into()));
        Ok(())
    };
    match style_entry(style, "headers") {
        None => {}
        Some((_, Value::Record(r))) => {
            for (k, v) in r.iter() {
                add(k, crate::display_value(v))?;
            }
        }
        Some((_, Value::Dict(d))) => {
            for (k, v) in d.iter() {
                add(k, crate::display_value(v))?;
            }
        }
        Some((_, other)) => return e(format!("{who}: headers= must be a record or a dict, found {}", other.type_name())),
    }
    if let Some(name) = text(who, style, "download")? {
        if name.contains(|c: char| c.is_control()) {
            return e(format!("{who}: download= is a file name"));
        }
        add("Content-Disposition", format!("attachment; filename*=UTF-8''{}", pct_encode(&name)))?;
    }
    if kind.contains(|c: char| c.is_control()) {
        return e(format!("{who}: type= is a content type like \"text/html\""));
    }
    Ok(Value::Record(Arc::new(vec![
        (ANSWER.to_string(), Value::Str(what.into())),
        ("type".to_string(), Value::Str(kind.into())),
        ("status".to_string(), Value::Num(status as f64)),
        ("headers".to_string(), Value::List(Arc::new(lines))),
        ("body".to_string(), body),
    ])))
}

/// Connections that are kept for the next request. A browser opens six to one
/// server; more come from several computers.
const MAX_KEPT: usize = 32;
const KEPT_FOR: Duration = Duration::from_secs(60);

/// What can be answered without the program: gives back what cannot.
pub(crate) type Front = Arc<dyn Fn(Request, Line) -> Option<(Request, Line)> + Send + Sync>;

/// A connection that waits for its answer. Afterwards it goes back to its
/// thread, which reads the next request, or it is closed.
pub(crate) struct Line {
    stream: Option<TcpStream>,
    back: Option<mpsc::Sender<TcpStream>>,
    answered: bool,
}

impl Line {
    /// The connection itself, for good.
    pub(crate) fn take(mut self) -> Option<TcpStream> {
        self.back = None;
        self.stream.take()
    }

    fn write(&mut self, code: u16, kind: &str, body: &[u8], head_only: bool, extra: &[&str]) {
        let Some(stream) = &mut self.stream else { return };
        let keep = self.back.is_some();
        self.answered = write_response(stream, code, reason(code), kind, body, head_only, keep, extra);
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        // One without its whole answer is closed: the browser would wait.
        if let (true, Some(back), Some(stream)) = (self.answered, self.back.take(), self.stream.take()) {
            let _ = back.send(stream);
        }
    }
}

#[derive(Default)]
struct Counts {
    /// It is over: nothing is answered any more.
    stop: AtomicBool,
    /// Connections whose first request is being read.
    reading: AtomicUsize,
    refusing: AtomicUsize,
    kept: AtomicUsize,
    /// Answers that are being written without the program.
    writing: AtomicUsize,
}

/// Takes the connections and reads the requests, on threads of its own; what
/// they ask for is answered one after another by the program, unless `front`
/// has done it already.
pub(crate) struct Desk {
    pub(crate) requests: mpsc::Receiver<(Request, Line)>,
    counts: Arc<Counts>,
    port: u16,
    accept: std::thread::JoinHandle<()>,
}

impl Desk {
    pub(crate) fn open(listener: TcpListener, max_body: usize, who: &str, front: Option<Front>) -> R<Desk> {
        let port = listener.local_addr().map(|a| a.port()).map_err(|err| EvalError { msg: format!("{who}: {err}") })?;
        let counts = Arc::new(Counts::default());
        let (tx, rx) = mpsc::channel::<(Request, Line)>();
        let shared = counts.clone();
        let accept = std::thread::spawn(move || {
            while !shared.stop.load(Ordering::SeqCst) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                };
                if shared.stop.load(Ordering::SeqCst) {
                    break;
                }
                // an answer goes out at once, not when the next one fills a packet
                stream.set_nodelay(true).ok();
                if shared.reading.load(Ordering::Relaxed) >= MAX_READERS {
                    let busy = |s: &mut TcpStream| respond_simple(s, 503, "too many connections\n");
                    if shared.refusing.load(Ordering::Relaxed) >= MAX_REFUSERS {
                        // Never hold up the accept loop: past the cap the
                        // reply is sent and the connection closed.
                        busy(&mut stream);
                        continue;
                    }
                    shared.refusing.fetch_add(1, Ordering::Relaxed);
                    let shared = shared.clone();
                    std::thread::spawn(move || {
                        busy(&mut stream);
                        discard_rest(&mut stream);
                        shared.refusing.fetch_sub(1, Ordering::Relaxed);
                    });
                    continue;
                }
                shared.reading.fetch_add(1, Ordering::Relaxed);
                let (tx, shared, front) = (tx.clone(), shared.clone(), front.clone());
                std::thread::spawn(move || one_line(stream, &tx, &shared, front.as_ref(), max_body));
            }
            // `listener` drops here, freeing the port.
        });
        Ok(Desk { requests: rx, counts, port, accept })
    }

    /// Frees the port and ends the connections. What is on its way arrives
    /// whole, unless the user stops the program: it may end right after this,
    /// and Windows throws away what a connection that is still open had to send.
    pub(crate) fn close(self, interp: &Interp) {
        let Desk { requests, counts, port, accept } = self;
        counts.stop.store(true, Ordering::SeqCst);
        // whoever waits for the program gets no answer
        drop(requests);
        let wait = |limit: Duration, busy: &dyn Fn() -> bool| {
            let asked = Instant::now();
            while busy() && asked.elapsed() < limit {
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        // The thread waits for a connection, so it gets one.
        let own = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let woken = TcpStream::connect_timeout(&own, Duration::from_secs(1)).is_ok();
        wait(Duration::from_secs(3), &|| !accept.is_finished());
        if woken && accept.is_finished() {
            let _ = accept.join();
        }
        let stopped = || interp.interrupt.as_ref().is_some_and(|f| f.load(Ordering::Relaxed));
        // A client that takes nothing for 10 s is given up by its own thread.
        wait(Duration::from_secs(600), &|| counts.writing.load(Ordering::SeqCst) > 0 && !stopped());
        // The rest hangs up by itself; one may be in the middle of a question.
        wait(Duration::from_secs(2), &|| counts.kept.load(Ordering::SeqCst) > 0);
    }
}

/// Everything that was sent still arrives.
fn hang_up(stream: TcpStream) {
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

/// The life of a connection: request, answer, and the next request.
fn one_line(mut stream: TcpStream, tx: &mpsc::Sender<(Request, Line)>, counts: &Arc<Counts>, front: Option<&Front>, max_body: usize) {
    struct One<'a>(&'a AtomicUsize);
    impl Drop for One<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }
    let count = |n: &'static str| {
        let n = match n {
            "kept" => &counts.kept,
            _ => &counts.writing,
        };
        n.fetch_add(1, Ordering::SeqCst);
        One(n)
    };
    // the accept loop has counted this one
    let mut reading = Some(One(&counts.reading));
    let mut kept = None;
    let mut buf: Vec<u8> = Vec::new();
    loop {
        let limit = if kept.is_some() { KEPT_FOR } else { READ_DEADLINE };
        if !wait_for_more(&mut stream, &mut buf, limit, &counts.stop) {
            return hang_up(stream);
        }
        let req = match read_request(&mut stream, &mut buf, max_body) {
            Ok(req) => req,
            Err((code, msg)) => {
                respond_simple(&mut stream, code, &msg);
                discard_rest(&mut stream);
                return;
            }
        };
        reading = None;
        // Counted before `stop` is asked: either this is not answered, or
        // `close` waits for it.
        let writing = count("writing");
        if counts.stop.load(Ordering::SeqCst) {
            return hang_up(stream);
        }
        if !req.keeps() {
            kept = None;
        } else if kept.is_none() && counts.kept.load(Ordering::SeqCst) < MAX_KEPT {
            kept = Some(count("kept"));
        }
        let (back, again) = mpsc::channel();
        let line = Line { stream: Some(stream), back: kept.is_some().then_some(back), answered: false };
        let left = match front {
            Some(front) => front(req, line),
            None => Some((req, line)),
        };
        drop(writing);
        if left.is_some_and(|job| tx.send(job).is_err()) {
            return;
        }
        match again.recv() {
            Ok(s) => stream = s,
            Err(_) => return,
        }
    }
}

/// Wait for the first bytes of a request. `false`: none came, so that there is
/// nothing to answer. A browser opens connections before it needs them.
fn wait_for_more(stream: &mut TcpStream, buf: &mut Vec<u8>, limit: Duration, stop: &AtomicBool) -> bool {
    let started = Instant::now();
    let mut chunk = [0u8; 4096];
    // so soon a connection ends that has nothing to do when it is over
    stream.set_read_timeout(Some(Duration::from_millis(100))).ok();
    while buf.is_empty() {
        if stop.load(Ordering::SeqCst) || started.elapsed() > limit {
            return false;
        }
        match stream.read(&mut chunk) {
            Ok(0) => return false,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(err) if matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return false,
        }
    }
    true
}

/// What needs nothing of the program: its files, the connections of its pages,
/// and everybody who is not let in. So a page is there while a function computes.
fn front(site: &Site) -> Front {
    let (root, prefix, has_api, pages) = (site.root.clone(), site.prefix.clone(), site.api.is_some(), site.pages.clone());
    let (guard, busy) = (site.guard.clone(), site.busy.clone());
    // counted one by one: that is left to the program
    let counted = site.max_requests.is_some();
    Arc::new(move |req, line| {
        let to_handler = has_api && is_call(&prefix, &req.path);
        let (req, mut line) = admit(req, line, guard.as_ref(), to_handler)?;
        match req.path.as_str() {
            "/_qu/events" if req.method == "GET" => {
                let stream = line.take()?;
                if let Ok(mut spare) = stream.try_clone() {
                    if !pages.add(stream) {
                        respond_simple(&mut spare, 503, "too many open pages\n");
                    }
                }
                return None;
            }
            "/_qu/app.js" if req.method == "GET" => {
                let js = app_window::page_script(&prefix, guard.is_some());
                send_kept(&req, &mut line, "text/javascript; charset=utf-8", js.as_bytes());
                return None;
            }
            _ => {}
        }
        if to_handler || counted {
            return Some((req, line));
        }
        let since = busy.lock().unwrap_or_else(|p| p.into_inner()).unwrap_or_else(SystemTime::now);
        let found = find_file(&req, &root, guard.is_some());
        // The function may be writing this file, or has yet to make it: then
        // the program answers, when the function is done.
        if found.changed_since(since) {
            return Some((req, line));
        }
        found.send(&req, &mut line);
        None
    })
}

fn is_call(prefix: &str, path: &str) -> bool {
    path.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Serve until `stop_server()`, `exit()`, `max_requests`, an interrupt, or
/// (with a window) until the window is closed.
fn run(interp: &mut Interp, listener: TcpListener, site: Site, mut window: Option<Window>) -> R<Value> {
    let mut timers = interp.serve_timers(site.who)?;
    let busy = site.busy.clone();
    let at_work = |now: bool| *busy.lock().unwrap_or_else(|p| p.into_inner()) = now.then(SystemTime::now);
    at_work(true);
    let desk = Desk::open(listener, site.max_body, site.who, Some(front(&site)))?;
    interp.server = Some(Live { stop: false, pages: site.pages.clone(), browser: None, figures: interp.figure_history.len() });
    let mut answered = 0usize;
    let result = loop {
        if let Some(live) = &mut interp.server {
            live.browser = window.as_mut().and_then(Window::process);
        }
        if let Some(flag) = &interp.interrupt {
            if flag.load(Ordering::Relaxed) {
                break e("interrupted");
            }
        }
        let wait = match interp.serve_due_timers(&mut timers) {
            Ok(next) => next.min(Duration::from_millis(50)),
            Err(err) => break Err(err),
        };
        interp.drain_out(true);
        if interp.server.as_ref().is_some_and(|l| l.stop) {
            break Ok(Value::Nothing);
        }
        at_work(false);
        let next = desk.requests.recv_timeout(wait);
        at_work(true);
        match next {
            Ok((req, line)) => {
                handle(interp, req, line, &site);
                interp.drain_out(true);
                if let Some(code) = interp.exit_code {
                    break e(format!("exit({code})"));
                }
                answered += 1;
                if site.max_requests.is_some_and(|m| answered >= m) {
                    break Ok(Value::Nothing);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => match window.as_mut().map(|w| w.closed(&site.pages)) {
                Some(Ok(true)) => break Ok(Value::Nothing),
                Some(Err(msg)) => break e(format!("{}: {msg}", site.who)),
                _ => {}
            },
            Err(mpsc::RecvTimeoutError::Disconnected) => break e(format!("{}: the listener stopped unexpectedly", site.who)),
        }
    };
    interp.server = None;
    if let Some(w) = &mut window {
        w.close(&site.pages);
    }
    site.pages.close_all();
    desk.close(interp);
    // and a page that came in meanwhile
    site.pages.close_all();
    result
}

// ------------------------------------------------------------ request reading

type ReadErr = (u16, std::borrow::Cow<'static, str>);

/// Read one request. `buf` has its first bytes, and afterwards those that
/// belong to the next one.
fn read_request(stream: &mut TcpStream, buf: &mut Vec<u8>, max_body: usize) -> Result<Request, ReadErr> {
    let started = Instant::now();
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(10))).ok();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = find(buf, b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEAD {
            return Err((431, "request headers too large\n".into()));
        }
        if started.elapsed() > READ_DEADLINE {
            return Err((408, "request timed out\n".into()));
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Err((400, "connection closed before the request was complete\n".into())),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(err) if matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                // per-read timeout hit; the overall deadline above decides
                continue;
            }
            Err(_) => return Err((400, "could not read the request\n".into())),
        }
    };
    if head_end > MAX_HEAD {
        return Err((431, "request headers too large\n".into()));
    }
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut body: Vec<u8> = buf.split_off(head_end + 4);
    buf.clear();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split(' ');
    let (method, target, version) = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(m), Some(t), Some(v), None) if !m.is_empty() && t.starts_with('/') && v.starts_with("HTTP/1.") => (m, t, v),
        _ => return Err((400, "malformed request line\n".into())),
    };
    let mut headers: Vec<(String, String)> = Vec::new();
    for l in lines {
        // What is read here in one way and in another by a server in front
        // of this one could hide a request in the body of the one before it.
        match l.split_once(':') {
            Some((k, v)) if !k.is_empty() && !k.contains(char::is_whitespace) && !l.contains(['\r', '\n', '\0']) => {
                headers.push((k.to_ascii_lowercase(), v.trim().to_string()));
            }
            _ => return Err((400, "malformed header\n".into())),
        }
    }
    let header = |name: &str| headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
    if header("transfer-encoding").is_some() {
        return Err((501, "chunked request bodies are not supported; send a Content-Length\n".into()));
    }
    let mut want = 0usize;
    for (i, (_, v)) in headers.iter().filter(|(k, _)| k == "content-length").enumerate() {
        let n = v.bytes().all(|b| b.is_ascii_digit()).then(|| v.parse().ok()).flatten();
        match n {
            Some(n) if i == 0 || n == want => want = n,
            _ => return Err((400, "bad Content-Length\n".into())),
        }
    }
    if want > max_body {
        let limit = if max_body % MAX_BODY == 0 { format!("{} MB", max_body / MAX_BODY) } else { format!("{max_body} bytes") };
        return Err((413, format!("request body larger than {limit}\n").into()));
    }
    // 10 s for a normal request, and a second more for each MB announced
    let deadline = READ_DEADLINE + Duration::from_secs((want / MAX_BODY) as u64);
    let mut chunk = vec![0u8; if want > 64 * 1024 { 64 * 1024 } else { 4096 }];
    body.reserve(want.saturating_sub(body.len()));
    if want > body.len() && header("expect").map_or(false, |v| v.eq_ignore_ascii_case("100-continue")) {
        let _ = stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    while body.len() < want {
        if started.elapsed() > deadline {
            return Err((408, "request timed out\n".into()));
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Err((400, "connection closed before the body was complete\n".into())),
            Ok(n) => body.extend_from_slice(&chunk[..n]),
            Err(err) if matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => continue,
            Err(_) => return Err((400, "could not read the request body\n".into())),
        }
    }
    *buf = body.split_off(want);

    let (raw_path, raw_query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target, ""),
    };
    let path = percent_decode(raw_path, false).ok_or((400u16, "bad percent-encoding in the path\n".into()))?;
    let mut query: Vec<(String, String)> = Vec::new();
    for pair in raw_query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let (Some(k), Some(v)) = (percent_decode(k, true), percent_decode(v, true)) else {
            return Err((400, "bad percent-encoding in the query\n".into()));
        };
        match query.iter_mut().find(|(ek, _)| *ek == k) {
            Some(slot) => slot.1 = v,
            None => query.push((k, v)),
        }
    }
    Ok(Request { method: method.to_ascii_uppercase(), path, query, headers, body, old: version == "HTTP/1.0" })
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// `a%20b` -> `a b`. `None`: not written correctly.
pub fn percent_decode(s: &str, plus_is_space: bool) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
                out.push(u8::from_str_radix(h, 16).ok()?);
                i += 3;
            }
            b'+' if plus_is_space => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

// ------------------------------------------------------------------ handling

/// Refuse what does not come from the page itself. A site in the user's
/// browser can send requests to 127.0.0.1 too, so a request that names another
/// origin never reaches a handler; `open_app` also wants its key and its name.
fn refused(req: &Request, guard: Option<&Guard>, to_handler: bool) -> bool {
    let header = |name: &str| req.header(name);
    let host = header("host").unwrap_or("");
    let foreign = header("origin").is_some_and(|o| o.split_once("://").map_or(true, |(_, h)| !h.eq_ignore_ascii_case(host)));
    let Some(guard) = guard else { return to_handler && foreign };
    let cookie = format!("qu_{}={}", guard.port, guard.key);
    let has_key = header("cookie").is_some_and(|c| c.split(';').any(|c| c.trim() == cookie));
    foreign || !has_key || host != format!("127.0.0.1:{}", guard.port)
}

const TEXT: &str = "text/plain; charset=utf-8";

/// Let a request in, or answer it here: the window's first one, which brings
/// the key, and those that do not belong to this program.
pub(crate) fn admit(req: Request, mut line: Line, guard: Option<&Guard>, to_handler: bool) -> Option<(Request, Line)> {
    if let Some(guard) = guard {
        // The key is kept in a cookie that no script can read, and the
        // address is asked for again without it.
        if req.method == "GET" && req.query.iter().any(|(k, v)| k == "_qu_key" && *v == guard.key) {
            let rest: Vec<(String, String)> = req.query.iter().filter(|(k, _)| k != "_qu_key").cloned().collect();
            let to = format!("Location: {}", address(&req.path, &rest));
            let cookie = format!("Set-Cookie: qu_{}={}; Path=/; HttpOnly; SameSite=Strict", guard.port, guard.key);
            line.write(302, TEXT, b"", false, &[&to, &cookie, "Cache-Control: no-store"]);
            return None;
        }
    }
    if refused(&req, guard, to_handler) {
        let msg = b"403 Forbidden: this address belongs to a program on this computer and answers its own page only\n";
        line.write(403, TEXT, msg, req.method == "HEAD", &[]);
        return None;
    }
    Some((req, line))
}

/// Answer a request that `front` has left to the program.
fn handle(interp: &mut Interp, req: Request, mut line: Line, site: &Site) {
    match site.api.as_deref().filter(|_| is_call(&site.prefix, &req.path)) {
        Some(f) => {
            let reply = run_handler(interp, f, &req, &site.prefix);
            let extra: Vec<&str> = reply.headers.iter().map(String::as_str).collect();
            line.write(reply.code, &reply.kind, &reply.body, req.method == "HEAD", &extra);
        }
        None => send_file(&req, &mut line, &site.root, site.guard.is_some()),
    }
}

/// A file of the folder, or why there is none.
fn send_file(req: &Request, line: &mut Line, root: &Path, own_page: bool) {
    find_file(req, root, own_page).send(req, line);
}

enum Found {
    NotAsked,
    Nothing,
    Elsewhere(String),
    File { kind: &'static str, bytes: Vec<u8>, changed: Option<SystemTime> },
}

fn find_file(req: &Request, root: &Path, own_page: bool) -> Found {
    if req.method != "GET" && req.method != "HEAD" {
        return Found::NotAsked;
    }
    match resolve(root, &req.path) {
        Resolved::NotFound => Found::Nothing,
        Resolved::Redirect => Found::Elsewhere(address(&format!("{}/", req.path), &req.query).replace(['\r', '\n'], "")),
        Resolved::File(path) => match std::fs::read(&path) {
            Ok(mut bytes) => {
                let kind = content_type(&path);
                if own_page && kind.starts_with("text/html") {
                    bytes = app_window::with_script(&bytes);
                }
                // asked after reading: it may have been changed meanwhile
                let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                Found::File { kind, bytes, changed }
            }
            Err(_) => Found::Nothing,
        },
    }
}

impl Found {
    fn changed_since(&self, then: SystemTime) -> bool {
        match self {
            Found::NotAsked | Found::Elsewhere(_) => false,
            Found::Nothing => true,
            // The clock of files is a little behind, and some disks count in
            // steps of two seconds.
            Found::File { changed: Some(at), .. } => {
                let whole = at.duration_since(SystemTime::UNIX_EPOCH).is_ok_and(|d| d.subsec_nanos() == 0);
                *at + Duration::from_millis(if whole { 2000 } else { 50 }) >= then
            }
            Found::File { changed: None, .. } => true,
        }
    }

    fn send(self, req: &Request, line: &mut Line) {
        let head_only = req.method == "HEAD";
        match self {
            Found::NotAsked => line.write(405, TEXT, b"405 Method Not Allowed\n", false, &["Allow: GET, HEAD"]),
            Found::Nothing => line.write(404, TEXT, b"404 Not Found\n", head_only, &[]),
            Found::Elsewhere(to) => line.write(301, TEXT, b"", head_only, &[&format!("Location: {to}")]),
            Found::File { kind, bytes, .. } => send_kept(req, line, kind, &bytes),
        }
    }
}

/// Something the browser may keep, and asks about before it uses it again: the
/// page of a program is changed and started again, and is never an old copy.
/// What is the same is not sent again, and the browser does not translate the
/// same script at every start.
fn send_kept(req: &Request, line: &mut Line, kind: &str, bytes: &[u8]) {
    let tag = format!("\"{:x}-{:016x}\"", bytes.len(), content_number(bytes));
    let same = req.header("if-none-match").is_some_and(|all| all.split(',').any(|t| matches!(t.trim(), "*") || t.trim().trim_start_matches("W/") == tag));
    let head = ["Cache-Control: no-cache", &format!("ETag: {tag}")];
    if same {
        line.write(304, "", b"", true, &head);
    } else {
        line.write(200, kind, bytes, req.method == "HEAD", &head);
    }
}

/// A number for these bytes. One other word of eight bytes always gives
/// another number, as every step can be undone.
fn content_number(bytes: &[u8]) -> u64 {
    let step = |h: u64, w: u64| (h ^ w).wrapping_mul(0x0100_0000_01b3).rotate_left(29);
    let mut words = bytes.chunks_exact(8);
    let h = words.by_ref().fold(0xcbf2_9ce4_8422_2325, |h, w| step(h, u64::from_le_bytes(w.try_into().expect("eight bytes"))));
    words.remainder().iter().fold(h, |h, b| step(h, u64::from(*b)))
}

/// A path and its query, encoded again for a `Location` header.
fn address(path: &str, query: &[(String, String)]) -> String {
    let path: Vec<String> = path.split('/').map(pct_encode).collect();
    let mut out = path.join("/");
    if !query.is_empty() {
        out.push('?');
        out.push_str(&query.iter().map(|(k, v)| format!("{}={}", pct_encode(k), pct_encode(v))).collect::<Vec<_>>().join("&"));
    }
    out
}

pub(crate) struct Reply {
    code: u16,
    kind: String,
    body: Vec<u8>,
    headers: Vec<String>,
}

impl Reply {
    pub(crate) fn html(text: &str) -> Self {
        Reply { code: 200, kind: "text/html; charset=utf-8".into(), body: text.as_bytes().to_vec(), headers: vec!["Cache-Control: no-store".into()] }
    }
    pub(crate) fn send(&self, line: &mut Line) {
        let extra: Vec<&str> = self.headers.iter().map(String::as_str).collect();
        line.write(self.code, &self.kind, &self.body, false, &extra);
    }
    pub(crate) fn json(code: u16, text: String) -> Self {
        Reply { code, kind: "application/json; charset=utf-8".into(), body: text.into_bytes(), headers: Vec::new() }
    }
    pub(crate) fn error(code: u16, msg: &str) -> Self {
        Self::json(code, format!("{{\"error\":{}}}", serde_json::to_string(msg).unwrap_or_else(|_| "\"error\"".into())))
    }
}

fn reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        410 => "Gone",
        408 => "Request Timeout",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        c if c < 300 => "OK",
        c if c < 400 => "Redirect",
        c if c < 500 => "Client Error",
        _ => "Server Error",
    }
}

/// Is a body of this content type text? Without one it is, if it can be.
fn is_text(kind: &str) -> bool {
    let kind = kind.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    kind.is_empty()
        || kind.starts_with("text/")
        || kind.starts_with("multipart/")
        || ["json", "xml", "javascript", "x-www-form-urlencoded"].iter().any(|t| kind.ends_with(t))
}

fn run_handler(interp: &mut Interp, f: &crate::FuncValue, req: &Request, prefix: &str) -> Reply {
    let kind = req.header("content-type").unwrap_or("");
    // An empty file is a file with 0 bytes.
    let body = if req.body.is_empty() && is_text(kind) {
        Value::Nothing
    } else if kind.to_ascii_lowercase().contains("json") {
        match serde_json::from_slice::<serde_json::Value>(&req.body) {
            Ok(j) => crate::general_json_to_value(&j),
            Err(err) => return Reply::error(400, &format!("request body is not valid JSON: {err}")),
        }
    } else {
        // A picture or a PDF is bytes: as text it would arrive damaged.
        match std::str::from_utf8(&req.body) {
            Ok(text) if is_text(kind) => Value::Str(text.to_string().into()),
            _ => Value::Vec(Arc::new(req.body.iter().map(|b| f64::from(*b)).collect())),
        }
    };
    let strs = |v: &[(String, String)]| -> Vec<(String, Value)> {
        v.iter().map(|(k, x)| (k.clone(), Value::Str(x.clone().into()))).collect()
    };
    let name = req.path.strip_prefix(prefix).unwrap_or("").trim_matches('/');
    let request = Value::Record(Arc::new(vec![
        ("method".to_string(), Value::Str(req.method.clone().into())),
        ("path".to_string(), Value::Str(req.path.clone().into())),
        ("name".to_string(), Value::Str(name.to_string().into())),
        ("query".to_string(), Value::Record(Arc::new(strs(&req.query)))),
        ("headers".to_string(), Value::Dict(Arc::new(strs(&req.headers).into()))),
        ("body".to_string(), body),
    ]));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| interp.call_func_value(f, vec![request])));
    match outcome {
        // `exit()` is an answer too: the program ends after it is sent.
        _ if interp.exit_code.is_some() => Reply::json(200, "null".into()),
        Ok(Ok(v)) => to_reply(&v).unwrap_or_else(|err| Reply::error(500, &err.msg)),
        Ok(Err(err)) => Reply::error(500, &err.msg),
        Err(_) => Reply::error(500, "the handler panicked"),
    }
}

fn to_reply(v: &Value) -> R<Reply> {
    let record = match v {
        Value::Record(r) if r.first().is_some_and(|(k, _)| k == ANSWER) => r,
        _ => return Ok(Reply::json(200, crate::json_ops::to_json_text(v)?)),
    };
    let field = |name: &str| record.iter().find(|(k, _)| k == name).map(|(_, v)| v);
    let text = |name: &str| field(name).map(crate::display_value).unwrap_or_default();
    let body = match field("body") {
        Some(Value::Str(path)) if text(ANSWER) == "file" => std::fs::read(&**path)
            .map_err(|err| EvalError { msg: format!("http_file: could not read `{path}`: {err}") })?,
        Some(Value::Str(s)) => s.as_bytes().to_vec(),
        None | Some(Value::Nothing) => Vec::new(),
        Some(v) => crate::bytes_ops::to_bytes(v, "http_reply")?,
    };
    let headers = match field("headers") {
        Some(Value::List(l)) => l.iter().map(crate::display_value).collect(),
        _ => Vec::new(),
    };
    let code = field("status").and_then(|v| v.as_num().ok()).unwrap_or(200.0) as u16;
    Ok(Reply { code, kind: text("type"), body, headers })
}

enum Resolved {
    File(PathBuf),
    Redirect,
    NotFound,
}

/// Map a decoded request path to a file under `root`, or say why not. Every
/// refusal is the same `NotFound`, so a probe learns nothing about the disk.
fn resolve(root: &Path, path: &str) -> Resolved {
    if path.contains('\0') || path.contains('\\') {
        return Resolved::NotFound;
    }
    let mut full = root.to_path_buf();
    for seg in path.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        // `..`, dot-files, drive letters / alternate streams (`c:`, `a:b`).
        if seg.starts_with('.') || seg.contains(':') {
            return Resolved::NotFound;
        }
        full.push(seg);
    }
    let Ok(canon) = std::fs::canonicalize(&full) else { return Resolved::NotFound };
    if !canon.starts_with(root) {
        return Resolved::NotFound;
    }
    if canon.is_dir() {
        if !path.ends_with('/') && canon != *root {
            return Resolved::Redirect;
        }
        let index = canon.join("index.html");
        return if index.is_file() { Resolved::File(index) } else { Resolved::NotFound };
    }
    if canon.is_file() {
        Resolved::File(canon)
    } else {
        Resolved::NotFound
    }
}

fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A picture of a canvas, from its file.
pub(crate) fn picture_reply(path: &str) -> Reply {
    match std::fs::read(path) {
        Ok(body) => Reply { code: 200, kind: content_type(Path::new(path)).into(), body, headers: vec!["Cache-Control: max-age=3600".into()] },
        Err(err) => Reply::error(404, &format!("`{path}`: {err}")),
    }
}

fn content_type(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "txt" | "md" | "qu" | "log" => "text/plain; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "wasm" => "application/wasm",
        "pdf" => "application/pdf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

// ------------------------------------------------------------------ writing

/// Read off what a refused client is still sending. Closing a socket with
/// unread bytes resets the connection, and the client can then lose the reply
/// it was just sent. Bounded, so a client that never stops cannot hold a
/// reader; runs on the connection's own thread, never on the accept loop.
fn discard_rest(stream: &mut TcpStream) {
    let started = Instant::now();
    stream.set_read_timeout(Some(Duration::from_millis(500))).ok();
    let mut chunk = [0u8; 16 * 1024];
    while started.elapsed() < Duration::from_secs(2) {
        match stream.read(&mut chunk) {
            Ok(n) if n > 0 => {}
            _ => break,
        }
    }
}

fn respond_simple(stream: &mut TcpStream, code: u16, msg: &str) {
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok();
    write_response(stream, code, reason(code), TEXT, msg.as_bytes(), false, false, &[]);
}

/// Did it arrive whole? Otherwise the connection is of no more use.
#[allow(clippy::too_many_arguments)]
fn write_response(stream: &mut TcpStream, code: u16, reason: &str, content_type: &str, body: &[u8], head_only: bool, keep: bool, extra: &[&str]) -> bool {
    let mut out = format!("HTTP/1.1 {code} {reason}\r\n");
    if !content_type.is_empty() {
        out.push_str(&format!("Content-Type: {content_type}\r\n"));
    }
    // These two have no body: the client would take it for the next answer.
    let bare = matches!(code, 204 | 304);
    if !bare {
        out.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    out.push_str(if keep { "Connection: keep-alive\r\n" } else { "Connection: close\r\n" });
    out.push_str("X-Content-Type-Options: nosniff\r\n");
    for h in extra {
        out.push_str(h);
        out.push_str("\r\n");
    }
    out.push_str("\r\n");
    let mut out = out.into_bytes();
    let body = if head_only || bare { &[][..] } else { body };
    // a small answer is one packet
    let together = body.len() <= 64 * 1024;
    if together {
        out.extend_from_slice(body);
    }
    let mut sent = stream.write_all(&out).is_ok();
    if !together {
        sent = sent && stream.write_all(body).is_ok();
    }
    sent = sent && stream.flush().is_ok();
    if !keep {
        // only our side: a refused request may still have bytes to read off
        let _ = stream.shutdown(std::net::Shutdown::Write);
    }
    sent
}
