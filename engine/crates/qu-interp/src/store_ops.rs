//! `save` / `load`, `checkpoint` / `restore` and `pause()` (v0.4.30).
//!
//! A save file is a JSON object, one entry per variable, each tagged with its
//! type (`value_to_json`); a variable fixed by a suffix carries `"suffix"`.
//! A checkpoint is one object under [`CHECKPOINT`] -- a key no variable can
//! have -- so neither file can be mistaken for the other.
//!
//! **No file holds code.** Functions, lambdas and handler bodies are never
//! written, so reading a file cannot run anything. A checkpoint keeps the
//! STATE of timers and handlers; `restore` puts that state onto the handlers
//! the running script has registered, and says which ones it could not match.

use super::*;
use qu_syntax::Arg;
use serde_json::{json, Map, Value as J};

const CHECKPOINT: &str = "qu-checkpoint";
/// serde_json refuses to read deeper than 128, so deeper must not be written.
const MAX_JSON_DEPTH: usize = 120;

pub(crate) fn check_depth(j: &J) -> Result<(), String> {
    fn deeper(j: &J, left: usize) -> bool {
        let Some(left) = left.checked_sub(1) else { return true };
        match j {
            J::Array(a) => a.iter().any(|x| deeper(x, left)),
            J::Object(o) => o.values().any(|x| deeper(x, left)),
            _ => false,
        }
    }
    if deeper(j, MAX_JSON_DEPTH) {
        return Err("the value is nested too deeply to be read back".into());
    }
    Ok(())
}

fn boolean_option(f: &str, style: &[(String, Value)], key: &str) -> R<bool> {
    match style_entry(style, key) {
        None => Ok(false),
        Some((_, Value::Bool(b))) => Ok(*b),
        Some((_, other)) => e(format!("{f}: {key}= is true or false, found {}", display_value(other))),
    }
}

/// A constant every interpreter starts with, still holding its own value.
fn is_untouched_constant(name: &str, v: &Value) -> bool {
    use std::f64::consts::{E, PI, TAU};
    let num = |x: f64| matches!(v, Value::Num(y) if x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()));
    let text = |t: &str| matches!(v, Value::Str(s) if s.as_str() == t);
    match name {
        "pi" => num(PI),
        "tau" => num(TAU),
        "e" => num(E),
        "inf" => num(f64::INFINITY),
        "nan" => num(f64::NAN),
        "QuTab" => text("\t"),
        "QuLf" => text("\n"),
        "QuCr" => text("\r"),
        "QuCrLf" => text("\r\n"),
        "QuNul" => text("\0"),
        "QuVTab" => text("\u{0B}"),
        "QuEsc" => text("\u{1B}"),
        "none" => matches!(v, Value::Nothing),
        _ => false,
    }
}

/// One variable's entry, or why it has no stored form.
fn encode(v: &Value, suffix: Option<Sigil>) -> Result<J, String> {
    let mut j = value_to_json(v).map_err(|err| err.msg.replacen("save: ", "", 1))?;
    if let Some(s) = suffix {
        j["suffix"] = json!(s.symbol().to_string());
    }
    check_depth(&j)?;
    Ok(j)
}

fn what_it_is(v: &Value) -> String {
    match v {
        Value::List(_) | Value::Record(_) | Value::Dict(_) | Value::Model(_) => {
            format!("{} holding something that cannot be stored", v.type_name())
        }
        _ => v.type_name().to_string(),
    }
}

fn read_json(f: &str, path: &str) -> R<J> {
    let text = crate::qfs::read_to_string_auto(path)
        .map_err(|err| EvalError { msg: format!("{f}: couldn't read `{path}`: {err}") })?;
    serde_json::from_str(&text).map_err(|err| EvalError {
        msg: format!("{f}: `{path}` isn't a Qu file, or is truncated or damaged: {err}"),
    })
}

fn write_json(f: &str, path: &str, j: &J) -> R<()> {
    let text = serde_json::to_string_pretty(j).map_err(|err| EvalError { msg: format!("{f}: {err}") })?;
    crate::qfs::write_replacing(path, text.as_bytes()).map_err(|err| EvalError {
        msg: format!("{f}: couldn't write `{path}`: {err}; an existing file is left as it was"),
    })
}

/// The entries of a save file; anything else is refused by name.
fn save_entries<'a>(f: &str, path: &str, j: &'a J) -> R<&'a Map<String, J>> {
    let not = |why: String| e(format!("{f}: `{path}` isn't a saved-workspace file: {why}"));
    let Some(obj) = j.as_object() else { return not("it is not a JSON object".into()) };
    if obj.contains_key(CHECKPOINT) {
        return not("it is a checkpoint; use restore(path)".into());
    }
    if obj.get("type").is_some_and(J::is_string) {
        return not("it holds one value, as write_data writes it; use read_data(path)".into());
    }
    if let Some((name, _)) = obj.iter().find(|(_, v)| !v.get("type").is_some_and(J::is_string)) {
        return not(format!("`{name}` has no type"));
    }
    Ok(obj)
}

fn suffix_of(entry: &J) -> Option<Sigil> {
    let s = entry.get("suffix")?.as_str()?;
    [Sigil::Text, Sigil::Whole, Sigil::Decimal].into_iter().find(|g| g.symbol().to_string() == s)
}

impl Interp {
    /// `save(path, x, "y", ...)`: turn each argument into the NAME of the
    /// variable it means, then call the builtin as ever (so the sandbox,
    /// dry run and file history see it).
    ///
    /// * text written out or computed is a variable's name, as before;
    /// * a bare name means that variable -- except when every bare name in
    ///   the call holds text, which is the older "the text is the name"
    ///   spelling and keeps its meaning.
    pub(crate) fn eval_save(&mut self, args: &[Arg]) -> R<Value> {
        let mut argv: Vec<Value> = Vec::new();
        let mut style: Vec<(String, Value)> = Vec::new();
        // (position in argv, the bare name, the text it holds if it is text)
        let mut bare: Vec<(usize, String, Option<String>)> = Vec::new();
        for a in args {
            match a {
                Arg::Named(k, ex) => {
                    let v = self.eval(ex)?;
                    style.push((k.clone(), v));
                }
                Arg::Pos(ex) => {
                    let i = argv.len();
                    let name = match ex {
                        Expr::Name(n) => Some(n),
                        Expr::Suffixed { value, .. } => match value.as_ref() {
                            Expr::Name(n) => Some(n),
                            _ => None,
                        },
                        _ => None,
                    };
                    match name {
                        Some(n) if i > 0 => {
                            let held = match self.var_get(n) {
                                Some(Value::Str(s)) => Some(s.to_string()),
                                Some(_) => None,
                                None if self.has_user_fn(n) => {
                                    return e(format!("save: `{n}` is a function, and code is not stored"))
                                }
                                None => return e(format!("save: no variable named `{n}`")),
                            };
                            bare.push((i, n.clone(), held));
                            argv.push(Value::Nothing);
                        }
                        _ => {
                            let v = self.eval(ex)?;
                            if i > 0 && !matches!(v, Value::Str(_)) {
                                return e(format!(
                                    "save: argument {} is a {}, not a variable; put it in a variable and save that",
                                    i + 1,
                                    v.type_name()
                                ));
                            }
                            argv.push(v);
                        }
                    }
                }
            }
        }
        let by_name = bare.iter().any(|(_, _, held)| held.is_none());
        let mut locals = Vec::new();
        for (i, n, held) in bare {
            match held {
                Some(text) if !by_name => {
                    if !self.var_contains(&text) {
                        return e(format!(
                            "save: `{n}` holds the text \"{text}\", which is taken as a variable's name, and there is no variable `{text}`; to save `{n}` itself write save(path, \"{n}\")"
                        ));
                    }
                    argv[i] = Value::Str(text.into());
                }
                _ => {
                    locals.push(i);
                    argv[i] = Value::Str(n.into());
                }
            }
        }
        self.save_bare = locals;
        self.save_by_name = by_name;
        let out = self.call_named("save", argv, None, None, style);
        self.save_bare = Vec::new();
        self.save_by_name = false;
        out
    }

    /// Whether the running code has locals of its own (a function, not a
    /// handler, whose frame holds only its parameter).
    fn has_locals(&self) -> bool {
        !self.frames.is_empty() && !self.in_handler_frame()
    }

    /// The `save` / `save_all` builtins.
    pub(crate) fn builtin_save(&mut self, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
        let bare = std::mem::take(&mut self.save_bare);
        let by_name = std::mem::take(&mut self.save_by_name);
        let path = match arg_get(args, 0) {
            Some(Value::Str(p)) => p.to_string(),
            Some(other) => return e(format!("{f}: the first argument is the file to write, found {}", other.type_name())),
            None => return e(format!("{f}(path) needs the file to write")),
        };
        let append = boolean_option(f, style, "append")?;
        let replace = boolean_option(f, style, "replace")?;
        let names = if f == "save_all" {
            if args.len() > 1 {
                return e("save_all(path) takes no variable names; use save(path, ...)");
            }
            &args[..0]
        } else {
            &arg_all(args)[1..]
        };

        let lower = path.to_ascii_lowercase();
        if qu_archive::codec_of_ext(&lower).is_some() {
            return e(format!("{f}: writing a compressed save file is not supported; save it plain, then gzip it"));
        }
        if (by_name || names.is_empty()) && [".csv", ".bin", ".npy", ".npz", ".mat"].iter().any(|x| lower.ends_with(x)) {
            return e(format!(
                "{f}: save writes Qu's own format (use a name like run.qu-data); for a data file use write_data(\"{path}\", x)"
            ));
        }

        let mut out = Map::new();
        if names.is_empty() {
            // the whole workspace: what the code here can see
            let mut all: std::collections::BTreeMap<String, (Value, Option<Sigil>)> = self
                .env
                .iter()
                .filter(|(n, v)| f == "save_all" || !is_untouched_constant(n, v))
                .map(|(n, v)| (n.clone(), (v.clone(), self.global_types.get(n).copied())))
                .collect();
            let mut shadowed = Vec::new();
            if self.has_locals() {
                let types = self.frame_types.last();
                for (n, v) in self.frames.last().expect("has locals") {
                    let suffix = types.and_then(|t| t.get(n)).copied();
                    if all.insert(n.clone(), (v.clone(), suffix)).is_some() {
                        shadowed.push(n.clone());
                    }
                }
            }
            let mut skipped = Vec::new();
            for (name, (v, suffix)) in all {
                match encode(&v, suffix) {
                    Ok(j) => {
                        out.insert(name, j);
                    }
                    Err(_) => skipped.push(format!("{name} ({})", what_it_is(&v))),
                }
            }
            if !shadowed.is_empty() {
                shadowed.sort();
                self.note(&format!("{f}: saved the local, not the module variable, of: {}", shadowed.join(", ")));
            }
            if !skipped.is_empty() {
                self.note(&format!("warning: {f}: not saved, having no stored form: {}", skipped.join(", ")));
            }
            if out.is_empty() {
                return e(format!("{f}: there is nothing to save; `{path}` was not written"));
            }
        } else {
            for (k, v) in names.iter().enumerate() {
                let Value::Str(name) = v else {
                    return e(format!("{f}: expected a variable name (a string), found {}", v.type_name()));
                };
                let name = name.to_string();
                let local = if self.has_locals() { self.frames.last().and_then(|m| m.get(&name)) } else { None };
                let global = self.env.get(&name);
                // `save(p, x)` means what `x` means here; `save(p, "x")` has
                // always meant the module's `x`, so a different local of
                // that name is ambiguous rather than ignored.
                let use_local = match (local, global) {
                    (Some(_), _) if bare.contains(&(k + 1)) => true,
                    (Some(_), None) => true,
                    (Some(l), Some(g)) if !on_events::same_value(l, g) => {
                        return e(format!(
                            "{f}: `{name}` is both a local and a module variable here, with different values; write save(path, {name}) for the local one"
                        ))
                    }
                    _ => false,
                };
                let value = if use_local { local } else { global.or_else(|| self.var_get(&name)) };
                let Some(value) = value else { return e(format!("{f}: no variable named `{name}`")) };
                let suffix = if use_local {
                    self.frame_types.last().and_then(|t| t.get(&name)).copied()
                } else {
                    self.global_types.get(&name).copied()
                };
                let j = encode(value, suffix)
                    .map_err(|why| EvalError { msg: format!("{f}: `{name}`: {why}; `{path}` was not written") })?;
                out.insert(name, j);
            }
        }

        if append && crate::qfs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false) {
            let old = read_json(f, &path)?;
            let mut merged = save_entries(f, &path, &old)?.clone();
            let clash: Vec<&str> = out
                .iter()
                .filter(|(n, v)| merged.get(*n).is_some_and(|o| o != *v))
                .map(|(n, _)| n.as_str())
                .collect();
            if !clash.is_empty() && !replace {
                return e(format!(
                    "{f}: `{path}` already holds a different `{}`; add replace=true to overwrite it (nothing was written)",
                    clash.join("`, `")
                ));
            }
            for (n, v) in out {
                merged.insert(n, v);
            }
            out = merged;
        }
        write_json(f, &path, &J::Object(out))?;
        Ok(Value::Nothing)
    }

    /// A line for the user in the program's output.
    pub(crate) fn note(&mut self, msg: &str) {
        let msg = format!("{msg}\n");
        self.out.push_str(&msg);
        if let Some(cb) = self.on_print.as_mut() {
            cb(&msg);
        }
    }

    /// Decode stored entries, checking every one against the types already
    /// fixed, before any is applied.
    fn decode_entries(&self, f: &str, entries: &Map<String, J>) -> R<Vec<(String, Value, Option<Sigil>)>> {
        let mut out = Vec::with_capacity(entries.len());
        for (name, j) in entries {
            let value = json_to_value(j)
                .map_err(|err| EvalError { msg: format!("{f}: `{name}`: {}", err.msg.replacen("load: ", "", 1)) })?;
            let stored = suffix_of(j);
            let here = self.global_types.get(name).copied();
            if let (Some(a), Some(b)) = (stored, here) {
                if a != b {
                    return e(format!(
                        "{f}: `{name}` was saved as `{name}{}` but is `{name}{}` here",
                        a.symbol(),
                        b.symbol()
                    ));
                }
            }
            if let Some(s) = stored.or(here) {
                suffix::check(name, &value, s)?;
            }
            out.push((name.clone(), value, stored));
        }
        Ok(out)
    }

    /// Write a module-level variable from a file (keeping `ref` aliases in
    /// step), and its suffix type.
    fn put_stored(&mut self, name: String, value: Value, suffix: Option<Sigil>) {
        if let Some(s) = suffix {
            self.global_types.insert(name.clone(), s);
            self.typed_any = true;
        }
        let Some(group) = self.global_refs.get(&name).cloned() else {
            self.env.insert(name, value);
            return;
        };
        let members = {
            let mut g = group.lock().unwrap();
            g.value = value.clone();
            g.members.clone()
        };
        for (scope, member) in members {
            match scope {
                Scope::Global => {
                    self.env.insert(member, value.clone());
                }
                Scope::Frame(i) => {
                    if let Some(frame) = self.frames.get_mut(i) {
                        frame.insert(member, value.clone());
                    }
                }
            }
        }
    }

    pub(crate) fn builtin_load(&mut self, path: &str) -> R<Value> {
        let json = read_json("load", path)?;
        let entries = save_entries("load", path, &json)?;
        // all or nothing: a refused value leaves the workspace as it is
        let loaded = self.decode_entries("load", entries)?;
        for (name, value, suffix) in loaded {
            self.put_stored(name, value, suffix);
        }
        Ok(Value::Nothing)
    }

    // ---------------------------------------------------- checkpoint

    /// Handlers in registration order, each with its header and which one of
    /// that header it is.
    fn handler_states(&self) -> Vec<(String, usize, Arc<StdMutex<TimerState>>)> {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        self.handler_log
            .iter()
            .map(|(label, control)| {
                let nth = seen.entry(label.as_str()).or_insert(0);
                *nth += 1;
                (label.clone(), *nth, control.clone())
            })
            .collect()
    }

    pub(crate) fn builtin_checkpoint(&mut self, path: &str) -> R<Value> {
        if qu_archive::codec_of_ext(&path.to_ascii_lowercase()).is_some() {
            return e("checkpoint: writing a compressed checkpoint is not supported");
        }
        let mut variables = Map::new();
        let mut skipped: Vec<(String, String)> = Vec::new();
        let mut clocks: Vec<(Arc<StdMutex<TimerState>>, Vec<String>)> = Vec::new();
        let mut names: Vec<&String> = self.env.keys().collect();
        names.sort();
        for name in names {
            let v = &self.env[name.as_str()];
            if is_untouched_constant(name, v) {
                continue;
            }
            if let Value::Timer(t) = v {
                // a handler's handle is covered by the handler's own state
                if t.lock().unwrap().handler.is_none() {
                    match clocks.iter_mut().find(|(c, _)| Arc::ptr_eq(c, t)) {
                        Some((_, names)) => names.push(name.clone()),
                        None => clocks.push((t.clone(), vec![name.clone()])),
                    }
                }
                continue;
            }
            match encode(v, self.global_types.get(name.as_str()).copied()) {
                Ok(j) => {
                    variables.insert(name.clone(), j);
                }
                Err(_) => skipped.push((name.clone(), what_it_is(v))),
            }
        }
        let timers: Vec<J> = clocks
            .iter()
            .map(|(t, names)| {
                let st = t.lock().unwrap();
                json!({
                    "names": names,
                    "precise": st.precise,
                    "interval": st.interval_s,
                    "running": st.running,
                    "removed": st.removed,
                    "elapsed": timer_elapsed_secs(&st),
                })
            })
            .collect();
        let handlers: Vec<J> = self
            .handler_states()
            .iter()
            .map(|(label, nth, control)| {
                let st = control.lock().unwrap();
                json!({
                    "header": label,
                    "nth": nth,
                    "enabled": st.running,
                    "removed": st.removed,
                    "left": st.left,
                    "rearmed": st.rearmed,
                })
            })
            .collect();
        if self.has_locals() {
            let mut locals: Vec<&String> = self.frames.last().expect("has locals").keys().collect();
            if !locals.is_empty() {
                locals.sort();
                let list: Vec<&str> = locals.iter().map(|s| s.as_str()).collect();
                let msg = format!("warning: checkpoint: local variables are not stored: {}", list.join(", "));
                self.note(&msg);
            }
        }
        if !skipped.is_empty() {
            let list: Vec<String> = skipped.iter().map(|(n, why)| format!("{n} ({why})")).collect();
            self.note(&format!("warning: checkpoint: not stored, having no stored form: {}", list.join(", ")));
        }
        let j = json!({ CHECKPOINT: {
            "version": 1,
            "variables": variables,
            "skipped": skipped,
            "timers": timers,
            "handlers": handlers,
        }});
        write_json("checkpoint", path, &j)?;
        Ok(Value::Nothing)
    }

    pub(crate) fn builtin_restore(&mut self, path: &str, style: &[(String, Value)]) -> R<Value> {
        let f = "restore";
        let strict = boolean_option(f, style, "strict")?;
        let json = read_json(f, path)?;
        let Some(c) = json.get(CHECKPOINT) else {
            return e(format!("restore: `{path}` isn't a checkpoint (a file written by save is read with load)"));
        };
        let damaged = |what: &str| EvalError { msg: format!("restore: `{path}` is damaged ({what})") };
        if c.get("version").and_then(J::as_u64) != Some(1) {
            return e(format!("restore: `{path}` was written by a newer Qu than this one"));
        }
        let variables = c.get("variables").and_then(J::as_object).ok_or_else(|| damaged("variables"))?;
        let loaded = self.decode_entries(f, variables)?;
        let list = |key: &str| c.get(key).and_then(J::as_array).ok_or_else(|| damaged(key));

        // everything is read and checked before anything changes
        struct Clock {
            names: Vec<String>,
            precise: bool,
            interval: f64,
            running: bool,
            removed: bool,
            elapsed: f64,
        }
        let mut clocks = Vec::new();
        for t in list("timers")? {
            let flag = |k: &str| t.get(k).and_then(J::as_bool).ok_or_else(|| damaged(k));
            let num = |k: &str| t.get(k).and_then(J::as_f64).ok_or_else(|| damaged(k));
            let names = t.get("names").and_then(J::as_array).ok_or_else(|| damaged("names"))?;
            clocks.push(Clock {
                names: names.iter().filter_map(|n| n.as_str().map(str::to_string)).collect(),
                precise: flag("precise")?,
                interval: num("interval")?,
                running: flag("running")?,
                removed: flag("removed")?,
                elapsed: num("elapsed")?,
            });
        }

        let mut missing: Vec<String> = Vec::new();
        for s in list("skipped")? {
            let at = |i: usize| s.get(i).and_then(J::as_str).unwrap_or("?");
            let (name, why) = (at(0), at(1));
            let now = if self.var_contains(name) { "keeps what the script gave it" } else { "is not defined" };
            missing.push(format!("variable `{name}` ({why}) was not stored; it {now}"));
        }

        let mut here = self.handler_states();
        let mut handlers = Vec::new();
        for h in list("handlers")? {
            let header = h.get("header").and_then(J::as_str).ok_or_else(|| damaged("header"))?;
            let nth = h.get("nth").and_then(J::as_u64).ok_or_else(|| damaged("nth"))? as usize;
            let flag = |k: &str| h.get(k).and_then(J::as_bool).ok_or_else(|| damaged(k));
            let (enabled, removed, rearmed) = (flag("enabled")?, flag("removed")?, flag("rearmed")?);
            let left = h.get("left").and_then(J::as_u64);
            let Some(i) = here.iter().position(|(l, n, _)| l == header && *n == nth) else {
                if !removed {
                    missing.push(format!(
                        "handler `{header}` is in the checkpoint but not registered here (register it before restore)"
                    ));
                }
                continue;
            };
            let control = here.remove(i).2;
            if left.is_some() != control.lock().unwrap().left.is_some() {
                missing.push(format!("handler `{header}`: its `once`/`repeat=` differs from the checkpoint; its count was left as it is"));
            }
            handlers.push((control, enabled, removed, rearmed, left));
        }
        for (header, _, control) in &here {
            if !control.lock().unwrap().removed {
                missing.push(format!("handler `{header}` is not in the checkpoint; it was left as it is"));
            }
        }
        if strict && !missing.is_empty() {
            return e(format!("restore: strict=true and the checkpoint does not match, nothing was changed: {}", missing.join("; ")));
        }

        let (n_vars, n_timers, n_handlers) = (loaded.len(), clocks.len(), handlers.len());
        for (name, value, suffix) in loaded {
            self.put_stored(name, value, suffix);
        }
        for c in clocks {
            // the timer the script already has under one of these names is
            // updated in place, so `on elapsed(t)` still listens to it
            let existing = c.names.iter().find_map(|n| match self.env.get(n.as_str()) {
                Some(Value::Timer(t)) if t.lock().unwrap().handler.is_none() => Some(t.clone()),
                _ => None,
            });
            let timer = existing.unwrap_or_else(|| {
                Arc::new(StdMutex::new(TimerState {
                    handler: None,
                    left: None,
                    fired: 0,
                    skipped: 0,
                    inflight: None,
                    rearmed: false,
                    precise: false,
                    interval_s: 0.0,
                    running: false,
                    accumulated: 0.0,
                    started_at: None,
                    removed: false,
                }))
            });
            {
                let mut st = timer.lock().unwrap();
                st.precise = c.precise;
                st.interval_s = c.interval;
                st.running = c.running;
                st.removed = c.removed;
                st.accumulated = c.elapsed;
                // time between checkpoint and restore does not count
                st.started_at = c.running.then(std::time::Instant::now);
            }
            for name in c.names {
                self.put_stored(name, Value::Timer(timer.clone()), None);
            }
        }
        for (control, enabled, removed, rearmed, left) in handlers {
            let mut st = control.lock().unwrap();
            st.running = enabled;
            st.removed |= removed;
            st.rearmed = rearmed;
            if st.left.is_some() && left.is_some() {
                st.left = left;
            }
        }
        // restoring a value is not an event
        self.rebaseline_handlers();

        self.note(&format!(
            "restore: {n_vars} variable(s), {n_timers} timer(s) and {n_handlers} handler state(s) from `{path}`"
        ));
        for m in &missing {
            self.note(&format!("warning: restore: {m}"));
        }
        Ok(Value::Record(Arc::new(vec![
            ("variables".to_string(), Value::Num(n_vars as f64)),
            ("timers".to_string(), Value::Num(n_timers as f64)),
            ("handlers".to_string(), Value::Num(n_handlers as f64)),
            (
                "missing".to_string(),
                Value::List(Arc::new(missing.into_iter().map(|m| Value::Str(m.into())).collect())),
            ),
        ])))
    }

    // ---------------------------------------------------- pause

    /// `pause()`: wait for Enter. With no terminal to press it on, say so and
    /// go on -- a script under a scheduler or a pipe must not hang.
    pub(crate) fn wait_for_enter(&mut self, prompt: Option<String>) -> R<Value> {
        use std::io::{BufRead as _, IsTerminal as _, Write as _};
        let prompt = prompt.unwrap_or_else(|| "Press Enter to continue...".to_string());
        self.drain_out(true);
        if !self.nobody_to_ask {
            if let Some(cb) = self.on_input.as_mut() {
                cb(&prompt);
                return Ok(Value::Nothing);
            }
        }
        let stdin = std::io::stdin();
        if self.nobody_to_ask || !stdin.is_terminal() {
            self.warn_once("pause_no_terminal", "note: pause(): input is not a terminal, so there is nobody to press Enter; continuing");
            return Ok(Value::Nothing);
        }
        print!("{prompt}");
        std::io::stdout().flush().ok();
        let mut line = String::new();
        stdin.lock().read_line(&mut line).map_err(|err| EvalError { msg: format!("pause: {err}") })?;
        Ok(Value::Nothing)
    }

    /// `pause(2 s)`.
    pub(crate) fn wait_seconds(&mut self, seconds: f64) -> R<Value> {
        if !(seconds >= 0.0 && seconds <= 1e9) {
            return e("pause: the time must be zero or more, and finite");
        }
        self.drain_out(true);
        let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds);
        loop {
            let left = end.saturating_duration_since(std::time::Instant::now());
            cancel::check()?;
            let stopped = self.interrupt.as_ref().is_some_and(|i| i.load(AtomicOrdering::Relaxed));
            if left.is_zero() || stopped {
                return Ok(Value::Nothing);
            }
            std::thread::sleep(left.min(std::time::Duration::from_millis(50)));
        }
    }
}
