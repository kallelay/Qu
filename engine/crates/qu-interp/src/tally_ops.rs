//! Counting and grouping (`accumarray`, `histcounts`, `crosstab`), positions
//! in a matrix (`sub2ind`, `ind2sub`), distances between rows (`distances`),
//! merge trees (`linkage`, `dendrogram`), special matrices (`blkdiag`,
//! `magic`, `hadamard`) and `qqplot`.

use std::collections::HashMap;
use std::sync::Arc;

use qu_core::cmatrix::CMatrix;
use qu_core::matrix::Matrix;
use qu_core::Complex64;
use rayon::prelude::*;

use crate::distributions::norm_inv;
use crate::table::{Column, Table};
use crate::unit_ops::{split, wrap};
use crate::{
    arg_all, arg_get, collections, e, fmt_num, ml_extra, plotting, room_for, style_entry, style_num, style_str, to_vec, EvalError, Interp,
    UnitTag, Value, R,
};

pub(crate) const NAMES: &[&str] = &[
    "accumarray", "sub2ind", "ind2sub", "histcounts", "crosstab", "distances", "blkdiag", "magic", "hadamard", "linkage",
    "dendrogram", "qqplot",
];

/// These look at the unit of their values themselves.
pub(crate) const WITH_UNIT: &[&str] = &["accumarray", "histcounts", "distances"];

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Record(Arc::new(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

fn vector(v: Vec<f64>) -> Value {
    Value::Vec(Arc::new(v))
}

fn matrix(rows: usize, cols: usize, col_major: Vec<f64>) -> Value {
    Value::Mat(Arc::new(Matrix::from_col_major(rows, cols, col_major)))
}

fn need<'a>(f: &str, sig: &str, args: &'a [Value], i: usize) -> R<&'a Value> {
    arg_get(args, i).ok_or_else(|| EvalError { msg: format!("{sig} needs {} argument{}", i + 1, if i == 0 { "" } else { "s" }).replace("{f}", f) })
}

/// Whole numbers from 0 on: positions, or a size.
fn positions(f: &str, what: &str, v: &Value) -> R<Vec<usize>> {
    let xs = to_vec(v).map_err(|err| EvalError { msg: format!("{f}: {what}: {}", err.msg) })?;
    xs.iter()
        .enumerate()
        .map(|(i, x)| {
            if *x >= 0.0 && x.fract() == 0.0 && *x < 9e15 {
                Ok(*x as usize)
            } else {
                e(format!("{f}: {what} holds {} at place {i} -- positions are whole numbers from 0 on", fmt_num(*x)))
            }
        })
        .collect()
}

pub(crate) fn call(interp: &mut Interp, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    match f {
        "accumarray" => accumarray(interp, args, style),
        "sub2ind" => sub2ind(args),
        "ind2sub" => ind2sub(args),
        "histcounts" => histcounts(args, style),
        "crosstab" => crosstab(args),
        "distances" => distances(interp, args, style),
        "blkdiag" => blkdiag(args),
        "magic" => magic(args),
        "hadamard" => hadamard(args),
        "linkage" => linkage(args, style),
        "dendrogram" => dendrogram(interp, args, style),
        _ => qqplot(interp, args, style),
    }
}

/// `accumarray(index, values, [f], [size=], [fill=0])`
fn accumarray(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "accumarray";
    const SIG: &str = "accumarray(index, values, [f])";
    let index = need(F, SIG, args, 0)?;
    // `[r; c]'` of one row and one column is a vector of two, or a column: with
    // one value in a vector, or a size of two, it is that pair.
    let two = match index {
        Value::Vec(v) if v.len() == 2 => Some(v.to_vec()),
        Value::Mat(m) if m.shape() == (2, 1) => Some(m.as_slice().to_vec()),
        _ => None,
    };
    let as_pair = two.filter(|_| {
        matches!(arg_get(args, 1), Some(Value::Vec(v)) if v.len() == 1)
            || matches!(style_entry(style, "size"), Some((_, Value::Vec(s))) if s.len() == 2)
    });
    let as_pair = as_pair.map(|v| Value::Mat(Arc::new(crate::Matrix::from_col_major(1, 2, v))));
    let index = as_pair.as_ref().unwrap_or(index);
    // A matrix with two columns, or a pair of vectors: row and column.
    let (rows, cols) = match index {
        Value::List(l) if l.len() == 2 && l.iter().all(|v| !matches!(v, Value::Str(_))) => {
            (positions(F, "the rows", &l[0])?, Some(positions(F, "the columns", &l[1])?))
        }
        Value::List(l) if l.iter().any(|v| matches!(v, Value::Str(_))) => {
            return e("accumarray: the index is text -- for names use a table: `group_by_agg(t, \"name\", \"value\", \"sum\")`");
        }
        Value::Mat(m) if m.cols() == 2 => {
            let column = |c: usize| Value::Vec(Arc::new((0..m.rows()).map(|r| m.get(r, c).unwrap_or(f64::NAN)).collect()));
            (positions(F, "the rows", &column(0))?, Some(positions(F, "the columns", &column(1))?))
        }
        Value::Mat(m) if m.cols() > 1 && m.rows() > 1 => {
            return e(format!("accumarray: the index is {}x{} -- it is a vector, or a matrix with two columns (row, column), `[r; c]'` of two vectors", m.rows(), m.cols()));
        }
        v => (positions(F, "the index", v)?, None),
    };
    let n = rows.len();
    if let Some(c) = cols.as_ref().filter(|c| c.len() != n) {
        return e(format!("accumarray: {n} rows but {} columns", c.len()));
    }
    let mut values = to_vec(need(F, SIG, args, 1)?).map_err(|err| EvalError { msg: format!("accumarray: values: {}", err.msg) })?;
    if values.len() == 1 && n != 1 {
        values = vec![values[0]; n];
    }
    if values.len() != n {
        let pair = if cols.is_none() && n == 2 * values.len() { " -- `[r, c]` puts one vector behind the other, rows and columns are `[r; c]'`" } else { "" };
        return e(format!("accumarray: {n} positions but {} values{pair}", values.len()));
    }
    let top = |v: &[usize]| v.iter().max().map_or(0, |m| m + 1);
    let (mut height, mut width) = (top(&rows), cols.as_deref().map_or(1, top));
    if let Some((_, v)) = style_entry(style, "size") {
        let s = positions(F, "size=", v)?;
        let fits = match (&cols, s.as_slice()) {
            (None, [r]) if *r >= height => {
                height = *r;
                true
            }
            (Some(_), [r, c]) if *r >= height && *c >= width => {
                (height, width) = (*r, *c);
                true
            }
            _ => false,
        };
        if !fits {
            let least = if cols.is_some() { format!("[{height}, {width}]") } else { height.to_string() };
            return e(format!("accumarray: size={} does not hold all positions, it is {least} or more", crate::display_value(v)));
        }
    }
    let fill = style_num(style, "fill").unwrap_or(0.0);
    room_for(F, height, width)?;
    let cell = |i: usize| cols.as_ref().map_or(0, |c| c[i]) * height + rows[i];
    let mut out = vec![fill; height * width];
    if arg_get(args, 2).is_some() {
        let name = collections::callable_arg(interp, args, 2, F, "called")?;
        let mut parts: Vec<Vec<f64>> = vec![Vec::new(); height * width];
        for (i, v) in values.iter().enumerate() {
            parts[cell(i)].push(*v);
        }
        let shown = if name.starts_with('<') { "the function".to_string() } else { format!("`{name}`") };
        for (slot, part) in out.iter_mut().zip(parts).filter(|(_, p)| !p.is_empty()) {
            let got = interp.apply(&name, vec![vector(part)], Vec::new())?;
            *slot = got.as_num().map_err(|_| EvalError {
                msg: format!("accumarray: {shown} must give one number for the values of a group, found {}", got.type_name()),
            })?;
        }
    } else {
        let mut seen = vec![false; height * width];
        for (i, v) in values.iter().enumerate() {
            let k = cell(i);
            out[k] = if seen[k] { out[k] + v } else { *v };
            seen[k] = true;
        }
    }
    Ok(if cols.is_some() { matrix(height, width, out) } else { vector(out) })
}

/// The size of a matrix: the matrix itself or `[rows, cols]`.
fn size_of(f: &str, v: &Value) -> R<(usize, usize)> {
    match split(v.clone()).0 {
        Value::Mat(m) => Ok((m.rows(), m.cols())),
        Value::CMat(m) => Ok((m.rows(), m.cols())),
        v => match positions(f, "the size", &v)?.as_slice() {
            [r, c] => Ok((*r, *c)),
            other => e(format!("{f}: the size is the matrix itself or `[rows, cols]`, found {} number{}", other.len(), if other.len() == 1 { "" } else { "s" })),
        },
    }
}

fn sub2ind(args: &[Value]) -> R<Value> {
    const F: &str = "sub2ind";
    const SIG: &str = "sub2ind(size, r, c)";
    let (rows, cols) = size_of(F, need(F, SIG, args, 0)?)?;
    let (r, c) = (need(F, SIG, args, 1)?, need(F, SIG, args, 2)?);
    let one = r.as_num().is_ok() && c.as_num().is_ok();
    let (r, c) = (positions(F, "the rows", r)?, positions(F, "the columns", c)?);
    let n = r.len().max(c.len());
    if (r.len() != n && r.len() != 1) || (c.len() != n && c.len() != 1) {
        return e(format!("sub2ind: {} rows but {} columns", r.len(), c.len()));
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (r, c) = (r[i.min(r.len() - 1)], c[i.min(c.len() - 1)]);
        if r >= rows || c >= cols {
            return e(format!("sub2ind: [{r}, {c}] is outside of a {rows}x{cols} matrix"));
        }
        out.push((c * rows + r) as f64);
    }
    Ok(if one { Value::Num(out[0]) } else { vector(out) })
}

fn ind2sub(args: &[Value]) -> R<Value> {
    const F: &str = "ind2sub";
    const SIG: &str = "ind2sub(size, k)";
    let (rows, cols) = size_of(F, need(F, SIG, args, 0)?)?;
    let k = need(F, SIG, args, 1)?;
    let one = k.as_num().is_ok();
    let k = positions(F, "k", k)?;
    if let Some(k) = k.iter().find(|k| **k >= rows * cols) {
        return e(format!("ind2sub: {k} is outside of a {rows}x{cols} matrix, its last element is {}", (rows * cols) as f64 - 1.0));
    }
    let (r, c): (Vec<f64>, Vec<f64>) = k.iter().map(|k| ((k % rows) as f64, (k / rows) as f64)).unzip();
    Ok(if one {
        record(vec![("row", Value::Num(r[0])), ("col", Value::Num(c[0]))])
    } else {
        record(vec![("row", vector(r)), ("col", vector(c))])
    })
}

/// `histcounts(x, [bins], [range=], [normalize="count"])`: what `hist` draws.
fn histcounts(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "histcounts";
    let x = to_vec(need(F, "histcounts(x, [bins])", args, 0)?).map_err(|err| EvalError { msg: format!("histcounts: x: {}", err.msg) })?;
    if let Some(i) = x.iter().position(|v| v.is_nan()) {
        return e(format!("histcounts: x has a value that is missing (nan) at place {i} -- take the good ones: `x[isfinite(x)]`"));
    }
    let bins = arg_get(args, 1).or_else(|| style_entry(style, "bins").map(|(_, v)| v));
    let range = style_entry(style, "range").map(|(_, v)| to_vec(v)).transpose()?;
    let edges = match bins {
        Some(v) if v.as_num().is_err() => {
            let edges = to_vec(v).map_err(|err| EvalError { msg: format!("histcounts: bins: {}", err.msg) })?;
            if edges.len() < 2 || edges.windows(2).any(|w| !(w[0] < w[1])) {
                return e("histcounts: the edges of the bins must rise, and there are two or more: `histcounts(x, [0, 1, 2, 5])`");
            }
            if range.is_some() {
                return e("histcounts: range= goes with a number of bins, not with their edges");
            }
            edges
        }
        given => {
            let count = match given {
                None => ((x.len() as f64).sqrt().ceil()).max(1.0),
                Some(v) => v.as_num().map_err(|msg| EvalError { msg })?,
            };
            if !(count >= 1.0 && count.fract() == 0.0) {
                return e(format!("histcounts: bins={} -- the number of bins is a whole number from 1 on", fmt_num(count)));
            }
            let (lo, hi) = match range.as_deref() {
                Some([lo, hi]) if lo < hi && lo.is_finite() && hi.is_finite() => (*lo, *hi),
                Some(_) => return e("histcounts: range= takes the lowest and the highest value: `range=[0, 10]`"),
                None if x.is_empty() => return e("histcounts: x is empty -- say where the bins are with range= or their edges"),
                None => spread(&x).map_err(|msg| EvalError { msg: format!("histcounts: {msg}") })?,
            };
            room_for(F, count as usize, 1)?;
            even_edges(lo, hi, count as usize)
        }
    };
    let counts = count_into(&x, &edges);
    let inside: f64 = counts.iter().sum();
    let widths: Vec<f64> = edges.windows(2).map(|w| w[1] - w[0]).collect();
    let shown: Vec<f64> = match style_str(style, "normalize").as_deref() {
        None | Some("count") => counts,
        Some("probability") => counts.iter().map(|c| c / inside).collect(),
        Some("density") => counts.iter().zip(&widths).map(|(c, w)| c / (inside * w)).collect(),
        Some("cumulative") => counts
            .iter()
            .scan(0.0, |sum, c| {
                *sum += c;
                Some(*sum)
            })
            .collect(),
        Some(other) => return e(format!("histcounts: normalize=\"{other}\" is not known -- \"count\", \"probability\", \"density\" or \"cumulative\"")),
    };
    Ok(record(vec![
        ("counts", vector(shown)),
        ("centers", vector(edges.windows(2).map(|w| 0.5 * (w[0] + w[1])).collect())),
        ("edges", vector(edges)),
        ("outside", Value::Num(x.len() as f64 - inside)),
    ]))
}

/// The lowest and the highest value; half a unit around it if all are equal.
pub(crate) fn spread(x: &[f64]) -> Result<(f64, f64), String> {
    let lo = x.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !(lo.is_finite() && hi.is_finite()) {
        return Err("x has a value that is infinite, so no bin can hold all -- give range= or the edges".into());
    }
    if hi - lo <= 1e-15 * lo.abs().max(hi.abs()) {
        let half = f64::max(0.5, 1e-3 * lo.abs());
        return Ok((lo - half, hi + half));
    }
    Ok((lo, hi))
}

pub(crate) fn even_edges(lo: f64, hi: f64, bins: usize) -> Vec<f64> {
    (0..=bins).map(|i| if i == bins { hi } else { lo + (hi - lo) * (i as f64 / bins as f64) }).collect()
}

/// Each bin holds its lower edge, the last one its upper edge, too.
pub(crate) fn count_into(x: &[f64], edges: &[f64]) -> Vec<f64> {
    let bins = edges.len() - 1;
    let mut counts = vec![0.0; bins];
    for v in x {
        let k = edges.partition_point(|edge| edge <= v);
        if k >= 1 && k <= bins {
            counts[k - 1] += 1.0;
        } else if *v == edges[bins] {
            counts[bins - 1] += 1.0;
        }
    }
    counts
}

/// `crosstab(a, b)` or `crosstab(t, "a", "b")`: how often each pair occurs.
fn crosstab(args: &[Value]) -> R<Value> {
    const F: &str = "crosstab";
    let all = arg_all(args);
    let (title, a, b) = match all {
        [Value::Table(t), Value::Str(a), Value::Str(b)] => {
            let column = |name: &str| match t.col(name) {
                Some(Column::Num(v)) => Ok(vector(v.to_vec())),
                Some(Column::Str(v)) => Ok(Value::List(Arc::new(v.iter().map(|s| Value::Str(s.to_string().into())).collect()))),
                None => e(format!("crosstab: the table has no column `{name}` (columns: {})", t.column_names().join(", "))),
            };
            (a.to_string(), column(a)?, column(b)?)
        }
        [a, b] => ("group".to_string(), a.clone(), b.clone()),
        _ => return e("crosstab(a, b) takes two lists of names or numbers of the same length, or a table and two of its columns: `crosstab(t, \"machine\", \"passed\")`"),
    };
    let (a, a_names) = levels(F, &a)?;
    let (b, b_names) = levels(F, &b)?;
    if a.len() != b.len() {
        return e(format!("crosstab: {} values against {}", a.len(), b.len()));
    }
    let mut counts = vec![vec![0.0; a_names.len()]; b_names.len()];
    for (r, c) in a.iter().zip(&b) {
        counts[*c][*r] += 1.0;
    }
    let title = if b_names.contains(&title) { format!("{title}_") } else { title };
    let mut columns = vec![(title.clone(), Column::Str(a_names))];
    columns.extend(b_names.into_iter().zip(counts).map(|(name, c)| (name, Column::Num(c.into()))));
    let table = Table::from_columns(columns).and_then(|t| t.index_by(&title)).map_err(|msg| EvalError { msg: format!("crosstab: {msg}") })?;
    Ok(Value::Table(Arc::new(table)))
}

/// Numbers as names: short as they are printed, or with all digits if two of
/// them would look alike.
pub(crate) fn number_names(x: &[f64]) -> Vec<String> {
    let short: Vec<String> = x.iter().map(|v| fmt_num(*v)).collect();
    let mut seen = std::collections::HashSet::new();
    if short.iter().all(|s| seen.insert(s.as_str())) {
        return short;
    }
    x.iter().map(|v| format!("{v}")).collect()
}

/// The number of the level of each value, and the names of the levels in
/// order: numbers rising, text as it sorts.
fn levels(f: &str, v: &Value) -> R<(Vec<usize>, Vec<String>)> {
    let texts: Vec<String> = match v {
        Value::List(l) if l.iter().any(|v| matches!(v, Value::Str(_))) => l.iter().map(crate::display_value).collect(),
        v => {
            let x: Vec<f64> = to_vec(v).map_err(|err| EvalError { msg: format!("{f}: {}", err.msg) })?.into_iter().map(|v| v + 0.0).collect();
            if let Some(i) = x.iter().position(|v| v.is_nan()) {
                return e(format!("{f}: a value is missing (nan) at place {i} -- take the good ones: `x[isfinite(x)]`"));
            }
            let mut kinds = x.clone();
            kinds.sort_by(f64::total_cmp);
            kinds.dedup();
            let at = x.iter().map(|v| kinds.partition_point(|k| k < v)).collect();
            return Ok((at, number_names(&kinds)));
        }
    };
    let mut kinds = texts.clone();
    kinds.sort();
    kinds.dedup();
    let place: HashMap<&str, usize> = kinds.iter().enumerate().map(|(i, k)| (k.as_str(), i)).collect();
    Ok((texts.iter().map(|t| place[t.as_str()]).collect(), kinds))
}

/// `distances(X, [Y], [metric="euclidean"], [p=3])`
fn distances(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "distances";
    let points = |what: &str, v: &Value| -> R<Vec<Vec<f64>>> {
        let m = v.to_matrix().map_err(|m| EvalError { msg: format!("distances: {what}: {m}") })?;
        Ok((0..m.rows()).map(|r| (0..m.cols()).map(|c| m.get(r, c).unwrap_or(f64::NAN)).collect()).collect())
    };
    let first = need(F, "distances(X, [Y])", args, 0)?;
    let second = arg_get(args, 1);
    // A vector next to a matrix is one point, as it is a row there.
    let one = |v: &Value, other: Option<&Value>| match (v, other) {
        (Value::Vec(p), Some(Value::Mat(m))) if m.cols() > 1 && p.len() == m.cols() => Some(vec![p.to_vec()]),
        _ => None,
    };
    let x = one(first, second).map_or_else(|| points("X", first), Ok)?;
    let y = second.map(|v| one(v, Some(first)).map_or_else(|| points("Y", v), Ok)).transpose()?;
    let same = y.is_none();
    let y = y.unwrap_or_else(|| x.clone());
    let wide = x.first().map_or(0, Vec::len);
    if let Some(other) = y.first().filter(|r| r.len() != wide) {
        let s = |n: usize| if n == 1 { "" } else { "s" };
        return e(format!("distances: the points of X have {wide} coordinate{}, those of Y {} -- each row is a point", s(wide), other.len()));
    }
    let (n, m) = (x.len(), y.len());
    room_for(F, n, m)?;
    let metric = match style_entry(style, "metric").map(|(_, v)| v.clone()) {
        Some(Value::Func(own)) => Some(Value::Func(interp.register_callable(&own))),
        other => other,
    };
    if collections::is_callable_arg(interp, metric.as_ref()) {
        let name = collections::callable_arg(interp, &[metric.unwrap()], 0, F, "called")?;
        let mut out = vec![0.0; n * m];
        for j in 0..m {
            for i in 0..n {
                let got = interp.apply(&name, vec![vector(x[i].clone()), vector(y[j].clone())], Vec::new())?;
                out[j * n + i] = got.as_num().map_err(|_| EvalError {
                    msg: format!("distances: metric= must give one number for two points, found {}", got.type_name()),
                })?;
            }
        }
        return Ok(matrix(n, m, out));
    }
    let metric = match metric {
        None => "euclidean".to_string(),
        Some(Value::Str(s)) => s.to_string(),
        Some(other) => return e(format!("distances: metric= is a name or a function of two points, found {}", other.type_name())),
    };
    let p = style_num(style, "p");
    if let Some(p) = p.filter(|p| metric != "minkowski" || !(*p >= 1.0)) {
        return e(if metric == "minkowski" {
            format!("distances: p={} -- it is 1 or more", fmt_num(p))
        } else {
            "distances: p= belongs to metric=\"minkowski\"".to_string()
        });
    }
    let p = p.unwrap_or(3.0);
    fn sum(a: &[f64], b: &[f64], g: &dyn Fn(f64) -> f64) -> f64 {
        a.iter().zip(b).map(|(u, v)| g(u - v)).sum()
    }
    // For `cosine` and `correlation` the points are brought to length 1 first.
    let unit = |rows: &[Vec<f64>], centred: bool| -> R<Vec<Vec<f64>>> {
        rows.iter()
            .enumerate()
            .map(|(i, r)| {
                let mid = if centred { r.iter().sum::<f64>() / r.len() as f64 } else { 0.0 };
                let long = r.iter().map(|v| (v - mid).powi(2)).sum::<f64>().sqrt();
                if long == 0.0 {
                    return e(format!("distances: point {i} {}, so metric=\"{metric}\" has no answer for it", if centred { "has equal coordinates" } else { "is the origin" }));
                }
                Ok(r.iter().map(|v| (v - mid) / long).collect())
            })
            .collect()
    };
    let (x, y) = match metric.as_str() {
        "cosine" | "correlation" => (unit(&x, metric == "correlation")?, unit(&y, metric == "correlation")?),
        // The covariance is that of X; one point has none, then it is Y's.
        "mahalanobis" => whitened(if same || x.len() > 1 { &x } else { &y }, &x, &y)?,
        _ => (x, y),
    };
    type Between = Box<dyn Fn(&[f64], &[f64]) -> f64 + Sync>;
    // `f64::max` passes over nan, on either side.
    let furthest: Between = Box::new(|a, b| {
        a.iter().zip(b).fold(0.0, |m: f64, (u, v)| {
            let d = (u - v).abs();
            if m.is_nan() || d.is_nan() { f64::NAN } else { m.max(d) }
        })
    });
    let between: Between = match metric.as_str() {
        "euclidean" | "mahalanobis" => Box::new(|a, b| sum(a, b, &|d| d * d).sqrt()),
        "squared" => Box::new(|a, b| sum(a, b, &|d| d * d)),
        "manhattan" | "cityblock" => Box::new(|a, b| sum(a, b, &f64::abs)),
        "chebyshev" => furthest,
        // The limit of a growing p.
        "minkowski" if p.is_infinite() => furthest,
        "minkowski" => Box::new(move |a, b| sum(a, b, &|d| d.abs().powf(p)).powf(1.0 / p)),
        // Half the squared chord: exact also for points that nearly agree.
        "cosine" | "correlation" => Box::new(|a, b| 0.5 * sum(a, b, &|d| d * d)),
        "hamming" => Box::new(|a, b| a.iter().zip(b).filter(|(u, v)| u != v).count() as f64 / a.len() as f64),
        other => {
            return e(format!(
                "distances: metric=\"{other}\" is not known -- \"euclidean\", \"squared\", \"manhattan\", \"chebyshev\", \"minkowski\", \"cosine\", \"correlation\", \"hamming\", \"mahalanobis\", or a function of two points"
            ))
        }
    };
    let mut out = vec![0.0; n * m];
    if n > 0 {
        out.par_chunks_mut(n).enumerate().for_each(|(j, column)| {
            for (i, slot) in column.iter_mut().enumerate() {
                *slot = between(&x[i], &y[j]);
            }
        });
    }
    Ok(matrix(n, m, out))
}

/// The points in coordinates where the covariance of `from` is 1.
fn whitened(from: &[Vec<f64>], x: &[Vec<f64>], y: &[Vec<f64>]) -> R<(Vec<Vec<f64>>, Vec<Vec<f64>>)> {
    let (n, d) = (from.len(), from.first().map_or(0, Vec::len));
    let few = || format!("distances: metric=\"mahalanobis\" takes the covariance from the points, and {n} points with {d} coordinates do not give one -- there must be more than {d}, and no column that follows from the others");
    if n <= d {
        return e(few());
    }
    let mid: Vec<f64> = (0..d).map(|c| from.iter().map(|r| r[c]).sum::<f64>() / n as f64).collect();
    let mut l = vec![vec![0.0; d]; d];
    for i in 0..d {
        for j in 0..=i {
            let cov: f64 = from.iter().map(|r| (r[i] - mid[i]) * (r[j] - mid[j])).sum::<f64>() / (n - 1) as f64;
            let rest = cov - (0..j).map(|k| l[i][k] * l[j][k]).sum::<f64>();
            if i == j {
                if !(rest > 1e-12 * cov) {
                    return e(few());
                }
                l[i][i] = rest.sqrt();
            } else {
                l[i][j] = rest / l[j][j];
            }
        }
    }
    let solve = |r: &Vec<f64>| -> Vec<f64> {
        let mut z = vec![0.0; d];
        for i in 0..d {
            z[i] = (r[i] - mid[i] - (0..i).map(|k| l[i][k] * z[k]).sum::<f64>()) / l[i][i];
        }
        z
    };
    Ok((x.iter().map(solve).collect(), y.iter().map(solve).collect()))
}

fn blkdiag(args: &[Value]) -> R<Value> {
    let all = arg_all(args);
    let mut blocks: Vec<Value> = match all {
        [Value::List(l)] => l.to_vec(),
        _ => all.to_vec(),
    };
    if blocks.is_empty() {
        return e("blkdiag(A, B, ...) puts matrices on the diagonal of a larger one, the rest is 0");
    }
    // `A = []` before a loop of `A = blkdiag(A, B)` is no block.
    blocks.retain(|b| !matches!(b, Value::Vec(v) if v.is_empty()));
    if blocks.is_empty() {
        return Ok(vector(Vec::new()));
    }
    let complex = blocks.iter().any(|b| matches!(b, Value::CMat(_) | Value::Complex(_) | Value::CVec(_)));
    let mut parts = Vec::with_capacity(blocks.len());
    for (i, b) in blocks.iter().enumerate() {
        parts.push(match b {
            Value::CMat(m) => (**m).clone(),
            Value::Complex(z) => CMatrix::filled(1, 1, *z),
            // A vector is a row, as in `[v; w]`.
            Value::CVec(v) => CMatrix::from_row(v),
            Value::Vec(v) => CMatrix::from_row(&v.iter().map(|x| Complex64::new(*x, 0.0)).collect::<Vec<_>>()),
            other => CMatrix::from_real(&other.to_matrix().map_err(|m| EvalError { msg: format!("blkdiag: block {i}: {m}") })?),
        });
    }
    let (rows, cols) = parts.iter().fold((0, 0), |(r, c), p| (r + p.rows(), c + p.cols()));
    room_for("blkdiag", rows, cols)?;
    let mut out = vec![Complex64::new(0.0, 0.0); rows * cols];
    let (mut r0, mut c0) = (0, 0);
    for p in &parts {
        for c in 0..p.cols() {
            let at = (c0 + c) * rows + r0;
            out[at..at + p.rows()].copy_from_slice(&p.as_slice()[c * p.rows()..(c + 1) * p.rows()]);
        }
        r0 += p.rows();
        c0 += p.cols();
    }
    Ok(if complex {
        Value::CMat(Arc::new(CMatrix::from_col_major(rows, cols, out)))
    } else {
        matrix(rows, cols, out.iter().map(|z| z.re).collect())
    })
}

fn order_of(f: &str, args: &[Value]) -> R<usize> {
    let n = need(f, &format!("{f}(n)"), args, 0)?.as_num().map_err(|m| EvalError { msg: format!("{f}: n: {m}") })?;
    if !(n >= 1.0 && n.fract() == 0.0) {
        return e(format!("{f}: n={} -- it is a whole number from 1 on", fmt_num(n)));
    }
    room_for(f, n as usize, n as usize)?;
    Ok(n as usize)
}

/// The square that MATLAB's `magic` gives.
fn magic(args: &[Value]) -> R<Value> {
    let n = order_of("magic", args)?;
    if n == 2 {
        return e("magic: there is no magic square with 2 rows");
    }
    let odd = |n: usize, r: usize, c: usize| -> usize {
        // MATLAB's own formula, with r and c from 1.
        let (r, c) = (r as i64 + 1, c as i64 + 1);
        let k = n as i64;
        let a = (r + c - (k + 3) / 2).rem_euclid(k);
        let b = (r + 2 * c - 2).rem_euclid(k);
        (k * a + b + 1) as usize
    };
    let mut m = vec![vec![0usize; n]; n];
    if n % 2 == 1 {
        for (r, row) in m.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                *v = odd(n, r, c);
            }
        }
    } else if n % 4 == 0 {
        for (r, row) in m.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                let plain = r * n + c + 1;
                let turned = ((r + 1) % 4 / 2) == ((c + 1) % 4 / 2);
                *v = if turned { n * n + 1 - plain } else { plain };
            }
        }
    } else {
        let p = n / 2;
        for r in 0..p {
            for c in 0..p {
                let v = odd(p, r, c);
                m[r][c] = v;
                m[r + p][c + p] = v + p * p;
                m[r][c + p] = v + 2 * p * p;
                m[r + p][c] = v + 3 * p * p;
            }
        }
        let k = (n - 2) / 4;
        let swap: Vec<usize> = (0..k).chain(n - k + 1..n).collect();
        for r in 0..p {
            for &c in &swap {
                let (a, b) = (m[r][c], m[r + p][c]);
                (m[r][c], m[r + p][c]) = (b, a);
            }
        }
        for c in [0, k] {
            let (a, b) = (m[k][c], m[k + p][c]);
            (m[k][c], m[k + p][c]) = (b, a);
        }
    }
    Ok(matrix(n, n, (0..n).flat_map(|c| m.iter().map(move |row| row[c] as f64)).collect()))
}

/// A matrix of 1 and -1 whose rows are at right angles, for the orders that
/// Sylvester's doubling and Paley's first construction reach.
fn hadamard(args: &[Value]) -> R<Value> {
    let n = order_of("hadamard", args)?;
    let prime = |q: usize| q > 1 && (2..).take_while(|d| d * d <= q).all(|d| q % d != 0);
    let (mut base, mut doubled) = (n, 0);
    while !(base <= 2 || base % 4 == 0 && prime(base - 1) && !base.is_power_of_two()) {
        if base % 2 != 0 {
            return e(format!("hadamard: there is none here with n={n} -- there is for 1, 2, 4, 8, 12, 16, 20, 24, 32, 40, 44, 48, 60, 64 and the double of each"));
        }
        base /= 2;
        doubled += 1;
    }
    let mut h: Vec<Vec<f64>> = if base <= 2 {
        if base == 1 { vec![vec![1.0]] } else { vec![vec![1.0, 1.0], vec![1.0, -1.0]] }
    } else {
        let q = base - 1;
        let mut square = vec![false; q];
        (1..q).for_each(|i| square[i * i % q] = true);
        // The first row and column are 1; the rest is the table of squares.
        (0..base)
            .map(|r| {
                (0..base)
                    .map(|c| match (r, c) {
                        (0, _) | (_, 0) => 1.0,
                        (r, c) if r == c => -1.0,
                        (r, c) => if square[(c + q - r) % q] { 1.0 } else { -1.0 },
                    })
                    .collect()
            })
            .collect()
    };
    for _ in 0..doubled {
        let top: Vec<Vec<f64>> = h.iter().map(|r| r.iter().chain(r).copied().collect()).collect();
        let low = h.iter().map(|r| r.iter().copied().chain(r.iter().map(|v| -v)).collect());
        h = top.iter().cloned().chain(low).collect();
    }
    Ok(matrix(n, n, (0..n).flat_map(|c| h.iter().map(move |row| row[c])).collect()))
}

/// `linkage(X, [method="ward"])`: which clusters merge, and at which distance.
fn linkage(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "linkage";
    if arg_get(args, 1).is_some() && style_entry(style, "method").is_some() {
        return e("linkage: the method was given twice, by place and as method=");
    }
    let given = arg_get(args, 1).or_else(|| style_entry(style, "method").map(|(_, v)| v)).cloned();
    let method = match given {
        None => "ward".to_string(),
        Some(Value::Str(s)) => s.to_string(),
        Some(other) => return e(format!("linkage: method is a name such as \"ward\", found {}", other.type_name())),
    };
    let merges = ml_extra::merge_tree(F, need(F, "linkage(X, [method])", args, 0)?, &method)?;
    let n = merges.len() + 1;
    // The number of the cluster that each row is in at the moment.
    let mut parent: Vec<usize> = (0..n).collect();
    let (mut name, mut size): (Vec<usize>, Vec<usize>) = ((0..n).collect(), vec![1; n]);
    let mut leaves: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
    let root = |parent: &[usize], mut i: usize| {
        while parent[i] != i {
            i = parent[i];
        }
        i
    };
    let (mut left, mut right, mut heights, mut sizes) = (vec![], vec![], vec![], vec![]);
    for (k, (height, a, b)) in merges.into_iter().enumerate() {
        let (mut a, mut b) = (root(&parent, a), root(&parent, b));
        if name[a] > name[b] {
            std::mem::swap(&mut a, &mut b);
        }
        left.push(name[a] as f64);
        right.push(name[b] as f64);
        heights.push(height);
        let more = std::mem::take(&mut leaves[b]);
        leaves[a].extend(more);
        size[a] += size[b];
        sizes.push(size[a] as f64);
        parent[b] = a;
        name[a] = n + k;
    }
    let order = leaves.into_iter().find(|l| l.len() == n).unwrap_or_default();
    Ok(record(vec![
        ("left", vector(left)),
        ("right", vector(right)),
        ("height", vector(heights)),
        ("size", vector(sizes)),
        ("order", vector(order.into_iter().map(|i| i as f64).collect())),
        ("method", Value::Str(method.into())),
    ]))
}

/// `dendrogram(X)` or `dendrogram(linkage(X))`: the tree as a picture.
fn dendrogram(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "dendrogram";
    let first = need(F, "dendrogram(X)", args, 0)?.clone();
    let tree = match &first {
        Value::Record(_) => {
            if style_entry(style, "method").is_some() {
                return e("dendrogram: method= belongs to `linkage`, this tree is made already");
            }
            first.clone()
        }
        data => linkage(std::slice::from_ref(data), style)?,
    };
    let Value::Record(fields) = &tree else { unreachable!("linkage gives a record") };
    let field = |name: &str| -> R<Vec<f64>> {
        match fields.iter().find(|(k, _)| k == name) {
            Some((_, v)) => to_vec(v),
            None => e(format!("dendrogram: the record has no field `{name}` -- it takes data, or what `linkage(X)` gives")),
        }
    };
    let (left, right, height, order) = (field("left")?, field("right")?, field("height")?, field("order")?);
    let n = height.len() + 1;
    let labels = match style_entry(style, "labels") {
        Some((_, v)) => {
            let l = match v {
                Value::List(l) => l.iter().map(crate::display_value).collect(),
                other => to_vec(other)?.into_iter().map(fmt_num).collect::<Vec<_>>(),
            };
            if l.len() != n {
                return e(format!("dendrogram: labels= has {} names for {n} rows", l.len()));
            }
            Some(l)
        }
        None => None,
    };
    let top = height.last().copied().unwrap_or(0.0);
    // Below the line each cluster has a colour of its own.
    let cut = style_num(style, "cut").unwrap_or(0.7 * top);
    let mut x = vec![0.0; 2 * n - 1];
    order.iter().enumerate().for_each(|(at, leaf)| x[*leaf as usize] = at as f64);
    let y = |k: usize| if k < n { 0.0 } else { height[k - n] };
    let mut whole: Vec<Option<usize>> = vec![None; 2 * n - 1];
    let mut parts: Vec<(Vec<f64>, Vec<f64>)> = Vec::new();
    let mut above = (Vec::new(), Vec::new());
    // From the top down, so that a cluster below the line hands its colour on.
    for k in 0..n - 1 {
        x[n + k] = 0.5 * (x[left[k] as usize] + x[right[k] as usize]);
    }
    for k in (0..n - 1).rev() {
        let (a, b, me) = (left[k] as usize, right[k] as usize, n + k);
        if whole[me].is_none() && height[k] <= cut {
            whole[me] = Some(parts.len());
            parts.push((Vec::new(), Vec::new()));
        }
        (whole[a], whole[b]) = (whole[me], whole[me]);
        let line = match whole[me] {
            Some(c) => &mut parts[c],
            None => &mut above,
        };
        line.0.extend([x[a], x[a], x[b], x[b], f64::NAN]);
        line.1.extend([y(a), height[k], height[k], y(b), f64::NAN]);
    }
    let color = style_str(style, "color");
    // The colours go from left to right.
    parts.sort_by(|p, q| p.0[0].total_cmp(&q.0[0]));
    interp.figures += 1;
    let panel = interp.figure.panel_for_new_series();
    for (xs, ys) in parts {
        panel.series.push(plotting::Series { x: xs, y: ys, marker: "line".into(), color: color.clone(), ..Default::default() });
    }
    if !above.0.is_empty() {
        let grey = color.or_else(|| Some(GREY.to_string()));
        panel.series.push(plotting::Series { x: above.0, y: above.1, marker: "line".into(), color: grey, ..Default::default() });
    }
    // More numbers than this do not fit under a picture.
    if labels.is_some() || n <= 30 {
        let names: Vec<String> = order.iter().map(|i| labels.as_ref().map_or_else(|| fmt_num(*i), |l| l[*i as usize].clone())).collect();
        panel.xtick_positions = Some((0..n).map(|i| i as f64).collect());
        panel.xtick_labels = Some(names);
    } else {
        panel.xtick_positions = Some(Vec::new());
    }
    panel.show_grid = panel.show_grid.or(Some(false));
    panel.xlim = Some((-0.5, n as f64 - 0.5));
    panel.ylim = Some((0.0, if top > 0.0 { 1.05 * top } else { 1.0 }));
    if panel.ylabel.is_none() {
        panel.ylabel = Some("Distance".into());
    }
    Ok(Value::Nothing)
}

/// Not the name: the writers of PNG and PDF know numbers only.
const GREY: &str = "#808080";

/// `qqplot(x, [y])`: the quantiles against those of the normal distribution,
/// or of a second sample. Points on the line: the same shape.
fn qqplot(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "qqplot";
    let sorted = |what: &str, v: &Value| -> R<Vec<f64>> {
        let mut x = to_vec(v).map_err(|err| EvalError { msg: format!("qqplot: {what}: {}", err.msg) })?;
        if let Some(i) = x.iter().position(|v| !v.is_finite()) {
            return e(format!("qqplot: {what} has no number at place {i} -- take the good ones: `x[isfinite(x)]`"));
        }
        if x.len() < 3 {
            return e(format!("qqplot: {what} has {} values, it needs 3 or more", x.len()));
        }
        x.sort_by(f64::total_cmp);
        Ok(x)
    };
    let quantile = |x: &[f64], p: f64| {
        let at = p * (x.len() - 1) as f64;
        let (lo, part) = (at.floor() as usize, at.fract());
        x[lo] + part * (x[(lo + 1).min(x.len() - 1)] - x[lo])
    };
    let x = sorted("x", need(F, "qqplot(x, [y])", args, 0)?)?;
    let y = arg_get(args, 1).map(|v| sorted("y", v)).transpose()?;
    let (across, up, names) = match &y {
        None => {
            let n = x.len() as f64;
            ((0..x.len()).map(|i| norm_inv((i as f64 + 0.5) / n)).collect::<Vec<_>>(), x.clone(), ("Normal quantiles", "Values"))
        }
        Some(y) => {
            let n = x.len().min(y.len());
            let at = |s: &[f64]| (0..n).map(|i| quantile(s, i as f64 / (n - 1) as f64)).collect::<Vec<_>>();
            (at(&x), at(y), ("Quantiles of x", "Quantiles of y"))
        }
    };
    // Through the quartiles: the outer points shall not move the line.
    let (x1, x2, y1, y2) = (quantile(&across, 0.25), quantile(&across, 0.75), quantile(&up, 0.25), quantile(&up, 0.75));
    let (color, label) = (style_str(style, "color"), style_str(style, "label"));
    interp.figures += 1;
    let panel = interp.figure.panel_for_new_series();
    let ends = [across[0], across[across.len() - 1]];
    // First, so that the points have the first colour of the theme.
    panel.series.push(plotting::Series { x: across, y: up, label, marker: "o".into(), color, ..Default::default() });
    if x2 > x1 {
        let slope = (y2 - y1) / (x2 - x1);
        panel.series.push(plotting::Series {
            x: ends.to_vec(),
            y: ends.iter().map(|v| y1 + slope * (v - x1)).collect(),
            marker: "line".into(),
            color: Some(GREY.into()),
            ..Default::default()
        });
    }
    if panel.xlabel.is_none() {
        panel.xlabel = Some(names.0.into());
    }
    if panel.ylabel.is_none() {
        panel.ylabel = Some(names.1.into());
    }
    Ok(Value::Nothing)
}

impl Interp {
    /// `accumarray`, `histcounts` and `distances` of values with a unit.
    pub(crate) fn tally_with_unit(&mut self, f: &str, args: Vec<Value>, seed: Option<u64>, mut style: Vec<(String, Value)>) -> R<Value> {
        let data = if f == "accumarray" { 1 } else { 0 };
        let name = |t: &UnitTag| crate::unit_tag_name(t);
        let Some(tag) = args.get(data).and_then(|v| split(v.clone()).1) else {
            return e(format!("{f}: argument {} has no unit, but another one has", data + 1));
        };
        let mut plain = Vec::with_capacity(args.len());
        for (i, a) in args.into_iter().enumerate() {
            let (v, t) = split(a);
            plain.push(match t {
                Some(_) if f == "accumarray" && i != data => return e("accumarray: only the values have a unit, the positions are plain numbers"),
                Some(t) => self.convert_between(v, t, tag).map_err(|_| EvalError { msg: format!("{f}: {} does not go with {}", name(&t), name(&tag)) })?,
                None if f == "histcounts" && v.as_num().is_err() => return e(format!("histcounts: the edges have no unit, the values are in {}", name(&tag))),
                None if f == "distances" => return e(format!("distances: X is in {}, Y has no unit", name(&tag))),
                None => v,
            });
        }
        for (key, v) in style.iter_mut().filter(|(k, _)| matches!(k.as_str(), "range" | "fill" | "bins")) {
            let (n, t) = split(v.clone());
            *v = match t {
                Some(t) => self.convert_between(n, t, tag).map_err(|_| EvalError { msg: format!("{f}: {key}= is in {}, the values in {}", name(&t), name(&tag)) })?,
                None if key == "bins" && n.as_num().is_ok() || matches!(n, Value::Num(x) if x == 0.0 || x.is_nan()) => n,
                None => return e(format!("{f}: {key}= has no unit, the values are in {}", name(&tag))),
            };
        }
        match f {
            "accumarray" => {
                let like = match plain.get(2) {
                    None => "sum".to_string(),
                    Some(_) => collections::callable_arg(self, &plain, 2, f, "called")?,
                };
                if !matches!(like.as_str(), "sum" | "mean" | "median" | "min" | "max" | "std" | "first" | "last") {
                    return e(format!("accumarray: with values in {} the function is sum, mean, median, min, max, std, first or last -- for another one take the unit off: `values / (1 {})`", name(&tag), name(&tag)));
                }
                let out = self.call_builtin(f, plain, seed, style)?;
                self.reduction_unit(&like, out, tag)
            }
            "distances" => {
                let metric = style.iter().find(|(k, _)| k == "metric").map(|(_, v)| crate::display_value(v));
                let metric = metric.as_deref().unwrap_or("euclidean").to_string();
                let out = self.call_builtin(f, plain, seed, style)?;
                match metric.as_str() {
                    "cosine" | "correlation" | "hamming" | "mahalanobis" => Ok(out),
                    "euclidean" | "manhattan" | "cityblock" | "chebyshev" | "minkowski" => self.reduction_unit("std", out, tag),
                    _ => e(format!("distances: metric={metric} of values in {} has another unit -- take the unit off: `X / (1 {})`", name(&tag), name(&tag))),
                }
            }
            _ => {
                let Value::Record(fields) = self.call_builtin(f, plain, seed, style)? else { unreachable!("histcounts gives a record") };
                let named = fields.iter().map(|(k, v)| {
                    let has = matches!(k.as_str(), "edges" | "centers");
                    (k.clone(), if has { wrap(v.clone(), tag) } else { v.clone() })
                });
                Ok(Value::Record(Arc::new(named.collect())))
            }
        }
    }
}
