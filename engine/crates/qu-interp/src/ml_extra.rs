//! ML builtins added in v0.4.15: `lasso_model`, `elastic_net_model`,
//! `agglomerative`, `mean_shift`, `polynomial_features`, `log_loss`,
//! `balanced_accuracy`, `classification_report` and the one-call `evaluate`.
//!
//! All are pure functions of their arguments. A lasso or elastic net model is
//! an ordinary `Value::Model` with the `coef`/`intercept` fields `ridge_model`
//! has, so `.predict`, `.score` and `save`/`load` treat it the same way.
//!
//! Arguments are read through `arg_get`, `style_entry` and `style_num`, so a
//! surplus argument or an unread keyword is rejected.

use super::ml_prep::{encode, labels_of, Labels};
use super::{
    arg_get, e, looks_like_class_labels, style_entry, to_cow, to_vec, EvalError, ModelHandle, Value, R,
};
use crate::table::{Column, Table};
use qu_core::matrix::Matrix;
use std::sync::Arc;

pub const NAMES: &[&str] = &[
    "agglomerative",
    "balanced_accuracy",
    "classification_report",
    "elastic_net_model",
    "evaluate",
    "lasso_model",
    "log_loss",
    "mean_shift",
    "polynomial_features",
];

/// `notes` is the interpreter's output buffer, for what a builtin here has to
/// say aloud: a fit that did not converge, a choice `evaluate` inferred.
pub fn call(f: &str, args: &[Value], style: &[(String, Value)], notes: &mut String) -> R<Value> {
    match f {
        "lasso_model" | "elastic_net_model" => penalised_model(f, args, style, notes),
        "agglomerative" => agglomerative(args, style),
        "mean_shift" => mean_shift(args, style, notes),
        "polynomial_features" => polynomial_features(args, style),
        "log_loss" => log_loss(args, style),
        "balanced_accuracy" => balanced_accuracy(args),
        "classification_report" => classification_report(args),
        "evaluate" => evaluate(args, style, notes),
        other => e(format!("ml_extra: unknown function `{other}`")),
    }
}

// ---------------------------------------------------------------- arguments

pub(super) fn need<'a>(f: &str, sig: &str, args: &'a [Value], idx: usize) -> R<&'a Value> {
    match arg_get(args, idx) {
        Some(v) => Ok(v),
        None => e(format!("{f}: missing argument {} of {sig}", idx + 1)),
    }
}

fn number(f: &str, what: &str, v: &Value) -> R<f64> {
    v.as_num().map_err(|m| EvalError { msg: format!("{f}: {what}: {m}") })
}

/// A whole number of at least `min`.
fn whole(f: &str, what: &str, v: &Value, min: usize) -> R<usize> {
    let x = number(f, what, v)?;
    if !(x >= min as f64) || x.fract() != 0.0 || x > 1e9 {
        return e(format!("{f}: {what} must be a whole number of at least {min}, got {x}"));
    }
    Ok(x as usize)
}

/// A real, finite `(n, d)` matrix with `n, d >= 1`. A plain vector is one column.
fn data_matrix(f: &str, v: &Value) -> R<Matrix> {
    if matches!(v, Value::Complex(_) | Value::CVec(_) | Value::CMat(_)) {
        return e(format!("{f}: X must be real (complex input is not supported)"));
    }
    let x = v.to_matrix().map_err(|m| EvalError { msg: format!("{f}: X: {m}") })?;
    if x.rows() == 0 || x.cols() == 0 {
        return e(format!("{f}: X is empty"));
    }
    if x.as_slice().iter().any(|v| !v.is_finite()) {
        return e(format!("{f}: X contains NaN or Inf (see `impute`)"));
    }
    Ok(x)
}

fn row_vectors(x: &Matrix) -> Vec<Vec<f64>> {
    (0..x.rows())
        .map(|r| (0..x.cols()).map(|c| x.get(r, c).unwrap_or(f64::NAN)).collect())
        .collect()
}

fn sq_dist(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(p, q)| (p - q) * (p - q)).sum()
}

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Record(Arc::new(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

fn vec_value(v: Vec<f64>) -> Value {
    Value::Vec(Arc::new(v))
}

// ---------------------------------------------------------------- lasso / elastic net

fn soft_threshold(v: f64, t: f64) -> f64 {
    if v > t {
        v - t
    } else if v < -t {
        v + t
    } else {
        0.0
    }
}

struct Penalised {
    coef: Vec<f64>,
    intercept: f64,
    sweeps: usize,
    converged: bool,
}

/// Cyclic coordinate descent for
/// `1/(2n) ||y - b - Xw||^2 + alpha*l1*||w||_1 + alpha*(1-l1)/2 * ||w||^2`
/// on centred data (so the intercept `b` is not penalised). Stops when the
/// optimality (KKT) violation is at most `tol` times `max_j |x_j . y| / n`,
/// the largest gradient at `w = 0`.
fn coordinate_descent(x: &Matrix, y: &[f64], alpha: f64, l1: f64, max_iter: usize, tol: f64) -> Penalised {
    let (n, d) = x.shape();
    let nf = n as f64;
    let mut x_means = vec![0.0; d];
    let columns: Vec<Vec<f64>> = (0..d)
        .map(|j| {
            let raw: Vec<f64> = (0..n).map(|r| x.get(r, j).unwrap_or(0.0)).collect();
            x_means[j] = raw.iter().sum::<f64>() / nf;
            // A constant column is exactly zero once centred; rounding in the
            // mean must not leave it a tiny spurious feature.
            if raw.iter().all(|&v| v == raw[0]) {
                vec![0.0; n]
            } else {
                raw.iter().map(|v| v - x_means[j]).collect()
            }
        })
        .collect();
    let y_mean = y.iter().sum::<f64>() / nf;
    let mut residual: Vec<f64> = y.iter().map(|v| v - y_mean).collect();
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| p * q).sum::<f64>();
    let scale = columns.iter().map(|c| (dot(c, &residual) / nf).abs()).fold(0.0, f64::max);
    let z: Vec<f64> = columns.iter().map(|c| dot(c, c) / nf).collect();
    let (threshold, ridge) = (alpha * l1, alpha * (1.0 - l1));
    let mut coef = vec![0.0; d];
    let mut sweeps = 0;
    let mut converged = scale == 0.0;
    while !converged && sweeps < max_iter {
        sweeps += 1;
        for j in 0..d {
            if z[j] == 0.0 {
                continue;
            }
            let rho = dot(&columns[j], &residual) / nf + z[j] * coef[j];
            let next = soft_threshold(rho, threshold) / (z[j] + ridge);
            let step = next - coef[j];
            if step != 0.0 {
                for (r, v) in residual.iter_mut().zip(&columns[j]) {
                    *r -= v * step;
                }
                coef[j] = next;
            }
        }
        let violation = (0..d)
            .filter(|&j| z[j] != 0.0)
            .map(|j| {
                let g = -dot(&columns[j], &residual) / nf + ridge * coef[j];
                if coef[j] > 0.0 {
                    (g + threshold).abs()
                } else if coef[j] < 0.0 {
                    (g - threshold).abs()
                } else {
                    (g.abs() - threshold).max(0.0)
                }
            })
            .fold(0.0, f64::max);
        converged = violation <= tol * scale;
    }
    let intercept = y_mean - dot(&x_means, &coef);
    Penalised { coef, intercept, sweeps, converged }
}

/// `lasso_model(X, y, alpha, [max_iter=10000], [tol=1e-8])` and
/// `elastic_net_model(X, y, alpha, [l1_ratio=0.5], ...)`.
fn penalised_model(f: &str, args: &[Value], style: &[(String, Value)], notes: &mut String) -> R<Value> {
    let sig = if f == "lasso_model" {
        "lasso_model(X, y, alpha)"
    } else {
        "elastic_net_model(X, y, alpha)"
    };
    let x = data_matrix(f, need(f, sig, args, 0)?)?;
    let y = to_vec(need(f, sig, args, 1)?).map_err(|m| EvalError { msg: format!("{f}: y: {}", m.msg) })?;
    let alpha = number(f, "alpha", need(f, sig, args, 2)?)?;
    if !(alpha >= 0.0) || !alpha.is_finite() {
        return e(format!("{f}: alpha must be a finite number of at least 0, got {alpha}"));
    }
    if y.len() != x.rows() {
        return e(format!("{f}: X has {} rows but y has {} elements", x.rows(), y.len()));
    }
    if y.iter().any(|v| !v.is_finite()) {
        return e(format!("{f}: y contains NaN or Inf"));
    }
    // `l1_ratio=` is read only for the elastic net, so `lasso_model` refuses it.
    let l1 = if f == "lasso_model" {
        1.0
    } else {
        match style_entry(style, "l1_ratio") {
            Some((_, v)) => number(f, "l1_ratio", v)?,
            None => 0.5,
        }
    };
    if !(0.0..=1.0).contains(&l1) {
        return e(format!("{f}: l1_ratio must be between 0 and 1, got {l1}"));
    }
    let max_iter = match style_entry(style, "max_iter") {
        Some((_, v)) => whole(f, "max_iter", v, 1)?,
        None => 10_000,
    };
    let tol = match style_entry(style, "tol") {
        Some((_, v)) => number(f, "tol", v)?,
        None => 1e-8,
    };
    if !(tol > 0.0) {
        return e(format!("{f}: tol must be positive, got {tol}"));
    }

    let fit = coordinate_descent(&x, &y, alpha, l1, max_iter, tol);
    if !fit.converged {
        notes.push_str(&format!(
            "  note: {f} did not converge in {} sweeps (the model's `converged` field is false) -- raise max_iter= or tol=\n",
            fit.sweeps
        ));
    }
    let fitted: Vec<f64> = (0..x.rows())
        .map(|r| {
            fit.intercept + (0..x.cols()).map(|c| x.get(r, c).unwrap_or(0.0) * fit.coef[c]).sum::<f64>()
        })
        .collect();
    let residuals: Vec<f64> = y.iter().zip(&fitted).map(|(a, b)| a - b).collect();
    let y_mean = y.iter().sum::<f64>() / y.len() as f64;
    let ss_res: f64 = residuals.iter().map(|r| r * r).sum();
    let ss_tot: f64 = y.iter().map(|v| (v - y_mean).powi(2)).sum();
    let r2 = if ss_tot > 0.0 {
        1.0 - ss_res / ss_tot
    } else if ss_res == 0.0 {
        1.0
    } else {
        0.0
    };
    let kind = if f == "lasso_model" { "lasso" } else { "elastic_net" };
    let fields = vec![
        ("coef".to_string(), vec_value(fit.coef)),
        ("intercept".to_string(), Value::Num(fit.intercept)),
        ("fitted".to_string(), vec_value(fitted)),
        ("residuals".to_string(), vec_value(residuals)),
        ("r2".to_string(), Value::Num(r2)),
        ("alpha".to_string(), Value::Num(alpha)),
        ("l1_ratio".to_string(), Value::Num(l1)),
        ("n_iter".to_string(), Value::Num(fit.sweeps as f64)),
        ("converged".to_string(), Value::Bool(fit.converged)),
    ];
    Ok(Value::Model(Arc::new(ModelHandle::new(kind, fields))))
}

// ---------------------------------------------------------------- agglomerative

/// Largest `X` the full distance matrix is built for (800 MB of `f64`).
const MAX_AGGLOMERATIVE_ROWS: usize = 10_000;

#[derive(Clone, Copy, PartialEq)]
enum Linkage {
    Single,
    Complete,
    Average,
    Ward,
}

fn linkage_of(f: &str, name: &str) -> R<Linkage> {
    Ok(match name {
        "single" => Linkage::Single,
        "complete" => Linkage::Complete,
        "average" => Linkage::Average,
        "ward" => Linkage::Ward,
        other => return e(format!("{f}: unknown linkage \"{other}\" -- single, complete, average or ward")),
    })
}

/// `agglomerative(X, k, [linkage="ward"], [height=])`: bottom-up clustering
/// cut at `k` clusters or at a height. Returns one 0-based label per row,
/// numbered by first appearance.
fn agglomerative(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "agglomerative";
    const SIG: &str = "agglomerative(X, k, [linkage], [height=])";
    let x = data_matrix(F, need(F, SIG, args, 0)?)?;
    let n = x.rows();
    let height = style_entry(style, "height").map(|(_, v)| number(F, "height=", v)).transpose()?;
    let k = match (arg_get(args, 1), height) {
        (Some(_), Some(_)) => return e(format!("{F}: k and height= both say where to cut -- give one of them")),
        (None, Some(_)) => None,
        _ => Some(whole(F, "k (the number of clusters)", need(F, SIG, args, 1)?, 1)?),
    };
    if let Some(k) = k.filter(|k| *k > n) {
        return e(format!("{F}: k = {k} clusters but X has only {n} rows"));
    }
    let positional = arg_get(args, 2);
    let keyword = style_entry(style, "linkage").map(|(_, v)| v);
    if positional.is_some() && keyword.is_some() {
        return e(format!("{F}: linkage was given twice (third argument and linkage=)"));
    }
    let linkage = match positional.or(keyword) {
        None => Linkage::Ward,
        Some(Value::Str(s)) => linkage_of(F, s)?,
        Some(other) => return e(format!("{F}: linkage must be a string, got {}", other.type_name())),
    };
    let merges = merges_of(F, &x, linkage)?;
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let made = match (k, height) {
        (Some(k), _) => n - k,
        (None, h) => merges.iter().take_while(|m| m.0 <= h.unwrap_or(0.0)).count(),
    };
    for &(_, a, b) in merges.iter().take(made) {
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        parent[rb] = ra;
    }
    let mut label_of_root = vec![usize::MAX; n];
    let mut next = 0;
    let labels = (0..n)
        .map(|i| {
            let r = root(&mut parent, i);
            if label_of_root[r] == usize::MAX {
                label_of_root[r] = next;
                next += 1;
            }
            label_of_root[r] as f64
        })
        .collect();
    Ok(vec_value(labels))
}

/// The merges of `linkage`: (distance, a row of one cluster, a row of the
/// other), the nearest first.
pub(crate) fn merge_tree(f: &str, x: &Value, method: &str) -> R<Vec<(f64, usize, usize)>> {
    merges_of(f, &data_matrix(f, x)?, linkage_of(f, method)?)
}

/// Nearest-neighbour chain with Lance-Williams updates, `O(n^2)` time; valid
/// because all four linkages are reducible. The chain finds merges out of
/// height order, so they are sorted at the end.
#[allow(non_snake_case)]
fn merges_of(F: &str, x: &Matrix, linkage: Linkage) -> R<Vec<(f64, usize, usize)>> {
    let n = x.rows();
    if n > MAX_AGGLOMERATIVE_ROWS {
        return e(format!(
            "{F}: X has {n} rows; the distance matrix is limited to {MAX_AGGLOMERATIVE_ROWS} rows \
             (cluster a sample, or use kmeans)"
        ));
    }

    let points = row_vectors(x);
    // Ward works on squared distances, the others on distances.
    let mut dist = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..i {
            let s = sq_dist(&points[i], &points[j]);
            let v = if linkage == Linkage::Ward { s } else { s.sqrt() };
            dist[i * n + j] = v;
            dist[j * n + i] = v;
        }
    }
    let mut size = vec![1usize; n];
    let mut active = vec![true; n];
    let mut height_of = vec![0.0f64; n];
    // (height, a, b): the clusters holding rows a and b merge at this height.
    let mut merges: Vec<(f64, usize, usize)> = Vec::with_capacity(n.saturating_sub(1));
    let mut chain: Vec<usize> = Vec::new();
    while merges.len() + 1 < n {
        if chain.is_empty() {
            chain.push(active.iter().position(|&a| a).expect("two clusters remain"));
        }
        let (a, b, d) = loop {
            let a = *chain.last().expect("chain is not empty");
            let previous = chain.len().checked_sub(2).map(|i| chain[i]);
            // The nearest neighbour, preferring the previous link on a tie so
            // that the chain always terminates.
            let mut best = previous;
            let mut best_d = previous.map_or(f64::INFINITY, |p| dist[a * n + p]);
            for j in 0..n {
                if active[j] && j != a && (best.is_none() || dist[a * n + j] < best_d) {
                    best = Some(j);
                    best_d = dist[a * n + j];
                }
            }
            let b = best.expect("two clusters remain");
            if previous == Some(b) {
                break (a, b, best_d);
            }
            chain.push(b);
        };
        chain.truncate(chain.len() - 2);
        // Merge b into a.
        let (na, nb) = (size[a] as f64, size[b] as f64);
        for j in 0..n {
            if !active[j] || j == a || j == b {
                continue;
            }
            let (da, db) = (dist[a * n + j], dist[b * n + j]);
            let nj = size[j] as f64;
            let v = match linkage {
                Linkage::Single => da.min(db),
                Linkage::Complete => da.max(db),
                Linkage::Average => (na * da + nb * db) / (na + nb),
                Linkage::Ward => ((na + nj) * da + (nb + nj) * db - nj * d) / (na + nb + nj),
            };
            dist[a * n + j] = v;
            dist[j * n + a] = v;
        }
        // Never below its children, whatever rounding says.
        let height = d.max(height_of[a]).max(height_of[b]);
        height_of[a] = height;
        merges.push((height, a, b));
        size[a] += size[b];
        active[b] = false;
    }
    // Stable, so equal heights keep the order they were made in.
    merges.sort_by(|p, q| p.0.total_cmp(&q.0));
    if linkage == Linkage::Ward {
        merges.iter_mut().for_each(|m| m.0 = m.0.max(0.0).sqrt());
    }
    Ok(merges)
}

// ---------------------------------------------------------------- mean shift

/// `mean_shift(X, bandwidth, [max_iter=300])`: flat-kernel mean shift, started
/// from every row. Returns `{labels, centers}`.
fn mean_shift(args: &[Value], style: &[(String, Value)], notes: &mut String) -> R<Value> {
    const F: &str = "mean_shift";
    const SIG: &str = "mean_shift(X, bandwidth)";
    let x = data_matrix(F, need(F, SIG, args, 0)?)?;
    let bandwidth = number(F, "bandwidth", need(F, SIG, args, 1)?)?;
    if !(bandwidth > 0.0) || !bandwidth.is_finite() {
        return e(format!("{F}: bandwidth must be a positive number, got {bandwidth}"));
    }
    let max_iter = match style_entry(style, "max_iter") {
        Some((_, v)) => whole(F, "max_iter", v, 1)?,
        None => 300,
    };
    let points = row_vectors(&x);
    let (n, d) = x.shape();
    let radius2 = bandwidth * bandwidth;
    let still2 = (1e-6 * bandwidth).powi(2);
    // (center, number of rows within the bandwidth of it)
    let mut modes: Vec<(Vec<f64>, usize)> = Vec::with_capacity(n);
    let mut unfinished = 0;
    for start in &points {
        let mut center = start.clone();
        let mut still = false;
        for _ in 0..max_iter {
            let mut sum = vec![0.0; d];
            let mut inside = 0;
            for p in &points {
                if sq_dist(p, &center) <= radius2 {
                    for (s, v) in sum.iter_mut().zip(p) {
                        *s += v;
                    }
                    inside += 1;
                }
            }
            // The mean of a ball's points always has points within the ball's
            // radius of it, so this only guards against rounding.
            if inside == 0 {
                still = true;
                break;
            }
            sum.iter_mut().for_each(|s| *s /= inside as f64);
            let moved = sq_dist(&sum, &center);
            center = sum;
            if moved <= still2 {
                still = true;
                break;
            }
        }
        unfinished += usize::from(!still);
        let support = points.iter().filter(|p| sq_dist(p, &center) <= radius2).count();
        modes.push((center, support));
    }
    if unfinished > 0 {
        notes.push_str(&format!(
            "  note: mean_shift: {unfinished} of {n} starting points were still moving after \
             {max_iter} iterations -- raise max_iter=\n"
        ));
    }
    // Strongest first (coordinates break ties); a mode within one bandwidth of
    // a stronger one is the same mode.
    modes.sort_by(|p, q| {
        q.1.cmp(&p.1).then_with(|| {
            p.0.iter()
                .zip(&q.0)
                .map(|(a, b)| a.total_cmp(b))
                .find(|o| o.is_ne())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    let mut centers: Vec<Vec<f64>> = Vec::new();
    for (c, _) in modes {
        if centers.iter().all(|k| sq_dist(k, &c) > radius2) {
            centers.push(c);
        }
    }
    let labels = points
        .iter()
        .map(|p| {
            (0..centers.len())
                .min_by(|&i, &j| sq_dist(p, &centers[i]).total_cmp(&sq_dist(p, &centers[j])))
                .expect("at least one center") as f64
        })
        .collect();
    let k = centers.len();
    let mut data = vec![0.0; k * d];
    for (r, c) in centers.iter().enumerate() {
        for (j, v) in c.iter().enumerate() {
            data[j * k + r] = *v;
        }
    }
    Ok(record(vec![
        ("labels", vec_value(labels)),
        ("centers", Value::Mat(Arc::new(Matrix::from_col_major(k, d, data)))),
    ]))
}

// ---------------------------------------------------------------- polynomial features

/// Largest output, in matrix elements.
const MAX_POLYNOMIAL_CELLS: u128 = 20_000_000;

/// `polynomial_features(X, [degree=2], [bias=false])`: every product of the
/// columns of total degree 1 to `degree`, degree by degree and, within a
/// degree, in the order of the column indices (for columns a, b at degree 2:
/// a, b, a*a, a*b, b*b). `bias=true` puts a column of ones first.
fn polynomial_features(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "polynomial_features";
    let x = data_matrix(F, need(F, "polynomial_features(X, [degree])", args, 0)?)?;
    let degree = match arg_get(args, 1) {
        Some(v) => whole(F, "degree", v, 1)?,
        None => 2,
    };
    let bias = match style_entry(style, "bias") {
        Some((_, Value::Bool(b))) => *b,
        Some((_, other)) => {
            return e(format!("{F}: bias must be true or false, got {}", other.type_name()))
        }
        None => false,
    };
    let (n, d) = x.shape();
    // C(d + degree, degree) terms including the constant, stopping early once
    // it is clearly too many.
    let mut terms: u128 = 1;
    for i in 1..=degree as u128 {
        terms = terms * (d as u128 + i) / i;
        if terms.saturating_mul(n as u128) > MAX_POLYNOMIAL_CELLS {
            return e(format!(
                "{F}: degree {degree} on {d} columns and {n} rows is more than {MAX_POLYNOMIAL_CELLS} elements"
            ));
        }
    }
    let base: Vec<Vec<f64>> = (0..d)
        .map(|j| (0..n).map(|r| x.get(r, j).unwrap_or(0.0)).collect())
        .collect();
    let mut data: Vec<f64> = Vec::new();
    let mut cols = 0;
    if bias {
        data.extend(std::iter::repeat_n(1.0, n));
        cols += 1;
    }
    // Each term remembers its last column index, so the next degree only
    // appends indices at or after it and no product appears twice.
    let mut level: Vec<(usize, Vec<f64>)> = base.iter().cloned().enumerate().collect();
    for step in 1..=degree {
        for (_, column) in &level {
            data.extend_from_slice(column);
            cols += 1;
        }
        if step == degree {
            break;
        }
        let mut next = Vec::new();
        for (last, column) in &level {
            for j in *last..d {
                next.push((j, column.iter().zip(&base[j]).map(|(a, b)| a * b).collect()));
            }
        }
        level = next;
    }
    Ok(Value::Mat(Arc::new(Matrix::from_col_major(n, cols, data))))
}

// ---------------------------------------------------------------- evaluate

/// `evaluate(y_true, y_pred, [kind=])`: the metric record for a
/// classification or a regression.
///
/// Without `kind=`: strings are classes; numbers are classes when `y_true`
/// passes the test `knn_model` and the tree models use
/// (`looks_like_class_labels`: at least 4 values, whole numbers running
/// consecutively from 0 or 1, 2 to 10 distinct, with repeats). Anything else
/// is a regression. An inferred choice is printed.
fn evaluate(args: &[Value], style: &[(String, Value)], notes: &mut String) -> R<Value> {
    const F: &str = "evaluate";
    const SIG: &str = "evaluate(y_true, y_pred)";
    let y_true = need(F, SIG, args, 0)?;
    let y_pred = need(F, SIG, args, 1)?;
    let asked = match style_entry(style, "kind") {
        None => None,
        Some((_, Value::Str(s))) if s == "classification" => Some(true),
        Some((_, Value::Str(s))) if s == "regression" => Some(false),
        Some((_, other)) => {
            let shown = match other {
                Value::Str(s) => format!("\"{s}\""),
                v => v.type_name().to_string(),
            };
            return e(format!("{F}: kind={shown} -- use \"classification\" or \"regression\""));
        }
    };
    let strings = matches!(y_true, Value::List(l) if l.iter().any(|v| matches!(v, Value::Str(_))));
    let classification = match asked {
        Some(c) => c,
        None if strings => true,
        None => {
            let y = to_vec(y_true).map_err(|m| EvalError { msg: format!("{F}: y_true: {}", m.msg) })?;
            let labels = looks_like_class_labels(&y);
            if labels {
                // Scores against class labels are ambiguous: say so instead
                // of picking a side.
                if let Ok(p) = to_vec(y_pred) {
                    if let Some(bad) = p.iter().find(|v| v.is_finite() && v.fract() != 0.0) {
                        return e(format!(
                            "{F}: y_true looks like class labels but y_pred holds {bad}. For a \
                             classifier pass predicted labels (for two classes, `p > 0.5`); if the \
                             target is a quantity pass kind=\"regression\""
                        ));
                    }
                }
            }
            if !y.is_empty() {
                let (kind, other) = if labels {
                    ("classification", "regression")
                } else {
                    ("regression", "classification")
                };
                notes.push_str(&format!(
                    "  note: {F} inferred kind=\"{kind}\" from y_true -- pass kind=\"{other}\" if that is wrong\n"
                ));
            }
            labels
        }
    };

    if classification {
        let c = confusion(F, y_true, y_pred)?;
        let per_class = c.per_class();
        let k = per_class.len();
        let mean = |pick: fn(&(f64, f64, f64, usize)) -> f64| per_class.iter().map(pick).sum::<f64>() / k as f64;
        let mut counts = vec![0.0; k * k];
        for (r, row) in c.counts.iter().enumerate() {
            for (col, &v) in row.iter().enumerate() {
                counts[col * k + r] = v as f64;
            }
        }
        return Ok(record(vec![
            ("kind", Value::Str("classification".to_string().into())),
            ("n", Value::Num(c.n as f64)),
            ("accuracy", Value::Num(c.accuracy())),
            ("balanced_accuracy", Value::Num(c.balanced_accuracy())),
            ("precision", Value::Num(mean(|r| r.0))),
            ("recall", Value::Num(mean(|r| r.1))),
            ("f1", Value::Num(mean(|r| r.2))),
            ("classes", c.classes.clone()),
            ("confusion", Value::Mat(Arc::new(Matrix::from_col_major(k, k, counts)))),
            ("report", c.report()?),
        ]));
    }

    let numbers = |what: &str, v: &Value| -> R<Vec<f64>> {
        let x = to_vec(v).map_err(|m| EvalError {
            msg: format!("{F}: a regression needs numbers, but {what}: {}", m.msg),
        })?;
        if x.iter().any(|v| !v.is_finite()) {
            return e(format!("{F}: {what} contains NaN or Inf"));
        }
        Ok(x)
    };
    let y = numbers("y_true", y_true)?;
    let p = numbers("y_pred", y_pred)?;
    if y.len() != p.len() {
        return e(format!("{F}: y_true has {} values but y_pred has {}", y.len(), p.len()));
    }
    if y.is_empty() {
        return e(format!("{F}: y_true is empty"));
    }
    let n = y.len() as f64;
    let errors: Vec<f64> = p.iter().zip(&y).map(|(p, a)| p - a).collect();
    let ss_res: f64 = errors.iter().map(|d| d * d).sum();
    let y_mean = y.iter().sum::<f64>() / n;
    let ss_tot: f64 = y.iter().map(|v| (v - y_mean).powi(2)).sum();
    // Undefined for a constant target (the `r2` builtin errors there).
    let r2 = if y.iter().all(|&v| v == y[0]) { f64::NAN } else { 1.0 - ss_res / ss_tot };
    Ok(record(vec![
        ("kind", Value::Str("regression".to_string().into())),
        ("n", Value::Num(n)),
        ("r2", Value::Num(r2)),
        ("mse", Value::Num(ss_res / n)),
        ("rmse", Value::Num((ss_res / n).sqrt())),
        ("mae", Value::Num(errors.iter().map(|d| d.abs()).sum::<f64>() / n)),
        ("max_error", Value::Num(errors.iter().fold(0.0, |m: f64, d| m.max(d.abs())))),
        ("mean_error", Value::Num(errors.iter().sum::<f64>() / n)),
    ]))
}

// ---------------------------------------------------------------- classification metrics

/// Numeric class labels must be whole numbers: a score such as 0.7 compared as
/// a label would silently count as a class that nothing matches.
fn require_labels(f: &str, what: &str, labels: &Labels) -> R<()> {
    if let Labels::Num(v) = labels {
        if let Some(bad) = v.iter().find(|x| x.fract() != 0.0) {
            return e(format!(
                "{f}: {what} holds {bad}, which is not a class label -- these are class labels, \
                 so turn scores or probabilities into labels first (for two classes, `p > 0.5`)"
            ));
        }
    }
    Ok(())
}

/// True and predicted labels, encoded against the sorted union of their
/// classes.
pub(super) struct Confusion {
    /// The classes, in sorted order.
    pub classes: Value,
    /// `counts[actual][predicted]`.
    pub counts: Vec<Vec<usize>>,
    pub n: usize,
}

pub(super) fn confusion(f: &str, y_true: &Value, y_pred: &Value) -> R<Confusion> {
    let a = labels_of(f, "y_true", y_true)?;
    let b = labels_of(f, "y_pred", y_pred)?;
    if a.len() != b.len() {
        return e(format!("{f}: y_true has {} labels but y_pred has {}", a.len(), b.len()));
    }
    if a.len() == 0 {
        return e(format!("{f}: y_true is empty"));
    }
    require_labels(f, "y_true", &a)?;
    require_labels(f, "y_pred", &b)?;
    let n = a.len();
    let joined = match (a, b) {
        (Labels::Num(mut p), Labels::Num(q)) => {
            p.extend(q);
            Labels::Num(p)
        }
        (Labels::Str(mut p), Labels::Str(q)) => {
            p.extend(q);
            Labels::Str(p)
        }
        _ => return e(format!("{f}: y_true and y_pred must both be numbers or both be strings")),
    };
    let (codes, classes) = encode(&joined);
    let k = codes.iter().max().map_or(0, |m| m + 1);
    if k > 10_000 {
        return e(format!("{f}: {k} distinct classes; this looks like continuous data, not labels"));
    }
    let mut counts = vec![vec![0usize; k]; k];
    for i in 0..n {
        counts[codes[i]][codes[n + i]] += 1;
    }
    Ok(Confusion { classes, counts, n })
}

impl Confusion {
    /// Per class: precision, recall, F1 and support (rows of `y_true`). A
    /// ratio with nothing to divide by is 0, as in `precision`/`recall`/`f1`.
    pub fn per_class(&self) -> Vec<(f64, f64, f64, usize)> {
        let k = self.counts.len();
        (0..k)
            .map(|c| {
                let tp = self.counts[c][c] as f64;
                let support: usize = self.counts[c].iter().sum();
                let predicted: usize = (0..k).map(|r| self.counts[r][c]).sum();
                let p = if predicted == 0 { 0.0 } else { tp / predicted as f64 };
                let r = if support == 0 { 0.0 } else { tp / support as f64 };
                let f1 = if p + r == 0.0 { 0.0 } else { 2.0 * p * r / (p + r) };
                (p, r, f1, support)
            })
            .collect()
    }

    pub fn accuracy(&self) -> f64 {
        (0..self.counts.len()).map(|c| self.counts[c][c]).sum::<usize>() as f64 / self.n as f64
    }

    /// Mean recall over the classes that occur in `y_true`.
    pub fn balanced_accuracy(&self) -> f64 {
        let present: Vec<f64> = self.per_class().iter().filter(|c| c.3 > 0).map(|c| c.1).collect();
        present.iter().sum::<f64>() / present.len() as f64
    }

    pub fn report(&self) -> R<Value> {
        let rows = self.per_class();
        let class = match &self.classes {
            Value::Vec(v) => Column::Num(v.to_vec().into()),
            Value::List(l) => Column::Str(
                l.iter()
                    .map(|v| match v {
                        Value::Str(s) => s.to_string(),
                        _ => String::new().into(),
                    })
                    .collect(),
            ),
            _ => Column::Num(Vec::new().into()),
        };
        let column = |pick: fn(&(f64, f64, f64, usize)) -> f64| Column::Num(rows.iter().map(pick).collect());
        let table = Table::from_columns(vec![
            ("class".to_string(), class),
            ("precision".to_string(), column(|r| r.0)),
            ("recall".to_string(), column(|r| r.1)),
            ("f1".to_string(), column(|r| r.2)),
            ("support".to_string(), column(|r| r.3 as f64)),
        ])
        .map_err(|msg| EvalError { msg })?;
        Ok(Value::Table(Arc::new(table)))
    }
}

fn balanced_accuracy(args: &[Value]) -> R<Value> {
    const F: &str = "balanced_accuracy";
    const SIG: &str = "balanced_accuracy(y_true, y_pred)";
    let c = confusion(F, need(F, SIG, args, 0)?, need(F, SIG, args, 1)?)?;
    Ok(Value::Num(c.balanced_accuracy()))
}

fn classification_report(args: &[Value]) -> R<Value> {
    const F: &str = "classification_report";
    const SIG: &str = "classification_report(y_true, y_pred)";
    confusion(F, need(F, SIG, args, 0)?, need(F, SIG, args, 1)?)?.report()
}

/// `log_loss(y_true, p, [eps=1e-15])`: the mean of `-ln(p of the true class)`.
/// `p` is a vector of probabilities of class 1 (labels 0/1), or an `(n, K)`
/// matrix of class probabilities (labels 0 to K-1).
fn log_loss(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "log_loss";
    const SIG: &str = "log_loss(y_true, p)";
    let y_value = need(F, SIG, args, 0)?;
    let p_value = need(F, SIG, args, 1)?;
    let eps = match style_entry(style, "eps") {
        Some((_, v)) => number(F, "eps", v)?,
        None => 1e-15,
    };
    if !(eps > 0.0 && eps < 0.5) {
        return e(format!("{F}: eps must be between 0 and 0.5, got {eps}"));
    }
    let y = to_cow(y_value).map_err(|m| EvalError { msg: format!("{F}: y_true: {}", m.msg) })?;
    if y.is_empty() {
        return e(format!("{F}: y_true is empty"));
    }
    let n = y.len();
    let clip = |p: f64| p.clamp(eps, 1.0 - eps);
    let probability = |p: f64| -> R<f64> {
        if (0.0..=1.0).contains(&p) {
            Ok(p)
        } else {
            e(format!("{F}: {p} is not a probability (it must be between 0 and 1)"))
        }
    };
    let mut total = 0.0;
    match p_value {
        Value::Mat(m) if m.cols() >= 2 && m.rows() == n => {
            let k = m.cols();
            for i in 0..n {
                let class = y[i];
                if !(class >= 0.0 && class.fract() == 0.0 && class < k as f64) {
                    return e(format!(
                        "{F}: with a {n}x{k} probability matrix the labels must be 0 to {}, found {class}",
                        k - 1
                    ));
                }
                let mut sum = 0.0;
                for c in 0..k {
                    sum += probability(m.get(i, c).unwrap_or(f64::NAN))?;
                }
                if (sum - 1.0).abs() > 1e-6 {
                    return e(format!("{F}: row {i} of p sums to {sum}, not 1"));
                }
                total -= clip(m.get(i, class as usize).unwrap_or(f64::NAN)).ln();
            }
        }
        _ => {
            if let Value::Mat(m) = p_value {
                if m.rows() > 1 && m.cols() > 1 {
                    return e(format!(
                        "{F}: p is {}x{} but y_true has {n} labels; it needs one row per label",
                        m.rows(),
                        m.cols()
                    ));
                }
            }
            let p = to_cow(p_value).map_err(|m| EvalError { msg: format!("{F}: p: {}", m.msg) })?;
            if p.len() != n {
                return e(format!("{F}: y_true has {n} labels but p has {} values", p.len()));
            }
            for (&label, &q) in y.iter().zip(p.iter()) {
                if label != 0.0 && label != 1.0 {
                    return e(format!(
                        "{F}: with one probability per row the labels must be 0 or 1, found {label} \
                         (for more classes pass an (n, K) matrix)"
                    ));
                }
                let q = probability(q)?;
                total -= if label == 1.0 { clip(q).ln() } else { clip(1.0 - q).ln() };
            }
        }
    }
    Ok(Value::Num(total / n as f64))
}
