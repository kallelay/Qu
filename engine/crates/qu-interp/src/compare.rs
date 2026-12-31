//! Do two runs of a script give the same results? For `qu compare`.
//!
//! Two ways to compute a thing round differently, so numbers agree within a
//! tolerance: `rtol` of the number itself, and a ten-thousandth of that of the
//! largest number of its array (or of its column in a matrix). The second part
//! is for a bin that should be 0 in the spectrum of a sine: it carries the
//! rounding error of the peak and has no correct digits of its own. Two whole
//! numbers that differ are no rounding, so these have to be the same.

use crate::assert_ops::{dist, elem, modulus, operand, show, Operand, Shape};
use crate::plotting::Figure;
use crate::table::Column;
use crate::{display_value, unit_tag_name, values_equal, FuncValue, Value};
use qu_core::Complex64;
use serde_json::Value as Json;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;

/// The tolerance unless the user names another one.
pub const RTOL: f64 = 1e-9;

/// What a comparison has found: nothing in it means the same.
#[derive(Debug, Default, PartialEq)]
pub struct Found {
    /// The place, and what is there: `(".b", ".b[1]: 3, was 2")`. A place names
    /// all elements of a list at once, and only the first difference in it is kept.
    pub different: Vec<(String, String)>,
    /// The place of what has no value to compare, and its kind: `(".f", "function")`.
    pub unknown: Vec<(String, &'static str)>,
}

impl Found {
    fn add(&mut self, path: &str, what: String) {
        let place = place(path);
        if !self.different.iter().any(|d| d.0 == place) {
            self.different.push((place, what));
        }
    }
    fn differs(&mut self, path: &str, new: impl std::fmt::Display, old: impl std::fmt::Display) {
        let at = if path.is_empty() { String::new() } else { format!("{path}: ") };
        self.add(path, format!("{at}{new}, was {old}"));
    }
    fn cannot(&mut self, path: &str, kind: &'static str) {
        let place = place(path);
        if !self.unknown.iter().any(|u| u.0 == place) {
            self.unknown.push((place, kind));
        }
    }
    /// Without what is at a place, or in a thing, that `other` names as different.
    pub fn without(self, other: &Found) -> Found {
        let inside = |p: &str, u: &str| p.strip_prefix(u).is_some_and(|r| r.is_empty() || r.starts_with(['.', '[']));
        let different = self.different.into_iter().filter(|d| !other.different.iter().any(|u| inside(&d.0, &u.0))).collect();
        Found { different, unknown: self.unknown }
    }
}

/// `rows[3].t` as `rows[].t`.
fn place(path: &str) -> String {
    let (mut out, mut rest) = (String::new(), path);
    while let Some(i) = rest.find('[') {
        out += &rest[..=i];
        rest = rest[i + 1..].trim_start_matches(|c: char| c.is_ascii_digit() || c == ',' || c == ' ');
    }
    out + rest
}

/// Compare the value a variable has after the new version with the old one.
pub fn values(old: &Value, new: &Value, rtol: f64) -> Found {
    let mut found = Found::default();
    walk(old, new, "", rtol, &mut found);
    found
}

fn walk(old: &Value, new: &Value, path: &str, rtol: f64, found: &mut Found) {
    let mut named = |x: &[(String, Value)], y: &[(String, Value)], what: &str| {
        let keys = |v: &[(String, Value)]| v.iter().map(|p| p.0.clone()).collect::<Vec<_>>().join(", ");
        if keys(x) != keys(y) {
            return found.differs(path, format!("a {what} of {}", keys(y)), format!("a {what} of {}", keys(x)));
        }
        x.iter().zip(y).for_each(|(p, q)| walk(&p.1, &q.1, &format!("{path}.{}", p.0), rtol, found));
    };
    match (old, new) {
        (Value::List(x), Value::List(y)) => {
            if x.len() != y.len() {
                return found.differs(path, format!("a list of {}", y.len()), format!("a list of {}", x.len()));
            }
            x.iter().zip(y.iter()).enumerate().for_each(|(i, (p, q))| walk(p, q, &format!("{path}[{i}]"), rtol, found));
        }
        (Value::Record(x), Value::Record(y)) => named(x, y, "record"),
        (Value::Dict(x), Value::Dict(y)) => named(x, y, "dict"),
        (Value::Model(x), Value::Model(y)) if x.kind == y.kind => named(&x.fields, &y.fields, "model"),
        (Value::Table(x), Value::Table(y)) => {
            if x.column_names() != y.column_names() || x.nrows() != y.nrows() {
                let size = |t: &crate::table::Table| format!("a table of {} rows with {}", t.nrows(), t.column_names().join(", "));
                return found.differs(path, size(y), size(x));
            }
            for name in x.column_names() {
                let at = format!("{path}[\"{name}\"]");
                match (x.col(name), y.col(name)) {
                    (Some(Column::Num(p)), Some(Column::Num(q))) => numbers(p, q, &at, rtol, found),
                    (Some(Column::Str(p)), Some(Column::Str(q))) => {
                        if let Some(i) = p.iter().zip(q).position(|(p, q)| !line(p, q, rtol)) {
                            found.differs(&format!("{at}[{i}]"), &q[i], &p[i]);
                        }
                    }
                    _ => found.differs(&at, "a column of another kind", "one of numbers or text"),
                }
            }
        }
        // The same samples at another rate are another signal.
        (Value::Signal(x, fx, mx), Value::Signal(y, fy, my)) => {
            if !agree(Complex64::real(*fx), Complex64::real(*fy), 0.0, rtol) {
                return found.differs(path, format!("a signal at {} Hz", crate::fmt_num(*fy)), format!("one at {} Hz", crate::fmt_num(*fx)));
            }
            let rest = |m: &crate::signal_meta::SigMeta| format!("{:?}", crate::signal_meta::SigMeta { t0: 0.0, ..m.clone() });
            if !agree(Complex64::real(mx.t0), Complex64::real(my.t0), 0.0, rtol) || rest(mx) != rest(my) {
                found.differs(&format!("{path}.metadata"), "another start time, unit, calibration, field or marker", "without this change");
            }
            numbers(x, y, path, rtol, found);
        }
        (Value::Quantity(x, tx), Value::Quantity(y, ty)) if tx == ty && matches!((&**x, &**y), (Value::Signal(..), Value::Signal(..))) => walk(x, y, path, rtol, found),
        (Value::Spectrum(x, fx, nx, kx), Value::Spectrum(y, fy, ny, ky)) => {
            if nx != ny || kx != ky || !agree(Complex64::real(*fx), Complex64::real(*fy), 0.0, rtol) {
                let what = |f: &f64, n: &usize, k: &crate::SpectrumNorm| format!("a spectrum of {n} samples at {} Hz as {}", crate::fmt_num(*f), k.name());
                return found.differs(path, what(fy, ny, ky), what(fx, nx, kx));
            }
            let bins = |v: &std::sync::Arc<Vec<Complex64>>| operand("", "", &Value::CVec(v.clone()), None).expect("numbers");
            numeric(&bins(x), &bins(y), path, rtol, found);
        }
        (Value::Circuit(x), Value::Circuit(y)) => {
            // The debug text has every value with all its digits.
            if let Some(m) = text(&format!("{x:?}"), &format!("{y:?}"), rtol) {
                found.add(path, m);
            }
        }
        (Value::Str(x), Value::Str(y)) => {
            if x != y && text(x, y, rtol).is_some() {
                found.differs(path, short(new), short(old));
            }
        }
        (Value::Func(x), Value::Func(y)) => {
            let code = |f: &FuncValue| format!("{:?} {:?} {}", f.name, f.params, f.body.as_ref().map(code_of).unwrap_or_default());
            let mut inside = Found::default();
            let kept = |f: &FuncValue| f.captured.iter().map(|p| p.0.clone()).collect::<Vec<_>>();
            if code(x) == code(y) && kept(x) == kept(y) {
                x.captured.iter().zip(&y.captured).for_each(|(p, q)| walk(&p.1, &q.1, "", rtol, &mut inside));
                if inside == Found::default() {
                    return;
                }
            }
            found.cannot(path, "function");
        }
        // `x[mask]` picks and `x[numbers]` counts, so these are not the same.
        (Value::Mask(_) | Value::Bool(_), Value::Vec(_) | Value::Num(_)) | (Value::Vec(_) | Value::Num(_), Value::Mask(_) | Value::Bool(_)) => {
            found.differs(path, kind(new), kind(old))
        }
        _ => {
            if !matches!((old, new), (Value::Signal(..), _) | (_, Value::Signal(..))) {
                if let (Ok(x), Ok(y)) = (operand("", "", old, None), operand("", "", new, None)) {
                    return numeric(&x, &y, path, rtol, found);
                }
            }
            if values_equal(old, new) {
                return;
            }
            if old.type_name() != new.type_name() {
                return found.differs(path, kind(new), kind(old));
            }
            if is_handle(old) {
                return found.cannot(path, old.type_name());
            }
            found.differs(path, short(new), short(old));
        }
    }
}

/// What a piece of code does, without the numbers of its lines.
fn code_of(code: &impl std::fmt::Debug) -> String {
    let all = format!("{code:?}");
    let mut parts = all.split("SourceLine(");
    let first = parts.next().unwrap_or("").to_string();
    parts.fold(first, |out, p| out + p.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(')').trim_start_matches(", "))
}

impl crate::Interp {
    /// The functions that the script and its imports define, and what their code
    /// is: `("f()", ...)`. Two versions with the same text do the same.
    pub fn function_codes(&self) -> std::collections::BTreeMap<String, String> {
        // `<lambda 3>` stands for one that was passed to a function.
        let written = |n: &str| n.starts_with(|c: char| c.is_alphabetic() || c == '_');
        let all = self.methods.iter().filter(|(n, _)| written(n));
        all.map(|(n, m)| (format!("{}()", n.replace("::", ".")), m.iter().map(|m| format!("{:?} {}", m.params, code_of(&m.body))).collect())).collect()
    }
}

/// What one run is watched for: the files it reads, and what it says itself in
/// an error. Another run can then be kept to the files of the first.
#[derive(Default)]
pub struct Watch {
    read: Mutex<BTreeSet<PathBuf>>,
    only: Option<BTreeSet<PathBuf>>,
    said: Mutex<String>,
}

impl Watch {
    /// For a run that may read only what this one has read.
    pub fn no_more_than(&self) -> Watch {
        Watch { only: Some(self.read.lock().unwrap().clone()), ..Default::default() }
    }
    /// `file` as the system names it. False: this run may not read it.
    pub(crate) fn reads(&self, file: &PathBuf) -> bool {
        let may = self.only.as_ref().is_none_or(|o| o.contains(file));
        self.read.lock().unwrap().insert(file.clone());
        may
    }
    pub(crate) fn says(&self, error: &str) {
        *self.said.lock().unwrap() = error.to_string();
    }
    /// Whether `error` has the text that the script gave to `error` or
    /// `assert`: it can be anything, also the text of a file.
    pub fn said(&self, error: &str) -> bool {
        let said = self.said.lock().unwrap();
        !said.trim().is_empty() && error.contains(said.trim())
    }
}

/// `a text "abc"`, for two values of different kinds.
fn kind(v: &Value) -> String {
    let (name, s) = (v.type_name(), short(v));
    if s.is_empty() || s.contains(name) { format!("a {name}") } else { format!("a {name} {s}") }
}

fn short(v: &Value) -> String {
    let s = display_value(v);
    if s.chars().count() > 60 { format!("{}...", s.chars().take(57).collect::<String>()) } else { s }
}

/// Kinds without a value of their own: two of them are never "equal".
fn is_handle(v: &Value) -> bool {
    matches!(
        v,
        Value::Func(_) | Value::Lazy(_) | Value::Model(_) | Value::Layer(_) | Value::Tensor(_) | Value::Mutex(_) | Value::Semaphore(_)
            | Value::Timer(_) | Value::File(_) | Value::Process(_) | Value::Mmap(_) | Value::Channel(_) | Value::TcpListener(_) | Value::TcpConn(_)
            | Value::Queue(_) | Value::Pool(_) | Value::UrlStream(_) | Value::Serial(_) | Value::Fifo(_) | Value::DoubleBuffer(_)
            | Value::LinkedList(_) | Value::Graph(_) | Value::Worker(_)
    )
}

/// Up to here a double has room for a fraction, so two different whole numbers
/// are not the same number rounded in two ways.
const WHOLE: f64 = 1e15;

/// `noise`: what the rounding of the numbers beside them may add.
fn agree(x: Complex64, y: Complex64, noise: f64, rtol: f64) -> bool {
    let nan = |z: Complex64| z.re.is_nan() || z.im.is_nan();
    let whole = |z: Complex64| z.re.fract() == 0.0 && z.im.fract() == 0.0 && modulus(z) < WHOLE;
    if x == y || (nan(x) && nan(y)) {
        return true;
    }
    let far = !modulus(x).is_finite() || !modulus(y).is_finite();
    !far && !(rtol <= RTOL && whole(x) && whole(y)) && dist(x, y) <= rtol * modulus(x).max(modulus(y)) + noise
}

fn numeric(old: &Operand, new: &Operand, path: &str, rtol: f64, found: &mut Found) {
    if old.shape != new.shape {
        return found.differs(path, new.shape.describe(), old.shape.describe());
    }
    if old.unit != new.unit {
        let unit = |o: &Operand| o.unit.as_ref().map(|t| format!("in {}", unit_tag_name(t))).unwrap_or_else(|| "without a unit".into());
        return found.differs(path, unit(new), unit(old));
    }
    let n = old.re.len();
    let complex = old.im.is_some() || new.im.is_some();
    // The columns of a matrix can be different things, for example times and voltages.
    let rows = match old.shape {
        Shape::Matrix(r, c) if r > 1 && c > 1 => r,
        _ => n.max(1),
    };
    for from in (0..n).step_by(rows) {
        let part = from..(from + rows).min(n);
        let size = |o: &Operand| part.clone().map(|k| modulus(elem(o, k))).filter(|m| m.is_finite()).fold(0.0, f64::max);
        let noise = if n > 1 { rtol * 1e-4 * size(old).max(size(new)) } else { 0.0 };
        if let Some(k) = part.clone().find(|k| !agree(elem(old, *k), elem(new, *k), noise, rtol)) {
            let at = format!("{path}{}", old.shape.label(k));
            // One place for the whole array.
            return found.add(path, format!("{}{}, was {}", if at.is_empty() { at } else { at + ": " }, show(elem(new, k), complex), show(elem(old, k), complex)));
        }
    }
}

fn numbers(old: &[f64], new: &[f64], path: &str, rtol: f64, found: &mut Found) {
    let v = |x: &[f64]| operand("", "", &Value::Vec(x.to_vec().into()), None).expect("numbers");
    numeric(&v(old), &v(new), path, rtol, found)
}

fn clip(s: &str) -> String {
    if s.chars().count() > 80 { format!("{}...", s.chars().take(77).collect::<String>()) } else { s.to_string() }
}

/// The lines of printed text that differ, counted from 0, and what is there.
pub fn lines(old: &str, new: &str, rtol: f64) -> Vec<(usize, String)> {
    let (x, y): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let what = |i: usize| match (x.get(i), y.get(i)) {
        (Some(p), Some(q)) => (!line(p, q, rtol)).then(|| format!("line {}: \"{}\", was \"{}\"", i + 1, clip(q), clip(p))),
        (Some(p), None) => Some(format!("line {} is missing: \"{}\"", i + 1, clip(p))),
        (None, Some(q)) => Some(format!("line {} is new: \"{}\"", i + 1, clip(q))),
        (None, None) => None,
    };
    (0..x.len().max(y.len())).filter_map(|i| what(i).map(|m| (i, m))).collect()
}

/// The first line of printed text that differs; `None`: the same.
pub fn text(old: &str, new: &str, rtol: f64) -> Option<String> {
    lines(old, new, rtol).into_iter().next().map(|l| l.1)
}

fn line(old: &str, new: &str, rtol: f64) -> bool {
    if old == new {
        return true;
    }
    // spaces beside a number may be padding for its width
    let parts = |s| pieces(s).into_iter().map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>();
    let (p, q) = (parts(old), parts(new));
    p.len() == q.len()
        && p.iter().zip(&q).all(|(a, b)| {
            a == b
                || match (a.parse::<f64>(), b.parse::<f64>()) {
                    (Ok(x), Ok(y)) => agree(Complex64::real(x), Complex64::real(y), last_digit(a).max(last_digit(b)) * 1.000001, rtol),
                    _ => false,
                }
        })
}

/// One step in the last digit of a number that was rounded for printing. Qu
/// prints 0.5 as it is, so a number with few digits has to be the same.
fn last_digit(number: &str) -> f64 {
    let (mantissa, power) = number.split_once(['e', 'E']).unwrap_or((number, "0"));
    let after = mantissa.split_once('.').map_or(0, |(_, d)| d.len());
    let digits = mantissa.trim_start_matches(['-', '+', '0', '.']).bytes().filter(u8::is_ascii_digit).count();
    if after == 0 || digits < 6 {
        return 0.0;
    }
    10f64.powi(power.parse::<i32>().unwrap_or(0) - after as i32)
}

/// A line cut into numbers and what stands between them.
fn pieces(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let (mut out, mut from, mut i) = (vec![], 0, 0);
    while i < b.len() {
        let word = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] >= 128);
        let sign = matches!(b[i], b'-' | b'+') as usize;
        if word || !(digit(i + sign) || b.get(i + sign) == Some(&b'.') && digit(i + sign + 1)) {
            i += 1;
            continue;
        }
        let start = i;
        i += sign;
        while digit(i) { i += 1 }
        if b.get(i) == Some(&b'.') && digit(i + 1) {
            i += 1;
            while digit(i) { i += 1 }
        }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            let s = matches!(b.get(i + 1), Some(b'-' | b'+')) as usize;
            if digit(i + 1 + s) {
                i += 1 + s;
                while digit(i) { i += 1 }
            }
        }
        if from < start {
            out.push(&s[from..start]);
        }
        out.push(&s[start..i]);
        from = i;
    }
    if from < s.len() {
        out.push(&s[from..]);
    }
    out
}

/// Compare what two figures show; `None`: the same.
pub fn figures(old: &Figure, new: &Figure, rtol: f64) -> Option<String> {
    match (serde_json::to_value(old), serde_json::to_value(new)) {
        (Ok(x), Ok(y)) => json(&x, &y, "", rtol),
        _ => Some("it cannot be compared".into()),
    }
}

fn json(old: &Json, new: &Json, path: &str, rtol: f64) -> Option<String> {
    let at = |p: &str| p.trim_start_matches('.').to_string();
    match (old, new) {
        (Json::Object(x), Json::Object(y)) => {
            if let Some(k) = x.keys().find(|k| !y.contains_key(*k)).or_else(|| y.keys().find(|k| !x.contains_key(*k))) {
                return Some(at(&format!("{path}.{k}")));
            }
            x.iter().find_map(|(k, v)| json(v, &y[k], &format!("{path}.{k}"), rtol))
        }
        (Json::Array(x), Json::Array(y)) => {
            if x.len() != y.len() {
                return Some(format!("{}: {} values, was {}", at(path), y.len(), x.len()));
            }
            let nums = |v: &[Json]| v.iter().map(|j| if j.is_null() { Some(f64::NAN) } else { j.as_f64() }).collect::<Option<Vec<f64>>>();
            if let (Some(p), Some(q)) = (nums(x), nums(y)) {
                let mut found = Found::default();
                numbers(&p, &q, &at(path), rtol, &mut found);
                return found.different.pop().map(|d| d.1);
            }
            x.iter().zip(y).enumerate().find_map(|(i, (p, q))| json(p, q, &format!("{path}[{i}]"), rtol))
        }
        (Json::Number(x), Json::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
            (!agree(Complex64::real(x), Complex64::real(y), 0.0, rtol)).then(|| format!("{}: {y}, was {x}", at(path)))
        }
        (Json::String(x), Json::String(y)) => text(x, y, rtol).map(|m| format!("{}: {m}", at(path))),
        _ => (old != new).then(|| at(path)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Interp;

    fn var(src: &str) -> Value {
        let mut it = Interp::new();
        it.run(&format!("v = {src}")).unwrap();
        it.get("v").unwrap().clone()
    }
    fn cmp(old: &str, new: &str) -> Found {
        values(&var(old), &var(new), RTOL)
    }
    fn told(old: &str, new: &str) -> String {
        let f = cmp(old, new);
        assert_eq!(f.different.len(), 1, "{old} / {new}: {f:?}");
        f.different[0].1.clone()
    }
    fn same(old: &str, new: &str) {
        assert_eq!(cmp(old, new), Found::default(), "{old} / {new}");
    }

    #[test]
    fn rounding_is_no_difference_and_a_wrong_number_is_one() {
        same("0.1 + 0.2", "0.3");
        // a bin that should be 0 carries the error of the largest one
        same("[1000.5, 1e-13]", "[1000.5, 5e-13]");
        assert_eq!(told("[1, 2, 3]", "[1, 2, 3.1]"), "[2]: 3.1, was 3");
        assert_eq!(told("[1, 2; 3, 4]", "[1, 2; 3, 5]"), "[1, 1]: 5, was 4");
        assert_eq!(told("[1, 2, 3]", "[1, 2]"), "a vector of 2, was a vector of 3");
        assert_eq!(told("1e-300", "2e-300"), "2e-300, was 1e-300");
        same("[1, nan]", "[1, nan]");
        for (a, b) in [("[1, nan]", "[1, 2]"), ("[1, inf]", "[1, 2]"), ("5 V", "5 A"), ("3", "\"3\""), ("[0, 1] > 0", "[0, 1]"), ("true", "1")] {
            told(a, b);
        }
    }

    #[test]
    fn a_large_number_does_not_hide_a_wrong_small_one() {
        told("[2e9, 0.5]", "[2e9, 1.5]");
        told("[5000000000, 3]", "[5000000000, 7]");
        told("12345678901", "12345678902");
        // a column of times beside one of voltages
        told("[1.7e9, 1e-6; 1.8e9, 2e-6]", "[1.7e9, 1e-6; 1.8e9, 3e-6]");
        same("[1.7e9, 1; 1.8e9, 0.1 + 0.2]", "[1.7e9, 1; 1.8e9, 0.3]");
        // a wider tolerance holds for whole numbers too
        assert_eq!(values(&var("1000"), &var("1001"), 0.01), Found::default());
    }

    #[test]
    fn records_lists_and_tables_are_followed() {
        same("{a = 1, b = [1, 2]}", "{a = 1 + 1e-15, b = [1, 2]}");
        assert_eq!(told("{a = 1, b = [1, 2]}", "{a = 1, b = [1, 3]}"), ".b[1]: 3, was 2");
        assert_eq!(told("{a = 1}", "{b = 1}"), "a record of b, was a record of a");
        assert_eq!(told("[\"x\", \"y\"]", "[\"x\", \"z\"]"), "[1]: z, was y");
        assert_eq!(told("table(t = [1, 2], u = [3, 4])", "table(t = [1, 2], u = [3, 5])"), "[\"u\"][1]: 5, was 4");
        let f = cmp("{f = x => x, rmse = 0.12}", "{f = x => 2*x, rmse = 0.98}");
        assert_eq!(f, Found { different: vec![(".rmse".into(), ".rmse: 0.98, was 0.12".into())], unknown: vec![(".f".into(), "function")] });
        assert_eq!(told("[\"a\", {t = 1}, {t = 2}]", "[\"a\", {t = 3}, {t = 4}]"), "[1].t: 3, was 1", "one place");
    }

    #[test]
    fn functions_are_the_same_when_their_code_is() {
        same("x => x + 1", "x => x+1");
        assert_eq!(cmp("x => x", "x => x + 1").unknown, [(String::new(), "function")]);
        assert_eq!(cmp("fifo(3)", "fifo(3)").unknown, [(String::new(), "fifo")]);
    }

    #[test]
    fn a_signal_and_a_spectrum_have_a_rate() {
        same("signal([1, 2.5], 100)", "signal([1, 2.5 + 1e-15], 100)");
        assert_eq!(told("signal([1, 2], 100)", "signal([1, 2], 200)"), "a signal at 200 Hz, was one at 100 Hz");
        told("signal([1, 2], 100)", "[1, 2]");
        told("signal([1, 2], 100)", "signal([1, 3], 100)");
        same("spectrum(signal(sin(0:63), 100))", "spectrum(signal(sin(0:63) * (1 + 1e-15), 100))");
        told("spectrum(signal(sin(0:63), 100))", "spectrum(signal(sin(0:63), 200))");
        told("spectrum(signal(sin(0:63), 100))", "spectrum(signal(cos(0:63), 100))");
    }

    #[test]
    fn what_changes_by_itself_can_be_left_out() {
        let (a, b, c) = ("{t = 1, x = [{k = 1, s = 4}, {k = 2, s = 5}]}", "{t = 2, x = [{k = 1, s = 4}, {k = 9, s = 5}]}", "{t = 3, x = [{k = 7, s = 4}, {k = 2, s = 6}]}");
        assert_eq!(cmp(a, c).without(&cmp(a, b)).different, [(".x[].s".to_string(), ".x[1].s: 6, was 5".to_string())]);
        assert_eq!(cmp(a, c).without(&cmp("1", "2")).different, []);
        assert_eq!(cmp("{t = 1, tt = 1}", "{t = 2, tt = 2}").without(&cmp("{t = 1}", "{t = 2}")).different.len(), 1);
    }

    #[test]
    fn a_printed_number_has_only_its_printed_digits() {
        assert_eq!(text("U = 1.23456 V", "U = 1.23457 V", RTOL), None);
        assert_eq!(text(" 9.999999 V", "10.000000 V", RTOL), None, "padding");
        assert_eq!(text("a\nb 1e-3", "a\nb 1e-3\nc", RTOL).unwrap(), "line 3 is new: \"c\"");
        assert_eq!(text("n = 5", "n = 6", RTOL).unwrap(), "line 1: \"n = 6\", was \"n = 5\"");
        for (a, b) in [("0.5", "0.4"), ("mean 2.5", "mean 2.4"), ("0.1", "0.0"), ("1e20", "2e20"), ("1e-9", "2e-9"), ("90.5 %", "90.4 %"), ("[0.1, 0.2]", "[0.2, 0.1]"),
            ("U = 1.234 V", "U = 1.235 V"), ("U = 1.23456 V", "U = 1.23458 V"), ("12345678901", "12345678902"), ("0.000001", "0.000002"), ("x1 = 2.5", "x2 = 2.5"), ("ab", "a b")] {
            assert!(text(a, b, RTOL).is_some(), "{a} / {b}");
        }
        assert_eq!(lines("a\n1\nb\n2", "a\n3\nb\n4", RTOL).iter().map(|l| l.0).collect::<Vec<_>>(), [1, 3]);
    }

    #[test]
    fn figures_are_compared_by_what_they_show() {
        let fig = |src: &str| {
            let mut it = Interp::new();
            it.run(src).unwrap();
            it.figure.clone()
        };
        let a = fig("plot([1, 2, 3], [1, 4, 9])\ntitle(\"a\")");
        assert_eq!(figures(&a, &fig("plot([1, 2, 3], [1, 4, 9.000000000000002])\ntitle(\"a\")"), RTOL), None);
        assert!(figures(&a, &fig("plot([1, 2, 3], [1, 4, 8])\ntitle(\"a\")"), RTOL).unwrap().contains("8, was 9"));
        assert!(figures(&a, &fig("plot([1, 2, 3], [1, 4, 9])\ntitle(\"b\")"), RTOL).is_some());
    }
}
