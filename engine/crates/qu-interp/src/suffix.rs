//! Type suffixes on names (v0.4.29): `$` text, `%` whole number, `!` decimal.
//!
//! Two operations, kept apart on purpose:
//!
//! * [`convert`] -- what a suffix does: `n% = x`, `y = x%`. Whole numbers
//!   round like `to_int`, decimals parse like `to_float`, text is `str`.
//!   Arrays and lists convert element by element; a signal keeps its rate.
//! * [`check`] -- what a variable fixed by a suffix accepts from an
//!   assignment written WITHOUT one: only a value that already is of that
//!   type. Nothing is ever rounded or parsed here.

use super::*;
use qu_syntax::Sigil;

/// `%` numbers stay where every whole number is exactly representable:
/// beyond this, a stored "whole number" may already be a different one.
const WHOLE_LIMIT: f64 = 9_007_199_254_740_992.0; // 2^53

fn whole_problem(x: f64) -> Option<String> {
    if !x.is_finite() {
        Some(format!("{} is not a whole number", fmt_num(x)))
    } else if x.fract() != 0.0 {
        Some(format!("{} is not a whole number", fmt_num(x)))
    } else if x.abs() >= WHOLE_LIMIT {
        Some(format!("{} is too large to be held exactly as a whole number (limit 2^53)", fmt_num(x)))
    } else {
        None
    }
}

/// Why `v` may not be stored, unconverted, in a variable of type `s`.
pub(crate) fn problem(v: &Value, s: Sigil) -> Option<String> {
    let kind = || Some(format!("this value is a {}", v.type_name()));
    if s == Sigil::Text {
        return match v {
            Value::Str(_) => None,
            Value::Vec(xs) if xs.is_empty() => None,
            Value::List(xs) => in_list(xs, s),
            _ => kind(),
        };
    }
    let number = |x: f64| if s == Sigil::Whole { whole_problem(x) } else { None };
    let all = |xs: &[f64]| {
        if s != Sigil::Whole {
            return None;
        }
        xs.iter().enumerate().find_map(|(i, &x)| whole_problem(x).map(|m| format!("element {i}: {m}")))
    };
    match v {
        Value::Num(x) => number(*x),
        Value::Unit(x, _) => number(*x),
        Value::Vec(xs) => all(xs),
        Value::Signal(xs, _, _) => all(xs),
        Value::Mat(m) => all(m.as_slice()),
        Value::Quantity(inner, _) => problem(inner, s),
        Value::List(xs) => in_list(xs, s),
        _ => kind(),
    }
}

fn in_list(xs: &[Value], s: Sigil) -> Option<String> {
    xs.iter().enumerate().find_map(|(i, v)| problem(v, s).map(|m| format!("element {i}: {m}")))
}

/// The error of an unconverted assignment to a typed variable.
pub(crate) fn check(name: &str, v: &Value, s: Sigil) -> R<()> {
    match problem(v, s) {
        None => Ok(()),
        Some(why) => Err(refused(name, s, &why)),
    }
}

pub(crate) fn refused(name: &str, s: Sigil, why: &str) -> EvalError {
    let c = s.symbol();
    EvalError {
        msg: format!(
            "`{name}` holds {} (it was set through `{name}{c}`), and {why}; write `{name}{c} = ...` to convert",
            s.describe()
        ),
    }
}

/// One element of an indexed write into a numeric array of type `s`.
pub(crate) fn element(name: &str, x: f64, s: Sigil, convert_it: bool) -> R<f64> {
    if s == Sigil::Text {
        return Err(refused(name, s, "an element of a numeric array cannot be text"));
    }
    let x = if convert_it && s == Sigil::Whole { x.round() } else { x };
    match s {
        Sigil::Whole => match whole_problem(x) {
            None => Ok(x),
            Some(why) => Err(refused(name, s, &why)),
        },
        _ => Ok(x),
    }
}

fn parse_number(text: &str, s: Sigil) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .map_err(|_| format!("\"{text}\" is not a valid number (`{}` asks for {})", s.symbol(), s.describe()))
}

fn round_whole(x: f64) -> Result<f64, String> {
    let r = x.round();
    match whole_problem(r) {
        None => Ok(r),
        Some(why) => Err(why),
    }
}

fn numbers(xs: &[f64], s: Sigil) -> Result<Vec<f64>, String> {
    if s != Sigil::Whole {
        return Ok(xs.to_vec());
    }
    xs.iter().enumerate().map(|(i, &x)| round_whole(x).map_err(|m| format!("element {i}: {m}"))).collect()
}

fn convert_inner(v: Value, s: Sigil) -> Result<Value, String> {
    if s == Sigil::Text {
        let text = |t: String| Value::Str(t.into());
        let list = |items: Vec<Value>| Value::List(Arc::new(items));
        return Ok(match v {
            Value::Str(t) => Value::Str(t),
            Value::List(xs) => list(
                xs.iter()
                    .enumerate()
                    .map(|(i, x)| convert_inner(x.clone(), s).map_err(|m| format!("element {i}: {m}")))
                    .collect::<Result<_, _>>()?,
            ),
            Value::Vec(xs) => list(xs.iter().map(|&x| text(display_value(&Value::Num(x)))).collect()),
            Value::Mask(xs) => list(xs.iter().map(|&x| text(display_value(&Value::Bool(x)))).collect()),
            Value::Signal(..) => {
                return Err("a signal cannot become text without losing its rate; use str() for its printed form".into())
            }
            Value::Mat(_) | Value::CMat(_) => {
                return Err("there is no matrix of text; use str() for its printed form".into())
            }
            Value::CVec(xs) => list(xs.iter().map(|&c| text(display_value(&Value::Complex(c)))).collect()),
            Value::Table(_) | Value::Spectrum(..) => {
                return Err(format!("a {} cannot be converted element by element; use str()", v.type_name()))
            }
            Value::Quantity(inner, tag) => match *inner {
                // each element keeps its unit: "1.5 V"
                Value::Vec(xs) => list(
                    xs.iter()
                        .map(|&x| text(display_value(&Value::Quantity(Box::new(Value::Num(x)), tag.clone()))))
                        .collect(),
                ),
                other => text(display_value(&Value::Quantity(Box::new(other), tag))),
            },
            other => text(display_value(&other)),
        });
    }
    let scalar = |x: f64| if s == Sigil::Whole { round_whole(x) } else { Ok(x) };
    Ok(match v {
        Value::Num(x) => Value::Num(scalar(x)?),
        Value::Bool(b) => Value::Num(if b { 1.0 } else { 0.0 }),
        Value::Str(t) => Value::Num(scalar(parse_number(&t, s)?)?),
        Value::Unit(x, tag) => Value::Unit(scalar(x)?, tag),
        Value::Vec(xs) => Value::Vec(Arc::new(numbers(&xs, s)?)),
        Value::Mask(xs) => Value::Vec(Arc::new(xs.iter().map(|&b| if b { 1.0 } else { 0.0 }).collect())),
        Value::Signal(xs, fs, meta) => Value::Signal(Arc::new(numbers(&xs, s)?), fs, meta),
        Value::Mat(m) => {
            let mut out = Arc::try_unwrap(m).unwrap_or_else(|a| (*a).clone());
            if s == Sigil::Whole {
                for r in 0..out.rows() {
                    for c in 0..out.cols() {
                        let x = out.get(r, c).map_err(|e| e.to_string())?;
                        let x = round_whole(x).map_err(|m| format!("element {r},{c}: {m}"))?;
                        out.set(r, c, x).map_err(|e| e.to_string())?;
                    }
                }
            }
            Value::Mat(Arc::new(out))
        }
        Value::Quantity(inner, tag) => Value::Quantity(Box::new(convert_inner(*inner, s)?), tag),
        Value::List(xs) => Value::List(Arc::new(
            xs.iter()
                .enumerate()
                .map(|(i, x)| convert_inner(x.clone(), s).map_err(|m| format!("element {i}: {m}")))
                .collect::<Result<_, _>>()?,
        )),
        other => return Err(format!("cannot convert a {} to {}", other.type_name(), s.describe())),
    })
}

/// What a suffix does to a value. `name` is only for the message.
pub(crate) fn convert(name: Option<&str>, v: Value, s: Sigil) -> R<Value> {
    convert_inner(v, s).map_err(|why| EvalError {
        msg: match name {
            Some(n) => format!("`{n}{}`: {why}", s.symbol()),
            None => format!("`{}`: {why}", s.symbol()),
        },
    })
}

fn mixed(name: &str, has: Sigil, wanted: Sigil) -> EvalError {
    EvalError {
        msg: format!(
            "`{name}{}`: `{name}` already holds {} (it was set through `{name}{}`), and a variable cannot \
             change its type; use another name",
            wanted.symbol(),
            has.describe(),
            has.symbol()
        ),
    }
}

impl Interp {
    /// The type of the variable a READ of `name` finds.
    pub(crate) fn read_type(&self, name: &str) -> Option<Sigil> {
        if !self.typed_any {
            return None;
        }
        if self.frames.last().is_some_and(|f| f.contains_key(name)) {
            return self.frame_types.last().and_then(|t| t.get(name)).copied();
        }
        self.global_types.get(name).copied()
    }

    /// The type of the variable a plain WRITE of `name` lands in. A name a
    /// function has not bound yet becomes a new, untyped local.
    pub(crate) fn write_type(&self, name: &str) -> Option<Sigil> {
        if !self.typed_any {
            return None;
        }
        if self.frames.last().is_some_and(|f| f.contains_key(name)) {
            return self.frame_types.last().and_then(|t| t.get(name)).copied();
        }
        if !self.writes_to_global(name) {
            return None;
        }
        self.global_types.get(name).copied()
    }

    /// Fix the type of the variable `name` now reads, and of its aliases.
    pub(crate) fn set_type(&mut self, name: &str, s: Sigil) -> R<()> {
        let local = self.frames.last().is_some_and(|f| f.contains_key(name));
        if let Some(outer) = &self.frozen_types {
            if outer.contains(name) && self.read_type(name) != Some(s) {
                return e(format!(
                    "`{name}{}`: inside `parallel for` the type of an outer variable cannot be set; \
                     write `{name}{} = {name}` before the loop",
                    s.symbol(),
                    s.symbol()
                ));
            }
        }
        self.typed_any = true;
        let group = if local {
            self.frame_refs.last().and_then(|m| m.get(name)).cloned()
        } else {
            self.global_refs.get(name).cloned()
        };
        let members = match group {
            Some(g) => g.lock().unwrap().members.clone(),
            None => vec![(if local { Scope::Frame(self.frames.len() - 1) } else { Scope::Global }, name.to_string())],
        };
        for (scope, member) in members {
            match scope {
                Scope::Global => {
                    self.global_types.insert(member, s);
                }
                Scope::Frame(i) => {
                    if let Some(t) = self.frame_types.get_mut(i) {
                        t.insert(member, s);
                    }
                }
            }
        }
        Ok(())
    }

    /// `name% = v`: convert, store, and fix the type.
    pub(crate) fn assign_suffixed(&mut self, name: &str, v: Value, s: Sigil) -> R<()> {
        if let Some(has) = self.write_type(name) {
            if has != s {
                return Err(mixed(name, has, s));
            }
        }
        let v = convert(Some(name), v, s)?;
        // A write that creates the variable leaves nothing to refuse after
        // the fact; the parallel check must come before the store.
        if self.frozen_types.as_ref().is_some_and(|o| o.contains(name)) && self.write_type(name) != Some(s) {
            return self.set_type(name, s);
        }
        self.var_put(name, v);
        self.set_type(name, s)
    }

    /// `op=`, which starts from the current value, so keeps its type even
    /// when the result becomes a new local of a function.
    pub(crate) fn assign_updated(&mut self, name: &str, v: Value, suffix: Option<Sigil>) -> R<()> {
        let has = self.read_type(name);
        match (suffix, has) {
            (Some(s), Some(h)) if s != h => Err(mixed(name, h, s)),
            (Some(s), _) => {
                let v = convert(Some(name), v, s)?;
                self.var_put(name, v);
                self.set_type(name, s)
            }
            (None, Some(h)) => {
                check(name, &v, h)?;
                self.var_put(name, v);
                self.set_type(name, h)
            }
            (None, None) => self.var_set(name, v),
        }
    }

    /// Before `name[i] = ...`: the type the written elements must have, and
    /// whether the suffix asks to convert them. The elements already there
    /// are never converted behind the writer's back.
    pub(crate) fn element_type(&mut self, name: &str, suffix: Option<Sigil>) -> R<Option<(Sigil, bool)>> {
        let has = self.read_type(name);
        match (suffix, has) {
            (Some(s), Some(h)) if s != h => Err(mixed(name, h, s)),
            (Some(s), Some(_)) => Ok(Some((s, true))),
            (Some(s), None) => {
                if let Some(v) = self.var_get(name) {
                    if let Some(why) = problem(v, s) {
                        return e(format!(
                            "`{name}{c}[...]`: `{name}` is not yet {what}: {why}; convert it first with `{name}{c} = {name}`",
                            c = s.symbol(),
                            what = s.describe()
                        ));
                    }
                }
                if self.frozen_types.as_ref().is_some_and(|o| o.contains(name)) {
                    self.set_type(name, s)?;
                }
                Ok(Some((s, true)))
            }
            (None, Some(h)) => Ok(Some((h, false))),
            (None, None) => Ok(None),
        }
    }

    /// The types visible here, for a worker that starts from a flat
    /// snapshot of the variables.
    pub(crate) fn visible_types(&self) -> FastMap<String, Sigil> {
        let mut types = self.global_types.clone();
        if let (Some(frame), Some(local)) = (self.frames.last(), self.frame_types.last()) {
            for name in frame.keys() {
                match local.get(name) {
                    Some(s) => {
                        types.insert(name.clone(), *s);
                    }
                    None => {
                        types.remove(name);
                    }
                }
            }
        }
        types
    }
}
