//! `and`/`or`/`not` on arrays, and the bit operators `|` `&` `xor` `<<`
//! `>>` (v0.4.28).
//!
//! Before v0.4.28 `[true,false] or [false,false]` answered one `true` (each
//! side was reduced to its truthiness first), and `s[a or b]` then picked
//! sample 1. Arrays now combine element by element, with the shape and length
//! rules `>` has.
//!
//! Two families, one broadcasting rule:
//!
//!   * LOGICAL (`and`, `or`, `not`, and the builtins `nand`, `nor`): every
//!     element is read as true/false (non-zero is true), the answer is
//!     boolean.
//!   * BIT (`|`, `&`, `xor`, `<<`, `>>`): on whole numbers they work on the
//!     two's-complement bits; on booleans they are logical. Anything that is
//!     not a whole number is an error, never truncated.
//!
//! Result shape: a matrix operand gives a 0/1 matrix (as a matrix comparison
//! does), a flat array gives a mask (or numbers, for bit arithmetic), two
//! single values give a single value.

use crate::{as_condition, e, matrix_ew, signal_meta::{self, SigMeta}, truthy, untensor, SpectrumNorm, Value, R};
use std::sync::Arc;

/// Largest magnitude at which every whole number is exact in an `f64`, the
/// only number type Qu has.
const EXACT: i64 = 1 << 53;

/// Whether `v` holds many values, so that `and`/`or`/`not` go element by
/// element instead of asking for its single truth.
pub(crate) fn is_array(v: &Value) -> bool {
    match v {
        Value::Vec(_) | Value::Mask(_) | Value::Mat(_) | Value::Signal(..) | Value::CVec(_) | Value::CMat(_) => true,
        Value::Spectrum(..) => true,
        Value::Quantity(inner, _) => is_array(inner),
        Value::Tensor(t) => is_array(&t.value),
        _ => false,
    }
}

struct Operand {
    /// `Num`, `Vec` or `Mat`.
    data: Value,
    boolean: bool,
    signal: Option<(f64, Arc<SigMeta>)>,
}

impl Operand {
    fn plain(data: Value, boolean: bool) -> Operand {
        Operand { data, boolean, signal: None }
    }

    fn is_array(&self) -> bool {
        !matches!(self.data, Value::Num(_))
    }

    fn values(&self) -> &[f64] {
        match &self.data {
            Value::Num(x) => std::slice::from_ref(x),
            Value::Vec(xs) => xs,
            Value::Mat(m) => m.as_slice(),
            _ => &[],
        }
    }
}

/// `v` as bits-capable data, or `None` for a type that has no elements to
/// combine (a string, a record, a unit quantity, a complex value, ...).
fn operand(v: &Value) -> Option<Operand> {
    let flags = |bits: &[bool]| Value::Vec(Arc::new(bits.iter().map(|&b| b as u8 as f64).collect()));
    Some(match v {
        Value::Bool(b) => Operand::plain(Value::Num(*b as u8 as f64), true),
        Value::Num(_) | Value::Vec(_) | Value::Mat(_) => Operand::plain(v.clone(), false),
        Value::Mask(m) => Operand::plain(flags(m), true),
        Value::Signal(xs, fs, m) => Operand {
            data: Value::Vec(Arc::new(xs.to_vec())),
            boolean: false,
            signal: Some((*fs, m.clone())),
        },
        Value::Spectrum(xs, _, _, SpectrumNorm::Density) => {
            Operand::plain(Value::Vec(Arc::new(xs.iter().map(|c| c.re).collect())), false)
        }
        _ => return None,
    })
}

/// Two signals must share a rate and a start, exactly as arithmetic and
/// comparisons require.
fn same_time_axis(a: &Operand, b: &Operand) -> R<()> {
    if let (Some((fa, ma)), Some((fb, mb))) = (&a.signal, &b.signal) {
        if (fa - fb).abs() > 1e-9 {
            return e(format!("cannot combine signals with different sample rates (Fs={fa} vs Fs={fb})"));
        }
        signal_meta::check_same_start("cannot combine: the ", ma.t0, mb.t0, *fa)?;
    }
    Ok(())
}

/// Element by element with `>`'s shape rules: a matrix broadcasts like matrix
/// arithmetic, two flat arrays need equal lengths, a single value goes with
/// every element. The result is `Num`, `Vec` or `Mat`.
fn zip(op: &str, a: Value, b: Value, f: fn(f64, f64) -> f64) -> R<Value> {
    if matches!(a, Value::Mat(_)) || matches!(b, Value::Mat(_)) {
        return matrix_ew(a, b, f);
    }
    Ok(match (&a, &b) {
        (Value::Vec(xs), Value::Vec(ys)) => {
            if xs.len() != ys.len() {
                return e(format!("`{}` length mismatch: {} vs {}", op, xs.len(), ys.len()));
            }
            Value::Vec(Arc::new(xs.iter().zip(ys.iter()).map(|(&x, &y)| f(x, y)).collect()))
        }
        (Value::Vec(xs), Value::Num(y)) => Value::Vec(Arc::new(xs.iter().map(|&x| f(x, *y)).collect())),
        (Value::Num(x), Value::Vec(ys)) => Value::Vec(Arc::new(ys.iter().map(|&y| f(*x, y)).collect())),
        (Value::Num(x), Value::Num(y)) => Value::Num(f(*x, *y)),
        _ => return e(format!("`{}`: cannot combine a {} and a {}", op, a.type_name(), b.type_name())),
    })
}

/// A 0/1 result as the boolean value of its shape.
pub(crate) fn as_boolean(v: Value) -> Value {
    match v {
        Value::Num(x) => Value::Bool(x != 0.0),
        Value::Mat(m) => as_condition(m),
        Value::Vec(xs) => Value::Mask(xs.iter().map(|&x| x != 0.0).collect()),
        other => other,
    }
}

/// The truth of every element of `v`, for the logical operators.
fn truth_operand(op: &str, v: &Value) -> R<Operand> {
    match v {
        Value::Quantity(inner, _) => return truth_operand(op, inner),
        Value::Tensor(t) => return truth_operand(op, &t.value),
        Value::CVec(_) | Value::CMat(_) | Value::Spectrum(..) => {
            if !matches!(v, Value::Spectrum(_, _, _, SpectrumNorm::Density)) {
                return e(format!(
                    "`{op}`: a {} has no true/false per element -- compare it first, e.g. `abs(z) > 0`",
                    v.type_name()
                ));
            }
        }
        _ => {}
    }
    let truth = |x: f64| (x != 0.0) as u8 as f64;
    match operand(v) {
        Some(mut o) => {
            o.data = match &o.data {
                Value::Num(x) => Value::Num(truth(*x)),
                Value::Vec(xs) => Value::Vec(Arc::new(xs.iter().map(|&x| truth(x)).collect())),
                Value::Mat(m) => Value::Mat(Arc::new(m.map(truth))),
                other => other.clone(),
            };
            Ok(o)
        }
        // A single non-numeric value (a string, a list, `none`, ...) keeps
        // its truthiness, but not next to an array: `mask > "a"` is an
        // error and so is `mask or "a"`.
        None => Ok(Operand::plain(Value::Num(truthy(v) as u8 as f64), false)),
    }
}

/// `and`, `or`, `nand`, `nor` once both sides have been evaluated.
pub(crate) fn logic(op: &str, a: &Value, b: &Value) -> R<Value> {
    for (this, other) in [(a, b), (b, a)] {
        if is_array(this) && !is_array(other) && operand(other).is_none() {
            let scalar_ok = matches!(other, Value::Unit(..) | Value::Complex(_) | Value::Quantity(..) | Value::Tensor(_));
            if !scalar_ok {
                return e(format!("`{op}`: cannot combine a {} and a {}", a.type_name(), b.type_name()));
            }
        }
    }
    let x = truth_operand(op, a)?;
    let y = truth_operand(op, b)?;
    same_time_axis(&x, &y)?;
    let f: fn(f64, f64) -> f64 = match op {
        "and" => |x, y| (x != 0.0 && y != 0.0) as u8 as f64,
        "or" => |x, y| (x != 0.0 || y != 0.0) as u8 as f64,
        "nand" => |x, y| !(x != 0.0 && y != 0.0) as u8 as f64,
        "nor" => |x, y| !(x != 0.0 || y != 0.0) as u8 as f64,
        _ => return e(format!("unknown logical operator `{op}`")),
    };
    Ok(as_boolean(zip(op, x.data, y.data, f)?))
}

/// `not` / `~`: element by element on an array.
pub(crate) fn logic_not(v: &Value) -> R<Value> {
    if !is_array(v) {
        return Ok(Value::Bool(!truthy(v)));
    }
    let x = truth_operand("not", v)?;
    let flip = |t: f64| (t == 0.0) as u8 as f64;
    Ok(as_boolean(match &x.data {
        Value::Vec(xs) => Value::Vec(Arc::new(xs.iter().map(|&t| flip(t)).collect())),
        Value::Mat(m) => Value::Mat(Arc::new(m.map(flip))),
        Value::Num(t) => Value::Num(flip(*t)),
        other => other.clone(),
    }))
}

fn show(x: f64) -> String {
    if x.is_nan() { "nan".into() } else { format!("{x}") }
}

fn require_whole(op: &str, o: &Operand) -> R<()> {
    for &x in o.values() {
        if !x.is_finite() || x.fract() != 0.0 {
            return e(format!(
                "`{op}` needs whole numbers or true/false, found {} -- round it first (`round`, `floor`) if that is what you mean",
                show(x)
            ));
        }
        if x.abs() > EXACT as f64 {
            return e(format!("`{op}`: {} is too large to hold every bit exactly (limit 2^53)", show(x)));
        }
    }
    Ok(())
}

/// Keeps `r` when a number can hold it exactly; NaN marks "does not fit"
/// (operands are validated first, so nothing else produces one).
fn fit(r: i128) -> f64 {
    if r.unsigned_abs() > EXACT as u128 { f64::NAN } else { r as f64 }
}

/// `a | b`, `a & b`, `a xor b`, `a << n`, `a >> n`.
pub(crate) fn bits(op: &str, a: &Value, b: &Value) -> R<Value> {
    if let Value::Tensor(_) = a {
        return bits(op, &untensor(a.clone()).0, b);
    }
    if let Value::Tensor(_) = b {
        return bits(op, a, &untensor(b.clone()).0);
    }
    let (x, y) = match (operand(a), operand(b)) {
        (Some(x), Some(y)) => (x, y),
        _ => {
            return e(format!(
                "`{op}` works on whole numbers and true/false, not on a {} and a {}",
                a.type_name(),
                b.type_name()
            ))
        }
    };
    same_time_axis(&x, &y)?;
    let shift = op == "<<" || op == ">>";

    if x.boolean || y.boolean {
        if shift {
            return e(format!("`{op}` shifts the bits of a whole number; true/false has none to shift"));
        }
        // A number only joins booleans when it is itself a list of flags: a
        // 0/1 array (what a matrix comparison produces). A single number
        // does not, so that `x > 0 & flag`, which reads as `x > (0 & flag)`,
        // stops here instead of answering something else.
        for o in [&x, &y] {
            let flags = o.boolean || (o.is_array() && o.values().iter().all(|&v| v == 0.0 || v == 1.0));
            if !flags {
                return e(format!(
                    "`{op}` cannot mix true/false with a number -- compare the number first (`n != 0`), or write `and`/`or`. If this line also has a comparison, put it in parentheses: `(x > 0) {op} (y > 0)`"
                ));
            }
        }
        let f: fn(f64, f64) -> f64 = match op {
            "|" => |x, y| (x != 0.0 || y != 0.0) as u8 as f64,
            "&" => |x, y| (x != 0.0 && y != 0.0) as u8 as f64,
            _ => |x, y| ((x != 0.0) != (y != 0.0)) as u8 as f64,
        };
        return Ok(as_boolean(zip(op, x.data, y.data, f)?));
    }

    require_whole(op, &x)?;
    require_whole(op, &y)?;
    if shift {
        if let Some(&n) = y.values().iter().find(|&&n| n < 0.0) {
            let other = if op == "<<" { ">>" } else { "<<" };
            return e(format!("`{op}`: the shift count must be 0 or more, found {} -- use `{other}` to shift the other way", show(n)));
        }
    }
    let f: fn(f64, f64) -> f64 = match op {
        "|" => |x, y| fit((x as i64 | y as i64) as i128),
        "&" => |x, y| fit((x as i64 & y as i64) as i128),
        "xor" => |x, y| fit((x as i64 ^ y as i64) as i128),
        // Multiplication by 2^n, never wrapping: bits pushed past 2^53 are
        // an error rather than lost.
        "<<" => |x, n| {
            if x == 0.0 {
                0.0
            } else if n > 64.0 {
                f64::NAN
            } else {
                fit((x as i64 as i128) << (n as u32))
            }
        },
        // Arithmetic shift: the sign is kept, so `-8 >> 1` is -4 and a count
        // past the width leaves 0 (or -1).
        ">>" => |x, n| ((x as i64) >> (n.min(63.0) as u32)) as f64,
        _ => return e(format!("unknown bit operator `{op}`")),
    };
    let signal = match (&x.signal, &y.signal) {
        (Some((fs, ma)), Some((_, mb))) => Some((*fs, ma.combine(op, mb)?)),
        // The same instants, but the samples are no longer in the unit or
        // under the calibration they had.
        (Some((fs, m)), None) | (None, Some((fs, m))) => Some((*fs, m.axis_only())),
        (None, None) => None,
    };
    let out = zip(op, x.data, y.data, f)?;
    let too_big = match &out {
        Value::Num(v) => v.is_nan(),
        Value::Vec(xs) => xs.iter().any(|v| v.is_nan()),
        Value::Mat(m) => m.as_slice().iter().any(|v| v.is_nan()),
        _ => false,
    };
    if too_big {
        return e(format!("`{op}`: the result does not fit exactly in a number (limit 2^53)"));
    }
    Ok(match (signal, out) {
        (Some((fs, meta)), Value::Vec(xs)) => Value::Signal(xs.as_ref().clone().into(), fs, Arc::new(meta)),
        (_, out) => out,
    })
}

/// `a xor b` and `xor(a, b)`: the third of `|` and `&`. Values with no bits
/// (strings, lists, ...) keep the truthiness reading `xor(a, b)` always had.
pub(crate) fn exclusive_or(a: &Value, b: &Value) -> R<Value> {
    let has_bits = |v: &Value| operand(v).is_some() || matches!(v, Value::Tensor(_));
    if has_bits(a) && has_bits(b) {
        return bits("xor", a, b);
    }
    if is_array(a) || is_array(b) {
        return e(format!("`xor`: cannot combine a {} and a {}", a.type_name(), b.type_name()));
    }
    Ok(Value::Bool(truthy(a) != truthy(b)))
}
