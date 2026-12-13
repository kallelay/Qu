//! Callable interpolants, v0.4.19: `pchip`, `cubic_hermite`, `cubic_spline`
//! and `interp_eval`.
//!
//! SciPy's lesson, taken literally: each constructor returns a FUNCTION you
//! call (`p = pchip(x, y)`, then `p(0.5)` or `p([0.1, 0.2])`), instead of one
//! builtin with a `method=` switch. All three are the same object underneath:
//! a piecewise cubic Hermite interpolant, i.e. the knots `x`, the values `y`
//! and a slope `d` at every knot. They differ only in how the slopes are
//! chosen (given, shape-preserving, or by C2 continuity), so one evaluator
//! serves all of them and derivatives come for free.
//!
//! The callable is an ordinary `Value::Func` whose body is the expression
//! `interp_eval(__interp, x)` and whose captured `__interp` is a record
//! `{kind, x, y, slopes, extrapolate}`. No new `Value` variant, no new call
//! mechanism: the existing lambda machinery does the calling.
//!
//! `interp1` is untouched and keeps its own methods (`"spline"` there is the
//! NATURAL cubic spline; `cubic_spline` here defaults to SciPy's not-a-knot).

use crate::{arg_get, e, style_entry, EvalError, FuncValue, Value, R};
use qu_syntax::{parse_expr, FnBody, Param};
use std::sync::Arc;

pub const NAMES: &[&str] = &["cubic_hermite", "cubic_spline", "interp_eval", "pchip"];

/// Piecewise cubic Hermite data: knots, values, node slopes.
struct Pw {
    x: Vec<f64>,
    y: Vec<f64>,
    d: Vec<f64>,
    extrapolate: bool,
}

fn fail<T>(f: &str, msg: impl std::fmt::Display) -> R<T> {
    e(format!("{f}: {msg}"))
}

fn vec_arg(f: &str, name: &str, v: Option<&Value>, sig: &str) -> R<Vec<f64>> {
    match v {
        None => fail(f, format!("missing argument `{name}` -- {sig}")),
        Some(Value::Vec(xs)) => Ok(xs.to_vec()),
        Some(other) => fail(f, format!("{name} must be a vector of numbers, found {}", other.type_name())),
    }
}

fn check_nodes(f: &str, x: &[f64], y: &[f64]) -> R<()> {
    if x.len() < 2 {
        return fail(f, format!("needs at least 2 points, got {}", x.len()));
    }
    if y.len() != x.len() {
        return fail(f, format!("x has {} points but y has {}", x.len(), y.len()));
    }
    if x.iter().chain(y.iter()).any(|v| !v.is_finite()) {
        return fail(f, "x and y must be finite (no NaN or infinity)");
    }
    if let Some(i) = x.windows(2).position(|w| !(w[1] > w[0])) {
        return fail(f, format!("x must be strictly increasing, but x[{}] = {} is not below x[{}] = {}", i, x[i], i + 1, x[i + 1]));
    }
    Ok(())
}

fn sgn(v: f64) -> i8 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

/// Fritsch-Carlson shape-preserving slopes, with SciPy's end formula.
fn pchip_slopes(x: &[f64], y: &[f64]) -> Vec<f64> {
    let n = x.len();
    let h: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let del: Vec<f64> = (0..n - 1).map(|i| (y[i + 1] - y[i]) / h[i]).collect();
    if n == 2 {
        return vec![del[0]; 2];
    }
    let mut d = vec![0.0; n];
    for k in 1..n - 1 {
        if del[k - 1] * del[k] > 0.0 {
            let w1 = 2.0 * h[k] + h[k - 1];
            let w2 = h[k] + 2.0 * h[k - 1];
            d[k] = (w1 + w2) / (w1 / del[k - 1] + w2 / del[k]);
        }
    }
    let edge = |h0: f64, h1: f64, d0: f64, d1: f64| -> f64 {
        let s = ((2.0 * h0 + h1) * d0 - h0 * d1) / (h0 + h1);
        if sgn(s) != sgn(d0) {
            0.0
        } else if sgn(d0) != sgn(d1) && s.abs() > 3.0 * d0.abs() {
            3.0 * d0
        } else {
            s
        }
    };
    d[0] = edge(h[0], h[1], del[0], del[1]);
    d[n - 1] = edge(h[n - 2], h[n - 3], del[n - 2], del[n - 3]);
    d
}

#[derive(Clone, Copy, PartialEq)]
enum Bc {
    NotAKnot,
    Natural,
    Clamped(f64, f64),
}

/// Slopes of the C2 cubic spline through the points, by the standard
/// tridiagonal system in the slopes (Thomas algorithm).
fn spline_slopes(x: &[f64], y: &[f64], bc: Bc) -> Vec<f64> {
    let n = x.len();
    let h: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let del: Vec<f64> = (0..n - 1).map(|i| (y[i + 1] - y[i]) / h[i]).collect();
    if n == 2 {
        return match bc {
            Bc::Clamped(a, b) => vec![a, b],
            _ => vec![del[0]; 2],
        };
    }
    if n == 3 && bc == Bc::NotAKnot {
        // Not-a-knot through three points is the parabola through them.
        let c = (del[1] - del[0]) / (x[2] - x[0]);
        return (0..3).map(|i| del[0] + c * (2.0 * x[i] - x[0] - x[1])).collect();
    }
    let mut sub = vec![0.0; n];
    let mut diag = vec![0.0; n];
    let mut sup = vec![0.0; n];
    let mut rhs = vec![0.0; n];
    for i in 1..n - 1 {
        sub[i] = h[i];
        diag[i] = 2.0 * (h[i - 1] + h[i]);
        sup[i] = h[i - 1];
        rhs[i] = 3.0 * (h[i] * del[i - 1] + h[i - 1] * del[i]);
    }
    match bc {
        Bc::Natural => {
            diag[0] = 2.0;
            sup[0] = 1.0;
            rhs[0] = 3.0 * del[0];
            sub[n - 1] = 1.0;
            diag[n - 1] = 2.0;
            rhs[n - 1] = 3.0 * del[n - 2];
        }
        Bc::Clamped(a, b) => {
            diag[0] = 1.0;
            rhs[0] = a;
            diag[n - 1] = 1.0;
            rhs[n - 1] = b;
        }
        Bc::NotAKnot => {
            let d = x[2] - x[0];
            diag[0] = h[1];
            sup[0] = d;
            rhs[0] = ((h[0] + 2.0 * d) * h[1] * del[0] + h[0] * h[0] * del[1]) / d;
            let d = x[n - 1] - x[n - 3];
            sub[n - 1] = d;
            diag[n - 1] = h[n - 3];
            rhs[n - 1] = (h[n - 2] * h[n - 2] * del[n - 3] + (2.0 * d + h[n - 2]) * h[n - 3] * del[n - 2]) / d;
        }
    }
    // Thomas algorithm.
    for i in 1..n {
        let m = sub[i] / diag[i - 1];
        diag[i] -= m * sup[i - 1];
        rhs[i] -= m * rhs[i - 1];
    }
    let mut d = vec![0.0; n];
    d[n - 1] = rhs[n - 1] / diag[n - 1];
    for i in (0..n - 1).rev() {
        d[i] = (rhs[i] - sup[i] * d[i + 1]) / diag[i];
    }
    d
}

/// The `deriv`-th derivative of the interpolant at `q`. Outside the knots the
/// end interval's cubic continues (or NaN when `extrapolate` is off).
fn eval_one(p: &Pw, q: f64, deriv: usize) -> f64 {
    let n = p.x.len();
    if q.is_nan() || (!p.extrapolate && (q < p.x[0] || q > p.x[n - 1])) {
        return f64::NAN;
    }
    let i = p.x.partition_point(|&v| v <= q).saturating_sub(1).min(n - 2);
    let h = p.x[i + 1] - p.x[i];
    let del = (p.y[i + 1] - p.y[i]) / h;
    let c0 = p.y[i];
    let c1 = p.d[i];
    let c2 = (3.0 * del - 2.0 * p.d[i] - p.d[i + 1]) / h;
    let c3 = (p.d[i] + p.d[i + 1] - 2.0 * del) / (h * h);
    let u = q - p.x[i];
    match deriv {
        0 => c0 + u * (c1 + u * (c2 + u * c3)),
        1 => c1 + u * (2.0 * c2 + u * 3.0 * c3),
        2 => 2.0 * c2 + 6.0 * c3 * u,
        3 => 6.0 * c3,
        _ => 0.0,
    }
}

fn record(kind: &str, p: &Pw) -> Value {
    Value::Record(Arc::new(vec![
        ("kind".to_string(), Value::Str(kind.to_string().into())),
        ("x".to_string(), Value::Vec(Arc::new(p.x.clone()))),
        ("y".to_string(), Value::Vec(Arc::new(p.y.clone()))),
        ("slopes".to_string(), Value::Vec(Arc::new(p.d.clone()))),
        ("extrapolate".to_string(), Value::Bool(p.extrapolate)),
    ]))
}

fn callable(kind: &str, p: &Pw) -> R<Value> {
    let body = parse_expr("interp_eval(__interp, x)")
        .map_err(|err| EvalError { msg: format!("{kind}: internal error building the callable: {err:?}") })?;
    Ok(Value::Func(Arc::new(FuncValue {
        name: None,
        params: vec![Param { name: "x".to_string(), ty: None, default: None, suffix: None }],
        body: Some(FnBody::Expr(Box::new(body))),
        captured: vec![("__interp".to_string(), record(kind, p))],
    })))
}

fn from_record(f: &str, v: &Value) -> R<Pw> {
    let Value::Record(fields) = v else {
        return fail(f, format!("expected an interpolant made by pchip, cubic_hermite or cubic_spline, found {}", v.type_name()));
    };
    let get = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, v)| v);
    let vec_of = |k: &str| match get(k) {
        Some(Value::Vec(xs)) => Ok(xs.to_vec()),
        _ => fail(f, format!("that record is not an interpolant (no vector field `{k}`)")),
    };
    Ok(Pw {
        x: vec_of("x")?,
        y: vec_of("y")?,
        d: vec_of("slopes")?,
        extrapolate: !matches!(get("extrapolate"), Some(Value::Bool(false))),
    })
}

fn extrapolate_flag(f: &str, style: &[(String, Value)]) -> R<bool> {
    match style_entry(style, "extrapolate") {
        None => Ok(true),
        Some((_, Value::Bool(b))) => Ok(*b),
        Some((_, other)) => fail(f, format!("extrapolate must be true or false, found {}", other.type_name())),
    }
}

pub fn call(f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    match f {
        "pchip" => {
            let sig = "pchip(x, y, [extrapolate=true])";
            let x = vec_arg(f, "x", arg_get(args, 0), sig)?;
            let y = vec_arg(f, "y", arg_get(args, 1), sig)?;
            check_nodes(f, &x, &y)?;
            let extrapolate = extrapolate_flag(f, style)?;
            let d = pchip_slopes(&x, &y);
            callable(f, &Pw { x, y, d, extrapolate })
        }
        "cubic_hermite" => {
            let sig = "cubic_hermite(x, y, dydx, [extrapolate=true])";
            let x = vec_arg(f, "x", arg_get(args, 0), sig)?;
            let y = vec_arg(f, "y", arg_get(args, 1), sig)?;
            let d = vec_arg(f, "dydx", arg_get(args, 2), sig)?;
            check_nodes(f, &x, &y)?;
            if d.len() != x.len() {
                return fail(f, format!("dydx has {} slopes but x has {} points", d.len(), x.len()));
            }
            if d.iter().any(|v| !v.is_finite()) {
                return fail(f, "dydx must be finite");
            }
            let extrapolate = extrapolate_flag(f, style)?;
            callable(f, &Pw { x, y, d, extrapolate })
        }
        "cubic_spline" => {
            let sig = "cubic_spline(x, y, [bc=\"not-a-knot\"|\"natural\"|\"clamped\"], [slopes=[s0, s1]], [extrapolate=true])";
            let x = vec_arg(f, "x", arg_get(args, 0), sig)?;
            let y = vec_arg(f, "y", arg_get(args, 1), sig)?;
            check_nodes(f, &x, &y)?;
            let extrapolate = extrapolate_flag(f, style)?;
            let bc_name = match style_entry(style, "bc") {
                None => "not-a-knot".to_string(),
                Some((_, Value::Str(s))) => s.to_string(),
                Some((_, other)) => return fail(f, format!("bc must be a string, found {}", other.type_name())),
            };
            let slopes = match style_entry(style, "slopes") {
                None => None,
                Some((_, Value::Vec(s))) if s.len() == 2 && s.iter().all(|v| v.is_finite()) => Some((s[0], s[1])),
                Some(_) => return fail(f, "slopes must be a vector of two finite numbers, [slope at x[0], slope at x[end]]"),
            };
            let bc = match (bc_name.as_str(), slopes) {
                ("not-a-knot", None) => Bc::NotAKnot,
                ("natural", None) => Bc::Natural,
                ("clamped", Some((a, b))) => Bc::Clamped(a, b),
                ("clamped", None) => return fail(f, "bc=\"clamped\" needs the end slopes, slopes=[s0, s1]"),
                ("not-a-knot" | "natural", Some(_)) => {
                    return fail(f, format!("slopes= only applies to bc=\"clamped\", not bc=\"{bc_name}\""))
                }
                (other, _) => {
                    return fail(f, format!("unknown bc \"{other}\" -- use \"not-a-knot\" (default), \"natural\" or \"clamped\""))
                }
            };
            let d = spline_slopes(&x, &y, bc);
            callable(f, &Pw { x, y, d, extrapolate })
        }
        "interp_eval" => {
            let sig = "interp_eval(interpolant, xq, [deriv=0])";
            let obj = match arg_get(args, 0) {
                Some(Value::Func(fv)) => match fv.captured.iter().find(|(k, _)| k == "__interp") {
                    Some((_, rec)) => rec.clone(),
                    None => return fail(f, "that function is not an interpolant made by pchip, cubic_hermite or cubic_spline"),
                },
                Some(other) => other.clone(),
                None => return fail(f, format!("missing the interpolant -- {sig}")),
            };
            let p = from_record(f, &obj)?;
            let deriv = match style_entry(style, "deriv") {
                None => 0usize,
                Some((_, Value::Num(n))) if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 => *n as usize,
                Some(_) => return fail(f, "deriv must be a non-negative whole number (0 = the value, 1 = slope, 2, 3)"),
            };
            match arg_get(args, 1) {
                Some(Value::Num(q)) => Ok(Value::Num(eval_one(&p, *q, deriv))),
                Some(Value::Vec(qs)) => Ok(Value::Vec(Arc::new(qs.iter().map(|q| eval_one(&p, *q, deriv)).collect()))),
                Some(other) => fail(f, format!("the query must be a number or a vector, found {}", other.type_name())),
                None => fail(f, format!("missing the query points -- {sig}")),
            }
        }
        other => fail(other, "not an interpolation builtin"),
    }
}
