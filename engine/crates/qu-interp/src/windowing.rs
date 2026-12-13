//! `windows(x, size, hop)`: the overlapping frames of a signal, as a list
//! you can loop over.
//!
//! ```text
//! for frame in windows(x, 1024, hop = 256)
//!     spectrum = fft(frame)
//! end for
//! ```
//!
//! Sizes are in samples. What happens to the end of the signal is stated, not
//! guessed: `tail = "drop"` keeps whole frames only, `"pad"` pads the last
//! frame, `"keep"` lets it be shorter, `"error"` refuses a signal the frames
//! do not tile exactly.

use super::*;

pub(crate) const NAMES: &[&str] = &["windows"];

fn count(who: &str, what: &str, v: &Value) -> R<usize> {
    let x = v.as_num().map_err(|_| EvalError { msg: format!("{who}: {what} must be a whole number of samples, found {}", v.type_name()) })?;
    if !(x.is_finite() && x >= 1.0 && x.fract() == 0.0) {
        return e(format!("{who}: {what} must be a whole number of samples, at least 1, found {x}"));
    }
    Ok(x as usize)
}

pub(crate) fn builtin(_interp: &mut Interp, name: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    debug_assert_eq!(name, "windows");
    let who = "windows";
    let x = to_vec(arg_get(args, 0).ok_or_else(|| EvalError { msg: "windows(x, size, [hop=]) needs a signal and a frame size".into() })?)?;
    let size = count(who, "size", arg_get(args, 1).ok_or_else(|| EvalError { msg: "windows(x, size, [hop=]) needs a frame size".into() })?)?;
    let hop = match (arg_get(args, 2), style_entry(style, "hop").map(|(_, v)| v)) {
        (Some(_), Some(_)) => return e("windows: hop is given twice, positionally and as hop="),
        (Some(v), None) | (None, Some(v)) => count(who, "hop", v)?,
        (None, None) => size,
    };
    let tail = style_str(style, "tail").unwrap_or_else(|| "drop".to_string());
    let pad = style_num(style, "pad").unwrap_or(0.0);
    let with_starts = matches!(style_entry(style, "starts"), Some((_, Value::Bool(true))));
    let n = x.len();
    if size > n {
        return e(format!("windows: frame size {size} is longer than the signal ({n} samples)"));
    }
    let whole = (n - size) / hop + 1;
    let covered = (whole - 1) * hop + size;
    let leftover = covered < n && (covered - size) + hop < n; // samples after the last whole frame that no frame reaches
    let mut frames: Vec<Value> = Vec::new();
    let mut starts: Vec<f64> = Vec::new();
    for k in 0..whole {
        let s = k * hop;
        frames.push(Value::Vec(Arc::new(x[s..s + size].to_vec())));
        starts.push(s as f64);
    }
    if leftover {
        let s = whole * hop;
        match tail.as_str() {
            "drop" => {}
            "pad" => {
                let mut f = x[s..].to_vec();
                f.resize(size, pad);
                frames.push(Value::Vec(Arc::new(f)));
                starts.push(s as f64);
            }
            "keep" => {
                frames.push(Value::Vec(Arc::new(x[s..].to_vec())));
                starts.push(s as f64);
            }
            "error" => {
                return e(format!(
                    "windows: {} samples are left after the last whole frame (size {size}, hop {hop}, signal {n}) -- use tail=\"drop\", \"pad\" or \"keep\"",
                    n - s
                ))
            }
            other => return e(format!("windows: tail=\"{other}\" is not one of \"drop\", \"pad\", \"keep\", \"error\"")),
        }
    } else if !matches!(tail.as_str(), "drop" | "pad" | "keep" | "error") {
        return e(format!("windows: tail=\"{tail}\" is not one of \"drop\", \"pad\", \"keep\", \"error\""));
    }
    let list = Value::List(Arc::new(frames));
    if with_starts {
        return Ok(Value::Record(Arc::new(vec![
            ("frames".to_string(), list),
            ("starts".to_string(), Value::Vec(Arc::new(starts))),
        ])));
    }
    Ok(list)
}
