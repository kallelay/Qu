//! Everyday functions on vectors and lists: membership and sets
//! (`isin`, `union`, `intersect`, `setdiff`), order (`roll`, `shuffle`,
//! `randperm`, `choice`), running extremes (`cummax`, `cummin`), and small
//! numeric ones (`unwrap`, `sinc`, `deg2rad`, `rad2deg`, `nextpow2`,
//! `searchsorted`, `bincount`). Added in v0.4.52.

use crate::{count_at, display_value, e, map1_keep_unit, num_at, room_for, style_entry, to_vec, yes_or_no, Value, R};
use std::collections::HashSet;
use std::sync::Arc;

pub(crate) const NAMES: &[&str] = &[
    "bincount", "choice", "circshift", "cummax", "cummin", "deg2rad", "intersect", "isin", "nextpow2", "rad2deg",
    "randperm", "roll", "searchsorted", "setdiff", "shuffle", "sinc", "union", "unwrap",
];

/// The elements of a vector or a list of texts, for comparing.
enum Items {
    Nums(Vec<f64>),
    Texts(Vec<Value>),
}

/// One key per value: `-0` is `0`, and `nan` equals nothing.
fn num_key(x: f64) -> Option<u64> {
    (!x.is_nan()).then(|| (x + 0.0).to_bits())
}

fn items(f: &str, v: &Value) -> R<Items> {
    match v {
        Value::Str(_) => Ok(Items::Texts(vec![v.clone()])),
        Value::List(l) if !l.is_empty() && l.iter().all(|v| matches!(v, Value::Str(_))) => Ok(Items::Texts(l.to_vec())),
        Value::List(l) if l.iter().any(|v| v.as_num().is_err()) => e(format!("{f}: a list of numbers or a list of texts, not a mixture")),
        Value::Dict(_) | Value::Record(_) | Value::Table(_) => e(format!("{f}: expected a vector or a list, found {}", v.type_name())),
        v => Ok(Items::Nums(to_vec(v)?)),
    }
}

fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        _ => "",
    }
}

fn two<'a>(f: &str, args: &'a [Value]) -> R<(&'a Value, &'a Value)> {
    match args {
        [a, b] => Ok((a, b)),
        _ => e(format!("{f}(a, b) takes two vectors or lists")),
    }
}

/// `isin(x, values)`: is each element of `x` one of `values`?
fn isin(args: &[Value]) -> R<Value> {
    let (x, values) = two("isin", args)?;
    let hits: Vec<bool> = match (items("isin", x)?, items("isin", values)?) {
        (Items::Nums(x), Items::Nums(values)) => {
            let set: HashSet<u64> = values.iter().filter_map(|v| num_key(*v)).collect();
            x.iter().map(|v| num_key(*v).is_some_and(|k| set.contains(&k))).collect()
        }
        (Items::Texts(x), Items::Texts(values)) => {
            let set: HashSet<&str> = values.iter().map(text).collect();
            x.iter().map(|v| set.contains(text(v))).collect()
        }
        (Items::Texts(x), Items::Nums(v)) if v.is_empty() => vec![false; x.len()],
        (Items::Nums(x), Items::Texts(_)) if x.is_empty() => Vec::new(),
        _ => return e("isin: one side has numbers and the other texts"),
    };
    Ok(match x {
        Value::Num(_) | Value::Str(_) | Value::Bool(_) => Value::Bool(hits[0]),
        Value::Mat(m) => {
            let data = hits.iter().map(|h| f64::from(u8::from(*h))).collect();
            Value::Mat(Arc::new(qu_core::matrix::Matrix::from_col_major(m.rows(), m.cols(), data).into_logical()))
        }
        _ => Value::Mask(hits),
    })
}

/// `union`, `intersect`, `setdiff`: each value once, in ascending order.
fn sets(f: &str, args: &[Value]) -> R<Value> {
    let (a, b) = two(f, args)?;
    match (items(f, a)?, items(f, b)?) {
        (Items::Nums(mut a), Items::Nums(b)) => {
            let other: HashSet<u64> = b.iter().filter_map(|v| num_key(*v)).collect();
            match f {
                "union" => a.extend(b),
                "intersect" => a.retain(|v| num_key(*v).is_some_and(|k| other.contains(&k))),
                _ => a.retain(|v| num_key(*v).is_none_or(|k| !other.contains(&k))),
            }
            a.sort_by(f64::total_cmp);
            a.dedup_by(|x, y| x == y);
            Ok(Value::Vec(Arc::new(a)))
        }
        (a, b) => {
            let texts = |v: Items| match v {
                Items::Texts(t) => Ok(t),
                Items::Nums(n) if n.is_empty() => Ok(Vec::new()),
                Items::Nums(_) => e(format!("{f}: one side has numbers and the other texts")),
            };
            let (mut a, b) = (texts(a)?, texts(b)?);
            match f {
                "union" => a.extend(b),
                "intersect" | "setdiff" => {
                    let other: HashSet<&str> = b.iter().map(text).collect();
                    a.retain(|v| other.contains(text(v)) == (f == "intersect"));
                }
                _ => unreachable!("not a set function: {f}"),
            }
            a.sort_by(|x, y| text(x).cmp(text(y)));
            a.dedup_by(|x, y| text(x) == text(y));
            Ok(Value::List(Arc::new(a)))
        }
    }
}

/// How many elements there are to put in another order.
fn count_of(f: &str, v: &Value) -> R<usize> {
    match v {
        Value::Vec(x) => Ok(x.len()),
        Value::Signal(x, ..) => Ok(x.len()),
        Value::Mask(x) => Ok(x.len()),
        Value::CVec(x) => Ok(x.len()),
        Value::List(x) => Ok(x.len()),
        Value::Mat(m) if m.rows() == 1 || m.cols() == 1 => Ok(m.rows() * m.cols()),
        Value::Mat(_) | Value::CMat(_) | Value::Table(_) => e(format!(
            "{f}: a {} has rows and columns -- for its rows take `p = randperm(nrow(X))`, then `X[p, :]` (and `y[p]` for what belongs to it)",
            v.type_name()
        )),
        v => e(format!("{f}: expected a vector or a list, found {}", v.type_name())),
    }
}

/// The elements at `at`, in that order.
fn pick(v: &Value, at: &[usize]) -> Value {
    match v {
        Value::Vec(x) => Value::Vec(Arc::new(at.iter().map(|&i| x[i]).collect())),
        Value::Signal(x, ..) => Value::Vec(Arc::new(at.iter().map(|&i| x[i]).collect())),
        Value::Mask(x) => Value::Mask(at.iter().map(|&i| x[i]).collect()),
        Value::CVec(x) => Value::CVec(Arc::new(at.iter().map(|&i| x[i]).collect())),
        Value::List(x) => Value::List(Arc::new(at.iter().map(|&i| x[i].clone()).collect())),
        Value::Mat(m) => Value::Vec(Arc::new(at.iter().map(|&i| m.as_slice()[i]).collect())),
        v => v.clone(),
    }
}

/// `k` of the numbers `0 .. n-1` without repetition, in random order.
fn draw_without(n: usize, k: usize, rnd: &mut dyn FnMut() -> f64) -> Vec<usize> {
    let mut all: Vec<usize> = (0..n).collect();
    for i in 0..k.min(n) {
        let j = i + ((rnd() * (n - i) as f64) as usize).min(n - i - 1);
        all.swap(i, j);
    }
    all.truncate(k);
    all
}

/// `choice(x, [k], [replace=true], [p=weights])`.
fn choice(args: &[Value], style: &[(String, Value)], rnd: &mut dyn FnMut() -> f64) -> R<Value> {
    let Some(x) = args.first() else {
        return e("choice(x, [k]) needs a vector or a list to choose from");
    };
    let whole: Value;
    // `choice(6)` is one of 0 .. 5, as in NumPy.
    let x = match x {
        Value::Num(_) => {
            let n = count_at(args, 0).unwrap_or(0);
            room_for("choice", n, 1)?;
            whole = Value::Vec(Arc::new((0..n).map(|i| i as f64).collect()));
            &whole
        }
        x => x,
    };
    let n = count_of("choice", x)?;
    let one = args.len() < 2;
    let k = count_at(args, 1).unwrap_or(1);
    room_for("choice", k, 1)?;
    let replace = match (args.get(2), style_entry(style, "replace").map(|(_, v)| v)) {
        (Some(_), Some(_)) => return e("choice: `replace` is given twice -- as argument 3 and by name"),
        (Some(v), None) | (None, Some(v)) => yes_or_no("choice", "replace", v)?,
        (None, None) => true,
    };
    if n == 0 && (one || k > 0) {
        return e("choice: there is nothing to choose from");
    }
    if !replace && k > n {
        return e(format!("choice: {k} of {n} elements need repetition -- leave out `replace=false`"));
    }
    let at = match style_entry(style, "p") {
        None if replace => (0..k).map(|_| ((rnd() * n as f64) as usize).min(n - 1)).collect(),
        None => draw_without(n, k, rnd),
        Some((_, p)) => {
            let mut p = to_vec(p)?;
            let total: f64 = p.iter().sum();
            if p.len() != n || p.iter().any(|w| !(*w >= 0.0)) || !(total > 0.0 && total.is_finite()) {
                return e(format!("choice: p= is one weight of 0 or more for each of the {n} elements, and not all of them 0"));
            }
            if !replace && p.iter().filter(|w| **w > 0.0).count() < k {
                return e(format!("choice: fewer than {k} elements have a weight above 0"));
            }
            let mut at = Vec::with_capacity(k);
            for _ in 0..k {
                let mut left = rnd() * p.iter().sum::<f64>();
                let last = p.iter().rposition(|w| *w > 0.0).unwrap_or(0);
                let i = p.iter().position(|w| {
                    left -= w;
                    *w > 0.0 && left < 0.0
                });
                let i = i.unwrap_or(last);
                at.push(i);
                if !replace {
                    p[i] = 0.0;
                }
            }
            at
        }
    };
    let out = pick(x, &at);
    Ok(match (&out, one) {
        (Value::Vec(v), true) => Value::Num(v[0]),
        (Value::List(v), true) => v[0].clone(),
        (Value::Mask(v), true) => Value::Bool(v[0]),
        (Value::CVec(v), true) => Value::Complex(v[0]),
        _ => out,
    })
}

/// `roll(x, k)`: every element `k` places on, the last ones come in front.
/// Of a matrix the rows, or with `axis = 1` the columns.
fn roll(f: &str, args: &[Value]) -> R<Value> {
    let Some(x) = args.first() else {
        return e(format!("{f}(x, k) needs a vector or a matrix and a number of places"));
    };
    let k = match num_at(args, 1) {
        Some(k) if k.fract() == 0.0 => k,
        Some(k) => return e(format!("{f}: k is a whole number of places, found {k}")),
        None if args.len() > 1 => 0.0, // told by `num_at`
        None => return e(format!("{f}(x, k): how many places? `{f}(x, 1)` puts the last element in front")),
    };
    let places = |n: usize| if n == 0 { 0 } else { k.rem_euclid(n as f64) as usize };
    if let Value::Mat(m) = x {
        let (r, c) = m.shape();
        let axis = match num_at(args, 2) {
            None if r == 1 => 1.0,
            None => 0.0,
            Some(a) if a == 0.0 || a == 1.0 => a,
            Some(a) => return e(format!("{f}: axis is 0 (the rows move) or 1 (the columns move), found {a}")),
        };
        let (kr, kc) = if axis == 0.0 { (places(r), 0) } else { (0, places(c)) };
        let old = m.as_slice();
        let mut out = vec![0.0; old.len()];
        for j in 0..c {
            for i in 0..r {
                out[(j + kc) % c * r + (i + kr) % r] = old[j * r + i];
            }
        }
        return Ok(Value::Mat(Arc::new(qu_core::matrix::Matrix::from_col_major(r, c, out))));
    }
    if num_at(args, 2).is_some_and(|a| a != 0.0) {
        return e(format!("{f}: a vector has only axis 0"));
    }
    let n = count_of(f, x)?;
    let k = places(n);
    let at: Vec<usize> = (0..n).map(|i| (i + n - k) % n).collect();
    let out = pick(x, &at);
    Ok(match (x, out) {
        (Value::Signal(_, fs, m), Value::Vec(v)) => Value::Signal(v, *fs, m.clone()),
        (_, out) => out,
    })
}

/// The largest (or smallest) value so far. As with `max`, `nan` stays `nan`.
fn running(f: &str, v: &Value) -> R<Value> {
    let max = f == "cummax";
    if matches!(v, Value::Mat(m) if m.rows() > 1 && m.cols() > 1) {
        return e(format!("{f}: give one row or column, for example `{f}(A[:, 0])`"));
    }
    let mut xs = to_vec(v)?;
    for i in 1..xs.len() {
        let (before, x) = (xs[i - 1], xs[i]);
        if before.is_nan() || (!x.is_nan() && if max { before > x } else { before < x }) {
            xs[i] = before;
        }
    }
    Ok(match v {
        Value::Num(_) | Value::Bool(_) => Value::Num(xs[0]),
        Value::Signal(_, fs, m) => Value::Signal(Arc::new(xs), *fs, Arc::new(m.without_cal())),
        Value::Mat(m) => Value::Mat(Arc::new(qu_core::matrix::Matrix::from_col_major(m.rows(), m.cols(), xs))),
        _ => Value::Vec(Arc::new(xs)),
    })
}

/// `unwrap(phase)`: takes out the jumps of a full turn (2 pi).
fn unwrap_phase(args: &[Value]) -> R<Value> {
    let v = &args[0];
    if matches!(v, Value::Mat(m) if m.rows() > 1 && m.cols() > 1) {
        return e("unwrap: give one row or column, for example `unwrap(A[:, 0])`");
    }
    let period = num_at(args, 1).unwrap_or(2.0 * std::f64::consts::PI);
    if !(period > 0.0 && period.is_finite()) {
        return e(format!("unwrap: the period is a number above 0, found {period}"));
    }
    let xs = to_vec(v)?;
    let mut out = xs.clone();
    let mut shift = 0.0;
    for i in 1..xs.len() {
        let step = xs[i] - xs[i - 1];
        // Exactly half a period keeps its sign, as in NumPy.
        let mut near = (step + period / 2.0).rem_euclid(period) - period / 2.0;
        if near == -period / 2.0 && step > 0.0 {
            near = period / 2.0;
        }
        if step.abs() >= period / 2.0 {
            shift += near - step;
        }
        out[i] = xs[i] + shift;
    }
    Ok(match v {
        Value::Num(_) => Value::Num(out[0]),
        Value::Signal(_, fs, m) => Value::Signal(Arc::new(out), *fs, Arc::new(m.without_cal())),
        Value::Mat(m) => Value::Mat(Arc::new(qu_core::matrix::Matrix::from_col_major(m.rows(), m.cols(), out))),
        _ => Value::Vec(Arc::new(out)),
    })
}

/// `searchsorted(edges, x, [side="left"])`: where `x` belongs in the
/// ascending `edges`.
fn searchsorted(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let (edges, x) = match args {
        [a, b] | [a, b, _] => (to_vec(a)?, b),
        _ => return e("searchsorted(edges, x) takes the ascending values and what to place among them"),
    };
    if edges.windows(2).any(|w| !(w[0] <= w[1])) {
        return e("searchsorted: the first argument is not in ascending order -- `sort` it first");
    }
    let side = args.get(2).or_else(|| style_entry(style, "side").map(|(_, v)| v)).map(display_value);
    let right = match side.as_deref() {
        None | Some("left") => false,
        Some("right") => true,
        Some(other) => return e(format!("searchsorted: side= is \"left\" or \"right\", found {other}")),
    };
    // `nan` belongs behind everything, as in `sort`.
    map1_keep_unit(x.clone(), move |x| edges.partition_point(|edge| x.is_nan() || if right { *edge <= x } else { *edge < x }) as f64)
}

/// `bincount(x)`: how often 0, 1, 2, ... occur in `x`.
fn bincount(args: &[Value]) -> R<Value> {
    let xs = to_vec(&args[0])?;
    if let Some(bad) = xs.iter().find(|x| !(**x >= 0.0 && x.fract() == 0.0 && **x < 1e9)) {
        return e(format!("bincount: counts whole numbers from 0 on, found {bad} -- `value_counts(x)` counts any values, `histogram(x, bins)` ranges"));
    }
    let n = xs.iter().fold(-1.0f64, |m, x| m.max(*x)) as i64 + 1;
    let n = (n.max(0) as usize).max(count_at(args, 1).unwrap_or(0));
    room_for("bincount", n, 1)?;
    let mut out = vec![0.0; n];
    for x in xs {
        out[x as usize] += 1.0;
    }
    Ok(Value::Vec(Arc::new(out)))
}

/// The most arguments each of them reads.
fn most_args(f: &str) -> usize {
    match f {
        "roll" | "circshift" | "choice" | "searchsorted" => 3,
        "isin" | "union" | "intersect" | "setdiff" | "randperm" | "unwrap" | "bincount" => 2,
        _ => 1,
    }
}

pub(crate) fn call(f: &str, args: &[Value], style: &[(String, Value)], rnd: &mut dyn FnMut() -> f64) -> R<Value> {
    let Some(x) = args.first() else {
        return e(format!("{f}: needs an argument -- `help(\"{f}\")` shows the call"));
    };
    let most = most_args(f);
    if args.len() > most {
        return e(format!("{f}: {} arguments given, it takes {}{most}", args.len(), if most == 1 { "" } else { "at most " }));
    }
    match f {
        "isin" => isin(args),
        "union" | "intersect" | "setdiff" => sets(f, args),
        "roll" | "circshift" => roll(f, args),
        "cummax" | "cummin" => running(f, x),
        "shuffle" => {
            let n = count_of(f, x)?;
            Ok(pick(x, &draw_without(n, n, rnd)))
        }
        "randperm" => {
            let n = count_at(args, 0).unwrap_or(0);
            let k = count_at(args, 1).unwrap_or(n);
            room_for("randperm", n, 1)?;
            if k > n {
                return e(format!("randperm: {k} different numbers below {n} do not exist"));
            }
            Ok(Value::Vec(Arc::new(draw_without(n, k, rnd).into_iter().map(|i| i as f64).collect())))
        }
        "choice" => choice(args, style, rnd),
        "unwrap" => unwrap_phase(args),
        "searchsorted" => searchsorted(args, style),
        "bincount" => bincount(args),
        "deg2rad" => map1_keep_unit(x.clone(), f64::to_radians),
        "rad2deg" => map1_keep_unit(x.clone(), f64::to_degrees),
        "sinc" => map1_keep_unit(x.clone(), |x| {
            let px = std::f64::consts::PI * x;
            if x == 0.0 { 1.0 } else { px.sin() / px }
        }),
        "nextpow2" => map1_keep_unit(x.clone(), |x| {
            let x = x.abs();
            if x == 0.0 {
                return 0.0;
            }
            // `log2` may miss a power of two by a rounding error, either way.
            let p = x.log2().ceil();
            if 2f64.powf(p - 1.0) >= x {
                p - 1.0
            } else if 2f64.powf(p) < x {
                p + 1.0
            } else {
                p
            }
        }),
        _ => e(format!("unknown function `{f}`")),
    }
}

#[cfg(test)]
mod tests {
    use crate::{display_value, Interp};

    fn say(src: &str) -> String {
        let mut it = Interp::new();
        match it.run(&format!("r = {src}")) {
            Ok(_) => display_value(it.get("r").unwrap()),
            Err(e) => format!("error: {}", e.msg),
        }
    }

    #[test]
    fn membership_and_sets() {
        for (call, answer) in [
            ("isin([1, 2, 3], [3, 1])", "[T, F, T]"),
            ("isin(2, [3, 1])", "false"),
            ("isin(\"b\", [\"a\", \"b\"])", "true"),
            ("isin([\"a\", \"x\"], [\"a\", \"b\"])", "[T, F]"),
            ("isin([1, 2; 3, 4], [2, 3])", "[0, 1; 1, 0]"),
            ("isin([1, 2], [])", "[F, F]"),
            ("isin([0, nan], [-0.0, nan])", "[T, F]"),
            ("[5, 6, 7][isin([5, 6, 7], [7, 5])]", "[5, 7]"),
            ("union([3, 1], [2, 3])", "[1, 2, 3]"),
            ("intersect([3, 1, 3], [2, 3])", "[3]"),
            ("setdiff([3, 1, 1, 5], [3])", "[1, 5]"),
            ("union([\"b\"], [\"a\", \"b\"])", "(\"a\", \"b\")"),
            ("setdiff([\"b\", \"a\"], [\"a\"])", "(\"b\")"),
            ("union([], [\"a\"])", "(\"a\")"),
            ("union([1 V], [2 V, 1 V])", "[1, 2] V"),
            ("isin([1 V, 2 V], [2 V])", "[F, T]"),
        ] {
            assert_eq!(say(call), answer, "{call}");
        }
        assert!(say("isin([1, 2], [\"a\"])").contains("one side has numbers and the other texts"));
        assert!(say("union([1], [\"a\"])").contains("one side has numbers and the other texts"));
    }

    #[test]
    fn rolling_and_running() {
        for (call, answer) in [
            ("roll([1, 2, 3, 4], 1)", "[4, 1, 2, 3]"),
            ("roll([1, 2, 3, 4], -1)", "[2, 3, 4, 1]"),
            ("circshift([1, 2, 3, 4], 5)", "[4, 1, 2, 3]"),
            ("roll([\"a\", \"b\", \"c\"], 1)", "(\"c\", \"a\", \"b\")"),
            ("roll([1, 2; 3, 4; 5, 6], 1)", "[5, 6; 1, 2; 3, 4]"),
            ("roll([1, 2, 3; 4, 5, 6], 1, axis=1)", "[3, 1, 2; 6, 4, 5]"),
            ("roll([], 3)", "[]"),
            ("roll([1 V, 2 V], 1)", "[2, 1] V"),
            ("cummax([1, 3, 2, 5, 4])", "[1, 3, 3, 5, 5]"),
            ("cummin([4, 5, 2, 3, 1])", "[4, 4, 2, 2, 1]"),
            ("cummax([1, nan, 5])", "[1, NaN, NaN]"),
            ("cummax([1 V, 3 V, 2 V])", "[1, 3, 3] V"),
        ] {
            assert_eq!(say(call), answer, "{call}");
        }
        assert!(say("roll([1, 2], 0.5)").contains("whole number of places"));
        assert!(say("roll([1, 2])").contains("how many places"));
        assert!(say("roll([1, 2], \"a\")").contains("is a number, found the text"));
    }

    #[test]
    fn random_order_keeps_every_element_and_the_seed() {
        for (call, answer) in [
            ("sort(shuffle(1 to 50, seed=3))", "sort(1 to 50)"),
            ("sort(randperm(50, seed=1))", "(0 to 49) + 0"),
            ("shuffle(1 to 9, seed=5)", "shuffle(1 to 9, seed=5)"),
            ("length(unique(randperm(100, 7)))", "7"),
            ("length(unique(choice(1 to 100, 100, replace=false)))", "100"),
            ("length(choice([1, 2, 3], 10))", "10"),
            ("choice([4, 4, 4])", "4"),
            ("choice([\"a\"], 2)", "[\"a\", \"a\"]"),
            ("choice([1, 2, 3], 5, p=[0, 1, 0])", "[2, 2, 2, 2, 2]"),
            ("sort(choice([1, 2, 3], 2, p=[0, 1, 5], replace=false))", "[2, 3]"),
            ("max(choice(3, 100)) <= 2", "true"),
        ] {
            assert_eq!(say(call), say(answer), "{call}");
        }
        assert_ne!(say("shuffle(1 to 50, seed=1)"), say("shuffle(1 to 50, seed=2)"));
        assert!(say("choice([1, 2], 3, replace=false)").contains("need repetition"));
        assert!(say("choice([])").contains("nothing to choose from"));
        assert!(say("randperm(3, 5)").contains("do not exist"));
        assert!(say("shuffle([1, 2; 3, 4])").contains("randperm(nrow(X))"));
        // Every place is as likely as any other.
        let counts = say("bincount(map(1 to 6000, k => randperm(3)[0]))");
        let counts: Vec<f64> = counts.trim_matches(['[', ']']).split(", ").map(|x| x.parse().unwrap()).collect();
        assert!(counts.iter().all(|c| (c - 2000.0).abs() < 200.0), "{counts:?}");
    }

    #[test]
    fn small_numeric_ones() {
        for (call, answer) in [
            ("deg2rad(180) == pi", "true"),
            ("rad2deg([0, pi])", "[0, 180]"),
            ("sinc([0, 0.5, 1]) - [1, 2 / pi, 0] < 1e-15", "[T, T, T]"),
            ("nextpow2([1, 2, 3, 1000, 1024, 1025, 0])", "[0, 1, 2, 10, 10, 11, 0]"),
            ("nextpow2(2^29)", "29"),
            ("nextpow2([2^50 + 1, 2^50, 1024.0000000000002])", "[51, 50, 11]"),
            ("searchsorted([1, 2, 3], [nan, 1])", "[3, 0]"),
            ("unwrap([0, 170, -170; 10, 20, 30][0:0, :], 360)", "[0, 170, 190]"),
            ("round(unwrap([0, 3, -3, -0.5]), 4)", "[0, 3, 3.2832, 5.7832]"),
            ("unwrap([0, 170, -170, 10], 360)", "[0, 170, 190, 370]"),
            ("searchsorted([1, 2, 3], [0, 2, 2.5, 9])", "[0, 1, 2, 3]"),
            ("searchsorted([1, 2, 3], 2, side=\"right\")", "2"),
            ("bincount([0, 1, 1, 4])", "[1, 2, 0, 0, 1]"),
            ("bincount([1], 3)", "[0, 1, 0]"),
        ] {
            assert_eq!(say(call), answer, "{call}");
        }
        assert!(say("searchsorted([3, 1], 2)").contains("ascending"));
        assert!(say("bincount([0.5])").contains("whole numbers from 0 on"));
        assert!(say("unwrap([0, 3; -3, 0])").contains("one row or column"));
    }

    #[test]
    fn no_argument_is_dropped() {
        for call in ["shuffle([1, 2], 3)", "deg2rad(1, 2)", "nextpow2(3, 4)", "cummax([1, 2], 1)", "randperm(5, 2, 1)", "unwrap([1, 2], 3, 4)", "choice([1, 2], 1, true, [1, 2])"] {
            assert!(say(call).contains("arguments given"), "{call}: {}", say(call));
        }
        assert!(say("choice([1, 2], 3, false)").contains("need repetition"));
        assert_eq!(say("length(unique(choice(1 to 9, 9, false)))"), "9");
        assert!(say("choice([1, 2], 3, \"no\")").contains("true or false"));
    }

    #[test]
    fn a_size_beyond_the_memory_is_an_error() {
        for call in ["randperm(1e13)", "bincount([1], 1e13)", "choice(3, 1e13)", "choice(1e13, 2)"] {
            assert!(say(call).contains("not enough memory"), "{call}: {}", say(call));
        }
    }
}
