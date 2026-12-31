//! Nonlinear least squares: Levenberg-Marquardt in Moré's trust-region
//! form (J. J. Moré, "The Levenberg-Marquardt algorithm: implementation and
//! theory", Numerical Analysis, Lecture Notes in Mathematics 630, Springer,
//! 1978), the method of MINPACK. `curve_fit`, `least_squares` and
//! `circuit_fit` all end here.
//!
//! What it does that a plain damped Gauss-Newton does not:
//! * a step is judged by how much of the PREDICTED gain it brought, and the
//!   region in which the linear model is trusted grows or shrinks by that;
//! * every parameter is measured in its own unit (the length of its column
//!   of the Jacobian), so an ohm and a farad can stand in one vector;
//! * `tol` is relative to the size of the residual and of the parameters, so
//!   data in microamperes is fitted as well as data in amperes;
//! * the linear problem is solved by QR and SVD, not through `J^T J`, whose
//!   condition number is the square of that of `J`.
//!
//! Bounds are this module's own addition: a parameter on its bound with the
//! gradient pointing out of the box is held for that step, and a trial point
//! is moved back into the box before it is evaluated.

use crate::NumericError;
use nalgebra::DMatrix;

pub struct Fit {
    pub params: Vec<f64>,
    pub residual: Vec<f64>,
    /// `sum(residual^2)`.
    pub cost: f64,
    pub iterations: usize,
    pub converged: bool,
}

fn norm(v: &[f64]) -> f64 {
    v.iter().fold(0.0f64, |a, x| a.hypot(*x))
}

/// The step `p` of length about `delta` (in the scaled variables), and its
/// damping. `s`, `v` and `b` come from the SVD of the scaled Jacobian.
fn damped_step(s: &[f64], v: &DMatrix<f64>, b: &[f64], delta: f64, start: f64) -> (Vec<f64>, f64) {
    let k = s.len();
    let cut = f64::EPSILON * k as f64 * s.iter().fold(0.0f64, |a, x| a.max(*x));
    let parts = |lambda: f64| -> Vec<f64> {
        (0..k).map(|i| if s[i] <= cut { 0.0 } else { s[i] * b[i] / (s[i] * s[i] + lambda) }).collect()
    };
    let mut lambda = 0.0;
    let mut z = parts(0.0);
    let mut length = norm(&z);
    if length > 1.1 * delta {
        // `length(lambda)` falls monotonically; Newton on 1/length, kept
        // inside the bracket in which the answer lies.
        let mut low = 0.0f64;
        let mut high = norm(&(0..k).map(|i| s[i] * b[i]).collect::<Vec<_>>()) / delta;
        lambda = if start > low && start < high { start } else { 1e-3 * high };
        for _ in 0..30 {
            z = parts(lambda);
            length = norm(&z);
            let phi = length - delta;
            if phi.abs() <= 0.1 * delta {
                break;
            }
            if phi > 0.0 { low = low.max(lambda) } else { high = high.min(lambda) }
            let slope: f64 = -(0..k)
                .filter(|&i| s[i] > cut)
                .map(|i| z[i] * z[i] / (s[i] * s[i] + lambda))
                .sum::<f64>()
                / length;
            let next = lambda - (length / delta) * phi / slope;
            lambda = if next > low && next < high { next } else { (low * high).sqrt().max(1e-3 * high) };
        }
    }
    let p = (0..v.nrows()).map(|j| -(0..k).map(|i| v[(j, i)] * z[i]).sum::<f64>()).collect();
    (p, lambda)
}

/// Minimize `sum(residual(p)^2)` from `start`, inside `lower`/`upper`.
pub fn fit(
    residual: &mut dyn FnMut(&[f64]) -> Vec<f64>,
    start: &[f64],
    lower: Option<&[f64]>,
    upper: Option<&[f64]>,
    max_iter: usize,
    tol: f64,
) -> Result<Fit, NumericError> {
    let n = start.len();
    if n == 0 {
        return Err(NumericError::EmptyInput("a fit"));
    }
    let low = |j: usize| lower.and_then(|l| l.get(j)).copied().unwrap_or(f64::NEG_INFINITY);
    let high = |j: usize| upper.and_then(|u| u.get(j)).copied().unwrap_or(f64::INFINITY);
    let into_box = |p: &mut [f64]| {
        for (j, v) in p.iter_mut().enumerate() {
            *v = v.max(low(j)).min(high(j));
        }
    };
    let mut x = start.to_vec();
    into_box(&mut x);
    let mut r = residual(&x);
    let m = r.len();
    if m == 0 {
        return Err(NumericError::EmptyInput("a fit"));
    }
    if let Some(bad) = r.iter().find(|v| !v.is_finite()) {
        return Err(NumericError::BadStart(*bad));
    }
    let mut size = norm(&r);
    let mut scale = vec![0.0f64; n];
    let mut delta = 0.0;
    let mut lambda = 0.0;
    let mut converged = size == 0.0;
    let mut iterations = 0;
    // A trial point had no value, and no full step has been made since: where
    // the steps end now is a wall and not a minimum.
    let mut walled = false;
    let mut done = converged;
    while !done && iterations < max_iter {
        iterations += 1;
        // Forward differences with a step of the parameter's own size; at a
        // bound, or where the model has no value, backward ones. When the
        // difference drowns in the rounding of the residuals (data of size
        // 1e9 and a start of 1, or a start of 1e-12), a larger step.
        let mut jac = DMatrix::<f64>::zeros(m, n);
        let noise = 1e3 * f64::EPSILON * size;
        for j in 0..n {
            let at = x[j];
            let small = f64::EPSILON.sqrt();
            let mut widths: Vec<f64> = [at.abs(), at.abs().max(1.0)]
                .iter()
                .flat_map(|of| [small * of, 1e3 * small * of, 1e6 * small * of, *of])
                .filter(|h| *h > 0.0)
                .collect();
            widths.sort_by(f64::total_cmp);
            widths.dedup();
            'widths: for h in widths {
                for h in [h, -h] {
                    if at + h > high(j) || at + h < low(j) {
                        continue;
                    }
                    x[j] = at + h;
                    let step = x[j] - at;
                    let moved = residual(&x);
                    x[j] = at;
                    if moved.len() != m {
                        return Err(NumericError::ShapeMismatch { expected: m, found: moved.len() });
                    }
                    if step != 0.0 && moved.iter().all(|v| v.is_finite()) {
                        let change: Vec<f64> = moved.iter().zip(&r).map(|(a, b)| a - b).collect();
                        if norm(&change) > noise {
                            (0..m).for_each(|i| jac[(i, j)] = change[i] / step);
                            break 'widths;
                        }
                        break;
                    }
                }
            }
        }
        // No parameter changes anything: nothing was fitted.
        if jac.iter().all(|v| *v == 0.0) {
            converged = false;
            break;
        }
        let gradient: Vec<f64> = (0..n).map(|j| (0..m).map(|i| jac[(i, j)] * r[i]).sum()).collect();
        let first = iterations == 1;
        let mut flat = true;
        for j in 0..n {
            let column = norm(jac.column(j).as_slice());
            scale[j] = scale[j].max(column);
            if column > 0.0 && gradient[j].abs() > tol * column * size {
                flat = false;
            }
        }
        // The sum of squares does not fall in any direction.
        if flat {
            converged = true;
            break;
        }
        let unit = |j: usize| if scale[j] > 0.0 { scale[j] } else { 1.0 };
        if first {
            let far = norm(&(0..n).map(|j| unit(j) * x[j]).collect::<Vec<_>>());
            delta = if far > 0.0 { 100.0 * far } else { 100.0 };
        }
        let free: Vec<usize> = (0..n)
            .filter(|&j| !(x[j] <= low(j) && gradient[j] > 0.0) && !(x[j] >= high(j) && gradient[j] < 0.0))
            .collect();
        if free.is_empty() {
            converged = true;
            break;
        }
        // QR first: the SVD is then of a small square matrix.
        let rows = m.max(free.len());
        let scaled = DMatrix::from_fn(rows, free.len(), |i, c| if i < m { jac[(i, free[c])] / unit(free[c]) } else { 0.0 });
        let mut rhs = DMatrix::from_fn(rows, 1, |i, _| if i < m { r[i] } else { 0.0 });
        let qr = scaled.qr();
        qr.q_tr_mul(&mut rhs);
        let Some(svd) = qr.r().try_svd(true, true, f64::EPSILON, 0) else {
            return Err(NumericError::Decomposition("the Jacobian of the fit could not be decomposed".into()));
        };
        let (Some(u), Some(vt)) = (svd.u, svd.v_t) else {
            return Err(NumericError::Decomposition("the Jacobian of the fit could not be decomposed".into()));
        };
        let k = free.len();
        let s: Vec<f64> = svd.singular_values.iter().copied().collect();
        let b: Vec<f64> = (0..k).map(|i| (0..k).map(|l| u[(l, i)] * rhs[(l, 0)]).sum()).collect();
        let v = vt.transpose();

        loop {
            let (p, damping) = damped_step(&s, &v, &b, delta, lambda);
            lambda = damping;
            let mut trial = x.clone();
            for (c, &j) in free.iter().enumerate() {
                trial[j] += p[c] / unit(j);
            }
            into_box(&mut trial);
            let step: Vec<f64> = (0..n).map(|j| trial[j] - x[j]).collect();
            let length = norm(&(0..n).map(|j| unit(j) * step[j]).collect::<Vec<_>>());
            if first {
                delta = delta.min(length);
            }
            let moved: Vec<f64> = (0..m).map(|i| (0..n).map(|j| jac[(i, j)] * step[j]).sum::<f64>() / size).collect();
            // Share of the sum of squares that goes, predicted and real.
            let slope: f64 = (0..n).map(|j| gradient[j] * step[j]).sum::<f64>() / size / size;
            let predicted = -2.0 * slope - moved.iter().map(|v| v * v).sum::<f64>();
            let r_new = residual(&trial);
            if r_new.len() != m {
                return Err(NumericError::ShapeMismatch { expected: m, found: r_new.len() });
            }
            let size_new = norm(&r_new);
            let real = if size_new.is_finite() && 0.1 * size_new < size { 1.0 - (size_new / size).powi(2) } else { -1.0 };
            let ratio = if predicted > 0.0 { real / predicted } else { 0.0 };
            walled = if size_new.is_finite() { walled && damping > 0.0 } else { true };
            if ratio <= 0.25 {
                let shrink = if real >= 0.0 { 0.5 } else { 0.5 * slope / (slope + 0.5 * real) };
                let shrink = if !(shrink >= 0.1) || real == -1.0 { 0.1 } else { shrink.min(0.5) };
                delta = shrink * delta.min(length / 0.1);
                lambda /= shrink;
            } else if lambda == 0.0 || ratio >= 0.75 {
                delta = 2.0 * length;
                lambda *= 0.5;
            }
            let taken = ratio >= 1e-4;
            if taken {
                x = trial;
                r = r_new;
                size = size_new;
            }
            let far = norm(&(0..n).map(|j| unit(j) * x[j]).collect::<Vec<_>>());
            // No gain left, or no room: the last also when the steps shrink
            // to nothing without either.
            done = size == 0.0
                // (A short step that did all it promised gains little because
                // it is short: the next one is longer.)
                || (real.abs() <= tol && predicted <= tol && 0.5 * ratio <= 1.0 && !(damping > 0.0 && ratio >= 0.75))
                || delta <= tol.max(f64::EPSILON) * far
                || delta < f64::MIN_POSITIVE;
            converged = done && !walled;
            if taken || done {
                break;
            }
        }
    }
    let cost = r.iter().map(|v| v * v).sum();
    Ok(Fit { params: x, residual: r, cost, iterations, converged })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(model: impl Fn(f64, &[f64]) -> f64, truth: &[f64], x: &[f64], start: &[f64]) -> Fit {
        let y: Vec<f64> = x.iter().map(|&x| model(x, truth)).collect();
        fit(&mut |p| x.iter().zip(&y).map(|(&x, y)| model(x, p) - y).collect(), start, None, None, 200, 1e-10).unwrap()
    }

    fn near(got: &[f64], want: &[f64]) {
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() <= 1e-6 * w.abs(), "{got:?}, want {want:?}");
        }
    }

    fn grid(from: f64, to: f64, n: usize) -> Vec<f64> {
        (0..n).map(|i| from + (to - from) * i as f64 / (n - 1) as f64).collect()
    }

    #[test]
    fn a_decay_is_found_from_every_start() {
        let decay = |x: f64, p: &[f64]| p[0] * (-p[1] * x).exp() + p[2];
        for start in [[1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 1.0, -1.0], [5.0, 2.0, 0.0], [0.1, 0.1, 0.1]] {
            let f = run(decay, &[2.0, 0.5, 1.0], &grid(0.0, 4.0, 5), &start);
            assert!(f.converged);
            near(&f.params, &[2.0, 0.5, 1.0]);
        }
    }

    #[test]
    fn the_size_of_the_data_does_not_matter() {
        for unit in [1e-12, 1e-6, 1.0, 1e9] {
            let decay = move |x: f64, p: &[f64]| p[0] * (-p[1] * x).exp() + p[2];
            let truth = [2.5 * unit, 1.3, 0.5 * unit];
            let f = run(decay, &truth, &grid(0.0, 4.0, 50), &[unit, 1.0, unit]);
            assert!(f.converged, "{unit}");
            near(&f.params, &truth);
        }
        // An ohm and a farad in one vector.
        let rc = |x: f64, p: &[f64]| p[0] / (1.0 + (x * p[0] * p[1]).powi(2)).sqrt();
        near(&run(rc, &[1e4, 1e-7], &grid(10.0, 2e4, 50), &[3e3, 3e-7]).params, &[1e4, 1e-7]);
    }

    #[test]
    fn a_start_far_from_the_size_of_the_data_is_no_minimum() {
        let line = |x: f64, p: &[f64]| p[0] * x + p[1];
        let x = grid(0.0, 5.0, 6);
        for (truth, start) in [([5e8, 1e9], [1.0, 1.0]), ([5e11, 1e12], [1.0, 1.0]), ([2.0, 3.0], [1.0, 1e-9]), ([2.0, 3.0], [1e-14, 1e-12]), ([2.0, 3.0], [0.0, 0.0])] {
            let f = run(line, &truth, &x, &start);
            assert!(f.converged, "{truth:?} from {start:?}");
            near(&f.params, &truth);
        }
        let decay = |x: f64, p: &[f64]| p[0] * (-p[1] * x).exp();
        near(&run(decay, &[3e9, 0.7], &x, &[1.0, 1.0]).params, &[3e9, 0.7]);
        near(&run(decay, &[2.0, 0.5], &x, &[1e-12, 0.0]).params, &[2.0, 0.5]);
        // A bell far away from the data says nothing about them.
        let bell = |x: f64, p: &[f64]| p[0] * (-0.5 * ((x - p[1]) / p[2]).powi(2)).exp();
        assert!(!run(bell, &[2.0, 2.5, 1.0], &x, &[1.0, 1000.0, 0.5]).converged);
    }

    #[test]
    fn a_bound_holds_and_the_others_still_move() {
        // Without the bound the slope is 2; with it, the offset is the mean
        // of what is left.
        let x = grid(0.0, 4.0, 5);
        let mut seen_outside = false;
        let f = fit(
            &mut |p| {
                seen_outside |= p[0] > 1.0;
                x.iter().map(|x| p[0] * x + p[1] - (2.0 * x + 1.0)).collect()
            },
            &[0.5, 0.0],
            Some(&[0.0]),
            Some(&[1.0]),
            200,
            1e-10,
        )
        .unwrap();
        assert!(f.converged && !seen_outside);
        near(&f.params, &[1.0, 3.0]);
    }

    #[test]
    fn a_model_without_a_value_is_told_and_not_called_converged() {
        let nan = fit(&mut |_| vec![f64::NAN, 1.0], &[1.0], None, None, 200, 1e-10);
        assert!(matches!(nan, Err(NumericError::BadStart(_))));
        // The minimum lies at 2, but there is no value beyond 1.
        let wall = fit(&mut |p| vec![if p[0] > 1.0 { f64::NAN } else { p[0] - 2.0 }], &[0.5], None, None, 200, 1e-10).unwrap();
        assert!(!wall.converged && (wall.params[0] - 1.0).abs() < 0.2, "{:?}", wall.params);
        // Fewer values than parameters: any exact answer will do.
        let under = fit(&mut |p| vec![p[0] + p[1] - 3.0], &[0.0, 0.0], None, None, 200, 1e-10).unwrap();
        assert!(under.cost < 1e-20);
    }
}
