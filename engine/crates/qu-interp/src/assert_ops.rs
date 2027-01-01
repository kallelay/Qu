//! `assert`, `assert_close` and `assert_equal` (v0.4.46).
//!
//! All three raise an error whose message starts with `assertion failed`;
//! `classify_error_kind` in `lib.rs` turns that into `e.type == "AssertionError"`
//! for `try`/`catch`. A failing check says what differed, not just that
//! something did: the condition's own text, the first differing element, the
//! largest errors and the tolerances in force.

use crate::{display_value, e, fmt_num, mark_arg_read, style_entry, unit_tag_name, values_equal, UnitTag, Value, R};
use qu_core::Complex64;

/// What `assert <cond>` makes of the value of `cond`: only true or false.
/// Never truthiness -- `assert 1` and `assert n` (a count) are mistakes, and
/// a mask is the classic one (`assert x > 0` on a vector).
pub(crate) fn check_condition(v: &Value, text: &str) -> R<bool> {
    match v {
        Value::Bool(b) => Ok(*b),
        Value::Mask(m) => e(format!(
            "assert needs true or false, found a mask of {} elements (from `{text}`): use all(...) if every element must hold, or any(...) if one is enough",
            m.len()
        )),
        other => {
            let shown = display_value(other);
            let shown = if shown.chars().count() > 40 { format!("{}...", shown.chars().take(40).collect::<String>()) } else { shown };
            e(format!(
                "assert needs true or false, found {} {} (from `{text}`): write a comparison such as `{text} != 0` if that is what you mean",
                other.type_name(),
                shown
            ))
        }
    }
}

/// The message of a failed `assert`.
pub(crate) fn failure(text: &str, message: Option<String>) -> String {
    match message {
        Some(m) => format!("assertion failed: {text} -- {m}"),
        None => format!("assertion failed: {text}"),
    }
}

fn user_message(style: &[(String, Value)]) -> R<Option<String>> {
    match style_entry(style, "message") {
        None => Ok(None),
        Some((_, Value::Str(s))) => Ok(Some(s.to_string())),
        Some((_, other)) => e(format!("message= must be text, found {}", other.type_name())),
    }
}

fn with_message(mut msg: String, user: Option<String>) -> String {
    if let Some(m) = user {
        msg.push_str(" -- ");
        msg.push_str(&m);
    }
    msg
}

// ---------------------------------------------------------------- assert_close

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Shape {
    Scalar,
    Vector(usize),
    Matrix(usize, usize),
}

impl Shape {
    pub(crate) fn describe(self) -> String {
        match self {
            Shape::Scalar => "a single number".to_string(),
            Shape::Vector(n) => format!("a vector of {n}"),
            Shape::Matrix(r, c) => format!("a {r}x{c} matrix"),
        }
    }
    pub(crate) fn label(self, k: usize) -> String {
        match self {
            Shape::Scalar => String::new(),
            Shape::Vector(_) => format!("[{k}]"),
            Shape::Matrix(r, _) => format!("[{}, {}]", k % r.max(1), k / r.max(1)),
        }
    }
}

pub(crate) struct Operand {
    pub(crate) re: Vec<f64>,
    pub(crate) im: Option<Vec<f64>>,
    pub(crate) shape: Shape,
    pub(crate) unit: Option<UnitTag>,
}

pub(crate) fn operand(who: &str, side: &str, v: &Value, unit: Option<UnitTag>) -> R<Operand> {
    let real = |re: Vec<f64>, shape| Operand { re, im: None, shape, unit };
    let cplx = |z: &[Complex64], shape| Operand {
        re: z.iter().map(|c| c.re).collect(),
        im: Some(z.iter().map(|c| c.im).collect()),
        shape,
        unit,
    };
    Ok(match v {
        Value::Num(x) => real(vec![*x], Shape::Scalar),
        Value::Unit(x, tag) => {
            if unit.is_some() {
                return e(format!("{who}: {side} has a unit inside a unit"));
            }
            Operand { re: vec![*x], im: None, shape: Shape::Scalar, unit: Some(*tag) }
        }
        Value::Quantity(inner, tag) => return operand(who, side, inner, Some(*tag)),
        Value::Complex(c) => cplx(&[*c], Shape::Scalar),
        Value::Vec(xs) => real(xs.to_vec(), Shape::Vector(xs.len())),
        Value::Signal(xs, _, _) => real(xs.to_vec(), Shape::Vector(xs.len())),
        Value::CVec(zs) => cplx(zs, Shape::Vector(zs.len())),
        Value::Mat(m) => {
            let (r, c) = m.shape();
            real(m.as_slice().to_vec(), if m.is_scalar() { Shape::Scalar } else { Shape::Matrix(r, c) })
        }
        Value::CMat(m) => {
            let (r, c) = m.shape();
            cplx(m.as_slice(), if m.is_scalar() { Shape::Scalar } else { Shape::Matrix(r, c) })
        }
        other => {
            return e(format!(
                "{who}: {side} is {}, but assert_close compares numbers, vectors, matrices, complex values and values with units -- use assert_equal for exact comparison of anything else",
                other.type_name()
            ))
        }
    })
}

fn tolerance(style: &[(String, Value)], key: &str, default: f64) -> R<f64> {
    match style_entry(style, key) {
        None => Ok(default),
        Some((_, v)) => {
            let x = match v {
                Value::Num(x) => *x,
                other => return e(format!("assert_close: {key}= must be a number, found {}", other.type_name())),
            };
            if !(x >= 0.0) || x.is_nan() {
                return e(format!("assert_close: {key}= must be 0 or more, found {}", fmt_num(x)));
            }
            Ok(x)
        }
    }
}

fn sci(x: f64) -> String {
    if x == 0.0 {
        "0".to_string()
    } else if x.is_finite() && (1e-3..1e6).contains(&x.abs()) {
        let s = format!("{x:.4}");
        let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        s
    } else {
        let s = format!("{x:.3e}");
        match s.split_once('e') {
            Some((m, ex)) if m.contains('.') => format!("{}e{ex}", m.trim_end_matches('0').trim_end_matches('.')),
            _ => s,
        }
    }
}

pub(crate) fn dist(x: Complex64, y: Complex64) -> f64 {
    (x.re - y.re).hypot(x.im - y.im)
}

pub(crate) fn modulus(x: Complex64) -> f64 {
    x.re.hypot(x.im)
}

pub(crate) fn elem(o: &Operand, k: usize) -> Complex64 {
    Complex64::new(o.re[k], o.im.as_ref().map(|v| v[k]).unwrap_or(0.0))
}

pub(crate) fn show(c: Complex64, complex: bool) -> String {
    if complex {
        let sign = if c.im < 0.0 || (c.im == 0.0 && c.im.is_sign_negative()) { '-' } else { '+' };
        format!("{} {sign} {}i", fmt_num(c.re), fmt_num(c.im.abs()))
    } else {
        fmt_num(c.re)
    }
}

pub(crate) fn assert_close(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    mark_arg_read(0);
    mark_arg_read(1);
    let (Some(a), Some(b)) = (args.first(), args.get(1)) else {
        return e("assert_close(a, b, rtol=1e-9, atol=0) needs two values to compare");
    };
    let rtol = tolerance(style, "rtol", 1e-9)?;
    let atol = tolerance(style, "atol", 0.0)?;
    let equal_nan = match style_entry(style, "equal_nan") {
        None => false,
        Some((_, Value::Bool(x))) => *x,
        Some((_, other)) => return e(format!("assert_close: equal_nan= must be true or false, found {}", other.type_name())),
    };
    let user = user_message(style)?;
    let who = "assert_close";
    let oa = operand(who, "the first value", a, None)?;
    let ob = operand(who, "the second value", b, None)?;
    match (&oa.unit, &ob.unit) {
        (None, None) => {}
        (Some(x), Some(y)) if x == y => {}
        (Some(x), Some(y)) => {
            return e(format!(
                "{who}: the values are in different units ({} and {}); convert one first, for example with `in`",
                unit_tag_name(x),
                unit_tag_name(y)
            ))
        }
        (Some(x), None) | (None, Some(x)) => {
            return e(format!(
                "{who}: only one of the values has a unit ({}); give both the same unit or neither",
                unit_tag_name(x)
            ))
        }
    }
    if oa.shape != ob.shape {
        return e(format!(
            "{who}: shapes differ: the first value is {} and the second is {}",
            oa.shape.describe(),
            ob.shape.describe()
        ));
    }
    let complex = oa.im.is_some() || ob.im.is_some();
    let unit_s = oa.unit.as_ref().map(|t| format!(" {}", unit_tag_name(t))).unwrap_or_default();
    let n = oa.re.len();
    let mut bad = 0usize;
    let mut first: Option<usize> = None;
    let mut max_abs = 0.0f64;
    let mut max_abs_at = 0usize;
    let mut max_rel = 0.0f64;
    for k in 0..n {
        let x = elem(&oa, k);
        let y = elem(&ob, k);
        let x_nan = x.re.is_nan() || x.im.is_nan();
        let y_nan = y.re.is_nan() || y.im.is_nan();
        let ok = if x_nan || y_nan {
            equal_nan && x_nan && y_nan
        } else if x.re == y.re && x.im == y.im {
            true
        } else if !dist(x, y).is_finite() || !modulus(x).is_finite() || !modulus(y).is_finite() {
            false
        } else {
            dist(x, y) <= atol + rtol * modulus(y)
        };
        if !(x_nan || y_nan) {
            let d = dist(x, y);
            if d.is_finite() || !(x.re == y.re && x.im == y.im) {
                let rel = if modulus(y) > 0.0 { d / modulus(y) } else if d > 0.0 { f64::INFINITY } else { 0.0 };
                if d > max_abs || (d.is_infinite() && !max_abs.is_infinite()) {
                    max_abs = d;
                    max_abs_at = k;
                }
                if rel > max_rel {
                    max_rel = rel;
                }
            }
        }
        if !ok {
            bad += 1;
            if first.is_none() {
                first = Some(k);
            }
        }
    }
    let Some(k) = first else { return Ok(Value::Nothing) };
    let (x, y) = (elem(&oa, k), elem(&ob, k));
    let tol = format!("rtol={}, atol={}", sci(rtol), sci(atol));
    let mut msg = String::from("assertion failed: assert_close: ");
    if oa.shape == Shape::Scalar {
        if x.re.is_nan() || x.im.is_nan() || y.re.is_nan() || y.im.is_nan() {
            msg.push_str(&format!(
                "{}{unit_s} vs {}{unit_s}: NaN never equals NaN (pass equal_nan=true to allow it)",
                show(x, complex),
                show(y, complex)
            ));
        } else {
            msg.push_str(&format!(
                "{}{unit_s} vs {}{unit_s} differ by {} (relative {}), more than the tolerance allows ({tol})",
                show(x, complex),
                show(y, complex),
                sci(dist(x, y)),
                sci(max_rel)
            ));
        }
    } else {
        msg.push_str(&format!(
            "{bad} of {n} elements differ beyond the tolerance ({tol}); first at {}: {}{unit_s} vs {}{unit_s}",
            oa.shape.label(k),
            show(x, complex),
            show(y, complex)
        ));
        if x.re.is_nan() || x.im.is_nan() || y.re.is_nan() || y.im.is_nan() {
            msg.push_str(" (NaN never equals NaN; pass equal_nan=true to allow it)");
        }
        msg.push_str(&format!(
            "; max abs error {} at {}, max rel error {}",
            sci(max_abs),
            oa.shape.label(max_abs_at),
            sci(max_rel)
        ));
    }
    e(with_message(msg, user))
}

// ---------------------------------------------------------------- assert_equal

fn clip(s: String) -> String {
    if s.chars().count() > 60 {
        format!("{}...", s.chars().take(57).collect::<String>())
    } else {
        s
    }
}

fn quoted(v: &Value) -> String {
    match v {
        Value::Str(s) => clip(format!("\"{s}\"")),
        other => clip(display_value(other)),
    }
}

fn at(path: &str) -> String {
    if path.is_empty() {
        String::new()
    } else {
        format!("at {path}: ")
    }
}

/// Say where `a` and `b` first differ. Only called when they do.
fn describe(a: &Value, b: &Value, path: &str) -> String {
    match (a, b) {
        (Value::List(x), Value::List(y)) => {
            if x.len() != y.len() {
                return format!("{}lists have different lengths: {} vs {}", at(path), x.len(), y.len());
            }
            for (i, (p, q)) in x.iter().zip(y.iter()).enumerate() {
                if !values_equal(p, q) {
                    return describe(p, q, &format!("{path}[{i}]"));
                }
            }
            format!("{}lists differ", at(path))
        }
        (Value::Record(x), Value::Record(y)) => {
            let kx: Vec<&str> = x.iter().map(|p| p.0.as_str()).collect();
            let ky: Vec<&str> = y.iter().map(|p| p.0.as_str()).collect();
            if kx != ky {
                return format!("{}records have different fields: [{}] vs [{}]", at(path), kx.join(", "), ky.join(", "));
            }
            for (p, q) in x.iter().zip(y.iter()) {
                if !values_equal(&p.1, &q.1) {
                    return describe(&p.1, &q.1, &format!("{path}.{}", p.0));
                }
            }
            format!("{}records differ", at(path))
        }
        (Value::Dict(x), Value::Dict(y)) => {
            let kx: Vec<&str> = x.iter().map(|p| p.0.as_str()).collect();
            let ky: Vec<&str> = y.iter().map(|p| p.0.as_str()).collect();
            if kx != ky {
                return format!("{}dicts have different keys: [{}] vs [{}]", at(path), kx.join(", "), ky.join(", "));
            }
            for (p, q) in x.iter().zip(y.iter()) {
                if !values_equal(&p.1, &q.1) {
                    return describe(&p.1, &q.1, &format!("{path}[\"{}\"]", p.0));
                }
            }
            format!("{}dicts differ", at(path))
        }
        (Value::Vec(x), Value::Vec(y)) => {
            if x.len() != y.len() {
                return format!("{}vectors have different lengths: {} vs {}", at(path), x.len(), y.len());
            }
            match x.iter().zip(y.iter()).position(|(p, q)| p != q) {
                Some(i) => format!("{}first difference at [{i}]: {} vs {}", at(path), fmt_num(x[i]), fmt_num(y[i])),
                None => format!("{}vectors differ", at(path)),
            }
        }
        (Value::Mat(x), Value::Mat(y)) => {
            if x.shape() != y.shape() {
                let (r, c) = x.shape();
                let (r2, c2) = y.shape();
                return format!("{}matrices have different shapes: {r}x{c} vs {r2}x{c2}", at(path));
            }
            let r = x.shape().0.max(1);
            match x.as_slice().iter().zip(y.as_slice().iter()).position(|(p, q)| p != q) {
                Some(k) => format!(
                    "{}first difference at [{}, {}]: {} vs {}",
                    at(path),
                    k % r,
                    k / r,
                    fmt_num(x.as_slice()[k]),
                    fmt_num(y.as_slice()[k])
                ),
                None => format!("{}matrices differ", at(path)),
            }
        }
        (Value::Table(x), Value::Table(y)) => {
            let (cx, cy) = (x.column_names(), y.column_names());
            if cx != cy {
                return format!("{}tables have different columns: [{}] vs [{}]", at(path), cx.join(", "), cy.join(", "));
            }
            if x.nrows() != y.nrows() {
                return format!("{}tables have different row counts: {} vs {}", at(path), x.nrows(), y.nrows());
            }
            for r in 0..x.nrows() {
                let (rx, ry) = (x.row_values(r), y.row_values(r));
                for (p, q) in rx.iter().zip(ry.iter()) {
                    if p.1 != q.1 {
                        let show = |c: &crate::table::Cell| match c {
                            crate::table::Cell::Num(n) => fmt_num(*n),
                            crate::table::Cell::Bool(b) => b.to_string(),
                            crate::table::Cell::Str(s) => format!("\"{s}\""),
                        };
                        return format!("{}first difference in column `{}`, row {r}: {} vs {}", at(path), p.0, show(&p.1), show(&q.1));
                    }
                }
            }
            format!("{}tables differ (for example in their designated index column)", at(path))
        }
        (Value::Str(x), Value::Str(y)) => {
            let (xs, ys): (Vec<char>, Vec<char>) = (x.chars().collect(), y.chars().collect());
            let i = xs.iter().zip(ys.iter()).position(|(p, q)| p != q).unwrap_or(xs.len().min(ys.len()));
            format!(
                "{}strings differ at character {i} (lengths {} and {}): {} vs {}",
                at(path),
                xs.len(),
                ys.len(),
                quoted(a),
                quoted(b)
            )
        }
        _ if a.type_name() != b.type_name() => format!(
            "{}{} {} vs {} {}",
            at(path),
            a.type_name(),
            quoted(a),
            b.type_name(),
            quoted(b)
        ),
        _ => format!("{}{} vs {}", at(path), quoted(a), quoted(b)),
    }
}

pub(crate) fn assert_equal(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    mark_arg_read(0);
    mark_arg_read(1);
    let (Some(a), Some(b)) = (args.first(), args.get(1)) else {
        return e("assert_equal(a, b) needs two values to compare");
    };
    let user = user_message(style)?;
    if values_equal(a, b) {
        return Ok(Value::Nothing);
    }
    e(with_message(format!("assertion failed: assert_equal: {}", describe(a, b, "")), user))
}
