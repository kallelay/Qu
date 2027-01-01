//! `f(M, axis=0)`: a function of a row of numbers for each column of a matrix,
//! `axis=1` for each row. The answers are put side by side: numbers make a
//! vector, vectors a matrix that lies the way `M` does.
//!
//! `sum`, `mean` and the other reductions of `AXIS_HONOURING` have their own
//! path in `reduce_axis`; everything here is a call of the function itself.

use std::sync::Arc;

use qu_core::cmatrix::CMatrix;
use qu_core::matrix::Matrix;
use qu_core::Complex64;

use crate::unit_ops::{matrix_and_unit, split, wrap};
use crate::{e, EvalError, Interp, UnitTag, Value, R};

/// Functions that take one row of numbers and give a number or a row of
/// numbers for it.
pub(crate) const ALONG: &[&str] = &[
    "all", "any", "nnz", "norm", "rms", "mode", "skewness", "kurtosis", "iqr", "percentile", "logsumexp", "trapz",
    "sort", "argsort", "cumsum", "cumprod", "cummax", "cummin", "cumtrapz", "diff", "gradient", "softmax",
    "normalize", "standardize", "detrend", "unwrap", "smooth", "savgol", "median_filter", "rolling_mean",
    "filter", "filtfilt", "fft", "ifft", "hilbert",
];

/// Functions of a matrix and nothing else: a number after it is the axis, as in
/// MATLAB and NumPy.
const DATA_ONLY: &[&str] = &[
    "sum", "mean", "prod", "std", "var", "median", "argmedian", "argmax", "argmin", "all", "any", "nnz", "rms", "mode",
    "skewness", "kurtosis", "iqr", "logsumexp", "sort", "argsort", "cumsum", "cumprod", "cummax", "cummin", "softmax",
    "standardize", "unwrap", "hilbert", "fft", "ifft",
];

/// `sum(M, 1)`, `max(M, [], 2)`, `std(M, 0, 1)`: what to write instead. The two
/// languages count the axes in another order, so the number is not taken.
pub(crate) fn axis_by_place(f: &str, args: &[Value]) -> Option<String> {
    let axis = |v: &Value| matches!(v, Value::Num(n) if [0.0, 1.0, 2.0].contains(n));
    let empty = |v: &Value| match v {
        Value::Vec(v) => v.is_empty(),
        Value::List(v) => v.is_empty(),
        Value::Mat(m) => m.is_empty(),
        _ => false,
    };
    let by_place = match args {
        [_, a] => axis(a) && DATA_ONLY.contains(&f),
        [_, a, b] => axis(b) && (empty(a) && matches!(f, "max" | "min" | "std" | "var") || axis(a) && matches!(f, "std" | "var")),
        _ => false,
    };
    if !by_place || grid(&args[0]).is_none() {
        return None;
    }
    Some(format!("{f}: the axis of a matrix is an option: `{f}(M, axis=0)` goes down each column, `{f}(M, axis=1)` along each row"))
}

enum Grid {
    Real(Arc<Matrix>),
    Complex(Arc<CMatrix>),
}

fn grid(v: &Value) -> Option<(Grid, Option<UnitTag>)> {
    if let Some((m, unit)) = matrix_and_unit(v) {
        return Some((Grid::Real(m), unit));
    }
    match v {
        Value::CMat(m) => Some((Grid::Complex(m.clone()), None)),
        Value::Quantity(inner, tag) => match &**inner {
            Value::CMat(m) => Some((Grid::Complex(m.clone()), Some(*tag))),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn is_complex_grid(v: Option<&Value>) -> bool {
    matches!(v.and_then(grid), Some((Grid::Complex(_), _)))
}

impl Interp {
    pub(crate) fn along_axis(
        &mut self,
        f: &str,
        args: Vec<Value>,
        axis: usize,
        seed: Option<u64>,
        style: Vec<(String, Value)>,
    ) -> R<Value> {
        // `trapz(x, M)`, `filter(b, a, M)`: the data need not come first.
        let Some((at, m, unit)) = args.iter().enumerate().find_map(|(i, v)| grid(v).map(|(m, u)| (i, m, u))) else {
            if axis != 0 {
                let what = args.first().map_or("value", |v| v.type_name());
                return e(format!("{f}: axis={axis} is out of range for a {what} -- only a matrix has more than one axis"));
            }
            return self.call_builtin_unwrapping_units(f, args, seed, style);
        };
        let (rows, cols) = match &m {
            Grid::Real(m) => (m.rows(), m.cols()),
            Grid::Complex(m) => (m.rows(), m.cols()),
        };
        let shape = |se: qu_core::matrix::ShapeError| EvalError { msg: format!("{f}: {se}") };
        let lines = match axis {
            0 => cols,
            1 => rows,
            _ => return e(format!("{f}: axis={axis} -- a matrix has axis 0 (each column) and axis 1 (each row)")),
        };
        if lines == 0 {
            return e(format!("{f}: the matrix is empty"));
        }
        let mut parts = Vec::with_capacity(lines);
        let mut tags: Vec<Option<UnitTag>> = Vec::with_capacity(lines);
        for k in 0..lines {
            let line = match &m {
                Grid::Real(m) => Value::Vec(Arc::new(if axis == 0 { m.col_vec(k) } else { m.row_vec(k) }.map_err(shape)?)),
                Grid::Complex(m) => Value::CVec(Arc::new(if axis == 0 { m.col_vec(k) } else { m.row_vec(k) }.map_err(shape)?)),
            };
            let mut call = args.clone();
            call[at] = match unit {
                Some(tag) => wrap(line, tag),
                None => line,
            };
            let (part, tag) = split(self.call_builtin_unwrapping_units(f, call, seed, style.clone())?);
            parts.push(part);
            tags.push(tag);
        }
        if tags.iter().any(|t| *t != tags[0]) {
            return e(format!("{f}: the answers have different units"));
        }
        let out = side_by_side(f, parts, axis)?;
        Ok(match tags[0] {
            Some(tag) => wrap(out, tag),
            None => out,
        })
    }
}

fn side_by_side(f: &str, parts: Vec<Value>, axis: usize) -> R<Value> {
    if let Some(flags) = parts.iter().map(|v| if let Value::Bool(b) = v { Some(*b) } else { None }).collect() {
        return Ok(Value::Mask(flags));
    }
    if let Some(xs) = parts.iter().map(|v| if let Value::Num(x) = v { Some(*x) } else { None }).collect() {
        return Ok(Value::Vec(Arc::new(xs)));
    }
    let lines = parts.len();
    if parts.iter().all(|v| matches!(v, Value::Num(_) | Value::Complex(_))) {
        let number = |v: &Value| match v {
            Value::Complex(c) => *c,
            other => Complex64::new(other.as_num().unwrap_or(f64::NAN), 0.0),
        };
        return Ok(Value::CVec(Arc::new(parts.iter().map(number).collect())));
    }
    let long = |v: &Value| match v {
        Value::Vec(x) => Some(x.len()),
        Value::CVec(x) => Some(x.len()),
        Value::Mask(x) => Some(x.len()),
        _ => None,
    };
    let what = if axis == 0 { "column" } else { "row" };
    let Some(n) = long(&parts[0]) else {
        return e(format!("{f}: one {what} gives a {}, and those do not make a matrix -- go through them in a loop", parts[0].type_name()));
    };
    if let Some((k, v)) = parts.iter().enumerate().find(|(_, v)| long(v) != Some(n)) {
        let found = long(v).map_or_else(|| format!("a {}", v.type_name()), |l| format!("{l} values"));
        return e(format!("{f}: {what} 0 gives {n} values, {what} {k} {found} -- they do not make a matrix"));
    }
    let place = |k: usize, i: usize| if axis == 0 { k * n + i } else { i * lines + k };
    let (rows, cols) = if axis == 0 { (n, lines) } else { (lines, n) };
    if parts.iter().any(|v| matches!(v, Value::CVec(_))) {
        let mut out = vec![Complex64::new(0.0, 0.0); n * lines];
        for (k, v) in parts.iter().enumerate() {
            match v {
                Value::CVec(xs) => xs.iter().enumerate().for_each(|(i, x)| out[place(k, i)] = *x),
                other => crate::to_vec(other)?.iter().enumerate().for_each(|(i, x)| out[place(k, i)] = Complex64::new(*x, 0.0)),
            }
        }
        return Ok(Value::CMat(Arc::new(CMatrix::from_col_major(rows, cols, out))));
    }
    let mut out = vec![0.0; n * lines];
    for (k, v) in parts.iter().enumerate() {
        for (i, x) in crate::to_vec(v)?.iter().enumerate() {
            out[place(k, i)] = *x;
        }
    }
    Ok(Value::Mat(Arc::new(Matrix::from_col_major(rows, cols, out))))
}

#[cfg(test)]
mod tests {
    #[test]
    fn each_function_along_an_axis_exists_and_takes_a_matrix() {
        for f in super::ALONG {
            assert!(crate::BUILTIN_NAMES.contains(f), "{f}");
            let call = match *f {
                "percentile" => "percentile(M, 50, axis=1)".to_string(),
                "smooth" | "median_filter" | "rolling_mean" => format!("{f}(M, 3, axis=1)"),
                "savgol" => "savgol(M, 5, 2, axis=1)".to_string(),
                "filter" | "filtfilt" => format!("{f}([0.5, 0.5], 1, M, axis=1)"),
                _ => format!("{f}(M, axis=1)"),
            };
            let mut it = crate::Interp::new();
            it.run(&format!("M = randn(2, 40, seed=1)\nr = {call}")).unwrap_or_else(|err| panic!("{call}: {}", err.msg));
            let rows = match it.get("r") {
                Some(crate::Value::Mat(m)) => m.rows(),
                Some(crate::Value::CMat(m)) => m.rows(),
                Some(crate::Value::Vec(v)) => v.len(),
                Some(crate::Value::Mask(v)) => v.len(),
                other => panic!("{call}: {:?}", other.map(|v| v.type_name())),
            };
            assert_eq!(rows, 2, "{call}");
        }
    }
}
