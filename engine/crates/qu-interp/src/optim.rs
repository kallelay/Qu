//! Newer optimizers for `fit(optimizer=...)` and the reinforcement-learning
//! agents: `lion`, `radam`, `adabelief`, `lamb`, `ademamix` and `muon`.
//!
//! Each rule updates one parameter tensor in place, holding its own state in
//! a list of buffers (`slots`) that the caller keeps between steps. `t` is the
//! 1-based step number.

use super::*;

pub(crate) const NAMES: &[&str] = &["adabelief", "ademamix", "lamb", "lion", "make_optimizer", "muon", "radam"];

#[derive(Clone, Copy, Debug)]
pub(crate) enum Rule {
    /// Chen et al. 2023: the sign of an interpolated momentum.
    Lion { beta1: f64, beta2: f64, decay: f64 },
    /// Liu et al. 2020: Adam with a variance rectification that switches off
    /// the adaptive step while the variance estimate is unreliable.
    RAdam { beta1: f64, beta2: f64, eps: f64 },
    /// Zhuang et al. 2020: Adam scaled by the surprise of the gradient
    /// relative to its running mean.
    AdaBelief { beta1: f64, beta2: f64, eps: f64, decay: f64 },
    /// You et al. 2019: Adam with a per-tensor trust ratio, for large batches.
    Lamb { beta1: f64, beta2: f64, eps: f64, decay: f64 },
    /// Pagliardini et al. 2024: Adam with a second, very slow momentum.
    AdEMAMix { beta1: f64, beta2: f64, beta3: f64, alpha: f64, eps: f64, decay: f64 },
    /// Jordan et al. 2024: momentum made orthogonal by Newton-Schulz
    /// iterations, for weight matrices; AdamW for everything else.
    Muon { momentum: f64, nesterov: bool, steps: usize, decay: f64 },
}

impl Rule {
    /// The rule and learning rate described by an optimizer spec, if it is
    /// one of ours.
    pub(crate) fn from_spec(m: &ModelHandle) -> Option<(Rule, f64)> {
        let num = |k: &str, d: f64| m.field(k).and_then(|v| v.as_num().ok()).unwrap_or(d);
        let flag = |k: &str, d: bool| match m.field(k) {
            Some(Value::Bool(b)) => *b,
            _ => d,
        };
        let (b1, b2, eps) = (num("beta1", 0.9), num("beta2", 0.999), num("eps", 1e-8));
        Some(match m.kind.as_str() {
            "lion" => (Rule::Lion { beta1: num("beta1", 0.9), beta2: num("beta2", 0.99), decay: num("weight_decay", 0.0) }, num("lr", 1e-4)),
            "radam" => (Rule::RAdam { beta1: b1, beta2: b2, eps }, num("lr", 1e-3)),
            "adabelief" => (Rule::AdaBelief { beta1: b1, beta2: b2, eps, decay: num("weight_decay", 0.0) }, num("lr", 1e-3)),
            "lamb" => (Rule::Lamb { beta1: b1, beta2: b2, eps, decay: num("weight_decay", 0.01) }, num("lr", 1e-3)),
            "ademamix" => (
                Rule::AdEMAMix { beta1: b1, beta2: b2, beta3: num("beta3", 0.9999), alpha: num("alpha", 5.0), eps, decay: num("weight_decay", 0.0) },
                num("lr", 1e-3),
            ),
            "muon" => (
                Rule::Muon { momentum: num("momentum", 0.95), nesterov: flag("nesterov", true), steps: num("ns_steps", 5.0) as usize, decay: num("weight_decay", 0.0) },
                num("lr", 0.02),
            ),
            _ => return None,
        })
    }
}

const KNOWN: &[&str] = &[
    "sgd", "adam", "adamw", "adamax", "nadam", "rmsprop", "adagrad", "adadelta", "nesterov_sgd",
    "lion", "radam", "adabelief", "lamb", "ademamix", "muon",
];

/// `make_optimizer("lion", lr=0.001)`: an optimizer chosen by name, which is
/// what a hyperparameter search hands you.
pub(crate) fn builtin(interp: &mut Interp, name: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    if name != "make_optimizer" {
        return spec(name, args, style);
    }
    let which = match args {
        [Value::Str(s)] => s.to_string(),
        _ => return e("make_optimizer(name, lr=...): the name must be text such as \"adam\" or \"lion\""),
    };
    if !KNOWN.contains(&which.as_str()) {
        return e(format!("make_optimizer: unknown optimizer \"{which}\"; choose one of {}", KNOWN.join(", ")));
    }
    // Every option is the inner optimizer's to read, and it must have taken them all.
    mark_style_read_all();
    let made = interp.call_builtin(&which, Vec::new(), None, style.to_vec())?;
    if let Value::Model(m) = &made {
        for (k, _) in style {
            if m.field(k).is_none() {
                return e(format!("make_optimizer: {which} has no option `{k}`"));
            }
        }
    }
    Ok(made)
}

/// `lion(lr=, ...)` and the others: just the recipe, the way `adam(lr=)` is.
fn spec(name: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    if !args.is_empty() {
        return e(format!("{name}(lr=...) only describes an optimizer: pass it to fit as optimizer={name}(...)"));
    }
    let keys: &[&str] = match name {
        "lion" => &["lr", "beta1", "beta2", "weight_decay"],
        "radam" => &["lr", "beta1", "beta2", "eps"],
        "adabelief" | "lamb" => &["lr", "beta1", "beta2", "eps", "weight_decay"],
        "ademamix" => &["lr", "beta1", "beta2", "beta3", "alpha", "eps", "weight_decay"],
        _ => &["lr", "momentum", "nesterov", "ns_steps", "weight_decay"],
    };
    let mut fields = Vec::new();
    for key in keys {
        let Some((_, v)) = style_entry(style, key) else { continue };
        let ok = if *key == "nesterov" { matches!(v, Value::Bool(_)) } else { v.as_num().is_ok() };
        if !ok {
            return e(format!("{name}: {key} must be {}", if *key == "nesterov" { "true or false" } else { "a number" }));
        }
        let x = v.as_num().unwrap_or(0.0);
        let bad = match *key {
            "lr" | "eps" => !(x > 0.0),
            "weight_decay" => !(x >= 0.0),
            "alpha" => !(x >= 0.0),
            "ns_steps" => !(x >= 1.0 && x.fract() == 0.0),
            "nesterov" => false,
            _ => !(0.0..1.0).contains(&x),
        };
        if bad {
            return e(format!("{name}: {key} is out of range, got {x}"));
        }
        fields.push((key.to_string(), v.clone()));
    }
    Ok(Value::Model(Arc::new(ModelHandle::new(name, fields))))
}

fn slot(slots: &mut Vec<Vec<f64>>, count: usize, n: usize) {
    if slots.len() != count || slots.iter().any(|s| s.len() != n) {
        *slots = vec![vec![0.0; n]; count];
    }
}

fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn norm(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// One step on `p` (a `rows x cols` tensor stored row by row).
pub(crate) fn step(rule: Rule, slots: &mut Vec<Vec<f64>>, p: &mut [f64], g: &[f64], rows: usize, cols: usize, lr: f64, t: i32) {
    let n = p.len();
    match rule {
        Rule::Lion { beta1, beta2, decay } => {
            slot(slots, 1, n);
            let m = &mut slots[0];
            for i in 0..n {
                let c = beta1 * m[i] + (1.0 - beta1) * g[i];
                p[i] -= lr * (sign(c) + decay * p[i]);
                m[i] = beta2 * m[i] + (1.0 - beta2) * g[i];
            }
        }
        Rule::RAdam { beta1, beta2, eps } => {
            slot(slots, 2, n);
            let (b1t, b2t) = (beta1.powi(t), beta2.powi(t));
            let rho_inf = 2.0 / (1.0 - beta2) - 1.0;
            let rho = rho_inf - 2.0 * t as f64 * b2t / (1.0 - b2t);
            let rect = if rho > 5.0 { Some((((rho - 4.0) * (rho - 2.0) * rho_inf) / ((rho_inf - 4.0) * (rho_inf - 2.0) * rho)).sqrt()) } else { None };
            let (m, v) = slots.split_at_mut(1);
            let (m, v) = (&mut m[0], &mut v[0]);
            for i in 0..n {
                m[i] = beta1 * m[i] + (1.0 - beta1) * g[i];
                v[i] = beta2 * v[i] + (1.0 - beta2) * g[i] * g[i];
                let m_hat = m[i] / (1.0 - b1t);
                p[i] -= match rect {
                    Some(r) => lr * m_hat * r * (1.0 - b2t).sqrt() / (v[i].sqrt() + eps),
                    None => lr * m_hat,
                };
            }
        }
        Rule::AdaBelief { beta1, beta2, eps, decay } => {
            slot(slots, 2, n);
            let (b1t, b2t) = (beta1.powi(t), beta2.powi(t));
            let (m, s) = slots.split_at_mut(1);
            let (m, s) = (&mut m[0], &mut s[0]);
            for i in 0..n {
                m[i] = beta1 * m[i] + (1.0 - beta1) * g[i];
                let surprise = g[i] - m[i];
                s[i] = beta2 * s[i] + (1.0 - beta2) * surprise * surprise + eps;
                let (m_hat, s_hat) = (m[i] / (1.0 - b1t), s[i] / (1.0 - b2t));
                p[i] -= lr * (m_hat / (s_hat.sqrt() + eps) + decay * p[i]);
            }
        }
        Rule::Lamb { beta1, beta2, eps, decay } => {
            slot(slots, 2, n);
            let (b1t, b2t) = (beta1.powi(t), beta2.powi(t));
            let (m, v) = slots.split_at_mut(1);
            let (m, v) = (&mut m[0], &mut v[0]);
            let mut u = vec![0.0; n];
            for i in 0..n {
                m[i] = beta1 * m[i] + (1.0 - beta1) * g[i];
                v[i] = beta2 * v[i] + (1.0 - beta2) * g[i] * g[i];
                u[i] = (m[i] / (1.0 - b1t)) / ((v[i] / (1.0 - b2t)).sqrt() + eps) + decay * p[i];
            }
            let (pn, un) = (norm(p), norm(&u));
            let trust = if pn > 0.0 && un > 0.0 { pn / un } else { 1.0 };
            for i in 0..n {
                p[i] -= lr * trust * u[i];
            }
        }
        Rule::AdEMAMix { beta1, beta2, beta3, alpha, eps, decay } => {
            slot(slots, 3, n);
            let (b1t, b2t) = (beta1.powi(t), beta2.powi(t));
            let (fast, rest) = slots.split_at_mut(1);
            let (slow, v) = rest.split_at_mut(1);
            let (fast, slow, v) = (&mut fast[0], &mut slow[0], &mut v[0]);
            for i in 0..n {
                fast[i] = beta1 * fast[i] + (1.0 - beta1) * g[i];
                slow[i] = beta3 * slow[i] + (1.0 - beta3) * g[i];
                v[i] = beta2 * v[i] + (1.0 - beta2) * g[i] * g[i];
                let v_hat = v[i] / (1.0 - b2t);
                p[i] -= lr * ((fast[i] / (1.0 - b1t) + alpha * slow[i]) / (v_hat.sqrt() + eps) + decay * p[i]);
            }
        }
        Rule::Muon { momentum, nesterov, steps, decay } => {
            if rows < 2 || cols < 2 {
                // Biases and vectors: AdamW with the usual constants.
                let m = Rule::AdEMAMix { beta1: 0.9, beta2: 0.999, beta3: 0.0, alpha: 0.0, eps: 1e-8, decay };
                // (beta3 = 0 and alpha = 0 turn the slow momentum off.)
                step(m, slots, p, g, rows, cols, lr * 0.05, t);
                return;
            }
            slot(slots, 1, n);
            let buf = &mut slots[0];
            let mut u = vec![0.0; n];
            for i in 0..n {
                buf[i] = momentum * buf[i] + g[i];
                u[i] = if nesterov { g[i] + momentum * buf[i] } else { buf[i] };
            }
            let x = orthogonalize(&u, rows, cols, steps);
            let scale = (rows as f64 / cols as f64).max(1.0).sqrt();
            for i in 0..n {
                p[i] -= lr * (scale * x[i] + decay * p[i]);
            }
        }
    }
}

/// Newton-Schulz iterations toward the nearest matrix with unit singular
/// values (the quintic from the Muon write-up, which settles singular values
/// within about 0.7 to 1.2 of one rather than exactly on it).
pub(crate) fn orthogonalize(g: &[f64], rows: usize, cols: usize, steps: usize) -> Vec<f64> {
    let (a, b, c) = (3.4445, -4.7750, 2.0315);
    // Work with the wide orientation so the Gram matrix is the small one.
    let tall = rows > cols;
    let (r, k) = if tall { (cols, rows) } else { (rows, cols) };
    let mut x = if tall {
        let mut t = vec![0.0; g.len()];
        for i in 0..rows {
            for j in 0..cols {
                t[j * rows + i] = g[i * cols + j];
            }
        }
        t
    } else {
        g.to_vec()
    };
    let scale = norm(&x) + 1e-7;
    x.iter_mut().for_each(|v| *v /= scale);
    for _ in 0..steps {
        // gram = x x', second = gram gram
        let mut gram = vec![0.0; r * r];
        for i in 0..r {
            for j in 0..r {
                gram[i * r + j] = (0..k).map(|l| x[i * k + l] * x[j * k + l]).sum();
            }
        }
        let mut poly = vec![0.0; r * r];
        for i in 0..r {
            for j in 0..r {
                let sq: f64 = (0..r).map(|l| gram[i * r + l] * gram[l * r + j]).sum();
                poly[i * r + j] = b * gram[i * r + j] + c * sq;
            }
        }
        let mut next = vec![0.0; r * k];
        for i in 0..r {
            for l in 0..k {
                let mix: f64 = (0..r).map(|j| poly[i * r + j] * x[j * k + l]).sum();
                next[i * k + l] = a * x[i * k + l] + mix;
            }
        }
        x = next;
    }
    if tall {
        let mut t = vec![0.0; g.len()];
        for i in 0..rows {
            for j in 0..cols {
                t[i * cols + j] = x[j * rows + i];
            }
        }
        t
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(rule: Rule, p: &[f64], grads: &[&[f64]], lr: f64) -> Vec<f64> {
        let mut p = p.to_vec();
        let mut slots = Vec::new();
        let n = p.len();
        for (i, g) in grads.iter().enumerate() {
            step(rule, &mut slots, &mut p, g, 1, n, lr, i as i32 + 1);
        }
        p
    }

    fn close(a: &[f64], b: &[f64]) {
        for (x, y) in a.iter().zip(b) {
            assert!((x - y).abs() < 1e-9, "{a:?} vs {b:?}");
        }
    }

    #[test]
    fn lion_steps_by_the_sign_of_the_interpolated_momentum() {
        let rule = Rule::Lion { beta1: 0.9, beta2: 0.99, decay: 0.0 };
        // First step: m = 0, so only the gradient's sign counts (and 0 stays put).
        close(&run(rule, &[1.0, -2.0, 0.5], &[&[0.3, -0.2, 0.0]], 0.1), &[0.9, -1.9, 0.5]);
        // Second step: m = 0.01 g1; 0.9 m + 0.1 g2 = (-0.0973, +0.0982, +0.01).
        close(&run(rule, &[1.0, -2.0, 0.5], &[&[0.3, -0.2, 0.0], &[-1.0, 1.0, 0.1]], 0.1), &[1.0, -2.0, 0.4]);
        // Decoupled weight decay: p -= lr * (sign + decay * p).
        let decayed = Rule::Lion { beta1: 0.9, beta2: 0.99, decay: 0.5 };
        close(&run(decayed, &[2.0], &[&[1.0]], 0.1), &[2.0 - 0.1 * (1.0 + 0.5 * 2.0)]);
    }

    #[test]
    fn radam_starts_as_momentum_sgd_then_turns_adaptive() {
        let rule = Rule::RAdam { beta1: 0.9, beta2: 0.999, eps: 1e-8 };
        // rho_1 = 1 <= 5, so the first steps are p -= lr * m_hat (= lr * g at step 1).
        close(&run(rule, &[1.0], &[&[2.0]], 0.1), &[0.8]);
        // Five more unit gradients are still plain momentum steps (rho <= 5)...
        let five = run(rule, &[0.0], &vec![&[1.0][..]; 5], 0.01)[0];
        assert!((five + 0.05).abs() < 1e-12, "got {five}");
        // ...and the sixth is rectified down to a few percent of lr.
        let six = run(rule, &[0.0], &vec![&[1.0][..]; 6], 0.01)[0];
        let moved = (six - five).abs();
        assert!(moved > 0.0 && moved < 0.1 * 0.01, "rectified step {moved}");
    }

    #[test]
    fn adabelief_divides_by_the_surprise_not_the_square() {
        let rule = Rule::AdaBelief { beta1: 0.9, beta2: 0.999, eps: 1e-8, decay: 0.0 };
        let g: f64 = 2.0;
        // t = 1: m_hat = g; s_hat = (0.81 g^2 + eps / (1 - beta2)) after bias correction.
        let s_hat = 0.81 * g * g + 1e-8 / 0.001;
        close(&run(rule, &[1.0], &[&[g]], 0.1), &[1.0 - 0.1 * g / (s_hat.sqrt() + 1e-8)]);
        // A steady gradient has no surprise, so the step grows far past Adam's: it keeps going.
        let steady = run(rule, &[0.0], &vec![&[1.0][..]; 50], 0.01)[0];
        assert!(steady < -0.5, "steady gradients should move quickly, got {steady}");
    }

    #[test]
    fn lamb_scales_the_step_by_weights_over_update() {
        let rule = Rule::Lamb { beta1: 0.9, beta2: 0.999, eps: 1e-8, decay: 0.0 };
        // t = 1: u = sign(g) = (1, 1), |u| = sqrt 2; |p| = 5, so the step is lr * 5 / sqrt 2 each.
        let out = run(rule, &[3.0, 4.0], &[&[1.0, 1.0]], 0.01);
        let step = 0.01 * 5.0 / 2f64.sqrt();
        close(&out, &[3.0 - step, 4.0 - step]);
    }

    #[test]
    fn ademamix_adds_a_slow_momentum_to_the_fast_one() {
        let rule = Rule::AdEMAMix { beta1: 0.9, beta2: 0.999, beta3: 0.9999, alpha: 5.0, eps: 1e-8, decay: 0.0 };
        // t = 1: (g + 5 * 0.0001 g) / |g| = 1.0005.
        close(&run(rule, &[1.0], &[&[2.0]], 0.1), &[1.0 - 0.1 * 1.0005 * (2.0 / (2.0 + 1e-8))]);
    }

    #[test]
    fn muon_orthogonalizes_whatever_scale_the_gradient_has() {
        let g: Vec<f64> = (0..12).map(|i| ((i * 7 + 3) % 11) as f64 - 4.0).collect();
        let small = orthogonalize(&g, 4, 3, 5);
        let big = orthogonalize(&g.iter().map(|v| v * 1e4).collect::<Vec<_>>(), 4, 3, 5);
        // (equal up to the 1e-7 added to the norm)
        for (x, y) in small.iter().zip(&big) {
            assert!((x - y).abs() < 1e-5, "{small:?} vs {big:?}");
        }
        // Three singular values near one: squared entries sum to about three.
        let energy: f64 = small.iter().map(|v| v * v).sum();
        assert!(energy > 3.0 * 0.4 && energy < 3.0 * 1.7, "energy {energy}");
        // And the wide orientation agrees with the tall one.
        let mut wide = vec![0.0; 12];
        for i in 0..4 {
            for j in 0..3 {
                wide[j * 4 + i] = g[i * 3 + j];
            }
        }
        let w = orthogonalize(&wide, 3, 4, 5);
        for i in 0..4 {
            for j in 0..3 {
                assert!((w[j * 4 + i] - small[i * 3 + j]).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn muon_trains_matrices_with_muon_and_vectors_with_adam() {
        let rule = Rule::Muon { momentum: 0.95, nesterov: true, steps: 5, decay: 0.0 };
        let mut slots = Vec::new();
        let mut p = vec![0.0; 6];
        step(rule, &mut slots, &mut p, &[1.0, 0.0, 0.0, 1.0, 0.5, 0.5], 2, 3, 0.1, 1);
        assert!(p.iter().all(|v| v.is_finite()) && p.iter().any(|v| *v != 0.0));
        let mut bias = vec![1.0];
        let mut slots = Vec::new();
        step(rule, &mut slots, &mut bias, &[3.0], 1, 1, 0.1, 1);
        // AdamW-like: the step is lr * 0.05 * sign(g), the bias moves down.
        assert!((bias[0] - (1.0 - 0.005)).abs() < 1e-6, "got {}", bias[0]);
    }
}
