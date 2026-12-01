//! `lasso_model`, `elastic_net_model`, `agglomerative`, `mean_shift`,
//! `polynomial_features`, `log_loss`, `balanced_accuracy` and
//! `classification_report` (v0.4.15), through the language.
//!
//! Expected values are closed forms worked in the comments, or come from a
//! second method written here (a brute-force clustering, the optimality
//! conditions of the lasso), never from reading back the code under test.

use qu_interp::{Interp, Value};

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn err(src: &str) -> String {
    let mut it = Interp::new();
    it.run(src).expect_err("expected an error").to_string()
}

fn nums(it: &Interp, n: &str) -> Vec<f64> {
    match it.get(n) {
        Some(Value::Vec(v)) => v.to_vec(),
        Some(Value::Num(x)) => vec![*x],
        Some(Value::Mat(m)) if m.cols() == 1 => m.as_slice().to_vec(),
        other => panic!("`{n}` is {other:?}"),
    }
}

fn num(it: &Interp, n: &str) -> f64 {
    nums(it, n)[0]
}

/// A matrix, row by row.
fn rows(it: &Interp, n: &str) -> Vec<Vec<f64>> {
    match it.get(n) {
        Some(Value::Mat(m)) => (0..m.rows())
            .map(|r| (0..m.cols()).map(|c| m.get(r, c).unwrap()).collect())
            .collect(),
        other => panic!("`{n}` is not a matrix: {other:?}"),
    }
}

fn close(got: &[f64], want: &[f64], tol: f64) {
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= tol, "{got:?} vs {want:?}");
    }
}

// ---------------------------------------------------------- lasso / elastic net

// Columns are centred, orthogonal and have x.x / n = 1, so the lasso is soft
// thresholding of rho_j = x_j . y / n. Here y has mean 1, rho = (2.5, 2).
const ORTHO: &str = "X = [1,1; 1,-1; -1,1; -1,-1]\ny = [5, 2, 1, -4]\n";

#[test]
fn lasso_on_an_orthonormal_design_is_soft_thresholding() {
    for (alpha, coef) in [
        (0.0, [2.5, 2.0]),
        (0.5, [2.0, 1.5]),
        (2.2, [0.3, 0.0]),
        (2.5, [0.0, 0.0]),
        (9.0, [0.0, 0.0]),
    ] {
        let it = run(&format!(
            "{ORTHO}m = lasso_model(X, y, {alpha})\nc = m.coef\nb = m.intercept\nok = m.converged\n"
        ));
        close(&nums(&it, "c"), &coef, 1e-9);
        assert!((num(&it, "b") - 1.0).abs() < 1e-9);
        assert!(matches!(it.get("ok"), Some(Value::Bool(true))));
    }
    // Signs follow the data.
    let it = run(&format!("{ORTHO}c = lasso_model(X, -y, 0.5).coef"));
    close(&nums(&it, "c"), &[-2.0, -1.5], 1e-9);
}

#[test]
fn lasso_diagnostics_and_an_unpenalised_intercept() {
    let it = run(&format!(
        "{ORTHO}m = lasso_model(X, y, 0.5)\n\
         f = m.fitted\nr = m.residuals\nr2 = m.r2\n\
         p = m.predict([1, 1; 0, 0])\n\
         s = m.score(X, y)\n\
         Z = X + [10, -3; 10, -3; 10, -3; 10, -3]\n\
         mz = lasso_model(Z, y, 0.5)\nc = mz.coef\nb = mz.intercept\n"
    ));
    // prediction 1 + 2*x1 + 1.5*x2
    close(&nums(&it, "f"), &[4.5, 1.5, 0.5, -2.5], 1e-9);
    close(&nums(&it, "r"), &[0.5, 0.5, 0.5, -1.5], 1e-9);
    // ss_res = 3, ss_tot = 16 + 1 + 0 + 25 = 42
    assert!((num(&it, "r2") - (1.0 - 3.0 / 42.0)).abs() < 1e-9);
    assert!((num(&it, "s") - (1.0 - 3.0 / 42.0)).abs() < 1e-9);
    close(&nums(&it, "p"), &[4.5, 1.0], 1e-9);
    // Shifting the features moves only the intercept: 1 - 2*10 - 1.5*(-3).
    close(&nums(&it, "c"), &[2.0, 1.5], 1e-9);
    assert!((num(&it, "b") + 14.5).abs() < 1e-9);
}

#[test]
fn elastic_net_on_an_orthonormal_design() {
    // S(rho, alpha*l1) / (1 + alpha*(1 - l1))
    let it = run(&format!(
        "{ORTHO}a = elastic_net_model(X, y, 1.0).coef\n\
         b = elastic_net_model(X, y, 1.0, l1_ratio=0.5).coef\n\
         r = elastic_net_model(X, y, 1.0, l1_ratio=0).coef\n\
         l = elastic_net_model(X, y, 0.5, l1_ratio=1).coef\n"
    ));
    close(&nums(&it, "a"), &[2.0 / 1.5, 1.0], 1e-9);
    close(&nums(&it, "b"), &[2.0 / 1.5, 1.0], 1e-9);
    close(&nums(&it, "r"), &[1.25, 1.0], 1e-9);
    close(&nums(&it, "l"), &[2.0, 1.5], 1e-9);
}

/// 40 rows, 4 features, the second nearly a copy of the first.
const CORRELATED: &str = "t = 0:39\n\
    a = sin(0.7*t)\n\
    b = a + 0.3*cos(1.9*t)\n\
    c = cos(0.45*t + 1)\n\
    d = sin(2.3*t + 0.5)\n\
    X = vstack(a, b, c, d)'\n\
    y = 3 + 2*a - 1*b + 0.5*c + 0.05*sin(5.1*t)\n";

#[test]
fn penalty_free_and_l1_free_fits_agree_with_ols_and_ridge() {
    // With no L1 term the objective is ridge's, with alpha scaled by n.
    let it = run(&format!(
        "{CORRELATED}\
         e = elastic_net_model(X, y, 0.2, l1_ratio=0, tol=1e-12, max_iter=100000)\n\
         r = ridge_model(X, y, 0.2*40)\n\
         ec = e.coef\nrc = r.coef\n\
         l = lasso_model(X, y, 0, tol=1e-12, max_iter=100000)\n\
         o = ols_model(X, y)\n\
         lc = l.coef\noc = o.coef\nlb = l.intercept\nob = o.intercept\n"
    ));
    close(&nums(&it, "ec"), &nums(&it, "rc"), 1e-8);
    close(&nums(&it, "lc"), &nums(&it, "oc"), 1e-8);
    assert!((num(&it, "lb") - num(&it, "ob")).abs() < 1e-8);
}

#[test]
fn lasso_and_elastic_net_satisfy_their_optimality_conditions() {
    for (call, alpha, l1) in [
        ("lasso_model(X, y, 0.05)", 0.05, 1.0),
        ("lasso_model(X, y, 0.4)", 0.4, 1.0),
        ("elastic_net_model(X, y, 0.1, l1_ratio=0.3)", 0.1, 0.3),
    ] {
        let it = run(&format!("{CORRELATED}m = {call}\nw = m.coef\nr = m.residuals\nZ = X\n"));
        let (w, r, z) = (nums(&it, "w"), nums(&it, "r"), rows(&it, "Z"));
        let n = z.len() as f64;
        for j in 0..4 {
            let mean = z.iter().map(|row| row[j]).sum::<f64>() / n;
            let g = -z.iter().zip(&r).map(|(row, e)| (row[j] - mean) * e).sum::<f64>() / n
                + alpha * (1.0 - l1) * w[j];
            if w[j] != 0.0 {
                assert!((g + alpha * l1 * w[j].signum()).abs() < 1e-6, "{call}: feature {j}, g = {g}");
            } else {
                assert!(g.abs() <= alpha * l1 + 1e-6, "{call}: feature {j}, g = {g}");
            }
        }
    }
    // A strong enough penalty removes features.
    let it = run(&format!("{CORRELATED}w = lasso_model(X, y, 0.4).coef"));
    assert!(nums(&it, "w").iter().filter(|v| **v == 0.0).count() >= 2);
}

#[test]
fn penalised_models_save_load_cross_validate_and_ignore_constant_columns() {
    let path = std::env::temp_dir().join(format!("qu_lasso_{}.json", std::process::id()));
    let path = path.to_string_lossy().replace('\\', "/");
    let it = run(&format!(
        "{CORRELATED}\
         m = lasso_model(X, y, 0.05)\n\
         before = m.predict(X)\n\
         save(\"{path}\", \"m\")\n\
         m = 0\n\
         load(\"{path}\")\n\
         after = m.predict(X)\n\
         kind_ok = m.alpha\n\
         cv = cross_val(lasso_model, X, y, 0.05, folds=4, seed=1)\n\
         s = cv.mean\n\
         Z = vstack(a, b, c, d, 7*ones(40))'\n\
         w = lasso_model(Z, y, 0).coef\n\
         last = w[4]\n"
    ));
    close(&nums(&it, "after"), &nums(&it, "before"), 0.0);
    assert_eq!(num(&it, "kind_ok"), 0.05);
    assert!(num(&it, "s") > 0.5, "cross-validated R2 {}", num(&it, "s"));
    assert_eq!(num(&it, "last"), 0.0);
    let _ = std::fs::remove_file(path);
}

#[test]
fn a_fit_that_runs_out_of_sweeps_says_so() {
    let it = run(&format!("{CORRELATED}m = lasso_model(X, y, 0.01, max_iter=1)\nok = m.converged\nk = m.n_iter"));
    assert!(matches!(it.get("ok"), Some(Value::Bool(false))));
    assert_eq!(num(&it, "k"), 1.0);
    assert!(it.out.contains("did not converge"), "{}", it.out);
}

#[test]
fn penalised_model_errors() {
    for (call, needle) in [
        ("lasso_model(X, y)", "missing argument 3"),
        ("lasso_model(X, y, -1)", "alpha"),
        ("lasso_model(X, [1,2], 1)", "4 rows"),
        ("lasso_model(X, [1,2,3,nan], 1)", "NaN"),
        ("lasso_model(X, y, 1, l1_ratio=0.5)", "l1_ratio"),
        ("elastic_net_model(X, y, 1, l1_ratio=1.5)", "between 0 and 1"),
        ("lasso_model(X, y, 1, max_iter=0)", "max_iter"),
        ("lasso_model(X, y, 1, tol=0)", "tol"),
        ("lasso_model(X, y, 1, 7)", "lasso_model"),
        ("lasso_model(X, y, 1, normalize=true)", "normalize"),
    ] {
        let m = err(&format!("{ORTHO}m = {call}"));
        assert!(m.contains(needle), "{call}: {m}");
    }
}

// ---------------------------------------------------------- agglomerative

#[test]
fn single_and_complete_linkage_differ_on_a_stretching_chain() {
    // Gaps 2, 1.9, 1.8, 1.7. Single linkage cuts the widest gap; complete
    // linkage pairs (5.7,7.4) and (2,3.9), then adds 0 to the latter.
    let it = run(
        "x = [0, 2, 3.9, 5.7, 7.4]\n\
         s = agglomerative(x, 2, linkage=\"single\")\n\
         c = agglomerative(x, 2, \"complete\")\n\
         one = agglomerative(x, 1)\n\
         all = agglomerative(x, 5)\n",
    );
    assert_eq!(nums(&it, "s"), vec![0.0, 1.0, 1.0, 1.0, 1.0]);
    assert_eq!(nums(&it, "c"), vec![0.0, 0.0, 0.0, 1.0, 1.0]);
    assert_eq!(nums(&it, "one"), vec![0.0; 5]);
    assert_eq!(nums(&it, "all"), vec![0.0, 1.0, 2.0, 3.0, 4.0]);
}

/// The textbook algorithm: recompute every pair's linkage from its definition
/// and merge the closest pair until `k` clusters remain.
fn brute_force(points: &[[f64; 3]], k: usize, linkage: &str) -> Vec<f64> {
    let dist = |a: &[f64; 3], b: &[f64; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
    let mut clusters: Vec<Vec<usize>> = (0..points.len()).map(|i| vec![i]).collect();
    while clusters.len() > k {
        let mut best = (f64::INFINITY, 0, 0);
        for i in 0..clusters.len() {
            for j in i + 1..clusters.len() {
                let (a, b) = (&clusters[i], &clusters[j]);
                let pairs = a.iter().flat_map(|&p| b.iter().map(move |&q| dist(&points[p], &points[q])));
                let d = match linkage {
                    "single" => pairs.fold(f64::INFINITY, f64::min),
                    "complete" => pairs.fold(0.0, f64::max),
                    "average" => pairs.sum::<f64>() / (a.len() * b.len()) as f64,
                    // Increase in within-cluster sum of squares.
                    _ => {
                        let mean = |c: &[usize]| {
                            let mut m = [0.0; 3];
                            for &p in c {
                                for i in 0..3 {
                                    m[i] += points[p][i] / c.len() as f64;
                                }
                            }
                            m
                        };
                        (a.len() * b.len()) as f64 / (a.len() + b.len()) as f64 * dist(&mean(a), &mean(b)).powi(2)
                    }
                };
                if d < best.0 {
                    best = (d, i, j);
                }
            }
        }
        let moved = clusters.remove(best.2);
        clusters[best.1].extend(moved);
    }
    // Number the clusters by their first row.
    clusters.sort_by_key(|c| *c.iter().min().unwrap());
    let mut labels = vec![0.0; points.len()];
    for (l, c) in clusters.iter().enumerate() {
        for &p in c {
            labels[p] = l as f64;
        }
    }
    labels
}

#[test]
fn every_linkage_matches_the_brute_force_algorithm() {
    // Scattered points without ties.
    let points: Vec<[f64; 3]> = (0..45)
        .map(|i| {
            let t = i as f64;
            [10.0 * (t * 1.3).sin() + 0.01 * t, 7.0 * (t * 2.9 + 1.0).cos(), 5.0 * (t * 0.77 + 2.0).sin()]
        })
        .collect();
    let literal = points
        .iter()
        .map(|p| format!("{:?}, {:?}, {:?}", p[0], p[1], p[2]))
        .collect::<Vec<_>>()
        .join("; ");
    for linkage in ["single", "complete", "average", "ward"] {
        for k in [2, 3, 5, 11, 30] {
            let it = run(&format!("X = [{literal}]\nl = agglomerative(X, {k}, linkage=\"{linkage}\")"));
            assert_eq!(nums(&it, "l"), brute_force(&points, k, linkage), "{linkage}, k = {k}");
        }
    }
}

#[test]
fn agglomerative_handles_duplicates_and_reports_errors() {
    let it = run("l = agglomerative([1,1,1,9,9,9], 2)\nm = agglomerative([4,4,4,4], 3)");
    assert_eq!(nums(&it, "l"), vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
    let mut distinct = nums(&it, "m");
    distinct.sort_by(f64::total_cmp);
    distinct.dedup();
    assert_eq!(distinct.len(), 3, "k clusters even when every point is the same");
    for (call, needle) in [
        ("agglomerative([1,2,3], 4)", "only 3 rows"),
        ("agglomerative([1,2,3], 0)", "at least 1"),
        ("agglomerative([1,2,3], 2, \"centroid\")", "unknown linkage"),
        ("agglomerative([1,2,3], 2, \"ward\", linkage=\"ward\")", "twice"),
        ("agglomerative([1,nan,3], 2)", "NaN"),
        ("agglomerative(zeros(10001), 2)", "10000"),
    ] {
        let m = err(&format!("l = {call}"));
        assert!(m.contains(needle), "{call}: {m}");
    }
}

// ---------------------------------------------------------- mean shift

#[test]
fn mean_shift_finds_the_means_of_separated_blobs() {
    // Each blob fits inside one bandwidth, so its flat-kernel mode is its
    // mean; the larger blob comes first.
    let it = run(
        "X = [0,0; 0.2,0; 0,0.2; 0.2,0.2; 5,5; 5.4,5; 5,5.4; 5.4,5.4; 5.2,5.2]\n\
         r = mean_shift(X, 1.0)\n\
         l = r.labels\nc = r.centers\n\
         w = mean_shift(X, 100.0)\nwc = w.centers\nwl = w.labels\n",
    );
    assert_eq!(nums(&it, "l"), vec![1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    let c = rows(&it, "c");
    assert_eq!(c.len(), 2);
    close(&c[0], &[5.2, 5.2], 1e-12);
    close(&c[1], &[0.1, 0.1], 1e-12);
    // One huge window: the global mean.
    let w = rows(&it, "wc");
    assert_eq!(w.len(), 1);
    close(&w[0], &[(0.4 + 26.0) / 9.0, (0.4 + 26.0) / 9.0], 1e-12);
    assert_eq!(nums(&it, "wl"), vec![0.0; 9]);
    assert!(!it.out.contains("still moving"), "{}", it.out);
    assert!(err("r = mean_shift([1,2], 0)").contains("bandwidth"));
    assert!(err("r = mean_shift([1,2])").contains("missing argument 2"));
    // One iteration is too few: both points move, and the call says so.
    let it = run("r = mean_shift([0, 1], 5, max_iter=1)");
    assert!(it.out.contains("2 of 2 starting points were still moving"), "{}", it.out);
}

// ---------------------------------------------------------- polynomial features

#[test]
fn polynomial_features_orders_terms_by_degree() {
    let it = run(
        "R = [2,3; 1,5]\n\
         a = polynomial_features(R)\n\
         b = polynomial_features(R, 3, bias=true)\n\
         v = polynomial_features([2, 3], 3)\n",
    );
    assert_eq!(rows(&it, "a"), vec![vec![2.0, 3.0, 4.0, 6.0, 9.0], vec![1.0, 5.0, 1.0, 5.0, 25.0]]);
    assert_eq!(
        rows(&it, "b")[0],
        vec![1.0, 2.0, 3.0, 4.0, 6.0, 9.0, 8.0, 12.0, 18.0, 27.0]
    );
    assert_eq!(rows(&it, "v"), vec![vec![2.0, 4.0, 8.0], vec![3.0, 9.0, 27.0]]);
    // Three columns at degree 3: C(6, 3) - 1 = 19 terms.
    let it = run("s = shape(polynomial_features(ones(2, 3), 3))");
    assert_eq!(nums(&it, "s"), vec![2.0, 19.0]);
}

#[test]
fn polynomial_features_recover_a_polynomial_surface() {
    let it = run(
        "t = 0:29\na = sin(0.6*t)\nb = cos(1.1*t)\n\
         y = 1 + 2*a - b + a.^2 + 0.5*a.*b\n\
         m = ols_model(polynomial_features(vstack(a, b)', 2), y)\n\
         c = m.coef\ni = m.intercept\n",
    );
    close(&nums(&it, "c"), &[2.0, -1.0, 1.0, 0.5, 0.0], 1e-9);
    assert!((num(&it, "i") - 1.0).abs() < 1e-9);
    assert!(err("p = polynomial_features([1,2], 0)").contains("degree"));
    assert!(err("p = polynomial_features(ones(100, 100), 6)").contains("elements"));
    assert!(err("p = polynomial_features([1,2], 2, bias=1)").contains("bias"));
}

// ---------------------------------------------------------- metrics

#[test]
fn log_loss_binary_multiclass_and_clipping() {
    let it = run(
        "a = log_loss([1, 0], [0.9, 0.2])\n\
         b = log_loss([0, 2], [0.7,0.2,0.1; 0.1,0.3,0.6])\n\
         c = log_loss([1], [0])\n\
         d = log_loss([1], [0], eps=0.01)\n",
    );
    assert!((num(&it, "a") + (0.9f64.ln() + 0.8f64.ln()) / 2.0).abs() < 1e-12);
    assert!((num(&it, "b") + (0.7f64.ln() + 0.6f64.ln()) / 2.0).abs() < 1e-12);
    assert!((num(&it, "c") + 1e-15f64.ln()).abs() < 1e-9);
    assert!((num(&it, "d") + 0.01f64.ln()).abs() < 1e-12);
    for (call, needle) in [
        ("log_loss([1,0], [1.2, 0])", "not a probability"),
        ("log_loss([2,0], [0.5, 0.5])", "0 or 1"),
        ("log_loss([0,1], [0.5,0.2; 0.5,0.5])", "sums to"),
        ("log_loss([0,2], [0.5,0.5; 0.5,0.5])", "0 to 1"),
        ("log_loss([0,1], [0.5])", "2 labels"),
        ("log_loss([0,1], [0.5,0.5], eps=0)", "eps"),
    ] {
        let m = err(&format!("v = {call}"));
        assert!(m.contains(needle), "{call}: {m}");
    }
}

#[test]
fn balanced_accuracy_is_the_mean_recall_of_the_true_classes() {
    // Recalls 3/4 and 1/2. A class that is only predicted does not count.
    let it = run(
        "a = balanced_accuracy([0,0,0,0,1,1], [0,0,0,1,1,0])\n\
         b = balanced_accuracy([0,0], [0,2])\n\
         c = balanced_accuracy((\"cat\",\"cat\",\"dog\"), (\"cat\",\"dog\",\"dog\"))\n",
    );
    assert_eq!(num(&it, "a"), 0.625);
    assert_eq!(num(&it, "b"), 0.5);
    assert_eq!(num(&it, "c"), 0.75);
    assert!(err("v = balanced_accuracy([0,1], [0.2,0.9])").contains("not a class label"));
    assert!(err("v = balanced_accuracy([0,1], [0])").contains("2 labels"));
    assert!(err("v = balanced_accuracy([0,1], (\"a\",\"b\"))").contains("both"));
}

#[test]
fn classification_report_tabulates_each_class() {
    let it = run(
        "t = [0,0,1,1,2,2,2]\np = [0,1,1,1,2,0,2]\n\
         r = classification_report(t, p)\n\
         c = r.class\nprec = r.precision\nrec = r.recall\nf = r.f1\ns = r.support\n\
         macro_f = f1(t, p)\n",
    );
    assert_eq!(nums(&it, "c"), vec![0.0, 1.0, 2.0]);
    close(&nums(&it, "prec"), &[0.5, 2.0 / 3.0, 1.0], 1e-12);
    close(&nums(&it, "rec"), &[0.5, 1.0, 2.0 / 3.0], 1e-12);
    close(&nums(&it, "f"), &[0.5, 0.8, 0.8], 1e-12);
    assert_eq!(nums(&it, "s"), vec![2.0, 2.0, 3.0]);
    // The unweighted mean of the f1 column is the `f1` builtin: 0.7.
    assert!((num(&it, "macro_f") - 0.7).abs() < 1e-12);
    // String labels, and a class that is only predicted.
    let it = run(
        "r = classification_report((\"a\",\"a\",\"b\"), (\"a\",\"c\",\"b\"))\n\
         c = r.class\ns = r.support\nrec = r.recall\n",
    );
    match it.get("c") {
        Some(Value::List(l)) => {
            let got: Vec<String> = l.iter().map(|v| format!("{v:?}")).collect();
            assert_eq!(got, ["Str(\"a\")", "Str(\"b\")", "Str(\"c\")"]);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(nums(&it, "s"), vec![2.0, 1.0, 0.0]);
    close(&nums(&it, "rec"), &[0.5, 1.0, 0.0], 1e-12);
}
