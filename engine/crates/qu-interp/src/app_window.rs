//! The window behind `open_app(folder, api=handler)` (v0.4.52): which browser
//! shows it, the pages that are open in it, and the small script they get.
//!
//! On Windows the window is the web view that is part of the system (see
//! `web_view`). Elsewhere, and on a PC without it, it is a Chromium browser
//! (Edge, Chrome, Chromium, Brave) in its "app" mode: no address bar, no tabs,
//! an own profile. Nothing of the user's browser is touched either way, and
//! nothing has to be installed with Qu.
//!
//! Every page holds one open connection (`/_qu/events`). It carries what
//! `page_send` sends, and its end is how a closed page is noticed. The other
//! way round, a page whose connection cannot be restored closes itself: a
//! window never outlives its program.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Open pages one server holds at a time; more are refused.
const MAX_PAGES: usize = 32;

#[derive(Default)]
struct Inner {
    streams: Vec<(u64, TcpStream)>,
    /// When the last open page went away; `None` before the first one came.
    empty_since: Option<Instant>,
}

/// The pages that are listening.
#[derive(Default)]
pub struct Pages {
    inner: Mutex<Inner>,
    next: AtomicU64,
}

impl Pages {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Answer `/_qu/events` and keep the connection. A thread waits for its
    /// end. `false` when there are too many pages already.
    pub fn add(self: &Arc<Self>, mut stream: TcpStream) -> bool {
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n\r\nretry: 500\n\n";
        // Long enough for a page that is drawing thousands of shapes: cut off,
        // it would ask for all of them again.
        stream.set_write_timeout(Some(Duration::from_secs(10))).ok();
        stream.set_read_timeout(None).ok();
        let Ok(mut reader) = stream.try_clone() else { return false };
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        {
            let mut inner = self.lock();
            if inner.streams.len() >= MAX_PAGES {
                return false;
            }
            if stream.write_all(head.as_bytes()).is_err() {
                return true;
            }
            inner.streams.push((id, stream));
        }
        let pages = self.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 256];
            while matches!(reader.read(&mut chunk), Ok(n) if n > 0) {}
            pages.remove(id);
        });
        true
    }

    fn remove(&self, id: u64) {
        let mut inner = self.lock();
        inner.streams.retain(|(k, _)| *k != id);
        if inner.streams.is_empty() {
            inner.empty_since = Some(Instant::now());
        }
    }

    /// How many pages have come so far.
    pub fn joined(&self) -> u64 {
        self.next.load(Ordering::Relaxed)
    }

    pub fn count(&self) -> usize {
        self.lock().streams.len()
    }

    /// Since when no page is open any more; `None` while one is, or before
    /// the first.
    fn empty_for(&self) -> Option<Duration> {
        let inner = self.lock();
        if inner.streams.is_empty() { inner.empty_since.map(|t| t.elapsed()) } else { None }
    }

    /// Send `event` with its JSON `data` to every page; how many got it.
    pub fn send(&self, event: &str, data: &str) -> usize {
        let text = format!("event: {event}\ndata: {data}\n\n");
        let mut inner = self.lock();
        inner.streams.retain_mut(|(_, s)| {
            let sent = s.write_all(text.as_bytes()).and_then(|_| s.flush()).is_ok();
            if !sent {
                // wakes the thread that waits for its end
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
            sent
        });
        inner.streams.len()
    }

    pub fn close_all(&self) {
        for (_, s) in self.lock().streams.drain(..) {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// What every page of `open_app` gets, and a page of `serve` can ask for with
/// `<script src="/_qu/app.js"></script>`.
pub fn page_script(prefix: &str, close_with_program: bool) -> String {
    const JS: &str = r#"(() => {
  if (window.qu) return;
  const prefix = @PREFIX@, closeWithProgram = @CLOSE@;
  let source = null, lostAt = 0, over = false, connected = null;
  const wanted = [];
  // A frame listens through the page around it. A browser allows six
  // connections to one server: with one for each frame, everything after the
  // sixth would wait for ever.
  let above = null;
  try { if (parent !== window && parent.qu && parent.qu._listen) above = parent.qu; } catch (e) { /* a page of another site */ }
  // A call waits until this page can be sent something: the function may
  // answer with page_send, and that would be lost.
  let listening = new Promise(done => { connected = () => { listening = null; done(); }; });
  setTimeout(() => connected(), 3000);
  function listen(event, handler) {
    // One function with a mistake must not keep the event from the others.
    if (above) above._listen(window, event, data => {
      try { handler(JSON.parse(data)); } catch (err) { window.reportError ? window.reportError(err) : setTimeout(() => { throw err; }); }
    });
    else source.addEventListener(event, e => handler(JSON.parse(e.data)));
  }
  // what frames want to hear: frame -> event -> functions
  const heard = new Map(), relayed = new Set();
  function pass(event) {
    source.addEventListener(event, e => heard.forEach(names => (names.get(event) || []).forEach(take => take(e.data))));
  }
  function connect() {
    if (above) {
      above._ready().then(connected);
      const stop = parent, ended = () => end();
      stop.addEventListener("qu-end", ended);
      addEventListener("pagehide", () => { stop.removeEventListener("qu-end", ended); above._leave(window); });
      addEventListener("pageshow", e => { if (e.persisted) location.reload(); });
      return;
    }
    source = new EventSource("/_qu/events");
    source.onopen = () => { lostAt = 0; connected(); };
    source.onerror = () => {
      connected();
      if (over) return;
      lostAt = lostAt || Date.now();
      if (Date.now() - lostAt > 3000) { end(); return; }
      if (source.readyState === 2) { source.close(); setTimeout(connect, 500); }
    };
    source.addEventListener("_close", end);
    wanted.forEach(([event, handler]) => handler ? listen(event, handler) : pass(event));
  }
  function end() {
    over = true;
    if (source) source.close();
    dispatchEvent(new Event("qu-end"));
    if (!closeWithProgram || above) return;
    window.close();
    setTimeout(() => { document.title = "Ended"; document.body.textContent = "This program has ended. You can close this window."; }, 400);
  }
  window.qu = {
    // await qu.call("name", data): the answer of the api= function in Qu.
    // A file arrives as its bytes, whatever its type; numbers of any array
    // type arrive as numbers. JSON would write {} for a file inside a record.
    async call(name, data) {
      const plain = (key, value) => {
        if (ArrayBuffer.isView(value) && !(value instanceof DataView)) return Array.from(value);
        if (value instanceof Blob || value instanceof ArrayBuffer || value instanceof FormData || value instanceof Map || value instanceof Set)
          throw new TypeError(`qu.call: a ${value.constructor.name} cannot be sent as data; send a file by itself, as in qu.call("upload?name=a.csv", file)`);
        return value;
      };
      const options = data === undefined ? { method: "POST" }
        : data instanceof Blob || data instanceof ArrayBuffer ? { method: "POST", headers: { "Content-Type": "application/octet-stream" }, body: data }
        : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(data, plain) };
      if (listening) await listening;
      const reply = await fetch(prefix + "/" + name, options);
      const type = reply.headers.get("Content-Type") || "";
      const value = type.includes("json") ? await reply.json() : type.startsWith("text/") ? await reply.text() : await reply.blob();
      if (!reply.ok) throw new Error((value && value.error) || (typeof value === "string" && value) || "status " + reply.status);
      return value;
    },
    // qu.on("name", value => ...): what page_send("name", value) sends
    on(event, handler) { wanted.push([event, handler]); listen(event, handler); },
    // for the frames in this page
    _ready: () => listening || Promise.resolve(),
    _listen(frame, event, take) {
      if (above) return above._listen(frame, event, take);
      const names = heard.get(frame) || heard.set(frame, new Map()).get(frame);
      names.set(event, [...(names.get(event) || []), take]);
      if (relayed.has(event)) return;
      relayed.add(event);
      const relay = [event, null];
      wanted.push(relay);
      pass(event);
    },
    _leave(frame) { if (above) above._leave(frame); else heard.delete(frame); },
  };
  connect();
})();
"#;
    JS.replace("@PREFIX@", &serde_json::to_string(prefix).unwrap_or_else(|_| "\"/api\"".into()))
        .replace("@CLOSE@", if close_with_program { "true" } else { "false" })
}

/// Put the script tag into an HTML page, before anything of its own runs.
pub fn with_script(html: &[u8]) -> Vec<u8> {
    const TAG: &[u8] = b"<script src=\"/_qu/app.js\"></script>";
    let lower = html.to_ascii_lowercase();
    if find(&lower, b"/_qu/app.js").is_some() {
        return html.to_vec();
    }
    let after = |tag: &[u8]| {
        let mut from = 0;
        while let Some(i) = find(&lower[from..], tag) {
            let end = from + i + tag.len();
            // `<head` must not match `<header`
            if matches!(lower.get(end), Some(b'>' | b' ' | b'\t' | b'\r' | b'\n')) {
                return lower[end..].iter().position(|b| *b == b'>').map(|j| end + j + 1);
            }
            from = end;
        }
        None
    };
    let at = after(b"<head").or_else(|| after(b"<html")).or_else(|| after(b"<!doctype")).unwrap_or(0);
    let mut out = Vec::with_capacity(html.len() + TAG.len());
    out.extend_from_slice(&html[..at]);
    out.extend_from_slice(TAG);
    out.extend_from_slice(&html[at..]);
    out
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// 128 bits nobody outside this process can guess: two hashes under keys the
/// standard library draws from the operating system.
pub fn secret() -> String {
    use std::hash::{BuildHasher, Hasher};
    (0..2)
        .map(|i| {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(i);
            format!("{:016x}", h.finish())
        })
        .collect()
}

/// A number that is the same for the same folder at every start.
pub fn folder_number(root: &Path) -> u64 {
    // FNV-1a: `DefaultHasher` may change between Rust versions
    root.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Which program shows the window.
pub enum Browser {
    /// The web view of Windows, else a Chromium browser that is installed, else
    /// the default browser.
    Auto,
    /// The default browser, in a normal tab.
    Default,
    /// None: the address is only printed.
    None,
    Program(PathBuf),
}

pub struct Window {
    child: Option<Child>,
    /// The program that was asked to open the default browser, where it says
    /// whether it could (`rundll32` does not).
    opener: Option<Child>,
    #[cfg(windows)]
    view: Option<crate::web_view::View>,
    opened: Instant,
    /// It was on the screen at some time.
    seen: bool,
    /// Since when it is not any more.
    gone: Option<Instant>,
}

pub struct Look<'a> {
    pub url: &'a str,
    pub width: u32,
    pub height: u32,
    pub hidden: bool,
    pub profile: PathBuf,
}

/// "Automatically detect settings" is on in every Windows, and a browser then
/// looks for a proxy in the network before its first request of all, also one to
/// this PC: 0.9 s at every start where there is none. Windows itself can be
/// asked instead. It knows that this PC needs no proxy, and still finds the one
/// of a company for other addresses.
pub const PROXY_BY_WINDOWS: &str = "--winhttp-proxy-resolver";

impl Window {
    fn new(child: Option<Child>) -> Window {
        Window {
            child,
            opener: None,
            #[cfg(windows)]
            view: None,
            opened: Instant::now(),
            seen: false,
            gone: None,
        }
    }

    /// Open it. The second value is a remark for the user, if there is one.
    pub fn open(browser: &Browser, look: &Look<'_>) -> Result<(Window, Option<String>), String> {
        // why the web view that is there did not open
        #[allow(unused_mut)]
        let mut failed: Option<String> = None;
        let program = match browser {
            Browser::None => return Ok((Window::new(None), None)),
            Browser::Default => None,
            Browser::Program(p) => Some(p.clone()),
            Browser::Auto => {
                #[cfg(windows)]
                if crate::web_view::available() {
                    match crate::web_view::View::open(look) {
                        Ok(view) => return Ok((Window { view: Some(view), ..Window::new(None) }, None)),
                        Err(why) => failed = Some(why),
                    }
                }
                find_browser()
            }
        };
        let Some(program) = program else {
            if look.hidden {
                return Err("hidden=true needs Edge, Chrome, Chromium or Brave, and none was found -- name its program with browser=\"path\"".into());
            }
            let opener = open_default(look.url)?;
            let note = matches!(browser, Browser::Auto)
                .then(|| "no Edge, Chrome, Chromium or Brave was found, so the page opens in the default browser".to_string());
            return Ok((Window { opener: (!cfg!(windows)).then_some(opener), ..Window::new(None) }, failed.or(note)));
        };
        std::fs::create_dir_all(&look.profile).map_err(|err| format!("could not create {}: {err}", look.profile.display()))?;
        // An own window does not offer to translate itself. The browser reads
        // this once, when it sets the profile up.
        let settings = look.profile.join("Default").join("Preferences");
        if !settings.exists() {
            let _ = std::fs::create_dir_all(look.profile.join("Default"));
            let _ = std::fs::write(settings, r#"{"translate":{"enabled":false}}"#);
        }
        let mut cmd = Command::new(&program);
        if look.hidden {
            cmd.arg("--headless=new").arg("--disable-gpu").arg(look.url);
        } else {
            cmd.arg(format!("--app={}", look.url));
        }
        cmd.arg(format!("--user-data-dir={}", look.profile.display()))
            .arg(format!("--window-size={},{}", look.width, look.height))
            .args(["--no-first-run", "--no-default-browser-check", "--disable-background-mode", "--disable-sync"])
            .arg("--disable-features=Translate,msEdgeSidebarV2")
            .args(cfg!(windows).then_some(PROXY_BY_WINDOWS))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let child = cmd.spawn().map_err(|err| format!("could not start {}: {err}", program.display()))?;
        Ok((Window::new(Some(child)), failed.map(|why| format!("{why}; an installed browser shows the window"))))
    }

    /// The browser's process, while the one that was started here shows the
    /// window. One that was open already takes the page over and ours ends.
    pub fn process(&mut self) -> Option<u32> {
        #[cfg(windows)]
        if self.view.is_some() {
            return Some(std::process::id());
        }
        if self.exited() { None } else { self.child.as_ref().map(Child::id) }
    }

    fn exited(&mut self) -> bool {
        match &mut self.child {
            Some(c) => !matches!(c.try_wait(), Ok(None)),
            None => true,
        }
    }

    /// Is it on the screen? `None` when that cannot be told: not on Windows,
    /// hidden, or shown by another process than the one started here.
    fn visible(&mut self) -> Option<bool> {
        #[cfg(windows)]
        if let Some(c) = &self.child {
            let now = screen::window_of(c.id()) != 0;
            self.seen |= now;
            return self.seen.then_some(now);
        }
        None
    }

    /// Has the user closed it? `Err` when no page ever came.
    pub fn closed(&mut self, pages: &Pages) -> Result<bool, String> {
        #[cfg(windows)]
        if let Some(view) = &self.view {
            return Ok(view.ended());
        }
        if pages.count() > 0 {
            if !self.seen {
                self.visible();
            }
            return Ok(false);
        }
        let own = self.child.is_some();
        let exited = self.exited();
        match pages.empty_for() {
            // Closing the last window ends the browser we started, but Edge can
            // take 15 s for it, so on Windows the window itself is looked at. On
            // macOS a browser stays open without a window. A page that is
            // reloaded is away for a moment only.
            Some(t) if own && !cfg!(target_os = "macos") => {
                Ok(t > Duration::from_millis(500) && (exited || self.visible() == Some(false)))
            }
            Some(t) => Ok(t > Duration::from_secs(3)),
            // Closed before the page had loaded.
            None if self.visible() == Some(false) => {
                Ok(self.gone.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(1))
            }
            None if self.opener.as_mut().is_some_and(|o| matches!(o.try_wait(), Ok(Some(end)) if !end.success())) => {
                Err("no browser could be started to show the page -- install one, for example chromium, or use browser=\"none\", which prints the address".into())
            }
            None if own && self.opened.elapsed() > Duration::from_secs(60) => {
                Err("the browser did not show the page within 60 s".into())
            }
            None => {
                self.gone = None;
                Ok(false)
            }
        }
    }

    /// Close it: the page is asked first, so the browser can save its state.
    pub fn close(&mut self, pages: &Pages) {
        pages.send("_close", "null");
        let asked = Instant::now();
        #[cfg(windows)]
        if let Some(view) = &self.view {
            // The page closes the window itself; one that does not is not waited for.
            while !view.ended() && asked.elapsed() < Duration::from_millis(1500) {
                std::thread::sleep(Duration::from_millis(10));
            }
            view.end();
            while !view.ended() && asked.elapsed() < Duration::from_millis(3000) {
                std::thread::sleep(Duration::from_millis(10));
            }
            pages.close_all();
            return;
        }
        let limit = Duration::from_millis(if self.child.is_some() { 2000 } else { 300 });
        let mut gone = false;
        while !gone && asked.elapsed() < limit {
            gone = pages.count() == 0 && (self.exited() || self.visible() == Some(false));
            if !gone {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        pages.close_all();
        // Without a window the browser is about to end; it saves what the page
        // stored and is left to it.
        if let (false, Some(c)) = (gone, &mut self.child) {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// The file that says where the window of one program is. Programs in the
/// same folder share the folder's profile, so it is named after the script and
/// its page: `single=true` must not show another program's window.
pub fn running_file(profile: &Path, script: &Path, page: &str) -> PathBuf {
    let script = std::path::absolute(script).unwrap_or_else(|_| script.to_path_buf());
    let mut who = format!("{}|{page}", script.to_string_lossy());
    if cfg!(windows) {
        who = who.replace('\\', "/").to_lowercase();
    }
    profile.join(format!("running-{:08x}", folder_number(Path::new(&who)) as u32))
}

/// For a later start of the same program: whose window this one has.
pub fn note_running(file: &Path, browser: Option<u32>) {
    if let Some(folder) = file.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let _ = match browser {
        Some(id) => std::fs::write(file, id.to_string()),
        None => std::fs::remove_file(file),
    };
}

/// Bring the window of the program that runs already to the front. False when
/// it cannot be found, so that the caller opens one of its own.
pub fn show_running(file: &Path) -> bool {
    #[cfg(windows)]
    {
        let asked = Instant::now();
        // The other one may have been started a moment ago.
        while asked.elapsed() < Duration::from_secs(4) {
            let id = std::fs::read_to_string(file).ok().and_then(|t| t.trim().parse().ok());
            if id.is_some_and(screen::to_front) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let _ = file;
    false
}

/// The window a dialog of this program belongs to: the browser's, or, when
/// another process shows the page, the one the user is working in. 0 for a
/// hidden page, and where windows have no such number.
pub fn front_window(browser: Option<u32>) -> isize {
    #[cfg(windows)]
    return browser.map_or_else(screen::front_browser, screen::window_of);
    #[cfg(not(windows))]
    {
        let _ = browser;
        0
    }
}

#[cfg(windows)]
mod screen {
    use std::ffi::c_void;

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(each: extern "system" fn(*mut c_void, isize) -> i32, data: isize) -> i32;
        fn GetWindowThreadProcessId(window: *mut c_void, process: *mut u32) -> u32;
        fn IsWindowVisible(window: *mut c_void) -> i32;
        fn GetForegroundWindow() -> *mut c_void;
        fn GetClassNameW(window: *mut c_void, text: *mut u16, size: i32) -> i32;
        fn IsIconic(window: *mut c_void) -> i32;
        fn ShowWindow(window: *mut c_void, how: i32) -> i32;
        fn SetForegroundWindow(window: *mut c_void) -> i32;
    }

    struct Search {
        process: u32,
        browser_only: bool,
        found: isize,
    }

    extern "system" fn each(window: *mut c_void, data: isize) -> i32 {
        // SAFETY: `data` is the `Search` that `window_of` lends for the call,
        // and the two functions only read from a window handle Windows gave.
        unsafe {
            let search = &mut *(data as *mut Search);
            let mut process = 0;
            GetWindowThreadProcessId(window, &mut process);
            if process == search.process && IsWindowVisible(window) != 0 && (!search.browser_only || is_browser(window)) {
                search.found = window as isize;
            }
            i32::from(search.found == 0)
        }
    }

    /// The window the user is working in, if it is one of a browser. A dialog
    /// keeps its owner from being used, which is nothing to do to a stranger.
    pub fn front_browser() -> isize {
        // SAFETY: takes nothing and gives a handle or null.
        let window = unsafe { GetForegroundWindow() };
        if is_browser(window) { window as isize } else { 0 }
    }

    fn is_browser(window: *mut c_void) -> bool {
        let mut name = [0u16; 64];
        // SAFETY: `name` is as long as it is said to be.
        let len = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
        let name = String::from_utf16_lossy(&name[..len.max(0) as usize]);
        matches!(name.as_str(), "Chrome_WidgetWin_1" | "MozillaWindowClass" | crate::web_view::CLASS)
    }

    /// The browser window of this process, in front and not minimised.
    pub fn to_front(process: u32) -> bool {
        const RESTORE: i32 = 9;
        // A browser's window only: the process can have other visible ones,
        // and a number from an earlier day can belong to any program by now.
        let window = find(process, true) as *mut c_void;
        if window.is_null() {
            return false;
        }
        // SAFETY: a window handle Windows gave; a window that is gone is refused.
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindow(window, RESTORE);
            }
            SetForegroundWindow(window);
        }
        true
    }

    /// The front one of the process's visible windows; 0 = none.
    pub fn window_of(process: u32) -> isize {
        find(process, false)
    }

    fn find(process: u32, browser_only: bool) -> isize {
        let mut search = Search { process, browser_only, found: 0 };
        // SAFETY: `EnumWindows` calls `each` before it returns, never later.
        unsafe { EnumWindows(each, &mut search as *mut Search as isize) };
        search.found
    }
}

/// Where Qu keeps what belongs to this user and this PC.
pub fn data_folder() -> PathBuf {
    own_data_folder().unwrap_or_else(|| std::env::temp_dir().join("qu"))
}

/// The same, or `None` when the system names no folder of this user. For files
/// that will be run or shown: everybody can write into the common one for
/// temporary files.
pub fn own_data_folder() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        var("LOCALAPPDATA").map(|p| p.join("Qu"))
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|p| p.join("Library/Application Support/Qu"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|p| p.join(".local/share"))).map(|p| p.join("qu"))
    }
}

/// Where the window's own browser profile is kept: its size and position, and
/// what the page saves in `localStorage`.
pub fn profile_dir(root: &Path, slot: u32) -> PathBuf {
    let name: String = root
        .file_name()
        .map(|n| n.to_string_lossy().chars().filter(|c| c.is_alphanumeric()).take(24).collect())
        .unwrap_or_default();
    data_folder().join("windows").join(format!("{name}-{:08x}-{slot}", folder_number(root) as u32))
}

/// Does this system bring a web view of its own that Qu can use?
pub fn has_web_view() -> bool {
    #[cfg(windows)]
    return crate::web_view::available();
    #[cfg(not(windows))]
    false
}

pub fn find_browser() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut places: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for name in [
            "Microsoft/Edge/Application/msedge.exe",
            "Google/Chrome/Application/chrome.exe",
            "Chromium/Application/chrome.exe",
            "BraveSoftware/Brave-Browser/Application/brave.exe",
        ] {
            for base in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
                places.extend(var(base).map(|b| b.join(name)));
            }
        }
    } else if cfg!(target_os = "macos") {
        for app in ["Google Chrome", "Microsoft Edge", "Chromium", "Brave Browser"] {
            let inner = format!("Applications/{app}.app/Contents/MacOS/{app}");
            places.push(Path::new("/").join(&inner));
            places.extend(var("HOME").map(|h| h.join(&inner)));
        }
    } else {
        let path = std::env::var_os("PATH").unwrap_or_default();
        for name in ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "microsoft-edge-stable", "brave-browser"] {
            places.extend(std::env::split_paths(&path).map(|d| d.join(name)));
        }
    }
    places.into_iter().find(|p| p.is_file())
}

/// The program that was asked to do it; it ends with an error when there is no
/// browser.
pub(crate) fn open_default(url: &str) -> Result<Child, String> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" })
    };
    cmd.arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("could not open the default browser: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pc_without_a_browser_is_told_at_once() {
        let ends = |with: &str| {
            let (sh, c) = if cfg!(windows) { ("cmd", "/c") } else { ("sh", "-c") };
            let mut opener = Command::new(sh).args([c, &format!("exit {with}")]).spawn().unwrap();
            opener.wait().unwrap();
            Window { opener: Some(opener), ..Window::new(None) }.closed(&Pages::default())
        };
        assert!(ends("3").unwrap_err().contains("no browser could be started"));
        assert_eq!(ends("0"), Ok(false), "it is on its way");
    }

    #[test]
    fn each_program_of_a_folder_has_its_own_running_window() {
        let p = Path::new("profile");
        let one = running_file(p, Path::new("a.qu"), "");
        assert_eq!(one, running_file(p, &std::path::absolute("a.qu").unwrap(), ""), "started from elsewhere");
        assert_ne!(one, running_file(p, Path::new("b.qu"), ""));
        assert_ne!(one, running_file(p, Path::new("a.qu"), "other.html"));
    }

    #[test]
    fn the_script_comes_first_and_only_once() {
        let s = |h: &str| String::from_utf8(with_script(h.as_bytes())).unwrap();
        let tag = "<script src=\"/_qu/app.js\"></script>";
        assert_eq!(s("<html><head lang=x><title>a</title>"), format!("<html><head lang=x>{tag}<title>a</title>"));
        assert_eq!(s("<!DOCTYPE html>\n<header>x</header>"), format!("<!DOCTYPE html>{tag}\n<header>x</header>"));
        assert_eq!(s("<HTML>x"), format!("<HTML>{tag}x"));
        assert_eq!(s("hello"), format!("{tag}hello"));
        let own = "<head><script src='/_qu/app.js'></script></head>";
        assert_eq!(s(own), own);
    }

    #[test]
    #[cfg(feature = "pdf")]
    fn a_call_waits_until_the_page_can_be_told_something() {
        let page = format!(
            r#"<script>window.EventSource = class {{ constructor() {{ setTimeout(() => {{ said.push("open"); this.onopen(); }}, 400); }} addEventListener() {{}} close() {{}} }};
            window.said = []; window.fetch = async at => {{ said.push(at); return new Response("1", {{ headers: {{ "Content-Type": "application/json" }} }}); }};</script>
            <script>{}</script>"#,
            page_script("/api", true)
        );
        let ask = r#"(async () => { await Promise.all([qu.call("a", 1), qu.call("b", 2)]); await qu.call("c"); return said.join(" "); })()"#;
        match crate::web_print::ask_page(&page, ask) {
            Some(got) => assert_eq!(got, "open /api/a /api/b /api/c"),
            None => eprintln!("skipped: no browser here"),
        }
    }

    #[cfg(feature = "pdf")]
    #[test]
    fn a_page_sends_files_as_they_are_and_arrays_as_numbers() {
        let stand_in = r#"<script>
            window.EventSource = class { constructor() { setTimeout(() => this.onopen()); } addEventListener() {} close() {} }; window.sent = [];
            window.fetch = async (url, o) => { sent.push([url, typeof o.body, o.body?.size ?? o.body?.byteLength ?? o.body ?? null, o.headers ?? null]); return { ok: true, headers: new Headers(), blob: async () => 1 }; };
        </script><script>"#;
        let page = format!("{stand_in}{}</script>", page_script("/api", false));
        let script = r#"(async () => { await qu.call("up?name=a.bin", new File([new Uint8Array(5)], "a.bin")); await qu.call("up", new ArrayBuffer(3)); await qu.call("x", { y: new Float64Array([1.5, 2]), z: "ü" }); await qu.call("none"); try { await qu.call("x", { file: new File(["a"], "a.txt") }); } catch (e) { sent.push(e.message.slice(0, 40)); } return JSON.stringify(sent); })()"#;
        let Some(got) = crate::web_print::ask_page(&page, script) else { return eprintln!("skipped: no browser here") };
        let got: serde_json::Value = serde_json::from_str(&got).unwrap();
        let bytes = serde_json::json!({ "Content-Type": "application/octet-stream" });
        assert_eq!(got, serde_json::json!([
            ["/api/up?name=a.bin", "object", 5, bytes],
            ["/api/up", "object", 3, bytes],
            ["/api/x", "string", "{\"y\":[1.5,2],\"z\":\"ü\"}", { "Content-Type": "application/json" }],
            ["/api/none", "undefined", null, null],
            "qu.call: a File cannot be sent as data; "
        ]));
    }

    #[test]
    fn secrets_differ_and_folders_keep_their_number() {
        assert_eq!(secret().len(), 32);
        assert_ne!(secret(), secret());
        assert_eq!(folder_number(Path::new("a/b")), folder_number(Path::new("a/b")));
        assert_ne!(folder_number(Path::new("a/b")), folder_number(Path::new("a/c")));
    }
}
