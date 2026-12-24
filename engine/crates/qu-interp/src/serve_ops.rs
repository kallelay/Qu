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
//! `max_requests=n` returns after `n` answered requests (this is what the
//! tests use); otherwise the call serves until the process is interrupted
//! (Ctrl+C, `--max-time`).

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{arg_get, e, int_arg, style_entry, text_arg, EvalError, Interp, Value, R};

const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 1024 * 1024;
const READ_DEADLINE: Duration = Duration::from_secs(10);
const MAX_READERS: usize = 64;
/// Threads that send the 503 and then read off the refused request.
const MAX_REFUSERS: usize = 8;

struct Request {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

pub fn call(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    // The generic "unread keyword" check only runs after a builtin returns,
    // and this one may serve for hours: refuse unknown options up front.
    for (k, _) in style {
        if !["api", "prefix", "open", "max_requests"].contains(&k.as_str()) {
            return e(format!(
                "serve: unknown option `{k}` -- the options are api=, prefix=, open= and max_requests="
            ));
        }
    }
    let port = int_arg(args, 0)?;
    if !(0..=65535).contains(&port) {
        return e(format!("serve: port must be 0..=65535, got {port}"));
    }
    let dir = match arg_get(args, 1) {
        Some(_) => text_arg(args, 1)?,
        None => ".".to_string(),
    };
    let api = match style_entry(style, "api") {
        None => None,
        Some((_, Value::Func(f))) => Some(f.clone()),
        Some((_, other)) => {
            return e(format!(
                "serve: api= must be a function taking one argument (the request), found {} -- pass the function itself, e.g. serve(8080, api=handler)",
                other.type_name()
            ))
        }
    };
    let prefix = match style_entry(style, "prefix") {
        None => "/api".to_string(),
        Some((_, Value::Str(s))) => s.to_string(),
        Some((_, other)) => return e(format!("serve: prefix= must be a string like \"/api\", found {}", other.type_name())),
    };
    if !prefix.starts_with('/') {
        return e(format!("serve: prefix= must start with \"/\", got \"{prefix}\""));
    }
    let prefix = prefix.trim_end_matches('/').to_string();
    if prefix.is_empty() {
        return e("serve: prefix= cannot be \"/\" -- that would send every request, static files included, to the handler");
    }
    let open = match style_entry(style, "open") {
        None => false,
        Some((_, Value::Bool(b))) => *b,
        Some((_, other)) => return e(format!("serve: open= must be true or false, found {}", other.type_name())),
    };
    let max_requests = match style_entry(style, "max_requests") {
        None => None,
        Some((_, v)) => {
            let n = v.as_num().map_err(|m| EvalError { msg: format!("serve: max_requests= {m}") })?;
            if n < 1.0 || n.fract() != 0.0 {
                return e(format!("serve: max_requests= must be a whole number >= 1, got {n}"));
            }
            Some(n as usize)
        }
    };

    let root = std::fs::canonicalize(&dir).map_err(|err| EvalError {
        msg: format!("serve: cannot serve folder `{dir}`: {err}"),
    })?;
    if !root.is_dir() {
        return e(format!("serve: `{dir}` is not a folder"));
    }
    let host = if open { "0.0.0.0" } else { "127.0.0.1" };
    let listener = TcpListener::bind((host, port as u16)).map_err(|err| EvalError {
        msg: format!("serve: could not bind {host}:{port}: {err}"),
    })?;
    let bound = listener.local_addr().map(|a| a.port()).unwrap_or(port as u16);
    listener.set_nonblocking(true).map_err(|err| EvalError {
        msg: format!("serve: could not configure the listener: {err}"),
    })?;

    interp.out.push_str(&format!(
        "serve: serving {} on http://{}:{}/{}\n",
        dir,
        if open { "0.0.0.0" } else { "127.0.0.1" },
        bound,
        if api.is_some() { format!("  (requests under {prefix} go to the handler)") } else { String::new() }
    ));
    interp.drain_out(true);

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
                        match read_request(&mut stream) {
                            Ok(req) => {
                                let _ = tx.send((req, stream));
                            }
                            Err((code, reason, msg)) => {
                                respond_simple(&mut stream, code, reason, msg);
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

    let mut answered = 0usize;
    let result = loop {
        if let Some(flag) = &interp.interrupt {
            if flag.load(Ordering::Relaxed) {
                break e("interrupted");
            }
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok((req, stream)) => {
                handle(interp, req, stream, &root, api.as_deref_fn(), &prefix);
                interp.drain_out(true);
                answered += 1;
                if max_requests.map_or(false, |m| answered >= m) {
                    break Ok(Value::Nothing);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break e("serve: the listener stopped unexpectedly"),
        }
    };
    stop.store(true, Ordering::Relaxed);
    let _ = accept.join();
    result
}

/// Tiny helper so `api` (an `Option<Arc<FuncValue>>`) can be passed by reference.
trait AsDerefFn {
    fn as_deref_fn(&self) -> Option<&crate::FuncValue>;
}
impl AsDerefFn for Option<Arc<crate::FuncValue>> {
    fn as_deref_fn(&self) -> Option<&crate::FuncValue> {
        self.as_ref().map(|a| a.as_ref())
    }
}

// ------------------------------------------------------------ request reading

type ReadErr = (u16, &'static str, &'static str);

fn read_request(stream: &mut TcpStream) -> Result<Request, ReadErr> {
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
            return Err((431, "Request Header Fields Too Large", "request headers too large\n"));
        }
        if started.elapsed() > READ_DEADLINE {
            return Err((408, "Request Timeout", "request timed out\n"));
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Err((400, "Bad Request", "connection closed before the request was complete\n")),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(err) if matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                // per-read timeout hit; the overall deadline above decides
                continue;
            }
            Err(_) => return Err((400, "Bad Request", "could not read the request\n")),
        }
    };
    if head_end > MAX_HEAD {
        return Err((431, "Request Header Fields Too Large", "request headers too large\n"));
    }
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut body: Vec<u8> = buf[head_end + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split(' ');
    let (method, target, version) = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(m), Some(t), Some(v), None) if !m.is_empty() && t.starts_with('/') && v.starts_with("HTTP/1.") => (m, t, v),
        _ => return Err((400, "Bad Request", "malformed request line\n")),
    };
    let _ = version;
    let mut headers: Vec<(String, String)> = Vec::new();
    for l in lines {
        match l.split_once(':') {
            Some((k, v)) => headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string())),
            None => return Err((400, "Bad Request", "malformed header\n")),
        }
    }
    let header = |name: &str| headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
    if header("transfer-encoding").is_some() {
        return Err((501, "Not Implemented", "chunked request bodies are not supported; send a Content-Length\n"));
    }
    let want: usize = match header("content-length") {
        None => 0,
        Some(v) => v.parse().map_err(|_| (400u16, "Bad Request", "bad Content-Length\n"))?,
    };
    if want > MAX_BODY {
        return Err((413, "Payload Too Large", "request body larger than 1 MB\n"));
    }
    if want > body.len() && header("expect").map_or(false, |v| v.eq_ignore_ascii_case("100-continue")) {
        let _ = stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    while body.len() < want {
        if started.elapsed() > READ_DEADLINE {
            return Err((408, "Request Timeout", "request timed out\n"));
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Err((400, "Bad Request", "connection closed before the body was complete\n")),
            Ok(n) => body.extend_from_slice(&chunk[..n]),
            Err(err) if matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => continue,
            Err(_) => return Err((400, "Bad Request", "could not read the request body\n")),
        }
    }
    body.truncate(want);

    let (raw_path, raw_query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target, ""),
    };
    let path = percent_decode(raw_path, false).ok_or((400u16, "Bad Request", "bad percent-encoding in the path\n"))?;
    let mut query: Vec<(String, String)> = Vec::new();
    for pair in raw_query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let (Some(k), Some(v)) = (percent_decode(k, true), percent_decode(v, true)) else {
            return Err((400, "Bad Request", "bad percent-encoding in the query\n"));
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

fn percent_decode(s: &str, plus_is_space: bool) -> Option<String> {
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

fn handle(
    interp: &mut Interp,
    req: Request,
    mut stream: TcpStream,
    root: &Path,
    api: Option<&crate::FuncValue>,
    prefix: &str,
) {
    let head_only = req.method == "HEAD";
    let is_api = api.is_some() && (req.path == prefix || req.path.starts_with(&format!("{prefix}/")));
    if let (true, Some(f)) = (is_api, api) {
        let (code, reason, body) = run_handler(interp, f, &req);
        write_response(&mut stream, code, reason, "application/json; charset=utf-8", body.as_bytes(), body.len(), head_only, &[]);
        return;
    }
    if req.method != "GET" && req.method != "HEAD" {
        write_response(&mut stream, 405, "Method Not Allowed", "text/plain; charset=utf-8", b"405 Method Not Allowed\n", 23, false, &["Allow: GET, HEAD"]);
        return;
    }
    match resolve(root, &req.path) {
        Resolved::NotFound => {
            write_response(&mut stream, 404, "Not Found", "text/plain; charset=utf-8", b"404 Not Found\n", 14, head_only, &[]);
        }
        Resolved::Redirect => {
            let mut loc = format!("{}/", req.path);
            if !req.query.is_empty() {
                loc.push('?');
                loc.push_str(
                    &req.query.iter().map(|(k, v)| format!("{}={}", pct_encode(k), pct_encode(v))).collect::<Vec<_>>().join("&"),
                );
            }
            let h = format!("Location: {}", loc.replace(['\r', '\n'], ""));
            write_response(&mut stream, 301, "Moved Permanently", "text/plain; charset=utf-8", b"", 0, head_only, &[h.as_str()]);
        }
        Resolved::File(path) => match std::fs::read(&path) {
            Ok(bytes) => {
                let n = bytes.len();
                write_response(&mut stream, 200, "OK", content_type(&path), &bytes, n, head_only, &[]);
            }
            Err(_) => write_response(&mut stream, 404, "Not Found", "text/plain; charset=utf-8", b"404 Not Found\n", 14, head_only, &[]),
        },
    }
}

fn run_handler(interp: &mut Interp, f: &crate::FuncValue, req: &Request) -> (u16, &'static str, String) {
    let err_body = |msg: &str| format!("{{\"error\":{}}}", serde_json::to_string(msg).unwrap_or_else(|_| "\"error\"".into()));
    let is_json = req
        .headers
        .iter()
        .any(|(k, v)| k == "content-type" && v.to_ascii_lowercase().contains("json"));
    let body = if req.body.is_empty() {
        Value::Nothing
    } else if is_json {
        match serde_json::from_slice::<serde_json::Value>(&req.body) {
            Ok(j) => crate::general_json_to_value(&j),
            Err(err) => return (400, "Bad Request", err_body(&format!("request body is not valid JSON: {err}"))),
        }
    } else {
        Value::Str(String::from_utf8_lossy(&req.body).into_owned().into())
    };
    let strs = |v: &[(String, String)]| -> Vec<(String, Value)> {
        v.iter().map(|(k, x)| (k.clone(), Value::Str(x.clone().into()))).collect()
    };
    let request = Value::Record(Arc::new(vec![
        ("method".to_string(), Value::Str(req.method.clone().into())),
        ("path".to_string(), Value::Str(req.path.clone().into())),
        ("query".to_string(), Value::Record(Arc::new(strs(&req.query)))),
        ("headers".to_string(), Value::Dict(Arc::new(strs(&req.headers).into()))),
        ("body".to_string(), body),
    ]));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| interp.call_func_value(f, vec![request])));
    match outcome {
        Ok(Ok(v)) => match crate::json_ops::to_json_text(&v) {
            Ok(text) => (200, "OK", text),
            Err(err) => (500, "Internal Server Error", err_body(&err.msg)),
        },
        Ok(Err(err)) => (500, "Internal Server Error", err_body(&err.msg)),
        Err(_) => (500, "Internal Server Error", err_body("the handler panicked")),
    }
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
    let mut head = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {content_length}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n"
    );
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
