//! Support vector machines: `svm_model` (classes) and `svr_model` (numbers).
//!
//! Both solve the same dual problem by sequential minimal optimisation with
//! the pair of variables chosen by second-order information (Fan, Chen, Lin,
//! "Working set selection using second order information for training support
//! vector machines", JMLR 6, 2005), the method of LIBSVM (Chang, Lin, ACM
//! TIST 2, 2011). Until v0.4.52 the pairs were chosen at random, and
//! `svr_model` took a fixed number of gradient steps, which ran away to 1e8
//! times the size of the data as soon as a column had large values.
//!
//! Distances and products mix the columns, so a column in millimetres would
//! decide everything next to one in metres. The columns are therefore brought
//! to mean 0 and deviation 1 first (`scale=false` leaves them), as `svm` of
//! R's e1071 does and the LIBSVM guide advises.
use super::{e, matrix_row, to_vec, EvalError, Matrix, ModelHandle, Value, R};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Mean and deviation of every column. A column that says nothing has the
/// deviation `inf`, so its values become exactly 0, in `predict` as well: the
/// rounding error that is left of 0.3 - mean(0.3, 0.3, ...) looks like a signal
/// to a solver without a penalty.
pub(super) struct Scale {
    pub center: Vec<f64>,
    pub spread: Vec<f64>,
}

impl Scale {
    pub fn of(x: &Matrix, on: bool) -> Self {
        let (n, d) = x.shape();
        let (mut center, mut spread) = (vec![0.0; d], vec![1.0; d]);
        if on {
            for j in 0..d {
                let column: Vec<f64> = (0..n).map(|i| x.get(i, j).unwrap_or(0.0)).collect();
                let (mean, own) = level(&column);
                (center[j], spread[j]) = (mean, own.unwrap_or(f64::INFINITY));
            }
        }
        Scale { center, spread }
    }

    fn put(&self, row: &[f64], out: &mut Vec<f64>) {
        out.extend((0..row.len()).map(|j| (row[j] - self.center[j]) / self.spread[j]));
    }

    /// The rows one after the other, scaled.
    pub fn rows(&self, x: &Matrix) -> Vec<f64> {
        let mut out = Vec::with_capacity(x.len());
        (0..x.rows()).for_each(|i| self.put(&matrix_row(x, i), &mut out));
        out
    }

    /// Weights for scaled columns as weights for the columns as they came.
    pub fn undo(&self, w: &[f64], bias: f64) -> (Vec<f64>, f64) {
        let coef: Vec<f64> = w.iter().zip(&self.spread).map(|(w, s)| w / s).collect();
        let shift: f64 = coef.iter().zip(&self.center).map(|(w, c)| w * c).sum();
        (coef, bias - shift)
    }

    /// The other way round. A column that says nothing gets the weight 0.
    pub fn redo(&self, w: &[f64], bias: f64) -> (Vec<f64>, f64) {
        let shift: f64 = w.iter().zip(&self.center).map(|(w, c)| w * c).sum();
        (w.iter().zip(&self.spread).map(|(w, s)| if s.is_finite() { w * s } else { 0.0 }).collect(), bias + shift)
    }
}

/// Mean and deviation; no deviation for values that differ by a few rounding
/// errors at most. The limit is that of the numbers themselves, so 10 MHz with
/// a drift of microhertz and time stamps in nanoseconds have a deviation.
pub(super) fn level(v: &[f64]) -> (f64, Option<f64>) {
    let n = v.len().max(1) as f64;
    let first = v.first().copied().unwrap_or(0.0);
    // Exact for equal values, unlike a plain sum.
    let mean = first + v.iter().map(|x| x - first).sum::<f64>() / n;
    let spread = (v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n).sqrt();
    let size = v.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    (mean, (spread > 16.0 * f64::EPSILON * size).then_some(spread))
}

/// Deviation 1 for values that do not differ.
pub(super) fn mean_and_spread(v: &[f64]) -> (f64, f64) {
    let (mean, spread) = level(v);
    (mean, spread.unwrap_or(1.0))
}

/// One row of `y` per row of `X`, and every value a number.
pub(super) fn sound(who: &str, x: &Matrix, y: &[f64]) -> R<()> {
    let (n, d) = x.shape();
    if n == 0 || d == 0 {
        return e(format!("{who}: X is empty ({n} rows, {d} columns)"));
    }
    if y.len() != n {
        return e(format!("{who}: X has {n} rows but y has {} elements", y.len()));
    }
    if let Some(i) = (0..n).find(|&i| !y[i].is_finite() || (0..d).any(|j| !x.get(i, j).unwrap_or(0.0).is_finite())) {
        return e(format!("{who}: row {i} has a value that is nan or infinite -- leave such rows out first"));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Kernel {
    Linear,
    Rbf { gamma: f64 },
    Poly { gamma: f64, degree: f64, coef0: f64 },
}

impl Kernel {
    fn name(self) -> &'static str {
        match self {
            Kernel::Linear => "linear",
            Kernel::Rbf { .. } => "rbf",
            Kernel::Poly { .. } => "poly",
        }
    }

    fn of(self, a: &[f64], b: &[f64]) -> f64 {
        let dot = || a.iter().zip(b).map(|(u, v)| u * v).sum::<f64>();
        match self {
            Kernel::Linear => dot(),
            Kernel::Rbf { gamma } => (-gamma * a.iter().zip(b).map(|(u, v)| (u - v) * (u - v)).sum::<f64>()).exp(),
            Kernel::Poly { gamma, degree, coef0 } => {
                let base = gamma * dot() + coef0;
                if degree.fract() == 0.0 && degree.abs() < 1e6 { base.powi(degree as i32) } else { base.powf(degree) }
            }
        }
    }
}

/// `gamma` when none is given: 1 / (columns x variance of the values), which
/// is 1 / columns for scaled ones.
fn usual_gamma(rows: &[f64], d: usize) -> f64 {
    let (_, spread) = mean_and_spread(rows);
    1.0 / (d as f64 * spread * spread)
}

/// Memory for kernel rows. Up to about 8000 rows all of them fit.
const CACHE_BYTES: usize = 512 << 20;

/// The kernel of all rows with all rows, one row at a time.
struct Gram<'a> {
    rows: &'a [f64],
    d: usize,
    n: usize,
    kernel: Kernel,
    keep: usize,
    kept: Mutex<(u64, HashMap<usize, (u64, Arc<[f64]>)>)>,
}

impl<'a> Gram<'a> {
    fn new(rows: &'a [f64], d: usize, kernel: Kernel) -> Self {
        let n = rows.len() / d;
        Gram { rows, d, n, kernel, keep: (CACHE_BYTES / (8 * n)).max(2), kept: Mutex::default() }
    }

    fn at(&self, i: usize) -> &[f64] {
        &self.rows[i * self.d..(i + 1) * self.d]
    }

    fn row(&self, i: usize) -> Arc<[f64]> {
        {
            let (clock, kept) = &mut *self.kept.lock().unwrap();
            *clock += 1;
            if let Some((used, row)) = kept.get_mut(&i) {
                *used = *clock;
                return row.clone();
            }
        }
        let a = self.at(i);
        let row: Arc<[f64]> = if self.n * self.d > 50_000 {
            (0..self.n).into_par_iter().with_min_len(256).map(|j| self.kernel.of(a, self.at(j))).collect::<Vec<_>>().into()
        } else {
            (0..self.n).map(|j| self.kernel.of(a, self.at(j))).collect()
        };
        let (clock, kept) = &mut *self.kept.lock().unwrap();
        if kept.len() >= self.keep {
            if let Some(oldest) = kept.iter().min_by_key(|(_, (used, _))| *used).map(|(i, _)| *i) {
                kept.remove(&oldest);
            }
        }
        kept.insert(i, (*clock, row.clone()));
        row
    }
}

struct Dual {
    alpha: Vec<f64>,
    bias: f64,
    converged: bool,
}

/// Qa + p, from the start.
fn slope_of_all(gram: &Gram, of: &[usize], s: &[f64], p: &[f64], alpha: &[f64]) -> Vec<f64> {
    let mut weight = vec![0.0; gram.n];
    (0..of.len()).for_each(|t| weight[of[t]] += s[t] * alpha[t]);
    let mut sum = vec![0.0; gram.n];
    for i in (0..gram.n).filter(|&i| weight[i] != 0.0) {
        sum.iter_mut().zip(gram.row(i).iter()).for_each(|(at, k)| *at += weight[i] * k);
    }
    (0..of.len()).map(|t| p[t] + s[t] * sum[of[t]]).collect()
}

/// Minimises 1/2 a'Qa + p'a with 0 <= a <= C and s'a = 0, where
/// Q[t][u] = s[t] s[u] K(of[t], of[u]). For classes every row is one variable
/// with p = -1; for numbers it is two, one for each side of the tube.
fn solve(gram: &Gram, of: &[usize], s: &[f64], p: &[f64], c: f64) -> Dual {
    let l = of.len();
    let own: Vec<f64> = (0..gram.n).map(|i| gram.kernel.of(gram.at(i), gram.at(i))).collect();
    let mut alpha = vec![0.0; l];
    let mut slope = p.to_vec();
    // The tolerance of LIBSVM. The most work is that of ten million steps over
    // all variables: it stands for "never", and is there so that no data can
    // hang the program.
    let (tolerance, most) = (1e-3, (100 * l).max(10_000_000) as u64 * l as u64);
    let mut work = 0u64;
    let mut converged = false;
    // Most variables soon sit at a limit and stay there. They are left out of
    // the passes below, and looked at again before the end (LIBSVM's
    // "shrinking"). For a large C this is what takes the time.
    let mut active: Vec<usize> = (0..l).collect();
    let every = l.clamp(1, 1000);
    let mut looked_again = false;
    for round in 1usize.. {
        work += active.len().max(1) as u64;
        if work > most {
            break;
        }
        let can_grow = |t: usize, a: &[f64]| if s[t] > 0.0 { a[t] < c } else { a[t] > 0.0 };
        let can_fall = |t: usize, a: &[f64]| if s[t] > 0.0 { a[t] > 0.0 } else { a[t] < c };
        let mut i = usize::MAX;
        let mut up = f64::NEG_INFINITY;
        for &t in &active {
            if can_grow(t, &alpha) && -s[t] * slope[t] >= up {
                (i, up) = (t, -s[t] * slope[t]);
            }
        }
        if i == usize::MAX {
            if active.len() < l {
                (slope, active) = (slope_of_all(gram, of, s, p, &alpha), (0..l).collect());
                continue;
            }
            converged = true;
            break;
        }
        let ki = gram.row(of[i]);
        let mut j = usize::MAX;
        let (mut down, mut best) = (f64::INFINITY, 0.0);
        for &t in &active {
            if can_fall(t, &alpha) {
                let v = -s[t] * slope[t];
                down = down.min(v);
                if up > v {
                    let bend = (own[of[i]] + own[of[t]] - 2.0 * ki[of[t]]).max(1e-12);
                    let gain = -(up - v) * (up - v) / bend;
                    if gain <= best {
                        (j, best) = (t, gain);
                    }
                }
            }
        }
        if j == usize::MAX || up - down < tolerance {
            if active.len() < l {
                (slope, active) = (slope_of_all(gram, of, s, p, &alpha), (0..l).collect());
                continue;
            }
            converged = true;
            break;
        }
        if round % every == 0 {
            // Close to the end what was left out too early comes back.
            if !looked_again && up - down < 10.0 * tolerance {
                looked_again = true;
                if active.len() < l {
                    (slope, active) = (slope_of_all(gram, of, s, p, &alpha), (0..l).collect());
                    continue;
                }
            }
            active.retain(|&t| {
                let v = -s[t] * slope[t];
                !(!can_grow(t, &alpha) && v > up || !can_fall(t, &alpha) && v < down)
            });
        }
        let kj = gram.row(of[j]);
        let bend = (own[of[i]] + own[of[j]] - 2.0 * ki[of[j]]).max(1e-12);
        let (old_i, old_j) = (alpha[i], alpha[j]);
        // Along s'a = const: a[i] grows by s[i] * step, a[j] falls by s[j] * step.
        // The one that meets its limit is set to it, not one rounding error beside.
        let limit = |grow: bool| if grow { c } else { 0.0 };
        let (end_i, end_j) = (limit(s[i] > 0.0), limit(s[j] < 0.0));
        let (room_i, room_j) = ((end_i - old_i).abs(), (end_j - old_j).abs());
        let step = ((up + s[j] * slope[j]) / bend).min(room_i).min(room_j);
        alpha[i] = if step >= room_i { end_i } else { (old_i + s[i] * step).clamp(0.0, c) };
        alpha[j] = if step >= room_j { end_j } else { (old_j - s[j] * step).clamp(0.0, c) };
        let (di, dj) = (s[i] * (alpha[i] - old_i), s[j] * (alpha[j] - old_j));
        for &t in &active {
            slope[t] += s[t] * (ki[of[t]] * di + kj[of[t]] * dj);
        }
    }
    if active.len() < l {
        slope = slope_of_all(gram, of, s, p, &alpha);
    }
    // The free variables lie on the margin, which gives the bias; without a
    // free one it is the middle of what the others allow.
    let (mut sum, mut free, mut low, mut high) = (0.0, 0usize, f64::NEG_INFINITY, f64::INFINITY);
    for t in 0..l {
        let v = s[t] * slope[t];
        if alpha[t] > 0.0 && alpha[t] < c {
            (sum, free) = (sum + v, free + 1);
        } else if (alpha[t] >= c) == (s[t] > 0.0) {
            low = low.max(v);
        } else {
            high = high.min(v);
        }
    }
    let rho = match free {
        0 if low.is_finite() && high.is_finite() => (low + high) / 2.0,
        0 if low.is_finite() => low,
        0 if high.is_finite() => high,
        0 => 0.0,
        _ => sum / free as f64,
    };
    Dual { alpha, bias: -rho, converged }
}

pub(super) struct Options {
    /// "linear", "rbf" or "poly".
    pub kernel: String,
    pub c: f64,
    pub gamma: Option<f64>,
    pub degree: f64,
    pub coef0: f64,
    pub scale: bool,
}

impl Options {
    fn kernel(&self, who: &str, rows: &[f64], d: usize) -> R<Kernel> {
        let gamma = self.gamma.unwrap_or_else(|| usual_gamma(rows, d));
        if !(gamma > 0.0 && gamma.is_finite()) {
            return e(format!("{who}: gamma={gamma} must be a number above 0"));
        }
        Ok(match self.kernel.as_str() {
            "linear" => Kernel::Linear,
            "rbf" => Kernel::Rbf { gamma },
            // A negative number has no power of 2.5.
            "poly" if !(self.degree >= 1.0 && self.degree.fract() == 0.0) => {
                return e(format!("{who}: degree={} must be a whole number, 1 or larger", self.degree))
            }
            "poly" => Kernel::Poly { gamma, degree: self.degree, coef0: self.coef0 },
            other => return e(format!("{who}: unknown kernel `{other}` -- expected \"linear\", \"rbf\", or \"poly\"")),
        })
    }
}

fn num(name: &str, v: f64) -> (String, Value) {
    (name.to_string(), Value::Num(v))
}

fn vector(name: &str, v: Vec<f64>) -> (String, Value) {
    (name.to_string(), Value::Vec(Arc::new(v)))
}

/// What `predict` needs: `sum(dual_coef * K(support vector, x)) + bias`.
/// `unit` is the size of a weight of 1.
fn machine(x: &Matrix, gram: &Gram, scale: &Scale, weight: &[f64], unit: f64, bias: f64, o: &Options) -> R<Vec<(String, Value)>> {
    let used: Vec<usize> = (0..gram.n).filter(|&i| weight[i].abs() > 1e-8 * o.c.min(1.0) * unit).collect();
    let vectors = if used.is_empty() {
        Matrix::zeros(0, gram.d)
    } else {
        Matrix::from_rows(&used.iter().map(|&i| matrix_row(x, i)).collect::<Vec<_>>()).map_err(|se| EvalError { msg: se.to_string() })?
    };
    let gamma = match gram.kernel {
        Kernel::Rbf { gamma } | Kernel::Poly { gamma, .. } => gamma,
        Kernel::Linear => usual_gamma(gram.rows, gram.d),
    };
    let mut fields = vec![
        ("support_vectors".to_string(), Value::Mat(Arc::new(vectors))),
        vector("dual_coef", used.iter().map(|&i| weight[i]).collect()),
        num("bias", bias),
        ("kernel".to_string(), Value::Str(gram.kernel.name().to_string().into())),
        num("gamma", gamma),
        num("degree", o.degree),
        num("coef0", o.coef0),
        num("c", o.c),
        num("n_support", used.len() as f64),
        vector("center", scale.center.clone()),
        vector("spread", scale.spread.clone()),
    ];
    if matches!(gram.kernel, Kernel::Linear) {
        let w: Vec<f64> = (0..gram.d).map(|j| used.iter().map(|&i| weight[i] * gram.at(i)[j]).sum()).collect();
        let (coef, intercept) = scale.undo(&w, bias);
        fields.push(vector("coef", coef));
        fields.push(num("intercept", intercept));
    }
    Ok(fields)
}

/// The different values of `y`, sorted.
pub(super) fn classes_of(y: &[f64]) -> Vec<f64> {
    let mut classes = y.to_vec();
    classes.sort_by(f64::total_cmp);
    classes.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    classes
}

pub(super) fn position(classes: &[f64], v: f64) -> usize {
    classes.iter().position(|c| (c - v).abs() < 1e-9).unwrap_or(0)
}

/// `svm_model(X, y, ...)`. More than two classes: one machine for each pair,
/// and each has a vote (Hsu, Lin, "A comparison of methods for multiclass
/// support vector machines", IEEE Trans. Neural Networks 13, 2002). One class
/// against all others, as until v0.4.52, cannot work with a straight boundary
/// for a class that lies between two others.
pub(super) fn classify(x: &Matrix, y: &[f64], o: &Options) -> R<Value> {
    sound("svm_model", x, y)?;
    let classes = classes_of(y);
    if classes.len() < 2 {
        return e("svm_model: y has only one value -- a classifier needs rows of two classes or more");
    }
    let scale = Scale::of(x, o.scale);
    let rows = scale.rows(x);
    let gram = Gram::new(&rows, x.cols(), o.kernel("svm_model", &rows, x.cols())?);
    let class: Vec<usize> = y.iter().map(|v| position(&classes, *v)).collect();
    let one = |(low, high): (usize, usize)| -> R<Value> {
        let of: Vec<usize> = (0..gram.n).filter(|&i| class[i] == low || class[i] == high).collect();
        let s: Vec<f64> = of.iter().map(|&i| if class[i] == high { 1.0 } else { -1.0 }).collect();
        let dual = solve(&gram, &of, &s, &vec![-1.0; of.len()], o.c);
        let mut weight = vec![0.0; gram.n];
        (0..of.len()).for_each(|t| weight[of[t]] = dual.alpha[t] * s[t]);
        let mut fields = machine(x, &gram, &scale, &weight, 1.0, dual.bias, o)?;
        fields.push(num("neg_label", classes[low]));
        fields.push(num("pos_label", classes[high]));
        fields.push(("converged".to_string(), Value::Bool(dual.converged)));
        Ok(Value::Model(Arc::new(ModelHandle::new("svm", fields))))
    };
    if classes.len() == 2 {
        return one((0, 1));
    }
    let pairs: Vec<(usize, usize)> = (0..classes.len()).flat_map(|a| (a + 1..classes.len()).map(move |b| (a, b))).collect();
    let fits: Vec<R<Value>> = if gram.keep >= gram.n {
        pairs.into_par_iter().map(one).collect()
    } else {
        pairs.into_iter().map(one).collect()
    };
    let models = fits.into_iter().collect::<R<Vec<_>>>()?;
    let fields = vec![
        vector("classes", classes),
        ("models".to_string(), Value::List(Arc::new(models))),
        ("kernel".to_string(), Value::Str(gram.kernel.name().to_string().into())),
    ];
    Ok(Value::Model(Arc::new(ModelHandle::new("svm_multiclass", fields))))
}

/// `svr_model(X, y, ...)`: errors smaller than `epsilon` cost nothing. `y` is
/// scaled as well, so that `C` means the same for volts and millivolts;
/// `epsilon` is given in the units of `y`.
pub(super) fn regress(x: &Matrix, y: &[f64], epsilon: Option<f64>, o: &Options) -> R<Value> {
    sound("svr_model", x, y)?;
    let scale = Scale::of(x, o.scale);
    let rows = scale.rows(x);
    let gram = Gram::new(&rows, x.cols(), o.kernel("svr_model", &rows, x.cols())?);
    let (mean, spread) = if o.scale { mean_and_spread(y) } else { (0.0, 1.0) };
    let tube = epsilon.unwrap_or(0.1 * mean_and_spread(y).1) / spread;
    let n = gram.n;
    let of: Vec<usize> = (0..n).chain(0..n).collect();
    let s: Vec<f64> = (0..2 * n).map(|t| if t < n { 1.0 } else { -1.0 }).collect();
    let p: Vec<f64> = (0..2 * n).map(|t| tube - s[t] * (y[t % n] - mean) / spread).collect();
    let dual = solve(&gram, &of, &s, &p, o.c);
    let weight: Vec<f64> = (0..n).map(|i| (dual.alpha[i] - dual.alpha[n + i]) * spread).collect();
    let mut fields = machine(x, &gram, &scale, &weight, spread, dual.bias * spread + mean, o)?;
    fields.push(num("epsilon", tube * spread));
    fields.push(("converged".to_string(), Value::Bool(dual.converged)));
    let model = ModelHandle::new("svr", fields);
    let fitted = decide(&model, x)?;
    let total: f64 = y.iter().map(|v| (v - y.iter().sum::<f64>() / n as f64).powi(2)).sum();
    let left: f64 = y.iter().zip(&fitted).map(|(a, b)| (a - b) * (a - b)).sum();
    let mut fields = model.fields;
    fields.push(num("r2", if total > 0.0 { 1.0 - left / total } else if left == 0.0 { 1.0 } else { 0.0 }));
    Ok(Value::Model(Arc::new(ModelHandle::new("svr", fields))))
}

/// The decision value of every row: for two classes positive means
/// `pos_label`, for a regression it is the answer.
pub(super) fn decide(m: &ModelHandle, x: &Matrix) -> R<Vec<f64>> {
    let list = |name: &str| m.field(name).map(to_vec).transpose();
    let value = |name: &str, usual: f64| m.field(name).and_then(|v| v.as_num().ok()).unwrap_or(usual);
    let Some(Value::Mat(vectors)) = m.field("support_vectors") else {
        return e(format!("{} model is missing its support_vectors field", m.kind));
    };
    let d = vectors.cols();
    if x.cols() != d {
        return e(format!("predict: model was fit on {d} feature(s), input has {}", x.cols()));
    }
    let scale = Scale {
        center: list("center")?.unwrap_or_else(|| vec![0.0; d]),
        spread: list("spread")?.unwrap_or_else(|| vec![1.0; d]),
    };
    let weight = list("dual_coef")?.unwrap_or_default();
    let gamma = value("gamma", 1.0);
    let kernel = match m.field("kernel") {
        Some(Value::Str(s)) if s.as_str() == "rbf" => Kernel::Rbf { gamma },
        Some(Value::Str(s)) if s.as_str() == "poly" => Kernel::Poly { gamma, degree: value("degree", 3.0), coef0: value("coef0", 1.0) },
        _ => Kernel::Linear,
    };
    let (vectors, points) = (scale.rows(vectors), scale.rows(x));
    let bias = value("bias", 0.0);
    Ok(points
        .par_chunks(d)
        .with_min_len(64)
        .map(|p| vectors.chunks(d).zip(&weight).map(|(v, w)| w * kernel.of(v, p)).sum::<f64>() + bias)
        .collect())
}

/// The class of every row by the votes of all pairs; at a tie the larger sum
/// of decision values counts.
pub(super) fn vote(classes: &[f64], models: &[Arc<ModelHandle>], x: &Matrix) -> R<Vec<f64>> {
    let k = classes.len();
    let mut tally = vec![(0u32, 0.0f64); k * x.rows()];
    for m in models {
        let label = |name: &str| m.field(name).and_then(|v| v.as_num().ok()).map_or(0, |v| position(classes, v));
        let (low, high) = (label("neg_label"), label("pos_label"));
        for (v, tally) in decide(m, x)?.into_iter().zip(tally.chunks_mut(k)) {
            tally[if v >= 0.0 { high } else { low }].0 += 1;
            tally[high].1 += v;
            tally[low].1 -= v;
        }
    }
    let best = |t: &[(u32, f64)]| (0..k).rev().max_by(|&a, &b| t[a].0.cmp(&t[b].0).then(t[a].1.total_cmp(&t[b].1))).unwrap_or(0);
    Ok(tally.chunks(k).map(|t| classes[best(t)]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usual(kernel: &str) -> Options {
        Options { kernel: kernel.into(), c: 1.0, gamma: None, degree: 3.0, coef0: 1.0, scale: true }
    }

    fn model(v: Value) -> Arc<ModelHandle> {
        match v {
            Value::Model(m) => m,
            other => panic!("{other:?}"),
        }
    }

    /// Two rows: the whole answer is known. a = 1/2 each at distance 2.
    #[test]
    fn two_points_have_the_widest_margin() {
        let x = Matrix::from_rows(&[vec![-1.0], vec![1.0]]).unwrap();
        let m = model(classify(&x, &[3.0, 5.0], &Options { c: 100.0, ..usual("linear") }).unwrap());
        assert_eq!(to_vec(m.field("dual_coef").unwrap()).unwrap(), vec![-0.5, 0.5]);
        let far = Matrix::from_rows(&[vec![-2.0], vec![0.5]]).unwrap();
        assert_eq!(decide(&m, &far).unwrap(), vec![-2.0, 0.5]);
    }

    /// A line whose columns differ by eight powers of ten: the old solver
    /// ended at 1e8 times the data.
    #[test]
    fn units_of_the_columns_do_not_matter() {
        let rows: Vec<Vec<f64>> = (0..60).map(|i| vec![i as f64 * 1e6, ((i * 7) % 60) as f64 * 1e-2]).collect();
        let y: Vec<f64> = rows.iter().map(|r| 3e-6 * r[0] - 50.0 * r[1] + 7.0).collect();
        let x = Matrix::from_rows(&rows).unwrap();
        for kernel in ["linear", "rbf", "poly"] {
            let m = model(regress(&x, &y, None, &Options { c: 100.0, ..usual(kernel) }).unwrap());
            assert!(m.field("r2").unwrap().as_num().unwrap() > 0.98, "{kernel}: {:?}", m.field("r2"));
        }
        let m = model(regress(&x, &y, Some(1e-3), &Options { c: 1e4, ..usual("linear") }).unwrap());
        let coef = to_vec(m.field("coef").unwrap()).unwrap();
        assert!((coef[0] / 3e-6 - 1.0).abs() < 1e-3 && (coef[1] / -50.0 - 1.0).abs() < 1e-3, "{coef:?}");
    }

    /// Rows that do not all fit into the memory for kernel rows.
    #[test]
    fn a_small_cache_changes_nothing() {
        let rows: Vec<f64> = (0..200).map(|i| ((i * 37) % 101) as f64 / 101.0).collect();
        let s: Vec<f64> = (0..100).map(|i| if rows[2 * i] + rows[2 * i + 1] > 1.0 { 1.0 } else { -1.0 }).collect();
        let all: Vec<usize> = (0..100).collect();
        let mut gram = Gram::new(&rows, 2, Kernel::Rbf { gamma: 2.0 });
        let full = solve(&gram, &all, &s, &[-1.0; 100], 10.0);
        gram = Gram::new(&rows, 2, Kernel::Rbf { gamma: 2.0 });
        gram.keep = 3;
        let small = solve(&gram, &all, &s, &[-1.0; 100], 10.0);
        assert!(full.converged && small.converged);
        assert_eq!(full.alpha, small.alpha);
        assert!(gram.kept.lock().unwrap().1.len() <= 3);
    }

    #[test]
    fn data_without_an_answer_is_refused() {
        let x = Matrix::from_rows(&[vec![1.0], vec![f64::NAN]]).unwrap();
        assert!(classify(&x, &[0.0, 1.0], &usual("rbf")).unwrap_err().msg.contains("row 1"));
        let x = Matrix::from_rows(&[vec![1.0], vec![2.0]]).unwrap();
        assert!(classify(&x, &[1.0, 1.0], &usual("rbf")).unwrap_err().msg.contains("one value"));
        // Equal rows and a constant target are no reason to fail.
        let same = Matrix::from_rows(&vec![vec![4.0, 4.0]; 5]).unwrap();
        assert_eq!(decide(&model(regress(&same, &[2.0; 5], None, &usual("rbf")).unwrap()), &same).unwrap(), vec![2.0; 5]);
    }
}
