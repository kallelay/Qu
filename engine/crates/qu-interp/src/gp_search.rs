//! The parameters of `gaussian_process` that the script does not give: the
//! length over which the answer changes, one per column, its height, and the
//! noise. They are the ones that make the data most likely (Rasmussen,
//! Williams, "Gaussian Processes for Machine Learning", MIT Press 2006,
//! section 5.4, equations 5.8 and 5.9).
//!
//! Until v0.4.52 the length was the median distance of the rows, the height 1
//! and the noise 1e-8, whatever the data: a column in large units decided
//! alone, measured noise was followed point by point, and the variance was
//! that of a quantity of size 1.
use super::svm::{level, mean_and_spread, Scale};
use super::{Matrix, Rng};
use rayon::prelude::*;
use std::cell::RefCell;

/// Rows used for the search. Each trial costs their number to the third
/// power; the final fit uses all rows (the same book, section 8.3.3).
const ROWS: usize = 300;

pub(super) struct Found {
    /// In the units of the columns.
    pub length: Vec<f64>,
    pub height: f64,
    pub noise: f64,
}

/// What the script gave.
pub(super) struct Given {
    pub length: Option<Vec<f64>>,
    pub height: Option<f64>,
    pub noise: Option<f64>,
}

struct Problem {
    n: usize,
    y: Vec<f64>,
    /// For each column the squared differences of all pairs, (i, j) with j <= i.
    apart: Vec<Vec<f64>>,
    /// The logarithm of the shortest length worth trying for each column. Far
    /// below the smallest distance of two rows no row says anything about
    /// another, whatever the length.
    shortest: Vec<f64>,
    smooth: bool,
}

/// L with K = L L', row by row, or nothing when K is not positive definite.
fn factor(k: &mut [f64], n: usize) -> bool {
    for i in 0..n {
        let (above, rest) = k.split_at_mut(i * n);
        let row = &mut rest[..n];
        for j in 0..=i {
            let mut v = row[j];
            if j < i {
                let other = &above[j * n..j * n + j + 1];
                v -= row[..j].iter().zip(other).map(|(a, b)| a * b).sum::<f64>();
                row[j] = v / other[j];
            } else {
                v -= row[..j].iter().map(|a| a * a).sum::<f64>();
                if !(v > 0.0) {
                    return false;
                }
                row[j] = v.sqrt();
            }
        }
    }
    true
}

impl Problem {
    /// The log likelihood and its slope, for the logarithms of the lengths,
    /// of the variance of the answer, and of the variance of the noise.
    fn likelihood(&self, p: &[f64]) -> Option<(f64, Vec<f64>)> {
        let (n, d) = (self.n, self.apart.len());
        let bound = |v: f64| v.clamp(-23.0, 23.0);
        let (height, noise) = (bound(p[d]).exp(), bound(p[d + 1]).exp());
        let weight: Vec<f64> = p[..d].iter().zip(&self.shortest).map(|(l, least)| (-2.0 * bound(l.max(*least))).exp()).collect();
        let pairs = n * (n + 1) / 2;
        let at = |i: usize| i * (i + 1) / 2;
        let mut far = vec![0.0; pairs];
        for (apart, w) in self.apart.iter().zip(&weight) {
            far.iter_mut().zip(apart).for_each(|(f, a)| *f += w * a);
        }
        // The kernel, and what its derivative by a length has in common.
        let root = 3f64.sqrt();
        let (kernel, common): (Vec<f64>, Vec<f64>) = far
            .iter()
            .map(|&f| {
                if self.smooth {
                    let k = height * (-0.5 * f).exp();
                    (k, k)
                } else {
                    let r = root * f.sqrt();
                    let k = height * (-r).exp();
                    (k * (1.0 + r), 3.0 * k)
                }
            })
            .unzip();
        let mut l = vec![0.0; n * n];
        for i in 0..n {
            l[i * n..i * n + i + 1].copy_from_slice(&kernel[at(i)..at(i) + i + 1]);
            l[i * n + i] += noise;
        }
        if !factor(&mut l, n) {
            return None;
        }
        // The inverse of L, then a = K^-1 y and K^-1 itself.
        let columns: Vec<Vec<f64>> = (0..n)
            .into_par_iter()
            .with_min_len(16)
            .map(|c| {
                let mut v = vec![0.0; n];
                v[c] = 1.0 / l[c * n + c];
                for i in c + 1..n {
                    let sum: f64 = l[i * n + c..i * n + i].iter().zip(&v[c..i]).map(|(a, b)| a * b).sum();
                    v[i] = -sum / l[i * n + i];
                }
                v
            })
            .collect();
        let z: Vec<f64> = (0..n).map(|i| (0..=i).map(|c| columns[c][i] * self.y[c]).sum()).collect();
        let a: Vec<f64> = (0..n).map(|c| (c..n).map(|i| columns[c][i] * z[i]).sum()).collect();
        let value = -0.5 * z.iter().map(|v| v * v).sum::<f64>()
            - (0..n).map(|i| l[i * n + i].ln()).sum::<f64>()
            - 0.5 * n as f64 * std::f64::consts::TAU.ln();
        // a a' - K^-1 for the pairs; those off the diagonal count twice.
        let pull: Vec<f64> = (0..n)
            .into_par_iter()
            .with_min_len(16)
            .flat_map_iter(|i| {
                let (a, columns) = (&a, &columns);
                (0..=i).map(move |j| {
                    let inverse: f64 = columns[i][i..].iter().zip(&columns[j][i..]).map(|(p, q)| p * q).sum();
                    (a[i] * a[j] - inverse) * if i == j { 0.5 } else { 1.0 }
                })
            })
            .collect();
        let mut slope: Vec<f64> = self
            .apart
            .iter()
            .zip(&weight)
            .map(|(apart, w)| w * pull.iter().zip(&common).zip(apart).map(|((p, c), a)| p * c * a).sum::<f64>())
            .collect();
        slope.push(pull.iter().zip(&kernel).map(|(p, k)| p * k).sum());
        slope.push(noise * (0..n).map(|i| pull[at(i) + i]).sum::<f64>());
        // Beyond a bound the value does not change any more.
        for (t, s) in slope.iter_mut().enumerate() {
            if p[t].abs() > 23.0 || (t < d && p[t] < self.shortest[t]) {
                *s = 0.0;
            }
        }
        Some((value, slope))
    }
}

/// Whether the answers differ at all. Equal ones, or a single one, say nothing
/// about how far the curve swings, nor over which distance.
pub(super) fn varies(y: &[f64]) -> bool {
    level(y).1.is_some()
}

pub(super) fn search(x: &Matrix, y: &[f64], smooth: bool, given: &Given, seed: u64) -> Found {
    let d = x.cols();
    let scale = Scale::of(x, true);
    let (mean, spread) = mean_and_spread(y);
    let mut order: Vec<usize> = (0..x.rows()).collect();
    if order.len() > ROWS {
        let mut rng = Rng::new(seed);
        for i in 0..ROWS {
            let j = i + (rng.next_u64() as usize) % (order.len() - i);
            order.swap(i, j);
        }
        order.truncate(ROWS);
        order.sort_unstable();
    }
    let rows = scale.rows(x);
    let column = |c: usize| -> Vec<f64> {
        let v: Vec<f64> = order.iter().map(|r| rows[r * d + c]).collect();
        (0..v.len()).flat_map(|i| (0..=i).map(move |j| (i, j))).map(|(i, j)| (v[i] - v[j]) * (v[i] - v[j])).collect()
    };
    let apart: Vec<Vec<f64>> = (0..d).map(column).collect();
    let nearest = |a: &Vec<f64>| a.iter().copied().filter(|v| *v > 0.0).fold(f64::INFINITY, f64::min).sqrt();
    let problem = Problem {
        n: order.len(),
        y: order.iter().map(|&r| (y[r] - mean) / spread).collect(),
        shortest: apart.iter().map(|a| (0.3 * nearest(a)).max(1e-10).min(1.0).ln()).collect(),
        apart,
        smooth,
    };
    // What was given stays; the search moves the others only.
    let mut fixed: Vec<Option<f64>> = match &given.length {
        // A column that says nothing is 0 throughout, whatever its length.
        Some(l) => l.iter().zip(&scale.spread).map(|(l, s)| Some(if s.is_finite() { (l / s).ln().min(23.0) } else { 0.0 })).collect(),
        None => vec![None; d],
    };
    fixed.push(given.height.map(|h| 2.0 * (h / spread).ln()));
    fixed.push(given.noise.map(|v| (v / (spread * spread)).max(1e-12).ln()));
    let free: Vec<usize> = (0..d + 2).filter(|&t| fixed[t].is_none()).collect();
    let fill = |q: &[f64]| -> Vec<f64> {
        let mut all: Vec<f64> = fixed.iter().map(|f| f.unwrap_or(0.0)).collect();
        free.iter().zip(q).for_each(|(&t, v)| all[t] = *v);
        all
    };
    let wide = (d as f64).sqrt();
    let mut best: Option<(f64, Vec<f64>)> = None;
    // The slope is asked for where the value was taken last.
    let last: RefCell<(Vec<f64>, Option<(f64, Vec<f64>)>)> = RefCell::new((Vec::new(), None));
    let at = |q: &[f64]| -> Option<(f64, Vec<f64>)> {
        if last.borrow().0 != q {
            let new = problem.likelihood(&fill(q));
            *last.borrow_mut() = (q.to_vec(), new);
        }
        last.borrow().1.clone()
    };
    let climb = |start: &[f64], steps: usize| -> Option<(f64, Vec<f64>)> {
        let cost = |q: &[f64]| at(q).map_or(1e300, |(v, _)| -v);
        let mut slope = |q: &[f64]| at(q).map_or_else(|| vec![0.0; free.len()], |(_, s)| free.iter().map(|&t| -s[t]).collect());
        let r = qu_core::optimize::lbfgs(cost, start, steps, 1e-3, Some(&mut slope)).ok()?;
        (r.value < 1e300).then_some((r.value, r.params))
    };
    // The likelihood has several tops: a curve with ten periods is a smooth one
    // with a short length, or noise. A look at lengths from the whole range
    // down to a thousandth of it, with five levels of noise each, tells where
    // to climb. The height of a start says little about the top above it, so a
    // short climb begins at the best look of every length and of every noise,
    // and the five that got highest go on to the end.
    const LENGTHS: [f64; 7] = [1.0, 0.3, 0.1, 0.03, 0.01, 0.003, 0.001];
    const NOISES: [f64; 5] = [1.0, 0.3, 0.1, 0.01, 1e-4];
    let looks: Vec<(usize, usize, f64, Vec<f64>)> = (0..LENGTHS.len())
        .flat_map(|i| (0..NOISES.len()).map(move |j| (i, j)))
        .filter_map(|(i, j)| {
            let start: Vec<f64> = free
                .iter()
                .map(|&t| if t < d { (LENGTHS[i] * wide).ln().max(problem.shortest[t]) } else if t == d { 0.0 } else { NOISES[j].ln() })
                .collect();
            problem.likelihood(&fill(&start)).map(|(v, _)| (i, j, v, start))
        })
        .collect();
    let top = |here: &dyn Fn(&(usize, usize, f64, Vec<f64>)) -> bool| {
        looks.iter().filter(|l| here(l)).max_by(|a, b| a.2.total_cmp(&b.2)).map(|l| l.3.clone())
    };
    let mut starts: Vec<Vec<f64>> = (0..LENGTHS.len()).filter_map(|i| top(&|l| l.0 == i)).collect();
    starts.extend((0..NOISES.len()).filter_map(|j| top(&|l| l.1 == j)));
    // One column may decide alone: its length short, the others long. With few
    // rows that top is narrow, and no start with equal lengths leads to it.
    let speaks: Vec<usize> = free.iter().copied().filter(|&t| t < d && scale.spread[t].is_finite()).collect();
    if speaks.len() > 1 {
        // With many columns one look at each has to do.
        let (lengths, noises): (&[f64], &[f64]) = if speaks.len() <= 20 { (&[0.3, 0.1], &[0.1, 1e-4]) } else { (&[0.3], &[0.1]) };
        let look = |c: usize| {
            let looks = lengths.iter().flat_map(|l| noises.iter().map(move |n| (*l, *n)));
            let starts = looks.map(|(l, n)| -> Vec<f64> {
                let start = |&t: &usize| if t == c { l.ln().max(problem.shortest[t]) } else if t < d { (3.0 * wide).ln() } else if t == d { 0.0 } else { f64::ln(n) };
                free.iter().map(start).collect()
            });
            starts.filter_map(|s| problem.likelihood(&fill(&s)).map(|(v, _)| (v, s))).max_by(|a, b| a.0.total_cmp(&b.0))
        };
        let mut alone: Vec<(f64, Vec<f64>)> = speaks.iter().filter_map(|&c| look(c)).collect();
        alone.sort_by(|a, b| b.0.total_cmp(&a.0));
        starts.extend(alone.into_iter().take(4).map(|(_, s)| s));
    }
    starts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    starts.dedup();
    let mut climbs: Vec<(f64, Vec<f64>)> = starts.iter().filter_map(|s| climb(s, 8)).collect();
    climbs.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Two climbs on the same hill are one.
    climbs.dedup_by(|a, b| a.1.iter().zip(&b.1).all(|(p, q)| (p - q).abs() < 0.05));
    for (_, start) in climbs.iter().take(5) {
        if let Some(r) = climb(start, 60).filter(|r| best.as_ref().map_or(true, |(v, _)| r.0 < *v)) {
            best = Some(r);
        }
    }
    // No climb at all: the best look, not a value that has seen no data.
    let look = || looks.iter().max_by(|a, b| a.2.total_cmp(&b.2)).map(|l| l.3.clone());
    let plain = || free.iter().map(|&t| if t < d { wide.ln() } else if t == d { 0.0 } else { 0.1f64.ln() }).collect();
    let p = fill(&best.map(|(_, p)| p).or_else(look).unwrap_or_else(plain));
    Found {
        length: (0..d)
            .map(|j| given.length.as_ref().map_or_else(|| p[j].max(problem.shortest[j]).clamp(-23.0, 23.0).exp() * scale.spread[j], |l| l[j]))
            .collect(),
        height: given.height.unwrap_or_else(|| (0.5 * p[d].clamp(-23.0, 23.0)).exp() * spread),
        noise: given.noise.unwrap_or_else(|| p[d + 1].clamp(-23.0, 23.0).exp() * spread * spread),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slope against differences of the value itself.
    #[test]
    fn the_slope_is_the_slope() {
        let mut rng = Rng::new(3);
        let rows: Vec<Vec<f64>> = (0..25).map(|_| (0..2).map(|_| rng.normal_with(0.0, 1.0)).collect()).collect();
        let pairs = |c: usize| (0..25).flat_map(|i| (0..=i).map(move |j| (i, j))).map(|(i, j)| (rows[i][c] - rows[j][c] as f64).powi(2)).collect::<Vec<f64>>();
        for smooth in [true, false] {
            let p = Problem { n: 25, y: rows.iter().map(|r| r[0].sin() + 0.3 * r[1]).collect(), apart: vec![pairs(0), pairs(1)], shortest: vec![-9.0; 2], smooth };
            let at = [0.2, 0.7, -0.3, -2.0];
            let (_, slope) = p.likelihood(&at).unwrap();
            for t in 0..4 {
                let moved = |h: f64| {
                    let mut q = at;
                    q[t] += h;
                    p.likelihood(&q).unwrap().0
                };
                let want = (moved(1e-5) - moved(-1e-5)) / 2e-5;
                assert!((slope[t] - want).abs() < 1e-5 * want.abs().max(1.0), "{smooth} {t}: {} {want}", slope[t]);
            }
        }
    }

    /// Data with a known noise and a column that means nothing.
    #[test]
    fn noise_and_useless_columns_are_recognised() {
        let mut rng = Rng::new(5);
        let rows: Vec<Vec<f64>> = (0..200).map(|_| vec![rng.uniform() * 6000.0, rng.uniform()]).collect();
        let y: Vec<f64> = rows.iter().map(|r| 50.0 * (r[0] / 1000.0).sin() + rng.normal_with(0.0, 5.0)).collect();
        let f = search(&Matrix::from_rows(&rows).unwrap(), &y, true, &Given { length: None, height: None, noise: None }, 0);
        assert!((f.noise.sqrt() / 5.0 - 1.0).abs() < 0.2, "{}", f.noise.sqrt());
        assert!(f.length[0] > 500.0 && f.length[0] < 5000.0 && f.length[1] > 2.0, "{:?}", f.length);
    }
}
