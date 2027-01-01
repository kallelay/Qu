//! `logistic_model`: the probability of each class, for two classes or more.
//!
//! The coefficients are the minimum of
//! `sum(-log(probability of the right class)) + l2/2 * sum(weights^2)`,
//! which is convex, found by Newton steps whose linear systems are solved by
//! conjugate gradients (Lin, Weng, Keerthi, "Trust region Newton method for
//! large-scale logistic regression", JMLR 9, 2008). Until v0.4.52 it took
//! 1000 gradient steps of a fixed size, which ended far from the minimum as
//! soon as the columns had different sizes, and knew two classes only.
//!
//! The columns are brought to mean 0 and deviation 1 first, so that the
//! penalty treats them alike; the coefficients come back for the columns as
//! they were given. The intercept is never penalised.
use super::svm::Scale;
use super::{Matrix, R};
use rayon::prelude::*;

pub(super) struct Fit {
    /// One row for two classes (the weight of the larger label), else one per class.
    pub coef: Vec<Vec<f64>>,
    pub intercept: Vec<f64>,
    /// The mean loss before every step and at the end, without the penalty.
    pub losses: Vec<f64>,
    pub converged: bool,
    /// Some row has a probability of practically 0 or 1. Without a penalty
    /// that means that the classes can be separated, and that the
    /// coefficients have no finite best value (Albert, Anderson,
    /// Biometrika 71, 1984).
    pub certain: bool,
}

/// The probabilities of the classes from their scores. One score: two classes.
pub(super) fn probabilities(score: &mut [f64]) {
    if let [z] = score {
        *z = 1.0 / (1.0 + (-*z).exp());
        return;
    }
    let top = score.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    score.iter_mut().for_each(|z| *z = (*z - top).exp());
    let sum: f64 = score.iter().sum();
    score.iter_mut().for_each(|z| *z /= sum);
}

struct Problem<'a> {
    /// Rows of scaled columns.
    x: &'a [f64],
    d: usize,
    /// The class of every row.
    class: &'a [usize],
    /// Rows of scores per row: 1 for two classes, else their number.
    m: usize,
    l2: f64,
}

/// Rows worked on together. Fixed, so that the sums are added in the same
/// order on every PC and the result is the same to the last digit.
const BLOCK: usize = 512;

impl Problem<'_> {
    fn n(&self) -> usize {
        self.class.len()
    }

    /// Adds up what `f` writes for each block of rows.
    fn sum(&self, size: usize, f: impl Fn(usize, &mut [f64]) + Sync) -> Vec<f64> {
        let blocks = self.n().div_ceil(BLOCK);
        let part = |b: usize| {
            let mut out = vec![0.0; size];
            (b * BLOCK..((b + 1) * BLOCK).min(self.n())).for_each(|i| f(i, &mut out));
            out
        };
        let parts: Vec<Vec<f64>> = if self.x.len() * self.m > 20_000 {
            (0..blocks).into_par_iter().map(part).collect()
        } else {
            (0..blocks).map(part).collect()
        };
        let mut total = vec![0.0; size];
        parts.iter().for_each(|p| total.iter_mut().zip(p).for_each(|(t, v)| *t += v));
        total
    }

    /// `w` holds d weights and the intercept, for each score in turn.
    fn scores(&self, w: &[f64], i: usize, out: &mut Vec<f64>) {
        let row = &self.x[i * self.d..(i + 1) * self.d];
        out.clear();
        out.extend(w.chunks(self.d + 1).map(|w| row.iter().zip(w).map(|(x, w)| x * w).sum::<f64>() + w[self.d]));
    }

    fn penalty(&self, w: &[f64]) -> f64 {
        0.5 * self.l2 * w.chunks(self.d + 1).flat_map(|w| &w[..self.d]).map(|v| v * v).sum::<f64>()
    }

    /// The loss without the penalty.
    fn loss(&self, w: &[f64]) -> f64 {
        self.sum(1, |i, out| {
            let mut z = Vec::with_capacity(self.m);
            self.scores(w, i, &mut z);
            out[0] += if self.m == 1 {
                // log(1 + exp(-z)) for the larger label, without overflow.
                let z = if self.class[i] == 1 { z[0] } else { -z[0] };
                (-z.abs()).exp().ln_1p() + (-z).max(0.0)
            } else {
                let top = z.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                top + z.iter().map(|v| (v - top).exp()).sum::<f64>().ln() - z[self.class[i]]
            };
        })[0]
    }

    /// Adds `value[k] * (row, 1)` to the block of each score.
    fn spread(&self, i: usize, value: &[f64], out: &mut [f64]) {
        let row = &self.x[i * self.d..(i + 1) * self.d];
        for (v, out) in value.iter().zip(out.chunks_mut(self.d + 1)) {
            out.iter_mut().zip(row).for_each(|(o, x)| *o += v * x);
            out[self.d] += v;
        }
    }

    fn add_penalty(&self, w: &[f64], out: &mut [f64]) {
        for (out, w) in out.chunks_mut(self.d + 1).zip(w.chunks(self.d + 1)) {
            out[..self.d].iter_mut().zip(w).for_each(|(o, w)| *o += self.l2 * w);
        }
    }

    /// The slope at `w`, and the probabilities there, row by row.
    fn slope(&self, w: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let mut p = vec![0.0; self.n() * self.m];
        let fill = |(i, p): (usize, &mut [f64])| {
            let mut z = Vec::with_capacity(self.m);
            self.scores(w, i, &mut z);
            probabilities(&mut z);
            p.copy_from_slice(&z);
        };
        p.par_chunks_mut(self.m).with_min_len(BLOCK).enumerate().for_each(fill);
        let mut g = self.sum(w.len(), |i, out| {
            let mut off = p[i * self.m..(i + 1) * self.m].to_vec();
            if self.m > 1 {
                off[self.class[i]] -= 1.0;
            } else if self.class[i] == 1 {
                off[0] -= 1.0;
            }
            self.spread(i, &off, out);
        });
        self.add_penalty(w, &mut g);
        (g, p)
    }

    /// The matrix of second derivatives times `v`.
    fn bend(&self, p: &[f64], v: &[f64]) -> Vec<f64> {
        let mut out = self.sum(v.len(), |i, out| {
            let p = &p[i * self.m..(i + 1) * self.m];
            let mut z = Vec::with_capacity(self.m);
            self.scores(v, i, &mut z);
            if self.m == 1 {
                z[0] *= p[0] * (1.0 - p[0]);
            } else {
                let mean: f64 = z.iter().zip(p).map(|(z, p)| z * p).sum();
                z.iter_mut().zip(p).for_each(|(z, p)| *z = p * (*z - mean));
            }
            self.spread(i, &z, out);
        });
        self.add_penalty(v, &mut out);
        out
    }

    /// The diagonal of that matrix.
    fn bend_diagonal(&self, p: &[f64], size: usize) -> Vec<f64> {
        let mut out = self.sum(size, |i, out| {
            let row = &self.x[i * self.d..(i + 1) * self.d];
            for (p, out) in p[i * self.m..(i + 1) * self.m].iter().zip(out.chunks_mut(self.d + 1)) {
                let c = p * (1.0 - p);
                out.iter_mut().zip(row).for_each(|(o, x)| *o += c * x * x);
                out[self.d] += c;
            }
        });
        for out in out.chunks_mut(self.d + 1) {
            out[..self.d].iter_mut().for_each(|o| *o += self.l2);
        }
        out.iter_mut().for_each(|o| *o = o.max(1e-300));
        out
    }

    /// Solves `bend * s = -g` well enough for the next step.
    fn newton_step(&self, p: &[f64], g: &[f64], accuracy: f64) -> Vec<f64> {
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let diagonal = self.bend_diagonal(p, g.len());
        let mut s = vec![0.0; g.len()];
        let mut r: Vec<f64> = g.iter().map(|v| -v).collect();
        let mut z: Vec<f64> = r.iter().zip(&diagonal).map(|(r, d)| r / d).collect();
        let mut dir = z.clone();
        let mut rz = dot(&r, &z);
        let goal = accuracy * dot(g, g).sqrt();
        for _ in 0..(10 * g.len()).clamp(50, 2000) {
            let h = self.bend(p, &dir);
            let curve = dot(&dir, &h);
            // Flat: classes that can be separated, or a class shared by all.
            if !(curve > 1e-300) {
                break;
            }
            let a = rz / curve;
            s.iter_mut().zip(&dir).for_each(|(s, d)| *s += a * d);
            r.iter_mut().zip(&h).for_each(|(r, h)| *r -= a * h);
            if dot(&r, &r).sqrt() <= goal {
                break;
            }
            z = r.iter().zip(&diagonal).map(|(r, d)| r / d).collect();
            let next = dot(&r, &z);
            dir.iter_mut().zip(&z).for_each(|(d, z)| *d = z + next / rz * *d);
            rz = next;
        }
        s
    }
}

/// `class` holds 0..k for each row of `x`.
pub(super) fn fit(x: &Matrix, class: &[usize], k: usize, l2: f64, scale: bool, max_iter: usize) -> R<Fit> {
    let (n, d) = x.shape();
    let scale = Scale::of(x, scale);
    let rows = scale.rows(x);
    let m = if k == 2 { 1 } else { k };
    let problem = Problem { x: &rows, d, class, m, l2 };
    let mut w = vec![0.0; m * (d + 1)];
    let mut loss = problem.loss(&w);
    let mut losses = vec![loss / n as f64];
    let (mut converged, mut certain) = (false, false);
    let mut first = 0.0;
    for step in 0..=max_iter {
        let (g, p) = problem.slope(&w);
        let size = g.iter().map(|v| v * v).sum::<f64>().sqrt();
        certain = p.iter().any(|p| *p < 1e-9 || *p > 1.0 - 1e-9);
        if step == 0 {
            first = size;
        }
        if size <= 1e-10 * first.max(1.0) {
            converged = true;
            break;
        }
        if step == max_iter {
            break;
        }
        let s = problem.newton_step(&p, &g, (size / first).sqrt().clamp(1e-8, 0.1));
        let down: f64 = s.iter().zip(&g).map(|(s, g)| s * g).sum();
        let here = loss + problem.penalty(&w);
        let mut t = 1.0;
        let mut found = false;
        for _ in 0..40 {
            let next: Vec<f64> = w.iter().zip(&s).map(|(w, s)| w + t * s).collect();
            let there = problem.loss(&next);
            if there + problem.penalty(&next) <= here + 1e-4 * t * down {
                // A step that takes nothing off is one along the bottom.
                found = here - (there + problem.penalty(&next)) > 4.0 * f64::EPSILON * here.abs();
                (w, loss) = (next, there);
                break;
            }
            t *= 0.5;
        }
        if !found {
            // Nothing below within the accuracy of the numbers: this is the bottom.
            converged = size <= 1e-6 * first.max(1.0);
            break;
        }
        losses.push(loss / n as f64);
    }
    // Adding the same amount to all classes changes no probability; the
    // usual choice is that they add up to 0.
    if m > 1 {
        for j in 0..=d {
            let mean = (0..m).map(|c| w[c * (d + 1) + j]).sum::<f64>() / m as f64;
            (0..m).for_each(|c| w[c * (d + 1) + j] -= mean);
        }
    }
    let (coef, intercept) = w.chunks(d + 1).map(|w| scale.undo(&w[..d], w[d])).unzip();
    Ok(Fit { coef, intercept, losses, converged, certain })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One yes/no column: the best coefficients are the log odds, known by hand.
    #[test]
    fn a_two_by_two_table_gives_the_log_odds() {
        // x = 0: 30 of 40 are class 1; x = 1: 10 of 50.
        let mut rows = Vec::new();
        let mut class = Vec::new();
        for (x, ones, all) in [(0.0, 30, 40), (1.0, 10, 50)] {
            for i in 0..all {
                rows.push(vec![x]);
                class.push(usize::from(i < ones));
            }
        }
        let f = fit(&Matrix::from_rows(&rows).unwrap(), &class, 2, 0.0, true, 100).unwrap();
        assert!(f.converged && !f.certain);
        assert!((f.intercept[0] - 3f64.ln()).abs() < 1e-9, "{:?}", f.intercept);
        assert!((f.coef[0][0] - (0.25f64.ln() - 3f64.ln())).abs() < 1e-9, "{:?}", f.coef);
    }

    /// Without columns that say anything the classes keep their shares.
    #[test]
    fn three_classes_keep_their_shares() {
        let class: Vec<usize> = (0..100).map(|i| if i < 50 { 0 } else if i < 80 { 1 } else { 2 }).collect();
        let x = Matrix::from_rows(&vec![vec![5.0]; 100]).unwrap();
        let f = fit(&x, &class, 3, 1.0, true, 100).unwrap();
        let mut p: Vec<f64> = f.coef.iter().zip(&f.intercept).map(|(w, b)| 5.0 * w[0] + b).collect();
        probabilities(&mut p);
        for (p, want) in p.iter().zip([0.5, 0.3, 0.2]) {
            assert!((p - want).abs() < 1e-9, "{p} {want}");
        }
    }

    #[test]
    fn separable_classes_without_a_penalty_are_noticed() {
        let x = Matrix::from_rows(&[vec![1.0], vec![2.0], vec![3.0], vec![4.0]]).unwrap();
        let free = fit(&x, &[0, 0, 1, 1], 2, 0.0, true, 100).unwrap();
        assert!(free.certain && free.coef[0][0] > 10.0);
        let held = fit(&x, &[0, 0, 1, 1], 2, 1.0, true, 100).unwrap();
        assert!(held.converged && !held.certain);
        // The boundary lies in the middle by symmetry.
        assert!((held.intercept[0] / held.coef[0][0] + 2.5).abs() < 1e-9);
    }
}
