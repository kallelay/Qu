//! The probabilities behind `ttest`, `ranksum`, `kstest` and the others in
//! `hypothesis.rs`.
//!
//! Every tail is computed as a tail, never as `1 - cdf`: a p-value of 1e-20
//! keeps its digits. Where the number of rows allows it, the distribution of a
//! rank statistic is counted, not approximated, and ties are counted as they
//! are in the data (the permutation distribution given the ties). SciPy and R
//! change to the normal approximation as soon as two values are equal.

use crate::distributions::{inc_beta, norm_cdf, norm_inv};
use crate::numeric::special::{ln_gamma, regularized_lower_incomplete_gamma};

/// Which results count as "more extreme".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tail {
    Both,
    Greater,
    Less,
}

// ------------------------------------------------------------ tails

/// `P(T > t)` of Student's t.
fn t_above(t: f64, nu: f64) -> f64 {
    if t.is_infinite() {
        return if t > 0.0 { 0.0 } else { 1.0 };
    }
    let half = 0.5 * inc_beta(nu / (nu + t * t), nu / 2.0, 0.5);
    if t > 0.0 {
        half
    } else {
        1.0 - half
    }
}

pub(crate) fn t_p(t: f64, nu: f64, tail: Tail) -> f64 {
    match tail {
        Tail::Both => (2.0 * t_above(t.abs(), nu)).min(1.0),
        Tail::Greater => t_above(t, nu),
        Tail::Less => t_above(-t, nu),
    }
}

pub(crate) fn z_p(z: f64, tail: Tail) -> f64 {
    match tail {
        Tail::Both => (2.0 * norm_cdf(-z.abs())).min(1.0),
        Tail::Greater => norm_cdf(-z),
        Tail::Less => norm_cdf(z),
    }
}

/// `P(F > f)`.
pub(crate) fn f_above(f: f64, d1: f64, d2: f64) -> f64 {
    if f <= 0.0 {
        1.0
    } else if f.is_infinite() {
        0.0
    } else {
        inc_beta(d2 / (d2 + d1 * f), d2 / 2.0, d1 / 2.0)
    }
}

/// `P(X > x)` of chi-square with `k` degrees of freedom.
pub(crate) fn chi2_above(x: f64, k: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x.is_infinite() {
        return 0.0;
    }
    let (a, x) = (k / 2.0, x / 2.0);
    if x < a + 1.0 {
        return 1.0 - regularized_lower_incomplete_gamma(a, x);
    }
    // Lentz's continued fraction of the upper incomplete gamma function.
    const TINY: f64 = 1e-300;
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / TINY;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..100_000 {
        let an = -(i as f64) * (i as f64 - a);
        b += 2.0;
        d = an * d + b;
        d = 1.0 / if d.abs() < TINY { TINY } else { d };
        c = b + an / c;
        if c.abs() < TINY {
            c = TINY;
        }
        let step = d * c;
        h *= step;
        if (step - 1.0).abs() < 1e-16 {
            break;
        }
    }
    (a * x.ln() - x - ln_gamma(a)).exp() * h
}

// ------------------------------------------------------------ ranks

/// Twice the rank of every value (ties share the mean rank, so twice the rank
/// is always whole), and the sizes of the groups of equal values.
pub(crate) fn ranks2(x: &[f64]) -> (Vec<usize>, Vec<usize>) {
    let mut order: Vec<usize> = (0..x.len()).collect();
    order.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
    let mut ranks = vec![0; x.len()];
    let mut ties = Vec::new();
    let mut i = 0;
    while i < order.len() {
        let mut j = i;
        while j + 1 < order.len() && x[order[j + 1]] == x[order[i]] {
            j += 1;
        }
        for &k in &order[i..=j] {
            ranks[k] = i + j + 2;
        }
        ties.push(j - i + 1);
        i = j + 1;
    }
    (ranks, ties)
}

/// `sum(t^3 - t)` over the groups of equal values.
pub(crate) fn tie_sum(ties: &[usize]) -> f64 {
    ties.iter().map(|&t| (t as f64).powi(3) - t as f64).sum()
}

/// The share of `counts` that is at least as extreme as `s`; `twice_mean` is
/// twice the expected sum.
fn share(counts: &[f64], s: usize, twice_mean: usize, tail: Tail) -> f64 {
    let total: f64 = counts.iter().sum();
    let far = (2 * s).abs_diff(twice_mean);
    let hit: f64 = counts
        .iter()
        .enumerate()
        .filter(|&(k, _)| match tail {
            Tail::Both => (2 * k).abs_diff(twice_mean) >= far,
            Tail::Greater => k >= s,
            Tail::Less => k <= s,
        })
        .map(|(_, c)| c)
        .sum();
    (hit / total).min(1.0)
}

/// Rows up to which the distribution of the rank sum is counted.
pub(crate) const RANKSUM_EXACT: usize = 100;
pub(crate) const SIGNRANK_EXACT: usize = 200;

/// The exact p-value of a rank sum: the first `m` of `ranks` are the first
/// sample. All ways to pick `m` of them are counted.
pub(crate) fn ranksum_exact(ranks: &[usize], m: usize, tail: Tail) -> f64 {
    let s: usize = ranks[..m].iter().sum();
    let all: usize = ranks.iter().sum();
    // Count the smaller sample; what is large there is small here.
    let (m, s, tail) = if 2 * m > ranks.len() {
        let turned = match tail {
            Tail::Both => Tail::Both,
            Tail::Greater => Tail::Less,
            Tail::Less => Tail::Greater,
        };
        (ranks.len() - m, all - s, turned)
    } else {
        (m, s, tail)
    };
    let mut sorted = ranks.to_vec();
    sorted.sort_unstable();
    let most: usize = sorted[sorted.len() - m..].iter().sum();
    let mut ways = vec![vec![0.0; most + 1]; m + 1];
    ways[0][0] = 1.0;
    for (seen, &r) in sorted.iter().enumerate() {
        for j in (1..=m.min(seen + 1)).rev() {
            let (few, many) = ways.split_at_mut(j);
            let (from, to) = (&few[j - 1], &mut many[0]);
            for k in r..=most {
                to[k] += from[k - r];
            }
        }
    }
    // The mean of a rank is (N + 1) / 2, and these are twice the ranks.
    share(&ways[m], s, 2 * m * (ranks.len() + 1), tail)
}

/// The exact p-value of a signed rank sum: every sign is as likely as the
/// other. `plus` is the sum of the ranks with a plus sign.
pub(crate) fn signrank_exact(ranks: &[usize], plus: usize, tail: Tail) -> f64 {
    let all: usize = ranks.iter().sum();
    let mut ways = vec![0.0; all + 1];
    ways[0] = 1.0;
    let mut top = 0;
    for &r in ranks {
        top += r;
        for k in (r..=top).rev() {
            ways[k] += ways[k - r];
        }
    }
    share(&ways, plus, all, tail)
}

// ------------------------------------------------------------ Kolmogorov-Smirnov

/// `P(D+ >= d)` for `n` values: Birnbaum and Tingey (1951). All terms are
/// positive.
fn one_sided(d: f64, n: usize) -> f64 {
    if d <= 0.0 {
        return 1.0;
    }
    if d >= 1.0 {
        return 0.0;
    }
    let nf = n as f64;
    let mut sum = 0.0;
    for j in 0..n {
        let jf = j as f64;
        let rest = 1.0 - d - jf / nf;
        if rest <= 0.0 {
            break;
        }
        let ln_choose = ln_gamma(nf + 1.0) - ln_gamma(jf + 1.0) - ln_gamma(nf - jf + 1.0);
        sum += (ln_choose + (jf - 1.0) * (d + jf / nf).ln() + (nf - jf) * rest.ln()).exp();
    }
    (d * sum).min(1.0)
}

/// `P(D < d)` for `n` values: Marsaglia, Tsang and Wang (2003).
fn below_matrix(d: f64, n: usize) -> f64 {
    let nf = n as f64;
    let k = (nf * d) as usize + 1;
    let m = 2 * k - 1;
    let h = k as f64 - nf * d;
    let mut a = vec![0.0; m * m];
    for i in 0..m {
        for j in 0..m {
            a[i * m + j] = if i + 1 >= j { 1.0 } else { 0.0 };
        }
    }
    for i in 0..m {
        a[i * m] -= h.powi(i as i32 + 1);
        a[(m - 1) * m + i] -= h.powi((m - i) as i32);
    }
    if 2.0 * h - 1.0 > 0.0 {
        a[(m - 1) * m] += (2.0 * h - 1.0).powi(m as i32);
    }
    for i in 0..m {
        for j in 0..m {
            if i + 1 > j {
                for g in 1..=(i + 1 - j) {
                    a[i * m + j] /= g as f64;
                }
            }
        }
    }
    // a^n with an exponent of its own, so that nothing overflows.
    let times = |x: &[f64], y: &[f64]| {
        let mut out = vec![0.0; m * m];
        for i in 0..m {
            for l in 0..m {
                let v = x[i * m + l];
                if v != 0.0 {
                    for j in 0..m {
                        out[i * m + j] += v * y[l * m + j];
                    }
                }
            }
        }
        out
    };
    let mid = (k - 1) * m + (k - 1);
    let mut scaled = |mut x: Vec<f64>, mut e: i64| {
        if x[mid] > 1e140 {
            x.iter_mut().for_each(|v| *v *= 1e-140);
            e += 140;
        }
        (x, e)
    };
    let (mut power, mut power_e) = (a, 0i64);
    let mut out: Option<(Vec<f64>, i64)> = None;
    let mut left = n;
    while left > 0 {
        if left & 1 == 1 {
            out = Some(match out {
                None => (power.clone(), power_e),
                Some((q, e)) => scaled(times(&q, &power), e + power_e),
            });
        }
        left >>= 1;
        if left > 0 {
            let (p, e) = scaled(times(&power, &power), 2 * power_e);
            power = p;
            power_e = e;
        }
    }
    let (q, mut e) = out.unwrap_or((vec![1.0; m * m], 0));
    let mut s = q[mid];
    for i in 1..=n {
        s = s * i as f64 / nf;
        if s < 1e-140 {
            s *= 1e140;
            e -= 140;
        }
    }
    s * 10f64.powi(e as i32)
}

/// `P(D < d)` for many values: Pelz and Good (1976), the first three terms.
/// The error falls as `n^-1.5`.
fn below_series(d: f64, n: usize) -> f64 {
    use std::f64::consts::PI;
    let root = (n as f64).sqrt();
    let z = root * d;
    let (z2, z4) = (z * z, z.powi(4));
    let half = (PI / 2.0).sqrt();
    let (mut k0, mut k1, mut k2, mut k2b) = (0.0, 0.0, 0.0, 0.0);
    for k in 0..200 {
        let c = (k as f64 + 0.5).powi(2) * PI * PI;
        let w = (-c / (2.0 * z2)).exp();
        // the terms of k and -k-1 are the same
        k0 += w;
        k1 += 2.0 * (c - z2) * w;
        k2 += 2.0 * (6.0 * z2 * z4 + 2.0 * z4 + c * (2.0 * z4 - 5.0 * z2) + c * c * (1.0 - 2.0 * z2)) * w;
        let c = (k as f64).powi(2) * PI * PI;
        k2b += 2.0 * c * (-c / (2.0 * z2)).exp();
        if w < 1e-18 && k > 3 {
            break;
        }
    }
    let k0 = (2.0 * PI).sqrt() / z * k0;
    let k1 = half / (6.0 * z4) * k1;
    let k2 = half / (72.0 * z * z2 * z4) * k2 - half / (36.0 * z * z2) * k2b;
    k0 + k1 / root + k2 / (n as f64)
}

/// The p-value of the distance `d` between `n` values and a distribution.
pub(crate) fn ks_one(d: f64, n: usize, tail: Tail) -> f64 {
    if tail != Tail::Both {
        return one_sided(d, n);
    }
    let nf = n as f64;
    if d >= 1.0 {
        return 0.0;
    }
    if nf * d <= 0.5 {
        return 1.0;
    }
    if nf * d * d >= 4.0 {
        // Both sides at once: less than 1e-10 of this.
        return (2.0 * one_sided(d, n)).min(1.0);
    }
    let below = if n <= 3000 { below_matrix(d, n) } else { below_series(d, n) };
    (1.0 - below).clamp(0.0, 1.0)
}

/// The largest distance between the steps of two samples, and its p-value.
/// `Greater`: the steps of `x` lie above, so `x` tends to be smaller.
pub(crate) fn ks_two(x: &[f64], y: &[f64], tail: Tail) -> (f64, f64, bool) {
    let (m, n) = (x.len(), y.len());
    let mut all: Vec<(f64, bool)> = x.iter().map(|&v| (v, true)).chain(y.iter().map(|&v| (v, false))).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    // `last[k]`: after k + 1 values a step is complete (ties end there).
    let last: Vec<bool> = (0..all.len()).map(|k| k + 1 == all.len() || all[k + 1].0 != all[k].0).collect();
    // The distance in units of 1 / (m n), a whole number.
    let far = |i: usize, j: usize| -> i64 {
        let diff = (i * n) as i64 - (j * m) as i64;
        match tail {
            Tail::Both => diff.abs(),
            Tail::Greater => diff,
            Tail::Less => -diff,
        }
    };
    let (mut i, mut j, mut most) = (0, 0, 0i64);
    for (k, &(_, first)) in all.iter().enumerate() {
        if first {
            i += 1;
        } else {
            j += 1;
        }
        if last[k] {
            most = most.max(far(i, j));
        }
    }
    let (mf, nf) = (m as f64, n as f64);
    let d = most as f64 / (mf * nf);
    if most == 0 {
        return (0.0, 1.0, true);
    }
    if m.saturating_mul(n) <= 30_000_000 {
        // The share of the paths to (i, j) that have been as far away as
        // `most`; only sums of positive numbers.
        let mut row = vec![0.0f64; n + 1];
        for i in 0..=m {
            for j in 0..=n {
                let here = i + j;
                row[j] = if here > 0 && last[here - 1] && far(i, j) >= most {
                    1.0
                } else if here == 0 {
                    0.0
                } else {
                    let up = if i > 0 { row[j] * i as f64 } else { 0.0 };
                    let side = if j > 0 { row[j - 1] * j as f64 } else { 0.0 };
                    (up + side) / here as f64
                };
            }
        }
        return (d, row[n].min(1.0), true);
    }
    let en = mf * nf / (mf + nf);
    let p = if tail == Tail::Both {
        ks_one(d, en.round().max(1.0) as usize, Tail::Both)
    } else {
        // Hodges (1958)
        let (large, small) = (mf.max(nf), mf.min(nf));
        let z = en.sqrt() * d;
        (-2.0 * z * z - 2.0 * z * (large + 2.0 * small) / (large * small * (large + small)).sqrt() / 3.0).exp().min(1.0)
    };
    (d, p, false)
}

// ------------------------------------------------------------ Shapiro-Wilk

fn poly(c: &[f64], x: f64) -> f64 {
    c.iter().rev().fold(0.0, |s, &a| s * x + a)
}

/// `W` and its p-value: Royston (1995), algorithm AS R94, for 3 to 5000
/// values. `x` is sorted and not constant.
pub(crate) fn shapiro(x: &[f64]) -> (f64, f64) {
    let n = x.len();
    let nf = n as f64;
    let half = n / 2;
    let mut a = vec![0.0; half];
    if n == 3 {
        a[0] = std::f64::consts::FRAC_1_SQRT_2;
    } else {
        let m: Vec<f64> = (0..half).map(|i| norm_inv((i as f64 + 1.0 - 0.375) / (nf + 0.25))).collect();
        let sum = 2.0 * m.iter().map(|v| v * v).sum::<f64>();
        let root = sum.sqrt();
        let u = 1.0 / nf.sqrt();
        let a1 = poly(&[0.0, 0.221157, -0.147981, -2.07119, 4.434685, -2.706056], u) - m[0] / root;
        let (from, scale) = if n > 5 {
            let a2 = poly(&[0.0, 0.042981, -0.293762, -1.752461, 5.682633, -3.582633], u) - m[1] / root;
            a[1] = a2;
            (2, ((sum - 2.0 * m[0] * m[0] - 2.0 * m[1] * m[1]) / (1.0 - 2.0 * a1 * a1 - 2.0 * a2 * a2)).sqrt())
        } else {
            (1, ((sum - 2.0 * m[0] * m[0]) / (1.0 - 2.0 * a1 * a1)).sqrt())
        };
        a[0] = a1;
        for i in from..half {
            a[i] = -m[i] / scale;
        }
    }
    let mean = x.iter().sum::<f64>() / nf;
    let spread: f64 = x.iter().map(|v| (v - mean) * (v - mean)).sum();
    let line: f64 = (0..half).map(|i| a[i] * (x[n - 1 - i] - x[i])).sum();
    let w = (line * line / spread).min(1.0);
    if n == 3 {
        let p = 6.0 / std::f64::consts::PI * (w.sqrt().asin() - 0.75f64.sqrt().asin());
        return (w, p.clamp(0.0, 1.0));
    }
    if w >= 1.0 {
        return (w, 1.0);
    }
    let mut y = (1.0 - w).ln();
    let (m, s) = if n <= 11 {
        let g = poly(&[-2.273, 0.459], nf);
        if y >= g {
            return (w, 0.0);
        }
        y = -(g - y).ln();
        (poly(&[0.544, -0.39978, 0.025054, -6.714e-4], nf), poly(&[1.3822, -0.77857, 0.062767, -0.0020322], nf).exp())
    } else {
        let l = nf.ln();
        (poly(&[-1.5861, -0.31082, -0.083751, 0.0038915], l), poly(&[-0.4803, -0.082676, 0.0030302], l).exp())
    };
    (w, norm_cdf(-(y - m) / s))
}

// ------------------------------------------------------------ studentized range

const GAUSS_X: [f64; 8] = [
    0.095_012_509_837_637_44,
    0.281_603_550_779_258_9,
    0.458_016_777_657_227_4,
    0.617_876_244_402_643_7,
    0.755_404_408_355_003,
    0.865_631_202_387_831_7,
    0.944_575_023_073_232_6,
    0.989_400_934_991_649_9,
];
const GAUSS_W: [f64; 8] = [
    0.189_450_610_455_068_5,
    0.182_603_415_044_923_6,
    0.169_156_519_395_002_54,
    0.149_595_988_816_576_74,
    0.124_628_971_255_533_87,
    0.095_158_511_682_492_78,
    0.062_253_523_938_647_89,
    0.027_152_459_411_754_1,
];

/// The integral of `f` from `lo` to `hi` in `parts` pieces, 16 points each.
fn gauss(lo: f64, hi: f64, parts: usize, mut f: impl FnMut(f64) -> f64) -> f64 {
    let h = (hi - lo) / parts as f64 / 2.0;
    let mut sum = 0.0;
    for p in 0..parts {
        let mid = lo + (2 * p + 1) as f64 * h;
        for (x, w) in GAUSS_X.iter().zip(&GAUSS_W) {
            sum += w * (f(mid - h * x) + f(mid + h * x));
        }
    }
    sum * h
}

/// `P(range of k standard normal values > w)`.
fn range_above(w: f64, k: f64) -> f64 {
    if w <= 0.0 {
        return 1.0;
    }
    // The largest value is at z. The chance that another one is not within
    // w below it is taken as a sum of tails, so that small ones stay exact.
    // For a wide range the two ends share the way: z is near w/2.
    let density = |z: f64| (-0.5 * z * z).exp() / (2.0 * std::f64::consts::PI).sqrt();
    let inside = gauss(0.5 * w - 9.0, 0.5 * w + 9.0, 14, |z| {
        let below = norm_cdf(z);
        let gone = norm_cdf(z - w);
        // below^(k-1) - (below - gone)^(k-1)
        let all = below.powf(k - 1.0);
        let left = if gone < below { ((k - 1.0) * (-gone / below).ln_1p()).exp_m1() } else { -1.0 };
        -density(z) * all * left
    });
    (k * inside).clamp(0.0, 1.0)
}

/// `P(Q > q)` of the studentized range for `k` groups and `nu` degrees of
/// freedom (Tukey).
pub(crate) fn tukey_above(q: f64, k: f64, nu: f64) -> f64 {
    if q <= 0.0 {
        return 1.0;
    }
    if q.is_infinite() {
        return 0.0;
    }
    if nu > 1e12 {
        return range_above(q, k);
    }
    // The spread s is taken as e^u. For a large q most of the chance comes
    // from samples with a small s, so the integral runs around the top of the
    // whole product, not around s = 1.
    let x = nu / 2.0;
    let front = std::f64::consts::LN_2
        + if x > 100.0 {
            0.5 * (x / (2.0 * std::f64::consts::PI)).ln() - 1.0 / (12.0 * x) + 1.0 / (360.0 * x * x * x)
        } else {
            x * x.ln() - x - ln_gamma(x)
        };
    // u - (e^(2u) - 1) / 2
    let bent = |u: f64| if u.abs() < 1e-3 { -u * u * (1.0 + u * (2.0 / 3.0 + u * (1.0 / 3.0 + u * 2.0 / 15.0))) } else { u - 0.5 * (2.0 * u).exp_m1() };
    let g = |u: f64| front + nu * bent(u) + range_above(q * u.exp(), k).ln();
    let width = 1.0 / (2.0 * nu).sqrt();
    let near = 0.5 * (nu / (nu + 0.5 * q * q)).ln();
    let reach = 4.0 * width + 8.0 * width * width;
    let (mut lo, mut hi) = (near - reach, near + reach);
    if g(near) == f64::NEG_INFINITY {
        return 0.0;
    }
    const GOLD: f64 = 0.618_033_988_749_894_9;
    let (mut a, mut b) = (hi - GOLD * (hi - lo), lo + GOLD * (hi - lo));
    let (mut ga, mut gb) = (g(a), g(b));
    for _ in 0..14 {
        if ga > gb {
            (hi, b, gb) = (b, a, ga);
            a = hi - GOLD * (hi - lo);
            ga = g(a);
        } else {
            (lo, a, ga) = (a, b, gb);
            b = lo + GOLD * (hi - lo);
            gb = g(b);
        }
    }
    let (top, most) = if ga > gb { (a, ga) } else { (b, gb) };
    // Where the product has fallen to e^-37 of its top.
    let edge = |side: f64| {
        let mut far = 6.0 * width;
        while g(top + side * far) > most - 37.0 {
            far *= 1.5;
        }
        top + side * far
    };
    let (lo, hi) = (edge(-1.0), edge(1.0));
    gauss(lo, hi, 12, |u| g(u).exp()).min(1.0)
}

/// The `q` that is exceeded with the probability `p`.
pub(crate) fn tukey_limit(p: f64, k: f64, nu: f64) -> f64 {
    // On logarithmic scales the curve is nearly straight.
    let miss = |x: f64| tukey_above(x.exp(), k, nu).ln() - p.ln();
    let (mut lo, mut hi) = (0.0f64, 8f64.ln());
    let (mut at_lo, mut at_hi) = (miss(lo), miss(hi));
    while at_lo < 0.0 {
        (hi, at_hi) = (lo, at_lo);
        lo -= 1.0;
        at_lo = miss(lo);
    }
    while at_hi > 0.0 {
        (lo, at_lo) = (hi, at_hi);
        hi += 1.0;
        if hi > 700.0 {
            return f64::INFINITY;
        }
        at_hi = miss(hi);
    }
    let mut last = 0;
    for _ in 0..200 {
        let straight = lo + (hi - lo) * at_lo / (at_lo - at_hi);
        let mid = if straight > lo && straight < hi { straight } else { 0.5 * (lo + hi) };
        let at = miss(mid);
        if at.abs() < 1e-12 || hi - lo < 1e-13 {
            return mid.exp();
        }
        // An end that stays twice gets less weight (Illinois).
        if at > 0.0 {
            (lo, at_lo) = (mid, at);
            if last == 1 {
                at_hi *= 0.5;
            }
            last = 1;
        } else {
            (hi, at_hi) = (mid, at);
            if last == -1 {
                at_lo *= 0.5;
            }
            last = -1;
        }
    }
    (0.5 * (lo + hi)).exp()
}

// ------------------------------------------------------------ correlation of ranks

/// Kendall: concordant minus discordant pairs, tau-b, and the p-value.
pub(crate) fn kendall(x: &[f64], y: &[f64], tail: Tail) -> (f64, f64, bool) {
    let n = x.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| x[a].total_cmp(&x[b]).then(y[a].total_cmp(&y[b])));
    let (_, tx) = ranks2(x);
    let (_, ty) = ranks2(y);
    let mut both = 0.0;
    let mut i = 0;
    while i < n {
        let mut j = i;
        while j + 1 < n && x[order[j + 1]] == x[order[i]] && y[order[j + 1]] == y[order[i]] {
            j += 1;
        }
        let t = (j - i + 1) as f64;
        both += t * (t - 1.0) / 2.0;
        i = j + 1;
    }
    let mut ys: Vec<f64> = order.iter().map(|&i| y[i]).collect();
    let against = inversions(&mut ys);
    let nf = n as f64;
    let pairs = nf * (nf - 1.0) / 2.0;
    let sum = |t: &[usize], g: &dyn Fn(f64) -> f64| t.iter().map(|&t| g(t as f64)).sum::<f64>();
    let pair = |t: f64| t * (t - 1.0) / 2.0;
    let (px, py) = (sum(&tx, &pair), sum(&ty, &pair));
    let s = pairs - px - py + both - 2.0 * against;
    let tau = s / ((pairs - px).sqrt() * (pairs - py).sqrt());
    if px == 0.0 && py == 0.0 && n <= 170 {
        // The share of the orders with as many pairs the wrong way round.
        let most = n * (n - 1) / 2;
        let mut ways = vec![0.0; most + 1];
        ways[0] = 1.0;
        let mut top = 0;
        for i in 2..=n {
            // Each new value may stand at i places: a moving sum.
            let old = ways[..=top].to_vec();
            top += i - 1;
            let mut run = 0.0;
            for (k, w) in ways.iter_mut().enumerate().take(top + 1) {
                run += old.get(k).copied().unwrap_or(0.0);
                if k >= i {
                    run -= old.get(k - i).copied().unwrap_or(0.0);
                }
                *w = (run / i as f64).max(0.0);
            }
        }
        let turned = match tail {
            Tail::Both => Tail::Both,
            Tail::Greater => Tail::Less,
            Tail::Less => Tail::Greater,
        };
        // The counts are symmetric: sum the half that keeps small numbers.
        let at = against as usize;
        let sum_to = |k: usize| ways[..=k].iter().sum::<f64>();
        let p = match turned {
            Tail::Less => sum_to(at),
            Tail::Greater => sum_to(most - at),
            Tail::Both => 2.0 * sum_to(at.min(most - at)),
        };
        return (tau, p.min(1.0), true);
    }
    let m = nf * (nf - 1.0);
    let three = |t: f64| t * (t - 1.0) * (t - 2.0);
    let five = |t: f64| t * (t - 1.0) * (2.0 * t + 5.0);
    let var = (m * (2.0 * nf + 5.0) - sum(&tx, &five) - sum(&ty, &five)) / 18.0
        + 2.0 * px * py / m
        + if n > 2 { sum(&tx, &three) * sum(&ty, &three) / (9.0 * m * (nf - 2.0)) } else { 0.0 };
    (tau, z_p(s / var.sqrt(), tail), false)
}

/// How many pairs stand the wrong way round; sorts `v`.
fn inversions(v: &mut [f64]) -> f64 {
    let n = v.len();
    if n < 2 {
        return 0.0;
    }
    let mid = n / 2;
    let mut count = inversions(&mut v[..mid]) + inversions(&mut v[mid..]);
    let (a, b) = (v[..mid].to_vec(), v[mid..].to_vec());
    let (mut i, mut j) = (0, 0);
    for slot in v.iter_mut() {
        if j >= b.len() || (i < a.len() && a[i] <= b[j]) {
            *slot = a[i];
            i += 1;
        } else {
            *slot = b[j];
            j += 1;
            count += (a.len() - i) as f64;
        }
    }
    count
}

/// Values up to which every order is tried for Spearman's correlation.
pub(crate) const SPEARMAN_EXACT: usize = 9;

/// The exact p-value of Spearman's correlation: the share of all orders of `b`
/// with a sum of products as far from its mean.
pub(crate) fn spearman_exact(a: &[usize], b: &[usize], tail: Tail) -> f64 {
    let n = a.len();
    let products = |b: &[usize]| a.iter().zip(b).map(|(x, y)| (x * y) as i64).sum::<i64>();
    // n * sum(ab) - sum(a) * sum(b): the covariance as a whole number.
    let shift = (a.iter().sum::<usize>() * b.iter().sum::<usize>()) as i64;
    let far = |b: &[usize]| n as i64 * products(b) - shift;
    let seen = far(b);
    let hit = |v: i64| match tail {
        Tail::Both => v.abs() >= seen.abs(),
        Tail::Greater => v >= seen,
        Tail::Less => v <= seen,
    };
    let mut order = b.to_vec();
    let mut c = vec![0; n];
    let (mut hits, mut all) = (u64::from(hit(far(&order))), 1u64);
    let mut i = 0;
    // Heap's way through all orders.
    while i < n {
        if c[i] < i {
            order.swap(if i % 2 == 0 { 0 } else { c[i] }, i);
            hits += u64::from(hit(far(&order)));
            all += 1;
            c[i] += 1;
            i = 0;
        } else {
            c[i] = 0;
            i += 1;
        }
    }
    hits as f64 / all as f64
}

// ------------------------------------------------------------ counts

/// Fisher's exact test of the table `[a, b; c, d]`.
pub(crate) fn fisher(a: f64, b: f64, c: f64, d: f64, tail: Tail) -> f64 {
    let (row, col, n) = (a + b, a + c, a + b + c + d);
    let ln_choose = |n: f64, k: f64| ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0);
    let chance = |k: f64| (ln_choose(row, k) + ln_choose(n - row, col - k) - ln_choose(n, col)).exp();
    let (lo, hi) = ((row + col - n).max(0.0), row.min(col));
    let seen = chance(a) * (1.0 + 1e-7);
    let mut p = 0.0;
    let mut k = lo;
    while k <= hi {
        let q = chance(k);
        let hit = match tail {
            Tail::Both => q <= seen,
            Tail::Greater => k >= a,
            Tail::Less => k <= a,
        };
        if hit {
            p += q;
        }
        k += 1.0;
    }
    p.min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs(), "{a} is not {b}");
    }

    /// Small enough to count by hand.
    #[test]
    fn counted_by_hand() {
        // 1, 2 against 3, 4: one of the six ways is as low, one as high.
        near(ranksum_exact(&[2, 4, 6, 8], 2, Tail::Less), 1.0 / 6.0, 1e-15);
        near(ranksum_exact(&[2, 4, 6, 8], 2, Tail::Both), 2.0 / 6.0, 1e-15);
        near(ranksum_exact(&[2, 4, 6, 8], 2, Tail::Greater), 1.0, 1e-15);
        // Three plus signs: one of eight.
        near(signrank_exact(&[2, 4, 6], 12, Tail::Greater), 1.0 / 8.0, 1e-15);
        near(signrank_exact(&[2, 4, 6], 12, Tail::Both), 2.0 / 8.0, 1e-15);
        // The lady tasting tea.
        near(fisher(3.0, 1.0, 1.0, 3.0, Tail::Greater), 17.0 / 70.0, 1e-12);
        // Steps of two samples that do not overlap: 2 of C(6, 3) = 20 paths.
        let (d, p, exact) = ks_two(&[1.0, 2.0, 3.0], &[4.0, 5.0, 6.0], Tail::Both);
        assert!(d == 1.0 && exact);
        near(p, 0.1, 1e-14);
        near(spearman_exact(&[2, 4, 6], &[2, 4, 6], Tail::Both), 2.0 / 6.0, 1e-15);
        near(kendall(&[1.0, 2.0, 3.0], &[1.0, 2.0, 3.0], Tail::Both).1, 2.0 / 6.0, 1e-14);
    }

    /// Which half is counted must not matter.
    #[test]
    fn the_larger_sample_first_or_second() {
        let ranks = [2, 5, 5, 8, 10, 13, 13, 16];
        let turned: Vec<usize> = ranks[3..].iter().chain(&ranks[..3]).copied().collect();
        near(ranksum_exact(&ranks, 3, Tail::Less), ranksum_exact(&turned, 5, Tail::Greater), 1e-14);
        near(ranksum_exact(&ranks, 3, Tail::Both), ranksum_exact(&turned, 5, Tail::Both), 1e-14);
    }

    /// Tails far out keep their digits.
    #[test]
    fn small_tails_do_not_become_zero() {
        // erfc(x / sqrt(2)) is the chi-square tail for one degree of freedom.
        near(chi2_above(400.0, 1.0), 2.0 * norm_cdf(-20.0), 1e-11);
        near(chi2_above(600.0, 2.0), (-300.0f64).exp(), 1e-11);
        // One group pair: the range of two values is a t test.
        for (t, nu) in [(1.0, 5.0), (3.0, 12.0), (6.0, 40.0)] {
            near(tukey_above(t * std::f64::consts::SQRT_2, 2.0, nu), t_p(t, nu, Tail::Both), 1e-8);
        }
        for (t, nu) in [(0.05, 1.0), (40.0, 98.0), (300.0, 40.0), (12.0, 6000.0), (900.0, 3.0)] {
            near(tukey_above(t * std::f64::consts::SQRT_2, 2.0, nu), t_p(t, nu, Tail::Both), 1e-8);
        }
        near(f_above(9.0, 1.0, 12.0), t_p(3.0, 12.0, Tail::Both), 1e-13);
    }

    /// The three ways to the Kolmogorov distribution meet.
    #[test]
    fn kolmogorov_from_all_sides() {
        for z in [0.6, 1.0, 1.5, 1.9] {
            let n = 3000;
            let d = z / (n as f64).sqrt();
            assert!((below_matrix(d, n) - below_series(d, n)).abs() < 2e-6, "{z}");
        }
        let (n, d) = (100, 0.2);
        near(1.0 - below_matrix(d, n), 2.0 * one_sided(d, n), 1e-6);
    }
}
