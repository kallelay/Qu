//! Clustering around k centres: `kmeans`, `kmeans_centers`, `kmeans_model`,
//! `kmedians_model`, `kmedoids_model`, and the start of `gmm_model`.
//!
//! All of these improve a first guess step by step and stop at the nearest
//! local optimum, so the guess decides the result. Until v0.4.51 it was `k`
//! random rows, tried once: on three groups that nobody could confuse, 9 of
//! 10 data sets came out wrong. Now the guess is k-means++ (Arthur and
//! Vassilvitskii, "k-means++: the advantages of careful seeding", SODA 2007;
//! with their section 5 for sums of plain distances), and of `n_init`
//! attempts the one with the smallest cost is kept.
use super::{e, Matrix, Rng, R};
use rayon::prelude::*;

pub(super) enum Init {
    PlusPlus,
    Random,
    /// The user's own centres, `(k, d)`.
    At(Matrix),
}

pub(super) struct Options {
    pub seed: u64,
    pub n_init: usize,
    pub max_iter: usize,
    pub init: Init,
}

impl Default for Options {
    fn default() -> Self {
        Options { seed: 0, n_init: 10, max_iter: 300, init: Init::PlusPlus }
    }
}

/// What a point pays for its centre, and what a centre is.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    /// Squared Euclidean distance to the mean.
    Means,
    /// L1 distance to the median of every column.
    Medians,
    /// Euclidean distance to one of the rows.
    Medoids,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Means => "kmeans",
            Kind::Medians => "kmedians",
            Kind::Medoids => "kmedoids",
        }
    }
    fn pays(self, a: &[f64], b: &[f64]) -> f64 {
        let squares = || a.iter().zip(b).map(|(u, v)| (u - v) * (u - v)).sum::<f64>();
        match self {
            Kind::Means => squares(),
            Kind::Medians => a.iter().zip(b).map(|(u, v)| (u - v).abs()).sum(),
            Kind::Medoids => squares().sqrt(),
        }
    }
}

pub(super) struct Clusters {
    /// The cluster of every row, `0..k`.
    pub labels: Vec<usize>,
    pub centers: Matrix,
    /// `kmedoids`: which row each centre is. Empty for the others.
    pub medoids: Vec<usize>,
    /// What all rows pay together (for `kmeans` the sum of squares).
    pub cost: f64,
}

struct Run {
    labels: Vec<usize>,
    centers: Vec<Vec<f64>>,
    medoids: Vec<usize>,
    cost: f64,
}

/// No distance reaches a row with a nan.
pub(super) fn all_finite(name: &str, x: &Matrix) -> R<()> {
    let bad = |r: &usize| (0..x.cols()).any(|c| !x.get(*r, c).unwrap_or(0.0).is_finite());
    match (0..x.rows()).find(bad) {
        Some(r) => e(format!("{name}: row {r} of X has a nan or inf, so it is at no distance from any other row -- remove such rows first")),
        None => Ok(()),
    }
}

/// Groups the rows of `x` around `k` centres.
pub(super) fn fit(kind: Kind, x: &Matrix, k: usize, how: &Options) -> R<Clusters> {
    let (n, d) = x.shape();
    let name = kind.name();
    if k == 0 || k > n {
        return e(format!("{name}: k={k} must be between 1 and the number of rows ({n})"));
    }
    let rows: Vec<Vec<f64>> = (0..n).map(|r| (0..d).map(|c| x.get(r, c).unwrap_or(0.0)).collect()).collect();
    if let Some(r) = rows.iter().position(|row| row.iter().any(|v| !v.is_finite())) {
        return e(format!("{name}: row {r} of X has a nan or inf, so it is at no distance from any centre -- remove such rows first"));
    }
    if how.n_init == 0 || how.max_iter == 0 {
        return e(format!("{name}: n_init and max_iter must be at least 1"));
    }
    if let Init::At(c) = &how.init {
        if c.shape() != (k, d) {
            let (a, b) = c.shape();
            return e(format!("{name}: init must hold one centre per row, {k} rows of {d} columns; it is {a} by {b}"));
        }
        if (0..k).any(|r| (0..d).any(|j| !c.get(r, j).unwrap_or(0.0).is_finite())) {
            return e(format!("{name}: init has a nan or inf"));
        }
    }
    // The same start gives the same result: one attempt is enough.
    let attempts = if matches!(how.init, Init::At(_)) || k == 1 { 1 } else { how.n_init };
    let mut seeds = Rng::new(how.seed);
    let seeds: Vec<u64> = (0..attempts).map(|_| seeds.next_u64()).collect();
    let runs: Vec<Run> = seeds
        .into_par_iter()
        .map(|seed| {
            let mut rng = Rng::new(seed);
            let start: Vec<Vec<f64>> = match &how.init {
                Init::At(c) => (0..k).map(|r| (0..d).map(|j| c.get(r, j).unwrap_or(0.0)).collect()).collect(),
                Init::Random => random_rows(n, k, &mut rng).into_iter().map(|i| rows[i].clone()).collect(),
                Init::PlusPlus => far_apart(kind, &rows, k, &mut rng).into_iter().map(|i| rows[i].clone()).collect(),
            };
            if kind == Kind::Medoids { swap(kind, &rows, start, how.max_iter) } else { alternate(kind, &rows, start, how.max_iter) }
        })
        .collect();
    // The first of equal ones, so the result does not depend on the number of cores.
    let mut best = runs.into_iter().reduce(|a, b| if b.cost < a.cost { b } else { a }).expect("at least one attempt");
    if !matches!(how.init, Init::At(_)) {
        by_first_row(&mut best, k);
    }
    let centers = Matrix::from_rows(&best.centers).map_err(|s| super::EvalError { msg: s.to_string() })?;
    Ok(Clusters { labels: best.labels, centers, medoids: best.medoids, cost: best.cost })
}

/// Cluster 0 is the one of the first row, and so on: the numbers do not
/// change with the seed when the groups do not.
fn by_first_row(run: &mut Run, k: usize) {
    let mut new = vec![usize::MAX; k];
    let mut next = 0;
    for &l in &run.labels {
        if new[l] == usize::MAX {
            new[l] = next;
            next += 1;
        }
    }
    for n in new.iter_mut().filter(|n| **n == usize::MAX) {
        *n = next;
        next += 1;
    }
    run.labels.iter_mut().for_each(|l| *l = new[*l]);
    let mut centers = vec![Vec::new(); k];
    for (old, c) in std::mem::take(&mut run.centers).into_iter().enumerate() {
        centers[new[old]] = c;
    }
    run.centers = centers;
    if !run.medoids.is_empty() {
        let mut medoids = vec![0; k];
        for (old, &m) in run.medoids.iter().enumerate() {
            medoids[new[old]] = m;
        }
        run.medoids = medoids;
    }
}

/// `k` different rows.
fn random_rows(n: usize, k: usize, rng: &mut Rng) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    for i in 0..k {
        let j = i + (rng.next_u64() as usize) % (n - i);
        order.swap(i, j);
    }
    order.truncate(k);
    order
}

/// k-means++: every next start is a row drawn with a chance in proportion to
/// what it pays so far. Of `2 + ln k` such draws the best is taken (the
/// "greedy" form that the authors tested and scikit-learn uses).
fn far_apart(kind: Kind, rows: &[Vec<f64>], k: usize, rng: &mut Rng) -> Vec<usize> {
    let n = rows.len();
    let mut chosen = vec![(rng.next_u64() as usize) % n];
    let mut pays: Vec<f64> = rows.iter().map(|r| kind.pays(r, &rows[chosen[0]])).collect();
    let draws = 2 + (k as f64).ln() as usize;
    while chosen.len() < k {
        let total: f64 = pays.iter().sum();
        if !(total > 0.0) {
            // Fewer different rows than centres: any rows not taken yet.
            chosen.extend((0..n).filter(|i| !chosen.contains(i)).take(k - chosen.len()).collect::<Vec<_>>());
            break;
        }
        let mut best: Option<(f64, usize, Vec<f64>)> = None;
        for _ in 0..draws {
            let mut left = rng.uniform() * total;
            // The last row with a share, should rounding leave something over.
            let mut pick = pays.iter().rposition(|&p| p > 0.0).unwrap_or(0);
            for (i, &p) in pays.iter().enumerate() {
                if p > 0.0 && left < p {
                    pick = i;
                    break;
                }
                left -= p;
            }
            let after: Vec<f64> = rows.iter().zip(&pays).map(|(r, &p)| p.min(kind.pays(r, &rows[pick]))).collect();
            let sum: f64 = after.iter().sum();
            if best.as_ref().map_or(true, |b| sum < b.0) {
                best = Some((sum, pick, after));
            }
        }
        let (_, pick, after) = best.expect("at least two draws");
        chosen.push(pick);
        pays = after;
    }
    chosen
}

/// The nearest centre of every row, and what the row pays for it.
fn nearest(kind: Kind, rows: &[Vec<f64>], centers: &[Vec<f64>]) -> (Vec<usize>, Vec<f64>) {
    rows.iter()
        .map(|r| {
            let mut at = (0, f64::INFINITY);
            for (c, center) in centers.iter().enumerate() {
                let p = kind.pays(r, center);
                if p < at.1 {
                    at = (c, p);
                }
            }
            at
        })
        .unzip()
}

/// Lloyd's algorithm: rows to the nearest centre, centres to the middle of
/// their rows, until no row changes.
fn alternate(kind: Kind, rows: &[Vec<f64>], mut centers: Vec<Vec<f64>>, max_iter: usize) -> Run {
    let (n, k, d) = (rows.len(), centers.len(), rows[0].len());
    let (mut labels, mut pays) = nearest(kind, rows, &centers);
    for _ in 0..max_iter {
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); k];
        for i in 0..n {
            members[labels[i]].push(i);
        }
        for c in 0..k {
            if members[c].is_empty() {
                // A centre without rows goes to the row that is worst off.
                let (worst, &p) = pays.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).expect("rows");
                if p > 0.0 {
                    centers[c] = rows[worst].clone();
                    pays[worst] = 0.0;
                }
                continue;
            }
            for j in 0..d {
                centers[c][j] = match kind {
                    Kind::Medians => super::median_of_mut(&mut members[c].iter().map(|&i| rows[i][j]).collect::<Vec<_>>()),
                    _ => members[c].iter().map(|&i| rows[i][j]).sum::<f64>() / members[c].len() as f64,
                };
            }
        }
        let (now, paid) = nearest(kind, rows, &centers);
        let settled = now == labels;
        (labels, pays) = (now, paid);
        if settled {
            break;
        }
    }
    let cost = pays.iter().sum();
    Run { labels, centers, medoids: Vec::new(), cost }
}

/// k-medoids: in every cluster the row with the smallest sum of distances to
/// the others becomes the centre, until none changes.
fn swap(kind: Kind, rows: &[Vec<f64>], start: Vec<Vec<f64>>, max_iter: usize) -> Run {
    let k = start.len();
    let mut medoids: Vec<usize> = Vec::with_capacity(k);
    for c in &start {
        // The row nearest to the start that is not a centre yet.
        let free = (0..rows.len()).filter(|i| !medoids.contains(i));
        let m = free.min_by(|&a, &b| kind.pays(&rows[a], c).total_cmp(&kind.pays(&rows[b], c))).expect("k <= n");
        medoids.push(m);
    }
    let at = |m: &[usize]| nearest(kind, rows, &m.iter().map(|&i| rows[i].clone()).collect::<Vec<_>>());
    let (mut labels, mut pays) = at(&medoids);
    for _ in 0..max_iter {
        let mut better = false;
        for c in 0..k {
            let members: Vec<usize> = (0..rows.len()).filter(|&i| labels[i] == c).collect();
            let sum = |m: usize| members.iter().map(|&i| kind.pays(&rows[i], &rows[m])).sum::<f64>();
            let mut best = (sum(medoids[c]), medoids[c]);
            for &m in &members {
                let s = sum(m);
                if s < best.0 {
                    best = (s, m);
                }
            }
            better |= best.1 != medoids[c];
            medoids[c] = best.1;
        }
        if !better {
            break;
        }
        (labels, pays) = at(&medoids);
    }
    Run { labels, centers: medoids.iter().map(|&i| rows[i].clone()).collect(), cost: pays.iter().sum(), medoids }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `groups` well separated groups of 40 rows in two columns.
    fn blobs(groups: usize, seed: u64) -> Matrix {
        let mut rng = Rng::new(seed);
        let mut rows = Vec::new();
        for g in 0..groups {
            let (x, y) = ((g % 4) as f64 * 12.0, (g / 4) as f64 * 12.0);
            for _ in 0..40 {
                rows.push(vec![x + rng.normal(), y + rng.normal()]);
            }
        }
        Matrix::from_rows(&rows).unwrap()
    }

    fn with(seed: u64) -> Options {
        Options { seed, ..Default::default() }
    }

    #[test]
    fn separated_groups_are_found_whatever_the_seed() {
        for kind in [Kind::Means, Kind::Medians, Kind::Medoids] {
            for groups in [2, 3, 8] {
                for seed in 0..25 {
                    let c = fit(kind, &blobs(groups, 100 + seed), groups, &with(seed)).unwrap();
                    let truth: Vec<usize> = (0..groups * 40).map(|i| i / 40).collect();
                    assert_eq!(c.labels, truth, "{} {groups} groups, seed {seed}", kind.name());
                }
            }
        }
    }

    #[test]
    fn one_cluster_is_the_middle_of_all_rows() {
        let x = Matrix::from_rows(&[vec![1.0], vec![2.0], vec![9.0]]).unwrap();
        let at = |kind| fit(kind, &x, 1, &with(3)).unwrap();
        assert_eq!(at(Kind::Means).centers.get(0, 0).unwrap(), 4.0);
        assert_eq!(at(Kind::Means).cost, 38.0);
        assert_eq!(at(Kind::Medians).centers.get(0, 0).unwrap(), 2.0);
        assert_eq!(at(Kind::Medoids).medoids, vec![1]);
    }

    #[test]
    fn every_row_its_own_cluster_and_equal_rows() {
        let x = blobs(1, 5);
        for kind in [Kind::Means, Kind::Medians, Kind::Medoids] {
            let c = fit(kind, &x, 40, &with(1)).unwrap();
            assert_eq!(c.labels, (0..40).collect::<Vec<_>>());
            assert_eq!(c.cost, 0.0);
            // Three different rows, five centres: no loop without end, no nan.
            let same = Matrix::from_rows(&[vec![1.0], vec![1.0], vec![2.0], vec![3.0], vec![3.0], vec![3.0]]).unwrap();
            let c = fit(kind, &same, 5, &with(1)).unwrap();
            assert_eq!(c.cost, 0.0);
            assert_eq!(c.labels[0], c.labels[1]);
            assert!(c.centers.as_slice().iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn own_starts_keep_their_order_and_a_centre_without_rows_moves() {
        let x = Matrix::from_rows(&[vec![0.0], vec![1.0], vec![10.0], vec![11.0]]).unwrap();
        let start = |a: f64, b: f64| Options { init: Init::At(Matrix::from_rows(&[vec![a], vec![b]]).unwrap()), ..Default::default() };
        assert_eq!(fit(Kind::Means, &x, 2, &start(9.0, 2.0)).unwrap().labels, vec![1, 1, 0, 0]);
        let c = fit(Kind::Means, &x, 2, &start(5.0, 1000.0)).unwrap();
        assert_eq!(c.cost, 1.0);
        assert!(fit(Kind::Means, &x, 3, &start(0.0, 1.0)).is_err());
    }

    #[test]
    fn rows_without_a_place_are_refused() {
        let x = Matrix::from_rows(&[vec![0.0], vec![f64::NAN], vec![1.0]]).unwrap();
        let err = fit(Kind::Means, &x, 2, &with(0)).err().unwrap();
        assert!(err.msg.contains("row 1"), "{}", err.msg);
    }

    #[test]
    fn more_starts_never_cost_more() {
        let x = blobs(12, 9);
        let cost = |n_init| fit(Kind::Means, &x, 12, &Options { n_init, init: Init::Random, ..Default::default() }).unwrap().cost;
        assert!(cost(1) >= cost(5) && cost(5) >= cost(40));
    }
}
