//! `on change(x)`, `on <condition>`, `on every(x)` and `on every <condition>`
//! handlers (v0.4.27, v0.4.45).
//!
//! There is no event loop and no thread: after each statement, while at least
//! one handler is registered, the watched values are compared with what they
//! were last time. That catches every way a value can be written (plain,
//! compound, indexed, `@`, a function with `global`, a loop variable) without
//! each of those paths having to announce itself. With no handlers the whole
//! mechanism is one `is_empty` test per statement.
//!
//! `on every` cannot be told by comparing: a write of the same value changes
//! nothing. While such a handler exists, writes to module-level variables are
//! noted as they happen (`var_put`, element and field assignment), and the
//! poll after the statement reads the notes.
//!
//! The comparison keeps a reference to the last value seen, so an unchanged
//! array costs a pointer test. The price is that the first element write to a
//! watched array after each check copies it.

use super::*;
use qu_syntax::{Arg, Idx, OnCount, OnTrigger};

/// Deepest chain of handlers triggering handlers.
const MAX_HANDLER_DEPTH: u32 = 32;

/// Builtins a condition may call and still be re-evaluated only when a
/// variable it names changes: their result depends on their arguments alone.
const PURE_CALLS: &[&str] = &[
    "abs", "all", "any", "ceil", "floor", "isempty", "isnan", "length", "max", "mean", "median", "min",
    "norm", "numel", "rms", "round", "sqrt", "std", "sum",
];

/// A write to a module-level variable, noted while an `on every` handler
/// exists.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum WriteNote {
    /// The variable as a whole (also what `x += 1`, `@`, a loop variable do).
    Whole(String),
    /// `h.field = v` on a handle.
    Field(String, String),
    /// `v[i] = x`: the indices that were scalar numbers, `None` for a slice,
    /// mask or anything else.
    Index(String, Vec<Option<f64>>),
}

impl WriteNote {
    fn root(&self) -> &str {
        match self {
            WriteNote::Whole(n) | WriteNote::Field(n, _) | WriteNote::Index(n, _) => n,
        }
    }
}

#[derive(Clone)]
enum OnKind {
    /// `on every(x)`: `base` is the value after the last write, used only
    /// when an element write cannot say which element it hit.
    EveryChange { target: Arc<Expr>, root: String, base: Value },
    /// `on every <cond>`: the variables the condition reads.
    EveryCond { cond: Arc<Expr>, names: Vec<String> },
    // `Arc`: taken out on every check, which runs after every statement.
    Change { target: Arc<Expr>, base: Value },
    /// `deps`: what the condition reads; `None` means it may read something
    /// that cannot be compared, so it is evaluated after every statement.
    Condition { cond: Arc<Expr>, was: bool, deps: Option<Vec<(String, Value)>> },
}

/// `on error e ... end on`.
#[derive(Clone)]
pub(crate) struct ErrorHandler {
    param: String,
    body: Arc<Vec<Stmt>>,
    control: Arc<StdMutex<TimerState>>,
}

#[derive(Clone)]
pub(crate) struct OnHandler {
    label: Arc<str>,
    kind: OnKind,
    param: Option<String>,
    ignore_reentry: bool,
    body: Arc<Vec<Stmt>>,
    /// The same handle shape `timer()` has, so `pause`/`start`/`stop`/
    /// `remove` work on a handler exactly as they do on a timer.
    control: Arc<StdMutex<TimerState>>,
    busy: bool,
    /// Without a handle a used-up handler can never be re-armed: drop it.
    named: bool,
}

/// A value whose contents can change without the value changing: comparing
/// it would report "no change" forever.
fn mutable_handle(v: &Value) -> bool {
    matches!(
        v,
        Value::Artist(_)
            | Value::Report(_)
            | Value::Worker(_)
            | Value::Mutex(_)
            | Value::Semaphore(_)
            | Value::Timer(_)
            | Value::File(_)
            | Value::Process(_)
            | Value::Mmap(_)
            | Value::Channel(_)
            | Value::TcpListener(_)
            | Value::TcpConn(_)
            | Value::Queue(_)
            | Value::Pool(_)
            | Value::UrlStream(_)
            | Value::Serial(_)
            | Value::Fifo(_)
            | Value::DoubleBuffer(_)
            | Value::LinkedList(_)
            | Value::Graph(_)
    )
}

fn same_f64(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

fn same_slice(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_f64(*x, *y))
}

/// "Has this value changed?" Stricter than `==` about the kind (`1` to `true`
/// is a change) and, unlike `==`, NaN is the same as NaN -- otherwise a
/// handler on a NaN would fire after every statement.
pub(crate) fn same_value(a: &Value, b: &Value) -> bool {
    if std::mem::discriminant(a) != std::mem::discriminant(b) {
        return false;
    }
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => same_f64(*x, *y),
        (Value::Complex(x), Value::Complex(y)) => same_f64(x.re, y.re) && same_f64(x.im, y.im),
        (Value::Vec(x), Value::Vec(y)) => Arc::ptr_eq(x, y) || same_slice(x, y),
        (Value::Signal(x, rx, mx), Value::Signal(y, ry, my)) => {
            same_f64(*rx, *ry)
                && (Arc::ptr_eq(x, y) || same_slice(x, y))
                && (Arc::ptr_eq(mx, my) || format!("{mx:?}") == format!("{my:?}"))
        }
        (Value::Mat(x), Value::Mat(y)) => Arc::ptr_eq(x, y) || x == y || format!("{x:?}") == format!("{y:?}"),
        (Value::CVec(x), Value::CVec(y)) => Arc::ptr_eq(x, y) || x == y || format!("{x:?}") == format!("{y:?}"),
        (Value::CMat(x), Value::CMat(y)) => Arc::ptr_eq(x, y) || x == y || format!("{x:?}") == format!("{y:?}"),
        (Value::Table(x), Value::Table(y)) => Arc::ptr_eq(x, y) || x == y,
        (Value::List(x), Value::List(y)) => {
            Arc::ptr_eq(x, y) || (x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| same_value(p, q)))
        }
        (Value::Record(x), Value::Record(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| p.0 == q.0 && same_value(&p.1, &q.1))
        }
        (Value::Dict(x), Value::Dict(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| p.0 == q.0 && same_value(&p.1, &q.1))
        }
        (Value::Quantity(x, ux), Value::Quantity(y, uy)) => ux == uy && same_value(x, y),
        _ => values_equal(a, b),
    }
}

/// Collects the names `ex` reads. `false` when it may read something else.
fn collect_reads(ex: &Expr, out: &mut Vec<String>, user_fn: &dyn Fn(&str) -> bool) -> bool {
    match ex {
        Expr::Int(_) | Expr::Float(_) | Expr::Imag(_) | Expr::RawStr(_) | Expr::Unit(..) | Expr::Bool(_) | Expr::None => true,
        Expr::Str(s) => !s.contains('{'),
        Expr::Name(n) => {
            if !out.contains(n) {
                out.push(n.clone());
            }
            true
        }
        Expr::Unary { rhs, .. } => collect_reads(rhs, out, user_fn),
        Expr::Binary { lhs, rhs, .. } | Expr::Coalesce { lhs, rhs } => {
            collect_reads(lhs, out, user_fn) && collect_reads(rhs, out, user_fn)
        }
        Expr::Chain { first, links } => {
            collect_reads(first, out, user_fn) && links.iter().all(|(_, r)| collect_reads(r, out, user_fn))
        }
        Expr::InUnit { value, .. }
        | Expr::Field { value, .. }
        | Expr::Transpose { value, .. }
        | Expr::Suffixed { value, .. } => {
            collect_reads(value, out, user_fn)
        }
        Expr::Index { value, indices } => {
            collect_reads(value, out, user_fn)
                && indices.iter().all(|i| match i {
                    Idx::Expr(e) => collect_reads(e, out, user_fn),
                    Idx::Slice { lo, hi, step } => {
                        [lo, hi, step].into_iter().flatten().all(|e| collect_reads(e, out, user_fn))
                    }
                })
        }
        Expr::Call { callee, args } => match callee.as_ref() {
            Expr::Name(f) if PURE_CALLS.contains(&f.as_str()) && !user_fn(f) => args.iter().all(|a| match a {
                Arg::Pos(e) | Arg::Named(_, e) => collect_reads(e, out, user_fn),
            }),
            _ => false,
        },
        _ => false,
    }
}

impl Interp {
    /// A module-level variable was written (`var_put`).
    pub(crate) fn note_write(&mut self, name: &str) {
        if self.partial_write.as_deref() == Some(name) {
            return;
        }
        if matches!(self.write_notes.last(), Some(WriteNote::Whole(n)) if n == name) {
            return;
        }
        self.write_notes.push(WriteNote::Whole(name.to_string()));
    }

    /// `name[i] = x` while an `on every` handler exists: note which element.
    pub(crate) fn exec_index_assign_noted(
        &mut self,
        name: &str,
        indices: &[Idx],
        op: &str,
        rhs: &Expr,
        suffix: Option<Sigil>,
    ) -> R<()> {
        let global = self.writes_to_global(name) && !self.frames.last().is_some_and(|f| f.contains_key(name));
        if !global {
            return self.exec_index_assign_plain(name, indices, op, rhs, suffix);
        }
        // A dict or record entry is named by its key, evaluated once.
        if let Some(Value::Dict(_) | Value::Record(_)) = self.var_get(name) {
            let is_record = matches!(self.var_get(name), Some(Value::Record(_)));
            let before = self.partial_write.replace(name.to_string());
            let r = self.exec_entry_assign(name, indices, op, rhs);
            self.partial_write = before;
            let key = r?;
            self.write_notes.push(if is_record {
                WriteNote::Field(name.to_string(), key)
            } else {
                WriteNote::Index(name.to_string(), vec![key.parse().ok()])
            });
            return Ok(());
        }
        let idx: Vec<Option<f64>> = indices
            .iter()
            .map(|i| match i {
                Idx::Expr(ex) => match self.eval(ex) {
                    Ok(Value::Num(n)) => Some(n),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let before = self.partial_write.replace(name.to_string());
        let r = self.exec_index_assign_plain(name, indices, op, rhs, suffix);
        self.partial_write = before;
        if r.is_ok() {
            self.write_notes.push(WriteNote::Index(name.to_string(), idx));
        }
        r
    }

    /// Whether any of `notes` is a write to what `target` (`x`, `r.a`,
    /// `v[2]`) names. `None` when an element write cannot say (a slice or
    /// mask): the caller then falls back to "did the value change".
    fn target_written(&mut self, target: &Expr, root: &str, notes: &[WriteNote]) -> R<Option<bool>> {
        // the step directly above the variable
        fn first_step<'a>(ex: &'a Expr) -> Option<&'a Expr> {
            match ex {
                Expr::Field { value, .. } | Expr::Index { value, .. } => match value.as_ref() {
                    Expr::Name(_) => Some(ex),
                    inner => first_step(inner),
                },
                _ => None,
            }
        }
        let step = first_step(target);
        let mut unsure = false;
        for note in notes.iter().filter(|n| n.root() == root) {
            match (note, step) {
                (WriteNote::Whole(_), _) | (_, None) => return Ok(Some(true)),
                (WriteNote::Field(_, f), Some(Expr::Field { name: field, .. })) => {
                    if f == field {
                        return Ok(Some(true));
                    }
                }
                (WriteNote::Index(_, idx), Some(Expr::Index { indices, .. })) => {
                    let mut want = Vec::new();
                    for i in indices {
                        match i {
                            Idx::Expr(ex) => match self.eval_trigger(ex)? {
                                Value::Num(n) => want.push(Some(n)),
                                _ => want.push(None),
                            },
                            _ => want.push(None),
                        }
                    }
                    let known = want.len() == idx.len() && want.iter().chain(idx.iter()).all(|k| k.is_some());
                    if known {
                        if want == *idx {
                            return Ok(Some(true));
                        }
                    } else {
                        unsure = true;
                    }
                }
                // an element write is not a write to a field, and the reverse
                _ => {}
            }
        }
        Ok(if unsure { None } else { Some(false) })
    }

    /// Whether the innermost frame is a handler's: it holds only the
    /// handler's parameter, and every other write goes to module scope.
    pub(crate) fn in_handler_frame(&self) -> bool {
        self.handler_frames.last().is_some_and(|&i| i + 1 == self.frames.len())
    }

    /// Run `f` reading module scope, whatever function is on the stack.
    fn at_module_scope<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        if self.frames.is_empty() {
            return f(self);
        }
        self.push_call_frame(1)?;
        self.handler_frames.push(self.frames.len() - 1);
        let r = f(self);
        self.handler_frames.pop();
        self.pop_call_frame();
        r
    }

    /// Evaluate a trigger without letting it fire handlers itself.
    fn eval_trigger(&mut self, ex: &Expr) -> R<Value> {
        let was = std::mem::replace(&mut self.on_polling, true);
        let r = self.at_module_scope(|s| s.eval(ex));
        self.on_polling = was;
        r
    }

    fn condition_value(&mut self, label: &str, cond: &Expr) -> R<bool> {
        match self.eval_trigger(cond)? {
            Value::Bool(b) => Ok(b),
            other => {
                let hint = match other {
                    Value::Mask(_) | Value::Vec(_) | Value::Mat(_) => "; say which you mean with `any(...)` or `all(...)`",
                    _ => "; write a comparison, e.g. `x != 0`",
                };
                e(format!(
                    "`{label}`: the condition must be a single true or false, found {}{hint}",
                    other.type_name()
                ))
            }
        }
    }

    fn require_module_variable(&self, label: &str, name: &str) -> R<()> {
        if self.frames.last().is_some_and(|f| f.contains_key(name)) {
            return e(format!(
                "`{label}`: `{name}` is local here, and a handler can only watch module-level variables (declare `global {name}` and assign it, or register the handler outside the function)"
            ));
        }
        Ok(())
    }

    fn refuse_handle(label: &str, v: &Value) -> R<()> {
        if mutable_handle(v) {
            return e(format!(
                "`{label}`: this value ({}) is a handle, whose contents change without the handle changing, so this would never fire; watch a value read from it instead (e.g. `on change(h.color)`)",
                v.type_name()
            ));
        }
        Ok(())
    }

    /// The firings a `once` / `repeat=n` handler gets; `None` is every time.
    pub(crate) fn handler_count(&mut self, label: &str, count: Option<&OnCount>) -> R<Option<u64>> {
        match count {
            None => Ok(None),
            Some(OnCount::Once) => Ok(Some(1)),
            Some(OnCount::Repeat(ex)) => match self.eval(ex)? {
                Value::Num(n) if n >= 1.0 && n.fract() == 0.0 && n <= 9007199254740992.0 => Ok(Some(n as u64)),
                other => e(format!(
                    "`{label}`: repeat= is a whole number of firings, 1 or more, found {}",
                    display_value(&other)
                )),
            },
        }
    }

    /// Put a handler's handle in `h`. Registering under the same handle again
    /// (a re-run cell) replaces the old handler instead of leaving one
    /// nothing can reach.
    pub(crate) fn bind_handler(&mut self, h: &str, control: &Arc<StdMutex<TimerState>>) -> R<()> {
        if let Some(Value::Timer(old)) = self.var_get(h).cloned() {
            let mut st = old.lock().unwrap();
            if st.handler.is_some() {
                st.removed = true;
                // replaced, not removed: it is not part of the script's state
                self.handler_log.retain(|(_, c)| !Arc::ptr_eq(c, &old));
            }
        }
        self.var_set(h, Value::Timer(control.clone()))
    }

    /// `Stmt::On`: validate, take the baseline and register.
    pub(crate) fn register_on(
        &mut self,
        trigger: &OnTrigger,
        param: Option<&str>,
        name: Option<&str>,
        reentry: Option<&Expr>,
        now: Option<&Expr>,
        count: Option<&OnCount>,
        body: &[Stmt],
    ) -> R<()> {
        let label = match trigger {
            OnTrigger::Change(t) => format!("on change({})", diagram::expr_label(t)),
            OnTrigger::EveryChange(t) => format!("on every({})", diagram::expr_label(t)),
            OnTrigger::EveryCondition(c) => format!("on every {}", diagram::expr_label(c)),
            OnTrigger::Condition(c) => format!("on {}", diagram::expr_label(c)),
            OnTrigger::Error(param) => format!("on error {param}"),
            OnTrigger::Source(call) => format!("on {}", diagram::expr_label(call)),
        };
        if let OnTrigger::Source(call) = trigger {
            if reentry.is_some() || now.is_some() {
                return e(format!("`{label}`: reentry= and now= apply to `on change(x)` and `on <condition>` only"));
            }
            return self.register_source(call, param, name, count, body);
        }
        if let OnTrigger::Error(param) = trigger {
            let control = TimerState::handler(&label, None);
            if let Some(h) = name {
                self.bind_handler(h, &control)?;
            }
            self.handler_log.push((label, control.clone()));
            self.error_handlers.push(ErrorHandler { param: param.clone(), body: Arc::new(body.to_vec()), control });
            return Ok(());
        }
        if matches!(trigger, OnTrigger::Condition(Expr::Name(n)) if n == "error" && self.var_get("error").is_none()) {
            return e("`on error` needs a name for the caught error: write `on error e ... end on`");
        }
        let ignore_reentry = match reentry {
            None => false,
            Some(ex) => match self.eval(ex)? {
                Value::Str(s) if s.as_str() == "error" => false,
                Value::Str(s) if s.as_str() == "ignore" => true,
                other => {
                    return e(format!("`{label}`: reentry= is \"error\" or \"ignore\", found {}", display_value(&other)))
                }
            },
        };
        let fire_now = match now {
            None => false,
            Some(ex) => match self.eval(ex)? {
                Value::Bool(b) => b,
                other => return e(format!("`{label}`: now= is true or false, found {}", other.type_name())),
            },
        };

        let left = self.handler_count(&label, count)?;

        let mut initial = None;
        let kind = match trigger {
            OnTrigger::Error(_) | OnTrigger::Source(_) => unreachable!("registered above"),
            OnTrigger::Change(target) | OnTrigger::EveryChange(target) => {
                fn root(e: &Expr) -> Option<&str> {
                    match e {
                        Expr::Name(n) => Some(n),
                        Expr::Field { value, .. } | Expr::Index { value, .. } => root(value),
                        _ => None,
                    }
                }
                let var = root(target).unwrap_or_default();
                self.require_module_variable(&label, var)?;
                if !self.env.contains_key(var) {
                    return e(format!("`{label}`: `{var}` is not defined yet; give it its first value before the handler"));
                }
                if name == Some(var) {
                    return e(format!("`{label}`: name={var} would overwrite the watched variable"));
                }
                if param == Some(var) {
                    return e(format!("`{label}`: the parameter `{var}` would hide the watched variable; pick another name"));
                }
                let base = self.eval_trigger(target)?;
                Self::refuse_handle(&label, &base)?;
                if fire_now {
                    initial = Some(base.clone());
                }
                if matches!(trigger, OnTrigger::EveryChange(_)) {
                    self.every_on = true;
                    OnKind::EveryChange { target: Arc::new(target.clone()), root: var.to_string(), base }
                } else {
                    OnKind::Change { target: Arc::new(target.clone()), base }
                }
            }
            OnTrigger::Condition(cond) | OnTrigger::EveryCondition(cond) => {
                let mut names = Vec::new();
                let user_fn = |f: &str| self.has_user_fn(f);
                let complete = collect_reads(cond, &mut names, &user_fn);
                for n in &names {
                    self.require_module_variable(&label, n)?;
                    if name == Some(n.as_str()) {
                        return e(format!("`{label}`: name={n} would overwrite a variable the condition reads"));
                    }
                }
                let was = self.condition_value(&label, cond)?;
                if matches!(trigger, OnTrigger::EveryCondition(_)) {
                    if !complete {
                        return e(format!(
                            "`{label}`: the condition calls something that may read state it does not name, so the writes it depends on cannot be told; use only variables, comparisons and plain functions of them (abs, max, sum, length, ...), or write `on every(x)` for the variable that matters"
                        ));
                    }
                    for n in &names {
                        match self.env.get(n) {
                            None => {
                                return e(format!("`{label}`: `{n}` is not defined yet; give it its first value before the handler"))
                            }
                            Some(v) => Self::refuse_handle(&label, v)?,
                        }
                    }
                    if fire_now && was {
                        initial = Some(Value::Bool(true));
                    }
                    self.every_on = true;
                    OnKind::EveryCond { cond: Arc::new(cond.clone()), names }
                } else {
                let deps = complete
                    .then(|| {
                        names
                            .iter()
                            .map(|n| self.env.get(n).filter(|v| !mutable_handle(v)).map(|v| (n.clone(), v.clone())))
                            .collect::<Option<Vec<_>>>()
                    })
                    .flatten();
                if fire_now && was {
                    initial = Some(Value::Bool(true));
                }
                OnKind::Condition { cond: Arc::new(cond.clone()), was, deps }
                }
            }
        };

        let control = TimerState::handler(&label, left);
        if let Some(h) = name {
            self.bind_handler(h, &control)?;
        }
        self.handler_log.push((label.clone(), control.clone()));
        self.on_handlers.push(OnHandler {
            label: label.into(),
            kind,
            param: param.map(str::to_string),
            ignore_reentry,
            body: Arc::new(body.to_vec()),
            control,
            busy: false,
            named: name.is_some(),
        });
        if let Some(v) = initial {
            self.fire_handler(self.on_handlers.len() - 1, v)?;
        }
        Ok(())
    }

    /// Did handler `i`'s event happen since the last look? Updates the
    /// baseline either way, so what happens while paused is not replayed.
    fn check_handler(&mut self, i: usize, notes: &[WriteNote]) -> R<Option<Value>> {
        // Borrowed apart from `env`, so the common "nothing changed" answer
        // allocates nothing.
        let env = &self.env;
        let h = &mut self.on_handlers[i];
        let (target, cond, was) = match &mut h.kind {
            OnKind::EveryChange { target, root, .. } => {
                if !notes.iter().any(|n| n.root() == root.as_str()) {
                    return Ok(None);
                }
                let (target, root) = (target.clone(), root.clone());
                let label = h.label.clone();
                let hit = self.target_written(&target, &root, notes)?;
                let now = self.eval_trigger(&target).map_err(|err| EvalError {
                    msg: format!("`{label}`: the watched value can no longer be read: {}", err.msg),
                })?;
                let OnKind::EveryChange { base, .. } = &mut self.on_handlers[i].kind else { return Ok(None) };
                let hit = hit.unwrap_or_else(|| !same_value(base, &now));
                *base = now.clone();
                if hit {
                    Self::refuse_handle(&label, &now)?;
                }
                return Ok(hit.then_some(now));
            }
            OnKind::EveryCond { cond, names } => {
                if !notes.iter().any(|n| names.iter().any(|x| x == n.root())) {
                    return Ok(None);
                }
                let (cond, label) = (cond.clone(), h.label.clone());
                let is = self.condition_value(&label, &cond)?;
                return Ok(is.then_some(Value::Bool(true)));
            }
            OnKind::Change { target, base } => match target.as_ref() {
                Expr::Name(n) => {
                    let Some(now) = env.get(n) else { return Ok(None) };
                    let changed = !same_value(base, now);
                    // also when equal, so the next look is a pointer test
                    *base = now.clone();
                    if changed {
                        Self::refuse_handle(&h.label, base)?;
                    }
                    return Ok(changed.then(|| base.clone()));
                }
                _ => (Some(target.clone()), None, false),
            },
            OnKind::Condition { cond, was, deps } => {
                if let Some(list) = deps {
                    let (mut changed, mut comparable) = (false, true);
                    for (n, old) in list.iter_mut() {
                        let new = env.get(n.as_str()).unwrap_or(&Value::Nothing);
                        changed |= !same_value(old, new);
                        comparable &= !mutable_handle(new);
                        *old = new.clone();
                    }
                    if !comparable {
                        *deps = None;
                    }
                    if !changed {
                        return Ok(None);
                    }
                }
                (None, Some(cond.clone()), *was)
            }
        };
        let label = h.label.clone();
        if let Some(target) = target {
            let now = self.eval_trigger(&target).map_err(|err| EvalError {
                msg: format!("`{label}`: the watched value can no longer be read: {}", err.msg),
            })?;
            let OnKind::Change { base, .. } = &mut self.on_handlers[i].kind else { return Ok(None) };
            let changed = !same_value(base, &now);
            *base = now.clone();
            if changed {
                Self::refuse_handle(&label, &now)?;
            }
            return Ok(changed.then_some(now));
        }
        let Some(cond) = cond else { return Ok(None) };
        let is = self.condition_value(&label, &cond)?;
        if let OnKind::Condition { was, .. } = &mut self.on_handlers[i].kind {
            *was = is;
        }
        Ok((is && !was).then_some(Value::Bool(true)))
    }

    /// Take every handler's baseline again, firing nothing (`restore`).
    pub(crate) fn rebaseline_handlers(&mut self) {
        for i in 0..self.on_handlers.len() {
            let (target, cond) = match &self.on_handlers[i].kind {
                OnKind::Change { target, .. } | OnKind::EveryChange { target, .. } => (Some(target.clone()), None),
                OnKind::EveryCond { .. } => continue,
                OnKind::Condition { cond, .. } => (None, Some(cond.clone())),
            };
            // a trigger that cannot be read now will say so at the next check
            if let Some(target) = target {
                if let Ok(now) = self.eval_trigger(&target) {
                    if let OnKind::Change { base, .. } | OnKind::EveryChange { base, .. } = &mut self.on_handlers[i].kind {
                        *base = now;
                    }
                }
            } else if let Some(cond) = cond {
                let label = self.on_handlers[i].label.clone();
                if let Ok(is) = self.condition_value(&label, &cond) {
                    let env = &self.env;
                    if let OnKind::Condition { was, deps, .. } = &mut self.on_handlers[i].kind {
                        *was = is;
                        for (n, old) in deps.iter_mut().flatten() {
                            *old = env.get(n.as_str()).cloned().unwrap_or(Value::Nothing);
                        }
                    }
                }
            }
        }
    }

    /// Called after a statement while any handler is registered.
    pub(crate) fn poll_handlers(&mut self) -> R<()> {
        if self.on_polling {
            return Ok(());
        }
        // Taken now: a handler's own writes are noted for the polls inside it.
        let notes = std::mem::take(&mut self.write_notes);
        // Indices must stay put while a handler is running.
        if self.on_depth == 0 {
            self.on_handlers.retain(|h| !h.control.lock().unwrap().removed);
        }
        let mut i = 0;
        while i < self.on_handlers.len() {
            // A used-up handler is still checked, so a `rearm` finds an
            // up-to-date baseline and waits for the next event.
            let (removed, enabled) = {
                let st = self.on_handlers[i].control.lock().unwrap();
                (st.removed, st.running && !st.used_up())
            };
            if !removed {
                if let Some(v) = self.check_handler(i, &notes)? {
                    if enabled {
                        let h = &self.on_handlers[i];
                        if !h.busy {
                            self.fire_handler(i, v)?;
                        } else if !h.ignore_reentry {
                            return e(format!(
                                "`{}` was triggered again while its own handler was still running (the handler, or one it set off, changed what it watches), which would recurse. Add `reentry=\"ignore\"` to the header if that write is intended, e.g. clamping a value",
                                h.label
                            ));
                        }
                    }
                }
            }
            i += 1;
        }
        Ok(())
    }

    /// Run handler `i`'s body: module scope, plus its parameter.
    fn fire_handler(&mut self, i: usize, value: Value) -> R<()> {
        if self.on_depth >= MAX_HANDLER_DEPTH {
            return e(format!("`{}`: more than {MAX_HANDLER_DEPTH} handlers triggered one another", self.on_handlers[i].label));
        }
        let body = self.on_handlers[i].body.clone();
        let param = self.on_handlers[i].param.clone();
        self.push_call_frame(1)?;
        // counted before the body, so the body may `rearm` itself
        self.on_handlers[i].control.lock().unwrap().count_firing();
        self.handler_frames.push(self.frames.len() - 1);
        if let Some(p) = param {
            self.frames.last_mut().expect("just pushed").insert(p, value);
        }
        self.on_handlers[i].busy = true;
        self.on_depth += 1;
        // The statement that triggered us may be a `return` or sit in a loop;
        // neither belongs to the handler.
        let line = self.current_line;
        let ret = self.ret.take();
        let signal = self.loop_signal.take();
        let depth = std::mem::replace(&mut self.loop_depth, 0);
        let r = self.exec_block(&body);
        self.ret = ret;
        self.loop_signal = signal;
        self.loop_depth = depth;
        self.on_depth -= 1;
        self.on_handlers[i].busy = false;
        self.handler_frames.pop();
        self.pop_call_frame();
        {
            let h = &self.on_handlers[i];
            let mut st = h.control.lock().unwrap();
            if !h.named && st.used_up() {
                st.removed = true;
            }
        }
        // On failure the line stays inside the handler, where the error is.
        if r.is_ok() {
            self.current_line = line;
        }
        r
    }

    /// An error has reached the top of the script: let the `on error`
    /// handlers log it or release what they hold. The error is still
    /// returned afterwards -- a handler cannot turn a failure into success.
    pub(crate) fn run_error_handlers(&mut self, err: EvalError) -> EvalError {
        // `exit()` is not a failure, a host's stop request is not ours to
        // answer, and an error from a handler must not start them again.
        let interrupted = self.interrupt.as_ref().is_some_and(|f| f.load(AtomicOrdering::Relaxed));
        if self.error_handlers.is_empty()
            || self.in_error_handler
            || self.exit_code.is_some()
            || interrupted
            || err.msg.starts_with("parse error at ")
            || err.msg.starts_with("parse error in ")
        {
            return err;
        }
        let record = self.exception_record(&err.msg);
        let site = (self.current_line, self.last_error_site.clone());
        let mut failures = Vec::new();
        let handlers = self.error_handlers.clone();
        self.in_error_handler = true;
        let mut exit_status = None;
        for h in handlers {
            {
                let st = h.control.lock().unwrap();
                if st.removed || !st.running {
                    continue;
                }
            }
            if let Err(second) = self.run_error_handler(&h, record.clone()) {
                match self.exit_code.take() {
                    // `exit(n)` may choose a failing status, never success.
                    Some(0) => failures.push("`exit(0)` there is ignored: the script has failed".to_string()),
                    Some(n) => {
                        exit_status = Some(n);
                        break;
                    }
                    None => failures.push(second.msg),
                }
            }
        }
        self.in_error_handler = false;
        self.current_line = site.0;
        self.last_error_site = site.1;
        let mut msg = err.msg.clone();
        for f in &failures {
            msg.push_str(&format!("\nand the `on error` handler failed too: {f}"));
        }
        if let Some((m, _, _)) = &mut self.last_error_site {
            if *m == err.msg {
                *m = msg.clone();
            }
        }
        if let Some(n) = exit_status {
            // The host exits with `n` without printing the error itself.
            eprintln!("qu: runtime error: {msg}");
            self.exit_code = Some(n);
        }
        EvalError { msg }
    }

    fn run_error_handler(&mut self, h: &ErrorHandler, record: Value) -> R<()> {
        self.push_call_frame(1)?;
        self.handler_frames.push(self.frames.len() - 1);
        self.frames.last_mut().expect("just pushed").insert(h.param.clone(), record);
        h.control.lock().unwrap().count_firing();
        let ret = self.ret.take();
        let signal = self.loop_signal.take();
        let depth = std::mem::replace(&mut self.loop_depth, 0);
        let r = self.exec_block(&h.body);
        self.ret = ret;
        self.loop_signal = signal;
        self.loop_depth = depth;
        self.handler_frames.pop();
        self.pop_call_frame();
        r
    }

    /// For a host that has just finished a whole script: workers that failed
    /// and that no `join` ever asked about.
    pub fn lost_worker_warning(&self) -> Option<String> {
        let mut lost: Vec<(u64, String)> = self
            .workers
            .iter()
            .filter_map(|(id, w)| w.failure().map(|m| (*id, m)))
            .collect();
        if lost.is_empty() {
            return None;
        }
        lost.sort();
        let first = &lost[0].1;
        Some(format!(
            "warning: {} spawned worker(s) failed and were never joined, so the error did not stop the script: {first}. Call `join(handle)` to see it (and `try`/`catch` to handle it).",
            lost.len()
        ))
    }

    /// For a host that has just finished a whole script: timers that were
    /// registered but that no `run_for` ever drove. Not for a REPL or a
    /// notebook, where `run_for` may still come.
    pub fn unrun_timer_warning(&self) -> Option<String> {
        match (self.unrun_timers(), self.unrun_source_warning()) {
            (Some(a), Some(b)) => Some(format!("{a}\n{b}")),
            (a, b) => a.or(b),
        }
    }

    fn unrun_timers(&self) -> Option<String> {
        let gone = |h: &Option<Arc<StdMutex<TimerState>>>| h.as_ref().is_some_and(|h| h.lock().unwrap().removed);
        let live = |t: &&TimerDef| !gone(&t.handle) && !gone(&t.control);
        let mut idle: Vec<String> =
            self.timers.iter().skip(self.timers_covered).filter(live).map(|t| format!("`{}`", t.label())).collect();
        let never_driven = idle.len();
        idle.extend(
            self.timers
                .iter()
                .take(self.timers_covered)
                .filter(live)
                .filter(|t| t.control.as_ref().is_some_and(|c| c.lock().unwrap().rearmed))
                .map(|t| format!("`{}`", t.label())),
        );
        if idle.is_empty() {
            return None;
        }
        let why = if never_driven == 0 {
            "they were re-armed after the last `run_for`"
        } else if self.timers_covered == 0 {
            "`run_for` was never called"
        } else {
            "they were registered after the last `run_for`"
        };
        Some(format!(
            "warning: {} timer handler(s) {} because {why}: {}. Timers only fire inside `run_for(duration)` (add `realtime=true` to follow the wall clock).",
            idle.len(),
            if never_driven == 0 { "will not fire" } else { "never ran" },
            idle.join(", ")
        ))
    }
}
