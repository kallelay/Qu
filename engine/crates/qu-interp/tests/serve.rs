//! End-to-end tests for `serve(port, ...)` and `to_json(value)`.
//!
//! Each server test runs a real Qu script (`serve(PORT, DIR, ..., max_requests=N)`)
//! on a thread of this process and talks to it with a plain `TcpStream`
//! writing raw HTTP, so what is checked is the bytes on the wire, not a
//! helper's idea of them. `max_requests=N` is what makes `serve` return, so
//! the thread can be joined and its script result asserted. Requests the
//! server refuses while still READING them (bad request line, 413, 408) are
//! not counted in `max_requests`.

use qu_interp::{Interp, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn free_port() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

/// `<tmp>/qu_serve_N/{site/..., secret.txt}`; returns (base, site).
fn fixture() -> (PathBuf, PathBuf) {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let base = std::env::temp_dir().join(format!("qu_serve_test_{}_{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&base);
    let site = base.join("site");
    std::fs::create_dir_all(site.join("sub")).unwrap();
    std::fs::create_dir_all(site.join("empty")).unwrap();
    std::fs::write(base.join("secret.txt"), "TOP-SECRET").unwrap();
    std::fs::write(site.join("index.html"), "<h1>home</h1>").unwrap();
    std::fs::write(site.join("sub").join("index.html"), "<h1>sub</h1>").unwrap();
    std::fs::write(site.join("sub").join("x.txt"), "inner").unwrap();
    std::fs::write(site.join("a.css"), "body{}").unwrap();
    std::fs::write(site.join("app.js"), "let a=1;").unwrap();
    std::fs::write(site.join("d.json"), "{\"k\":1}").unwrap();
    std::fs::write(site.join("p.png"), [0x89u8, b'P', b'N', b'G', 0, 1, 2, 255]).unwrap();
    std::fs::write(site.join("pic.jpg"), [0xFFu8, 0xD8, 0xFF]).unwrap();
    std::fs::write(site.join("i.svg"), "<svg/>").unwrap();
    std::fs::write(site.join("t.txt"), "plain").unwrap();
    std::fs::write(site.join("m.wasm"), [0u8, b'a', b's', b'm']).unwrap();
    std::fs::write(site.join("c.csv"), "a,b\n1,2\n").unwrap();
    std::fs::write(site.join(".hidden"), "dotfile").unwrap();
    (base, site)
}

fn q(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

type Server = std::thread::JoinHandle<(Result<(), String>, Interp)>;

fn start(script: String) -> Server {
    std::thread::spawn(move || {
        let mut it = Interp::new();
        let r = it.run(&script).map_err(|e| e.to_string());
        (r, it)
    })
}

fn finish(h: Server) -> Interp {
    let (r, it) = h.join().expect("server thread panicked");
    r.expect("serve returned an error");
    it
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
        self.head.lines().skip(1).find_map(|l| {
            let (k, v) = l.split_once(':')?;
            (k.trim().eq_ignore_ascii_case(name)).then(|| v.trim().to_string())
        })
    }
}

fn connect(port: u16) -> TcpStream {
    let t = Instant::now();
    loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(s) => return s,
            Err(e) => {
                assert!(t.elapsed() < Duration::from_secs(20), "could not connect to the server: {e}");
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

fn read_reply(mut s: TcpStream) -> Reply {
    s.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    let mut raw = Vec::new();
    let _ = s.read_to_end(&mut raw);
    let at = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or_else(|| panic!("no header block in {:?}", String::from_utf8_lossy(&raw)));
    let head = String::from_utf8_lossy(&raw[..at]).into_owned();
    let status: u16 = head.split(' ').nth(1).unwrap().parse().unwrap();
    Reply { status, head, body: raw[at + 4..].to_vec() }
}

fn raw(port: u16, request: &[u8]) -> Reply {
    let mut s = connect(port);
    s.write_all(request).unwrap();
    read_reply(s)
}

fn get(port: u16, target: &str) -> Reply {
    raw(port, format!("GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
}

fn post_json(port: u16, target: &str, body: &str) -> Reply {
    raw(
        port,
        format!(
            "POST {target} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .as_bytes(),
    )
}

const HANDLER: &str = r#"
function handler(req)
    if req.path == "/api/boom"
        error("kaboom")
    end if
    if req.method == "POST"
        return {echo = req.body, kind = type(req.body), ctype = req.headers["content-type"]}
    end if
    return {method = req.method, path = req.path, query = req.query, hasbody = req.body == none}
end function
"#;

// ------------------------------------------------------------------ static

#[test]
fn static_files_index_default_content_types_404_head_and_methods() {
    let (base, site) = fixture();
    let port = free_port();
    let h = start(format!("serve({port}, \"{}\", max_requests=20)", q(&site)));

    let r = get(port, "/");
    assert_eq!(r.status, 200);
    assert_eq!(r.text(), "<h1>home</h1>");
    assert_eq!(r.header("content-type").unwrap(), "text/html; charset=utf-8");
    assert_eq!(r.header("content-length").unwrap(), "13");

    let expect = [
        ("/index.html", "text/html; charset=utf-8"),
        ("/a.css", "text/css; charset=utf-8"),
        ("/app.js", "text/javascript; charset=utf-8"),
        ("/d.json", "application/json; charset=utf-8"),
        ("/p.png", "image/png"),
        ("/pic.jpg", "image/jpeg"),
        ("/i.svg", "image/svg+xml"),
        ("/t.txt", "text/plain; charset=utf-8"),
        ("/m.wasm", "application/wasm"),
        ("/c.csv", "text/csv; charset=utf-8"),
    ];
    for (path, ctype) in expect {
        let r = get(port, path);
        assert_eq!(r.status, 200, "{path}");
        assert_eq!(r.header("content-type").unwrap(), ctype, "{path}");
    }
    // binary bytes arrive intact
    let r = get(port, "/p.png");
    assert_eq!(r.body, vec![0x89u8, b'P', b'N', b'G', 0, 1, 2, 255]);

    // sub folder: trailing slash serves its index.html, without it redirects there
    // (so relative links in the page resolve)
    assert_eq!(get(port, "/sub/").text(), "<h1>sub</h1>");
    let r = get(port, "/sub?x=1");
    assert_eq!(r.status, 301);
    assert_eq!(r.header("location").unwrap(), "/sub/?x=1");

    // missing file, and a folder without an index.html: 404, no listing
    assert_eq!(get(port, "/nope.html").status, 404);
    let r = get(port, "/empty/");
    assert_eq!(r.status, 404);
    assert!(!r.text().contains("index"), "no directory listing");
    // dot-files are not served
    assert_eq!(get(port, "/.hidden").status, 404);

    // HEAD: same headers, no body
    let r = raw(port, b"HEAD /t.txt HTTP/1.1\r\nHost: x\r\n\r\n");
    assert_eq!(r.status, 200);
    assert_eq!(r.header("content-length").unwrap(), "5");
    assert!(r.body.is_empty());

    // other methods on a static path
    let r = raw(port, b"POST /t.txt HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\n\r\n");
    assert_eq!(r.status, 405);
    assert_eq!(r.header("allow").unwrap(), "GET, HEAD");

    // query string is ignored for static files
    assert_eq!(get(port, "/t.txt?v=2").text(), "plain");
    finish(h);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn default_folder_is_the_current_one_and_another_folder_can_be_named() {
    let (base, site) = fixture();
    let port = free_port();
    // positional folder argument, with a trailing slash like `serve(8080, "site/")`
    let h = start(format!("serve({port}, \"{}/sub/\", max_requests=2)", q(&site)));
    assert_eq!(get(port, "/").text(), "<h1>sub</h1>");
    assert_eq!(get(port, "/x.txt").text(), "inner");
    finish(h);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn traversal_attempts_never_leave_the_folder() {
    let (base, site) = fixture();
    let port = free_port();
    let attempts = [
        "/../secret.txt",
        "/%2e%2e/secret.txt",
        "/%2E%2E/secret.txt",
        "/sub/../../secret.txt",
        "/sub/%2e%2e/%2e%2e/secret.txt",
        "/..%2fsecret.txt",
        "/%2e%2e%2fsecret.txt",
        "/%2e%2e%5csecret.txt",
        "/..%5csecret.txt",
        "/sub/..\\..\\secret.txt",
        "/..\\secret.txt",
        "/%252e%252e/secret.txt",
        "//secret.txt",
        "/./../secret.txt",
        "/C:/Windows/win.ini",
        "/c:\\Windows\\win.ini",
        "/%43%3a/Windows/win.ini",
        "/..%00/secret.txt",
        "/.hidden",
        "/sub/.%2e/.%2e/secret.txt",
    ];
    let secret_abs = q(&base.join("secret.txt"));
    let abs = format!("/{secret_abs}");
    let h = start(format!("serve({port}, \"{}\", max_requests={})", q(&site), attempts.len() + 2));
    for a in attempts.iter().copied().chain([abs.as_str()]) {
        let r = get(port, a);
        assert!(!r.text().contains("TOP-SECRET"), "{a} leaked the secret file");
        assert_eq!(r.status, 404, "{a} should be 404, was {} ({})", r.status, r.text());
    }
    // a request line that is not an origin-form path at all is refused while
    // it is still being read (400), and is not counted
    let r = raw(port, b"GET ../secret.txt HTTP/1.1\r\nHost: x\r\n\r\n");
    assert_eq!(r.status, 400);
    // an absolute-form URI is not served either
    let r = raw(port, b"GET http://localhost/../secret.txt HTTP/1.1\r\nHost: x\r\n\r\n");
    assert_eq!(r.status, 400);
    // sanity: the server is still fine, and the legitimate neighbour is served
    assert_eq!(get(port, "/t.txt").text(), "plain");
    finish(h);
    let _ = std::fs::remove_dir_all(base);
}

// --------------------------------------------------------------------- api

#[test]
fn api_get_query_post_json_error_500_and_static_still_served() {
    let (base, site) = fixture();
    let port = free_port();
    let h = start(format!(
        "{HANDLER}\nserve({port}, \"{}\", api=handler, max_requests=10)",
        q(&site)
    ));

    // GET with a query string; percent-decoding and '+' in values
    let r = get(port, "/api/items?name=pi&n=3&who=a%20b+c");
    assert_eq!(r.status, 200);
    assert_eq!(r.header("content-type").unwrap(), "application/json; charset=utf-8");
    let j: serde_json::Value = serde_json::from_str(&r.text()).unwrap();
    assert_eq!(j["method"], "GET");
    assert_eq!(j["path"], "/api/items");
    assert_eq!(j["query"]["name"], "pi");
    assert_eq!(j["query"]["n"], "3"); // strings, never guessed numbers
    assert_eq!(j["query"]["who"], "a b c");
    assert_eq!(j["hasbody"], true);

    // the prefix itself goes to the handler
    assert_eq!(get(port, "/api").status, 200);

    // POST a JSON body: arrives parsed, and the reply is JSON
    let r = post_json(port, "/api/echo", "{\"a\": 1, \"list\": [1, 2, 3], \"s\": \"hi\"}");
    assert_eq!(r.status, 200);
    let j: serde_json::Value = serde_json::from_str(&r.text()).unwrap();
    assert_eq!(j["kind"], "record");
    assert_eq!(j["echo"]["a"], 1);
    assert_eq!(j["echo"]["list"], serde_json::json!([1, 2, 3]));
    assert_eq!(j["echo"]["s"], "hi");
    assert_eq!(j["ctype"], "application/json");

    // a non-JSON body arrives as the raw string
    let body = "just text";
    let r = raw(
        port,
        format!("POST /api/t HTTP/1.1\r\nHost: x\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes(),
    );
    let j: serde_json::Value = serde_json::from_str(&r.text()).unwrap();
    assert_eq!(j["echo"], "just text");

    // broken JSON with a JSON content type: 400, handler not called
    let r = post_json(port, "/api/echo", "{not json");
    assert_eq!(r.status, 400);
    assert!(r.text().contains("not valid JSON"), "{}", r.text());

    // a handler that raises: 500 with a small JSON error, and the server keeps serving
    let r = get(port, "/api/boom");
    assert_eq!(r.status, 500);
    let j: serde_json::Value = serde_json::from_str(&r.text()).unwrap();
    assert!(j["error"].as_str().unwrap().contains("kaboom"), "{j}");
    assert_eq!(get(port, "/api/after").status, 200);

    // static files are still served; "/apix" is not under "/api"
    assert_eq!(get(port, "/").text(), "<h1>home</h1>");
    assert_eq!(get(port, "/apix").status, 404);
    // HEAD to the api: headers, no body
    let r = raw(port, b"HEAD /api/h HTTP/1.1\r\nHost: x\r\n\r\n");
    assert_eq!(r.status, 200);
    assert!(r.body.is_empty());
    finish(h);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn api_prefix_option_and_return_shapes() {
    let (base, site) = fixture();
    let port = free_port();
    let script = format!(
        r#"
function h(req)
    if req.path == "/rpc/table"
        return table(x = [1, 2], name = ("a", "b"))
    end if
    if req.path == "/rpc/nan"
        return [1, nan, 3]
    end if
    if req.path == "/rpc/none"
        return none
    end if
    if req.path == "/rpc/unit"
        return 5 ohm
    end if
    return "plain string"
end function
serve({port}, "{}", api=h, prefix="/rpc", max_requests=6)
"#,
        q(&site)
    );
    let h = start(script);
    assert_eq!(get(port, "/rpc/table").text(), r#"[{"x":1,"name":"a"},{"x":2,"name":"b"}]"#);
    assert_eq!(get(port, "/rpc/nan").text(), "[1,null,3]");
    assert_eq!(get(port, "/rpc/none").text(), "null");
    assert_eq!(get(port, "/rpc/other").text(), "\"plain string\"");
    // a returned value with a unit cannot be written as plain JSON: 500, not a bare number
    let r = get(port, "/rpc/unit");
    assert_eq!(r.status, 500);
    assert!(r.text().contains("unit"), "{}", r.text());
    // the default prefix is no longer special
    assert_eq!(get(port, "/api/x").status, 404);
    finish(h);
    let _ = std::fs::remove_dir_all(base);
}

// ------------------------------------------------- one connection, many files

fn ask(s: &mut BufReader<TcpStream>, target: &str, more: &str) {
    s.get_mut().write_all(format!("GET {target} HTTP/1.1\r\nHost: localhost\r\n{more}\r\n").as_bytes()).unwrap();
}

/// The next reply of a connection that stays open.
fn next_reply(s: &mut BufReader<TcpStream>) -> Reply {
    s.get_ref().set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        assert_ne!(s.read_line(&mut head).unwrap(), 0, "closed after {head:?}");
    }
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    let mut r = Reply { status, head, body: Vec::new() };
    r.body = vec![0; r.header("Content-Length").map_or(0, |n| n.parse().unwrap())];
    s.read_exact(&mut r.body).unwrap();
    r
}

const KEEP: &str = "Connection: keep-alive\r\n";

#[test]
fn a_kept_connection_gives_file_after_file_and_what_is_unchanged_is_not_sent_again() {
    let (base, site) = fixture();
    let port = free_port();
    // without max_requests it runs until this process ends
    let _ = start(format!("serve({port}, \"{}\")", q(&site)));
    let mut s = BufReader::new(connect(port));
    for _ in 0..3 {
        for (file, text) in [("/t.txt", "plain"), ("/a.css", "body{}"), ("/", "<h1>home</h1>")] {
            ask(&mut s, file, KEEP);
            let r = next_reply(&mut s);
            assert_eq!((r.status, r.text().as_str(), r.header("Connection").as_deref()), (200, text, Some("keep-alive")), "{file}");
        }
    }
    // two at once are answered in their order
    s.get_mut()
        .write_all(format!("GET /a.css HTTP/1.1\r\nHost: x\r\n{KEEP}\r\nGET /t.txt HTTP/1.1\r\nHost: x\r\n{KEEP}\r\n").as_bytes())
        .unwrap();
    assert_eq!((next_reply(&mut s).text(), next_reply(&mut s).text()), ("body{}".into(), "plain".into()));
    // a file that is not there does not end it
    ask(&mut s, "/none.txt", KEEP);
    assert_eq!(next_reply(&mut s).status, 404);

    ask(&mut s, "/t.txt", KEEP);
    let first = next_reply(&mut s);
    let tag = first.header("ETag").expect(&first.head);
    assert_eq!(first.header("Cache-Control").as_deref(), Some("no-cache"), "the browser has to ask, every time");
    let unchanged = format!("{KEEP}If-None-Match: {tag}\r\n");
    ask(&mut s, "/t.txt", &unchanged);
    let r = next_reply(&mut s);
    assert_eq!((r.status, r.body.len(), r.header("ETag")), (304, 0, Some(tag.clone())));
    // the same size at the same moment is still another file
    std::fs::write(site.join("t.txt"), "plait").unwrap();
    ask(&mut s, "/t.txt", &unchanged);
    let r = next_reply(&mut s);
    assert_eq!((r.status, r.text()), (200, "plait".into()));
    assert_ne!(r.header("ETag"), Some(tag));

    // who does not ask for more is told where the reply ends, as before
    ask(&mut s, "/t.txt", "");
    let mut rest = Vec::new();
    s.read_to_end(&mut rest).unwrap();
    let rest = String::from_utf8_lossy(&rest);
    assert!(rest.contains("Connection: close") && rest.ends_with("plait"), "{rest}");
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn files_are_served_while_the_function_works() {
    let (base, site) = fixture();
    let port = free_port();
    let _ = start(format!("function slow(req)\n    sleep(3000)\n    return \"done\"\nend\nserve({port}, \"{}\", slow)", q(&site)));
    assert_eq!(get(port, "/t.txt").text(), "plain");
    // not written a moment before the function began
    std::thread::sleep(Duration::from_millis(200));
    let long = std::thread::spawn(move || get(port, "/api/x").text());
    std::thread::sleep(Duration::from_millis(300));
    for _ in 0..50 {
        assert_eq!(get(port, "/a.css").text(), "body{}");
    }
    assert!(!long.is_finished(), "the files waited for the function");
    assert_eq!(long.join().unwrap(), "\"done\"");
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn a_file_that_the_function_is_writing_is_sent_when_it_is_done() {
    let (base, site) = fixture();
    let port = free_port();
    std::fs::write(site.join("old.csv"), "old").unwrap();
    let _ = start(format!(
        r#"function slow(req)
    write_text("{0}/new.csv", "first")
    sleep(1200)
    append_text("{0}/new.csv", ",second")
    write_text("{0}/old.csv", "changed")
    sleep(600)
    write_text("{0}/old.csv", "changed again")
    return "done"
end
serve({port}, "{0}", slow)"#,
        q(&site)
    ));
    assert_eq!(get(port, "/old.csv").text(), "old");
    std::thread::sleep(Duration::from_millis(200));
    let work = std::thread::spawn(move || get(port, "/api/x").text());
    std::thread::sleep(Duration::from_millis(400));
    // not touched yet: it comes at once
    assert_eq!(get(port, "/old.csv").text(), "old");
    let new = std::thread::spawn(move || get(port, "/new.csv").text());
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(get(port, "/old.csv").text(), "changed again");
    assert_eq!(new.join().unwrap(), "first,second");
    assert_eq!(work.join().unwrap(), "\"done\"");
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn the_last_answer_arrives_and_then_the_kept_connections_end() {
    let (base, site) = fixture();
    let port = free_port();
    let big = "x".repeat(20_000_000);
    std::fs::write(site.join("big.txt"), &big).unwrap();
    let h = start(format!("function f(req)\n    stop_server()\n    return \"bye\"\nend\nserve({port}, \"{}\", f)", q(&site)));
    let mut idle = BufReader::new(connect(port));
    ask(&mut idle, "/t.txt", KEEP);
    assert_eq!(next_reply(&mut idle).text(), "plain");
    // one that is slow to take a large file
    std::thread::sleep(Duration::from_millis(200));
    let mut slow = BufReader::new(connect(port));
    ask(&mut slow, "/big.txt", KEEP);
    std::thread::sleep(Duration::from_millis(300));
    let mut last = BufReader::new(connect(port));
    ask(&mut last, "/api/x", KEEP);
    assert_eq!(next_reply(&mut last).text(), "\"bye\"");
    let asked = std::time::Instant::now();
    std::thread::sleep(Duration::from_millis(500));
    assert!(next_reply(&mut slow).text() == big, "the file is not whole");
    for s in [&mut idle, &mut last, &mut slow] {
        assert_eq!(s.read(&mut [0u8; 9]).unwrap(), 0, "ended, and not broken off");
    }
    finish(h);
    assert!(asked.elapsed() < Duration::from_secs(2), "{:?}", asked.elapsed());
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn a_request_has_one_reading_only() {
    let (base, site) = fixture();
    let port = free_port();
    let _ = start(format!("serve({port}, \"{}\", r => r.body)", q(&site)));
    let post = |headers: &str| raw(port, format!("POST /api/x HTTP/1.1\r\nHost: x\r\n{headers}\r\nhello").as_bytes());
    assert_eq!(post("Content-Length: 5\r\n").text(), "\"hello\"");
    assert_eq!(post("Content-Length: 5\r\ncontent-length: 5\r\n").status, 200);
    for bad in ["Content-Length: +5\r\n", "Content-Length: 5\r\nContent-Length: 0\r\n", "Content-Length: 0\r\nContent-Length: 5\r\n", "Content-Length : 5\r\n", "Content-Length: 5\r\n X: 1\r\n", "Content-Length:\r\n", "X: a\nContent-Length: 5\r\n", ": 1\r\n"] {
        assert_eq!(post(bad).status, 400, "{bad:?}");
    }
    let _ = std::fs::remove_dir_all(base);
}

// ------------------------------------------------------------------ safety

#[test]
fn a_slow_or_oversized_client_does_not_block_the_server() {
    let (base, site) = fixture();
    let port = free_port();
    let h = start(format!("serve({port}, \"{}\", max_requests=2)", q(&site)));

    // a client that connects and sends half a request line, then stalls
    let mut stalled = connect(port);
    stalled.write_all(b"GET /t.txt HT").unwrap();
    // meanwhile a normal client is served at once
    let t = Instant::now();
    assert_eq!(get(port, "/t.txt").text(), "plain");
    assert!(t.elapsed() < Duration::from_secs(5), "a stalled client delayed another one by {:?}", t.elapsed());

    // a body above the 1 MB cap is refused with 413 before it is read
    let r = raw(port, b"POST /t.txt HTTP/1.1\r\nHost: x\r\nContent-Length: 2000000\r\n\r\n");
    assert_eq!(r.status, 413);
    // chunked bodies are refused clearly instead of mis-read
    let r = raw(port, b"POST /t.txt HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n");
    assert_eq!(r.status, 501);
    // oversized header block
    let mut big = b"GET /t.txt HTTP/1.1\r\nX-Pad: ".to_vec();
    big.extend(std::iter::repeat(b'a').take(40_000));
    big.extend_from_slice(b"\r\n\r\n");
    assert_eq!(raw(port, &big).status, 431);

    assert_eq!(get(port, "/t.txt").text(), "plain");
    drop(stalled);
    finish(h);
    let _ = std::fs::remove_dir_all(base);
}

/// A refused request still has bytes on the way. Closing the socket over them
/// resets the connection, and the client loses the end of the reply (or all of
/// it), so the server has to read them off first.
#[test]
fn a_refused_request_still_gets_the_whole_reply() {
    let (base, site) = fixture();
    let port = free_port();
    let h = start(format!("serve({port}, \"{}\", max_requests=1)", q(&site)));
    let mut head = b"GET /t.txt HTTP/1.1\r\nX-Pad: ".to_vec();
    head.extend(std::iter::repeat(b'a').take(3_000_000));
    head.extend_from_slice(b"\r\n\r\n");
    let mut post = b"POST /t.txt HTTP/1.1\r\nHost: x\r\nContent-Length: 3000000\r\n\r\n".to_vec();
    post.extend(std::iter::repeat(b'b').take(3_000_000));
    // a client that reads a moment later, when a reset would already be there
    let slow = |request: &[u8]| {
        let mut s = connect(port);
        s.write_all(request).unwrap();
        std::thread::sleep(Duration::from_millis(150));
        read_reply(s)
    };
    for _ in 0..5 {
        let r = slow(&head);
        assert_eq!((r.status, r.text()), (431, "request headers too large\n".into()));
        let r = slow(&post);
        assert_eq!((r.status, r.text()), (413, "request body larger than 1 MB\n".into()));
    }
    assert_eq!(get(port, "/t.txt").text(), "plain");
    finish(h);
    let _ = std::fs::remove_dir_all(base);
}

/// With every reader busy the server answers 503. That request has bytes on
/// the way too, so its reply must arrive whole.
#[test]
fn the_busy_reply_arrives_whole() {
    let (base, site) = fixture();
    let port = free_port();
    let h = start(format!("serve({port}, \"{}\", max_requests=1)", q(&site)));
    let idle: Vec<TcpStream> = (0..64).map(|_| connect(port)).collect();
    std::thread::sleep(Duration::from_millis(200));
    let mut post = b"POST /t.txt HTTP/1.1\r\nHost: x\r\nContent-Length: 200000\r\n\r\n".to_vec();
    post.extend(std::iter::repeat(b'b').take(200_000));
    let empty = b"POST /t.txt HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\n\r\n".to_vec();
    for request in [&post, &empty].into_iter().cycle().take(24) {
        let mut s = connect(port);
        // the server has answered before the request is on its way
        std::thread::sleep(Duration::from_millis(50));
        let _ = s.write_all(request);
        std::thread::sleep(Duration::from_millis(50));
        let r = read_reply(s);
        assert_eq!((r.status, r.text()), (503, "too many connections\n".into()));
    }
    drop(idle);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(get(port, "/t.txt").text(), "plain");
    finish(h);
    let _ = std::fs::remove_dir_all(base);
}

/// The machine's outward-facing IP (what a LAN peer would use), found without
/// sending a packet. `None` on a machine with no network, where the
/// loopback-only check cannot be made.
fn lan_ip() -> Option<std::net::IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

#[test]
fn binds_loopback_only_by_default_and_all_interfaces_with_open_true() {
    let (base, site) = fixture();
    // default: the banner names 127.0.0.1 and the LAN address refuses the connection
    let port = free_port();
    let h = start(format!("serve({port}, \"{}\", max_requests=1)", q(&site)));
    assert_eq!(get(port, "/t.txt").status, 200);
    let it = finish(h);
    assert!(it.out.contains("http://127.0.0.1:"), "banner: {}", it.out);

    match lan_ip() {
        None => eprintln!("no non-loopback address on this machine: the LAN refusal half is not checked"),
        Some(ip) => {
            let port = free_port();
            let h = start(format!("serve({port}, \"{}\", max_requests=1)", q(&site)));
            let _ = connect(port); // wait until it is up (probe connection, closed unanswered)
            let lan = TcpStream::connect_timeout(&std::net::SocketAddr::new(ip, port), Duration::from_secs(3));
            assert!(lan.is_err(), "default serve answered on {ip}:{port}, it must be loopback-only");
            assert_eq!(get(port, "/t.txt").status, 200);
            finish(h);

            // Set by .cargo/config.toml, so that Windows does not ask about the
            // firewall for every build; the release check runs this with 0.
            if std::env::var("QU_LISTEN_LOCAL").is_ok_and(|v| v != "0" && !v.is_empty()) {
                let port = free_port();
                let h = start(format!("serve({port}, \"{}\", open=true, max_requests=1)", q(&site)));
                assert_eq!(get(port, "/t.txt").status, 200);
                let it = finish(h);
                assert!(it.out.contains("QU_LISTEN_LOCAL is set"), "{}", it.out);
                eprintln!("QU_LISTEN_LOCAL is set: open=true is not checked from the LAN address");
                let _ = std::fs::remove_dir_all(base);
                return;
            }

            let port = free_port();
            let h = start(format!("serve({port}, \"{}\", open=true, max_requests=1)", q(&site)));
            let _ = connect(port);
            let mut s = TcpStream::connect_timeout(&std::net::SocketAddr::new(ip, port), Duration::from_secs(3))
                .expect("open=true must answer on the LAN address");
            s.write_all(b"GET /t.txt HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            assert_eq!(read_reply(s).status, 200);
            finish(h);
        }
    }
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn sandbox_refuses_serve() {
    let mut it = Interp::new();
    it.set_sandboxed(true);
    let err = it.run("serve(0, max_requests=1)").unwrap_err().to_string();
    assert!(err.contains("serve") && err.to_lowercase().contains("sandbox"), "{err}");
}

#[test]
fn bad_arguments_and_unknown_options_are_errors_not_hangs() {
    let (base, site) = fixture();
    let s = q(&site);
    let err = |src: String| -> String {
        let mut it = Interp::new();
        it.run(&src).expect_err(&format!("expected an error from: {src}")).to_string()
    };
    assert!(err("serve(0, bogus=1)".into()).contains("unknown option `bogus`"));
    assert!(err("serve(0, colour=\"x\", max_requests=1)".into()).contains("unknown option"));
    assert!(err("serve(70000)".into()).contains("port"));
    assert!(err(format!("serve(0, \"{s}/no_such_folder\", max_requests=1)")).contains("cannot serve folder"));
    assert!(err(format!("serve(0, \"{s}/t.txt\", max_requests=1)")).contains("not a folder"));
    assert!(err(format!("serve(0, \"{s}\", api=5)")).contains("api= must be a function"));
    assert!(err(format!("serve(0, \"{s}\", api=\"handler\")")).contains("api= must be a function"));
    assert!(err(format!("function h(r)\n return 1\nend function\nserve(0, \"{s}\", api=h, prefix=\"api\")")).contains("must start with"));
    assert!(err(format!("function h(r)\n return 1\nend function\nserve(0, \"{s}\", api=h, prefix=\"/\")")).contains("prefix"));
    assert!(err(format!("serve(0, \"{s}\", max_requests=0)")).contains("max_requests"));
    assert!(err(format!("serve(0, \"{s}\", open=2)")).contains("open="));
    let _ = std::fs::remove_dir_all(base);
}

// ----------------------------------------------------------------- to_json

fn json_of(expr: &str) -> String {
    let mut it = Interp::new();
    it.run(&format!("s = to_json({expr})")).unwrap_or_else(|e| panic!("{expr}: {e}"));
    match it.get("s") {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn to_json_writes_plain_json_with_field_order_kept() {
    assert_eq!(json_of("{b = 1, a = \"x\", c = true}"), r#"{"b":1,"a":"x","c":true}"#);
    assert_eq!(json_of("{outer = {inner = [1, 2.5]}}"), r#"{"outer":{"inner":[1,2.5]}}"#);
    assert_eq!(json_of("[1, 2, 3]"), "[1,2,3]");
    assert_eq!(json_of("(1, \"two\", false)"), r#"[1,"two",false]"#);
    assert_eq!(json_of("42"), "42");
    assert_eq!(json_of("-0.5"), "-0.5");
    assert_eq!(json_of("1e20").parse::<f64>().unwrap(), 1e20);
    assert_eq!(json_of("true"), "true");
    assert_eq!(json_of("none"), "null");
    assert_eq!(json_of("\"hello\""), "\"hello\"");
}

#[test]
fn to_json_escapes_strings_and_keeps_unicode() {
    let mut it = Interp::new();
    it.run("t = chr(34) + \"q\" + chr(34) + chr(10) + chr(92) + chr(9) + \"é\"\ns = to_json(t)").unwrap();
    let Some(Value::Str(s)) = it.get("s") else { panic!() };
    assert_eq!(&**s, "\"\\\"q\\\"\\n\\\\\\té\"");
    // and it is valid JSON that reads back to the same text
    let back: String = serde_json::from_str(s).unwrap();
    assert_eq!(back, "\"q\"\n\\\té");
}

#[test]
fn to_json_never_writes_invalid_numbers() {
    assert_eq!(json_of("[1, nan, 3]"), "[1,null,3]");
    assert_eq!(json_of("nan"), "null");
    assert_eq!(json_of("{a = inf, b = -inf}"), r#"{"a":null,"b":null}"#);
    assert_eq!(json_of("[inf, 1]"), "[null,1]");
}

#[test]
fn to_json_tables_are_arrays_of_row_objects_and_matrices_arrays_of_rows() {
    assert_eq!(
        json_of("table(x = [1, 2], name = (\"a\", \"b\"))"),
        r#"[{"x":1,"name":"a"},{"x":2,"name":"b"}]"#
    );
    assert_eq!(json_of("[1, 2; 3, 4]"), "[[1,2],[3,4]]");
}

#[test]
fn to_json_refuses_what_has_no_plain_json_shape() {
    for (src, needle) in [
        ("to_json(5 ohm)", "unit"),
        ("to_json([1 ohm, 2 ohm])", "unit"),
        ("to_json(3 + 4j)", "no plain JSON"),
    ] {
        let mut it = Interp::new();
        let e = it.run(src).expect_err(src).to_string();
        assert!(e.contains(needle), "{src}: {e}");
    }
}

#[test]
fn to_json_round_trips_through_parse_json() {
    let mut it = Interp::new();
    it.run(
        r#"
r = {name = "ada", n = 3, ok = true, xs = [1, 2.5, -4], nested = {k = "v"}}
s = to_json(r)
r2 = parse_json(s)
same_name = r2.name == "ada"
same_n = r2.n == 3
same_ok = r2.ok == true
same_xs = all(r2.xs == [1, 2.5, -4])
same_k = r2.nested.k == "v"
t = table(x = [1, 2, 3], label = ("a", "b", "c"))
t2 = parse_json(to_json(t))
same_t = all(t2.x == [1, 2, 3])
same_label = t2.label[1] == "b"
"#,
    )
    .unwrap();
    for name in ["same_name", "same_n", "same_ok", "same_xs", "same_k", "same_t", "same_label"] {
        assert!(matches!(it.get(name), Some(Value::Bool(true))), "{name} = {:?}", it.get(name));
    }
}

#[test]
fn to_json_is_not_the_save_envelope() {
    let mut it = Interp::new();
    it.run("a = to_json([1, 2])\nb = jsonify([1, 2])").unwrap();
    let (Some(Value::Str(a)), Some(Value::Str(b))) = (it.get("a"), it.get("b")) else { panic!() };
    assert_eq!(&**a, "[1,2]");
    assert!(b.contains("\"type\""), "{b}");
}
