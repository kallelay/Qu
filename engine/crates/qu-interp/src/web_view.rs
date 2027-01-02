//! The web view that is part of Windows (WebView2), v0.4.52: the window of
//! `open_app` and `Frame`, and the unseen page that `pdf.from_html` prints.
//!
//! No browser program is started and nothing is shipped: the loader is linked
//! in, and the runtime comes with Windows 11 and with Edge. Without it
//! `available` says no, and an installed browser does the work.
//!
//! WebView2 wants a thread with a message loop, and calls back on it only. A
//! window therefore has a thread of its own, and stays alive while a function
//! in Qu computes.

use std::cell::{Cell, OnceCell};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use serde_json::{json, Value as Json};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    take_pwstr, BrowserProcessExitedEventHandler, CallDevToolsProtocolMethodCompletedHandler, ContainsFullScreenElementChangedEventHandler,
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DevToolsProtocolEventReceivedEventHandler, DocumentTitleChangedEventHandler, Error, ExecuteScriptCompletedHandler,
    FaviconChangedEventHandler, GetFaviconCompletedHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler, NewWindowRequestedEventHandler, ProcessFailedEventHandler,
    WebMessageReceivedEventHandler, WindowCloseRequestedEventHandler,
};
use windows::core::{Interface, HSTRING, PCWSTR, PWSTR};
use windows::w;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, HBRUSH, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::WinRT::EventRegistrationToken;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app_window::Look;

/// The class of the window, by which another start of the program finds it.
pub const CLASS: &str = "QuWindow";
/// "Close, whatever the page says": from the program, or from the page itself.
const END: u32 = WM_APP + 1;
/// "There is a request": to the thread of an unseen page.
const ASK: u32 = WM_APP + 2;
/// The timer that looks whether a page that is to close answers at all, and
/// its time in ms.
const PATIENCE: usize = 1;
const PATIENCE_MS: u32 = 5000;

/// Is there a WebView2 runtime on this PC?
pub fn available() -> bool {
    let mut version = PWSTR::null();
    // SAFETY: writes a string that `take_pwstr` frees, or leaves the null.
    let found = unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version) };
    !take_pwstr(version).is_empty() && found.is_ok()
}

// ------------------------------------------------------------------ a window

/// A window that is open; its thread ends with it.
pub struct View {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    window: AtomicIsize,
    ended: AtomicBool,
}

#[derive(Clone)]
struct Job {
    url: String,
    /// `http://127.0.0.1:port`: what belongs to the program.
    origin: String,
    width: u32,
    height: u32,
    hidden: bool,
    profile: PathBuf,
}

impl View {
    /// Open it and load the page. An error means that there is no window.
    pub fn open(look: &Look<'_>) -> Result<View, String> {
        let shared = Arc::new(Shared::default());
        let (ready, answer) = mpsc::channel();
        let job = Job {
            url: look.url.to_string(),
            origin: origin(look.url),
            width: look.width,
            height: look.height,
            hidden: look.hidden,
            profile: look.profile.clone(),
        };
        let theirs = shared.clone();
        std::thread::Builder::new()
            .name("qu window".into())
            .spawn(move || {
                let result = with_com(|| show(&job, &theirs, &ready));
                theirs.ended.store(true, Ordering::SeqCst);
                if let Err(why) = result {
                    let _ = ready.send(Err(why));
                }
            })
            .map_err(|err| format!("could not start the thread of the window: {err}"))?;
        match answer.recv_timeout(Duration::from_secs(60)) {
            Ok(result) => result.map(|()| View { shared }),
            Err(_) => {
                View { shared }.end();
                Err("the web view did not start within 60 s".into())
            }
        }
    }

    /// Has it been closed?
    pub fn ended(&self) -> bool {
        self.shared.ended.load(Ordering::SeqCst)
    }

    /// Close it without asking the page.
    pub fn end(&self) {
        let window = HWND(self.shared.window.load(Ordering::SeqCst));
        // SAFETY: a message to a window that is gone is refused.
        unsafe { PostMessageW(window, END, WPARAM(0), LPARAM(0)) };
    }
}

/// No window stays behind without its program.
impl Drop for View {
    fn drop(&mut self) {
        if !self.ended() {
            self.end();
        }
    }
}

/// What the window procedure and the events of the page share, all on the
/// thread of the window.
struct State {
    window: Cell<HWND>,
    controller: OnceCell<ICoreWebView2Controller>,
    page: OnceCell<ICoreWebView2>,
    /// The user closes the window: the page is being left.
    leaving: Cell<bool>,
    /// The timer runs that waits for a sign of life before closing.
    waiting: Cell<bool>,
    /// The page has given one.
    answered: Rc<Cell<bool>>,
    /// The window is put where it was: it has the size it had there.
    placing: Cell<bool>,
    icon: Cell<HICON>,
    /// Style and place from before the page went to the full screen.
    before_full: Cell<Option<(isize, WINDOWPLACEMENT)>>,
    place: PathBuf,
    hidden: bool,
    /// It has been put on the screen, or has its size when it is hidden.
    shown: Cell<bool>,
}

fn with_com<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    // SAFETY: this thread is ours and uses COM for nothing else; `work` has
    // dropped its objects when COM is closed.
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED).map_err(said)?;
        // Windows made on this thread are drawn sharp on every screen. The
        // rest of the program is not touched.
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let result = work();
        CoUninitialize();
        result
    }
}

fn said(err: windows::core::Error) -> String {
    let text = err.message().to_string_lossy();
    if text.trim().is_empty() { format!("{:?}", err.code()) } else { text.trim().to_string() }
}

fn why(err: Error) -> String {
    match err {
        Error::WindowsError(err) => said(err),
        Error::CallbackError(text) => text,
        other => other.to_string(),
    }
}

/// `None` when the window was closed while it was made.
fn unless_closed<T>(result: Result<T, Error>) -> Result<Option<T>, String> {
    match result {
        Ok(v) => Ok(Some(v)),
        Err(Error::TaskCanceled) => Ok(None),
        Err(err) => Err(format!("the web view did not start: {}", why(err))),
    }
}

fn environment(folder: &Path, unseen: bool) -> Result<ICoreWebView2Environment, Error> {
    let options: ICoreWebView2EnvironmentOptions = CoreWebView2EnvironmentOptions::default().into();
    let mut arguments = crate::app_window::PROXY_BY_WINDOWS.to_string();
    if unseen {
        // A page nobody sees is slowed down otherwise.
        arguments.push_str(" --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows");
    }
    // SAFETY: an object made here; the text lives for the call.
    unsafe { options.SetAdditionalBrowserArguments(&HSTRING::from(arguments.as_str())) }?;
    let folder = HSTRING::from(folder.to_string_lossy().as_ref());
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        // SAFETY: both texts and the options live until the call has returned.
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &options, &handler).map_err(Error::WindowsError)
        }),
        Box::new(move |result, made| {
            result?;
            let _ = tx.send(made);
            Ok(())
        }),
    )?;
    rx.recv().ok().flatten().ok_or(Error::SendError)
}

/// `meanwhile` runs while the processes of the web view start, which takes
/// most of the time until the page is there.
fn controller(environment: &ICoreWebView2Environment, parent: HWND, meanwhile: impl FnOnce() + 'static) -> Result<ICoreWebView2Controller, Error> {
    let environment = environment.clone();
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        // SAFETY: `parent` is a window of this thread, or HWND_MESSAGE.
        Box::new(move |handler| unsafe {
            environment.CreateCoreWebView2Controller(parent, &handler).map_err(Error::WindowsError)?;
            meanwhile();
            Ok(())
        }),
        Box::new(move |result, made| {
            result?;
            let _ = tx.send(made);
            Ok(())
        }),
    )?;
    rx.recv().ok().flatten().ok_or(Error::SendError)
}

/// The whole life of a window.
fn show(job: &Job, shared: &Shared, ready: &mpsc::Sender<Result<(), String>>) -> Result<(), String> {
    std::fs::create_dir_all(&job.profile).map_err(|err| format!("could not create {}: {err}", job.profile.display()))?;
    let state = Rc::new(State {
        window: Cell::new(HWND(0)),
        controller: OnceCell::new(),
        page: OnceCell::new(),
        leaving: Cell::new(false),
        waiting: Cell::new(false),
        answered: Rc::new(Cell::new(false)),
        placing: Cell::new(false),
        icon: Cell::new(HICON(0)),
        before_full: Cell::new(None),
        // Another size in the program is a new window, not the old one.
        place: job.profile.join(format!("window-{}x{}.txt", job.width, job.height)),
        hidden: job.hidden,
        shown: Cell::new(false),
    });
    let window = make_window(&state)?;
    shared.window.store(window.0, Ordering::SeqCst);
    let result = fill(job, &state);
    let opened = match result {
        Ok(opened) => opened,
        // Closed while it was made: that is no reason to open another one.
        // SAFETY: our own window, on its thread; asking about one that is gone
        // is allowed.
        Err(_) if !unsafe { IsWindow(window) }.as_bool() => false,
        Err(why) => {
            // SAFETY: our own window, on its thread.
            unsafe { DestroyWindow(window) };
            return Err(why);
        }
    };
    let _ = ready.send(Ok(()));
    if opened {
        let mut msg = MSG::default();
        // SAFETY: the message loop of this thread's own windows.
        unsafe {
            while GetMessageW(&mut msg, HWND(0), 0, 0).0 > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    if state.icon.get().0 != 0 {
        // SAFETY: made by `set_icon`, and its window is gone.
        unsafe { DestroyIcon(state.icon.get()) };
    }
    Ok(())
}

fn make_window(state: &Rc<State>) -> Result<HWND, String> {
    // SAFETY: plain window calls on this thread. `state` lives in `show` until
    // the window is destroyed, so the pointer to it stays good.
    unsafe {
        let module = GetModuleHandleW(PCWSTR::null()).map_err(said)?;
        let class = HSTRING::from(CLASS);
        let own_icon = LoadIconW(module, PCWSTR(1 as *const u16)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
        // Registered once; the next window finds it.
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: module,
            hIcon: own_icon,
            hIconSm: own_icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(6), // COLOR_WINDOW + 1
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        });
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            &class,
            w!("Qu"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            module,
            std::ptr::null(),
        );
        if window.0 == 0 {
            return Err(format!("Windows made no window: {}", said(windows::core::Error::from_win32())));
        }
        state.window.set(window);
        SetWindowLongPtrW(window, GWLP_USERDATA, Rc::as_ptr(state) as isize);
        Ok(window)
    }
}

/// Put the window on the screen, where it was the last time.
fn appear(job: &Job, state: &Rc<State>) {
    let window = state.window.get();
    if window.0 == 0 || state.shown.replace(true) {
        return;
    }
    // SAFETY: our own window, on its thread.
    unsafe {
        state.placing.set(true);
        let back = !job.hidden && put_back(window, &state.place);
        state.placing.set(false);
        if !back {
            place(window, scaled(window, job.width as f64), scaled(window, job.height as f64));
        }
        if !job.hidden {
            if !back {
                ShowWindow(window, SW_SHOWNORMAL);
            }
            // The first call of a program follows the way it was started, and
            // a hidden console is no wish for a window nobody can close.
            if !IsWindowVisible(window).as_bool() {
                ShowWindow(window, SW_SHOWNORMAL);
            }
            SetForegroundWindow(window);
        }
    }
}

/// Points of the page to those of the screen.
fn scaled(window: HWND, points: f64) -> i32 {
    // SAFETY: a window of this thread.
    let dpi = unsafe { GetDpiForWindow(window) }.max(96);
    (points * f64::from(dpi) / 96.0).round() as i32
}

/// Make it `width` x `height` pixels, frame included, and keep it on its screen.
fn place(window: HWND, width: i32, height: i32) {
    // SAFETY: a window of this thread; the structures are filled in here.
    unsafe {
        let mut now = RECT::default();
        GetWindowRect(window, &mut now);
        let mut screen = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut x, mut y, mut width, mut height) = (now.left, now.top, width, height);
        if GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen).as_bool() {
            let free = screen.rcWork;
            width = width.min(free.right - free.left);
            height = height.min(free.bottom - free.top);
            x = x.min(free.right - width).max(free.left);
            y = y.min(free.bottom - height).max(free.top);
        }
        SetWindowPos(window, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Where the window was when it was closed: `left top right bottom maximised`.
fn remember(window: HWND, file: &Path) {
    let mut at = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    // SAFETY: our own window; `at` says how long it is.
    if unsafe { GetWindowPlacement(window, &mut at) }.as_bool() {
        let r = at.rcNormalPosition;
        let big = at.showCmd == SW_SHOWMAXIMIZED || (at.showCmd == SW_SHOWMINIMIZED && at.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0);
        let _ = std::fs::write(file, format!("{} {} {} {} {}", r.left, r.top, r.right, r.bottom, u8::from(big)));
    }
}

fn read_place(text: &str) -> Option<(RECT, bool)> {
    let n: Vec<i32> = text.split_whitespace().map(|t| t.parse().ok()).collect::<Option<_>>()?;
    let [left, top, right, bottom, big] = n[..] else { return None };
    let sound = |a: i32, b: i32| b.checked_sub(a).is_some_and(|d| (50..40000).contains(&d));
    (sound(left, right) && sound(top, bottom)).then_some((RECT { left, top, right, bottom }, big == 1))
}

fn put_back(window: HWND, file: &Path) -> bool {
    let Some((at, big)) = std::fs::read_to_string(file).ok().as_deref().and_then(read_place) else { return false };
    let how = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        showCmd: if big { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL },
        rcNormalPosition: at,
        ..Default::default()
    };
    // SAFETY: our own window. Windows moves it onto a screen when the one it
    // was on is gone.
    unsafe { SetWindowPlacement(window, &how) }.as_bool()
}

/// Put the web view into the window. `false`: it was closed meanwhile.
fn fill(job: &Job, state: &Rc<State>) -> Result<bool, String> {
    let window = state.window.get();
    let start = Instant::now();
    let made = loop {
        let made = environment(&job.profile, job.hidden).and_then(|e| {
            let (job, state) = (job.clone(), state.clone());
            controller(&e, window, move || appear(&job, &state))
        });
        // The last start of the program is still ending: "wrong state" when it
        // had other settings, "in use" when it was stopped from outside.
        let busy = matches!(&made, Err(Error::WindowsError(err)) if matches!(err.code().0 as u32, 0x8007_139F | 0x8007_00AA));
        if !busy || start.elapsed() > Duration::from_secs(10) {
            break made;
        }
        appear(job, state);
        std::thread::sleep(Duration::from_millis(200));
    };
    let Some(made) = unless_closed(made)? else { return Ok(false) };
    // SAFETY: COM calls on the thread that made the objects.
    unsafe {
        let page = made.CoreWebView2().map_err(said)?;
        made.SetBounds(inside(window)).map_err(said)?;
        made.SetIsVisible(true).map_err(said)?;
        if let Ok(settings) = page.Settings() {
            let _ = settings.SetIsStatusBarEnabled(false);
        }
        listen(job, state, &page).map_err(said)?;
        let _ = state.controller.set(made.clone());
        let _ = state.page.set(page.clone());
        page.Navigate(&HSTRING::from(job.url.as_str())).map_err(said)?;
        if !job.hidden {
            let _ = made.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }
    Ok(true)
}

fn inside(window: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: a window of this thread.
    unsafe { GetClientRect(window, &mut r) };
    r
}

/// A page can ask for its size with `resizeTo`, as in the window of a
/// browser; a web view knows of no window around it.
const RESIZE: &str = r#"if (window === window.top) {
  window.resizeTo = (w, h) => chrome.webview.postMessage({ _qu: "size", w: +w, h: +h });
  window.resizeBy = (w, h) => window.resizeTo(outerWidth + +w, outerHeight + +h);
}"#;

/// What the page does that the window has to follow.
///
/// # Safety
/// On the thread that made `page`.
unsafe fn listen(job: &Job, state: &Rc<State>, page: &ICoreWebView2) -> windows::core::Result<()> {
    let mut token = EventRegistrationToken::default();
    let window = state.window.get();
    let end = move || {
        // Not from inside an event: a page must not be closed there.
        PostMessageW(window, END, WPARAM(0), LPARAM(0));
    };

    page.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(RESIZE), None)?;
    let own = job.origin.clone();
    let here = state.clone();
    page.add_WebMessageReceived(
        &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let (mut from, mut text) = (PWSTR::null(), PWSTR::null());
            args.Source(&mut from)?;
            if origin(&take_pwstr(from)) != own {
                return Ok(());
            }
            args.WebMessageAsJson(&mut text)?;
            let told: Json = serde_json::from_str(&take_pwstr(text)).unwrap_or_default();
            if let ("size", Some(w), Some(h)) = (told["_qu"].as_str().unwrap_or(""), told["w"].as_f64(), told["h"].as_f64()) {
                resize_inside(&here, w, h);
            }
            Ok(())
        })),
        &mut token,
    )?;

    page.add_DocumentTitleChanged(
        &DocumentTitleChangedEventHandler::create(Box::new(move |page, _| {
            let mut title = PWSTR::null();
            if let Some(page) = page {
                page.DocumentTitle(&mut title)?;
                let title = take_pwstr(title);
                // A page without a title is called by its address.
                let title = if title.is_empty() || title.starts_with("127.0.0.1:") { "Qu" } else { &title };
                SetWindowTextW(window, &HSTRING::from(title));
            }
            Ok(())
        })),
        &mut token,
    )?;

    if let Ok(newer) = page.cast::<ICoreWebView2_15>() {
        let here = state.clone();
        newer.add_FaviconChanged(
            &FaviconChangedEventHandler::create(Box::new(move |page, _| {
                let Some(page) = page.and_then(|p| p.cast::<ICoreWebView2_15>().ok()) else { return Ok(()) };
                let here = here.clone();
                page.GetFavicon(
                    COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                    &GetFaviconCompletedHandler::create(Box::new(move |result, picture| {
                        if let (Ok(()), Some(picture)) = (result, picture) {
                            let mut bytes = Vec::new();
                            let mut part = [0u8; 4096];
                            while bytes.len() < 4 << 20 {
                                let mut n = 0;
                                let _ = picture.Read(part.as_mut_ptr().cast::<c_void>(), part.len() as u32, &mut n);
                                if n == 0 {
                                    break;
                                }
                                bytes.extend_from_slice(&part[..n as usize]);
                            }
                            set_icon(&here, &bytes);
                        }
                        Ok(())
                    })),
                )
            })),
            &mut token,
        )?;
    }

    page.add_WindowCloseRequested(
        &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
            end();
            Ok(())
        })),
        &mut token,
    )?;

    // The window was asked to close, and the page agreed to be left.
    let here = state.clone();
    page.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(move |page, _| {
            let mut at = PWSTR::null();
            if let Some(page) = page {
                page.Source(&mut at)?;
            }
            if here.leaving.get() && take_pwstr(at) == "about:blank" {
                end();
            }
            Ok(())
        })),
        &mut token,
    )?;

    // Another site opens in the user's browser: there is no way back from it
    // in a window without an address bar.
    let own = job.origin.clone();
    page.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let (mut to, mut by_user) = (PWSTR::null(), BOOL(0));
            args.Uri(&mut to)?;
            args.IsUserInitiated(&mut by_user)?;
            let to = take_pwstr(to);
            if by_user.as_bool() && foreign(&to, &own) {
                args.SetCancel(true)?;
                let _ = crate::app_window::open_default(&to);
            }
            Ok(())
        })),
        &mut token,
    )?;
    let own = job.origin.clone();
    page.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let (mut to, mut by_user) = (PWSTR::null(), BOOL(0));
            args.Uri(&mut to)?;
            args.IsUserInitiated(&mut by_user)?;
            let to = take_pwstr(to);
            if foreign(&to, &own) {
                args.SetHandled(true)?;
                if by_user.as_bool() {
                    let _ = crate::app_window::open_default(&to);
                }
            }
            Ok(())
        })),
        &mut token,
    )?;

    page.add_ProcessFailed(
        &ProcessFailedEventHandler::create(Box::new(move |page, args| {
            match failed_kind(args)? {
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => end(),
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                    if let Some(page) = page {
                        let _ = page.Reload();
                    }
                }
                _ => {}
            }
            Ok(())
        })),
        &mut token,
    )?;

    let here = state.clone();
    page.add_ContainsFullScreenElementChanged(
        &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |page, _| {
            let mut full = BOOL(0);
            if let Some(page) = page {
                page.ContainsFullScreenElement(&mut full)?;
            }
            full_screen(&here, full.as_bool());
            Ok(())
        })),
        &mut token,
    )
}

/// # Safety
/// On the thread of the page.
unsafe fn failed_kind(args: Option<ICoreWebView2ProcessFailedEventArgs>) -> windows::core::Result<COREWEBVIEW2_PROCESS_FAILED_KIND> {
    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND(-1);
    if let Some(args) = args {
        args.ProcessFailedKind(&mut kind)?;
    }
    Ok(kind)
}

/// `scheme://host:port` of an address.
fn origin(address: &str) -> String {
    let Some((scheme, rest)) = address.split_once("://") else { return String::new() };
    let host = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    format!("{scheme}://{host}").to_ascii_lowercase()
}

/// An address for the user's browser and not for this window.
fn foreign(address: &str, own: &str) -> bool {
    let lower = address.to_ascii_lowercase();
    lower.starts_with("mailto:") || ((lower.starts_with("http://") || lower.starts_with("https://")) && origin(address) != own)
}

/// Give the page `width` x `height` of its points.
fn resize_inside(state: &State, width: f64, height: f64) {
    let window = state.window.get();
    let sound = |n: f64| n.is_finite() && (1.0..20000.0).contains(&n);
    // SAFETY: a window of this thread.
    unsafe {
        if !sound(width) || !sound(height) || IsZoomed(window).as_bool() || state.before_full.get().is_some() {
            return;
        }
        let mut r = RECT { left: 0, top: 0, right: scaled(window, width), bottom: scaled(window, height) };
        AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), GetDpiForWindow(window));
        place(window, r.right - r.left, r.bottom - r.top);
    }
}

fn set_icon(state: &State, png: &[u8]) {
    if !png.starts_with(b"\x89PNG") {
        return;
    }
    let window = state.window.get();
    // SAFETY: Windows reads the picture inside the call and checks it; the old
    // icon is given back after the window has the new one.
    unsafe {
        if let Ok(icon) = CreateIconFromResourceEx(png.as_ptr(), png.len() as u32, true, 0x0003_0000, 0, 0, LR_DEFAULTCOLOR) {
            for size in [ICON_SMALL, ICON_BIG] {
                SendMessageW(window, WM_SETICON, WPARAM(size as usize), LPARAM(icon.0));
            }
            let old = state.icon.replace(icon);
            if old.0 != 0 {
                DestroyIcon(old);
            }
        }
    }
}

fn full_screen(state: &State, on: bool) {
    let window = state.window.get();
    // SAFETY: a window of this thread; the structures say how long they are.
    unsafe {
        match (on, state.before_full.get()) {
            (true, None) => {
                let mut at = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let mut screen = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                GetWindowPlacement(window, &mut at);
                if !GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen).as_bool() {
                    return;
                }
                let style = GetWindowLongPtrW(window, GWL_STYLE);
                state.before_full.set(Some((style, at)));
                SetWindowLongPtrW(window, GWL_STYLE, style & !(WS_OVERLAPPEDWINDOW.0 as isize));
                let r = screen.rcMonitor;
                SetWindowPos(window, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED);
            }
            (false, Some((style, at))) => {
                state.before_full.set(None);
                SetWindowLongPtrW(window, GWL_STYLE, style);
                SetWindowPlacement(window, &at);
                SetWindowPos(window, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
            }
            _ => {}
        }
    }
}

extern "system" fn procedure(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the number is null or the `State` that `show` keeps until after
    // the window is gone, and this is the only thread that uses it.
    unsafe {
        let state = GetWindowLongPtrW(window, GWLP_USERDATA) as *const State;
        let Some(state) = state.as_ref() else { return DefWindowProcW(window, msg, w, l) };
        match msg {
            WM_SIZE => {
                if let Some(c) = state.controller.get().filter(|_| w.0 as u32 != SIZE_MINIMIZED) {
                    let _ = c.SetBounds(inside(window));
                }
            }
            WM_MOVE => {
                if let Some(c) = state.controller.get() {
                    let _ = c.NotifyParentWindowPositionChanged();
                }
            }
            WM_SETFOCUS => {
                if let Some(c) = state.controller.get() {
                    let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
            }
            WM_DPICHANGED => {
                let r = *(l.0 as *const RECT);
                if state.placing.get() {
                    return LRESULT(0);
                }
                SetWindowPos(window, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            // The page is left first, so that it can save, or ask whether to go.
            WM_CLOSE => match state.page.get().filter(|_| !state.hidden) {
                // asked already, and still waiting for it
                Some(_) if state.waiting.get() && !state.answered.get() => {}
                Some(page) => {
                    state.leaving.set(true);
                    state.answered.set(false);
                    let answered = state.answered.clone();
                    let alive = ExecuteScriptCompletedHandler::create(Box::new(move |_, _| {
                        answered.set(true);
                        Ok(())
                    }));
                    let _ = page.ExecuteScript(w!("0"), &alive);
                    if page.Navigate(w!("about:blank")).is_err() {
                        DestroyWindow(window);
                        return LRESULT(0);
                    }
                    state.waiting.set(SetTimer(window, PATIENCE, PATIENCE_MS, None) != 0);
                }
                None => {
                    DestroyWindow(window);
                }
            },
            // A page in an endless loop can neither save nor be left.
            WM_TIMER if w.0 == PATIENCE => {
                KillTimer(window, PATIENCE);
                if !state.answered.get() {
                    let text = w!("The page does not answer. Close the window anyway?\n\nWork that is not saved will be lost.");
                    let answer = MessageBoxW(window, text, w!("Qu"), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2);
                    // It may have been left while the question was open.
                    if IsWindow(window).as_bool() {
                        if answer == IDYES {
                            DestroyWindow(window);
                        } else if let Some(page) = state.page.get().filter(|_| !state.answered.get()) {
                            state.leaving.set(false);
                            let _ = page.Stop();
                        }
                    }
                }
                state.waiting.set(false);
            }
            END => {
                DestroyWindow(window);
            }
            WM_DESTROY => {
                // one that never came to the screen has no place yet
                if !state.hidden && state.shown.get() && state.before_full.get().is_none() {
                    remember(window, &state.place);
                }
                if let Some(c) = state.controller.get() {
                    let _ = c.Close();
                }
                SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(window, msg, w, l),
        }
        LRESULT(0)
    }
}

// ------------------------------------------------------------ an unseen page

/// A page without a window that takes the commands of the debugging protocol
/// and answers as a browser's debugging connection does.
pub struct Page {
    requests: mpsc::Sender<(u64, String, String)>,
    news: mpsc::Receiver<Json>,
    thread: u32,
    worker: Option<std::thread::JoinHandle<()>>,
}

/// The events that are passed on.
const EVENTS: [&str; 4] = ["Page.loadEventFired", "Runtime.exceptionThrown", "Log.entryAdded", "Inspector.targetCrashed"];

impl Page {
    /// `folder` is its own, and free again when the page is dropped.
    pub fn open(folder: &Path) -> Result<Page, String> {
        let (requests, asked) = mpsc::channel();
        let (tell, news) = mpsc::channel();
        let (ready, answer) = mpsc::channel();
        let folder = folder.to_path_buf();
        let worker = std::thread::Builder::new()
            .name("qu page".into())
            .spawn(move || {
                if let Err(why) = with_com(|| work(&folder, &asked, &tell, &ready)) {
                    let _ = ready.send(Err(why));
                }
            })
            .map_err(|err| format!("could not start the thread of the page: {err}"))?;
        match answer.recv_timeout(Duration::from_secs(60)) {
            Ok(result) => result.map(|thread| Page { requests, news, thread, worker: Some(worker) }),
            Err(_) => Err("the web view did not start within 60 s".into()),
        }
    }

    pub fn ask(&self, id: u64, method: &str, params: &Json) -> Result<(), String> {
        self.requests.send((id, method.to_string(), params.to_string())).map_err(|_| "the web view ended".to_string())?;
        // SAFETY: a message to a thread that is gone is refused.
        unsafe { PostThreadMessageW(self.thread, ASK, WPARAM(0), LPARAM(0)) };
        Ok(())
    }

    /// The next answer or event; `None` when there is none within `time`.
    pub fn next(&self, time: Duration) -> Result<Option<Json>, String> {
        match self.news.recv_timeout(time) {
            Ok(m) => Ok(Some(m)),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err("the web view ended before the page was printed".into()),
        }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        // SAFETY: as above.
        unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn work(
    folder: &Path,
    asked: &mpsc::Receiver<(u64, String, String)>,
    tell: &mpsc::Sender<Json>,
    ready: &mpsc::Sender<Result<u32, String>>,
) -> Result<(), String> {
    let failed = |err: Error| format!("the web view did not start: {}", why(err));
    let environment = environment(folder, true).map_err(failed)?;
    let controller = controller(&environment, HWND_MESSAGE, || ()).map_err(failed)?;
    // SAFETY: COM calls and a message loop on the thread that made the objects.
    unsafe {
        controller.SetBounds(RECT { left: 0, top: 0, right: 1280, bottom: 800 }).map_err(said)?;
        controller.SetIsVisible(true).map_err(said)?;
        let page = controller.CoreWebView2().map_err(said)?;
        let mut token = EventRegistrationToken::default();
        let mut kept = Vec::new();
        for name in EVENTS {
            let event = page.GetDevToolsProtocolEventReceiver(&HSTRING::from(name)).map_err(said)?;
            let tell = tell.clone();
            event
                .add_DevToolsProtocolEventReceived(
                    &DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                        let mut text = PWSTR::null();
                        if let Some(args) = args {
                            args.ParameterObjectAsJson(&mut text)?;
                        }
                        let params: Json = serde_json::from_str(&take_pwstr(text)).unwrap_or_default();
                        let _ = tell.send(json!({ "method": name, "params": params }));
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(said)?;
            kept.push(event);
        }
        let crashed = tell.clone();
        page.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                // Its helpers (graphics, network) are started again by itself.
                if let COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED = failed_kind(args)? {
                    let _ = crashed.send(json!({ "method": "Inspector.targetCrashed", "params": {} }));
                }
                Ok(())
            })),
            &mut token,
        )
        .map_err(said)?;
        // Its files are free when the browser process has ended.
        let gone = Rc::new(Cell::new(true));
        if let Ok(newer) = environment.cast::<ICoreWebView2Environment5>() {
            gone.set(false);
            let gone = gone.clone();
            let handler = BrowserProcessExitedEventHandler::create(Box::new(move |_, _| {
                gone.set(true);
                Ok(())
            }));
            newer.add_BrowserProcessExited(&handler, &mut token).map_err(said)?;
        }

        let _ = ready.send(Ok(GetCurrentThreadId()));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND(0), 0, 0).0 > 0 {
            if msg.message == ASK && msg.hwnd.0 == 0 {
                while let Ok((id, method, params)) = asked.try_recv() {
                    call(&page, id, &method, &params, tell);
                }
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        drop(kept);
        let _ = controller.Close();
        drop((page, controller));
        let start = Instant::now();
        while !gone.get() && start.elapsed() < Duration::from_secs(3) {
            while PeekMessageW(&mut msg, HWND(0), 0, 0, PM_REMOVE).as_bool() {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    Ok(())
}

/// # Safety
/// On the thread that made `page`.
unsafe fn call(page: &ICoreWebView2, id: u64, method: &str, params: &str, tell: &mpsc::Sender<Json>) {
    let answer = tell.clone();
    let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, text| {
        let value: Json = serde_json::from_str(&text).unwrap_or_default();
        let _ = answer.send(match result {
            Ok(()) => json!({ "id": id, "result": value }),
            Err(err) => {
                let message = value["message"].as_str().map_or_else(|| said(err), str::to_string);
                json!({ "id": id, "error": { "message": message } })
            }
        });
        Ok(())
    }));
    if let Err(err) = page.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params), &done) {
        let _ = tell.send(json!({ "id": id, "error": { "message": said(err) } }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_other_sites_go_to_the_browser() {
        let own = origin("http://127.0.0.1:20001/index.html?_qu_key=1");
        assert_eq!(own, "http://127.0.0.1:20001");
        for inside in ["http://127.0.0.1:20001/b.html", "about:blank", "blob:http://127.0.0.1:20001/1", "data:text/html,a", "http://127.0.0.1:20001"] {
            assert!(!foreign(inside, &own), "{inside}");
        }
        for outside in ["https://example.org/", "http://127.0.0.1:20002/", "http://127.0.0.1:20001.example.org/", "mailto:a@example.org", "HTTPS://EXAMPLE.ORG"] {
            assert!(foreign(outside, &own), "{outside}");
        }
    }

    #[test]
    fn a_damaged_place_is_not_used() {
        assert!(read_place("10 20 810 620 0").is_some_and(|(r, big)| r.right == 810 && !big));
        assert!(read_place("-8 -8 1928 1040 1").is_some_and(|(_, big)| big));
        for bad in ["", "1 2 3", "0 0 0 0 0", "0 0 800 -5 0", "a b c d e", "0 0 99999 600 0", "-2147483648 0 2147483647 600 0"] {
            assert!(read_place(bad).is_none(), "{bad}");
        }
    }
}
