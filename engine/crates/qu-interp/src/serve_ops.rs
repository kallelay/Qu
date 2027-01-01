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
use std::sync::Arc;
use std::time::{Duration, Instant};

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
}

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
    let root = std::fs::canonicalize(dir).map_err(|err| EvalError {
        msg: format!("{who}: cannot serve folder `{dir}`: {err}"),
    })?;
    if !root.is_dir() {
        return e(format!("{who}: `{dir}` is not a folder"));
    }
    Ok(Site { who, root, api, prefix, max_body, max_requests, pages: Arc::new(Pages::default()), guard: None })
}

pub fn call(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    check_options("serve", style, &["api", "prefix", "open", "max_requests", "max_body"])?;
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
    let mut dir = match arg_get(args, 0) {
        Some(_) => text_arg(args, 0)?,
        None => ".".to_string(),
    };
    let mut page = text(WHO, style, "page")?;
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
        p if Path::new(p).is_file() => Browser::Program(std::path::absolute(p).unwrap_or_else(|_| p.into())),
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
    let full = std::path::absolute(&path).unwrap_or_else(|_| PathBuf::from(&path));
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

/// Takes the connections and reads the requests, on threads of its own; what
/// they ask for is answered one after another by the program.
pub(crate) struct Desk {
    pub(crate) requests: mpsc::Receiver<(Request, TcpStream)>,
    stop: Arc<AtomicBool>,
    accept: std::thread::JoinHandle<()>,
}

impl Desk {
    pub(crate) fn open(listener: TcpListener, max_body: usize, who: &str) -> R<Desk> {
        listener.set_nonblocking(true).map_err(|err| EvalError {
            msg: format!("{who}: could not configure the listener: {err}"),
        })?;
        let stop = Arc::new(AtomicBool::new(false));
        let active = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = mpsc::channel::<(Request, TcpStream)>();
        let accept_stop = stop.clone();
        let refusing = Arc::new(AtomicUsize::new(0));
        let accept = std::thread::spawn(move || {
            while !accept_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let mut stream = stream;
                        let _ = stream.set_nonblocking(false);
                        if active.load(Ordering::Relaxed) >= MAX_READERS {
                            let busy = |s: &mut TcpStream| {
                                respond_simple(s, 503, "Service Unavailable", "too many connections\n")
                            };
                            if refusing.load(Ordering::Relaxed) >= MAX_REFUSERS {
                                // Never hold up the accept loop: past the cap the
                                // reply is sent and the connection closed.
                                busy(&mut stream);
                                continue;
                            }
                            refusing.fetch_add(1, Ordering::Relaxed);
                            let refusing = refusing.clone();
                            std::thread::spawn(move || {
                                busy(&mut stream);
                                discard_rest(&mut stream);
                                refusing.fetch_sub(1, Ordering::Relaxed);
                            });
                            continue;
                        }
                        active.fetch_add(1, Ordering::Relaxed);
                        let tx = tx.clone();
                        let active = active.clone();
                        std::thread::spawn(move || {
                            match read_request(&mut stream, max_body) {
                                Ok(req) => {
                                    let _ = tx.send((req, stream));
                                }
                                Err((code, reason, msg)) => {
                                    respond_simple(&mut stream, code, reason, &msg);
                                    discard_rest(&mut stream);
                                }
                            }
                            active.fetch_sub(1, Ordering::Relaxed);
                        });
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
                    Err(_) => std::thread::sleep(Duration::from_millis(20)),
                }
            }
            // `listener` drops here, freeing the port.
        });
        Ok(Desk { requests: rx, stop, accept })
    }

    /// Frees the port.
    pub(crate) fn close(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.accept.join();
    }
}

/// Serve until `stop_server()`, `exit()`, `max_requests`, an interrupt, or
/// (with a window) until the window is closed.
fn run(interp: &mut Interp, listener: TcpListener, site: Site, mut window: Option<Window>) -> R<Value> {
    let mut timers = interp.serve_timers(site.who)?;
    let desk = Desk::open(listener, site.max_body, site.who)?;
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
        match desk.requests.recv_timeout(wait) {
            Ok((req, stream)) => {
                if !handle(interp, req, stream, &site) {
                    continue;
                }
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
    desk.close();
    result
}

// ------------------------------------------------------------ request reading

type ReadErr = (u16, &'static str, std::borrow::Cow<'static, str>);

fn read_request(stream: &mut TcpStream, max_body: usize) -> Result<Request, ReadErr> {
    let started = Instant::now();
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(10))).ok();
    let mut buf: Vec<u8> = Vec::with_capacity(1024);
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = find(&buf, b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEAD {
            return Err((431, "Request Header Fields Too Large", "request headers too large\n".into()));
        }
        if started.elapsed() > READ_DEADLINE {
            return Err((408, "Request Timeout", "request timed out\n".into()));
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Err((400, "Bad Request", "connection closed before the request was complete\n".into())),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(err) if matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                // per-read timeout hit; the overall deadline above decides
                continue;
            }
            Err(_) => return Err((400, "Bad Request", "could not read the request\n".into())),
        }
    };
    if head_end > MAX_HEAD {
        return Err((431, "Request Header Fields Too Large", "request headers too large\n".into()));
    }
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut body: Vec<u8> = buf[head_end + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split(' ');
    let (method, target, version) = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(m), Some(t), Some(v), None) if !m.is_empty() && t.starts_with('/') && v.starts_with("HTTP/1.") => (m, t, v),
        _ => return Err((400, "Bad Request", "malformed request line\n".into())),
    };
    let _ = version;
    let mut headers: Vec<(String, String)> = Vec::new();
    for l in lines {
        match l.split_once(':') {
            Some((k, v)) => headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string())),
            None => return Err((400, "Bad Request", "malformed header\n".into())),
        }
    }
    let header = |name: &str| headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
    if header("transfer-encoding").is_some() {
        return Err((501, "Not Implemented", "chunked request bodies are not supported; send a Content-Length\n".into()));
    }
    let want: usize = match header("content-length") {
        None => 0,
        Some(v) => v.parse().map_err(|_| (400u16, "Bad Request", "bad Content-Length\n".into()))?,
    };
    if want > max_body {
        let limit = if max_body % MAX_BODY == 0 { format!("{} MB", max_body / MAX_BODY) } else { format!("{max_body} bytes") };
        return Err((413, "Payload Too Large", format!("request body larger than {limit}\n").into()));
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
            return Err((408, "Request Timeout", "request timed out\n".into()));
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Err((400, "Bad Request", "connection closed before the body was complete\n".into())),
            Ok(n) => body.extend_from_slice(&chunk[..n]),
            Err(err) if matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => continue,
            Err(_) => return Err((400, "Bad Request", "could not read the request body\n".into())),
        }
    }
    body.truncate(want);

    let (raw_path, raw_query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target, ""),
    };
    let path = percent_decode(raw_path, false).ok_or((400u16, "Bad Request", "bad percent-encoding in the path\n".into()))?;
    let mut query: Vec<(String, String)> = Vec::new();
    for pair in raw_query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let (Some(k), Some(v)) = (percent_decode(k, true), percent_decode(v, true)) else {
            return Err((400, "Bad Request", "bad percent-encoding in the query\n".into()));
        };
        match query.iter_mut().find(|(ek, _)| *ek == k) {
            Some(slot) => slot.1 = v,
            None => query.push((k, v)),
        }
    }
    Ok(Request { method: method.to_ascii_uppercase(), path, query, headers, body })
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
    let header = |name: &str| req.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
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
pub(crate) fn admit(req: Request, mut stream: TcpStream, guard: Option<&Guard>, to_handler: bool) -> Option<(Request, TcpStream)> {
    if let Some(guard) = guard {
        // The key is kept in a cookie that no script can read, and the
        // address is asked for again without it.
        if req.method == "GET" && req.query.iter().any(|(k, v)| k == "_qu_key" && *v == guard.key) {
            let rest: Vec<(String, String)> = req.query.iter().filter(|(k, _)| k != "_qu_key").cloned().collect();
            let to = format!("Location: {}", address(&req.path, &rest));
            let cookie = format!("Set-Cookie: qu_{}={}; Path=/; HttpOnly; SameSite=Strict", guard.port, guard.key);
            write_response(&mut stream, 302, "Found", TEXT, b"", 0, false, &[&to, &cookie, "Cache-Control: no-store"]);
            return None;
        }
    }
    if refused(&req, guard, to_handler) {
        let msg = b"403 Forbidden: this address belongs to a program on this computer and answers its own page only\n";
        write_response(&mut stream, 403, "Forbidden", TEXT, msg, msg.len(), req.method == "HEAD", &[]);
        return None;
    }
    Some((req, stream))
}

/// Answer one request; `false` when it was the server's own business (the
/// connection of a page, the first request with the key).
fn handle(interp: &mut Interp, req: Request, stream: TcpStream, site: &Site) -> bool {
    let head_only = req.method == "HEAD";
    let prefix = &site.prefix;
    let api = site.api.as_deref().filter(|_| req.path == *prefix || req.path.starts_with(&format!("{prefix}/")));
    let Some((req, mut stream)) = admit(req, stream, site.guard.as_ref(), api.is_some()) else { return false };
    match req.path.as_str() {
        "/_qu/events" if req.method == "GET" => {
            if let Ok(mut spare) = stream.try_clone() {
                if !site.pages.add(stream) {
                    respond_simple(&mut spare, 503, "Service Unavailable", "too many open pages\n");
                }
            }
            return false;
        }
        "/_qu/app.js" if req.method == "GET" => {
            let js = app_window::page_script(prefix, site.guard.is_some());
            write_response(&mut stream, 200, "OK", "text/javascript; charset=utf-8", js.as_bytes(), js.len(), false, &["Cache-Control: no-cache"]);
            return false;
        }
        _ => {}
    }
    if let Some(f) = api {
        let reply = run_handler(interp, f, &req, prefix);
        let extra: Vec<&str> = reply.headers.iter().map(String::as_str).collect();
        write_response(&mut stream, reply.code, reason(reply.code), &reply.kind, &reply.body, reply.body.len(), head_only, &extra);
        return true;
    }
    if req.method != "GET" && req.method != "HEAD" {
        write_response(&mut stream, 405, "Method Not Allowed", TEXT, b"405 Method Not Allowed\n", 23, false, &["Allow: GET, HEAD"]);
        return true;
    }
    match resolve(&site.root, &req.path) {
        Resolved::NotFound => {
            write_response(&mut stream, 404, "Not Found", TEXT, b"404 Not Found\n", 14, head_only, &[]);
        }
        Resolved::Redirect => {
            let h = format!("Location: {}", address(&format!("{}/", req.path), &req.query).replace(['\r', '\n'], ""));
            write_response(&mut stream, 301, "Moved Permanently", TEXT, b"", 0, head_only, &[h.as_str()]);
        }
        Resolved::File(path) => match std::fs::read(&path) {
            Ok(mut bytes) => {
                let kind = content_type(&path);
                let mut extra: Vec<&str> = Vec::new();
                if site.guard.is_some() {
                    // a program's page is changed and started again: never an old copy
                    extra.push("Cache-Control: no-cache");
                    if kind.starts_with("text/html") {
                        bytes = app_window::with_script(&bytes);
                    }
                }
                let n = bytes.len();
                write_response(&mut stream, 200, "OK", kind, &bytes, n, head_only, &extra);
            }
            Err(_) => write_response(&mut stream, 404, "Not Found", TEXT, b"404 Not Found\n", 14, head_only, &[]),
        },
    }
    true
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
    pub(crate) fn send(&self, stream: &mut TcpStream) {
        let extra: Vec<&str> = self.headers.iter().map(String::as_str).collect();
        write_response(stream, self.code, reason(self.code), &self.kind, &self.body, self.body.len(), false, &extra);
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
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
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
    let kind = req.headers.iter().find(|(k, _)| k == "content-type").map(|(_, v)| v.as_str()).unwrap_or("");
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

fn respond_simple(stream: &mut TcpStream, code: u16, reason: &str, msg: &str) {
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok();
    write_response(stream, code, reason, "text/plain; charset=utf-8", msg.as_bytes(), msg.len(), false, &[]);
}

#[allow(clippy::too_many_arguments)]
fn write_response(
    stream: &mut TcpStream,
    code: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
    content_length: usize,
    head_only: bool,
    extra: &[&str],
) {
    let mut head = format!("HTTP/1.1 {code} {reason}\r\n");
    if !content_type.is_empty() {
        head.push_str(&format!("Content-Type: {content_type}\r\n"));
    }
    head.push_str(&format!("Content-Length: {content_length}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n"));
    for h in extra {
        head.push_str(h);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    if !head_only {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
    // only our side: a refused request may still have bytes to read off
    let _ = stream.shutdown(std::net::Shutdown::Write);
}
