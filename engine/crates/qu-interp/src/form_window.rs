//! A form made with `Frame(...)` in a window of its own (v0.4.52).
//!
//! A script describes the form and shows it; when the script has reached its
//! end, `qu file.qu` opens a window for every frame that is shown and calls
//! the functions given to `on(...)` until the last one is closed. The window
//! is the one of `open_app`; the page in it is part of Qu, and plots are
//! drawn by Qu's own figures. Qu Studio draws the same forms itself and never
//! comes here (`qu gui`, see `gui.rs`).

use std::collections::HashMap;
use std::hash::{Hash as _, Hasher as _};
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value as Json};

use crate::app_window::{self, Browser, Look, Pages, Window};
use crate::gui::Node;
use crate::serve_ops::{self, Desk, Guard, Line, Live, Reply, Request};
use crate::{e, plotting, EvalError, Interp, R};

const WHO: &str = "Frame";
const PAGE: &str = include_str!("form_window/page.html");

/// One frame on the screen.
struct Shown {
    frame: String,
    window: Window,
    pages: Arc<Pages>,
    slot: u32,
    /// `Gui::rev` and the number of pages when it was last told the news.
    told: (u64, u64),
}

/// Show the frames until all are closed. Nothing happens without one.
pub fn show(interp: &mut Interp) -> R<()> {
    if interp.gui.frames().is_empty() {
        return Ok(());
    }
    if interp.sandboxed {
        return e("sandbox: a form opens a window, which is disabled in sandboxed execution");
    }
    let root = interp.script_folder().map(Path::to_path_buf).or_else(|| std::env::current_dir().ok()).unwrap_or_default();
    let (listener, first_slot) = serve_ops::stable_listener(WHO, &root)?;
    let port = listener.local_addr().map_err(|err| EvalError { msg: format!("{WHO}: {err}") })?.port();
    let guard = Guard { port, key: app_window::secret() };
    let mut timers = interp.serve_timers(WHO)?;
    let desk = Desk::open(listener, serve_ops::MAX_BODY, WHO, None)?;
    interp.server = Some(Live { stop: false, pages: Arc::default(), browser: None, figures: interp.figure_history.len() });
    let mut shown: Vec<Shown> = Vec::new();
    interp.gui.watch(true);
    let result = loop {
        match tick(interp, &guard, &root, first_slot, &mut shown) {
            Ok(true) => {}
            Ok(false) => break Ok(()),
            Err(err) => break Err(err),
        }
        // whose window a dialog opened by a timer belongs to
        if let (Some(live), Some(s)) = (&mut interp.server, shown.first_mut()) {
            live.browser = s.window.process();
            live.pages = s.pages.clone();
        }
        let wait = match interp.serve_due_timers(&mut timers) {
            Ok(next) => next.min(Duration::from_millis(50)),
            Err(err) => break Err(err),
        };
        // what a timer changed is on the screen before the next wait
        tell(interp, &mut shown);
        interp.drain_out(true);
        match desk.requests.recv_timeout(wait) {
            Ok((req, line)) => {
                answer(interp, req, line, &guard, &mut shown);
                interp.drain_out(true);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break e(format!("{WHO}: the listener stopped unexpectedly")),
        }
        if let Some(code) = interp.exit_code {
            break e(format!("exit({code})"));
        }
    };
    interp.server = None;
    interp.gui.watch(false);
    for s in &mut shown {
        s.window.close(&s.pages);
    }
    desk.close(interp);
    interp.drain_out(true);
    result
}

/// Windows follow the frames, and frames follow the windows. `false`: done.
fn tick(interp: &mut Interp, guard: &Guard, root: &Path, first_slot: u32, shown: &mut Vec<Shown>) -> R<bool> {
    if interp.interrupt.as_ref().is_some_and(|f| f.load(std::sync::atomic::Ordering::Relaxed)) {
        return e("interrupted");
    }
    if interp.server.as_ref().is_some_and(|l| l.stop) {
        return Ok(false);
    }
    for i in (0..shown.len()).rev() {
        let s = &mut shown[i];
        if !interp.gui.frames().contains(&s.frame) {
            s.window.close(&s.pages);
            shown.remove(i);
            continue;
        }
        if s.window.closed(&s.pages).map_err(|m| EvalError { msg: format!("{WHO}: {m}") })? {
            let frame = shown.remove(i).frame;
            if interp.gui.has_handler(&frame, "close") {
                if let Err(err) = event(interp, &frame, "close", Json::Null) {
                    report(interp, &err.msg);
                }
            }
            interp.gui.hide(&frame);
        }
    }
    for frame in interp.gui.frames() {
        if shown.iter().any(|s| s.frame == frame) {
            continue;
        }
        let slot = (0..).find(|n| shown.iter().all(|s| s.slot != *n)).unwrap_or(0);
        let (window, note) = open(interp, guard, root, first_slot * 64 + slot, &frame)?;
        if let Some(note) = note {
            interp.out.push_str(&format!("{WHO}: {note}\n"));
        }
        shown.push(Shown { frame, window, pages: Arc::default(), slot, told: (0, 0) });
    }
    Ok(!shown.is_empty())
}

fn open(interp: &Interp, guard: &Guard, root: &Path, slot: u32, frame: &str) -> R<(Window, Option<String>)> {
    let node = interp.gui.node(frame);
    let prop = |key: &str| node.and_then(|n| n.props.get(key));
    let size = |key: &str, default: u32| prop(key).and_then(Json::as_f64).map_or(default, |n| n as u32);
    let browser = match prop("browser").and_then(Json::as_str) {
        None => Browser::Auto,
        Some(name) => serve_ops::browser_named(WHO, name)?,
    };
    let url = format!("http://127.0.0.1:{}/?frame={frame}&_qu_key={}", guard.port, guard.key);
    if matches!(browser, Browser::None) {
        eprintln!("{WHO}: {url}");
    }
    let look = Look {
        url: &url,
        width: size("width", 900),
        height: size("height", 640),
        hidden: false,
        profile: app_window::profile_dir(&root.join("form"), slot),
    };
    Window::open(&browser, &look).map_err(|m| EvalError { msg: format!("{WHO}: {m}") })
}

/// Send every window what has changed in its frame.
fn tell(interp: &mut Interp, shown: &mut [Shown]) {
    tell_each(interp, shown);
    // A page that comes back is told everything, so only open ones count.
    let heard = shown.iter().filter(|s| s.pages.count() > 0).map(|s| s.told.0).min();
    interp.gui.forget_gone(heard.unwrap_or(u64::MAX));
}

fn tell_each(interp: &Interp, shown: &mut [Shown]) {
    for s in shown {
        let now = (interp.gui.rev(), s.pages.joined());
        if now == s.told || s.pages.count() == 0 {
            continue;
        }
        // a page that has just come knows nothing yet
        let since = if now.1 == s.told.1 { s.told.0 } else { 0 };
        s.told = now;
        let tree = interp.gui.tree(&s.frame);
        let mut nodes = HashMap::new();
        let mut order: Vec<&str> = Vec::new();
        for n in tree.iter().filter(|n| n.rev > since) {
            let mut props = n.shown_props();
            if n.kind == "plot" {
                let (figure, width, height) = figure_of(n);
                props.remove("x");
                props.remove("y");
                props.insert("svg".into(), json!(plotting::render_svg(&figure, width, height, false)));
            }
            if n.kind == "canvas-image" {
                // The page asks again when the file is another one, or a new one.
                let src = props.get("src").and_then(Json::as_str).unwrap_or_default().to_string();
                let mut version = std::hash::DefaultHasher::new();
                src.hash(&mut version);
                std::fs::metadata(&src).map(|m| (m.modified().ok(), m.len())).ok().hash(&mut version);
                let address = if src.is_empty() { String::new() } else { format!("/_qu/picture?of={}&v={:x}", n.id, version.finish()) };
                props.insert("src".into(), json!(address));
                props.insert("file".into(), json!(src));
            }
            let parent = if n.id == s.frame { None } else { n.parent.as_deref() };
            let wants = if matches!(n.kind.as_str(), "canvas" | "plot") { interp.gui.wanted(&n.id) } else { Vec::new() };
            nodes.insert(n.id.as_str(), json!({ "kind": n.kind, "parent": parent, "props": props, "wants": wants }));
            order.push(n.id.as_str());
        }
        let gone: Vec<&str> = if since == 0 { Vec::new() } else { interp.gui.gone_since(since).collect() };
        if nodes.is_empty() && gone.is_empty() {
            continue;
        }
        let fit = tree.first().is_some_and(|f| !f.props.contains_key("width") && !f.props.contains_key("height"));
        s.pages.send("_form", &json!({ "all": since == 0, "gone": gone, "order": order, "nodes": nodes, "fit": fit }).to_string());
    }
}

/// What data a place on a plot means: the panel, x and y. A heatmap or an
/// image has no axes: there it is the column and the row. `None` outside, and
/// on an axis with a gap, where there is no straight answer.
pub(crate) fn plot_position(node: &Node, x: f64, y: f64) -> Option<(usize, f64, f64)> {
    let (figure, width, height) = figure_of(node);
    let (ops, geometry) = plotting::build_draw_ops_with_geometry(&figure, width, height);
    let Some(g) = geometry.iter().find(|g| x >= g.left && x <= g.right && y >= g.top && y <= g.bottom) else {
        return plotting::cell_at(&figure, width, height, &ops, x, y).map(|(panel, column, row)| (panel, column as f64, row as f64));
    };
    if g.x_break.is_some() || g.y_break.is_some() {
        return None;
    }
    let real = |v: f64, log: bool| if log { 10f64.powf(v) } else { v };
    let px = g.xmin + (x - g.left) / (g.right - g.left) * (g.xmax - g.xmin);
    let py = g.ymin + (g.bottom - y) / (g.bottom - g.top) * (g.ymax - g.ymin);
    Some((g.panel, real(px, g.log_x), real(py, g.log_y)))
}

/// The `plot` widget as a figure of Qu, and its size.
fn figure_of(node: &Node) -> (std::borrow::Cow<'_, plotting::Figure>, f64, f64) {
    if let Some(f) = &node.figure {
        return (std::borrow::Cow::Borrowed(f), f.width, f.height);
    }
    let props = &node.props;
    // null is a gap
    let numbers = |key: &str| -> Vec<f64> {
        props.get(key).and_then(Json::as_array).map(|a| a.iter().map(|n| n.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default()
    };
    let text = |key: &str| props.get(key).and_then(Json::as_str).unwrap_or_default().to_string();
    let mut figure = plotting::Figure::default();
    let panel = &mut figure.panels[0];
    panel.title = Some(text("title")).filter(|t| !t.is_empty());
    panel.xlabel = Some(text("xlabel")).filter(|t| !t.is_empty());
    panel.ylabel = Some(text("ylabel")).filter(|t| !t.is_empty());
    panel.axis_equal = props.get("equal_aspect") == Some(&json!(true));
    panel.series.push(plotting::Series { x: numbers("x"), y: numbers("y"), marker: "line".into(), ..Default::default() });
    (std::borrow::Cow::Owned(figure), 820.0, 430.0)
}

fn answer(interp: &mut Interp, req: Request, line: Line, guard: &Guard, shown: &mut [Shown]) {
    let Some((req, mut line)) = serve_ops::admit(req, line, Some(guard), true) else { return };
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/_qu/events") => {
            let frame = req.query.iter().find(|(k, _)| k == "frame").map(|(_, v)| v.as_str());
            if let Some(s) = shown.iter().find(|s| Some(s.frame.as_str()) == frame) {
                line.take().map(|stream| s.pages.add(stream));
            }
        }
        ("GET", "/_qu/picture") => {
            let id = req.query.iter().find(|(k, _)| k == "of").map(|(_, v)| v.as_str()).unwrap_or_default();
            let src = interp.gui.node(id).filter(|n| n.kind == "canvas-image").and_then(|n| n.props.get("src")).and_then(Json::as_str);
            match src {
                Some(path) => serve_ops::picture_reply(path).send(&mut line),
                None => Reply::error(404, "not found").send(&mut line),
            }
        }
        ("GET", "/") => Reply::html(PAGE).send(&mut line),
        ("POST", "/_qu/form") => {
            let reply = message(interp, &req.body, shown);
            // The window shows what came of it before it hears that it is done.
            tell(interp, shown);
            reply.send(&mut line);
        }
        _ => Reply::error(404, "not found").send(&mut line),
    }
}

/// `{"target": "gui-3", "event": "click", "value": null}` from a window.
fn message(interp: &mut Interp, body: &[u8], shown: &mut [Shown]) -> Reply {
    let Ok(m) = serde_json::from_slice::<Json>(body) else { return Reply::error(400, "not JSON") };
    let (Some(target), Some(kind)) = (m["target"].as_str(), m["event"].as_str()) else {
        return Reply::error(400, "target and event are needed");
    };
    let value = m["value"].clone();
    // Pressed twice, and the first time switched it off or took it away: that
    // is nobody's mistake.
    if !interp.gui.reachable(target) {
        return Reply::json(200, json!({ "kept": false }).to_string());
    }
    let frame = interp.gui.frame_of(target).map(str::to_string);
    if let (Some(live), Some(s)) = (&mut interp.server, shown.iter_mut().find(|s| Some(&s.frame) == frame.as_ref())) {
        live.browser = s.window.process();
        live.pages = s.pages.clone();
    }
    match event(interp, target, kind, value.clone()) {
        _ if interp.exit_code.is_some() => Reply::json(200, "{}".into()),
        Ok(()) => Reply::json(200, "{}".into()),
        Err(err) => {
            report(interp, &err.msg);
            // Refused as a value, or did only the function fail?
            let kept = kind != "change" || interp.gui.node(target).and_then(|n| n.props.get("value")) == Some(&value);
            Reply::json(500, json!({ "error": err.msg, "kept": kept }).to_string())
        }
    }
}

fn event(interp: &mut Interp, target: &str, kind: &str, value: Json) -> R<()> {
    let begun = !interp.figure.is_pristine();
    let run = std::panic::AssertUnwindSafe(|| interp.gui_event(target, kind, value));
    let result = std::panic::catch_unwind(run).unwrap_or_else(|_| e("the function panicked"));
    if result.is_err() && !begun && !interp.figure.is_pristine() {
        // It stopped between plot(...) and draw(). The next one would show
        // these curves as well.
        interp.figure.start_next();
    }
    result
}

/// An error in a function does not end the program; it is said in both places.
fn report(interp: &mut Interp, msg: &str) {
    interp.drain_out(true);
    if interp.exit_code.is_none() {
        eprintln!("qu: {msg}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page of a form in a browser that shows no window, told what `news`
    /// says, with a program that answers `{}`; `None` without a browser.
    #[cfg(feature = "pdf")]
    fn in_page(script: &str) -> Option<Json> {
        let stand_in = r#"<script>
            window.sent = []; window.answer = {}; window.delay = 0;
            window.EventSource = class { addEventListener() {} close() {} };
            window.fetch = async (_, o) => { sent.push(JSON.parse(o.body)); const a = answer; await new Promise(r => setTimeout(r, delay)); return { ok: true, status: 200, json: async () => a }; };
            window.wait = ms => new Promise(r => setTimeout(r, ms));
            window.tellPage = (nodes, more) => update({ all: false, gone: [], order: Object.keys(nodes), nodes, fit: false, ...more });
            window.node = (kind, parent, props = {}, wants = []) => ({ kind, parent, props, wants });
        </script>"#;
        let page = PAGE.replace("<body>", &format!("<body>{stand_in}"));
        let got = crate::web_print::ask_page(&page, &format!("(async () => {{ {script} }})().then(JSON.stringify)"));
        if got.is_none() {
            eprintln!("skipped: no browser here");
        }
        got.map(|text| serde_json::from_str(&text).unwrap())
    }

    #[test]
    #[cfg(feature = "pdf")]
    fn the_page_draws_shapes_as_they_are_told() {
        let Some(got) = in_page(r##"
            tellPage({ "gui-0": node("frame", null, { title: "T" }), "gui-1": node("canvas", "gui-0", { width: 400, height: 300 }, ["down", "wheel"]),
                "gui-2": node("canvas-text", "gui-1", { text: "a\n\nc", size: 20, x: 10, y: 10 }),
                "gui-3": node("canvas-rect", "gui-1", { width: 9, height: 9 }), "gui-4": node("canvas-rect", "gui-1", { z: 2 }), "gui-5": node("canvas-rect", "gui-1", { z: -1 }),
                "gui-6": node("canvas-rect", "gui-1"), "gui-7": node("canvas-rect", "gui-1", { z: 2 }) });
            const canvas = document.querySelector(".canvas"), order = () => [...canvas.children].map(e => e.dataset.id.slice(4)).join();
            const text = canvas.querySelector("text"), out = {};
            out.lines = Math.round(text.getExtentOfChar(1).y - text.getExtentOfChar(0).y);
            out.first = order();
            tellPage({ "gui-7": node("canvas-rect", "gui-1", { z: 1 }), "gui-2": node("canvas-text", "gui-1", { text: "a", z: 3 }) });
            out.then = order();
            const picture = angle => tellPage({ "gui-8": node("canvas-image", "gui-1", { src: "data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'/>".replaceAll("<", "%3C").replaceAll(">", "%3E"), file: "a.svg", x: 100, y: 100, angle }) });
            const place = () => { const b = canvas.querySelector("image").getBoundingClientRect(), c = canvas.getBoundingClientRect(); return [b.x + b.width / 2 - c.x - 1, b.y + b.height / 2 - c.y - 1, b.width, b.height].map(Math.round); };
            canvas.style.display = "none"; picture(90); await wait(500); canvas.style.display = "";
            out.turned = place();
            picture(0); await wait(300);
            out.back = place();
            tellPage({ "gui-9": node("canvas-image", "gui-1", { src: "nothing.png", file: "nothing.png" }) }); await wait(500);
            out.said = said.textContent;
            for (const init of [{ deltaY: -80, wheelDeltaY: 120 }, { deltaX: 100, wheelDeltaX: -120, shiftKey: true }]) { canvas.dispatchEvent(new WheelEvent("wheel", { ...init, bubbles: true, cancelable: true })); await wait(50); }
            out.wheel = sent.map(s => s.value.delta);
            return out;"##)
        else { return };
        assert_eq!(got["lines"], 50, "an empty line takes its place: {got}");
        assert_eq!(got["first"], "5,2,3,6,4,7", "by z, then by age");
        assert_eq!(got["then"], "5,3,6,7,4,2");
        assert_eq!((&got["turned"], &got["back"]), (&json!([120, 110, 20, 40]), &json!([120, 110, 40, 20])), "a picture without a size turns around its middle, also while it cannot be seen, and back");
        assert_eq!(got["said"], "The picture nothing.png cannot be shown.");
        assert_eq!(got["wheel"], json!([1, -1]), "one notch is 1, with any zoom and with Shift");
    }

    #[test]
    #[cfg(feature = "pdf")]
    fn the_page_keeps_the_order_of_what_the_user_does() {
        let Some(got) = in_page(r##"
            tellPage({ "gui-0": node("frame", null, { title: "T" }), "gui-1": node("text", "gui-0"), "gui-2": node("button", "gui-0", { text: "Save" }),
                "gui-3": node("select", "gui-0", { options: ["a", "b"], value: "a" }), "gui-4": node("panel", "gui-0", { layout: "row" }),
                "gui-5": node("canvas", "gui-4", { width: 400, height: 50 }), "gui-6": node("canvas", "gui-4", { width: 300, height: 50 }) });
            const field = document.querySelector("input"), out = {};
            const type = text => { field.value = text; field.dispatchEvent(new Event("input")); };
            delay = 100;
            type("1"); type("12"); type("123"); document.querySelector("button").click(); type("1234");
            await wait(800);
            out.sent = sent.map(s => s.event === "click" ? "click" : s.value);
            answer = { kept: false };
            const list = document.querySelector("select"); list.value = "b"; list.dispatchEvent(new Event("change")); await wait(300);
            out.list = list.value;
            out.wide = wide(document.getElementById("form").firstElementChild);
            const cut = `<svg><clipPath id="qu-clip-1"><rect width="9" height="9"/></clipPath><g clip-path="url(#qu-clip-1)"></g></svg>`;
            tellPage({ "gui-7": node("plot", "gui-0", { svg: cut, visible: false }), "gui-8": node("plot", "gui-0", { svg: cut }) });
            out.cuts = [...document.querySelectorAll("clipPath, .plot g")].map(e => e.id || e.getAttribute("clip-path"));
            return out;"##)
        else { return };
        assert_eq!(got["sent"], json!(["1", "123", "click", "1234"]), "what is typed after the click stays behind it");
        assert_eq!(got["list"], "a", "a choice that was not taken goes back");
        assert_eq!(got["wide"], 402 + 302 + 14 + 30, "canvases in a row lie side by side");
        assert_eq!(got["cuts"], json!(["gui-7-clip-1", "url(#gui-7-clip-1)", "gui-8-clip-1", "url(#gui-8-clip-1)"]), "a hidden plot does not take the cut from another one");
    }

    #[test]
    fn a_heatmap_and_an_image_say_which_cell_was_clicked() {
        let mut it = Interp::new();
        it.run("t = Frame(\"T\")\np = t.add(\"plot\")\nsubplot(1, 2, 1)\nheatmap([1, 2, 3; 4, 5, 6])\nsubplot(1, 2, 2)\nimshow(image_from_matrix(ones(10, 20)))\np.draw()").unwrap();
        let node = it.gui.node("gui-1").unwrap();
        let figure = node.figure.as_ref().unwrap();
        let (ops, _) = plotting::build_draw_ops_with_geometry(figure, figure.width, figure.height);
        let mut cells = 0;
        for op in &ops {
            match op {
                plotting::DrawOp::TitledRect { x, y, w, h, .. } => {
                    assert_eq!(plot_position(node, x + w / 2.0, y + h / 2.0), Some((0, (cells % 3) as f64, (cells / 3) as f64)));
                    cells += 1;
                }
                plotting::DrawOp::Image { x, y, w, h, .. } => {
                    assert_eq!(plot_position(node, x + w * 0.99, y + h * 0.99), Some((1, 19.0, 9.0)));
                    assert_eq!(plot_position(node, x - 1.0, *y), None);
                }
                _ => {}
            }
        }
        assert_eq!(cells, 6);
    }
}
