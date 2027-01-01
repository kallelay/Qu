//! Statistical tests. The numbers are those of SciPy 1.17 unless a comment says
//! how they can be counted by hand.

use qu_interp::Interp;

fn run(src: &str) -> Result<String, String> {
    let mut it = Interp::new();
    it.run(src).map_err(|e| e.msg)?;
    Ok(it.out.trim_end().to_string())
}

fn numbers(src: &str) -> Vec<f64> {
    let out = run(src).unwrap_or_else(|err| panic!("{src}\n{err}"));
    out.split_whitespace().map(|w| w.parse().unwrap_or_else(|_| panic!("{src}\n{out}"))).collect()
}

/// `call` gives a record; `fields` are compared with `want`.
fn same(call: &str, fields: &[&str], want: &[f64]) {
    let shown: Vec<String> = fields.iter().map(|f| format!("sprintf(\"%.15g\", r.{f})")).collect();
    let got = numbers(&format!("r = {call}\nprint({})", shown.join(", ")));
    for ((f, a), b) in fields.iter().zip(&got).zip(want) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-12), "{call}: {f} is {a}, not {b}");
    }
}

fn fails(src: &str, words: &[&str]) {
    let why = run(src).expect_err(src);
    for w in words {
        assert!(why.contains(w), "{src}: {why}");
    }
}

const X: &str = "[5.1, 4.9, 5.6, 5.2, 5.4]";
const Y: &str = "[4.4, 4.9, 4.7, 4.1, 4.6]";
const Z: &str = "[4, 5.5, 6.1, 3.2, 7, 5]";

#[test]
fn means_of_one_sample_two_samples_and_pairs() {
    let all = ["p", "t", "df", "low", "high"];
    same(&format!("ttest({X}, {Y})"), &all, &[0.0050712649090826015, 3.841749099639158, 7.885534411217623, 0.27876203078504797, 1.1212379692149506]);
    same(&format!("ttest({X}, {Y}, equal_var=true)"), &all, &[0.00493492920176492, 3.841749099639158, 8.0, 0.27982604985980636, 1.1201739501401922]);
    same(&format!("ttest({X}, {Y}, tail=\"less\")"), &["p"], &[0.9974643675454588]);
    same(&format!("ttest({X}, mu=5, alpha=0.01)"), &["p", "t", "low", "high"], &[0.11795473234274152, 1.986254132645686, 4.683685100026871, 5.7963148999731295]);
    same(&format!("ttest({X}, {Y}, paired=true)"), &["p", "t"], &[0.02009210701311461, 3.7416573867739404]);
}

#[test]
fn groups() {
    same(&format!("anova({X}, {Y}, {Z})"), &["p", "f"], &[0.42409247635258723, 0.9169801280384766]);
    same(&format!("anova({X}, {Y}, {Z}, equal_var=false)"), &["p", "f"], &[0.01742490730341172, 6.884935028975431]);
    same(&format!("kruskal({X}, {Y}, {Z})"), &["p", "h"], &[0.13463947354844114, 4.010309278350511]);
    same(&format!("levene({X}, {Y}, {Z})"), &["p", "f"], &[0.01600658123304687, 5.779342501883948]);
    for (options, want) in [
        ("", [0.44859478107582806, 0.9785883861663179, 0.5289482553435101, -0.7833764673208023, 2.1833764673208007]),
        (", equal_var=false", [0.012483633201091804, 0.9814797993253779, 0.594256035360778, 0.17775974743718936, 1.222240252562809]),
    ] {
        let got = numbers(&format!("t = compare_groups({X}, {Y}, {Z}{options})\nprint(sprintf(\"%.12g %.12g %.12g %.12g %.12g\", t.p[0], t.p[1], t.p[2], t.low[0], t.high[0]))"));
        for (a, b) in got.iter().zip(want) {
            assert!((a - b).abs() < 1e-6 * b.abs(), "{options}: {a}, not {b}");
        }
    }
}

/// The same groups in every way to write them.
#[test]
fn groups_by_name_by_column_and_as_vectors() {
    let r = run(
        "a = [1, 2, 3]\nb = [4, 5, 6.5]\nv = [4, 1, 5, 2, 6.5, 3]\nw = [\"b\", \"a\", \"b\", \"a\", \"b\", \"a\"]\n\
         t = table(v=v, w=w, k=[7, 2, 7, 2, 7, 2])\nm = zeros(3, 2)\nm[:, 0] = a\nm[:, 1] = b\n\
         f = anova(a, b).f\nprint(anova(v, group=w).f == f, anova(t.v, group=t.w).f == f, anova(t.v, group=t.k).f == f, anova(m).f == f, anova(table(a=a, b=b)).f == f)\n\
         print(anova(t.v, group=t.k).groups, anova(t.v, group=t.w).means)\nprint(compare_groups(v, group=w).a[0])",
    );
    assert_eq!(r.unwrap(), "true true true true true\n(2, 7) [2, 5.166667]\na");
}

#[test]
fn shapes_and_counts() {
    same("shapiro([1, 2, 3, 4, 5, 9, 20])", &["p", "w"], &[0.02699844502092896, 0.7818972471153429]);
    same(&format!("kstest({X}, v => normcdf(v, 5, 0.3))"), &["p", "d"], &[0.23469845890114582, 0.4305586598182359]);
    same(&format!("kstest({X}, {Z})"), &["p", "d"], &[0.8181818181818182, 0.3333333333333333]);
    same("chi2test([12, 7; 5, 16])", &["p", "chi2"], &[0.02825752852636125, 4.812286470652336]);
    same("chi2test([12, 7, 3; 5, 16, 9])", &["p", "chi2", "df"], &[0.015211067359667306, 8.37146400062001, 2.0]);
    same("chi2test([18, 22, 20, 25, 15, 20])", &["p", "chi2"], &[0.7153995143435803, 2.9]);
    same("fisher_exact([8, 2; 1, 5])", &["p", "odds_ratio"], &[0.034965034965034975, 20.0]);
}

#[test]
fn correlation() {
    let two = "[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], [2, 1, 4, 3, 7, 5, 6, 11, 8, 10, 9]";
    same(&format!("corr_test({two})"), &["p", "r", "low", "high"], &[0.000233458170378736, 0.8909090909090905, 0.6251189771503634, 0.9715530315499179]);
    same(&format!("corr_test({two}, method=\"spearman\")"), &["p", "r"], &[0.00023345817037873177, 0.8909090909090911]);
    same(&format!("corr_test({two}, method=\"kendall\")"), &["p", "r"], &[0.0015912097162097162, 0.7090909090909091]);
    // -0 and 0 are one value.
    let r = numbers("a = [1, -0.0, 0, 2, 3]\nb = [1, 3, 2, 2, 5]\nprint(corr_test(a, b, method=\"kendall\").r, corr_test(a + 0, b, method=\"kendall\").r)");
    assert_eq!(r[0], r[1]);
}

/// Exact where values are equal, too: all ways counted by hand.
#[test]
fn equal_values_are_counted_not_approximated() {
    // 1, 1 against 1, 2: the ranks are 2, 2, 2, 4. Three of the six pairs hold
    // the 4, and every one of the six is as far from the mean.
    same("ranksum([1, 1], [1, 2], tail=\"less\")", &["p"], &[0.5]);
    same("ranksum([1, 1], [1, 2])", &["p"], &[1.0]);
    // Differences 1, 1, 2, all above: one of eight signs.
    same("signrank([1, 1, 2], tail=\"greater\")", &["p", "zeros"], &[0.125, 0.0]);
    same("signrank([0, 1, 1, 2], tail=\"greater\")", &["p", "zeros", "n"], &[0.125, 1.0, 3.0]);
    let r = run("print(ranksum([1, 1], [1, 2]).test)").unwrap();
    assert!(r.ends_with("exact"), "{r}");
}

#[test]
fn many_tests_at_once() {
    for (method, want) in [("holm", "[0.03, 0.06, 0.06, 0.02]"), ("bonferroni", "[0.04, 0.16, 0.12, 0.02]"), ("fdr", "[0.02, 0.04, 0.04, 0.02]")] {
        assert_eq!(run(&format!("print(round(adjust_p([0.01, 0.04, 0.03, 0.005], method=\"{method}\"), 6))")).unwrap(), want);
    }
}

#[test]
fn units_stay() {
    let r = run("r = ttest([5.1 mV, 4.9 mV, 5.6 mV, 5.2 mV], [0.0044 V, 0.0049 V, 0.0047 V, 0.0041 V])\nprint(r.difference, round(r.p, 6))\nq = ttest([5.1, 4.9, 5.6, 5.2], [4.4, 4.9, 4.7, 4.1])\nprint(abs(q.p - r.p) < 1e-9)");
    assert_eq!(r.unwrap(), "0.675 mV 0.026446\ntrue");
    // A difference of temperatures is a number of kelvin, a mean is a temperature.
    let r = run("a = [20.1 degC, 20.4 degC, 20.9 degC]\nprint(round(ttest(a, [19.1 degC, 19.4 degC, 20.2 degC]).difference, 6), ttest(a, mu=20 degC).mean > 20 degC)");
    assert_eq!(r.unwrap(), "0.9 true");
    fails("ttest([1 V, 2 V, 3 V], [1 A, 2 A])", &["cannot compare V with A"]);
    fails("ttest([1 V, 2 V, 3 V], mu=5)", &["mu= has no unit"]);
    fails("ttest([1, 2, 3], mu=5 V)", &["the values have none"]);
}

/// `compare_groups`, `bootstrap` and `kstest` know units, too, and give the
/// same answer in other ones.
#[test]
fn units_stay_in_tables_limits_and_distributions() {
    let volts = "x = [5.1, 4.9, 5.6, 5.2] * 1 mV\ny = [4.4, 4.9, 4.7, 4.1] * 1 mV\nc = compare_groups(x, y)\n\
                 d = compare_groups([5.1, 4.9, 5.6, 5.2], [4.4, 4.9, 4.7, 4.1])\n";
    let r = run(&format!("{volts}print(c.unit, abs(c.p[0] - d.p[0]) < 1e-9, round(c.difference[0], 9))")).unwrap();
    assert_eq!(r, "(\"V\") true 0.000675");
    let r = run(&format!("{volts}b = bootstrap(x, mean, seed=1)\np = bootstrap([5.1, 4.9, 5.6, 5.2], mean, seed=1)\nprint(b.value, abs(b.low / (1 mV) - p.low) < 1e-9)"));
    assert_eq!(r.unwrap(), "5.2 mV true");
    let r = run(&format!("{volts}k = kstest(x, v => normcdf(v, 5 mV, 1 mV))\nprint(abs(k.p - kstest([5.1, 4.9, 5.6, 5.2], v => normcdf(v, 5, 1)).p) < 1e-9)"));
    assert_eq!(r.unwrap(), "true");
    // 68 degF is 20 degC; a difference is in kelvin.
    let f = "c = [20 degC, 21 degC, 23 degC, 22 degC]\nd = [25 degC, 27 degC, 26 degC, 29 degC]\n\
             f = [68 degF, 69.8 degF, 73.4 degF, 71.6 degF]\ng = [77 degF, 80.6 degF, 78.8 degF, 84.2 degF]\n";
    let r = run(&format!("{f}print(round(ttest(c, d).difference, 6), round(ttest(f, g).difference, 6), compare_groups(f, g).unit, round(compare_groups(f, g).low[0] - compare_groups(c, d).low[0], 6))"));
    assert_eq!(r.unwrap(), "-5.25 -5.25 (\"K\") 0");
}

/// Very large and very small values: their squares are no numbers any more.
#[test]
fn the_size_of_the_values_does_not_matter() {
    for call in ["anova([1, 2, 3] * s, [4, 5, 7] * s).p", "ttest([1, 2, 3] * s, [4, 5, 7] * s).p", "levene([1, 2, 3] * s, [4, 5, 17] * s).p", "compare_groups([1, 2, 3] * s, [4, 5, 7] * s).p[0]"] {
        let p = numbers(&format!("for s in [1, 1e200, 1e-200, 1e-300]\n  print(sprintf(\"%.15g\", {call}))\nend"));
        assert!(p.iter().all(|x| (x - p[0]).abs() < 1e-12 && p[0] > 0.0), "{call}: {p:?}");
    }
}

#[test]
fn what_cannot_be_tested_says_so() {
    fails("ttest([1, 2, 3], mu=\"3\")", &["`mu=` is a number"]);
    fails("signrank([1, 2, 3], mu=nan)", &["no number to compare with"]);
    fails("levene([1, 3], [2, 8])", &["within each group"]);
    fails("ttest([1, 2, nan], [1, 2])", &["missing (nan) at place 2", "isfinite"]);
    fails("ttest([1, 1, 1], mu=2)", &["all values are equal"]);
    fails("ttest([1, 2, 3], [1, 2], paired=true)", &["(2)", "(3)"]);
    fails("ttest([1, 2, 3], tail=\"up\")", &["\"greater\""]);
    fails("anova([1, 2, 3], [\"a\", \"b\", \"a\"])", &["group=names"]);
    fails("kstest([1, 2, 3])", &["shapiro(x)"]);
    fails("kstest([1, 2, 3], v => normpdf(v))", &["rises from 0 to 1"]);
    fails("chi2test([0.2, 0.8])", &["takes counts"]);
    fails("chi2test([10, 20], [1, 2])", &["sum to 3", "to 30"]);
    fails("ttest([1, 2, 3], [2, 3, 5], conf=0.9)", &["conf", "alpha"]);
    fails("bootstrap([1, 2, 3], sort)", &["one number"]);
    fails("bootstrap(([1, 2, 3], [1, 2]), corr)", &["paired=false"]);
    fails("ttest2([1, 2, 3], [2, 3, 5])", &["ttest(x, y)"]);
}

/// The median of an exponential distribution with mean 2 is 1.386: of 40
/// samples, about 38 should have it within their limits.
#[test]
fn a_bootstrap_holds_what_it_says() {
    let hits = numbers("n = 0\nfor k in 1:40\n  x = exprnd(2, 50, 1, seed=k)\n  b = bootstrap(x, median, n=1000, seed=k)\n  if b.low <= 1.386 && 1.386 <= b.high\n    n = n + 1\n  end\nend\nprint(n)");
    assert!((33.0..=40.0).contains(&hits[0]), "{hits:?}");
    let r = run("x = randn(30, seed=1)\nprint(bootstrap(x, median, seed=3).low == bootstrap(x, median, seed=3).low, bootstrap(x, median, seed=3).low == bootstrap(x, median, seed=4).low)");
    assert_eq!(r.unwrap(), "true false");
    // Sorted data have the limits of the same data in any order (within the
    // error of the drawing).
    let r = numbers("x = exp(2.5 * randn(1, 20000, seed=5))\na = bootstrap(sort(x), mean, n=1000, seed=1)\nb = bootstrap(x, mean, n=1000, seed=1)\nprint(a.low / b.low, a.high / b.high)");
    assert!(r.iter().all(|q| (q - 1.0).abs() < 0.05), "{r:?}");
}
