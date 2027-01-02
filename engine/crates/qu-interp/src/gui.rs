//! Retained GUI state owned by one interpreter. Hosts dispatch events serially;
//! callbacks never re-run the initialization script or run on a UI thread.
use super::*;
use serde_json::{json, Value as Json};

#[derive(Default)]
pub struct Gui {
    nodes: Vec<Node>,
    next_id: u64,
    /// Counts the changes, so a window can ask what is new.
    rev: u64,
    /// What was taken out, and when; noted while a window is open, until
    /// every window has heard of it.
    gone: Vec<(u64, String)>,
    watched: bool,
}
/// More than these are a mistake in a loop. Shapes of a canvas are light.
const MOST_WIDGETS: usize = 2048;
const MOST_SHAPES: usize = 20_000;
pub(crate) struct Node {
    pub(crate) id: String,
    pub(crate) parent: Option<String>,
    pub(crate) kind: String,
    pub(crate) props: serde_json::Map<String, Json>,
    handlers: HashMap<String, Handler>,
    /// `Gui::rev` at its last change.
    pub(crate) rev: u64,
    /// A plot that shows a whole figure of Qu, given by `p.draw()`.
    pub(crate) figure: Option<Box<Figure>>,
}
impl Node {
    fn is_shape(&self) -> bool { self.kind.starts_with("canvas-") }
    /// What a window shows. A list without a value stands at its first entry,
    /// for the program (`gui_get`) as on the screen.
    pub(crate) fn shown_props(&self) -> serde_json::Map<String, Json> {
        let mut props = self.props.clone();
        if let Some(first) = self.first_option() { props.insert("value".into(), first); }
        props
    }
    fn first_option(&self) -> Option<Json> {
        if self.kind != "select" || self.props.contains_key("value") { return None; }
        self.props.get("options")?.as_array()?.first().cloned()
    }
}
/// What `on("click", ...)` was given: the name of a function, or a function.
#[derive(Clone)]
enum Handler {
    Name(String),
    Function(Arc<FuncValue>),
}
impl Gui {
    pub(crate) fn rev(&self) -> u64 { self.rev }
    /// The nodes stand in the order they were made in, so their number finds them.
    fn find(&self, id: &str) -> Option<usize> {
        let number = |id: &str| id.strip_prefix("gui-").and_then(|n| n.parse::<u64>().ok());
        let want = number(id)?;
        self.nodes.binary_search_by_key(&want, |n| number(&n.id).unwrap_or(0)).ok()
    }
    pub(crate) fn node(&self, id: &str) -> Option<&Node> { self.find(id).map(|i| &self.nodes[i]) }
    pub(crate) fn watch(&mut self, on: bool) { self.watched = on; self.gone.clear(); }
    /// Every window knows what was taken out up to then.
    pub(crate) fn forget_gone(&mut self, rev: u64) { self.gone.retain(|(at, _)| *at > rev); }
    /// What was taken out since then.
    pub(crate) fn gone_since(&self, rev: u64) -> impl Iterator<Item = &str> {
        self.gone.iter().filter(move |(at, _)| *at > rev).map(|(_, id)| id.as_str())
    }
    /// The events that somebody listens to: a canvas is asked for its shapes too.
    pub(crate) fn wanted(&self, id: &str) -> Vec<&str> {
        let mine = |n: &&Node| n.id == id || (n.is_shape() && n.parent.as_deref() == Some(id));
        let mut all: Vec<&str> = self.nodes.iter().filter(mine).flat_map(|n| n.handlers.keys().map(String::as_str)).collect();
        all.sort_unstable();
        all.dedup();
        all
    }
    /// Take out everything below a node, and with `itself` the node too.
    fn take_out(&mut self, id: &str, itself: bool) {
        // nothing lies in a shape: no need to look at all the others
        if let Some(i) = self.find(id).filter(|i| itself && self.nodes[*i].is_shape()) {
            self.rev += 1;
            let node = self.nodes.remove(i);
            if self.watched { self.gone.push((self.rev, node.id)); }
            return;
        }
        let mut out: std::collections::HashSet<String> = std::iter::once(id.to_string()).collect();
        for n in &self.nodes {
            if n.parent.as_ref().is_some_and(|p| out.contains(p)) { out.insert(n.id.clone()); }
        }
        if !itself { out.remove(id); }
        if out.is_empty() { return; }
        self.rev += 1;
        self.nodes.retain(|n| !out.contains(&n.id));
        let rev = self.rev;
        if self.watched { self.gone.extend(out.into_iter().map(|id| (rev, id))); }
    }
    fn touch(&mut self, index: usize) { self.rev += 1; self.nodes[index].rev = self.rev; }
    /// The frames that are shown.
    pub(crate) fn frames(&self) -> Vec<String> {
        self.nodes.iter().filter(|n| n.kind == "frame" && n.props.get("visible") == Some(&json!(true))).map(|n| n.id.clone()).collect()
    }
    /// The frame a widget lies in.
    pub(crate) fn frame_of(&self, id: &str) -> Option<&str> {
        let mut node = self.node(id)?;
        while let Some(parent) = &node.parent { node = self.node(parent)?; }
        Some(&node.id)
    }
    /// A frame and everything in it; a container comes before its content.
    pub(crate) fn tree(&self, frame: &str) -> Vec<&Node> {
        let mut out: Vec<&Node> = Vec::new();
        let mut inside = std::collections::HashSet::new();
        for n in &self.nodes {
            if n.id == frame || n.parent.as_deref().is_some_and(|p| inside.contains(p)) {
                inside.insert(n.id.as_str());
                out.push(n);
            }
        }
        out
    }
    pub(crate) fn hide(&mut self, id: &str) {
        if let Some(i) = self.find(id) {
            self.nodes[i].props.insert("visible".into(), json!(false));
            self.touch(i);
        }
    }
    /// Can the user reach it? Not when it or what it lies in is hidden, off
    /// or taken out.
    pub(crate) fn reachable(&self, id: &str) -> bool {
        let mut at = self.find(id);
        if at.is_none() { return false; }
        while let Some(i) = at {
            let node = &self.nodes[i];
            if node.props.get("disabled") == Some(&json!(true)) || node.props.get("visible") == Some(&json!(false)) { return false; }
            at = node.parent.as_ref().and_then(|p| self.find(p));
        }
        true
    }
    pub(crate) fn has_handler(&self, id: &str, event: &str) -> bool {
        self.node(id).is_some_and(|n| n.handlers.contains_key(event))
    }
}
/// What a property is when it was not given; `None` = there is no such one.
fn default_of(kind: &str, key: &str) -> Option<Json> {
    Some(match (kind, key) {
        (_, "visible") => json!(true),
        (_, "disabled") => json!(false),
        ("slider" | "number", "min") => json!(0.0),
        ("slider" | "number", "max") => json!(100.0),
        ("checkbox", "value") => json!(false),
        ("text" | "select", "value") => json!(""),
        ("select", "options") => json!([]),
        ("plot", "x" | "y") => json!([]),
        ("plot", "xlabel" | "ylabel" | "title") | ("panel", "title") => json!(""),
        ("label" | "button" | "slider" | "number" | "checkbox" | "text" | "select", "text") => json!(""),
        ("plot", "equal_aspect") => json!(false),
        ("frame" | "panel", "layout") => json!("column"),
        // not set: the window finds its own size and the slider its own step
        ("frame", "width" | "height") | ("slider" | "number", "step") => Json::Null,
        ("canvas", "width") => json!(600.0),
        ("canvas", "height") => json!(400.0),
        ("canvas", "background") => json!("#ffffff"),
        ("canvas-line", "x" | "y") => json!([]),
        ("canvas-line", "closed") => json!(false),
        ("canvas-path", "d") => json!(""),
        ("canvas-line" | "canvas-path" | "canvas-rect" | "canvas-circle" | "canvas-text", "color") => json!("#1c2230"),
        ("canvas-line" | "canvas-path" | "canvas-rect" | "canvas-circle", "lw") => json!(1.5),
        ("canvas-line" | "canvas-path" | "canvas-rect" | "canvas-circle", "fill") => json!("none"),
        ("canvas-line" | "canvas-path" | "canvas-rect" | "canvas-circle", "dash") => json!([]),
        ("canvas-rect", "radius") => json!(0.0),
        ("canvas-circle", "r") => json!(5.0),
        ("canvas-text", "text") => json!(""),
        ("canvas-text", "size") => json!(14.0),
        ("canvas-text", "font") => json!(""),
        ("canvas-text", "align") => json!("left"),
        ("canvas-text", "valign") => json!("top"),
        ("canvas-text", "bold") => json!(false),
        ("canvas-image", "src") => json!(""),
        ("canvas-rect" | "canvas-image", "width" | "height") => json!(0.0),
        ("canvas-rect" | "canvas-circle" | "canvas-text" | "canvas-image", "x" | "y") => json!(0.0),
        ("canvas-rect" | "canvas-text" | "canvas-image", "angle") => json!(0.0),
        (shape, "opacity") if shape.starts_with("canvas-") => json!(1.0),
        (shape, "z") if shape.starts_with("canvas-") => json!(0.0),
        _ => return None,
    })
}
fn handle(id: String) -> Value {
    Value::Record(Arc::new(vec![("__qu_gui_handle".into(), Value::Str(id.into()))]))
}
pub(crate) fn handle_id(value: &Value) -> Option<&str> {
    if let Value::Record(fields) = value {
        return fields.iter().find_map(|(key, value)| match (key.as_str(), value) {
            ("__qu_gui_handle", Value::Str(id)) => Some(id.as_str()), _ => None,
        });
    }
    None
}
fn encode(value: &Value) -> R<Json> {
    match value {
        Value::Str(s) => Ok(json!(**s)), Value::Bool(b) => Ok(json!(b)),
        Value::Num(n) if n.is_finite() => Ok(json!(n)),
        Value::Nothing => Ok(Json::Null),
        Value::Vec(values) => values.iter().map(|n| encode(&Value::Num(*n))).collect::<R<Vec<_>>>().map(Json::Array),
        Value::List(values) => values.iter().map(encode).collect::<R<Vec<_>>>().map(Json::Array),
        // a row or a column is a list of numbers, as for `plot(x, y)`
        Value::Mat(m) if m.rows() == 1 || m.cols() == 1 => encode(&Value::Vec(Arc::new(m.as_slice().to_vec()))),
        Value::Num(n) => e(format!("a form shows finite numbers, not {n}")),
        other => e(format!("a form takes numbers, text, true/false and lists of them, found {}", other.type_name())),
    }
}
/// The data of a plot may have gaps (NaN), which JSON writes as null.
fn encode_data(value: &Value) -> R<Json> {
    let gap = |n: &f64| if n.is_nan() { Json::Null } else { json!(n) };
    match value {
        Value::Vec(v) if v.iter().any(|n| n.is_nan()) && !v.iter().any(|n| n.is_infinite()) => Ok(Json::Array(v.iter().map(gap).collect())),
        Value::Mat(m) if m.rows() == 1 || m.cols() == 1 => encode_data(&Value::Vec(Arc::new(m.as_slice().to_vec()))),
        other => encode(other),
    }
}
fn decode(value: &Json) -> R<Value> {
    match value {
        Json::Null => Ok(Value::Nothing), Json::Bool(b) => Ok(Value::Bool(*b)),
        Json::String(s) => Ok(Value::Str(s.clone().into())),
        Json::Number(n) => n.as_f64().filter(|n| n.is_finite()).map(Value::Num).ok_or_else(|| EvalError { msg: "Invalid event number".into() }),
        _ => e("GUI event values must be scalar"),
    }
}
/// The canvas and what is drawn on it. Says what is wrong with a property.
fn check_shape(kind: &str, props: &serde_json::Map<String, Json>) -> R<()> {
    let name = kind.trim_start_matches("canvas-");
    for (key, value) in props {
        let least = |low: f64| value.as_f64().is_some_and(|n| n >= low);
        let numbers = || value.as_array().is_some_and(|a| a.len() <= 100_000 && a.iter().all(Json::is_number));
        let wanted = match (kind, key.as_str()) {
            (_, "visible" | "disabled") | ("canvas-line", "closed") | ("canvas-text", "bold") => (value.is_boolean(), "true or false"),
            ("canvas", "width" | "height") => (least(10.0) && !least(20_001.0), "a number from 10 to 20000"),
            ("canvas", "background") | (_, "color" | "fill") if default_of(kind, key).is_some() => (value.is_string(), "a colour"),
            ("canvas-line", "x" | "y") => (numbers(), "a list of numbers"),
            (_, "dash") if default_of(kind, key).is_some() => (numbers(), "a list of numbers"),
            ("canvas-text", "text" | "font") => (value.is_string(), "text"),
            ("canvas-text", "valign") => (matches!(value.as_str(), Some("top" | "middle" | "baseline" | "bottom")), "\"top\", \"middle\", \"baseline\" or \"bottom\""),
            ("canvas-path", "d") => (
                value.as_str().is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit() || b"MmLlHhVvCcSsQqTtAaZzEe+-., \n".contains(&b))),
                "an SVG path like \"M 10 10 L 50 40 Z\"",
            ),
            ("canvas-text", "align") => (matches!(value.as_str(), Some("left" | "center" | "right")), "\"left\", \"center\" or \"right\""),
            ("canvas-image", "src") => (value.is_string(), "the path of a picture"),
            (_, "opacity") if kind != "canvas" => (least(0.0) && !least(1.000001), "a number from 0 to 1"),
            (_, "width" | "height" | "radius" | "r" | "lw" | "size") if default_of(kind, key).is_some() => (least(0.0), "a number, 0 or more"),
            (_, "x" | "y" | "z" | "angle") if default_of(kind, key).is_some() => (value.is_number(), "a number"),
            _ => return e(format!("{} has no property `{key}`", a(kind))),
        };
        if !wanted.0 { return e(format!("{name}: {key}= must be {}", wanted.1)); }
    }
    let len = |key| props.get(key).and_then(Json::as_array).map_or(0, Vec::len);
    if kind == "canvas-line" && len("x") != len("y") {
        return e(format!("line: x has {} numbers and y {}; change both together with set(x=..., y=...)", len("x"), len("y")));
    }
    Ok(())
}
/// A picture that is not there would be an empty place and no word about it.
/// The window gets the full path: `documents:/` is a word of Qu.
fn picture_is_there(props: &mut serde_json::Map<String, Json>) -> R<()> {
    let real = props.get("src").and_then(Json::as_str).map(|src| crate::qfs::normalize_os_path(src).into_owned());
    match props.get("src").and_then(Json::as_str).zip(real) {
        Some((src, real)) if !src.is_empty() && !std::path::Path::new(&real).is_file() => {
            let place = std::env::current_dir().ok().filter(|_| std::path::Path::new(&real).is_relative());
            let place = place.map(|d| format!(" in {}", d.display())).unwrap_or_default();
            e(format!("image: there is no file `{src}`{place}"))
        }
        Some((_, real)) => {
            props.insert("src".into(), json!(real));
            Ok(())
        }
        None => Ok(()),
    }
}
/// `"crimson"` as every plot command reads it; an unknown one is an error.
fn plain_colors(props: &mut serde_json::Map<String, Json>) -> R<()> {
    for key in ["color", "fill", "background"] {
        if let Some(name) = props.get(key).and_then(Json::as_str).filter(|n| *n != "none") {
            let hex = crate::color::resolve(name).map_err(|msg| EvalError { msg: format!("{key}=: {msg}") })?;
            props.insert(key.into(), json!(hex));
        }
    }
    Ok(())
}
/// "a label", "an image".
fn a(kind: &str) -> String {
    let name = kind.trim_start_matches("canvas-");
    format!("{} {name}", if name.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" })
}
/// What a widget takes besides `visible` and `disabled`.
fn takes(kind: &str) -> &'static [&'static str] {
    match kind {
        // `browser` is the program that shows the window.
        "frame" => &["title", "layout", "width", "height", "browser"],
        "panel" => &["title", "layout"],
        "label" | "button" => &["text"],
        "slider" | "number" => &["text", "value", "min", "max", "step"],
        "checkbox" | "text" => &["text", "value"],
        "select" => &["text", "options", "value"],
        "plot" => &["x", "y", "title", "xlabel", "ylabel", "equal_aspect"],
        _ => &[],
    }
}
fn validate(kind: &str, props: &serde_json::Map<String, Json>) -> R<()> {
    if kind.starts_with("canvas") { return check_shape(kind, props); }
    for (key, value) in props {
        let key = key.as_str();
        if !takes(kind).contains(&key) && !matches!(key, "visible" | "disabled") {
            let known = takes(kind).iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ");
            return e(format!("{} has no property `{key}`; it has {known}, `visible` and `disabled`", a(kind)));
        }
        let list = |most: usize, ok: fn(&Json) -> bool| value.as_array().is_some_and(|a| a.len() <= most && a.iter().all(ok));
        let (valid, wanted) = match key {
            "visible" | "disabled" | "equal_aspect" => (value.is_boolean(), "true or false"),
            "value" if kind == "checkbox" => (value.is_boolean(), "true or false"),
            "layout" => (matches!(value.as_str(), Some("row" | "column" | "grid")), "\"column\", \"row\" or \"grid\""),
            "width" | "height" => (value.as_f64().is_some_and(|n| (100.0..=20000.0).contains(&n)), "a number from 100 to 20000"),
            "step" => (value.as_f64().is_some_and(|n| n > 0.0), "a number above 0"),
            "min" | "max" => (value.is_number(), "a number"),
            "value" if matches!(kind, "slider" | "number") => (value.is_number(), "a number"),
            // Fewer than the points of a plot: a window shows them all as menu items.
            "options" => (list(1000, Json::is_string), "a list of at most 1000 texts, as in [\"mean\", \"median\"]"),
            "x" | "y" => (list(100_000, |v| v.is_number() || v.is_null()), "a list of at most 100000 numbers"),
            _ if value.is_number() => (false, "text; a number goes into one like \"{x}\""),
            _ => (value.is_string(), "text"),
        };
        if !valid { return e(format!("{kind}: {key}= must be {wanted}")); }
    }
    if kind == "plot" {
        let len = |key| props.get(key).and_then(Json::as_array).map(Vec::len).unwrap_or(0);
        if len("x") != len("y") { return e(format!("plot: x has {} numbers and y {}; change both together with set(x=..., y=...)", len("x"), len("y"))); }
    }
    if kind == "select" {
        // Same atomicity discipline as plot's x/y: a value outside the
        // option list would render as a `<select>` with nothing matching,
        // so the host would show a different choice than the interpreter
        // holds -- silent disagreement, the failure mode worth refusing.
        let options = props.get("options").and_then(Json::as_array);
        if let (Some(options), Some(value)) = (options, props.get("value")) {
            if !options.contains(value) { return e(format!("select: {value} is not one of the options; change both together with set(options=..., value=...)")); }
        }
    }
    if kind == "slider" || kind == "number" {
        let min = props.get("min").and_then(Json::as_f64).unwrap_or(0.0);
        let max = props.get("max").and_then(Json::as_f64).unwrap_or(100.0);
        let value = props.get("value").and_then(Json::as_f64).unwrap_or(min);
        if min >= max { return e(format!("{kind}: min={min} must be below max={max}")); }
        if value < min || value > max { return e(format!("{kind}: {value} is outside {min} to {max}")); }
    }
    Ok(())
}
impl Interp {
    pub fn gui_packet(&mut self) -> String {
        json!({ "gui": self.gui_snapshot(), "output": std::mem::take(&mut self.out), "error": Json::Null }).to_string()
    }
    /// Line-delimited JSON transport shared by CLI and desktop hosts.
    pub fn gui_dispatch_json(&mut self, input: &str) -> String {
        let result = (|| -> R<()> {
            let event: Json = serde_json::from_str(input).map_err(|error| EvalError { msg: error.to_string() })?;
            let id = event.get("target").and_then(Json::as_str).ok_or_else(|| EvalError { msg: "Event requires target".into() })?;
            let kind = event.get("event").and_then(Json::as_str).ok_or_else(|| EvalError { msg: "Event requires event name".into() })?;
            self.gui_event(id, kind, event.get("value").cloned().unwrap_or(Json::Null))
        })();
        json!({ "gui": self.gui_snapshot(), "output": std::mem::take(&mut self.out), "error": result.err().map(|error| error.to_string()) }).to_string()
    }
    pub(crate) fn gui_call(&mut self, method: &str, args: Vec<Value>, style: Vec<(String, Value)>) -> R<Value> {
        let create = method == "Frame";
        let parent = if create { None } else { Some(handle_id(arg0(&args)?).ok_or_else(|| EvalError { msg: "Expected a GUI handle".into() })?.to_owned()) };
        let node_index = parent.as_ref().map(|id| self.gui.find(id).ok_or_else(|| EvalError { msg: "this widget was removed".into() })).transpose()?;
        let data = match (method, node_index) {
            ("add", _) => matches!(arg_get(&args, 1), Some(Value::Str(kind)) if &**kind == "plot"),
            (_, Some(i)) => self.gui.nodes[i].kind == "plot",
            _ => false,
        };
        let mut updates = serde_json::Map::new();
        for (key, value) in style {
            let json = if data && matches!(key.as_str(), "x" | "y") { encode_data(&value) } else { encode(&value) }
                .map_err(|err| EvalError { msg: format!("{key}=: {}", err.msg) })?;
            updates.insert(key, json);
        }
        match method {
            "Frame" | "add" => {
                let mut kind = if create { "frame".to_owned() } else { text_arg(&args, 1)? };
                let within = node_index.map_or("", |i| self.gui.nodes[i].kind.as_str());
                if !matches!(within, "" | "frame" | "panel" | "canvas") {
                    return e(format!("{} cannot contain anything; a frame, a panel and a canvas can", a(within)));
                }
                let shape = within == "canvas";
                if shape {
                    if !matches!(kind.as_str(), "line" | "rect" | "circle" | "text" | "image" | "path") { return e(format!("a canvas has no `{kind}`; it has \"line\", \"rect\", \"circle\", \"text\", \"image\" and \"path\"")); }
                    kind = format!("canvas-{kind}");
                    plain_colors(&mut updates)?;
                } else if !matches!(kind.as_str(), "frame" | "panel" | "label" | "button" | "slider" | "number" | "text" | "checkbox" | "select" | "plot" | "canvas") || (!create && kind == "frame") {
                    let known = "\"label\", \"button\", \"slider\", \"number\", \"text\", \"checkbox\", \"select\", \"plot\", \"canvas\" and \"panel\"";
                    let hint = if matches!(kind.as_str(), "line" | "rect" | "circle" | "image" | "path") { "; shapes are added to a canvas" } else { "" };
                    return e(format!("Unknown widget kind `{kind}`: a form has {known}{hint}"));
                }
                if kind == "canvas" { plain_colors(&mut updates)?; }
                let most = if shape { MOST_SHAPES } else { MOST_WIDGETS };
                if self.gui.nodes.len() >= most && self.gui.nodes.iter().filter(|n| n.is_shape() == shape).count() >= most {
                    return e(format!("a program has at most {most} {}; take out what is not needed with clear() or remove()", if shape { "shapes" } else { "widgets" }));
                }
                if let Some(index) = node_index {
                    let mut ancestor = Some(index); let mut depth = 0;
                    while let Some(index) = ancestor {
                        depth += 1;
                        if depth >= 64 { return e("GUI nesting limit is 64 levels"); }
                        ancestor = self.gui.nodes[index].parent.as_ref().and_then(|id| self.gui.find(id));
                    }
                }
                if create { updates.insert("title".into(), json!(text_arg(&args, 0)?)); updates.insert("visible".into(), json!(false)); }
                validate(&kind, &updates)?;
                if kind == "canvas-image" { picture_is_there(&mut updates)?; }
                let id = format!("gui-{}", self.gui.next_id); self.gui.next_id += 1;
                self.gui.rev += 1;
                self.gui.nodes.push(Node { id: id.clone(), parent, kind, props: updates, handlers: HashMap::new(), rev: self.gui.rev, figure: None });
                Ok(handle(id))
            }
            "set" | "show" => {
                let index = node_index.unwrap();
                let node = &mut self.gui.nodes[index];
                if method == "show" { updates.insert("visible".into(), json!(true)); }
                if node.kind.starts_with("canvas") { plain_colors(&mut updates)?; }
                // New data for a plot that showed a figure: a plain plot again.
                let plain = node.figure.is_some() && (updates.contains_key("x") || updates.contains_key("y"));
                if node.figure.is_some() && !plain {
                    if let Some(key) = ["title", "xlabel", "ylabel", "equal_aspect"].into_iter().find(|k| updates.contains_key(*k)) {
                        return e(format!("this plot shows a figure given by draw(), so {key}= has nothing to change; use the plot commands and draw() again"));
                    }
                }
                // The same path again: the file may be another one by now.
                let picture = node.kind == "canvas-image" && updates.contains_key("src");
                if picture { picture_is_there(&mut updates)?; }
                let mut next = node.props.clone(); next.extend(updates); validate(&node.kind, &next)?;
                let changed = node.props != next || plain || picture;
                if plain { node.figure = None; }
                node.props = next;
                let id = node.id.clone();
                if changed { self.gui.touch(index); }
                Ok(handle(id))
            }
            "remove" => {
                let index = node_index.unwrap();
                if self.gui.nodes[index].kind == "frame" { return e("a frame is closed with `f.visible = false`, not removed"); }
                let id = self.gui.nodes[index].id.clone();
                self.gui.take_out(&id, true);
                Ok(Value::Nothing)
            }
            "clear" => {
                let index = node_index.unwrap();
                let node = &self.gui.nodes[index];
                if !matches!(node.kind.as_str(), "canvas" | "panel") { return e(format!("clear() empties a canvas or a panel, not {}", a(&node.kind))); }
                let id = node.id.clone();
                self.gui.take_out(&id, false);
                Ok(handle(id))
            }
            // The figure that the plot commands have made goes into the form.
            "draw" => {
                let index = node_index.unwrap();
                if self.gui.nodes[index].kind != "plot" { return e(format!("{} cannot draw a figure; a \"plot\" can", a(&self.gui.nodes[index].kind))); }
                if let Some(key) = updates.keys().next() { return e(format!("draw() takes no option, found `{key}`")); }
                if self.figure.is_pristine() { return e("draw() shows what plot(...) and the other commands have drawn, and there is nothing yet"); }
                self.gui.nodes[index].figure = Some(Box::new(self.figure.clone()));
                self.figure.start_next();
                self.gui.touch(index);
                Ok(handle(self.gui.nodes[index].id.clone()))
            }
            "on" => {
                let event = text_arg(&args, 1)?;
                let callback = match arg_get(&args, 2) {
                    Some(Value::Func(f)) => Handler::Function(f.clone()),
                    Some(_) => Handler::Name(text_arg(&args, 2)?),
                    None => return e("on(event, function): which function? Write `w.on(\"click\", clicked)`"),
                };
                let index = node_index.unwrap();
                let kind = &self.gui.nodes[index].kind;
                let known: &[&str] = match kind.as_str() {
                    "button" | "plot" => &["click"],
                    "slider" | "number" | "checkbox" | "text" | "select" => &["change"],
                    "frame" => &["close"],
                    "canvas" => &["down", "drag", "move", "up", "double", "wheel", "key"],
                    shape if shape.starts_with("canvas-") => &["down", "drag", "move", "up", "double", "wheel"],
                    _ => &[],
                };
                if !known.contains(&event.as_str()) {
                    return e(match known {
                        [] => format!("{} has no events", a(kind)),
                        _ => format!("{} has no event `{event}`; it has {}", a(kind), known.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ")),
                    });
                }
                if let Handler::Name(name) = &callback {
                    if !self.methods.contains_key(name) { return e(format!("Define function `{name}` before registering its handler")); }
                }
                self.gui.nodes[index].handlers.insert(event, callback);
                self.gui.touch(index);
                if self.gui.nodes[index].is_shape() {
                    // the canvas has to listen for it
                    if let Some(canvas) = self.gui.nodes[index].parent.clone().and_then(|p| self.gui.find(&p)) { self.gui.touch(canvas); }
                }
                Ok(handle(self.gui.nodes[index].id.clone()))
            }
            _ => e(format!("Unknown GUI method `{method}`")),
        }
    }
    /// `w.value`: a property of a widget as it is now, typed in or set.
    pub(crate) fn gui_get(&self, id: &str, key: &str) -> R<Value> {
        let Some(node) = self.gui.node(id) else { return e("this widget was removed") };
        if node.kind == "frame" && key == "visible" && !node.props.contains_key(key) { return Ok(Value::Bool(false)); }
        if matches!((node.kind.as_str(), key), ("plot", "x" | "y")) {
            let data = node.props.get(key).and_then(Json::as_array);
            return Ok(Value::Vec(Arc::new(data.map(|a| a.iter().map(|n| n.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default())));
        }
        let value = match (node.props.get(key), key) {
            (Some(v), _) => v.clone(),
            (None, "value") if node.first_option().is_some() => node.first_option().unwrap_or_default(),
            // An untouched slider stands at its lower end.
            (None, "value") if matches!(node.kind.as_str(), "slider" | "number") => node.props.get("min").cloned().unwrap_or(json!(0.0)),
            _ => match default_of(&node.kind, key) {
                Some(v) => v,
                None => return e(format!("{} has no property `{key}`", a(&node.kind))),
            },
        };
        Ok(match &value {
            Json::Array(items) if items.iter().all(Json::is_number) => {
                Value::Vec(Arc::new(items.iter().filter_map(Json::as_f64).collect()))
            }
            Json::Array(items) => Value::List(Arc::new(items.iter().map(decode).collect::<R<Vec<_>>>()?)),
            v => decode(v)?,
        })
    }
    /// JSON snapshot is a host contract, not executable source.
    pub fn gui_snapshot(&self) -> Json {
        json!({ "protocol": 1, "nodes": self.gui.nodes.iter().map(|node| {
            let mut events = node.handlers.keys().cloned().collect::<Vec<_>>(); events.sort();
            let mut all = json!({ "id": node.id, "parent": node.parent, "kind": node.kind, "props": node.shown_props(), "events": events });
            if let Some(f) = &node.figure { all["svg"] = json!(plotting::render_svg(f, f.width, f.height, false)); }
            all
        }).collect::<Vec<_>>() })
    }
    /// Every version of the function is written without a parameter.
    fn takes_no_argument(&self, name: &str) -> bool {
        self.methods.get(name).is_some_and(|all| !all.is_empty() && all.iter().all(|m| m.params.is_empty()))
    }
    /// Dispatch exactly one host event against the existing interpreter state.
    pub fn gui_event(&mut self, id: &str, event: &str, value: Json) -> R<()> {
        let index = self.gui.find(id).ok_or_else(|| EvalError { msg: "Unknown event target".into() })?;
        let node = &self.gui.nodes[index];
        if !self.gui.reachable(id) { return e("Widget or its container is disabled or hidden"); }
        if node.kind == "canvas" || (node.kind == "plot" && event == "click") {
            return self.pointer_event(index, event, &value);
        }
        let handler = node.handlers.get(event).cloned();
        // What was typed counts without a handler too: another one reads it.
        if handler.is_none() && !(event == "change" && matches!(node.kind.as_str(), "slider" | "number" | "checkbox" | "text" | "select")) {
            return e("No handler registered for this event");
        }
        let event_value = decode(&value)?;
        if event == "change" {
            let mut next = node.props.clone(); next.insert("value".into(), value);
            validate(&node.kind, &next)?; self.gui.nodes[index].props = next; self.gui.touch(index);
        }
        let Some(handler) = handler else { return Ok(()) };
        let payload = Value::Record(Arc::new(vec![("target".into(), handle(id.into())), ("type".into(), Value::Str(event.into())), ("value".into(), event_value)]));
        self.gui_answer(handler, payload)?;
        if event == "close" { self.gui.hide(id); }
        Ok(())
    }
    /// Mouse, wheel and keys on a canvas, or a click on a plot. The function
    /// of the shape under the pointer is called; the canvas's own when the
    /// shape has none.
    fn pointer_event(&mut self, index: usize, event: &str, value: &Json) -> R<()> {
        let node = &self.gui.nodes[index];
        let number = |key: &str| value.get(key).and_then(Json::as_f64).filter(|n| n.is_finite());
        let (Some(mut x), Some(mut y)) = (number("x"), number("y")) else { return e("a pointer event needs x and y") };
        let mut fields: Vec<(String, Value)> = Vec::new();
        let shape = value.get("item").and_then(Json::as_str).and_then(|id| self.gui.node(id)).filter(|n| n.is_shape() && n.props.get("disabled") != Some(&json!(true)));
        let mut target = node;
        if node.kind == "plot" {
            let Some((panel, px, py)) = crate::form_window::plot_position(node, x, y) else { return Ok(()) };
            (x, y) = (px, py);
            fields.push(("panel".into(), Value::Num(panel as f64)));
        } else {
            target = shape.filter(|s| s.handlers.contains_key(event)).unwrap_or(node);
            fields.push(("item".into(), shape.map_or(Value::Nothing, |s| handle(s.id.clone()))));
            for key in ["dx", "dy", "delta"] { fields.push((key.into(), Value::Num(number(key).unwrap_or(0.0)))); }
            fields.push(("key".into(), Value::Str(value.get("key").and_then(Json::as_str).unwrap_or("").into())));
        }
        let Some(handler) = target.handlers.get(event).cloned() else { return Ok(()) };
        let held = |key: &str| Value::Bool(value.get(key) == Some(&json!(true)));
        let mut all = vec![
            ("target".to_string(), handle(target.id.clone())),
            ("type".to_string(), Value::Str(event.into())),
            ("x".to_string(), Value::Num(x)),
            ("y".to_string(), Value::Num(y)),
            ("button".to_string(), Value::Str(value.get("button").and_then(Json::as_str).unwrap_or("").into())),
            ("shift".to_string(), held("shift")),
            ("ctrl".to_string(), held("ctrl")),
            ("alt".to_string(), held("alt")),
        ];
        all.append(&mut fields);
        self.gui_answer(handler, Value::Record(Arc::new(all)))
    }
    /// Call what `on(...)` was given.
    fn gui_answer(&mut self, handler: Handler, payload: Value) -> R<()> {
        // `function clicked()` need not take the event.
        let takes_none = |f: &FuncValue| f.name.is_none() && f.params.is_empty();
        match handler {
            Handler::Function(f) if takes_none(&f) => self.call_func_value(&f, Vec::new()),
            Handler::Function(f) => match &f.name {
                Some(name) if self.takes_no_argument(name) => self.call_named(name, Vec::new(), None, None, vec![]),
                _ => self.call_func_value(&f, vec![payload]),
            },
            Handler::Name(name) if self.takes_no_argument(&name) => self.call_named(&name, Vec::new(), None, None, vec![]),
            Handler::Name(name) => self.call_named(&name, vec![payload], None, None, vec![]),
        }?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retained_handler_changes_widget_without_rerunning_script() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Test\")\np = t.add(\"panel\")\ns = p.add(\"label\", text=\"Ready\")\nb = p.add(\"button\", text=\"Start\")\nfunction clicked(event)\n s.set(text=\"Running\")\nend\nb.on(\"click\", \"clicked\")\nt.show()\n").unwrap();
        it.gui_event("gui-3", "click", Json::Null).unwrap();
        assert_eq!(it.gui_snapshot()["nodes"][2]["props"]["text"], "Running");
        assert_eq!(it.gui.nodes.len(), 4);
        assert!(it.gui_event("gui-3", "change", json!(5)).is_err());
    }
    #[test]
    fn validates_plot_updates_atomically() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Plot\")\np = t.add(\"plot\", x=[1,2], y=[3,4], equal_aspect=true)\n").unwrap();
        assert!(it.run("p.set(x=[1])").is_err());
        assert_eq!(it.gui_snapshot()["nodes"][1]["props"]["x"], json!([1.0,2.0]));
        it.run("p.set(x=[1], y=[5])").unwrap();
        assert_eq!(it.gui_snapshot()["nodes"][1]["props"]["y"], json!([5.0]));
    }
    #[test]
    fn select_keeps_its_value_inside_its_options() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Pick\")\ns = t.add(\"select\", options=[\"sine\", \"square\"], value=\"sine\")\nfunction picked(event)\n print(event.value)\nend\ns.on(\"change\", \"picked\")\nt.show()\n").unwrap();
        assert!(it.run("s.set(value=\"ramp\")").is_err());
        assert_eq!(it.gui_snapshot()["nodes"][1]["props"]["value"], "sine");
        it.run("s.set(options=[\"ramp\"], value=\"ramp\")").unwrap();
        assert_eq!(it.gui_snapshot()["nodes"][1]["props"]["options"], json!(["ramp"]));
        // A host echoing a stale option back must be refused, not stored.
        assert!(it.gui_event("gui-1", "change", json!("sine")).is_err());
        it.gui_event("gui-1", "change", json!("ramp")).unwrap();
        assert!(it.out.contains("ramp"));
        assert!(it.run("t.add(\"select\", options=[1, 2])").is_err());
    }
    #[test]
    fn events_reject_invalid_values_and_hidden_controls() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Test\")\ns = t.add(\"slider\", min=0, max=5, value=1)\nfunction changed(event)\n print(event.value)\nend\ns.on(\"change\", \"changed\")\nt.show()\n").unwrap();
        assert!(it.gui_event("gui-1", "change", json!(6)).is_err());
        assert_eq!(it.gui_snapshot()["nodes"][1]["props"]["value"], json!(1.0));
        it.gui_event("gui-1", "change", json!(3)).unwrap();
        assert!(it.out.contains('3'));
        it.run("t.set(visible=false)").unwrap();
        assert!(it.gui_event("gui-1", "change", json!(2)).is_err());
    }
    #[test]
    fn a_widget_is_read_and_set_like_a_record() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Test\")\nn = t.add(\"slider\", min=2, max=5)\ns = t.add(\"label\", text=\"a\")\nprint(n.value, n.max, s.text, s.disabled, t.visible)").unwrap();
        assert_eq!(it.out, "2 5 a false false\n");
        // typed in without a handler of its own: another one can read it
        it.run("t.show()").unwrap();
        it.gui_event("gui-1", "change", json!(4)).unwrap();
        it.out.clear();
        it.run("n.max += 5\ns.text = \"b\"\nprint(n.value, n.max, s.text)").unwrap();
        assert_eq!(it.out, "4 10 b\n");
        assert!(it.run("s.txt = \"b\"").is_err());
        assert!(it.run("print(s.value)").unwrap_err().msg.contains("a label has no property `value`"));
        assert!(it.gui_event("gui-2", "click", Json::Null).is_err());
    }
    #[test]
    fn the_mouse_reaches_the_shape_and_else_the_canvas() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Test\")\nc = t.add(\"canvas\", width=200, background=\"white\")\nr = c.add(\"rect\", x=10, y=20, width=30, height=40, fill=\"gold\")\nl = c.add(\"text\", text=\"a\", disabled=true)\nr.on(\"drag\", e => r.set(x=r.x + e.dx, y=r.y + e.dy))\nc.on(\"drag\", e => print(\"canvas\", e.x, e.item))\nc.on(\"key\", e => print(e.key, e.shift))\nt.show()").unwrap();
        let drag = |item: &str| json!({ "x": 15, "y": 25, "dx": 5, "dy": -2, "button": "left", "item": item });
        it.gui_event("gui-1", "drag", drag("gui-2")).unwrap();
        it.run("print(r.x, r.y, r.fill, r.lw, c.height)").unwrap();
        assert_eq!(it.out, "15 18 #ffd700 1.5 400\n");
        it.out.clear();
        // nothing there, a shape that does not count, one that is gone
        for item in ["", "gui-3", "gui-99"] {
            it.gui_event("gui-1", "drag", drag(item)).unwrap();
        }
        assert_eq!(it.out, "canvas 15 none\n".repeat(3));
        it.out.clear();
        it.gui_event("gui-1", "key", json!({ "x": 0, "y": 0, "key": "Delete", "shift": true })).unwrap();
        assert_eq!(it.out, "Delete true\n");
        // no function for it: nothing to do, and not an error
        it.gui_event("gui-1", "up", drag("gui-2")).unwrap();
        assert!(it.gui_event("gui-1", "drag", json!({ "x": "a" })).is_err());
        assert_eq!(it.gui.wanted("gui-1"), ["drag", "key"]);
    }
    #[test]
    fn shapes_are_checked_and_taken_out() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Test\")\nc = t.add(\"canvas\")\nr = c.add(\"line\", x=[1, 2], y=[3, 4])\nc.add(\"path\", d=\"M 0 0 L 5 5 Z\")\nk = c.add(\"circle\")").unwrap();
        for (line, want) in [
            ("c.add(\"star\")", "a canvas has no `star`; it has"),
            ("c.add(\"rect\", colour=\"red\")", "a rect has no property `colour`"),
            ("c.add(\"rect\", width=-1)", "width= must be a number, 0 or more"),
            ("c.add(\"rect\", fill=\"blurple\")", "fill=:"),
            ("r.x = [1]", "change both together with set(x=..., y=...)"),
            ("c.add(\"path\", d=\"url(x)\")", "an SVG path"),
            ("r.on(\"click\", e => print(1))", "a line has no event `click`; it has \"down\", \"drag\""),
            ("t.add(\"label\").on(\"click\", e => print(1))", "a label has no events"),
            ("r.add(\"rect\")", "a line cannot contain anything"),
            ("t.add(\"rect\")", "shapes are added to a canvas"),
            ("t.clear()", "clear() empties a canvas or a panel, not a frame"),
            ("c.add(\"image\", src=\"no such.png\")", "image: there is no file `no such.png` in "),
            ("c.add(\"image\", radius=1)", "an image has no property `radius`"),
            ("t.remove()", "a frame is closed with"),
        ] {
            let msg = it.run(line).err().unwrap_or_else(|| panic!("{line} worked")).msg;
            assert!(msg.contains(want), "{line}: {msg}");
        }
        it.gui.watch(true);
        let before = it.gui.rev();
        it.run("k.remove()").unwrap();
        assert_eq!(it.gui.gone_since(before).collect::<Vec<_>>(), ["gui-4"]);
        assert!(it.run("k.r = 5").unwrap_err().msg.contains("was removed"));
        it.run("c.clear()\nc.add(\"circle\", r=2)").unwrap();
        assert_eq!(it.gui.nodes.iter().filter(|n| n.is_shape()).count(), 1);
        assert_eq!(it.gui.gone_since(before).count(), 3);
        it.gui.forget_gone(it.gui.rev());
        assert_eq!(it.gui.gone_since(0).count(), 0);
    }
    #[test]
    fn a_plot_shows_a_figure_and_says_where_it_was_clicked() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Test\")\np = t.add(\"plot\")\nhits = []\np.on(\"click\", e => print(round(e.x), round(e.y), e.panel))\nt.show()").unwrap();
        assert!(it.run("p.draw()").unwrap_err().msg.contains("there is nothing yet"));
        it.run("loglog([1, 100], [1, 10000])\nxlim(1, 100)\nylim(1, 10000)\np.draw()").unwrap();
        assert!(it.figure.is_pristine(), "the figure is in the form now");
        assert!(it.gui_snapshot()["nodes"][1]["svg"].as_str().unwrap().starts_with("<svg"));
        it.out.clear();
        let node = it.gui.node("gui-1").unwrap();
        let figure = node.figure.as_ref().unwrap();
        let (_, geometry) = plotting::build_draw_ops_with_geometry(figure, figure.width, figure.height);
        let (x, y) = ((geometry[0].left + geometry[0].right) / 2.0, (geometry[0].top + geometry[0].bottom) / 2.0);
        it.gui_event("gui-1", "click", json!({ "x": x, "y": y })).unwrap();
        assert_eq!(it.out, "10 100 0\n");
        it.gui_event("gui-1", "click", json!({ "x": 1, "y": 1 })).unwrap();
        assert_eq!(it.out, "10 100 0\n", "outside the axes");
        it.run("p.set(x=[1, 2], y=[1, 2])").unwrap();
        assert!(it.gui.node("gui-1").unwrap().figure.is_none());
    }
    #[test]
    fn a_handler_is_a_name_or_a_function_with_or_without_the_event() {
        for (define, given) in [
            ("function f(event)\n print(event.type)\nend", "\"f\""),
            ("function f(event)\n print(event.type)\nend", "f"),
            ("function f()\n print(\"click\")\nend", "\"f\""),
            ("function f()\n print(\"click\")\nend", "f"),
            ("", "e => print(e.type)"),
        ] {
            let mut it = Interp::new();
            it.run(&format!("t = Frame(\"Test\")\nb = t.add(\"button\")\n{define}\nb.on(\"click\", {given})\nt.show()")).unwrap();
            it.gui_event("gui-1", "click", Json::Null).unwrap_or_else(|err| panic!("{define} {given}: {}", err.msg));
            assert_eq!(it.out, "click\n", "{define} {given}");
        }
        let mut it = Interp::new();
        assert!(it.run("t = Frame(\"Test\")\nt.on(\"close\")").unwrap_err().msg.contains("which function"));
    }
    #[test]
    fn a_widget_refuses_what_it_does_not_have_and_says_what_it_has() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Test\")\ns = t.add(\"slider\")\np = t.add(\"plot\")\nl = t.add(\"select\", options=[\"mean\", \"median\"])").unwrap();
        for (line, want) in [
            ("t.add(\"label\", title=\"a\")", "a label has no property `title`; it has `text`, `visible` and `disabled`"),
            ("t.add(\"button\", xlabel=\"a\")", "a button has no property `xlabel`"),
            ("t.add(\"label\", text=5)", "label: text= must be text; a number goes into one like \"{x}\""),
            ("s.min = \"a\"", "slider: min= must be a number"),
            ("t.layout = \"circle\"", "frame: layout= must be \"column\", \"row\" or \"grid\""),
            ("p.set(x=[1, 2])", "plot: x has 2 numbers and y 0"),
            ("l.value = \"mode\"", "select: \"mode\" is not one of the options"),
        ] {
            let msg = it.run(line).err().unwrap_or_else(|| panic!("{line} worked")).msg;
            assert!(msg.contains(want), "{line}: {msg}");
        }
        // what was not given can be read as well
        it.out.clear();
        it.run("print(t.layout, t.width, s.step, p.equal_aspect)").unwrap();
        assert_eq!(it.out, "column none none false\n");
        // a figure has its own title: another one would be set and never seen
        it.run("plot([1, 2], [3, 4])\np.draw()").unwrap();
        assert!(it.run("p.title = \"a\"").unwrap_err().msg.contains("this plot shows a figure given by draw()"));
        it.run("p.set(x=[1], y=[2], title=\"a\")").unwrap();
    }
    #[test]
    fn a_list_without_a_value_stands_at_its_first_entry_everywhere() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Test\")\nl = t.add(\"select\", options=[\"mean\", \"median\"])\nprint(l.value)\nt.show()").unwrap();
        assert_eq!(it.out, "mean\n");
        assert_eq!(it.gui_snapshot()["nodes"][1]["props"]["value"], "mean");
        assert_eq!(it.gui.node("gui-1").unwrap().shown_props()["value"], "mean");
        it.run("l.options = [\"a\", \"b\"]").unwrap();
        it.gui_event("gui-1", "change", json!("b")).unwrap();
        it.out.clear();
        it.run("print(l.value)").unwrap();
        assert_eq!(it.out, "b\n");
    }
    #[test]
    fn a_canvas_drawn_again_keeps_no_old_functions() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Test\")\nc = t.add(\"canvas\")\nhits = 0\nfunction hit(k)\n    global hits\n    hits += k\nend\nfunction again()\n    c.clear()\n    for k in 1 to 5\n        s = c.add(\"circle\", x=10 * k, y=10, r=5)\n        s.on(\"down\", e => hit(k))\n    end\nend\nfor i in 1 to 20\n    again()\nend\nt.show()").unwrap();
        assert_eq!((it.lambdas.len(), it.gui.nodes.len()), (0, 7));
        let last = it.gui.nodes.last().unwrap().id.clone();
        it.gui_event("gui-1", "down", json!({ "x": 50, "y": 10, "dx": 0, "dy": 0, "item": last, "button": "left", "shift": false, "ctrl": false, "alt": false })).unwrap();
        it.out.clear();
        it.run("print(hits)").unwrap();
        assert_eq!(it.out, "5\n", "the function still knows its own k");
        // an option nobody reads is an error here too
        assert!(it.run("t.add(\"label\", seed=5)").unwrap_err().msg.contains("a label has no property `seed`"));
    }
    #[test]
    fn a_plot_takes_data_with_gaps() {
        let mut it = Interp::new();
        it.run("t = Frame(\"Test\")\np = t.add(\"plot\", x=1 to 4, y=[1, nan, 3, 4])\nprint(p.y, length(p.y))").unwrap();
        assert!(it.out.to_lowercase().contains("nan") && it.out.trim_end().ends_with('4'), "{}", it.out);
        assert_eq!(it.gui_snapshot()["nodes"][1]["props"]["y"], json!([1.0, null, 3.0, 4.0]));
        assert!(it.run("p.y = [1, inf, 3, 4]").unwrap_err().msg.contains("finite numbers"));
        assert!(it.run("t.add(\"slider\", value=nan)").unwrap_err().msg.contains("finite numbers"));
    }
    #[test]
    fn the_same_picture_again_is_news() {
        let file = std::env::temp_dir().join(format!("qu_gui_picture_{}.svg", std::process::id()));
        std::fs::write(&file, "<svg/>").unwrap();
        let mut it = Interp::new();
        it.run(&format!("t = Frame(\"Test\")\nc = t.add(\"canvas\")\nf = \"{}\"\ni = c.add(\"image\", src=f)", file.to_string_lossy().replace('\\', "/"))).unwrap();
        let before = it.gui.rev();
        it.run("i.src = f").unwrap();
        assert!(it.gui.rev() > before, "the file may be another one by now");
        std::fs::remove_file(&file).unwrap();
        // a picture that went away does not keep the shape from being moved
        it.run("i.x = 5").unwrap();
        assert!(it.run("i.src = f").is_err());
    }
    #[test]
    fn a_window_is_told_what_changed_and_only_its_own_frame() {
        let mut it = Interp::new();
        it.run("a = Frame(\"A\")\np = a.add(\"panel\")\nb = Frame(\"B\")\nx = p.add(\"label\", text=\"1\")\ny = b.add(\"label\")\na.show()").unwrap();
        assert_eq!(it.gui.frames(), ["gui-0"]);
        assert_eq!(it.gui.tree("gui-0").iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["gui-0", "gui-1", "gui-3"]);
        assert_eq!(it.gui.frame_of("gui-4"), Some("gui-2"));
        let before = it.gui.rev();
        it.run("x.set(text=\"1\")").unwrap();
        assert_eq!(it.gui.rev(), before, "the same text is no news");
        it.run("x.set(text=\"2\")").unwrap();
        let news: Vec<&str> = it.gui.tree("gui-0").iter().filter(|n| n.rev > before).map(|n| n.id.as_str()).collect();
        assert_eq!(news, ["gui-3"]);
    }
}
