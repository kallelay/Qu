//! `.qusim` -- Qu's saved interactive simulation (the `sim` module's file).
//!
//! The counterpart of `.qufig` for a simulation: it keeps the model's
//! DESCRIPTION (title, parameters, controls, signals, panel layout, scene
//! shapes) and its RECORDED RUNS (every sample of every signal and every
//! scene coordinate), so `load_sim(path)` reopens a simulation that can be
//! re-exported to an animated page, relabelled or re-laid-out, without the
//! plant's source.
//!
//! What it deliberately does NOT hold: functions. A Qu function value (the
//! right-hand side, the signal function, the scene function) has no text form
//! the engine can restore, so a loaded simulation carries data only; the
//! module's `sim_attach` binds fresh functions to it to re-run.
//!
//! # Format
//!
//! ```json
//! {"qusim":1,"sim":{ ...Sim... }}
//! ```
//!
//! Same discipline as `.qufig`: an unknown version is an error, every struct
//! rejects unknown keys and requires all of its keys, non-finite numbers are
//! the strings `"NaN"`, `"inf"`, `"-inf"` (see [`crate::qufig::nf`]), finite
//! numbers round-trip bit for bit, and the semantic invariants the player
//! relies on (array lengths, shape arities, names that resolve) are checked on
//! BOTH save and load, so a file that loads is a file the exporter can draw.

use crate::qufig::nf;
use crate::Value;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The version this build writes and the only one it reads.
pub const VERSION: u64 = 1;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sim {
    pub title: String,
    pub about: String,
    #[serde(with = "nf")]
    pub dt: f64,
    #[serde(with = "nf")]
    pub t_end: f64,
    /// The initial state of the first run (what a re-run starts from).
    #[serde(with = "nf")]
    pub y0: Vec<f64>,
    pub params: Vec<Param>,
    pub controls: Vec<Control>,
    pub signals: Vec<Signal>,
    pub panels: Vec<Panel>,
    pub scene: Scene,
    pub runs: Vec<Run>,
    pub source: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Param {
    pub name: String,
    #[serde(with = "nf")]
    pub value: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub name: String,
    /// `toggle`, `impulse`, `slider` or `start` (a slider read when the
    /// model is reset, e.g. an initial tilt).
    pub kind: String,
    pub label: String,
    #[serde(with = "nf")]
    pub value: f64,
    #[serde(with = "nf")]
    pub min: f64,
    #[serde(with = "nf")]
    pub max: f64,
    #[serde(with = "nf")]
    pub step: f64,
    /// Input bindings the page's Live tab honours, `device:input[:mod[:mod]]`
    /// (see [`check_binding`]).
    pub bind: Vec<String>,
}

/// The binding grammar, per control kind. Returns the reason it is wrong.
///
/// * `toggle`: `key:<Key>`, `pad:button<N>`, `pointer:tap`
/// * `impulse`: `key:<Key>:+1|-1`, `pad:button<N>:+1|-1`, `pointer:tap-side`
/// * `slider`: `key:<Key>:+1|-1[:spring]`, `pad:axis<N>[:inv]`,
///   `pointer:drag-x|drag-y[:inv][:spring]`, `pointer:wheel[:inv]`
/// * `start`: none (a start control resets the model; binding it would reset
///   on every frame it moves).
///
/// `<Key>` is a `KeyboardEvent.key` value (`ArrowLeft`, `a`, `Space`, ...).
pub fn check_binding(kind: &str, b: &str) -> Result<(), String> {
    let parts: Vec<&str> = b.split(':').collect();
    if parts.len() < 2 || parts.len() > 4 || parts[1].is_empty() {
        return Err(format!("binding `{b}` is not device:input[:modifier]"));
    }
    let (dev, inp, mods) = (parts[0], parts[1], &parts[2..]);
    for m in mods {
        if !["+1", "-1", "inv", "spring"].contains(m) {
            return Err(format!("binding `{b}`: unknown modifier `{m}` (+1, -1, inv or spring)"));
        }
    }
    let sign = mods.iter().filter(|m| **m == "+1" || **m == "-1").count();
    let has = |x: &str| mods.contains(&x);
    let numbered = |prefix: &str| inp.strip_prefix(prefix).map_or(false, |n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    let bad = |why: &str| Err(format!("binding `{b}` on a {kind} control: {why}"));
    match (kind, dev) {
        ("start", _) => bad("a start control cannot be bound (moving it resets the model)"),
        (_, "key") => match kind {
            "toggle" if !mods.is_empty() => bad("a key for a toggle takes no modifier"),
            "impulse" if sign != 1 || mods.len() != 1 => bad("a key for an impulse needs exactly +1 or -1 (the direction)"),
            "slider" if sign != 1 || has("inv") => bad("a key for a slider needs +1 or -1 (optionally :spring)"),
            _ => Ok(()),
        },
        (_, "pad") => match (kind, numbered("axis"), numbered("button")) {
            ("slider", true, _) if mods.iter().all(|m| *m == "inv") => Ok(()),
            ("slider", true, _) => bad("a gamepad axis takes only :inv"),
            ("toggle", _, true) if mods.is_empty() => Ok(()),
            ("impulse", _, true) if sign == 1 && mods.len() == 1 => Ok(()),
            ("toggle", _, true) | ("impulse", _, true) => bad("wrong modifiers (a toggle takes none, an impulse needs +1 or -1)"),
            _ => bad("expected axis<N> for a slider, button<N> for a toggle or impulse"),
        },
        (_, "pointer") => match (kind, inp) {
            ("toggle", "tap") | ("impulse", "tap-side") if mods.is_empty() => Ok(()),
            ("slider", "drag-x") | ("slider", "drag-y") if mods.iter().all(|m| *m == "inv" || *m == "spring") => Ok(()),
            ("slider", "wheel") if mods.iter().all(|m| *m == "inv") => Ok(()),
            _ => bad("expected tap (toggle), tap-side (impulse), drag-x/drag-y/wheel (slider) with valid modifiers"),
        },
        _ => Err(format!("binding `{b}`: unknown device `{dev}` (key, pad or pointer)")),
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Signal {
    pub name: String,
    pub label: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub title: String,
    /// Names of the signals this panel draws.
    pub signals: Vec<String>,
    pub limits: Vec<Limit>,
    pub dec: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    #[serde(with = "nf")]
    pub y: f64,
    pub label: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    /// World window `[xmin, xmax, ymin, ymax]`.
    #[serde(with = "nf")]
    pub view: Vec<f64>,
    /// Signal whose value pans the window horizontally; empty = fixed.
    pub follow: String,
    pub shapes: Vec<Shape>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// `line`, `poly`, `chain`, `circle`, `rect` or `trace`.
    pub kind: String,
    pub color: u32,
    /// How many scene coordinates the shape reads.
    pub coords: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub name: String,
    pub n: u32,
    /// One array of `n` samples per declared signal.
    #[serde(with = "nf")]
    pub signals: Vec<Vec<f64>>,
    /// One array of `n` samples per scene coordinate, in shape order.
    #[serde(with = "nf")]
    pub coords: Vec<Vec<f64>>,
}

/// How many coordinates a shape kind takes: `(min, exact_or_even)`.
fn arity_ok(kind: &str, n: u32) -> Result<(), String> {
    match kind {
        "line" | "rect" if n == 4 => Ok(()),
        "circle" if n == 3 => Ok(()),
        "trace" if n == 2 => Ok(()),
        "poly" | "chain" if n >= 4 && n % 2 == 0 => Ok(()),
        "line" | "rect" => Err(format!("a `{kind}` takes 4 coordinates, not {n}")),
        "circle" => Err(format!("a `circle` takes 3 coordinates (x, y, radius), not {n}")),
        "trace" => Err(format!("a `trace` takes 2 coordinates (x, y), not {n}")),
        "poly" | "chain" => Err(format!("a `{kind}` takes an even number of coordinates, at least 4, not {n}")),
        other => Err(format!("unknown shape kind `{other}` (line, poly, chain, circle, rect or trace)")),
    }
}

impl Sim {
    /// The invariants the player and the exporter rely on.
    pub fn validate(&self) -> Result<(), String> {
        if !(self.dt.is_finite() && self.dt > 0.0) {
            return Err(format!("dt must be a positive finite number, got {}", self.dt));
        }
        if !(self.t_end.is_finite() && self.t_end > 0.0) {
            return Err(format!("t_end must be a positive finite number, got {}", self.t_end));
        }
        if self.y0.is_empty() || !self.y0.iter().all(|x| x.is_finite()) {
            return Err("y0 must be a non-empty list of finite numbers".into());
        }
        let unique = |what: &str, names: Vec<&str>| -> Result<(), String> {
            for (i, a) in names.iter().enumerate() {
                if a.is_empty() {
                    return Err(format!("a {what} has an empty name"));
                }
                if names[..i].contains(a) {
                    return Err(format!("two {what}s are called `{a}`"));
                }
            }
            Ok(())
        };
        unique("param", self.params.iter().map(|p| p.name.as_str()).collect())?;
        unique("control", self.controls.iter().map(|c| c.name.as_str()).collect())?;
        unique("signal", self.signals.iter().map(|s| s.name.as_str()).collect())?;
        unique("run", self.runs.iter().map(|r| r.name.as_str()).collect())?;
        for c in &self.controls {
            if !["toggle", "impulse", "slider", "start"].contains(&c.kind.as_str()) {
                return Err(format!("control `{}`: unknown kind `{}` (toggle, impulse, slider or start)", c.name, c.kind));
            }
            for b in &c.bind {
                check_binding(&c.kind, b).map_err(|e| format!("control `{}`: {e}", c.name))?;
            }
            if c.kind != "toggle" {
                if !(c.min.is_finite() && c.max.is_finite() && c.min < c.max) {
                    return Err(format!("control `{}`: needs finite min < max, got {} and {}", c.name, c.min, c.max));
                }
                if !(c.step.is_finite() && c.step > 0.0) {
                    return Err(format!("control `{}`: step must be positive, got {}", c.name, c.step));
                }
                if !(c.value >= c.min && c.value <= c.max) {
                    return Err(format!("control `{}`: value {} is outside {}..{}", c.name, c.value, c.min, c.max));
                }
            }
        }
        for p in &self.panels {
            if p.signals.is_empty() {
                return Err(format!("panel `{}` draws no signals", p.title));
            }
            for s in &p.signals {
                if !self.signals.iter().any(|d| &d.name == s) {
                    return Err(format!("panel `{}` names signal `{s}`, which is not declared", p.title));
                }
            }
            if p.dec > 6 {
                return Err(format!("panel `{}`: dec {} is out of range 0..6", p.title, p.dec));
            }
        }
        let v = &self.scene.view;
        if !self.scene.shapes.is_empty() {
            if v.len() != 4 || !v.iter().all(|x| x.is_finite()) || v[0] >= v[1] || v[2] >= v[3] {
                return Err("scene view must be [xmin, xmax, ymin, ymax] of finite numbers with min < max".into());
            }
        }
        if !self.scene.follow.is_empty() && !self.signals.iter().any(|d| d.name == self.scene.follow) {
            return Err(format!("scene follows signal `{}`, which is not declared", self.scene.follow));
        }
        let mut ncoord = 0usize;
        for s in &self.scene.shapes {
            arity_ok(&s.kind, s.coords)?;
            ncoord += s.coords as usize;
        }
        for r in &self.runs {
            if r.n < 2 {
                return Err(format!("run `{}` has {} samples; at least 2 are needed", r.name, r.n));
            }
            if r.signals.len() != self.signals.len() {
                return Err(format!("run `{}` has {} signal arrays, the model declares {}", r.name, r.signals.len(), self.signals.len()));
            }
            if r.coords.len() != ncoord {
                return Err(format!("run `{}` has {} scene coordinate arrays, the shapes need {ncoord}", r.name, r.coords.len()));
            }
            for (i, a) in r.signals.iter().enumerate() {
                if a.len() != r.n as usize {
                    return Err(format!("run `{}`: signal `{}` has {} samples, expected {}", r.name, self.signals[i].name, a.len(), r.n));
                }
            }
            for (i, a) in r.coords.iter().enumerate() {
                if a.len() != r.n as usize {
                    return Err(format!("run `{}`: scene coordinate {i} has {} samples, expected {}", r.name, a.len(), r.n));
                }
            }
        }
        Ok(())
    }
}

/// The `.qusim` text for `sim` (validated first).
pub fn to_string(sim: &Sim) -> Result<String, String> {
    sim.validate()?;
    let body = serde_json::to_value(sim).map_err(|e| format!("could not serialise the simulation: {e}"))?;
    let mut top = serde_json::Map::new();
    top.insert("qusim".into(), serde_json::Value::from(VERSION));
    top.insert("sim".into(), body);
    serde_json::to_string(&serde_json::Value::Object(top)).map_err(|e| format!("could not serialise the simulation: {e}"))
}

/// Parse `.qusim` text back into a validated [`Sim`].
pub fn from_str(text: &str) -> Result<Sim, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("not a valid .qusim file (the JSON is damaged: {e})"))?;
    let serde_json::Value::Object(mut top) = v else {
        return Err("not a .qusim file (expected a JSON object with a \"qusim\" version)".into());
    };
    let version = match top.get("qusim") {
        Some(serde_json::Value::Number(n)) => n.as_u64(),
        Some(_) => None,
        None => return Err("not a .qusim file (no \"qusim\" version key)".into()),
    };
    match version {
        Some(VERSION) => {}
        Some(other) => {
            return Err(format!(
                "this .qusim file is format version {other}, but this build of Qu reads version {VERSION} only -- \
                 it was written by a newer Qu; upgrade Qu to open it"
            ))
        }
        None => return Err("not a valid .qusim file (the \"qusim\" version is not a whole number)".into()),
    }
    let Some(sim) = top.remove("sim") else {
        return Err("damaged .qusim file: no \"sim\" object".into());
    };
    if let Some(extra) = top.keys().find(|k| k.as_str() != "qusim") {
        return Err(format!("damaged .qusim file: unexpected top-level key \"{extra}\""));
    }
    let sim: Sim = serde_json::from_value(sim).map_err(|e| format!("damaged .qusim file: {e}"))?;
    sim.validate().map_err(|e| format!("damaged .qusim file: {e}"))?;
    Ok(sim)
}

// ---- Qu value <-> typed model -------------------------------------------------

type J = serde_json::Value;

fn num_json(x: f64) -> J {
    if x.is_nan() {
        J::String("NaN".into())
    } else if x.is_infinite() {
        J::String(if x > 0.0 { "inf" } else { "-inf" }.into())
    } else if x.fract() == 0.0 && x.abs() < 9.0e15 {
        J::from(x as i64)
    } else {
        serde_json::Number::from_f64(x).map(J::Number).unwrap_or(J::Null)
    }
}

/// A Qu value as JSON; non-finite numbers become the `.qufig` strings and
/// whole numbers become integers (so `u32` fields accept `3`).
fn value_json(v: &Value) -> Result<J, String> {
    Ok(match v {
        Value::Nothing => J::Null,
        Value::Bool(b) => J::Bool(*b),
        Value::Num(n) => num_json(*n),
        Value::Str(s) => J::String(s.to_string()),
        Value::Vec(xs) => J::Array(xs.iter().map(|x| num_json(*x)).collect()),
        Value::List(items) => J::Array(items.iter().map(value_json).collect::<Result<_, _>>()?),
        Value::Dict(_) | Value::Record(_) => {
            let pairs = v.pair_slice().unwrap_or(&[]);
            let mut map = serde_json::Map::with_capacity(pairs.len());
            for (k, val) in pairs.iter() {
                map.insert(k.clone(), value_json(val)?);
            }
            J::Object(map)
        }
        other => {
            return Err(format!(
                "a {} cannot be saved in a .qusim (numbers, text, booleans, lists, vectors and dicts only -- \
                 functions are not saved; bind them again with sim_attach)",
                other.type_name()
            ))
        }
    })
}

/// Qu `sim` dict -> typed model. The dict's `params` is a dict of numbers
/// (`{"mass": 0.2}`), stored as a list of named values so their order is kept.
pub fn from_value(v: &Value) -> Result<Sim, String> {
    let mut j = value_json(v)?;
    let J::Object(map) = &mut j else {
        return Err("expected a simulation dict".into());
    };
    if let Some(J::Object(p)) = map.get("params") {
        let list: Vec<J> = p
            .iter()
            .map(|(k, val)| {
                let mut o = serde_json::Map::new();
                o.insert("name".into(), J::String(k.clone()));
                o.insert("value".into(), val.clone());
                J::Object(o)
            })
            .collect();
        map.insert("params".into(), J::Array(list));
    }
    let sim: Sim = serde_json::from_value(j).map_err(|e| format!("{e}"))?;
    sim.validate()?;
    Ok(sim)
}

fn dict(pairs: Vec<(&str, Value)>) -> Value {
    Value::Dict(Arc::new(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<Vec<_>>().into()))
}
fn s(x: &str) -> Value {
    Value::Str(x.to_string().into())
}
fn list<T>(it: impl IntoIterator<Item = T>, f: impl Fn(T) -> Value) -> Value {
    Value::List(Arc::new(it.into_iter().map(f).collect()))
}
fn vec(x: &[f64]) -> Value {
    Value::Vec(Arc::new(x.to_vec()))
}

/// Typed model -> Qu `sim` dict (inverse of [`from_value`]).
pub fn to_value(m: &Sim) -> Value {
    dict(vec![
        ("title", s(&m.title)),
        ("about", s(&m.about)),
        ("dt", Value::Num(m.dt)),
        ("t_end", Value::Num(m.t_end)),
        ("y0", vec(&m.y0)),
        ("params", dict(m.params.iter().map(|p| (p.name.as_str(), Value::Num(p.value))).collect())),
        (
            "controls",
            list(&m.controls, |c| {
                dict(vec![
                    ("name", s(&c.name)),
                    ("kind", s(&c.kind)),
                    ("label", s(&c.label)),
                    ("value", Value::Num(c.value)),
                    ("min", Value::Num(c.min)),
                    ("max", Value::Num(c.max)),
                    ("step", Value::Num(c.step)),
                    ("bind", list(&c.bind, |b| s(b))),
                ])
            }),
        ),
        ("signals", list(&m.signals, |g| dict(vec![("name", s(&g.name)), ("label", s(&g.label))]))),
        (
            "panels",
            list(&m.panels, |p| {
                dict(vec![
                    ("title", s(&p.title)),
                    ("signals", list(&p.signals, |n| s(n))),
                    ("limits", list(&p.limits, |l| dict(vec![("y", Value::Num(l.y)), ("label", s(&l.label))]))),
                    ("dec", Value::Num(p.dec as f64)),
                ])
            }),
        ),
        (
            "scene",
            dict(vec![
                ("view", vec(&m.scene.view)),
                ("follow", s(&m.scene.follow)),
                (
                    "shapes",
                    list(&m.scene.shapes, |h| {
                        dict(vec![("kind", s(&h.kind)), ("color", Value::Num(h.color as f64)), ("coords", Value::Num(h.coords as f64))])
                    }),
                ),
            ]),
        ),
        (
            "runs",
            list(&m.runs, |r| {
                dict(vec![
                    ("name", s(&r.name)),
                    ("n", Value::Num(r.n as f64)),
                    ("signals", list(&r.signals, |a| vec(a))),
                    ("coords", list(&r.coords, |a| vec(a))),
                ])
            }),
        ),
        ("source", s(&m.source)),
    ])
}
