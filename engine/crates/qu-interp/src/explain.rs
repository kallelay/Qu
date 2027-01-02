//! Explaining models and choosing features: `shap_values`, `lime_explain`,
//! `partial_dependence`, `mutual_info_regression`, `mrmr`, and the plots
//! `plot_shap` and `plot_lime`.
//!
//! The explainers work on any fitted model (trees, forests, boosting,
//! regressions, neural nets) or on a plain function of a matrix, because
//! they only ever ask it for predictions.

use super::*;

pub(crate) const NAMES: &[&str] = &[
    "lime_explain",
    "mrmr",
    "mutual_info_regression",
    "partial_dependence",
    "plot_lime",
    "plot_shap",
    "shap_values",
];

fn text(v: &str) -> Value {
    Value::Str(v.into())
}

fn nums(v: Vec<f64>) -> Value {
    Value::Vec(Arc::new(v))
}

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Record(Arc::new(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

fn field<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Record(r) => r.iter().find(|(k, _)| k == key).map(|(_, v)| v),
        Value::Model(m) => m.field(key),
        _ => None,
    }
}

fn draw(interp: &mut Interp, f: &str, args: Vec<Value>) -> R<()> {
    interp.call_builtin(f, args, None, Vec::new())?;
    Ok(())
}

fn matrix_of(who: &str, v: Option<&Value>, what: &str) -> R<Matrix> {
    let v = v.ok_or_else(|| EvalError { msg: format!("{who}: needs {what}") })?;
    let m = v.to_matrix().map_err(|msg| EvalError { msg: format!("{who}: {what}: {msg}") })?;
    if m.rows() == 0 || m.cols() == 0 {
        return e(format!("{who}: {what} is empty"));
    }
    Ok(m)
}

fn rows_to_matrix(rows: Vec<Vec<f64>>) -> R<Matrix> {
    Matrix::from_rows(&rows).map_err(|se| EvalError { msg: se.to_string() })
}

// ----------------------------------------------------------------- predictions

/// What the explainers ask of a model: one number per input row.
struct Predictor {
    model: Value,
    output: Option<usize>,
}

impl Predictor {
    fn new(who: &str, model: Option<&Value>, style: &[(String, Value)]) -> R<Self> {
        let model = model.ok_or_else(|| EvalError { msg: format!("{who}: needs a fitted model (or a function of a matrix) as the first argument") })?.clone();
        if !matches!(model, Value::Model(_) | Value::Func(_)) {
            return e(format!("{who}: the first argument must be a fitted model or a function of a matrix, found {}", model.type_name()));
        }
        let output = style_num(style, "output").map(|v| v as usize);
        Ok(Predictor { model, output })
    }

    /// For each column its categories, when the model has them: a number between
    /// two of those means nothing.
    fn categories(&self, d: usize) -> Vec<Option<Vec<f64>>> {
        match &self.model {
            Value::Model(m) if boosting::is(m) => boosting::categories_of(m, d),
            _ => vec![None; d],
        }
    }

    /// The names of the `d` columns, if the model learned from a table. The
    /// answers have the order of these, whatever order X has.
    fn names(&self, d: usize) -> Option<Value> {
        match &self.model {
            Value::Model(m) => match m.field("feature_names") {
                Some(names @ Value::List(l)) if l.len() == d => Some(names.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    fn call(&self, interp: &mut Interp, who: &str, x: Matrix) -> R<Vec<f64>> {
        let n = x.rows();
        let out = match &self.model {
            Value::Model(m) => interp.call_builtin("predict", vec![self.model.clone(), as_learned(m, x)], None, Vec::new())?,
            other => interp.call_fn_args(other, vec![Value::Mat(Arc::new(x))])?,
        };
        let (cols, data): (usize, Vec<Vec<f64>>) = match &out {
            Value::Mat(m) => {
                if m.rows() != n {
                    return e(format!("{who}: the model returned {} rows for {n} inputs", m.rows()));
                }
                (m.cols(), (0..n).map(|r| matrix_row(m, r)).collect())
            }
            Value::Vec(v) => {
                if v.len() != n {
                    return e(format!("{who}: the model returned {} values for {n} inputs", v.len()));
                }
                (1, v.iter().map(|x| vec![*x]).collect())
            }
            Value::Num(v) if n == 1 => (1, vec![vec![*v]]),
            other => return e(format!("{who}: the model returned {}, expected one number per row", other.type_name())),
        };
        let col = match (self.output, cols) {
            (Some(c), _) if c < cols => c,
            (Some(c), _) => return e(format!("{who}: output={c} but the model has {cols} outputs (0 to {})", cols - 1)),
            (None, 1) => 0,
            (None, _) => {
                return e(format!(
                    "{who}: the model returns {cols} outputs per row; say which to explain with output= (0 to {})",
                    cols - 1
                ))
            }
        };
        let out: Vec<f64> = data.iter().map(|r| r[col]).collect();
        if let Some(bad) = out.iter().position(|v| !v.is_finite()) {
            return e(format!("{who}: the model returned {} for input {bad}", out[bad]));
        }
        Ok(out)
    }
}

// ----------------------------------------------------------------------- SHAP

fn factorials(n: usize) -> Vec<f64> {
    let mut f = vec![1.0; n + 1];
    for i in 1..=n {
        f[i] = f[i - 1] * i as f64;
    }
    f
}

/// Background rows: all of them, or an even-stride subset of at most `cap`.
fn pick_background(bg: &Matrix, cap: usize) -> Matrix {
    let n = bg.rows();
    if n <= cap {
        return bg.clone();
    }
    let rows: Vec<Vec<f64>> = (0..cap).map(|i| matrix_row(bg, i * n / cap)).collect();
    Matrix::from_rows(&rows).expect("rows share a width")
}

/// Exact interventional Shapley values for one row: every subset of features
/// takes the row's values and the rest come from each background row.
fn shap_exact(interp: &mut Interp, p: &Predictor, x: &[f64], bg: &Matrix) -> R<Vec<f64>> {
    let d = x.len();
    let b = bg.rows();
    let masks = 1usize << d;
    let mut rows = Vec::with_capacity(masks * b);
    for mask in 0..masks {
        for r in 0..b {
            let mut z = matrix_row(bg, r);
            for j in 0..d {
                if mask >> j & 1 == 1 {
                    z[j] = x[j];
                }
            }
            rows.push(z);
        }
    }
    let preds = p.call(interp, "shap_values", rows_to_matrix(rows)?)?;
    let v: Vec<f64> = (0..masks).map(|m| preds[m * b..(m + 1) * b].iter().sum::<f64>() / b as f64).collect();
    let fact = factorials(d);
    let mut phi = vec![0.0; d];
    for (i, slot) in phi.iter_mut().enumerate() {
        for mask in 0..masks {
            if mask >> i & 1 == 1 {
                continue;
            }
            let s = mask.count_ones() as usize;
            let w = fact[s] * fact[d - s - 1] / fact[d];
            *slot += w * (v[mask | 1 << i] - v[mask]);
        }
    }
    Ok(phi)
}

/// Shapley values by sampling feature orderings (each paired with its
/// reverse), each walking one background row into the explained row.
fn shap_sampled(interp: &mut Interp, p: &Predictor, x: &[f64], bg: &Matrix, orderings: usize, rng: &mut Rng) -> R<Vec<f64>> {
    let d = x.len();
    let mut chains: Vec<(Vec<usize>, usize)> = Vec::new();
    for _ in 0..orderings {
        let mut order: Vec<usize> = (0..d).collect();
        for i in (1..d).rev() {
            order.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
        }
        let b = (rng.next_u64() % bg.rows() as u64) as usize;
        let mut rev = order.clone();
        rev.reverse();
        chains.push((order, b));
        chains.push((rev, b));
    }
    let mut rows = Vec::with_capacity(chains.len() * (d + 1));
    for (order, b) in &chains {
        let mut z = matrix_row(bg, *b);
        rows.push(z.clone());
        for &j in order {
            z[j] = x[j];
            rows.push(z.clone());
        }
    }
    let preds = p.call(interp, "shap_values", rows_to_matrix(rows)?)?;
    let mut phi = vec![0.0; d];
    for (c, (order, _)) in chains.iter().enumerate() {
        let at = c * (d + 1);
        for (step, &j) in order.iter().enumerate() {
            phi[j] += preds[at + step + 1] - preds[at + step];
        }
    }
    for v in phi.iter_mut() {
        *v /= chains.len() as f64;
    }
    Ok(phi)
}

fn shap_values(interp: &mut Interp, args: &[Value], style: &[(String, Value)], seed: Option<u64>) -> R<Value> {
    let p = Predictor::new("shap_values", arg_get(args, 0), style)?;
    let mut x = matrix_of("shap_values", arg_get(args, 1), "the rows to explain, X")?;
    let bg_given = style_entry(style, "background").map(|(_, v)| matrix_of("shap_values", Some(v), "background=")).transpose()?;
    // One point may be a plain vector, as for `predict`.
    if let (Some(Value::Vec(point)), Some(bg)) = (arg_get(args, 1), &bg_given) {
        if bg.cols() > 1 && point.len() == bg.cols() {
            x = Matrix::from_col_major(1, point.len(), point.to_vec());
        }
    }
    let d = x.cols();
    let bg_all = match bg_given {
        Some(m) => m,
        None if x.rows() >= 5 => x.clone(),
        None => return e("shap_values: with fewer than 5 rows to explain, pass background= (your training data); the rows themselves are no baseline"),
    };
    if bg_all.cols() != d {
        return e(format!("shap_values: X has {d} columns but background has {}", bg_all.cols()));
    }
    let cap = style_num(style, "max_background").unwrap_or(100.0) as usize;
    if cap == 0 {
        return e("shap_values: max_background must be at least 1");
    }
    let bg = pick_background(&bg_all, cap);
    let samples = style_num(style, "samples").unwrap_or(100.0) as usize;
    if samples == 0 {
        return e("shap_values: samples must be at least 1");
    }
    let method = style_str(style, "method").unwrap_or_else(|| "auto".to_string());
    let exact = match method.as_str() {
        "auto" => d <= 8,
        "exact" => {
            if d > 12 {
                return e(format!("shap_values: method=\"exact\" tries every subset of the features and stops at 12 columns; X has {d}. Use method=\"sampling\""));
            }
            true
        }
        "sampling" => false,
        other => return e(format!("shap_values: unknown method `{other}`, expected \"auto\", \"exact\" or \"sampling\"")),
    };
    let mut rng = Rng::new(seed.unwrap_or(0));
    let base = p.call(interp, "shap_values", bg.clone())?;
    let base_value = base.iter().sum::<f64>() / base.len() as f64;
    let predictions = p.call(interp, "shap_values", x.clone())?;
    let mut rows = Vec::with_capacity(x.rows());
    for r in 0..x.rows() {
        let xr = matrix_row(&x, r);
        rows.push(if exact { shap_exact(interp, &p, &xr, &bg)? } else { shap_sampled(interp, &p, &xr, &bg, samples, &mut rng)? });
    }
    let importance: Vec<f64> = (0..d).map(|j| rows.iter().map(|r| r[j].abs()).sum::<f64>() / rows.len() as f64).collect();
    let mut out = vec![
        ("values", Value::Mat(Arc::new(rows_to_matrix(rows)?))),
        ("base", Value::Num(base_value)),
        ("prediction", nums(predictions)),
        ("importance", nums(importance)),
        ("method", text(if exact { "exact" } else { "sampling" })),
        ("background", Value::Num(bg.rows() as f64)),
    ];
    out.extend(p.names(d).map(|names| ("features", names)));
    Ok(record(out))
}

// ----------------------------------------------------------------------- LIME

/// Solves `a x = b` for a small dense system (Gaussian elimination, partial
/// pivoting). `None` when singular.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| a[i][col].abs().partial_cmp(&a[j][col].abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        if a[pivot][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for r in col + 1..n {
            let f = a[r][col] / a[col][col];
            for c in col..n {
                a[r][c] -= f * a[col][c];
            }
            b[r] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|c| a[r][c] * x[c]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    Some(x)
}

/// Weighted ridge regression of `y` on the columns `cols` of `z`, with an
/// intercept that is not penalised. Returns `(coefficients, intercept)`.
fn weighted_ridge(z: &[Vec<f64>], y: &[f64], w: &[f64], cols: &[usize], alpha: f64) -> Option<(Vec<f64>, f64)> {
    let wsum: f64 = w.iter().sum();
    let k = cols.len();
    let zmean: Vec<f64> = cols.iter().map(|&c| z.iter().zip(w).map(|(r, wi)| r[c] * wi).sum::<f64>() / wsum).collect();
    let ymean = y.iter().zip(w).map(|(v, wi)| v * wi).sum::<f64>() / wsum;
    let mut a = vec![vec![0.0; k]; k];
    let mut b = vec![0.0; k];
    for ((row, &yi), &wi) in z.iter().zip(y).zip(w) {
        let c: Vec<f64> = cols.iter().enumerate().map(|(i, &col)| row[col] - zmean[i]).collect();
        for i in 0..k {
            b[i] += wi * c[i] * (yi - ymean);
            for j in 0..k {
                a[i][j] += wi * c[i] * c[j];
            }
        }
    }
    for (i, row) in a.iter_mut().enumerate() {
        row[i] += alpha;
    }
    let coef = solve(a, b)?;
    let intercept = ymean - coef.iter().zip(&zmean).map(|(c, m)| c * m).sum::<f64>();
    Some((coef, intercept))
}

fn lime_explain(interp: &mut Interp, args: &[Value], style: &[(String, Value)], seed: Option<u64>) -> R<Value> {
    let p = Predictor::new("lime_explain", arg_get(args, 0), style)?;
    let x = matrix_of("lime_explain", arg_get(args, 1), "the training data, X")?;
    let (n, d) = x.shape();
    let instance = match arg_get(args, 2) {
        Some(Value::Num(i)) => {
            if *i < 0.0 || *i as usize >= n || i.fract() != 0.0 {
                return e(format!("lime_explain: row {i} is not a row of X (0 to {})", n - 1));
            }
            matrix_row(&x, *i as usize)
        }
        Some(v) => to_vec(v)?,
        None => return e("lime_explain(model, X, row): needs the row to explain, a row number or a vector"),
    };
    if instance.len() != d {
        return e(format!("lime_explain: the row has {} values but X has {d} columns", instance.len()));
    }
    let samples = style_num(style, "samples").unwrap_or(2000.0) as usize;
    if samples < 10 {
        return e("lime_explain: samples must be at least 10");
    }
    let kernel_width = style_num(style, "kernel_width").unwrap_or(0.75 * (d as f64).sqrt());
    if kernel_width <= 0.0 {
        return e("lime_explain: kernel_width must be positive");
    }
    let alpha = style_num(style, "alpha").unwrap_or(1.0);
    if alpha <= 0.0 {
        return e("lime_explain: alpha must be positive");
    }
    let n_features = (style_num(style, "n_features").unwrap_or(d.min(10) as f64) as usize).clamp(1, d);

    // A category is the one of the row (1) or another one (0), taken from the
    // data; a number varies around its mean.
    let kinds: Vec<bool> = p.categories(d).iter().map(Option::is_some).collect();
    // Missing values say nothing about where the others lie.
    let (mean, sd): (Vec<f64>, Vec<f64>) = (0..d)
        .map(|j| {
            if kinds[j] {
                return (0.0, 1.0);
            }
            let c: Vec<f64> = matrix_col(&x, j).into_iter().filter(|v| !v.is_nan()).collect();
            let mean = c.iter().sum::<f64>() / c.len().max(1) as f64;
            let var = c.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / c.len().saturating_sub(1).max(1) as f64;
            (mean, if var > 0.0 { var.sqrt() } else { 1.0 })
        })
        .unzip();
    // A value that the row lacks counts as the mean.
    let xs: Vec<f64> = (0..d)
        .map(|j| match instance[j] {
            _ if kinds[j] => 1.0,
            v if v.is_nan() => 0.0,
            v => (v - mean[j]) / sd[j],
        })
        .collect();

    let mut rng = Rng::new(seed.unwrap_or(0));
    let mut z: Vec<Vec<f64>> = Vec::with_capacity(samples);
    let mut batch: Vec<Vec<f64>> = Vec::with_capacity(samples + 1);
    z.push(xs.clone());
    batch.push((0..d).map(|j| if kinds[j] { instance[j] } else { xs[j] * sd[j] + mean[j] }).collect());
    for _ in 1..samples {
        let (mut near, mut point) = (Vec::with_capacity(d), Vec::with_capacity(d));
        for j in 0..d {
            if kinds[j] {
                let v = x.get((rng.next_u64() % n as u64) as usize, j).unwrap_or(f64::NAN);
                near.push(f64::from(u8::from(v == instance[j] || v.is_nan() && instance[j].is_nan())));
                point.push(v);
            } else {
                let v = rng.normal();
                near.push(v);
                point.push(v * sd[j] + mean[j]);
            }
        }
        z.push(near);
        batch.push(point);
    }
    // Many models give no answer for a row with a gap. Its prediction is then
    // the one of the first sample, which has the means in the gaps.
    let gap = instance.iter().any(|v| v.is_nan());
    if !gap {
        batch.push(instance.clone());
    }
    let preds = p.call(interp, "lime_explain", rows_to_matrix(batch)?)?;
    let prediction = match gap {
        false => preds[samples],
        true => match p.call(interp, "lime_explain", rows_to_matrix(vec![instance.clone()])?) {
            // the end of the program, and not the model's answer to a gap
            Err(err) if interp.exit_code.is_some() || err.msg.ends_with("interrupted") => return Err(err),
            answer => answer.ok().and_then(|v| v.first().copied()).filter(|v| v.is_finite()).unwrap_or(preds[0]),
        },
    };
    let y = &preds[..samples];
    let w: Vec<f64> = z
        .iter()
        .map(|r| {
            let dist2: f64 = r.iter().zip(&xs).map(|(a, b)| (a - b).powi(2)).sum();
            (-dist2 / (kernel_width * kernel_width)).exp().sqrt()
        })
        .collect();

    let all: Vec<usize> = (0..d).collect();
    let chosen: Vec<usize> = if n_features < d {
        let (coef, _) = weighted_ridge(&z, y, &w, &all, alpha).ok_or_else(|| EvalError { msg: "lime_explain: the local fit is singular".into() })?;
        let mut order: Vec<usize> = (0..d).collect();
        order.sort_by(|&a, &b| coef[b].abs().partial_cmp(&coef[a].abs()).unwrap_or(std::cmp::Ordering::Equal));
        order.truncate(n_features);
        order.sort_unstable();
        order
    } else {
        all
    };
    let (coef, intercept) = weighted_ridge(&z, y, &w, &chosen, alpha).ok_or_else(|| EvalError { msg: "lime_explain: the local fit is singular".into() })?;
    let mut weights = vec![0.0; d];
    for (c, &col) in coef.iter().zip(&chosen) {
        weights[col] = *c;
    }
    let local: Vec<f64> = z.iter().map(|r| intercept + chosen.iter().map(|&c| weights[c] * r[c]).sum::<f64>()).collect();
    let wsum: f64 = w.iter().sum();
    let ymean = y.iter().zip(&w).map(|(v, wi)| v * wi).sum::<f64>() / wsum;
    let tot: f64 = y.iter().zip(&w).map(|(v, wi)| wi * (v - ymean).powi(2)).sum();
    let res: f64 = y.iter().zip(&local).zip(&w).map(|((v, l), wi)| wi * (v - l).powi(2)).sum();
    let r2 = if tot > 0.0 { 1.0 - res / tot } else { f64::NAN };
    let local_prediction = intercept + chosen.iter().map(|&c| weights[c] * xs[c]).sum::<f64>();
    let mut order: Vec<usize> = chosen.clone();
    order.sort_by(|&a, &b| weights[b].abs().partial_cmp(&weights[a].abs()).unwrap_or(std::cmp::Ordering::Equal));
    let slopes: Vec<f64> = (0..d).map(|j| weights[j] / sd[j]).collect();
    let mut out = vec![
        ("weights", nums(weights)),
        ("slopes", nums(slopes)),
        ("intercept", Value::Num(intercept)),
        ("prediction", Value::Num(prediction)),
        ("local_prediction", Value::Num(local_prediction)),
        ("r2", Value::Num(r2)),
        ("order", nums(order.into_iter().map(|i| i as f64).collect())),
        ("row", nums(instance)),
    ];
    out.extend(p.names(d).map(|names| ("features", names)));
    Ok(record(out))
}

// ---------------------------------------------------------- partial dependence

fn partial_dependence(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let p = Predictor::new("partial_dependence", arg_get(args, 0), style)?;
    let x = matrix_of("partial_dependence", arg_get(args, 1), "the data, X")?;
    let (n, d) = x.shape();
    let feature = match arg_get(args, 2) {
        Some(Value::Str(name)) => match p.names(d) {
            Some(Value::List(names)) => match names.iter().position(|n| matches!(n, Value::Str(n) if n == name)) {
                Some(i) => i,
                None => {
                    let known = names.iter().map(display_value).collect::<Vec<_>>().join(", ");
                    return e(format!("partial_dependence: the model learned from the columns {known}, not from `{name}`"));
                }
            },
            _ => return e(format!("partial_dependence: the model did not learn from a table, so it knows no column `{name}` -- give its number")),
        },
        Some(v) => v.as_index().map_err(|msg| EvalError { msg })?,
        None => return e("partial_dependence(model, X, feature): needs the column to vary"),
    };
    if feature >= d {
        return e(format!("partial_dependence: feature {feature} is outside X (0 to {})", d - 1));
    }
    let grid_n = style_num(style, "grid").unwrap_or(20.0) as usize;
    if grid_n < 2 {
        return e("partial_dependence: grid must be at least 2");
    }
    let col = matrix_col(&x, feature);
    let categories = p.categories(d).swap_remove(feature);
    let grid: Vec<f64> = if let Some(known) = &categories {
        // Every category, or with `grid=` so many of the most frequent ones.
        let mut often: Vec<(usize, f64)> = known.iter().map(|k| (col.iter().filter(|v| *v == k).count(), *k)).collect();
        if style_num(style, "grid").is_some() {
            often.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
            often.truncate(grid_n);
        }
        often.into_iter().map(|c| c.1).collect()
    } else {
        let lo = col.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = col.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        if lo == hi {
            return e(format!("partial_dependence: column {feature} is constant"));
        }
        (0..grid_n).map(|i| lo + (hi - lo) * i as f64 / (grid_n - 1) as f64).collect()
    };
    let grid_n = grid.len();
    let rows_n = n.min(300);
    let base: Vec<Vec<f64>> = (0..rows_n).map(|i| matrix_row(&x, i * n / rows_n)).collect();
    let mut all = Vec::with_capacity(rows_n * grid_n);
    for g in &grid {
        for r in &base {
            let mut z = r.clone();
            z[feature] = *g;
            all.push(z);
        }
    }
    let preds = p.call(interp, "partial_dependence", rows_to_matrix(all)?)?;
    let average: Vec<f64> = (0..grid_n).map(|g| preds[g * rows_n..(g + 1) * rows_n].iter().sum::<f64>() / rows_n as f64).collect();
    let ice: Vec<Vec<f64>> = (0..rows_n).map(|r| (0..grid_n).map(|g| preds[g * rows_n + r]).collect()).collect();
    let mut out = vec![("feature", Value::Num(feature as f64))];
    if categories.is_some() {
        let words = match field(&p.model, "category_names") {
            Some(Value::List(l)) => if let Some(Value::List(l)) = l.get(feature) { Some(l.clone()) } else { None },
            _ => None,
        };
        let name = |v: &f64| words.as_ref().and_then(|w| w.get(*v as usize)).map_or_else(|| text(&fmt_num(*v)), Value::clone);
        out.push(("names", Value::List(Arc::new(grid.iter().map(name).collect()))));
    }
    out.push(("grid", nums(grid)));
    out.push(("average", nums(average)));
    out.push(("ice", Value::Mat(Arc::new(rows_to_matrix(ice)?))));
    if let Some(Value::List(names)) = p.names(d) {
        out.push(("name", names[feature].clone()));
    }
    Ok(record(out))
}

// ------------------------------------------------- mutual information and mRMR

/// Kraskov-Stoegbauer-Grassberger estimate (algorithm 1, max-norm) of the
/// mutual information between two continuous variables, clamped at zero.
pub(crate) fn mutual_info_continuous(x: &[f64], y: &[f64], k: usize) -> f64 {
    let n = x.len();
    if n <= k + 1 {
        return 0.0;
    }
    let scale = |v: &[f64]| -> Option<Vec<f64>> {
        let m = v.iter().sum::<f64>() / n as f64;
        let s = (v.iter().map(|a| (a - m).powi(2)).sum::<f64>() / n as f64).sqrt();
        if s > 0.0 { Some(v.iter().map(|a| a / s).collect()) } else { None }
    };
    let (Some(mut xs), Some(mut ys)) = (scale(x), scale(y)) else {
        return 0.0;
    };
    let mut rng = Rng::new(0);
    for v in xs.iter_mut().chain(ys.iter_mut()) {
        *v += 1e-10 * rng.normal();
    }
    let mut total = 0.0;
    let mut dist = vec![0.0; n];
    for i in 0..n {
        for j in 0..n {
            dist[j] = (xs[i] - xs[j]).abs().max((ys[i] - ys[j]).abs());
        }
        dist[i] = f64::INFINITY;
        let mut sorted = dist.clone();
        let (_, kth, _) = sorted.select_nth_unstable_by(k - 1, |a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let eps = *kth;
        let nx = (0..n).filter(|&j| j != i && (xs[i] - xs[j]).abs() < eps).count();
        let ny = (0..n).filter(|&j| j != i && (ys[i] - ys[j]).abs() < eps).count();
        total += numeric::special::digamma(nx as f64 + 1.0) + numeric::special::digamma(ny as f64 + 1.0);
    }
    (numeric::special::digamma(n as f64) + numeric::special::digamma(k as f64) - total / n as f64).max(0.0)
}

fn xy_of(who: &str, args: &[Value]) -> R<(Matrix, Vec<f64>)> {
    let x = matrix_of(who, arg_get(args, 0), "X")?;
    let y = to_vec(arg_get(args, 1).ok_or_else(|| EvalError { msg: format!("{who}(X, y) needs 2 arguments") })?)?;
    if y.len() != x.rows() {
        return e(format!("{who}: X has {} rows but y has {} elements", x.rows(), y.len()));
    }
    Ok((x, y))
}

/// Per-column relevance, scaled so the largest is 1.
pub(crate) fn relevance_scores(x: &Matrix, y: &[f64], classification: bool, k: usize) -> Vec<f64> {
    let raw: Vec<f64> = (0..x.cols())
        .into_par_iter()
        .map(|c| {
            let col = matrix_col(x, c);
            if classification { mutual_info_classif_column(&col, y, k) } else { mutual_info_continuous(&col, y, k) }
        })
        .collect();
    let top = raw.iter().cloned().fold(0.0, f64::max);
    if top > 0.0 { raw.iter().map(|v| v / top).collect() } else { raw }
}

/// `kind=` of the functions that score features. Without it the target
/// decides: a target with fractions, or with few repeated values, is
/// continuous. (As classes it scored zero for every feature.)
pub(crate) fn is_classification(f: &str, y: &[f64], style: &[(String, Value)]) -> R<bool> {
    match style_str(style, "kind").as_deref() {
        Some("classification") => Ok(true),
        Some("regression") => Ok(false),
        Some(other) => e(format!("{f}: unknown kind `{other}`, expected \"classification\" or \"regression\"")),
        None => {
            let mut values = y.to_vec();
            values.sort_by(f64::total_cmp);
            values.dedup();
            Ok(y.iter().all(|v| v.fract() == 0.0) && values.len() <= y.len() / 2)
        }
    }
}

fn mrmr(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let (x, y) = xy_of("mrmr", args)?;
    let k = arg_get(args, 2)
        .ok_or_else(|| EvalError { msg: "mrmr(X, y, n_features) needs a feature count as the third argument".into() })?
        .as_index()
        .map_err(|msg| EvalError { msg })?;
    if k == 0 || k > x.cols() {
        return e(format!("mrmr: n_features={k} must be between 1 and X's column count ({})", x.cols()));
    }
    let classification = is_classification("mrmr", &y, style)?;
    let weight = style_num(style, "redundancy_weight").unwrap_or(1.0);
    let mi_k = style_num(style, "mi_k").unwrap_or(3.0).max(1.0) as usize;
    let relevance = relevance_scores(&x, &y, classification, mi_k);
    let cols: Vec<Vec<f64>> = (0..x.cols()).map(|c| matrix_col(&x, c)).collect();
    let mut chosen: Vec<usize> = Vec::new();
    while chosen.len() < k {
        let best = (0..x.cols())
            .filter(|c| !chosen.contains(c))
            .map(|c| {
                let redundancy = if chosen.is_empty() {
                    0.0
                } else {
                    chosen.iter().map(|&s| pearson_corr(&cols[c], &cols[s]).abs()).sum::<f64>() / chosen.len() as f64
                };
                (c, relevance[c] - weight * redundancy)
            })
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .expect("k is at most the column count");
        chosen.push(best.0);
    }
    Ok(nums(chosen.into_iter().map(|i| i as f64).collect()))
}

// ----------------------------------------------------------------------- plots

fn names_for(style: &[(String, Value)], result: &Value, d: usize) -> R<Vec<String>> {
    match style_str_list(style, "names") {
        Some(r) => {
            let names = r?;
            if names.len() != d {
                return e(format!("names= has {} names but there are {d} features", names.len()));
            }
            Ok(names)
        }
        None => match field(result, "features") {
            Some(Value::List(names)) if names.len() == d => Ok(names.iter().map(display_value).collect()),
            _ => Ok((0..d).map(|i| format!("x{i}")).collect()),
        },
    }
}

fn bars(interp: &mut Interp, labels: Vec<String>, values: Vec<f64>, title: &str, ylabel: &str) -> R<()> {
    let at: Vec<f64> = (1..=values.len()).map(|i| i as f64).collect();
    draw(interp, "bar", vec![nums(at.clone()), nums(values)])?;
    draw(interp, "xticks", vec![nums(at)])?;
    draw(interp, "xticklabels", labels.iter().map(|l| text(l)).collect())?;
    draw(interp, "xlabel", vec![text("Feature")])?;
    draw(interp, "ylabel", vec![text(ylabel)])?;
    if !title.is_empty() {
        draw(interp, "title", vec![text(title)])?;
    }
    Ok(())
}

fn plot_shap(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let r = arg_get(args, 0).ok_or_else(|| EvalError { msg: "plot_shap(result) needs the result of shap_values(...)".into() })?;
    let Some(Value::Vec(imp)) = field(r, "importance") else {
        return e("plot_shap: the result has no importance; pass the result of shap_values(...)");
    };
    let names = names_for(style, r, imp.len())?;
    let top = (style_num(style, "top").unwrap_or(10.0) as usize).max(1);
    let mut order: Vec<usize> = (0..imp.len()).collect();
    order.sort_by(|&a, &b| imp[b].partial_cmp(&imp[a]).unwrap_or(std::cmp::Ordering::Equal));
    order.truncate(top);
    let title = style_str(style, "title").unwrap_or_else(|| "Mean absolute SHAP value".to_string());
    bars(interp, order.iter().map(|&i| names[i].clone()).collect(), order.iter().map(|&i| imp[i]).collect(), &title, "Mean |SHAP value|")
}

fn plot_lime(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let r = arg_get(args, 0).ok_or_else(|| EvalError { msg: "plot_lime(explanation) needs the result of lime_explain(...)".into() })?;
    let (Some(Value::Vec(w)), Some(Value::Vec(order))) = (field(r, "weights"), field(r, "order")) else {
        return e("plot_lime: the explanation has no weights; pass the result of lime_explain(...)");
    };
    let names = names_for(style, r, w.len())?;
    let top = (style_num(style, "top").unwrap_or(10.0) as usize).max(1);
    let shown: Vec<usize> = order.iter().take(top).map(|&i| i as usize).collect();
    let default = match (field(r, "prediction"), field(r, "local_prediction")) {
        (Some(Value::Num(p)), Some(Value::Num(l))) => format!("Local explanation (model {p:.4}, local fit {l:.4})"),
        _ => "Local explanation".to_string(),
    };
    let title = style_str(style, "title").unwrap_or(default);
    bars(interp, shown.iter().map(|&i| names[i].clone()).collect(), shown.iter().map(|&i| w[i]).collect(), &title, "Weight (per standard deviation)")
}

pub(crate) fn builtin(interp: &mut Interp, name: &str, args: &[Value], style: &[(String, Value)], seed: Option<u64>) -> R<Value> {
    match name {
        "shap_values" => shap_values(interp, args, style, seed),
        "lime_explain" => lime_explain(interp, args, style, seed),
        "partial_dependence" => partial_dependence(interp, args, style),
        "mrmr" => mrmr(args, style),
        "mutual_info_regression" => {
            let (x, y) = xy_of("mutual_info_regression", args)?;
            let k = style_num(style, "k").unwrap_or(3.0);
            if k < 1.0 {
                return e("mutual_info_regression: k must be at least 1");
            }
            let scores: Vec<f64> = (0..x.cols()).into_par_iter().map(|c| mutual_info_continuous(&matrix_col(&x, c), &y, k as usize)).collect();
            Ok(nums(scores))
        }
        "plot_shap" => {
            plot_shap(interp, args, style)?;
            Ok(Value::Nothing)
        }
        _ => {
            plot_lime(interp, args, style)?;
            Ok(Value::Nothing)
        }
    }
}
