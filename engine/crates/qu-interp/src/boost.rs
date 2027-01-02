//! Gradient boosting on histograms.
//!
//! Every column is sorted once into at most 255 bins. A split is then looked
//! for among the bins and not among the rows, which is what makes the method
//! fast (Chen, Guestrin, "XGBoost", KDD 2016; Ke et al., "LightGBM", NIPS 2017),
//! and the histogram of a node is that of its parent less that of its sibling.
//! Trees grow leaf by leaf, always where the loss falls most. A missing value
//! has a bin of its own, and every split says where it goes. The categories of
//! a column are sorted by their mean gradient and cut like numbers (Fisher, "On
//! grouping for maximum homogeneity", J. Am. Stat. Assoc. 53, 1958); such a
//! split names the categories that go left, and everything else goes right.
//!
//! The result does not depend on the number of threads: a sum is always taken
//! over the rows of one column in their order.
use rayon::prelude::*;

/// The bin of a missing value; numbers have the bins below it.
const MISSING: u8 = 255;
/// The most categories of a column that are told apart.
const LEVELS: usize = 65_535;
/// Rows that are looked at to place the borders of the bins.
const SAMPLE: usize = 200_000;
/// Rows times columns from which the work is shared among the cores.
const SHARED: usize = 30_000;
/// The histograms of the leaves are kept as long as they need less than this.
const KEEP: usize = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Loss {
    /// Mean of the target.
    Squared,
    /// Median.
    Absolute,
    /// The value that this share of the target lies below.
    Quantile(f64),
    /// Counts and rates: the logarithm of the mean.
    Poisson,
    /// Two classes, `y` is 0 or 1.
    Logistic,
    /// This many classes, `y` is 0, 1, 2, ...
    Softmax(usize),
}

#[derive(Clone, Debug)]
pub(super) struct Options {
    pub(super) trees: usize,
    pub(super) rate: f64,
    pub(super) leaves: usize,
    /// 0: no limit.
    pub(super) depth: usize,
    /// Fewest rows in a leaf.
    pub(super) min_rows: usize,
    pub(super) l1: f64,
    pub(super) l2: f64,
    pub(super) min_gain: f64,
    pub(super) bins: usize,
    /// Share of the rows and of the columns that a tree sees.
    pub(super) row_share: f64,
    pub(super) column_share: f64,
    /// Stop after this many rounds without a gain on the held-out rows; 0: never.
    pub(super) patience: usize,
    pub(super) holdout: f64,
    pub(super) categories: Vec<usize>,
    /// The longest step of a leaf; none: see `LONGEST` for classes, else no limit.
    pub(super) longest: Option<f64>,
    pub(super) seed: u64,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            trees: 100,
            rate: 0.1,
            leaves: 31,
            depth: 0,
            min_rows: 20,
            l1: 0.0,
            l2: 0.0,
            min_gain: 0.0,
            bins: 255,
            row_share: 1.0,
            column_share: 1.0,
            patience: 0,
            holdout: 0.1,
            categories: Vec::new(),
            longest: None,
            seed: 0,
        }
    }
}

/// Categories that go left, by bin.
type Set = Vec<u64>;

fn holds(set: &[u64], bin: usize) -> bool {
    set.get(bin / 64).is_some_and(|word| word >> (bin % 64) & 1 == 1)
}

#[derive(Clone, Debug, Default)]
pub(super) struct Tree {
    /// The column asked about, or -1 for a leaf.
    pub(super) feature: Vec<i32>,
    /// Left when the value is at most this.
    pub(super) threshold: Vec<f64>,
    pub(super) left: Vec<u32>,
    pub(super) right: Vec<u32>,
    pub(super) value: Vec<f64>,
    pub(super) missing_left: Vec<bool>,
    /// For a split of categories the ones that go left.
    pub(super) sets: Vec<Option<Vec<f64>>>,
    pub(super) gain: Vec<f64>,
    pub(super) rows: Vec<u32>,
    /// The same splits in bins, for the training rows.
    pub(super) bins: Vec<(u8, Option<Set>)>,
}

#[derive(Debug, Default)]
pub(super) struct Boosted {
    /// Round by round, and in each round one tree for each output.
    pub(super) trees: Vec<Tree>,
    pub(super) outputs: usize,
    pub(super) baseline: Vec<f64>,
    /// The share of each tree that counts.
    pub(super) rate: f64,
    pub(super) train_loss: Vec<f64>,
    /// The loss of the baseline alone, before the first tree.
    pub(super) start_loss: f64,
    pub(super) holdout_loss: Vec<f64>,
    /// What the splits on each column took off the loss, as shares.
    pub(super) importance: Vec<f64>,
    /// Columns in which a value was missing or a category had no place.
    pub(super) gaps: Vec<usize>,
    /// The categories of each column that has them; any other is missing.
    pub(super) known: Vec<Vec<f64>>,
}

// ---------------------------------------------------------------- random rows

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// `k` of the numbers below `n`, in rising order.
    fn some(&mut self, k: usize, n: usize) -> Vec<u32> {
        let (mut left, mut out) = (k, Vec::with_capacity(k));
        for i in 0..n {
            let u = (self.next() >> 11) as f64 / (1u64 << 53) as f64;
            if u * ((n - i) as f64) < left as f64 {
                out.push(i as u32);
                left -= 1;
            }
        }
        out
    }
}

// ----------------------------------------------------------------------- bins

enum Edges {
    /// Bin `b` ends at `cuts[b]`.
    Numbers(Vec<f64>),
    /// Bin `b` is this category; the rarest ones beyond `LEVELS` count as missing.
    Categories(Vec<f64>),
}

/// The bin of every row.
enum Bins {
    Narrow(Vec<u8>),
    /// A column with more categories than a byte can hold. The bin after the
    /// last category is the one for missing values.
    Wide(Vec<u16>),
}

struct Column {
    edges: Edges,
    bins: Bins,
    /// Bins in use without the one for missing values.
    used: usize,
    /// Whether any row is in the bin for missing values.
    gap: bool,
}

fn between(a: f64, b: f64) -> f64 {
    let m = a + (b - a) / 2.0;
    if m.is_finite() && m < b { m } else { a }
}

fn borders(sorted: &[f64], bins: usize) -> Vec<f64> {
    let mut values: Vec<(f64, usize)> = Vec::new();
    for &v in sorted {
        match values.last_mut() {
            Some((last, n)) if *last == v => *n += 1,
            _ => values.push((v, 1)),
        }
    }
    if values.len() <= bins {
        return values.windows(2).map(|w| between(w[0].0, w[1].0)).collect();
    }
    // A frequent value gets a bin of its own first; the other rows share the
    // bins that are left, about the same number in each. Without that order a
    // frequent value at one end takes the bins from all the others.
    let mut counts: Vec<usize> = values.iter().map(|v| v.1).collect();
    counts.sort_unstable_by(|a, b| b.cmp(a));
    let (mut rest, mut free, mut frequent) = (sorted.len(), bins, usize::MAX);
    for n in counts {
        if free < 2 || (n * free) < rest {
            break;
        }
        (rest, free, frequent) = (rest - n, free - 1, n);
    }
    let (mut cuts, mut here) = (Vec::with_capacity(bins - 1), 0);
    for w in values.windows(2) {
        let own = w[0].1 >= frequent;
        here += w[0].1;
        let share = rest as f64 / free.max(1) as f64;
        if own || here as f64 >= share || w[1].1 >= frequent && here as f64 >= (share / 2.0).max(1.0) {
            cuts.push(between(w[0].0, w[1].0));
            if cuts.len() + 1 == bins {
                break;
            }
            if !own {
                (rest, free) = (rest - here.min(rest), free.saturating_sub(1));
            }
            here = 0;
        }
    }
    cuts
}

fn column(x: &[f64], bins: usize, categories: bool, picked: &Option<Vec<u32>>) -> Column {
    if categories {
        // Adding 0 makes 0 of -0.
        let mut all: Vec<f64> = x.iter().map(|v| v + 0.0).filter(|v| !v.is_nan()).collect();
        all.sort_by(f64::total_cmp);
        let mut counts: Vec<(f64, usize)> = Vec::new();
        for v in all {
            match counts.last_mut() {
                Some((last, n)) if *last == v => *n += 1,
                _ => counts.push((v, 1)),
            }
        }
        counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.total_cmp(&b.0)));
        counts.truncate(LEVELS);
        let mut known: Vec<f64> = counts.into_iter().map(|c| c.0).collect();
        known.sort_by(f64::total_cmp);
        let used = known.len();
        let at = |v: &f64| known.binary_search_by(|k| k.total_cmp(&(v + 0.0))).ok();
        let gap = x.iter().any(|v| at(v).is_none());
        let bins = if used <= MISSING as usize {
            Bins::Narrow(x.iter().map(|v| at(v).map_or(MISSING, |b| b as u8)).collect())
        } else {
            Bins::Wide(x.iter().map(|v| at(v).unwrap_or(used) as u16).collect())
        };
        return Column { bins, used, gap, edges: Edges::Categories(known) };
    }
    let mut sorted: Vec<f64> = match picked {
        Some(rows) => rows.iter().map(|&r| x[r as usize]).filter(|v| !v.is_nan()).collect(),
        None => x.iter().copied().filter(|v| !v.is_nan()).collect(),
    };
    sorted.sort_unstable_by(f64::total_cmp);
    let cuts = borders(&sorted, bins);
    let at = |v: &f64| if v.is_nan() { MISSING } else { cuts.partition_point(|c| c < v) as u8 };
    Column { bins: Bins::Narrow(x.iter().map(at).collect()), used: cuts.len() + 1, gap: x.iter().any(|v| v.is_nan()), edges: Edges::Numbers(cuts) }
}

// ----------------------------------------------------------------- histograms

#[derive(Clone, Copy, Default)]
struct Bin {
    g: f64,
    h: f64,
    n: u32,
}

impl Bin {
    fn add(&mut self, o: &Bin) {
        self.g += o.g;
        self.h += o.h;
        self.n += o.n;
    }
    fn less(&self, o: &Bin) -> Bin {
        Bin { g: self.g - o.g, h: self.h - o.h, n: self.n - o.n }
    }
}

/// How much a leaf with these sums takes off the loss, and its value.
///
/// The value is one step of Newton's method. For a class that is rare it is
/// far too long: where the model says 0.002 and half of the rows are hits, it
/// is 250 instead of the 6 that would be right, and the model is sure of
/// everything from then on. `LONGEST` is what such a step has at most.
fn score(b: &Bin, l1: f64, l2: f64) -> f64 {
    let g = (b.g.abs() - l1).max(0.0);
    g * g / (b.h + l2)
}

fn value(b: &Bin, l1: f64, l2: f64) -> f64 {
    if b.h + l2 <= 0.0 { 0.0 } else { -b.g.signum() * (b.g.abs() - l1).max(0.0) / (b.h + l2) }
}

#[derive(Clone, Debug)]
struct Split {
    gain: f64,
    column: usize,
    /// Bins up to this one go left.
    bin: u8,
    /// Or these categories, and nothing else.
    set: Option<Set>,
    missing_left: bool,
}

/// A place where the rows of a node can be parted, as `best_split` sees it.
#[derive(Clone, Copy)]
enum Cut {
    Number { bin: u8, missing_left: bool },
    /// So many of the sorted categories, from the top or from the bottom.
    Categories { count: usize, from_top: bool, more: bool },
}

/// The longest step for classes, in units of the logarithm of the odds: that of
/// a pure leaf at even odds. XGBoost has it as `max_delta_step` and advises 1 to
/// 10 for rare classes. Measured on 32 kinds of data with 10 to 1000 rows in the
/// rare class: 2 was within 1 % of the best loss, no limit 55 % above it, and
/// leaves with the exact minimum more than twice as high. With few or short
/// steps the limit is longer, see `longest_step`.
const LONGEST: f64 = 2.0;
/// How far beyond even odds the steps can lead: 0.98.
const SURE: f64 = 4.0;
/// Counts: the second derivative is taken this much larger, as in XGBoost and
/// LightGBM (`max_delta_step` 0.7), because the exponential function runs away
/// from its parabola.
const COUNTS: f64 = 0.7;
/// Smallest sum of second derivatives in a leaf, as in LightGBM: rows that are
/// already sure cannot carry a leaf.
const MIN_H: f64 = 1e-3;
/// Added to the second derivatives of a category, as in LightGBM: few rows
/// say little about it.
const CATEGORY_L2: f64 = 10.0;

/// `even`: what the rows could take off the loss at most, when a split that
/// takes off nothing by itself may be used. In `a xor b`, and in every complete
/// experiment whose factors only act together, no single question helps; the
/// second one does.
fn best_split(hist: &[Bin], all: &Bin, even: Option<f64>, min_h: f64, c: &Column, at: usize, o: &Options) -> Option<Split> {
    let own = score(all, o.l1, o.l2);
    let missing = hist[c.used];
    let ok = |b: &Bin| b.n as usize >= o.min_rows && b.h >= min_h;
    let mut best: Option<(f64, Cut)> = None;
    let mut halves: Option<(u32, Cut)> = None;
    let mut offer = |gain: f64, cut: Cut, smaller: u32| {
        if gain > o.min_gain && gain > 1e-12 * own.abs() {
            if best.is_none_or(|b| gain > b.0) {
                best = Some((gain, cut));
            }
        } else if even.is_some_and(|most| gain.abs() < 1e-9 * most) && halves.is_none_or(|h| smaller > h.0) {
            halves = Some((smaller, cut));
        }
    };
    let mut order: Vec<usize> = Vec::new();
    if let Edges::Categories(_) = c.edges {
        // Sorting by the mean always finds something, also in pure chance, and
        // most of all in categories of a few rows. As in LightGBM and
        // scikit-learn those with fewer than 10 rows (half of the smallest leaf)
        // are not asked about; they go with the missing ones. A row counts by
        // its second derivative: one of which the model is sure says little.
        let least = o.min_rows.div_ceil(2).max(1) as f64 * all.h / all.n.max(1) as f64;
        order.extend((0..c.used).filter(|&b| hist[b].n > 0 && hist[b].h >= least * (1.0 - 1e-9)));
        // Two categories are one question, like a number that is 0 or 1.
        let l2 = if order.len() <= 2 { o.l2 } else { o.l2 + CATEGORY_L2 };
        let mean = |b: &Bin| b.g / (b.h + l2).max(1e-300);
        order.sort_by(|&a, &b| mean(&hist[a]).total_cmp(&mean(&hist[b])).then(a.cmp(&b)));
        let own = score(all, o.l1, l2);
        // The rows of missing and of rare categories. They go right with one
        // end of the order and then with the other one; without any, both ways
        // give the same parts.
        let others = all.n - order.iter().map(|&b| hist[b].n).sum::<u32>();
        for from_top in [false, true] {
            if from_top && others == 0 {
                break;
            }
            let mut left = Bin::default();
            for i in 0..order.len() {
                left.add(&hist[order[if from_top { order.len() - 1 - i } else { i }]]);
                let right = all.less(&left);
                if ok(&left) && ok(&right) {
                    let gain = score(&left, o.l1, l2) + score(&right, o.l1, l2) - own;
                    // What this node does not have goes with the larger group.
                    let more = others == 0 && left.n > right.n;
                    offer(gain, Cut::Categories { count: i + 1, from_top, more }, left.n.min(right.n));
                }
            }
        }
        return chosen(best, halves, at, c, &order);
    }
    // Where missing values would go when the node has none: with the majority.
    let mut left = Bin::default();
    for b in 0..c.used {
        left.add(&hist[b]);
        let right = all.less(&left);
        if hist[b].n > 0 || b == 0 {
            if ok(&left) && ok(&right) {
                let gain = score(&left, o.l1, o.l2) + score(&right, o.l1, o.l2) - own;
                offer(gain, Cut::Number { bin: b as u8, missing_left: missing.n == 0 && left.n > right.n }, left.n.min(right.n));
            }
            if missing.n > 0 && b + 1 < c.used {
                let mut left = left;
                left.add(&missing);
                let right = all.less(&left);
                if ok(&left) && ok(&right) {
                    let gain = score(&left, o.l1, o.l2) + score(&right, o.l1, o.l2) - own;
                    offer(gain, Cut::Number { bin: b as u8, missing_left: true }, left.n.min(right.n));
                }
            }
        }
    }
    chosen(best, halves, at, c, &order)
}

/// The best cut written out; one without a gain where there is no other.
fn chosen(best: Option<(f64, Cut)>, halves: Option<(u32, Cut)>, column: usize, c: &Column, order: &[usize]) -> Option<Split> {
    let (gain, cut) = best.or(halves.map(|h| (0.0, h.1)))?;
    Some(match cut {
        Cut::Number { bin, missing_left } => Split { gain, column, bin, set: None, missing_left },
        Cut::Categories { count, from_top, more } => {
            let named = match (from_top, more) {
                (false, false) => &order[..count],
                (false, true) => &order[count..],
                (true, _) => &order[order.len() - count..],
            };
            let mut set = vec![0u64; c.used.div_ceil(64)];
            named.iter().for_each(|&b| set[b / 64] |= 1 << (b % 64));
            Split { gain, column, bin: 0, set: Some(set), missing_left: false }
        }
    })
}

// ----------------------------------------------------------------------- tree

struct Leaf {
    node: usize,
    start: usize,
    end: usize,
    depth: usize,
    sum: Bin,
    squares: f64,
    /// Empty when it is not kept.
    hist: Vec<Bin>,
    split: Option<Split>,
}

struct Grower<'a> {
    columns: &'a [Column],
    /// Where the histogram of a column begins.
    offsets: Vec<usize>,
    used: Vec<usize>,
    g: &'a [f32],
    h: &'a [f32],
    /// The second derivative of every row, when they are all the same.
    same_h: Option<f64>,
    min_h: f64,
    /// The longest step of a leaf.
    longest: f64,
    o: &'a Options,
    /// How many histograms may be kept at a time.
    keep: usize,
}

impl Grower<'_> {
    /// The sums of some rows, and of the squares of their slopes.
    fn sum(&self, rows: &[u32]) -> (Bin, f64) {
        let (mut s, mut squares) = (Bin { n: rows.len() as u32, ..Bin::default() }, 0.0);
        for &r in rows {
            let g = self.g[r as usize] as f64;
            s.g += g;
            squares += g * g;
        }
        s.h = match self.same_h {
            Some(h) => h * rows.len() as f64,
            None => rows.iter().map(|&r| self.h[r as usize] as f64).sum(),
        };
        (s, squares)
    }

    fn total(&self) -> usize {
        *self.offsets.last().unwrap_or(&0)
    }

    /// The histograms of the rows, column by column, and the best split.
    fn look(&self, rows: &[u32], sum: &Bin, squares: f64, parent_less: Option<(&[Bin], &[Bin])>, depth: usize) -> (Vec<Bin>, Option<Split>) {
        let mut hist = vec![Bin::default(); self.total()];
        let mut parts: Vec<(usize, &mut [Bin])> = Vec::with_capacity(self.used.len());
        let mut rest = hist.as_mut_slice();
        for (i, &c) in self.used.iter().enumerate() {
            let (own, more) = rest.split_at_mut(self.offsets[i + 1] - self.offsets[i]);
            parts.push((c, own));
            rest = more;
        }
        let may = (self.o.depth == 0 || depth < self.o.depth) && sum.n as usize >= 2 * self.o.min_rows;
        // Rows that differ can still be told apart; equal ones need no question.
        let differ = squares - sum.g * sum.g / sum.n.max(1) as f64 > 1e-9 * squares;
        let even = (differ && self.o.min_gain == 0.0 && self.o.l1 == 0.0).then(|| squares * sum.n as f64 / sum.h.max(1e-300));
        let (g, h): (Vec<f32>, Vec<f32>) = match parent_less {
            Some(_) => (Vec::new(), Vec::new()),
            None if rows.len() == self.g.len() => (Vec::new(), Vec::new()),
            None => (
                rows.iter().map(|&r| self.g[r as usize]).collect(),
                if self.same_h.is_some() { Vec::new() } else { rows.iter().map(|&r| self.h[r as usize]).collect() },
            ),
        };
        let everything = rows.len() == self.g.len();
        let (g, h): (&[f32], &[f32]) = if everything { (self.g, self.h) } else { (&g, &h) };
        let one = |i: usize, c: usize, own: &mut [Bin]| {
            let column = &self.columns[c];
            match parent_less {
                Some((parent, sibling)) => {
                    let range = self.offsets[i]..self.offsets[i + 1];
                    for ((out, p), s) in own.iter_mut().zip(&parent[range.clone()]).zip(&sibling[range]) {
                        *out = p.less(s);
                    }
                }
                None => {
                    match &column.bins {
                        Bins::Narrow(bins) => {
                            // Bins of a column are 0..used, and `used` for a missing value.
                            let mut wide = [Bin::default(); 256];
                            fill(&mut wide, bins, rows, g, h, self.same_h, everything);
                            own[..column.used].copy_from_slice(&wide[..column.used]);
                            own[column.used] = wide[MISSING as usize];
                        }
                        Bins::Wide(bins) => fill(own, bins, rows, g, h, self.same_h, everything),
                    }
                    if let Some(h) = self.same_h {
                        own.iter_mut().for_each(|b| b.h = b.n as f64 * h);
                    }
                }
            }
            if may { best_split(own, sum, even, self.min_h, column, c, self.o) } else { None }
        };
        let work = if parent_less.is_some() { self.total() * 4 } else { rows.len() * self.used.len() };
        let better = |a: Option<Split>, b: Option<Split>| match (a, b) {
            (Some(a), Some(b)) => Some(if b.gain > a.gain || (b.gain == a.gain && b.column < a.column) { b } else { a }),
            (a, b) => a.or(b),
        };
        let split = if work >= SHARED {
            parts.into_par_iter().enumerate().map(|(i, (c, own))| one(i, c, own)).reduce(|| None, better)
        } else {
            parts.into_iter().enumerate().map(|(i, (c, own))| one(i, c, own)).fold(None, better)
        };
        (hist, split)
    }

    fn grow(&self, rows: &mut [u32], spare: &mut [u32]) -> (Tree, Vec<(usize, usize, usize)>) {
        let mut tree = Tree::default();
        let (sum, squares) = self.sum(rows);
        let (hist, split) = self.look(rows, &sum, squares, None, 0);
        tree.leaf(&sum);
        let mut kept = 1;
        let mut leaves = vec![Leaf { node: 0, start: 0, end: rows.len(), depth: 0, sum, squares, hist, split }];
        while leaves.len() < self.o.leaves {
            let mut at: Option<usize> = None;
            for (i, l) in leaves.iter().enumerate() {
                let gain = |l: &Leaf| l.split.as_ref().map(|s| s.gain);
                if let Some(g) = gain(l) {
                    if at.map_or(true, |a| g > gain(&leaves[a]).unwrap_or(0.0)) {
                        at = Some(i);
                    }
                }
            }
            let Some(at) = at else { break };
            let leaf = leaves.swap_remove(at);
            let split = leaf.split.expect("only leaves with a split are chosen");
            let c = &self.columns[split.column];
            let here = &mut rows[leaf.start..leaf.end];
            let there = &mut spare[leaf.start..leaf.end];
            let n_left = match (&c.bins, &split.set) {
                (Bins::Narrow(bins), None) => part(here, there, |r| number_left(bins[r as usize], split.bin, split.missing_left)),
                (Bins::Narrow(bins), Some(set)) => part(here, there, |r| holds(set, bins[r as usize] as usize)),
                (Bins::Wide(bins), set) => part(here, there, |r| holds(set.as_deref().unwrap_or(&[]), bins[r as usize] as usize)),
            };
            let middle = leaf.start + n_left;
            let (small, large) = if n_left <= here.len() - n_left { ((leaf.start, middle), (middle, leaf.end)) } else { ((middle, leaf.end), (leaf.start, middle)) };
            let small_is_left = n_left <= leaf.end - leaf.start - n_left;
            let (small_sum, small_sq) = self.sum(&rows[small.0..small.1]);
            let (large_sum, large_sq) = (leaf.sum.less(&small_sum), leaf.squares - small_sq);
            let (left_sum, right_sum) = if small_is_left { (small_sum, large_sum) } else { (large_sum, small_sum) };
            let depth = leaf.depth + 1;
            let last = leaves.len() + 2 >= self.o.leaves;
            let (mut small_look, mut large_look) = ((Vec::new(), None), (Vec::new(), None));
            if !last {
                small_look = self.look(&rows[small.0..small.1], &small_sum, small_sq, None, depth);
                large_look = if !leaf.hist.is_empty() {
                    kept -= 1;
                    self.look(&[], &large_sum, large_sq, Some((&leaf.hist, &small_look.0)), depth)
                } else {
                    self.look(&rows[large.0..large.1], &large_sum, large_sq, None, depth)
                };
                for look in [&mut large_look, &mut small_look] {
                    if look.1.is_some() && kept < self.keep {
                        kept += 1;
                    } else {
                        look.0 = Vec::new();
                    }
                }
            }
            let (l, r) = tree.split(leaf.node, &split, c, &left_sum, &right_sum);
            let (small_node, large_node) = if small_is_left { (l, r) } else { (r, l) };
            leaves.push(Leaf { node: small_node, start: small.0, end: small.1, depth, sum: small_sum, squares: small_sq, hist: small_look.0, split: small_look.1 });
            leaves.push(Leaf { node: large_node, start: large.0, end: large.1, depth, sum: large_sum, squares: large_sq, hist: large_look.0, split: large_look.1 });
        }
        for l in &leaves {
            tree.value[l.node] = value(&l.sum, self.o.l1, self.o.l2).clamp(-self.longest, self.longest);
        }
        (tree, leaves.iter().map(|l| (l.node, l.start, l.end)).collect())
    }
}

/// The sums of each bin; `h` is left out where all rows have the same.
fn fill<T: Copy + Into<usize>>(wide: &mut [Bin], bins: &[T], rows: &[u32], g: &[f32], h: &[f32], same_h: Option<f64>, everything: bool) {
    match (same_h, everything) {
        (Some(_), true) => bins.iter().zip(g).for_each(|(&b, &g)| {
            let bin = &mut wide[b.into()];
            bin.g += g as f64;
            bin.n += 1;
        }),
        (Some(_), false) => rows.iter().zip(g).for_each(|(&r, &g)| {
            let bin = &mut wide[bins[r as usize].into()];
            bin.g += g as f64;
            bin.n += 1;
        }),
        (None, true) => bins.iter().zip(g).zip(h).for_each(|((&b, &g), &h)| {
            let bin = &mut wide[b.into()];
            bin.g += g as f64;
            bin.h += h as f64;
            bin.n += 1;
        }),
        (None, false) => rows.iter().zip(g).zip(h).for_each(|((&r, &g), &h)| {
            let bin = &mut wide[bins[r as usize].into()];
            bin.g += g as f64;
            bin.h += h as f64;
            bin.n += 1;
        }),
    }
}

fn number_left(bin: u8, last: u8, missing_left: bool) -> bool {
    if bin == MISSING { missing_left } else { bin <= last }
}

/// The rows that go left first, both sides in their order; how many go left.
fn part(rows: &mut [u32], spare: &mut [u32], left: impl Fn(u32) -> bool + Sync) -> usize {
    const PIECE: usize = 1 << 16;
    if rows.len() < 2 * PIECE {
        let (mut l, mut r) = (0, 0);
        for i in 0..rows.len() {
            let row = rows[i];
            if left(row) {
                rows[l] = row;
                l += 1;
            } else {
                spare[r] = row;
                r += 1;
            }
        }
        rows[l..].copy_from_slice(&spare[..r]);
        return l;
    }
    let counts: Vec<usize> = rows
        .par_chunks(PIECE)
        .zip(spare.par_chunks_mut(PIECE))
        .map(|(rows, spare)| {
            let (mut l, mut r) = (0, rows.len());
            for &row in rows {
                if left(row) {
                    spare[l] = row;
                    l += 1;
                } else {
                    r -= 1;
                    spare[r] = row;
                }
            }
            spare[l..].reverse();
            l
        })
        .collect();
    let n_left: usize = counts.iter().sum();
    let (mut to_left, mut to_right) = rows.split_at_mut(n_left);
    let mut jobs = Vec::with_capacity(counts.len());
    for (piece, &l) in spare.chunks(PIECE).zip(&counts) {
        let (a, more_left) = to_left.split_at_mut(l);
        let (b, more_right) = to_right.split_at_mut(piece.len() - l);
        (to_left, to_right) = (more_left, more_right);
        jobs.push((piece, l, a, b));
    }
    jobs.into_par_iter().for_each(|(piece, l, a, b)| {
        a.copy_from_slice(&piece[..l]);
        b.copy_from_slice(&piece[l..]);
    });
    n_left
}

impl Tree {
    fn leaf(&mut self, sum: &Bin) -> usize {
        self.feature.push(-1);
        self.threshold.push(0.0);
        self.left.push(0);
        self.right.push(0);
        self.value.push(0.0);
        self.missing_left.push(false);
        self.sets.push(None);
        self.gain.push(0.0);
        self.rows.push(sum.n);
        self.bins.push((0, None));
        self.feature.len() - 1
    }

    fn split(&mut self, node: usize, s: &Split, c: &Column, left: &Bin, right: &Bin) -> (usize, usize) {
        self.feature[node] = s.column as i32;
        self.missing_left[node] = s.missing_left;
        self.gain[node] = s.gain;
        self.bins[node] = (s.bin, s.set.clone());
        match &c.edges {
            Edges::Numbers(cuts) => self.threshold[node] = cuts.get(s.bin as usize).copied().unwrap_or(f64::INFINITY),
            Edges::Categories(known) => {
                let set = s.set.as_deref().unwrap_or(&[]);
                self.sets[node] = Some(known.iter().enumerate().filter(|(b, _)| holds(set, *b)).map(|(_, v)| *v).collect());
            }
        }
        let (l, r) = (self.leaf(left), self.leaf(right));
        (self.left[node], self.right[node]) = (l as u32, r as u32);
        (l, r)
    }

    /// The leaf of a training row.
    fn of_bins(&self, columns: &[Column], row: usize) -> usize {
        let mut at = 0;
        while self.feature[at] >= 0 {
            let (last, set) = &self.bins[at];
            let bin = match &columns[self.feature[at] as usize].bins {
                Bins::Narrow(bins) => bins[row] as usize,
                Bins::Wide(bins) => bins[row] as usize,
            };
            let left = match set {
                Some(set) => holds(set, bin),
                None => number_left(bin as u8, *last, self.missing_left[at]),
            };
            at = if left { self.left[at] } else { self.right[at] } as usize;
        }
        at
    }

    /// The number the tree has for a row; `x(j)` is its value in column `j`.
    pub(super) fn predict(&self, x: impl Fn(usize) -> f64) -> f64 {
        let mut at = 0;
        while self.feature[at] >= 0 {
            let v = x(self.feature[at] as usize);
            let left = match &self.sets[at] {
                _ if v.is_nan() => self.missing_left[at],
                Some(set) => set.binary_search_by(|k| k.total_cmp(&(v + 0.0))).is_ok(),
                None => v <= self.threshold[at],
            };
            at = if left { self.left[at] } else { self.right[at] } as usize;
        }
        self.value[at]
    }
}

// ----------------------------------------------------------------------- loss

/// The value that a share `q` of the numbers lies below, between neighbours.
fn quantile(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let at = q * (v.len() - 1) as f64;
    let k = at.floor() as usize;
    let (_, &mut low, above) = v.select_nth_unstable_by(k, f64::total_cmp);
    let high = above.iter().copied().fold(f64::INFINITY, f64::min);
    if at > k as f64 { low + (at - k as f64) * (high - low) } else { low }
}

impl Loss {
    fn outputs(&self) -> usize {
        if let Loss::Softmax(k) = self { *k } else { 1 }
    }

    fn share(&self) -> Option<f64> {
        match self {
            Loss::Absolute => Some(0.5),
            Loss::Quantile(q) => Some(*q),
            _ => None,
        }
    }

    fn baseline(&self, y: &[f64], rows: &[u32]) -> Vec<f64> {
        let n = rows.len() as f64;
        let mean = rows.iter().map(|&r| y[r as usize]).sum::<f64>() / n;
        match self {
            Loss::Squared => vec![mean],
            Loss::Absolute | Loss::Quantile(_) => {
                let mut v: Vec<f64> = rows.iter().map(|&r| y[r as usize]).collect();
                vec![quantile(&mut v, self.share().unwrap_or(0.5))]
            }
            Loss::Poisson => {
                // All rows with an event may be among those that are watched.
                let mean = if mean > 0.0 { mean } else { y.iter().sum::<f64>() / y.len() as f64 };
                vec![mean.max(1e-300).ln()]
            }
            Loss::Logistic => {
                let p = mean.clamp(1e-12, 1.0 - 1e-12);
                vec![(p / (1.0 - p)).ln()]
            }
            Loss::Softmax(k) => {
                let mut counts = vec![0.0; *k];
                rows.iter().for_each(|&r| counts[y[r as usize] as usize] += 1.0);
                counts.iter().map(|c| (c / n).max(1e-12).ln()).collect()
            }
        }
    }

    /// First and second derivatives; `f` holds one block of rows per output.
    fn slopes(&self, y: &[f64], f: &[f64], g: &mut [f32], h: &mut [f32]) {
        let n = y.len();
        const PIECE: usize = 1 << 14;
        let each = |g: &mut [f32], h: &mut [f32], one: &(dyn Fn(usize) -> (f64, f64) + Sync)| {
            g.par_chunks_mut(PIECE).zip(h.par_chunks_mut(PIECE)).enumerate().for_each(|(i, (g, h))| {
                for (j, (g, h)) in g.iter_mut().zip(h).enumerate() {
                    let (a, b) = one(i * PIECE + j);
                    (*g, *h) = (a as f32, b as f32);
                }
            });
        };
        match self {
            Loss::Squared => each(g, h, &|i| (f[i] - y[i], 1.0)),
            Loss::Absolute | Loss::Quantile(_) => {
                let q = self.share().unwrap_or(0.5);
                each(g, h, &|i| (if y[i] > f[i] { -q } else { 1.0 - q }, 1.0))
            }
            Loss::Poisson => each(g, h, &|i| {
                let m = f[i].exp();
                (m - y[i], m * COUNTS.exp())
            }),
            Loss::Logistic => each(g, h, &|i| {
                let p = 1.0 / (1.0 + (-f[i]).exp());
                (p - y[i], (p * (1.0 - p)).max(1e-16))
            }),
            Loss::Softmax(k) => {
                // Friedman 2001: K trees for K classes, of which K - 1 are free.
                let factor = *k as f64 / (*k as f64 - 1.0);
                let mut p = vec![0.0f64; n * k];
                p.par_chunks_mut(*k).enumerate().for_each(|(i, p)| {
                    let top = (0..*k).map(|c| f[c * n + i]).fold(f64::NEG_INFINITY, f64::max);
                    p.iter_mut().enumerate().for_each(|(c, p)| *p = (f[c * n + i] - top).exp());
                    let sum: f64 = p.iter().sum();
                    p.iter_mut().for_each(|p| *p /= sum);
                });
                g.par_chunks_mut(n).zip(h.par_chunks_mut(n)).enumerate().for_each(|(c, (g, h))| {
                    for i in 0..n {
                        let p = p[i * k + c];
                        let hit = if y[i] as usize == c { 1.0 } else { 0.0 };
                        g[i] = (p - hit) as f32;
                        h[i] = (factor * p * (1.0 - p)).max(1e-16) as f32;
                    }
                });
            }
        }
    }

    /// The mean loss of some rows.
    fn mean(&self, y: &[f64], f: &[f64], rows: &[u32]) -> f64 {
        let n = y.len();
        let one = |&r: &u32| {
            let i = r as usize;
            match self {
                Loss::Squared => (y[i] - f[i]).powi(2),
                Loss::Absolute => (y[i] - f[i]).abs(),
                Loss::Quantile(q) => {
                    let d = y[i] - f[i];
                    if d > 0.0 { q * d } else { (q - 1.0) * d }
                }
                Loss::Poisson => f[i].exp() - y[i] * f[i],
                // ln(1 + exp(-m)) without overflow.
                Loss::Logistic => {
                    let m = if y[i] > 0.5 { f[i] } else { -f[i] };
                    if m > 0.0 { (-m).exp().ln_1p() } else { m.exp().ln_1p() - m }
                }
                Loss::Softmax(k) => {
                    let top = (0..*k).map(|c| f[c * n + i]).fold(f64::NEG_INFINITY, f64::max);
                    let sum: f64 = (0..*k).map(|c| (f[c * n + i] - top).exp()).sum();
                    sum.ln() + top - f[y[i] as usize * n + i]
                }
            }
        };
        // Pieces of fixed size: the sum does not depend on the threads.
        let sums: Vec<f64> = rows.par_chunks(1 << 14).map(|r| r.iter().map(one).sum()).collect();
        sums.iter().sum::<f64>() / rows.len() as f64
    }
}

// ------------------------------------------------------------------- training

/// Rows for the fit and rows to watch. Classes keep their share, as far as
/// whole rows can; one row of each stays in the fit.
fn hold_out(y: &[f64], loss: &Loss, share: f64, random: &mut Random) -> (Vec<u32>, Vec<u32>) {
    let n = y.len();
    let classes = match loss {
        Loss::Logistic => 2,
        Loss::Softmax(k) => *k,
        _ => 1,
    };
    let mut watch = vec![false; n];
    let groups: Vec<Vec<u32>> = (0..classes).map(|c| (0..n as u32).filter(|&i| classes == 1 || y[i as usize] as usize == c).collect()).collect();
    // Rounded over all classes together: four rows of each class and a share of
    // 0.1 are no row of any class by itself.
    let (mut sum, start) = (0.0, (random.next() >> 11) as f64 / (1u64 << 53) as f64);
    for own in &groups {
        let before = (sum + start).floor();
        sum += (own.len() as f64 * share).min(own.len().saturating_sub(1) as f64);
        let k = ((sum + start + 1e-9).floor() - before) as usize;
        random.some(k.min(own.len().saturating_sub(1)), own.len()).into_iter().for_each(|i| watch[own[i as usize] as usize] = true);
    }
    if !watch.contains(&true) {
        let most = groups.iter().max_by_key(|g| g.len()).filter(|g| g.len() > 1);
        most.into_iter().for_each(|g| watch[g[0] as usize] = true);
    }
    (0..n as u32).partition(|&i| !watch[i as usize])
}

/// Why there is no model.
#[derive(Debug, PartialEq)]
pub(super) enum Halt {
    Interrupted,
    /// After this many rounds the loss was no number any more.
    RanAway(usize),
}

/// The longest step of a leaf when the script names none. The steps must be able
/// to lead from the odds of the rarest class to a sure answer: 10 rounds at a
/// rate of 0.1 with steps of 2 cannot even reach even odds from 1 in 20.
fn longest_step(loss: &Loss, baseline: &[f64], o: &Options) -> f64 {
    let far = match loss {
        Loss::Logistic => baseline[0].abs(),
        Loss::Softmax(_) => baseline.iter().fold(0.0, |far, b| b.abs().max(far)),
        _ => return f64::INFINITY,
    };
    LONGEST.max((far + SURE) / (o.trees as f64 * o.rate))
}

/// A power of two near the largest of these numbers. The slopes are kept as
/// `f32`, which ends at 3e38; divided by a power of two nothing is rounded.
fn unit(y: &[f64]) -> f64 {
    let most = y.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if most > 0.0 && most.is_finite() { 2f64.powi(most.log2().floor() as i32) } else { 1.0 }
}

/// `x` holds the columns one after the other, `y` a value for each row.
pub(super) fn fit(x: &[f64], y: &[f64], loss: Loss, o: &Options, stop: &(dyn Fn() -> bool + Sync)) -> Result<Boosted, Halt> {
    let unit = if matches!(loss, Loss::Squared | Loss::Absolute | Loss::Quantile(_)) { unit(y) } else { 1.0 };
    if unit == 1.0 {
        return train(x, y, loss, o, stop);
    }
    let small: Vec<f64> = y.iter().map(|v| v / unit).collect();
    let mut o = Options { longest: o.longest.map(|v| v / unit), ..o.clone() };
    let mut of_loss = unit;
    if loss == Loss::Squared {
        // The other two only use the sign of what is left.
        (o.l1, o.min_gain) = (o.l1 / unit, o.min_gain / unit / unit);
        of_loss *= unit;
    }
    let mut out = train(x, &small, loss, &o, stop)?;
    out.baseline.iter_mut().for_each(|v| *v *= unit);
    out.trees.iter_mut().flat_map(|t| &mut t.value).for_each(|v| *v *= unit);
    out.train_loss.iter_mut().chain(&mut out.holdout_loss).chain(std::iter::once(&mut out.start_loss)).for_each(|v| *v *= of_loss);
    Ok(out)
}

fn train(x: &[f64], y: &[f64], loss: Loss, o: &Options, stop: &(dyn Fn() -> bool + Sync)) -> Result<Boosted, Halt> {
    let n = y.len();
    let n_columns = if n == 0 { 0 } else { x.len() / n };
    let mut random = Random(o.seed);
    let picked = (n > SAMPLE).then(|| random.some(SAMPLE, n));
    let columns: Vec<Column> =
        (0..n_columns).into_par_iter().map(|c| column(&x[c * n..(c + 1) * n], o.bins.clamp(2, 255), o.categories.contains(&c), &picked)).collect();
    let (train, watch) = if o.patience > 0 { hold_out(y, &loss, o.holdout, &mut random) } else { ((0..n as u32).collect(), Vec::new()) };
    let k = loss.outputs();
    let baseline = loss.baseline(y, &train);
    let longest = o.longest.unwrap_or_else(|| longest_step(&loss, &baseline, o));
    let mut f: Vec<f64> = baseline.iter().flat_map(|b| std::iter::repeat(*b).take(n)).collect();
    let (mut g, mut h) = (vec![0f32; n * k], vec![0f32; n * k]);
    // A rate of 1e-6 has second derivatives of that size.
    let min_h = if loss == Loss::Poisson { MIN_H * baseline[0].exp() } else { MIN_H };
    let mut out = Boosted { trees: Vec::new(), outputs: k, baseline, rate: o.rate, train_loss: Vec::new(), holdout_loss: Vec::new(), importance: vec![0.0; n_columns], ..Boosted::default() };
    out.start_loss = loss.mean(y, &f, &train);
    out.gaps = (0..n_columns).filter(|&c| columns[c].gap).collect();
    out.known = o.categories.iter().map(|&c| if let Edges::Categories(k) = &columns[c].edges { k.clone() } else { Vec::new() }).collect();
    let useful: Vec<usize> = (0..n_columns).filter(|&c| columns[c].used + usize::from(columns[c].gap) > 1).collect();
    let (mut best, mut best_round) = (f64::INFINITY, 0);
    let mut buffers: Vec<(Vec<u32>, Vec<u32>)> = vec![(Vec::new(), Vec::new()); k];
    for round in 0..o.trees {
        if stop() {
            return Err(Halt::Interrupted);
        }
        loss.slopes(y, &f, &mut g, &mut h);
        let some_rows = o.row_share < 1.0;
        let rows: Vec<u32> = if some_rows {
            let want = ((train.len() as f64 * o.row_share).round() as usize).clamp(1, train.len());
            random.some(want, train.len()).into_iter().map(|i| train[i as usize]).collect()
        } else {
            train.clone()
        };
        let used: Vec<usize> = if o.column_share < 1.0 && !useful.is_empty() {
            let want = ((useful.len() as f64 * o.column_share).ceil() as usize).clamp(1, useful.len());
            random.some(want, useful.len()).into_iter().map(|i| useful[i as usize]).collect()
        } else {
            useful.clone()
        };
        let mut offsets = vec![0];
        used.iter().for_each(|&c| offsets.push(offsets[offsets.len() - 1] + columns[c].used + 1));
        let keep = (KEEP / k / (offsets[offsets.len() - 1] * std::mem::size_of::<Bin>()).max(1)).max(2);
        let same_h = matches!(loss, Loss::Squared | Loss::Absolute | Loss::Quantile(_)).then_some(1.0);
        let trees: Vec<Tree> = f
            .par_chunks_mut(n)
            .zip(g.par_chunks(n).zip(h.par_chunks(n)))
            .zip(buffers.par_iter_mut())
            .map(|((f, (g, h)), (own, spare))| {
                own.clear();
                own.extend_from_slice(&rows);
                spare.resize(rows.len(), 0);
                let grower = Grower { columns: &columns, offsets: offsets.clone(), used: used.clone(), g, h, same_h, min_h, longest, o, keep };
                let (mut tree, leaves) = grower.grow(own, spare);
                if let Some(q) = loss.share() {
                    // The slope only has a sign: the leaf takes the median itself.
                    let new: Vec<f64> = leaves
                        .par_iter()
                        .map(|&(_, a, b)| {
                            let mut d: Vec<f64> = own[a..b].iter().map(|&r| y[r as usize] - f[r as usize]).collect();
                            quantile(&mut d, q)
                        })
                        .collect();
                    leaves.iter().zip(new).for_each(|(l, v)| tree.value[l.0] = v.clamp(-longest, longest));
                }
                if loss == Loss::Poisson {
                    // Never beyond the mean of the leaf itself.
                    leaves.iter().for_each(|l| {
                        let v = &mut tree.value[l.0];
                        if *v > 0.0 {
                            *v = v.min((*v * COUNTS.exp()).ln_1p());
                        }
                    });
                }
                let mut seen = Vec::new();
                if some_rows {
                    seen = vec![false; n];
                    own.iter().for_each(|&r| seen[r as usize] = true);
                }
                for &(node, a, b) in &leaves {
                    own[a..b].iter().for_each(|&r| f[r as usize] += o.rate * tree.value[node]);
                }
                if some_rows || !watch.is_empty() {
                    let others = train.iter().filter(|&&r| some_rows && !seen[r as usize]).chain(&watch);
                    others.for_each(|&r| f[r as usize] += o.rate * tree.value[tree.of_bins(&columns, r as usize)]);
                }
                tree
            })
            .collect();
        let nothing = trees.iter().all(|t| t.feature.len() == 1);
        out.trees.extend(trees);
        out.train_loss.push(loss.mean(y, &f, &train));
        if !out.train_loss[round].is_finite() {
            return Err(Halt::RanAway(round + 1));
        }
        if !watch.is_empty() {
            let now = loss.mean(y, &f, &watch);
            out.holdout_loss.push(now);
            if now < best {
                (best, best_round) = (now, round);
            } else if round - best_round >= o.patience {
                break;
            }
        }
        // Without a split every further round would say the same.
        if nothing && !some_rows && o.column_share >= 1.0 {
            break;
        }
    }
    if !watch.is_empty() {
        out.trees.truncate((best_round + 1) * k);
    }
    for t in &out.trees {
        for (c, gain) in t.feature.iter().zip(&t.gain).filter(|(c, _)| **c >= 0) {
            out.importance[*c as usize] += gain;
        }
    }
    let all: f64 = out.importance.iter().sum();
    if all > 0.0 {
        out.importance.iter_mut().for_each(|v| *v /= all);
    }
    Ok(out)
}

impl Boosted {
    /// The raw scores, one block of rows per output; `x` as in `fit`.
    pub(super) fn scores(&self, x: &[f64], n: usize) -> Vec<f64> {
        const PIECE: usize = 1024;
        let k = self.outputs;
        let mut out = vec![0.0; n * k];
        // Row by row first, so that the pieces do not overlap.
        out.par_chunks_mut(PIECE * k).enumerate().for_each(|(p, out)| {
            let first = p * PIECE;
            for row in out.chunks_mut(k) {
                row.copy_from_slice(&self.baseline);
            }
            for (t, tree) in self.trees.iter().enumerate() {
                for (i, row) in out.chunks_mut(k).enumerate() {
                    row[t % k] += self.rate * tree.predict(|c| x[c * n + first + i]);
                }
            }
        });
        let mut blocks = vec![0.0; n * k];
        (0..n).for_each(|i| (0..k).for_each(|c| blocks[c * n + i] = out[i * k + c]));
        blocks
    }
}
