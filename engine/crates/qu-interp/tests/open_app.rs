//! End-to-end tests for `open_app(folder, api=handler)` (v0.4.52) and what a
//! handler can answer. The "browser" is a small script that writes down the
//! address it was given and ends; the test then plays the page with a plain
//! `TcpStream`, so what is checked is the bytes on the wire.

use qu_interp::Interp;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Once;
use std::time::{Duration, Instant};

static COUNTER: AtomicUsize = AtomicUsize::new(0);
static HOME: Once = Once::new();

struct App {
    dir: PathBuf,
    port: u16,
    path: String,
    cookie: String,
    thread: Option<std::thread::JoinHandle<(Result<(), String>, Interp)>>,
}

fn folder() -> PathBuf {
    // the profile folders of the windows go to a temporary place as well
    HOME.call_once(|| {
        let home = std::env::temp_dir().join(format!("qu_open_app_home_{}", std::process::id()));
        // Windows gives the number of an old run to a new one.
        let _ = std::fs::remove_dir_all(&home);
        for k in ["LOCALAPPDATA", "HOME", "XDG_DATA_HOME"] {
            std::env::set_var(k, &home);
        }
    });
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("qu_open_app_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("app")).unwrap();
    std::fs::write(dir.join("app/index.html"), "<!doctype html><html><head><title>T</title></head><body>hi</body></html>").unwrap();
    std::fs::write(dir.join("app/other.html"), "<h1>other</h1>").unwrap();
    std::fs::write(dir.join("app/a.js"), "let a = 1;").unwrap();
    std::fs::write(dir.join("data.bin"), [0u8, 255, 200, 10]).unwrap();
    dir
}

fn fake_browser(dir: &Path) -> PathBuf {
    if cfg!(windows) {
        let p = dir.join("browser.cmd");
        std::fs::write(&p, "@echo off\r\necho %* > \"%~dp0args.tmp\"\r\nmove /y \"%~dp0args.tmp\" \"%~dp0args.txt\" > nul\r\n").unwrap();
        p
    } else {
        let p = dir.join("browser.sh");
        std::fs::write(&p, "#!/bin/sh\necho \"$@\" > \"$(dirname \"$0\")/args.tmp\"\nmv \"$(dirname \"$0\")/args.tmp\" \"$(dirname \"$0\")/args.txt\"\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        p
    }
}

fn q(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Run `before`, then `open_app` on `what` (default the folder) with `options`.
fn start(before: &str, what: &str, options: &str, after: &str) -> App {
    let dir = folder();
    let browser = fake_browser(&dir);
    let script = format!(
        "here = \"{}\"\n{before}\nopen_app(\"{}/{what}\", browser=\"{}\"{options})\n{after}\n",
        q(&dir),
        q(&dir),
        q(&browser)
    );
    launch(dir, script)
}

/// Run the script, wait for its window, and take the address from there.
fn launch(dir: PathBuf, script: String) -> App {
    let thread = std::thread::spawn(move || {
        let mut it = Interp::new();
        let r = it.run(&script).and_then(|_| it.show_forms()).map_err(|e| e.to_string());
        (r, it)
    });
    let args = dir.join("args.txt");
    let t = Instant::now();
    while !args.is_file() {
        if thread.is_finished() {
            panic!("ended early: {:?}", thread.join().unwrap().0);
        }
        assert!(t.elapsed() < Duration::from_secs(30), "the browser was not started");
        std::thread::sleep(Duration::from_millis(10));
    }
    let line = std::fs::read_to_string(args).unwrap();
    let url = line.split("http://127.0.0.1:").nth(1).expect(&line).split(['"', ' ']).next().unwrap().to_string();
    let (port, path) = url.split_once('/').unwrap();
    App { dir, port: port.parse().unwrap(), path: format!("/{path}"), cookie: String::new(), thread: Some(thread) }
}

struct Reply {
    status: u16,
    head: String,
    body: Vec<u8>,
}

impl Reply {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
    fn header(&self, name: &str) -> Option<String> {
        self.head.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case(name).then(|| v.trim().to_string())
        })
    }
}

fn send(port: u16, request: &[u8]) -> Reply {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    s.write_all(request).unwrap();
    let mut all = Vec::new();
    s.read_to_end(&mut all).unwrap();
    let i = all.windows(4).position(|w| w == b"\r\n\r\n").expect("no header end");
    let head = String::from_utf8_lossy(&all[..i]).into_owned();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    Reply { status, head, body: all[i + 4..].to_vec() }
}

impl App {
    fn request(&self, method: &str, path: &str, more: &str, body: &[u8]) -> Reply {
        let mut r = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n", self.port);
        if !self.cookie.is_empty() {
            r.push_str(&format!("Cookie: x=1; {}\r\n", self.cookie));
        }
        r.push_str(&format!("{more}Content-Length: {}\r\n\r\n", body.len()));
        let mut r = r.into_bytes();
        r.extend_from_slice(body);
        send(self.port, &r)
    }

    /// What the browser does first: open the address, follow the redirect.
    fn enter(&mut self) -> String {
        let r = self.request("GET", &self.path.clone(), "", b"");
        assert_eq!(r.status, 302, "{}", r.head);
        let set = r.header("Set-Cookie").unwrap();
        assert!(set.contains("HttpOnly") && set.contains("SameSite=Strict"), "{set}");
        self.cookie = set.split(';').next().unwrap().to_string();
        r.header("Location").unwrap()
    }

    fn call(&self, name: &str, json: &str) -> Reply {
        self.request("POST", &format!("/api/{name}"), "Content-Type: application/json\r\n", json.as_bytes())
    }

    fn events(&self) -> BufReader<TcpStream> {
        self.events_of("")
    }

    fn events_of(&self, query: &str) -> BufReader<TcpStream> {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        s.write_all(format!("GET /_qu/events{query} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nCookie: {}\r\n\r\n", self.port, self.cookie).as_bytes()).unwrap();
        let mut b = BufReader::new(s);
        next_block(&mut b); // the HTTP head
        assert_eq!(next_block(&mut b), "retry: 500");
        b
    }

    fn finish(mut self) -> (Result<(), String>, Interp) {
        let t = Instant::now();
        let h = self.thread.take().unwrap();
        while !h.is_finished() {
            assert!(t.elapsed() < Duration::from_secs(20), "open_app did not return");
            std::thread::sleep(Duration::from_millis(10));
        }
        let out = h.join().unwrap();
        let _ = std::fs::remove_dir_all(&self.dir);
        out
    }
}

fn next_block(b: &mut BufReader<TcpStream>) -> String {
    let mut out = String::new();
    loop {
        let mut line = String::new();
        if b.read_line(&mut line).unwrap() == 0 || line.trim().is_empty() {
            return out.trim_end().to_string();
        }
        out.push_str(&line.replace("\r\n", "\n"));
    }
}

const HANDLER: &str = "function handler(req)\n    if req.name == \"add\"\n        return req.body.a + req.body.b\n    end if\n    return {name = req.name, body = req.body}\nend function\n";

fn number(it: &Interp, name: &str) -> f64 {
    match it.get(name) {
        Some(qu_interp::Value::Num(n)) => *n,
        other => panic!("{name}: {}", other.is_some()),
    }
}

#[test]
fn a_page_calls_qu_and_closing_the_window_goes_on_with_the_script() {
    let mut app = start(HANDLER, "app", ", api=handler", "after_window = 7");
    // before the key: nothing, not even a file
    for path in ["/", "/a.js", "/api/add", "/_qu/events", "/_qu/app.js"] {
        assert_eq!(app.request("GET", path, "", b"").status, 403, "{path}");
    }
    assert_eq!(app.request("GET", "/?_qu_key=0123", "", b"").status, 403);
    assert_eq!(app.enter(), "/");
    let page = app.request("GET", "/", "", b"");
    assert_eq!(page.status, 200);
    assert!(page.text().contains("<head><script src=\"/_qu/app.js\"></script><title>T"), "{}", page.text());
    assert_eq!(app.request("GET", "/a.js", "", b"").text(), "let a = 1;");
    let js = app.request("GET", "/_qu/app.js", "", b"").text();
    assert!(js.contains("prefix = \"/api\", closeWithProgram = true"), "{js}");
    let events = app.events();
    assert_eq!(app.call("add", "{\"a\": 2, \"b\": 3.5}").text(), "5.5");
    assert_eq!(app.call("deep/name", "[1]").text(), "{\"name\":\"deep/name\",\"body\":[1]}");
    // with the key, but from somewhere else
    assert_eq!(app.request("POST", "/api/add", "Origin: http://evil.example\r\n", b"").status, 403);
    assert_eq!(app.request("POST", "/api/add", &format!("Origin: http://127.0.0.1:{}\r\n", app.port + 1), b"").status, 403);
    assert_eq!(app.request("POST", "/api/x", &format!("Origin: http://127.0.0.1:{}\r\n", app.port), b"").status, 200);
    let other_name = format!("GET / HTTP/1.1\r\nHost: rebound.example:{}\r\nCookie: {}\r\n\r\n", app.port, app.cookie);
    assert_eq!(send(app.port, other_name.as_bytes()).status, 403);
    drop(events);
    let (r, it) = app.finish();
    r.unwrap();
    assert_eq!(number(&it, "after_window"), 7.0);
}

#[test]
fn the_function_needs_no_name_and_nothing_is_passed_over() {
    let mut app = start(HANDLER, "app\", handler, page=\"", "", "");
    app.enter();
    let events = app.events();
    assert_eq!(app.call("add", "{\"a\": 2, \"b\": 3.5}").text(), "5.5");
    drop(events);
    app.finish().0.unwrap();
    for (call, said) in [
        ("open_app(\"x\", 3)", "takes the folder and the function that answers, but got number there"),
        ("open_app(\"x\", r => r, api=r => r)", "given twice"),
        ("serve(0, \"x\", \"y\")", "takes the port and the folder and the function that answers, but got string there"),
    ] {
        let err = Interp::new().run(call).unwrap_err().to_string();
        assert!(err.contains(said), "{call}: {err}");
    }
}

#[test]
fn a_reload_does_not_end_the_program() {
    let mut app = start("", "app", "", "");
    app.enter();
    drop(app.events());
    std::thread::sleep(Duration::from_millis(150));
    let events = app.events();
    std::thread::sleep(Duration::from_millis(1200));
    assert!(!app.thread.as_ref().unwrap().is_finished());
    drop(events);
    app.finish().0.unwrap();
}

#[test]
fn timers_run_and_page_send_reaches_every_page() {
    let before = "n = 0\nreached = 0\nevery 0.05 do\n    n = n + 1\n    reached = max(reached, page_send(\"tick\", {n = n, text = \"a\\nb\"}))\n    if n >= 400\n        stop_server()\n    end if\nend\nfunction handler(req)\n    stop_server()\n    return \"bye\"\nend function\n";
    let mut app = start(before, "app", ", api=handler", "");
    app.enter();
    let (mut one, mut two) = (app.events(), app.events());
    for b in [&mut one, &mut two] {
        let first = next_block(b);
        let data = first.strip_prefix("event: tick\ndata: ").expect(&first).to_string();
        assert!(data.contains("\"text\":\"a\\nb\""), "{data}");
        assert!(next_block(b).starts_with("event: tick\ndata: {\"n\":"));
    }
    // the answer still arrives, then the pages are told
    assert_eq!(app.call("quit", "1").text(), "\"bye\"");
    let mut last = String::new();
    for _ in 0..1000 {
        last = next_block(&mut one);
        if !last.starts_with("event: tick") {
            break;
        }
    }
    assert_eq!(last, "event: _close\ndata: null");
    drop((one, two));
    let (r, it) = app.finish();
    r.unwrap();
    assert_eq!(number(&it, "reached"), 2.0);
}

#[test]
fn a_handler_answers_files_bytes_and_other_types() {
    let before = r#"
function handler(req)
    if req.name == "file"
        return http_file("{here}/data.bin", download="übersicht 1.bin")
    elseif req.name == "bytes"
        return http_reply([137, 80, 78, 71], type="image/png", status=201, headers={X_Count = 4})
    elseif req.name == "text"
        return http_reply("plain ü")
    elseif req.name == "json"
        return http_reply({a = 1}, status=404)
    elseif req.name == "empty"
        return http_reply(none, status=204)
    elseif req.name == "bad"
        return http_reply([1, 300], type="image/png")
    elseif req.name == "gone"
        return http_file("{here}/missing.bin")
    elseif req.name == "split"
        return http_reply("x", headers={A = "1\r\nB: 2"})
    elseif req.name == "again"
        return open_app("{here}/app")
    end if
    bytes_write("{here}/got.bin", req.body)
    return type(req.body)
end function
"#;
    let mut app = start(before, "app", ", api=handler", "");
    app.enter();
    let events = app.events();
    let get = |name: &str| app.request("GET", &format!("/api/{name}"), "", b"");
    let r = get("file");
    assert_eq!((r.status, r.body.as_slice()), (200, [0u8, 255, 200, 10].as_slice()));
    assert_eq!(r.header("Content-Type").unwrap(), "application/octet-stream");
    assert_eq!(r.header("Content-Disposition").unwrap(), "attachment; filename*=UTF-8''%C3%BCbersicht%201.bin");
    let r = get("bytes");
    assert_eq!((r.status, r.body.as_slice()), (201, b"\x89PNG".as_slice()));
    assert_eq!((r.header("Content-Type").unwrap(), r.header("X_Count").unwrap()), ("image/png".into(), "4".into()));
    let r = get("text");
    assert_eq!((r.text(), r.header("Content-Type").unwrap()), ("plain ü".into(), "text/plain; charset=utf-8".into()));
    let r = get("json");
    assert_eq!((r.status, r.text()), (404, "{\"a\":1}".into()));
    let r = get("empty");
    assert_eq!((r.status, r.body.len(), r.header("Content-Type")), (204, 0, None));
    for (name, what) in [("bad", "300"), ("gone", "missing.bin"), ("split", "cannot be a header"), ("again", "already running")] {
        let r = get(name);
        assert_eq!(r.status, 500, "{name}");
        assert!(r.text().contains(what), "{name}: {}", r.text());
    }
    // uploads: bytes stay bytes, text stays text, more than 1 MB is fine here
    let mut big: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7 % 256) as u8).collect();
    big[0] = 0x25;
    let r = app.request("POST", "/api/save", "Content-Type: application/pdf\r\n", &big);
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(std::fs::read(app.dir.join("got.bin")).unwrap(), big);
    assert_eq!(app.request("POST", "/api/save", "Content-Type: image/png\r\n", b"only ascii").status, 200);
    assert_eq!(std::fs::read(app.dir.join("got.bin")).unwrap(), b"only ascii");
    let text = app.request("POST", "/api/save", "Content-Type: text/plain\r\n", "ü".as_bytes()).text();
    let bytes = app.request("POST", "/api/save", "Content-Type: application/octet-stream\r\n", b"abc").text();
    assert_ne!(text, bytes);
    // an empty file is a file, and no body is none
    let empty = app.request("POST", "/api/save", "Content-Type: application/octet-stream\r\n", b"");
    assert_eq!((empty.status, empty.text()), (200, bytes));
    assert_eq!(std::fs::read(app.dir.join("got.bin")).unwrap(), b"");
    drop(events);
    app.finish().0.unwrap();
}

#[test]
fn exit_in_a_handler_answers_and_ends_the_program() {
    let mut app = start("function handler(req)\n    exit(3)\nend function\n", "app", ", api=handler", "never = 1");
    app.enter();
    let r = app.call("quit", "1");
    assert_eq!((r.status, r.text()), (200, "null".into()));
    let (r, it) = app.finish();
    assert!(r.is_err());
    assert_eq!(it.exit_code, Some(3));
    assert!(it.get("never").is_none());
}

#[test]
fn a_page_of_its_own_and_a_page_with_a_query() {
    let mut app = start("", "app/other.html", "", "");
    assert_eq!(app.enter(), "/other.html");
    assert!(app.request("GET", "/other.html", "", b"").text().starts_with("<script src=\"/_qu/app.js\"></script><h1>"));
    drop(app.events());
    app.finish().0.unwrap();
    let mut app = start("", "app", ", page=\"other.html?export=a%20b&dpi=3\"", "");
    assert_eq!(app.enter(), "/other.html?export=a%20b&dpi=3");
    drop(app.events());
    app.finish().0.unwrap();
}

#[test]
fn the_folder_is_found_beside_the_script() {
    let dir = folder();
    // `src` is also a folder where the test runs, and not the one that is meant
    assert!(Path::new("src").is_dir());
    std::fs::rename(dir.join("app"), dir.join("src")).unwrap();
    let browser = fake_browser(&dir);
    let script = format!("open_app(\"src\", browser=\"{}\", api=handler)\n", q(&browser));
    let path = dir.join("tool.qu");
    let thread = std::thread::spawn(move || {
        let mut it = Interp::new();
        it.set_script_path(&path);
        it.run(&format!("function handler(req)\n    exit(4)\nend function\n{script}")).map_err(|e| e.to_string())
    });
    let t = Instant::now();
    while !dir.join("args.txt").is_file() {
        assert!(!thread.is_finished() && t.elapsed() < Duration::from_secs(30), "no window");
        std::thread::sleep(Duration::from_millis(10));
    }
    let line = std::fs::read_to_string(dir.join("args.txt")).unwrap();
    let url = line.split("http://127.0.0.1:").nth(1).unwrap().split(['"', ' ']).next().unwrap();
    let (port, path) = url.split_once('/').unwrap();
    let mut app = App { dir: dir.clone(), port: port.parse().unwrap(), path: format!("/{path}"), cookie: String::new(), thread: None };
    app.enter();
    assert_eq!(app.request("GET", "/a.js", "", b"").text(), "let a = 1;");
    app.call("quit", "1");
    assert!(thread.join().unwrap().unwrap_err().ends_with("exit(4)"));
}

#[test]
fn mistakes_are_said_before_a_window_opens() {
    let dir = folder();
    std::fs::create_dir_all(dir.join("empty")).unwrap();
    let err = |script: String| Interp::new().run(&script).unwrap_err().to_string();
    let d = q(&dir);
    for (call, what) in [
        (format!("open_app(\"{d}/app\", tittle=1)"), "unknown option `tittle`"),
        (format!("open_app(\"{d}/empty\")"), "there is no index.html"),
        (format!("open_app(\"{d}/app\", page=\"no.html\")"), "there is no no.html"),
        (format!("open_app(\"{d}/app\", page=\"../data.bin\")"), "there is no ../data.bin"),
        (format!("open_app(\"{d}/missing\")"), "cannot serve folder"),
        (format!("open_app(\"{d}/app\", browser=\"nope.exe\")"), "there is no file `nope.exe`"),
        (format!("open_app(\"{d}/app\", width=3)"), "width= must be a whole number from 100 to 20000"),
        (format!("open_app(\"{d}/app\", api=3)"), "api= must be a function"),
        (format!("every 1, worker=true do\n    x = 1\nend\nopen_app(\"{d}/app\", browser=\"none\")"), "runs on a worker"),
        ("stop_server()".into(), "stop_server: no serve(...) or open_app(...) is running"),
        ("page_send(\"a\")".into(), "page_send: no serve(...) or open_app(...) is running"),
        ("page_send(\"_close\")".into(), "cannot be an event name"),
    ] {
        let m = err(call.clone());
        assert!(m.contains(what), "{call}: {m}");
    }
    let mut it = Interp::new();
    it.set_sandboxed(true);
    assert!(it.run(&format!("open_app(\"{d}/app\")")).unwrap_err().to_string().contains("sandbox"));
}

/// The whole way with the real thing: the page of a window nobody sees calls
/// Qu, hears from it, and finds what it saved at the next start.
#[test]
fn a_real_page_calls_qu_and_keeps_what_it_saved() {
    if !qu_interp::app_window::has_web_view() && qu_interp::app_window::find_browser().is_none() {
        return eprintln!("skipped: nothing here shows a page");
    }
    let dir = folder();
    std::fs::write(
        dir.join("app/index.html"),
        r#"<!doctype html><title>T</title><script>
            qu.on("news", async v => {
                resizeTo(640, 420);
                await new Promise(r => setTimeout(r, 300));
                const before = localStorage.getItem("n");
                localStorage.setItem("n", "kept");
                await qu.call("done", { v, before, view: Boolean(window.chrome?.webview), w: innerWidth, h: innerHeight });
            });
            addEventListener("load", () => qu.call("start", "Größe"));
        </script>"#,
    )
    .unwrap();
    let script = format!(
        "said = \"\"\nfunction handler(req)\n    global said, got\n    if req.name == \"start\"\n        said = req.body\n        page_send(\"news\", 42)\n    else\n        got = req.body\n        stop_server()\n    end\n    return 1\nend\n\
         open_app(\"{}/app\", api=handler, hidden=true)\nafter = 1\n",
        q(&dir)
    );
    for before in ["none", "kept"] {
        let mut it = Interp::new();
        it.run(&format!("{script}v = got.v\nwas = \"{{got.before}}\"\nview = got.view ? 1 : 0\nw = got.w\nh = got.h\n")).unwrap();
        assert_eq!((number(&it, "after"), number(&it, "v")), (1.0, 42.0));
        assert_eq!(it.get("said").map(|v| format!("{v:?}")), Some(format!("{:?}", qu_interp::Value::Str("Größe".into()))));
        assert!(format!("{:?}", it.get("was")).contains(before), "{before}: {:?} {}", it.get("was"), it.out);
        // no quiet way back to a browser where the system has its own
        assert_eq!(number(&it, "view") == 1.0, qu_interp::app_window::has_web_view(), "{}", it.out);
        if qu_interp::app_window::has_web_view() {
            assert_eq!((number(&it, "w"), number(&it, "h")), (640.0, 420.0), "resizeTo");
        }
    }
    // What a real window keeps is large; the other tests have nothing of it.
    let windows = std::env::temp_dir().join(format!("qu_open_app_home_{}/Qu/windows", std::process::id()));
    for profile in std::fs::read_dir(windows).into_iter().flatten().flatten() {
        let _ = std::fs::remove_dir_all(profile.path().join("EBWebView"));
    }
}

fn form(script: &str) -> App {
    let dir = folder();
    let browser = fake_browser(&dir);
    launch(dir, format!("t = Frame(\"Test <1>\")\n{script}\nt.show(browser=\"{}\")\n", q(&browser)))
}

/// The next news for the page of a form.
fn news(events: &mut BufReader<TcpStream>) -> serde_json::Value {
    let block = next_block(events);
    let data = block.strip_prefix("event: _form\ndata: ").unwrap_or_else(|| panic!("{block}"));
    serde_json::from_str(data).unwrap()
}

#[test]
fn a_form_has_a_window_and_ends_when_it_is_closed() {
    let mut app = form(
        "n = t.add(\"slider\", min=1, max=9, value=3)\ns = t.add(\"label\", text=\"-\")\np = t.add(\"plot\", x=[1, 2], y=[3, 4], title=\"Curve\")\nclosed = 0\n\
         function moved(event)\n    s.text = \"now {event.value}\"\n    p.set(y=[n.value, 0])\n    if n.value == 7\n        no_such_name\n    end\nend\n\
         function gone()\n    global closed\n    closed = 1\nend\nn.on(\"change\", moved)\nt.on(\"close\", \"gone\")",
    );
    assert_eq!(app.request("GET", "/?frame=gui-0", "", b"").status, 403, "nothing without the key");
    assert_eq!(app.enter(), "/?frame=gui-0");
    let page = app.request("GET", "/?frame=gui-0", "", b"");
    assert!(page.status == 200 && page.text().contains("/_qu/form"));
    let mut events = app.events_of("?frame=gui-0");
    let first = news(&mut events);
    assert_eq!(first["order"], serde_json::json!(["gui-0", "gui-1", "gui-2", "gui-3"]));
    assert_eq!(first["nodes"]["gui-0"]["props"]["title"], "Test <1>");
    let plot = &first["nodes"]["gui-3"]["props"];
    assert!(plot["svg"].as_str().unwrap().contains("Curve") && plot.get("x").is_none());

    let tell = |target: &str, event: &str, value: &str| {
        let body = format!("{{\"target\":\"{target}\",\"event\":\"{event}\",\"value\":{value}}}");
        app.request("POST", "/_qu/form", "Content-Type: application/json\r\n", body.as_bytes())
    };
    assert_eq!(tell("gui-1", "change", "5").status, 200);
    let after = news(&mut events);
    assert_eq!(after["nodes"]["gui-2"]["props"]["text"], "now 5");
    assert_eq!(after["nodes"]["gui-1"]["props"]["value"], 5);
    assert!(after["nodes"].get("gui-0").is_none(), "only what changed: {after}");
    // refused as a value, and an error in the function: neither ends the program
    let refused = tell("gui-1", "change", "50");
    assert!(refused.status == 500 && refused.text().contains("\"kept\":false"), "{}", refused.text());
    let failed = tell("gui-1", "change", "7");
    assert!(failed.status == 500 && failed.text().contains("\"kept\":true") && failed.text().contains("no_such_name"), "{}", failed.text());
    assert_eq!(tell("gui-2", "change", "1").status, 500);
    assert_eq!(app.request("POST", "/_qu/form", "Origin: http://evil.example\r\n", b"{}").status, 403);

    drop(events);
    let (result, it) = app.finish();
    assert_eq!(result, Ok(()));
    assert_eq!(number(&it, "closed"), 1.0);
}

#[test]
fn a_function_of_a_form_can_hide_it_or_end_the_program() {
    for (body, want) in [("t.visible = false", None), ("exit(4)", Some("exit(4)")), ("stop_server()", None)] {
        let mut app = form(&format!("b = t.add(\"button\")\nfunction done()\n    {body}\nend\nb.on(\"click\", done)"));
        app.enter();
        let mut events = app.events_of("?frame=gui-0");
        news(&mut events);
        let r = app.request("POST", "/_qu/form", "", b"{\"target\":\"gui-1\",\"event\":\"click\",\"value\":null}");
        assert_eq!(r.status, 200, "{body}: {}", r.text());
        let mut last = next_block(&mut events);
        while last.starts_with("event: _form") {
            last = next_block(&mut events);
        }
        assert!(last.starts_with("event: _close"), "{body}: {last}");
        let (result, _) = app.finish();
        match want {
            None => assert_eq!(result, Ok(()), "{body}"),
            Some(w) => assert!(result.unwrap_err().ends_with(w), "{body}"),
        }
    }
}

#[test]
fn timers_change_a_form_while_it_is_open() {
    let mut app = form("s = t.add(\"label\", text=\"0\")\nn = 0\nevery 0.05 do\n    n += 1\n    s.text = \"{n}\"\nend");
    app.enter();
    let mut events = app.events_of("?frame=gui-0");
    let first: f64 = news(&mut events)["nodes"]["gui-1"]["props"]["text"].as_str().unwrap().parse().unwrap();
    let next: f64 = news(&mut events)["nodes"]["gui-1"]["props"]["text"].as_str().unwrap().parse().unwrap();
    assert!(next > first, "{first} {next}");
    drop(events);
    assert_eq!(app.finish().0, Ok(()));
}

#[test]
fn a_button_pressed_too_often_is_no_error() {
    let mut app = form(
        "b = t.add(\"button\")\nn = t.add(\"slider\")\nx = t.add(\"button\")\ncount = 0\nfunction go()\n    global count\n    count += 1\n    b.disabled = true\n    n.visible = false\n    x.remove()\nend\nb.on(\"click\", go)\nx.on(\"click\", go)",
    );
    app.enter();
    let mut events = app.events_of("?frame=gui-0");
    news(&mut events);
    let tell = |target: &str, event: &str, value: &str| {
        let body = format!("{{\"target\":\"{target}\",\"event\":\"{event}\",\"value\":{value}}}");
        app.request("POST", "/_qu/form", "", body.as_bytes())
    };
    assert_eq!((tell("gui-1", "click", "null").status, tell("gui-1", "click", "null").status), (200, 200));
    let late = tell("gui-2", "change", "5");
    assert_eq!((late.status, late.text()), (200, "{\"kept\":false}".into()), "the page puts the slider back");
    assert_eq!(tell("gui-3", "click", "null").status, 200);
    drop(events);
    let (result, it) = app.finish();
    assert_eq!(result, Ok(()));
    assert_eq!(number(&it, "count"), 1.0);
}

#[test]
fn a_function_that_failed_leaves_no_curves_for_the_next_plot() {
    let mut app = form(
        "p = t.add(\"plot\")\nb = t.add(\"button\")\nfails = true\nfunction go()\n    plot([1, 2], [100, 200], label=\"old\")\n    if fails\n        no_such_name\n    end\n    p.draw()\nend\nb.on(\"click\", go)\n\
         c = t.add(\"button\")\nc.on(\"click\", e => p.set(visible=true))\nfunction second()\n    plot([1, 2], [3, 4], label=\"new\")\n    legend()\n    p.draw()\nend\nc.on(\"click\", second)",
    );
    app.enter();
    let mut events = app.events_of("?frame=gui-0");
    news(&mut events);
    let press = |target: &str| app.request("POST", "/_qu/form", "", format!("{{\"target\":\"{target}\",\"event\":\"click\",\"value\":null}}").as_bytes()).status;
    assert_eq!(press("gui-2"), 500);
    assert_eq!(press("gui-3"), 200);
    let svg = news(&mut events)["nodes"]["gui-1"]["props"]["svg"].as_str().unwrap().to_string();
    assert!(svg.contains(">new<") && !svg.contains(">old<"), "{svg}");
    drop(events);
    let (result, it) = app.finish();
    assert_eq!(result, Ok(()));
    assert!(!it.out.contains("plot: figure"), "a window that draws does not say so each time: {}", it.out);
}

#[test]
fn a_program_that_draws_for_hours_keeps_only_the_newest_figures() {
    let before = "plot([1, 2], [1, 2])\nfigure()\nfunction handler(req)\n    figure()\n    plot([1, 2], [req.body, 0])\n    return figure_data(svg=true).svg\nend function\n";
    let mut app = start(before, "app", ", api=handler", "");
    app.enter();
    let events = app.events();
    for i in 0..130 {
        assert!(app.call("draw", &i.to_string()).text().starts_with("\"<svg"));
    }
    drop(events);
    let (r, it) = app.finish();
    r.unwrap();
    assert_eq!(it.figure_history.len(), 101, "the one from before, and 100");
}
