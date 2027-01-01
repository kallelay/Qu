//! Statistical tests: `ttest`, `anova`, `compare_groups`, `ranksum`,
//! `signrank`, `kruskal`, `kstest`, `shapiro`, `levene`, `chi2test`,
//! `fisher_exact`, `corr_test`, `adjust_p` and `bootstrap`.
//!
//! One line for the common case (`ttest(a, b).p`), named options for the rest,
//! and the same words everywhere: `tail=`, `alpha=`, `group=`. Each answer is
//! a record that names the test that was made, so a default such as Welch's
//! correction can be seen. The numbers come from `hypothesis_math.rs`.
//!
//! A missing value is an error, not a row left out in silence: it changes `n`,
//! and with it the answer.

use crate::distributions::{norm_cdf, norm_inv, t_inv};
use crate::hypothesis_math::{self as math, Tail};
use crate::table::{Column, Table};
use crate::unit_ops::{kelvin_per_step, split, wrap};
use crate::{arg_all, collections, e, fmt_num, style_count, style_entry, style_num, style_str, to_vec, EvalError, Interp, Rng, UnitTag, Value, R};
use std::sync::Arc;

pub(crate) const NAMES: &[&str] = &[
    "ttest", "anova", "compare_groups", "ranksum", "signrank", "kruskal", "kstest", "shapiro", "levene", "chi2test",
    "fisher_exact", "corr_test", "adjust_p", "bootstrap",
];

/// Values with a unit: these fields of the answer have it, too.
pub(crate) const UNIT_FIELDS: &[&str] = &["mean", "means", "median", "medians", "spreads", "difference", "low", "high"];
/// These take values with a unit, all in the same one.
pub(crate) const WITH_UNIT: &[&str] =
    &["ttest", "anova", "compare_groups", "ranksum", "signrank", "kruskal", "levene", "shapiro", "kstest"];

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Record(Arc::new(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

fn num(v: f64) -> Value {
    Value::Num(v)
}

fn vector(v: Vec<f64>) -> Value {
    Value::Vec(Arc::new(v))
}

fn text(v: &str) -> Value {
    Value::Str(v.to_string().into())
}

fn mean(x: &[f64]) -> f64 {
    let m = x.iter().sum::<f64>() / x.len() as f64;
    // A second pass takes off the rounding of the first.
    m + x.iter().map(|v| v - m).sum::<f64>() / x.len() as f64
}

/// The sum of the squared distances from the mean.
fn squares(x: &[f64]) -> f64 {
    let m = mean(x);
    x.iter().map(|v| (v - m) * (v - m)).sum()
}

/// Very large or very small values are brought near 1, or their squares would
/// not fit into a number. The answer is what one of them was: an exact power
/// of two, so nothing is rounded.
fn rescaled(data: &mut [Vec<f64>], mu: f64) -> f64 {
    let top = data.iter().flatten().fold(mu.abs(), |s, v| s.max(v.abs()));
    if top == 0.0 || (1e-60..1e60).contains(&top) {
        return 1.0;
    }
    let one = 2f64.powi((top.log2().floor() as i32).clamp(-1000, 1000));
    data.iter_mut().flatten().for_each(|v| *v /= one);
    one
}

fn median(x: &[f64]) -> f64 {
    let mut s = x.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

/// No more spread than the rounding of the numbers themselves.
fn flat(spread: f64, n: f64, size: f64) -> bool {
    (spread / n).sqrt() <= 1e-14 * size.abs()
}

/// The values of one sample; a missing one is named.
fn sample(f: &str, what: &str, v: &Value, least: usize) -> R<Vec<f64>> {
    // + 0.0: -0 and 0 are the same value, but a sort takes them for two.
    let x: Vec<f64> = to_vec(v).map_err(|err| EvalError { msg: format!("{f}: {what}: {}", err.msg) })?.into_iter().map(|v| v + 0.0).collect();
    if let Some(i) = x.iter().position(|v| !v.is_finite()) {
        let kind = if x[i].is_nan() { "missing (nan)" } else { "infinite" };
        return e(format!("{f}: {what} has a value that is {kind} at place {i} -- take the good ones: `x[isfinite(x)]`"));
    }
    if x.len() < least {
        return e(format!("{f}: {what} has {} value{}, it needs {least} or more", x.len(), if x.len() == 1 { "" } else { "s" }));
    }
    Ok(x)
}

fn tail_of(f: &str, style: &[(String, Value)]) -> R<Tail> {
    match style_str(style, "tail").as_deref() {
        None | Some("both") | Some("two-sided") => Ok(Tail::Both),
        Some("greater") | Some("right") => Ok(Tail::Greater),
        Some("less") | Some("left") => Ok(Tail::Less),
        Some(other) => e(format!("{f}: tail=\"{other}\" is not known -- \"both\", \"greater\" or \"less\"")),
    }
}

fn alpha_of(f: &str, style: &[(String, Value)]) -> R<f64> {
    let a = style_num(style, "alpha").unwrap_or(0.05);
    if a > 0.0 && a < 1.0 {
        Ok(a)
    } else {
        e(format!("{f}: alpha={} must be between 0 and 1, for example 0.05", fmt_num(a)))
    }
}

fn flag(style: &[(String, Value)], key: &str, default: bool) -> bool {
    style_num(style, key).map_or(default, |v| v != 0.0)
}

/// `mu=`: with a unit only if the values have one (`test_with_unit` has taken
/// it off then).
fn compare_with(f: &str, style: &[(String, Value)]) -> R<f64> {
    let mu = match style_entry(style, "mu") {
        None | Some((_, Value::Nothing)) => return Ok(0.0),
        Some((_, v @ (Value::Unit(..) | Value::Quantity(..)))) => {
            return e(format!("{f}: mu={} has a unit, but the values have none", crate::display_value(v)));
        }
        Some((_, v)) => v.as_num().map_err(|_| EvalError { msg: format!("{f}: `mu=` is a number, found {}", crate::found(v)) })?,
    };
    if !mu.is_finite() {
        return e(format!("{f}: mu={} is no number to compare with", fmt_num(mu)));
    }
    Ok(mu)
}

/// `method=` of the rank tests: may the distribution be counted?
fn counted(f: &str, style: &[(String, Value)], fits: bool, limit: &str) -> R<bool> {
    match style_str(style, "method").as_deref() {
        None | Some("auto") => Ok(fits),
        Some("exact") if fits => Ok(true),
        Some("exact") => e(format!("{f}: method=\"exact\" is for {limit}")),
        Some("normal") => Ok(false),
        Some(other) => e(format!("{f}: method=\"{other}\" is not known -- \"auto\", \"exact\" or \"normal\"")),
    }
}

/// The groups of `anova(a, b, c)`, `anova(values, group=labels)`, of a matrix
/// or a table with a column for each group, or of a list.
fn groups(f: &str, args: &[Value], style: &[(String, Value)], least: usize) -> R<(Vec<Value>, Vec<Vec<f64>>)> {
    let all = arg_all(args);
    let given = style_entry(style, "group").map(|(_, v)| v.clone());
    let (names, parts): (Vec<Value>, Vec<Value>) = match (given, all) {
        (Some(labels), [values]) => return by_label(f, values, &labels, least),
        (Some(_), _) => return e(format!("{f}: with group= there is one vector of values: `{f}(values, group=labels)`")),
        (None, [Value::Mat(m)]) => (0..m.cols())
            .map(|c| (num(c as f64), vector((0..m.rows()).map(|r| m.get(r, c).unwrap_or(f64::NAN)).collect())))
            .unzip(),
        (None, [Value::Table(t)]) => {
            let mut out = (Vec::new(), Vec::new());
            for name in t.column_names() {
                match t.col(name) {
                    Some(Column::Num(v)) => {
                        out.0.push(text(name));
                        out.1.push(vector(v.to_vec()));
                    }
                    _ => {
                        return e(format!(
                            "{f}: the column `{name}` holds text. A column for each group is `{f}(t.select(\"a\", \"b\"))`, one column with the names of the groups is `{f}(t.value, group=t.{name})`"
                        ))
                    }
                }
            }
            out
        }
        (None, [Value::List(l)]) => l.iter().enumerate().map(|(i, v)| (num(i as f64), v.clone())).unzip(),
        (None, all) => {
            if let Some(Value::List(l)) = all.get(1) {
                if matches!(l.first(), Some(Value::Str(_))) {
                    return e(format!("{f}: the second argument is text -- names of groups are written `{f}(values, group=names)`"));
                }
            }
            all.iter().enumerate().map(|(i, v)| (num(i as f64), v.clone())).unzip()
        }
    };
    if parts.len() < 2 {
        return e(format!("{f} compares groups: `{f}(a, b, c)`, `{f}(values, group=names)`, or a matrix or table with a column for each"));
    }
    let data = parts
        .iter()
        .zip(&names)
        .map(|(v, n)| sample(f, &format!("group {}", crate::display_value(n)), v, least))
        .collect::<R<Vec<_>>>()?;
    Ok((names, data))
}

fn by_label(f: &str, values: &Value, labels: &Value, least: usize) -> R<(Vec<Value>, Vec<Vec<f64>>)> {
    let x = sample(f, "the vector of values", values, 1)?;
    let mut names: Vec<Value> = Vec::new();
    let which: Vec<usize> = if let Value::List(l) = labels {
        let words = l
            .iter()
            .map(|v| if let Value::Str(s) = v { Ok(s.to_string()) } else { e(format!("{f}: group= holds {}, not text or numbers", v.type_name())) })
            .collect::<R<Vec<String>>>()?;
        let mut kinds = words.clone();
        kinds.sort();
        kinds.dedup();
        names.extend(kinds.iter().map(|k| text(k)));
        words.iter().map(|w| kinds.binary_search(w).unwrap_or(0)).collect()
    } else {
        let codes = sample(f, "group=", labels, 1)?;
        let mut kinds = codes.clone();
        kinds.sort_by(f64::total_cmp);
        kinds.dedup();
        names.extend(kinds.iter().map(|&k| num(k)));
        codes.iter().map(|c| kinds.partition_point(|k| k < c)).collect()
    };
    if which.len() != x.len() {
        return e(format!("{f}: {} values, but group= has {} names", x.len(), which.len()));
    }
    let mut data = vec![Vec::new(); names.len()];
    for (v, g) in x.iter().zip(which) {
        data[g].push(*v);
    }
    if data.len() < 2 {
        return e(format!("{f}: group= names only one group"));
    }
    if let Some(g) = data.iter().position(|d| d.len() < least) {
        return e(format!("{f}: group {} has {} value, it needs {least} or more", crate::display_value(&names[g]), data[g].len()));
    }
    Ok((names, data))
}

fn names_value(names: Vec<Value>) -> Value {
    Value::List(Arc::new(names))
}

pub(crate) fn call(interp: &mut Interp, f: &str, args: &[Value], seed: Option<u64>, style: &[(String, Value)]) -> R<Value> {
    match f {
        "ttest" => ttest(args, style),
        "anova" => anova(args, style),
        "compare_groups" => compare_groups(args, style),
        "ranksum" => ranksum(args, style),
        "signrank" => signrank(args, style),
        "kruskal" => kruskal(args, style),
        "kstest" => kstest(interp, args, style),
        "shapiro" => shapiro(args, style),
        "levene" => levene(args, style),
        "chi2test" => chi2test(interp, args, style),
        "fisher_exact" => fisher_exact(args, style),
        "corr_test" => corr_test(args, style),
        "adjust_p" => adjust_p(args, style),
        _ => bootstrap(interp, args, seed, style),
    }
}

/// `mean +- t * error`, open on one side for a one-sided test.
fn limits(value: f64, error: f64, nu: f64, alpha: f64, tail: Tail) -> (f64, f64) {
    match tail {
        Tail::Both => {
            let w = -t_inv(alpha / 2.0, nu) * error;
            (value - w, value + w)
        }
        Tail::Greater => (value + t_inv(alpha, nu) * error, f64::INFINITY),
        Tail::Less => (f64::NEG_INFINITY, value - t_inv(alpha, nu) * error),
    }
}

fn ttest(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "ttest";
    let all = arg_all(args);
    let (tail, alpha) = (tail_of(f, style)?, alpha_of(f, style)?);
    let mu = compare_with(f, style)?;
    let paired = flag(style, "paired", false);
    let equal = style_entry(style, "equal_var").is_some() && flag(style, "equal_var", false);
    if all.is_empty() || all.len() > 2 {
        return e(format!("{f}(x, mu=0) compares a mean with a number, {f}(x, y) two means; for more groups there is `anova`"));
    }
    let x = sample(f, "x", &all[0], 2)?;
    let y = all.get(1).map(|v| sample(f, "y", v, 2)).transpose()?;
    if y.is_none() && (paired || equal) {
        return e(format!("{f}: paired= and equal_var= are for two samples"));
    }
    if paired && equal {
        return e(format!("{f}: equal_var= has no meaning for pairs, only their differences count"));
    }
    let two = y.is_some();
    let mut both = vec![x, y.unwrap_or_default()];
    let one = rescaled(&mut both, mu);
    let mu = mu / one;
    let (x, y) = (&both[0], two.then_some(&both[1]));
    if let (Some(y), false) = (y, paired) {
        let (n, m) = (x.len() as f64, y.len() as f64);
        let (mx, my) = (mean(x), mean(y));
        let (sx, sy) = (squares(x), squares(y));
        if flat(sx + sy, n + m, mx.abs().max(my.abs())) {
            return e(format!("{f}: neither sample has any spread, so there is nothing to compare the difference with"));
        }
        let pooled = (sx + sy) / (n + m - 2.0);
        let (error, nu) = if equal {
            ((pooled * (1.0 / n + 1.0 / m)).sqrt(), n + m - 2.0)
        } else {
            let (a, b) = (sx / (n - 1.0) / n, sy / (m - 1.0) / m);
            ((a + b).sqrt(), (a + b) * (a + b) / (a * a / (n - 1.0) + b * b / (m - 1.0)))
        };
        let gap = mx - my;
        let t = (gap - mu) / error;
        let p = math::t_p(t, nu, tail);
        let (low, high) = limits(gap, error, nu, alpha, tail);
        return Ok(record(vec![
            ("test", text(if equal { "two-sample t-test, equal variances" } else { "Welch t-test" })),
            ("p", num(p)),
            ("significant", Value::Bool(p < alpha)),
            ("t", num(t)),
            ("df", num(nu)),
            ("difference", num(gap * one)),
            ("low", num(low * one)),
            ("high", num(high * one)),
            ("means", vector(vec![mx * one, my * one])),
            ("effect", num((gap - mu) / pooled.sqrt())),
            ("n", vector(vec![n, m])),
        ]));
    }
    let (d, name) = match y {
        Some(y) => {
            if y.len() != x.len() {
                return e(format!("{f}: pairs need as many values in y ({}) as in x ({})", y.len(), x.len()));
            }
            (x.iter().zip(y).map(|(a, b)| a - b).collect::<Vec<f64>>(), "paired t-test")
        }
        None => (x.clone(), "one-sample t-test"),
    };
    let n = d.len() as f64;
    let m = mean(&d);
    let size = both.iter().flatten().fold(0.0f64, |s, v| s.max(v.abs()));
    let ss = squares(&d);
    if flat(ss, n, size) {
        return e(format!("{f}: {} -- there is no spread to compare the mean with", if two { "all differences are equal" } else { "all values are equal" }));
    }
    let sd = (ss / (n - 1.0)).sqrt();
    let error = sd / n.sqrt();
    let t = (m - mu) / error;
    let p = math::t_p(t, n - 1.0, tail);
    let (low, high) = limits(m, error, n - 1.0, alpha, tail);
    Ok(record(vec![
        ("test", text(name)),
        ("p", num(p)),
        ("significant", Value::Bool(p < alpha)),
        ("t", num(t)),
        ("df", num(n - 1.0)),
        (if two { "difference" } else { "mean" }, num(m * one)),
        ("low", num(low * one)),
        ("high", num(high * one)),
        ("effect", num((m - mu) / sd)),
        ("n", num(n)),
    ]))
}

/// `F`, its two degrees of freedom and eta squared for groups with one spread.
fn between(data: &[Vec<f64>]) -> (f64, f64, f64, f64) {
    let n: f64 = data.iter().map(|d| d.len() as f64).sum();
    let k = data.len() as f64;
    let means: Vec<f64> = data.iter().map(|d| mean(d)).collect();
    let grand = data.iter().zip(&means).map(|(d, m)| d.len() as f64 * m).sum::<f64>() / n;
    let among: f64 = data.iter().zip(&means).map(|(d, m)| d.len() as f64 * (m - grand) * (m - grand)).sum();
    let within: f64 = data.iter().map(|d| squares(d)).sum();
    ((among / (k - 1.0)) / (within / (n - k)), k - 1.0, n - k, among / (among + within))
}

fn no_spread(f: &str, data: &[Vec<f64>], each: bool) -> R<()> {
    let size = data.iter().flatten().fold(0.0f64, |s, v| s.max(v.abs()));
    let bare = |d: &Vec<f64>| flat(squares(d), d.len() as f64, size);
    if data.iter().all(bare) {
        return e(format!("{f}: no group has any spread, so there is nothing to compare the differences with"));
    }
    if each && data.iter().any(bare) {
        return e(format!("{f}: with equal_var=false each group needs a spread of its own, and one has none"));
    }
    Ok(())
}

fn anova(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "anova";
    let equal = flag(style, "equal_var", true);
    let alpha = alpha_of(f, style)?;
    let (names, mut data) = groups(f, args, style, if equal { 1 } else { 2 })?;
    let one = rescaled(&mut data, 0.0);
    if data.iter().all(|d| d.len() < 2) {
        return e(format!("{f}: every group has only one value, so there is no spread within them"));
    }
    no_spread(f, &data, !equal)?;
    let (mut stat, d1, mut d2, eta) = between(&data);
    if !equal {
        // Welch (1951)
        let w: Vec<f64> = data.iter().map(|d| d.len() as f64 * (d.len() as f64 - 1.0) / squares(d)).collect();
        let sum: f64 = w.iter().sum();
        let grand = w.iter().zip(&data).map(|(w, d)| w * mean(d)).sum::<f64>() / sum;
        let k = data.len() as f64;
        let rest: f64 = w.iter().zip(&data).map(|(w, d)| (1.0 - w / sum).powi(2) / (d.len() as f64 - 1.0)).sum();
        let top = w.iter().zip(&data).map(|(w, d)| w * (mean(d) - grand).powi(2)).sum::<f64>() / (k - 1.0);
        stat = top / (1.0 + 2.0 * (k - 2.0) / (k * k - 1.0) * rest);
        d2 = (k * k - 1.0) / (3.0 * rest);
    }
    let p = math::f_above(stat, d1, d2);
    Ok(record(vec![
        ("test", text(if equal { "one-way analysis of variance" } else { "Welch analysis of variance" })),
        ("p", num(p)),
        ("significant", Value::Bool(p < alpha)),
        ("f", num(stat)),
        ("df", vector(vec![d1, d2])),
        ("effect", num(eta)),
        ("means", vector(data.iter().map(|d| mean(d) * one).collect())),
        ("groups", names_value(names)),
        ("n", vector(data.iter().map(|d| d.len() as f64).collect())),
    ]))
}

fn compare_groups(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "compare_groups";
    let equal = flag(style, "equal_var", true);
    let alpha = alpha_of(f, style)?;
    let method = style_str(style, "method").unwrap_or_else(|| "tukey".into());
    if !["tukey", "holm", "bonferroni", "none"].contains(&method.as_str()) {
        return e(format!("{f}: method=\"{method}\" is not known -- \"tukey\", \"holm\", \"bonferroni\" or \"none\""));
    }
    let (names, mut data) = groups(f, args, style, 2)?;
    let one_was = rescaled(&mut data, 0.0);
    no_spread(f, &data, !equal)?;
    let k = data.len();
    let n: f64 = data.iter().map(|d| d.len() as f64).sum();
    let pooled = data.iter().map(|d| squares(d)).sum::<f64>() / (n - k as f64);
    let pairs = (k * (k - 1) / 2) as f64;
    let shared = (equal && method == "tukey").then(|| math::tukey_limit(alpha, k as f64, n - k as f64));
    let label = |i: usize| match &names[i] {
        Value::Str(s) => s.to_string(),
        v => crate::display_value(v),
    };
    let (mut one, mut two) = (Vec::new(), Vec::new());
    let (mut gaps, mut lows, mut highs, mut ps) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..k {
        for j in i + 1..k {
            let (a, b) = (&data[i], &data[j]);
            let (na, nb) = (a.len() as f64, b.len() as f64);
            let gap = mean(a) - mean(b);
            let (error, nu) = if equal {
                ((pooled * (1.0 / na + 1.0 / nb)).sqrt(), n - k as f64)
            } else {
                let (u, v) = (squares(a) / (na - 1.0) / na, squares(b) / (nb - 1.0) / nb);
                ((u + v).sqrt(), (u + v) * (u + v) / (u * u / (na - 1.0) + v * v / (nb - 1.0)))
            };
            let t = gap / error;
            let (p, w) = if method == "tukey" {
                let root = std::f64::consts::SQRT_2;
                let q = shared.unwrap_or_else(|| math::tukey_limit(alpha, k as f64, nu));
                (math::tukey_above(t.abs() * root, k as f64, nu), q / root)
            } else {
                // The limits of all pairs together: Bonferroni, for Holm too.
                let share = if method == "none" { alpha } else { alpha / pairs };
                (math::t_p(t, nu, Tail::Both), -t_inv(share / 2.0, nu))
            };
            one.push(label(i));
            two.push(label(j));
            gaps.push(gap * one_was);
            lows.push((gap - w * error) * one_was);
            highs.push((gap + w * error) * one_was);
            ps.push(p);
        }
    }
    let ps = match method.as_str() {
        "holm" | "bonferroni" => adjusted(&ps, &method),
        _ => ps,
    };
    let table = Table::from_columns(vec![
        ("a".into(), Column::Str(one)),
        ("b".into(), Column::Str(two)),
        ("difference".into(), Column::Num(gaps.into())),
        ("low".into(), Column::Num(lows.into())),
        ("high".into(), Column::Num(highs.into())),
        ("p".into(), Column::Num(ps.into())),
    ])
    .map_err(|msg| EvalError { msg })?;
    Ok(Value::Table(Arc::new(table)))
}

fn ranksum(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "ranksum";
    let all = arg_all(args);
    let (tail, alpha) = (tail_of(f, style)?, alpha_of(f, style)?);
    let [x, y] = all else {
        return e(format!("{f}(x, y) compares two samples; for more there is `kruskal`, for pairs `signrank`"));
    };
    let (x, y) = (sample(f, "x", x, 1)?, sample(f, "y", y, 1)?);
    let (m, n) = (x.len(), y.len());
    let both: Vec<f64> = x.iter().chain(&y).copied().collect();
    let (ranks, ties) = math::ranks2(&both);
    if ties.len() == 1 {
        return e(format!("{f}: all values are equal"));
    }
    let exact = counted(f, style, m + n <= math::RANKSUM_EXACT, "100 values or fewer in both samples")?;
    let (mf, nf) = (m as f64, n as f64);
    let u = ranks[..m].iter().sum::<usize>() as f64 / 2.0 - mf * (mf + 1.0) / 2.0;
    let p = if exact {
        math::ranksum_exact(&ranks, m, tail)
    } else {
        let all = mf + nf;
        let var = mf * nf / 12.0 * ((all + 1.0) - math::tie_sum(&ties) / (all * (all - 1.0)));
        math::z_p(toward(u - mf * nf / 2.0, tail) / var.sqrt(), tail)
    };
    let mut gaps = Vec::new();
    if m.saturating_mul(n) <= 4_000_000 {
        gaps = x.iter().flat_map(|a| y.iter().map(move |b| a - b)).collect();
    }
    let mut out = vec![
        ("test", text(if exact { "Mann-Whitney rank sum test, exact" } else { "Mann-Whitney rank sum test, normal approximation" })),
        ("p", num(p)),
        ("significant", Value::Bool(p < alpha)),
        ("u", num(u)),
    ];
    if !gaps.is_empty() {
        out.push(("difference", num(median(&gaps))));
    }
    out.push(("medians", vector(vec![median(&x), median(&y)])));
    out.push(("effect", num(u / (mf * nf))));
    out.push(("n", vector(vec![mf, nf])));
    Ok(record(out))
}

/// The continuity correction: half a step toward the mean, never past it.
fn toward(gap: f64, tail: Tail) -> f64 {
    match tail {
        Tail::Both => gap.signum() * (gap.abs() - 0.5).max(0.0),
        Tail::Greater => gap - 0.5,
        Tail::Less => gap + 0.5,
    }
}

fn signrank(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "signrank";
    let all = arg_all(args);
    let (tail, alpha) = (tail_of(f, style)?, alpha_of(f, style)?);
    let mu = compare_with(f, style)?;
    if all.is_empty() || all.len() > 2 {
        return e(format!("{f}(x, y) compares pairs, {f}(x, mu=0) the middle of x with a number"));
    }
    let x = sample(f, "x", &all[0], 1)?;
    let d: Vec<f64> = match all.get(1) {
        Some(y) => {
            let y = sample(f, "y", y, 1)?;
            if y.len() != x.len() {
                return e(format!("{f}: pairs need as many values in y ({}) as in x ({}); `ranksum` compares samples without pairs", y.len(), x.len()));
            }
            x.iter().zip(&y).map(|(a, b)| a - b - mu).collect()
        }
        None => x.iter().map(|a| a - mu).collect(),
    };
    // Rows without a difference say nothing about its sign (Wilcoxon 1945).
    let kept: Vec<f64> = d.iter().copied().filter(|v| *v != 0.0).collect();
    if kept.is_empty() {
        return e(format!("{f}: all differences are 0"));
    }
    let n = kept.len();
    let sizes: Vec<f64> = kept.iter().map(|v| v.abs()).collect();
    let (ranks, ties) = math::ranks2(&sizes);
    let plus: usize = ranks.iter().zip(&kept).filter(|(_, v)| **v > 0.0).map(|(r, _)| r).sum();
    let exact = counted(f, style, n <= math::SIGNRANK_EXACT, "200 pairs or fewer")?;
    let nf = n as f64;
    let w = plus as f64 / 2.0;
    let whole = nf * (nf + 1.0) / 2.0;
    let p = if exact {
        math::signrank_exact(&ranks, plus, tail)
    } else {
        let var = nf * (nf + 1.0) * (2.0 * nf + 1.0) / 24.0 - math::tie_sum(&ties) / 48.0;
        math::z_p(toward(w - whole / 2.0, tail) / var.sqrt(), tail)
    };
    let mut middle = None;
    if d.len() <= 3000 {
        let back: Vec<f64> = d.iter().map(|v| v + mu).collect();
        let walsh: Vec<f64> = (0..back.len()).flat_map(|i| (i..back.len()).map(move |j| (i, j))).map(|(i, j)| 0.5 * (back[i] + back[j])).collect();
        middle = Some(median(&walsh));
    }
    let mut out = vec![
        ("test", text(if exact { "Wilcoxon signed rank test, exact" } else { "Wilcoxon signed rank test, normal approximation" })),
        ("p", num(p)),
        ("significant", Value::Bool(p < alpha)),
        ("w", num(w)),
    ];
    if let Some(m) = middle {
        out.push((if all.len() == 2 { "difference" } else { "median" }, num(m)));
    }
    out.push(("effect", num(2.0 * w / whole - 1.0)));
    out.push(("n", num(nf)));
    out.push(("zeros", num((d.len() - n) as f64)));
    Ok(record(out))
}

fn kruskal(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "kruskal";
    let alpha = alpha_of(f, style)?;
    let (names, data) = groups(f, args, style, 1)?;
    let all: Vec<f64> = data.iter().flatten().copied().collect();
    let (ranks, ties) = math::ranks2(&all);
    if ties.len() == 1 {
        return e(format!("{f}: all values are equal"));
    }
    let n = all.len() as f64;
    let (mut at, mut sum) = (0, 0.0);
    for d in &data {
        let r = ranks[at..at + d.len()].iter().sum::<usize>() as f64 / 2.0;
        sum += r * r / d.len() as f64;
        at += d.len();
    }
    let h = (12.0 / (n * (n + 1.0)) * sum - 3.0 * (n + 1.0)) / (1.0 - math::tie_sum(&ties) / (n * n * n - n));
    let nu = data.len() as f64 - 1.0;
    let p = math::chi2_above(h, nu);
    Ok(record(vec![
        ("test", text("Kruskal-Wallis rank test")),
        ("p", num(p)),
        ("significant", Value::Bool(p < alpha)),
        ("h", num(h)),
        ("df", num(nu)),
        ("effect", num(h / (n - 1.0))),
        ("medians", vector(data.iter().map(|d| median(d)).collect())),
        ("groups", names_value(names)),
        ("n", vector(data.iter().map(|d| d.len() as f64).collect())),
    ]))
}

fn kstest(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "kstest";
    let all = arg_all(args);
    let (tail, alpha) = (tail_of(f, style)?, alpha_of(f, style)?);
    let [first, second] = all else {
        return e(format!(
            "{f}(x, y) compares two samples, {f}(x, v => normcdf(v, 5, 2)) a sample with a distribution; whether x is normal at all is a question for `shapiro(x)`"
        ));
    };
    // Against a distribution x may have a unit: the function gets it, too.
    let (first, tag) = split(first.clone());
    let x = sample(f, "x", &first, 1)?;
    if !collections::is_callable_arg(interp, Some(second)) {
        let y = sample(f, "y", second, 1)?;
        let (d, p, exact) = math::ks_two(&x, &y, tail);
        return Ok(record(vec![
            ("test", text(if exact { "two-sample Kolmogorov-Smirnov test, exact" } else { "two-sample Kolmogorov-Smirnov test, approximation" })),
            ("p", num(p)),
            ("significant", Value::Bool(p < alpha)),
            ("d", num(d)),
            ("n", vector(vec![x.len() as f64, y.len() as f64])),
        ]));
    }
    let cdf = collections::callable_arg(interp, all, 1, f, "used as a distribution")?;
    let mut sorted = x.clone();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    let (mut above, mut below, mut last) = (0.0f64, 0.0f64, 0.0f64);
    for (i, &v) in sorted.iter().enumerate() {
        let at = tag.map_or(Value::Num(v), |t| wrap(Value::Num(v), t));
        let c = interp.apply(&cdf, vec![at], Vec::new())?.as_num().map_err(|_| EvalError {
            msg: format!("{f}: the distribution function must give one number for one value"),
        })?;
        if !(-1e-12..=1.0 + 1e-12).contains(&c) || c < last - 1e-9 {
            return e(format!(
                "{f}: the function gives {} at {}, but a distribution function rises from 0 to 1 -- for the normal one write `v => normcdf(v, 5, 2)`, not `normpdf`",
                fmt_num(c),
                fmt_num(v)
            ));
        }
        last = c;
        above = above.max((i + 1) as f64 / n as f64 - c);
        below = below.max(c - i as f64 / n as f64);
    }
    let d = match tail {
        Tail::Both => above.max(below),
        Tail::Greater => above,
        Tail::Less => below,
    };
    let p = math::ks_one(d, n, tail);
    Ok(record(vec![
        ("test", text("one-sample Kolmogorov-Smirnov test")),
        ("p", num(p)),
        ("significant", Value::Bool(p < alpha)),
        ("d", num(d)),
        ("n", num(n as f64)),
    ]))
}

fn shapiro(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "shapiro";
    let alpha = alpha_of(f, style)?;
    let [x] = arg_all(args) else { return e(format!("{f}(x) tests whether one sample can come from a normal distribution")) };
    let mut x = sample(f, "x", x, 3)?;
    if x.len() > 5000 {
        return e(format!("{f}: made for 3 to 5000 values, found {}. So many values show the smallest departure as significant; look at `histogram(x)`", x.len()));
    }
    x.sort_by(f64::total_cmp);
    if flat(squares(&x), x.len() as f64, x[0].abs().max(x[x.len() - 1].abs())) {
        return e(format!("{f}: all values are equal"));
    }
    // Shifted and scaled, so that tiny and huge values keep their digits.
    let (m, s) = (mean(&x), x[x.len() - 1] - x[0]);
    let z: Vec<f64> = x.iter().map(|v| (v - m) / s).collect();
    let (w, p) = math::shapiro(&z);
    Ok(record(vec![
        ("test", text("Shapiro-Wilk test")),
        ("p", num(p)),
        ("significant", Value::Bool(p < alpha)),
        ("w", num(w)),
        ("n", num(x.len() as f64)),
    ]))
}

fn levene(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "levene";
    let alpha = alpha_of(f, style)?;
    let center = style_str(style, "center").unwrap_or_else(|| "median".into());
    let (names, mut data) = groups(f, args, style, 2)?;
    let one = rescaled(&mut data, 0.0);
    let far = data
        .iter()
        .map(|d| {
            let c = match center.as_str() {
                "median" => median(d),
                "mean" => mean(d),
                other => return e(format!("{f}: center=\"{other}\" is not known -- \"median\" or \"mean\"")),
            };
            Ok(d.iter().map(|v| (v - c).abs()).collect())
        })
        .collect::<R<Vec<Vec<f64>>>>()?;
    no_spread(f, &data, false)?;
    if no_spread(f, &far, false).is_err() {
        return e(format!(
            "{f}: within each group all values are equally far from the {center}, as they always are in a group of two -- that leaves nothing to compare the spreads with"
        ));
    }
    let (stat, d1, d2, _) = between(&far);
    let p = math::f_above(stat, d1, d2);
    Ok(record(vec![
        ("test", text(if center == "median" { "Levene test of equal spread, from the medians (Brown-Forsythe)" } else { "Levene test of equal spread" })),
        ("p", num(p)),
        ("significant", Value::Bool(p < alpha)),
        ("f", num(stat)),
        ("df", vector(vec![d1, d2])),
        ("spreads", vector(data.iter().map(|d| (squares(d) / (d.len() as f64 - 1.0)).sqrt() * one).collect())),
        ("groups", names_value(names)),
        ("n", vector(data.iter().map(|d| d.len() as f64).collect())),
    ]))
}

fn counts(f: &str, what: &str, v: &Value) -> R<Vec<f64>> {
    let x = sample(f, what, v, 1)?;
    if let Some(bad) = x.iter().find(|v| **v < 0.0 || v.fract() != 0.0) {
        return e(format!("{f}: {what} holds {}, but it takes counts: how often each case was seen, not shares or measured values", fmt_num(*bad)));
    }
    Ok(x)
}

fn chi2test(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "chi2test";
    let all = arg_all(args);
    let alpha = alpha_of(f, style)?;
    if all.is_empty() || all.len() > 2 {
        return e(format!("{f}(counts) or {f}(counts, expected) for one row of counts, {f}(M) for a table of counts"));
    }
    let grid = match &all[0] {
        Value::Table(t) => Some(Arc::new(t.to_matrix().map_err(|m| EvalError { msg: format!("{f}: {m}") })?)),
        Value::Mat(m) if m.rows() > 1 && m.cols() > 1 => Some(m.clone()),
        _ => None,
    };
    if let Some(m) = grid {
        if all.len() == 2 {
            return e(format!("{f}: a table of counts has no second argument; whether its rows and columns depend on each other is tested"));
        }
        if style_entry(style, "ddof").is_some() {
            return e(format!("{f}: ddof= is for one row of counts"));
        }
        let seen = counts(f, "the table", &Value::Mat(m.clone()))?;
        let (r, c) = m.shape();
        let at = |i: usize, j: usize| m.get(i, j).unwrap_or(0.0);
        let rows: Vec<f64> = (0..r).map(|i| (0..c).map(|j| at(i, j)).sum()).collect();
        let cols: Vec<f64> = (0..c).map(|j| (0..r).map(|i| at(i, j)).sum()).collect();
        let n: f64 = seen.iter().sum();
        if rows.iter().chain(&cols).any(|v| *v == 0.0) {
            return e(format!("{f}: a row or a column of the table is all 0 -- leave it out"));
        }
        let correct = flag(style, "correction", true) && r == 2 && c == 2;
        let (mut plain, mut stat, mut least) = (0.0, 0.0, f64::INFINITY);
        let mut expected = Vec::with_capacity(r * c);
        for j in 0..c {
            for i in 0..r {
                let x = rows[i] * cols[j] / n;
                let gap = (at(i, j) - x).abs();
                plain += gap * gap / x;
                let gap = if correct { gap - gap.min(0.5) } else { gap };
                stat += gap * gap / x;
                least = least.min(x);
                expected.push(x);
            }
        }
        let nu = ((r - 1) * (c - 1)) as f64;
        let p = math::chi2_above(stat, nu);
        if least < 5.0 {
            let way = if r == 2 && c == 2 { " -- `fisher_exact(M)` is exact" } else { "" };
            interp.warn_once("chi2test few", &format!("note: chi2test expects only {} in a cell; below 5 its p-value is rough{way}.", fmt_num((least * 100.0).round() / 100.0)));
        }
        return Ok(record(vec![
            ("test", text(if correct { "chi-square test of independence, Yates correction" } else { "chi-square test of independence" })),
            ("p", num(p)),
            ("significant", Value::Bool(p < alpha)),
            ("chi2", num(stat)),
            ("df", num(nu)),
            ("effect", num((plain / (n * ((r.min(c) - 1) as f64))).sqrt())),
            ("expected", Value::Mat(Arc::new(crate::Matrix::from_col_major(r, c, expected)))),
            ("n", num(n)),
        ]));
    }
    if style_entry(style, "correction").is_some() {
        return e(format!("{f}: correction= is for a table with two rows and two columns"));
    }
    let seen = counts(f, "the row of counts", &all[0])?;
    if seen.len() < 2 {
        return e(format!("{f}: one count alone cannot be tested"));
    }
    let n: f64 = seen.iter().sum();
    if n == 0.0 {
        return e(format!("{f}: all counts are 0"));
    }
    let want = match all.get(1) {
        None => vec![n / seen.len() as f64; seen.len()],
        Some(v) => {
            let w = sample(f, "expected", v, 1)?;
            if w.len() != seen.len() {
                return e(format!("{f}: {} counts but {} expected values", seen.len(), w.len()));
            }
            if w.iter().any(|v| *v <= 0.0) {
                return e(format!("{f}: every expected value must be above 0"));
            }
            let sum: f64 = w.iter().sum();
            // Shares that sum to 1, or counts that sum to the same as those seen.
            if (sum - 1.0).abs() < 1e-6 {
                w.iter().map(|v| v / sum * n).collect()
            } else if (sum - n).abs() <= 1e-6 * n {
                w
            } else {
                return e(format!(
                    "{f}: the expected values sum to {}, the counts to {} -- they must sum to the same, or to 1 as shares: `expected / sum(expected)`",
                    fmt_num(sum),
                    fmt_num(n)
                ));
            }
        }
    };
    let ddof = style_count(style, "ddof").unwrap_or(0);
    if ddof + 1 >= seen.len() {
        return e(format!("{f}: ddof={ddof} leaves no degree of freedom for {} counts", seen.len()));
    }
    let stat: f64 = seen.iter().zip(&want).map(|(o, x)| (o - x) * (o - x) / x).sum();
    let nu = (seen.len() - 1 - ddof) as f64;
    let p = math::chi2_above(stat, nu);
    let least = want.iter().copied().fold(f64::INFINITY, f64::min);
    if least < 5.0 {
        interp.warn_once("chi2test few", &format!("note: chi2test expects only {} in a cell; below 5 its p-value is rough.", fmt_num((least * 100.0).round() / 100.0)));
    }
    Ok(record(vec![
        ("test", text("chi-square test of counts")),
        ("p", num(p)),
        ("significant", Value::Bool(p < alpha)),
        ("chi2", num(stat)),
        ("df", num(nu)),
        ("effect", num((stat / n).sqrt())),
        ("expected", vector(want)),
        ("n", num(n)),
    ]))
}

fn fisher_exact(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "fisher_exact";
    let (tail, alpha) = (tail_of(f, style)?, alpha_of(f, style)?);
    let m = match arg_all(args) {
        [Value::Mat(m)] if m.shape() == (2, 2) => m.clone(),
        // What `crosstab` gives: its first column holds the names of the rows.
        [Value::Table(t)] if t.to_matrix().is_ok_and(|m| m.shape() == (2, 2)) => Arc::new(t.to_matrix().map_err(|msg| EvalError { msg })?),
        _ => return e(format!("{f}(M) takes a table of counts with two rows and two columns, such as [8, 2; 1, 5]; for larger ones there is `chi2test`")),
    };
    counts(f, "the table", &Value::Mat(m.clone()))?;
    let at = |i: usize, j: usize| m.get(i, j).unwrap_or(0.0);
    let (a, b, c, d) = (at(0, 0), at(0, 1), at(1, 0), at(1, 1));
    let n = a + b + c + d;
    if n == 0.0 {
        return e(format!("{f}: all counts are 0"));
    }
    if n > 1e7 {
        return e(format!("{f}: {} cases are too many to count; `chi2test(M)` is as good there", fmt_num(n)));
    }
    let p = math::fisher(a, b, c, d, tail);
    Ok(record(vec![
        ("test", text("Fisher exact test")),
        ("p", num(p)),
        ("significant", Value::Bool(p < alpha)),
        ("odds_ratio", num(a * d / (b * c))),
        ("n", num(n)),
    ]))
}

fn corr_test(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "corr_test";
    let (tail, alpha) = (tail_of(f, style)?, alpha_of(f, style)?);
    let method = style_str(style, "method").unwrap_or_else(|| "pearson".into());
    let [x, y] = arg_all(args) else { return e(format!("{f}(x, y) tests the correlation of two samples")) };
    let (x, y) = (sample(f, "x", x, 3)?, sample(f, "y", y, 3)?);
    if x.len() != y.len() {
        return e(format!("{f}: x has {} values but y has {}", x.len(), y.len()));
    }
    let n = x.len() as f64;
    let (xr, tx) = math::ranks2(&x);
    let (yr, ty) = math::ranks2(&y);
    if tx.len() == 1 || ty.len() == 1 {
        return e(format!("{f}: all values of {} are equal, so there is no correlation", if tx.len() == 1 { "x" } else { "y" }));
    }
    let pearson = |x: &[f64], y: &[f64]| {
        let (mx, my) = (mean(x), mean(y));
        // Scaled first: the squares of tiny or huge values leave the range.
        let size = |v: &[f64], m: f64| v.iter().fold(0.0f64, |s, a| s.max((a - m).abs()));
        let (sx, sy) = (size(x, mx), size(y, my));
        let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
        for (a, b) in x.iter().zip(y) {
            let (a, b) = ((a - mx) / sx, (b - my) / sy);
            xy += a * b;
            xx += a * a;
            yy += b * b;
        }
        (xy / (xx * yy).sqrt()).clamp(-1.0, 1.0)
    };
    let from_t = |r: f64| math::t_p(r * ((n - 2.0) / ((1.0 - r) * (1.0 + r))).sqrt(), n - 2.0, tail);
    let mut out = Vec::new();
    match method.as_str() {
        "pearson" => {
            let r = pearson(&x, &y);
            let p = from_t(r);
            out.extend([("test", text("Pearson correlation")), ("p", num(p)), ("significant", Value::Bool(p < alpha)), ("r", num(r))]);
            if n > 3.0 {
                // Fisher's z
                let (z, s) = (r.atanh(), 1.0 / (n - 3.0).sqrt());
                let (low, high) = match tail {
                    Tail::Both => (z + norm_inv(alpha / 2.0) * s, z - norm_inv(alpha / 2.0) * s),
                    Tail::Greater => (z + norm_inv(alpha) * s, f64::INFINITY),
                    Tail::Less => (f64::NEG_INFINITY, z - norm_inv(alpha) * s),
                };
                out.extend([("low", num(low.tanh())), ("high", num(high.tanh()))]);
            }
        }
        "spearman" => {
            let as_num = |r: &[usize]| r.iter().map(|&v| v as f64).collect::<Vec<f64>>();
            let r = pearson(&as_num(&xr), &as_num(&yr));
            let exact = x.len() <= math::SPEARMAN_EXACT;
            let p = if exact { math::spearman_exact(&xr, &yr, tail) } else { from_t(r) };
            let name = if exact { "Spearman rank correlation, exact" } else { "Spearman rank correlation" };
            out.extend([("test", text(name)), ("p", num(p)), ("significant", Value::Bool(p < alpha)), ("r", num(r))]);
        }
        "kendall" => {
            let (tau, p, exact) = math::kendall(&x, &y, tail);
            let name = if exact { "Kendall rank correlation (tau-b), exact" } else { "Kendall rank correlation (tau-b)" };
            out.extend([("test", text(name)), ("p", num(p)), ("significant", Value::Bool(p < alpha)), ("r", num(tau))]);
        }
        other => return e(format!("{f}: method=\"{other}\" is not known -- \"pearson\", \"spearman\" or \"kendall\"")),
    }
    out.push(("n", num(n)));
    Ok(record(out))
}

/// The p-values of many tests, raised so that they can be read together.
fn adjusted(p: &[f64], method: &str) -> Vec<f64> {
    let n = p.len();
    let nf = n as f64;
    if method == "bonferroni" {
        return p.iter().map(|v| (v * nf).min(1.0)).collect();
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| p[a].total_cmp(&p[b]));
    let mut out = vec![0.0; n];
    if method == "holm" {
        let mut last = 0.0f64;
        for (k, &i) in order.iter().enumerate() {
            last = last.max((p[i] * (n - k) as f64).min(1.0));
            out[i] = last;
        }
    } else {
        let mut last = 1.0f64;
        for (k, &i) in order.iter().enumerate().rev() {
            last = last.min(p[i] * nf / (k + 1) as f64);
            out[i] = last;
        }
    }
    out
}

fn adjust_p(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "adjust_p";
    let method = style_str(style, "method").unwrap_or_else(|| "holm".into());
    if !["holm", "bonferroni", "fdr"].contains(&method.as_str()) {
        return e(format!("{f}: method=\"{method}\" is not known -- \"holm\", \"bonferroni\" or \"fdr\" (Benjamini-Hochberg)"));
    }
    let [p] = arg_all(args) else { return e(format!("{f}(p) takes the vector of all p-values")) };
    let p = sample(f, "p", p, 1)?;
    if let Some(bad) = p.iter().find(|v| !(0.0..=1.0).contains(*v)) {
        return e(format!("{f}: {} is no p-value, they lie between 0 and 1", fmt_num(*bad)));
    }
    Ok(vector(adjusted(&p, &method)))
}

/// What a bootstrap draws from.
enum Rows {
    /// Columns of the same rows, or samples with rows of their own.
    Vectors(Vec<Vec<f64>>, bool),
    Matrix(Arc<crate::Matrix>),
}

impl Rows {
    fn sizes(&self) -> Vec<usize> {
        match self {
            Rows::Vectors(v, true) => vec![v[0].len()],
            Rows::Vectors(v, false) => v.iter().map(Vec::len).collect(),
            Rows::Matrix(m) => vec![m.rows()],
        }
    }

    fn pick(&self, rows: &[Vec<usize>]) -> Vec<Value> {
        match self {
            Rows::Vectors(v, together) => v
                .iter()
                .enumerate()
                .map(|(k, x)| vector(rows[if *together { 0 } else { k }].iter().map(|&i| x[i]).collect()))
                .collect(),
            Rows::Matrix(m) => {
                let s = m.as_slice();
                let (r, c) = m.shape();
                let data = (0..c).flat_map(|j| rows[0].iter().map(move |&i| s[j * r + i])).collect();
                vec![Value::Mat(Arc::new(crate::Matrix::from_col_major(rows[0].len(), c, data)))]
            }
        }
    }
}

fn bootstrap(interp: &mut Interp, args: &[Value], seed: Option<u64>, style: &[(String, Value)]) -> R<Value> {
    let f = "bootstrap";
    let all = arg_all(args);
    let alpha = alpha_of(f, style)?;
    if all.len() != 2 {
        return e(format!("{f}(x, f) takes the data and a function of it: `{f}(x, median)`, `{f}((x, y), corr)`"));
    }
    // `bootstrap(median, x)` is as clear.
    let turned = collections::is_callable_arg(interp, all.first()) && !collections::is_callable_arg(interp, all.get(1));
    let (at, data) = if turned { (0, &all[1]) } else { (1, &all[0]) };
    let name = collections::callable_arg(interp, all, at, f, "resampled")?;
    let said = if name.starts_with('<') { "the function".to_string() } else { format!("`{name}`") };
    let paired = flag(style, "paired", true);
    let rounds = style_count(style, "n").unwrap_or(5000);
    if !(100..=10_000_000).contains(&rounds) {
        return e(format!("{f}: n={rounds} samples; it takes 100 to 10000000"));
    }
    let method = style_str(style, "method").unwrap_or_else(|| "bca".into());
    if !["bca", "percentile"].contains(&method.as_str()) {
        return e(format!("{f}: method=\"{method}\" is not known -- \"bca\" or \"percentile\""));
    }
    // Samples keep their units, so the function sees what it sees outside.
    let (data, tags): (Value, Vec<Option<UnitTag>>) = match data {
        Value::List(l) => {
            let (v, t): (Vec<Value>, Vec<_>) = l.iter().cloned().map(split).unzip();
            (Value::List(Arc::new(v)), t)
        }
        other => {
            let (v, t) = split(other.clone());
            (v, vec![t])
        }
    };
    let data = &data;
    let rows = match data {
        Value::Mat(m) => {
            sample(f, "the matrix", data, 2)?;
            Rows::Matrix(m.clone())
        }
        Value::Table(t) => {
            let m = Value::Mat(Arc::new(t.to_matrix().map_err(|m| EvalError { msg: format!("{f}: {m}") })?));
            sample(f, "the table", &m, 2)?;
            match m {
                Value::Mat(m) => Rows::Matrix(m),
                _ => unreachable!("made one line above"),
            }
        }
        Value::List(l) => {
            let v = l.iter().enumerate().map(|(i, v)| sample(f, &format!("sample {i}"), v, 2)).collect::<R<Vec<_>>>()?;
            if v.is_empty() {
                return e(format!("{f}: no data"));
            }
            if paired && v.iter().any(|x| x.len() != v[0].len()) {
                return e(format!("{f}: the samples have {} values, so they are no pairs -- add paired=false", v.iter().map(|x| x.len().to_string()).collect::<Vec<_>>().join(" and ")));
            }
            Rows::Vectors(v, paired)
        }
        v => Rows::Vectors(vec![sample(f, "x", v, 2)?], true),
    };
    let sizes = rows.sizes();
    if sizes.iter().any(|&n| n < 2) {
        return e(format!("{f}: one row alone cannot be drawn from"));
    }
    let mut of_value = None;
    let mut value_of = |interp: &mut Interp, pick: &[Vec<usize>]| -> R<f64> {
        let given = rows.pick(pick).into_iter().zip(&tags).map(|(v, t)| t.map_or(v.clone(), |t| wrap(v, t))).collect();
        let (out, unit) = split(interp.apply(&name, given, Vec::new())?);
        of_value = of_value.or(unit);
        out.as_num().map_err(|_| EvalError { msg: format!("{f}: {said} must give one number for a sample, found {}", out.type_name()) })
    };
    let whole: Vec<Vec<usize>> = sizes.iter().map(|&n| (0..n).collect()).collect();
    let value = value_of(interp, &whole)?;
    if !value.is_finite() {
        return e(format!("{f}: {said} gives {} for the data itself", fmt_num(value)));
    }
    let mut local = seed.map(Rng::new);
    let mut found = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let pick: Vec<Vec<usize>> = sizes
            .iter()
            .map(|&n| {
                let rng = local.as_mut().unwrap_or(&mut interp.rng);
                (0..n).map(|_| ((rng.uniform() * n as f64) as usize).min(n - 1)).collect()
            })
            .collect();
        found.push(value_of(interp, &pick)?);
    }
    let bad = found.iter().filter(|v| !v.is_finite()).count();
    if bad > 0 {
        return e(format!("{f}: {said} gives no number for {bad} of {rounds} samples -- drawn rows repeat, so a sample can be constant"));
    }
    found.sort_by(f64::total_cmp);
    let middle = mean(&found);
    let error = (squares(&found) / (rounds as f64 - 1.0)).sqrt();
    let (mut lo, mut hi) = (alpha / 2.0, 1.0 - alpha / 2.0);
    let mut used = "percentile";
    if method == "bca" && error > 0.0 {
        let mut mix = Rng::new(1);
        // Efron (1987): the shift of the middle and the change of the spread.
        let below = found.partition_point(|v| *v < value) as f64;
        let equal = found.partition_point(|v| *v <= value) as f64 - below;
        let share = (below + 0.5 * equal) / rounds as f64;
        let (mut top, mut down) = (0.0, 0.0);
        for (k, &n) in sizes.iter().enumerate() {
            // Many rows: leave out blocks of them. The rows of a block are far
            // from each other, or sorted data would bend the limits.
            let blocks = n.min(rounds.max(1000));
            let mut order: Vec<usize> = (0..n).collect();
            if blocks < n {
                for i in (1..n).rev() {
                    order.swap(i, (mix.next_u64() % (i as u64 + 1)) as usize);
                }
            }
            let mut left_out = Vec::with_capacity(blocks);
            for b in 0..blocks {
                let (from, to) = (b * n / blocks, (b + 1) * n / blocks);
                let mut out: Vec<usize> = order[from..to].to_vec();
                out.sort_unstable();
                let mut pick = whole.clone();
                pick[k].retain(|i| out.binary_search(i).is_err());
                left_out.push(value_of(interp, &pick)?);
            }
            let m = mean(&left_out);
            let size = blocks as f64;
            top += left_out.iter().map(|v| ((size - 1.0) * (m - v)).powi(3)).sum::<f64>() / size.powi(3);
            down += left_out.iter().map(|v| ((size - 1.0) * (m - v)).powi(2)).sum::<f64>() / size.powi(2);
        }
        let bend = if down > 0.0 { top / (6.0 * down.powf(1.5)) } else { 0.0 };
        if share > 0.0 && share < 1.0 && bend.is_finite() {
            let z0 = norm_inv(share);
            let moved = |a: f64| {
                let z = z0 + norm_inv(a);
                norm_cdf(z0 + z / (1.0 - bend * z))
            };
            (lo, hi) = (moved(lo), moved(hi));
            used = "bca";
        }
    }
    let at = |q: f64| {
        let place = q * (rounds as f64 - 1.0);
        let i = (place.floor() as usize).min(rounds - 1);
        let j = (i + 1).min(rounds - 1);
        found[i] + (place - i as f64) * (found[j] - found[i])
    };
    let place = |v: f64| of_value.map_or(num(v), |t| wrap(num(v), t));
    let step = |v: f64| match of_value {
        // A difference of temperatures is a plain number of kelvin.
        Some(UnitTag::Temp(s)) => num(v * kelvin_per_step(s)),
        _ => place(v),
    };
    Ok(record(vec![
        ("value", place(value)),
        ("low", place(at(lo))),
        ("high", place(at(hi))),
        ("error", step(error)),
        ("bias", step(middle - value)),
        ("method", text(used)),
        ("n", num(rounds as f64)),
    ]))
}
