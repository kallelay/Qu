//! A web page as a PDF: `pdf.from_html` (v0.4.52).
//!
//! The web view of Windows, or an installed Chromium browser (Edge, Chrome,
//! Chromium, Brave), draws the page without a window and writes the PDF, so
//! text stays text, curves stay curves, and what the page looks like on the
//! screen is what is printed. Qu uses the commands of the debugging protocol:
//! only there can the paper have any size, and only there is it said that a
//! page did not load.
//!
//! Either gets a profile of its own in the temporary folder, and is gone,
//! folder included, when the call returns. A browser listens on this computer
//! only; the web view opens no port at all.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value as Json};

use crate::app_window::{self, Browser};

/// What to print, and on what.
pub struct Print<'a> {
    pub page: Page<'a>,
    pub browser: &'a Browser,
    /// Width and height of the paper in mm; `None` leaves it to the page's
    /// own `@page` rule, and A4 when it has none.
    pub paper: Option<(f64, f64)>,
    /// In mm, on all four sides.
    pub margin: f64,
    /// Whether the script names the margin. If not, and it names no paper
    /// either, a margin in the page's `@page` rule counts.
    pub margin_asked: bool,
    /// Seconds to wait after the page has loaded, for one that draws later.
    pub wait: f64,
    /// Seconds for everything.
    pub timeout: f64,
}

pub enum Page<'a> {
    Html(&'a str),
    File(PathBuf),
    Address(&'a str),
}

/// The PDF, and what the page complained about (a missing picture, a script
/// error): the page is printed all the same, but not in silence.
pub struct Printed {
    pub pdf: Vec<u8>,
    pub remarks: Vec<String>,
}

/// Adds the rule for the paper. A rule of the page marked `!important` would
/// still win, so what it says about the same things goes first; the browser
/// does not show the rules of a style sheet from another address.
const PAPER: &str = "(() => {
    const clear = rules => { for (const r of rules) {
        if (r instanceof CSSPageRule) for (const p of PARTS) r.style.removeProperty(p);
        else try { clear(r.cssRules || r.styleSheet.cssRules) } catch {}
    } };
    for (const s of [...document.styleSheets, ...document.adoptedStyleSheets]) try { clear(s.cssRules) } catch {}
    const s = new CSSStyleSheet();
    s.replaceSync(RULE);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, s];
})()";

pub fn print(job: &Print<'_>, stop: &dyn Fn() -> bool) -> Result<Printed, String> {
    let limits = Limits { until: Instant::now() + Duration::from_secs_f64(job.timeout), timeout: job.timeout, stop };
    let mut open = Open::new(job.browser, &limits)?.ok_or(
        "needs Edge, Chrome, Chromium or Brave to draw the page, and none was found -- name its program with browser=\"path\"",
    )?;
    let address = match &job.page {
        Page::Address(a) => (*a).to_string(),
        Page::File(p) => file_address(p),
        Page::Html(text) => {
            let file = open.hidden.folder.join("page.html");
            // the mark at the front says UTF-8, whatever the page says
            std::fs::write(&file, ["\u{feff}", text].concat()).map_err(|err| format!("could not write {}: {err}", file.display()))?;
            file_address(&file)
        }
    };
    let page = &mut open.page;
    for domain in ["Page", "Runtime", "Log"] {
        page.ask(&format!("{domain}.enable"), json!({}))?;
    }
    let went = page.ask("Page.navigate", json!({ "url": address }))?;
    if let Some(why) = went["errorText"].as_str().filter(|w| !w.is_empty()) {
        return Err(format!("the page {address} did not load: {why}"));
    }
    while !page.loaded {
        page.next()?;
    }
    // fonts can still be on their way after the page has loaded
    page.ask("Runtime.evaluate", json!({ "expression": "document.fonts.ready.then(() => 1)", "awaitPromise": true }))?;
    page.idle(Duration::from_secs_f64(job.wait))?;

    // The browser's paper and margins are whole numbers of points. What is too
    // much of the paper is cut off after, so on the right it is a margin first:
    // a box as wide as the page keeps its edge. (At the bottom that would push
    // a box as high as the page onto a second one.)
    let points = |mm: f64| mm / 25.4 * 72.0;
    let whole = |mm: f64| (points(mm) - 1e-6).ceil();
    let (width, height) = job.paper.unwrap_or((210.0, 297.0));
    let margin = points(job.margin);
    let spare = (whole(width) - points(width)).max(0.0);
    // What the script asks for counts more than an `@page` rule of the page:
    // the browser would put a page of another size in the middle of the paper,
    // turn it or shrink it. A rule of its own says it, as only that one takes
    // parts of a point.
    let mut rule = String::new();
    if job.paper.is_some() {
        rule += &format!("size: {}pt {}pt !important; ", whole(width), whole(height));
    }
    if job.paper.is_some() || job.margin_asked {
        rule += &format!("margin: {margin:.4}pt {:.4}pt {margin:.4}pt {margin:.4}pt !important", margin + spare);
        // A sheet made by a script is allowed also where the page forbids
        // styles in the text.
        let add = PAPER
            .replace("RULE", &json!(format!("@page {{ {rule} }}")).to_string())
            .replace("PARTS", if job.paper.is_some() { "['size', 'margin']" } else { "['margin']" });
        let done = page.ask("Runtime.evaluate", json!({ "expression": add }))?;
        if !done["exceptionDetails"].is_null() {
            return Err(format!("the paper could not be set: {}", done["exceptionDetails"]["exception"]["description"].as_str().unwrap_or("no reason given")));
        }
    }
    let got = page.ask(
        "Page.printToPDF",
        json!({
            "paperWidth": whole(width) / 72.0, "paperHeight": whole(height) / 72.0,
            "marginTop": margin / 72.0, "marginBottom": margin / 72.0,
            "marginLeft": margin / 72.0, "marginRight": (margin + spare) / 72.0,
            "printBackground": true, "preferCSSPageSize": true,
        }),
    )?;
    let pdf = got["data"].as_str().map(crate::bytes_ops::from_base64).transpose()?.unwrap_or_default();
    if !pdf.starts_with(b"%PDF") {
        return Err("the browser wrote no PDF".into());
    }
    // (A page with an `@page` size of its own keeps it, unless it is this one.)
    let pdf = qu_pdf::cut_paper(&pdf, points(width), points(height))?;
    let remarks = std::mem::take(&mut page.remarks);
    open.close()?;
    Ok(Printed { pdf, remarks })
}

/// What a script finds in a page: `script` is an expression, or a promise of
/// one, and gives text. `None` without a browser on this computer.
#[cfg(test)]
pub(crate) fn ask_page(html: &str, script: &str) -> Option<String> {
    let never = || false;
    let limits = Limits { until: Instant::now() + Duration::from_secs(90), timeout: 90.0, stop: &never };
    let look = || -> Result<Option<String>, String> {
        let Some(mut open) = Open::new(&Browser::Auto, &limits)? else { return Ok(None) };
        let file = open.hidden.folder.join("page.html");
        std::fs::write(&file, ["\u{feff}", html].concat()).map_err(|err| err.to_string())?;
        let page = &mut open.page;
        page.ask("Page.enable", json!({}))?;
        page.ask("Page.navigate", json!({ "url": file_address(&file) }))?;
        while !page.loaded {
            page.next()?;
        }
        let got = page.ask("Runtime.evaluate", json!({ "expression": script, "awaitPromise": true, "returnByValue": true }))?;
        open.close()?;
        got["result"]["value"].as_str().map(|s| Some(s.to_string())).ok_or_else(|| got.to_string())
    };
    look().unwrap_or_else(|m| panic!("{m}"))
}

/// `file:///C:/a%20b/page.html`
fn file_address(path: &Path) -> String {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let text = full.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file://");
    // `//server/share/page.html` names its host itself
    let text = match text.strip_prefix("//") {
        Some(share) if cfg!(windows) => share.to_string(),
        _ if text.starts_with('/') => text,
        _ => format!("/{text}"),
    };
    for b in text.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

struct Limits<'a> {
    until: Instant,
    timeout: f64,
    stop: &'a dyn Fn() -> bool,
}

impl Limits<'_> {
    fn check(&self) -> Result<(), String> {
        if (self.stop)() {
            return Err("interrupted".into());
        }
        if Instant::now() > self.until {
            return Err(format!("the page was not printed within {} s -- timeout= gives it more time", self.timeout));
        }
        Ok(())
    }
}

/// An empty page that takes commands. The parts end in this order: the
/// connections, then what they lead to, then its folder.
struct Open<'a> {
    page: Talk<'a>,
    /// The connection to the browser itself; the web view has none.
    browser: Option<Talk<'a>>,
    hidden: Hidden,
}

impl<'a> Open<'a> {
    /// `None` when there is nothing on this computer that draws pages.
    fn new(browser: &Browser, limits: &'a Limits<'a>) -> Result<Option<Open<'a>>, String> {
        #[cfg(windows)]
        if !matches!(browser, Browser::Program(_)) && crate::web_view::available() {
            let hidden = Hidden::folder()?;
            // One that does not start leaves it to the browser.
            if let Ok(page) = crate::web_view::Page::open(&hidden.folder.join("profile")) {
                return Ok(Some(Open { page: Talk::new(Line::View(page), limits), browser: None, hidden }));
            }
        }
        let program = match browser {
            Browser::Program(p) => p.clone(),
            _ => match app_window::find_browser() {
                Some(p) => p,
                None => return Ok(None),
            },
        };
        let hidden = Hidden::start(&program)?;
        let (port, path) = hidden.connection(limits)?;
        let mut browser = Talk::open(port, &path, limits)?;
        let target = browser.ask("Target.createTarget", json!({ "url": "about:blank" }))?;
        let Some(id) = target["targetId"].as_str() else { return Err("the browser opened no page".into()) };
        let page = Talk::open(port, &format!("/devtools/page/{id}"), limits)?;
        Ok(Some(Open { page, browser: Some(browser), hidden }))
    }

    /// Asked first, a browser ends all its processes; `Hidden` sees to the rest.
    fn close(&mut self) -> Result<(), String> {
        if let Some(browser) = &mut self.browser {
            browser.tell("Browser.close", json!({}))?;
        }
        Ok(())
    }
}

/// The folder of the page, and the browser without a window if one draws it;
/// both go with this value.
struct Hidden {
    child: Option<Child>,
    folder: PathBuf,
}

impl Hidden {
    fn folder() -> Result<Hidden, String> {
        let folder = std::env::temp_dir().join(format!("qu-print-{}", app_window::secret()));
        std::fs::create_dir_all(&folder).map_err(|err| format!("could not create {}: {err}", folder.display()))?;
        Ok(Hidden { child: None, folder })
    }

    fn start(program: &Path) -> Result<Hidden, String> {
        let mut hidden = Hidden::folder()?;
        let folder = &hidden.folder;
        let child = Command::new(program)
            .args(["--headless=new", "--disable-gpu", "--remote-debugging-port=0"])
            .arg(format!("--user-data-dir={}", folder.join("profile").display()))
            .args(["--no-first-run", "--no-default-browser-check", "--disable-background-mode", "--disable-sync"])
            .args(["--disable-extensions", "--disable-features=Translate,msEdgeSidebarV2", "about:blank"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        hidden.child = Some(child.map_err(|err| format!("could not start {}: {err}", program.display()))?);
        Ok(hidden)
    }

    /// Port and path of the debugging connection, which the browser writes
    /// into its profile once it listens.
    fn connection(&self, limits: &Limits<'_>) -> Result<(u16, String), String> {
        let file = self.folder.join("profile").join("DevToolsActivePort");
        loop {
            if let Ok(text) = std::fs::read_to_string(&file) {
                let mut lines = text.lines();
                if let (Some(Ok(port)), Some(path)) = (lines.next().map(|l| l.trim().parse()), lines.next()) {
                    return Ok((port, path.trim().to_string()));
                }
            }
            limits.check()?;
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let start = Instant::now();
            while matches!(child.try_wait(), Ok(None)) && start.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
        // Its helper processes let go of their files a moment later.
        for _ in 0..50 {
            if std::fs::remove_dir_all(&self.folder).is_ok() || !self.folder.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Where the commands go: a browser's debugging connection, which is a
/// WebSocket with JSON in it, or the web view.
enum Line {
    Socket { stream: TcpStream, bytes: Vec<u8> },
    #[cfg(windows)]
    View(crate::web_view::Page),
}

/// One conversation with a page or a browser.
struct Talk<'a> {
    line: Line,
    next_id: u64,
    limits: &'a Limits<'a>,
    loaded: bool,
    crashed: bool,
    remarks: Vec<String>,
}

impl<'a> Talk<'a> {
    fn new(line: Line, limits: &'a Limits<'a>) -> Talk<'a> {
        Talk { line, next_id: 0, limits, loaded: false, crashed: false, remarks: Vec::new() }
    }

    fn open(port: u16, path: &str, limits: &'a Limits<'a>) -> Result<Talk<'a>, String> {
        let lost = |err: std::io::Error| format!("the browser does not answer: {err}");
        let mut stream = TcpStream::connect(("127.0.0.1", port)).map_err(lost)?;
        stream.set_nodelay(true).ok();
        stream.set_read_timeout(Some(Duration::from_millis(50))).map_err(lost)?;
        stream
            .write_all(
                format!(
                    "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
                     Sec-WebSocket-Key: cXUtcHJpbnQtcGFnZS0wMQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
                )
                .as_bytes(),
            )
            .map_err(lost)?;
        let mut bytes = Vec::new();
        let end = loop {
            if let Some(i) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                break i + 4;
            }
            limits.check()?;
            read(&mut stream, &mut bytes)?;
        };
        let head: Vec<u8> = bytes.drain(..end).collect();
        if !head.starts_with(b"HTTP/1.1 101") {
            let line = String::from_utf8_lossy(&head).lines().next().unwrap_or_default().to_string();
            return Err(format!("the browser refused the connection: {line}"));
        }
        Ok(Talk::new(Line::Socket { stream, bytes }, limits))
    }

    /// The next message, or `None` after about 50 ms without a whole one.
    fn message(&mut self) -> Result<Option<Json>, String> {
        self.limits.check()?;
        if self.crashed {
            return Err("the page made the browser crash".into());
        }
        match &mut self.line {
            #[cfg(windows)]
            Line::View(page) => page.next(Duration::from_millis(50)),
            Line::Socket { stream, bytes } => {
                if let Some(m) = first_message(bytes)? {
                    return Ok(Some(m));
                }
                read(stream, bytes)?;
                Ok(None)
            }
        }
    }

    /// Wait for one message.
    fn next(&mut self) -> Result<Json, String> {
        loop {
            if let Some(m) = self.message()? {
                self.note(&m);
                return Ok(m);
            }
        }
    }

    /// What a message says about the page.
    fn note(&mut self, m: &Json) {
        match m["method"].as_str() {
            Some("Page.loadEventFired") => self.loaded = true,
            Some("Inspector.targetCrashed") => self.crashed = true,
            Some("Runtime.exceptionThrown") => {
                let d = &m["params"]["exceptionDetails"];
                let what = d["exception"]["description"].as_str().or(d["text"].as_str()).unwrap_or("an error in a script");
                self.remarks.push(what.lines().next().unwrap_or_default().to_string());
            }
            Some("Log.entryAdded") if m["params"]["entry"]["level"] == "error" => {
                let entry = &m["params"]["entry"];
                let part = |k: &str| entry[k].as_str().unwrap_or_default().to_string();
                self.remarks.push(format!("{} {}", part("text"), part("url")).trim().to_string());
            }
            _ => {}
        }
    }

    fn idle(&mut self, time: Duration) -> Result<(), String> {
        let end = Instant::now() + time;
        while Instant::now() < end {
            if let Some(m) = self.message()? {
                self.note(&m);
            }
        }
        Ok(())
    }

    fn tell(&mut self, method: &str, params: Json) -> Result<u64, String> {
        self.next_id += 1;
        let stream = match &mut self.line {
            #[cfg(windows)]
            Line::View(page) => {
                page.ask(self.next_id, method, &params)?;
                return Ok(self.next_id);
            }
            Line::Socket { stream, .. } => stream,
        };
        let text = json!({ "id": self.next_id, "method": method, "params": params }).to_string();
        // A client masks what it sends; four zeros are a mask that changes nothing.
        let mut out = vec![0x81];
        match text.len() {
            n if n < 126 => out.push(0x80 | n as u8),
            n if n < 65536 => {
                out.push(0x80 | 126);
                out.extend((n as u16).to_be_bytes());
            }
            n => {
                out.push(0x80 | 127);
                out.extend((n as u64).to_be_bytes());
            }
        }
        out.extend([0; 4]);
        out.extend(text.as_bytes());
        stream.write_all(&out).map_err(|err| format!("the connection to the browser broke: {err}"))?;
        Ok(self.next_id)
    }

    fn ask(&mut self, method: &str, params: Json) -> Result<Json, String> {
        let id = self.tell(method, params)?;
        loop {
            let mut m = self.next()?;
            if m["id"] == id {
                if let Some(why) = m["error"]["message"].as_str() {
                    return Err(format!("the browser refused {method}: {why}"));
                }
                return Ok(m["result"].take());
            }
        }
    }
}

/// More bytes, or 50 ms without any.
fn read(stream: &mut TcpStream, bytes: &mut Vec<u8>) -> Result<(), String> {
    let mut part = [0u8; 65536];
    match stream.read(&mut part) {
        Ok(0) => Err("the browser ended before the page was printed".into()),
        Ok(n) => {
            bytes.extend_from_slice(&part[..n]);
            Ok(())
        }
        Err(err) if matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => Ok(()),
        Err(err) => Err(format!("the connection to the browser broke: {err}")),
    }
}

/// Take the message at the front, which can come in several frames; `None`
/// while it is not all there.
fn first_message(bytes: &mut Vec<u8>) -> Result<Option<Json>, String> {
    let (mut text, mut at) = (Vec::new(), 0);
    while let Some((head, len, last, kind)) = frame(&bytes[at..]) {
        let Some(part) = bytes.get(at + head..at + head + len) else { break };
        at += head + len;
        match kind {
            0..=2 => {
                text.extend_from_slice(part);
                if last {
                    bytes.drain(..at);
                    return serde_json::from_slice(&text).map(Some).map_err(|err| format!("the browser's answer cannot be read: {err}"));
                }
            }
            8 => return Err("the browser ended before the page was printed".into()),
            _ => {}
        }
    }
    Ok(None)
}

/// Head length, content length, last part?, kind of the frame at the front.
fn frame(b: &[u8]) -> Option<(usize, usize, bool, u8)> {
    let (first, second) = (*b.first()?, *b.get(1)?);
    let (head, len) = match second & 0x7f {
        126 => (4, u16::from_be_bytes(b.get(2..4)?.try_into().ok()?) as usize),
        127 => (10, u64::from_be_bytes(b.get(2..10)?.try_into().ok()?) as usize),
        n => (2, n as usize),
    };
    Some((head, len, first & 0x80 != 0, first & 0x0f))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_of_all_three_sizes() {
        assert_eq!(frame(&[0x81]), None);
        assert_eq!(frame(&[0x81, 5]), Some((2, 5, true, 1)));
        assert_eq!(frame(&[0x01, 126, 1, 0]), Some((4, 256, false, 1)));
        assert_eq!(frame(&[0x80, 126, 1]), None);
        assert_eq!(frame(&[0x80, 127, 0, 0, 0, 0, 0, 1, 0, 0]), Some((10, 65536, true, 0)));
    }

    #[test]
    fn a_message_can_come_in_parts() {
        let mut bytes = vec![0x01, 4, b'{', b'"', b'a', b'"', 0x89, 0, 0x80, 3, b':', b'1'];
        assert!(first_message(&mut bytes).unwrap().is_none());
        assert_eq!(bytes.len(), 12, "nothing is taken before all is there");
        bytes.extend([b'}', 0x81]);
        assert_eq!(first_message(&mut bytes).unwrap(), Some(json!({ "a": 1 })));
        assert_eq!(bytes, [0x81]);
    }

    #[test]
    fn a_file_has_an_address() {
        if cfg!(windows) {
            assert_eq!(file_address(Path::new("C:\\a b\\Größe #1.html")), "file:///C:/a%20b/Gr%C3%B6%C3%9Fe%20%231.html");
            assert_eq!(file_address(Path::new("\\\\server\\share\\p.html")), "file://server/share/p.html");
        } else {
            assert_eq!(file_address(Path::new("/a b/p?.html")), "file:///a%20b/p%3F.html");
        }
    }
}
