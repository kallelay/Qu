//! Models on data as they come: columns in different units, more than two
//! classes, noise, and how sure a classifier is.
use qu_interp::Interp;

fn run(src: &str) -> Result<String, String> {
    let mut it = Interp::new();
    it.run(src).map_err(|e| e.msg)?;
    Ok(it.out)
}

fn ok(src: &str) -> String {
    run(src).unwrap_or_else(|e| panic!("{src}: {e}")).trim().to_string()
}

/// Three groups; the second column is in units a thousand times larger.
const GROUPS: &str = "seed(3)\nX = [randn(40, 2); randn(40, 2) + 4; randn(40, 2) - 4]\nX[:, 1] = 1000 * X[:, 1] + 5e4\ny = [zeros(40) + 2, zeros(40) + 5, zeros(40) + 7]\n";
/// Two classes that overlap.
const TWO: &str = "seed(8)\nX = [randn(100, 2); randn(100, 2) + 1.2]\nX[:, 0] = 1e-4 * X[:, 0]\ny = [zeros(100), ones(100)]\n";
/// A curve over a wide column, with noise of deviation 5 on a height of 50.
const CURVE: &str = "seed(5)\nX = [linspace(0, 6000, 150) as matrix(150, 1), 1e-3 * randn(150, 1)]\nt = 50 * sin(X[:, 0] / 1000)\ny = t + 5 * randn(150) + 300\n";

#[test]
fn classifiers_do_not_depend_on_the_units_of_the_columns() {
    for m in ["svm_model(X, y)", "svm_model(X, y, kernel=\"rbf\")", "svm_model(X, y, kernel=\"poly\")", "logistic_model(X, y)", "naive_bayes_model(X, y)"] {
        let hits: f64 = ok(&format!("{GROUPS}m = {m}\nprint(sum(m.predict(X) == y))")).parse().unwrap();
        assert!(hits >= 118.0, "{m}: {hits} of 120");
        let same = ok(&format!("{TWO}a = ({m}).predict(X)\nX[:, 0] = 1e7 * X[:, 0]\nprint(sum(a == ({m}).predict(X)))"));
        assert_eq!(same, "200", "{m}");
    }
}

#[test]
fn a_quick_network_learns_labels_like_every_other_classifier() {
    let hits: f64 = ok(&format!("{GROUPS}m = quick_mlp(X, y, kind=\"classification\", seed=1)\nprint(sum(m.predict(X) == y))")).parse().unwrap();
    assert!(hits >= 118.0, "{hits} of 120");
    let more = ok(&format!(
        "{GROUPS}m = quick_mlp(X, y, n_classes=3, seed=1)\np = m.predict(X, proba=true)\n\
         print(m.classes, cols(p), max(abs(sum(p, axis=1) - 1)) < 1e-12, m.score(X, y) > 0.98, length(m.loss_history))\n\
         print(sum(softmax_rows(m.net.predict(X)) - p) < 1e-9, m.predict([0, 5e4]), m.predict([4, 5.4e4]))"
    ));
    assert_eq!(more, "[2, 5, 7] 3 true true 200\ntrue [2] [5]");
    // Labels 0 and 1 are seen as such, and the probability is one number.
    let two = ok(&format!("{TWO}m = quick_mlp(X, y, seed=1, kind=\"classification\")\np = m.predict(X, proba=true)\nprint(sum((p > 0.5) == (m.predict(X) == 1)), roc_curve(y, p).auc > 0.85)"));
    assert_eq!(two, "200 true");
    let seen = ok(&format!("{TWO}print(quick_mlp(X, y, seed=1, epochs=5).classes)"));
    assert!(seen.contains("inferred kind=\"classification\"") && seen.ends_with("[0, 1]"), "{seen}");
    // As numbers when asked for, and with a column for each class as before.
    assert_eq!(ok(&format!("{TWO}print(length(unique(quick_mlp(X, y, kind=\"regression\", seed=1).predict(X))) > 100)")), "true");
    assert_eq!(ok(&format!("{TWO}Y = [1 - y as matrix(200, 1), y as matrix(200, 1)]\nprint(cols(quick_mlp(X, Y, seed=1, epochs=5).predict(X)))")), "2");
    // A class that no row has.
    assert_eq!(ok(&format!("{TWO}print(quick_mlp(X, y, n_classes=3, seed=1, epochs=5).classes)")), "[0, 1, 2]");
    for (call, says) in [
        ("quick_mlp(X, y + 5, n_classes=3)", "2 different labels, but n_classes=3"),
        ("quick_mlp(X, [1 - y as matrix(200, 1), y as matrix(200, 1)], n_classes=3)", "a column for each class"),
        ("quick_mlp(X, [1 - y as matrix(200, 1), y as matrix(200, 1)], kind=\"regression\")", "one number per row"),
        ("quick_mlp(X, y, kind=\"regression\", epochs=5).predict(X, proba=true)", "softmax_rows"),
    ] {
        let why = run(&format!("{TWO}print({call})")).unwrap_err();
        assert!(why.contains(says), "{call}: {why}");
    }
}

#[test]
fn regressors_do_not_depend_on_the_units_either() {
    for (m, least) in [("svr_model(X, y, kernel=\"rbf\")", 0.98), ("quick_mlp(X, y, seed=1)", 0.9), ("gaussian_process(X, y)", 0.99)] {
        let r2: f64 = ok(&format!("{CURVE}m = {m}\nprint(r2(t + 300, m.predict(X)))")).parse().unwrap();
        assert!(r2 > least, "{m}: {r2}");
    }
    // The straight line knows its own coefficients.
    let line = ok("x = linspace(0, 1000, 50)\nm = svr_model(x, 3 * x + 7, epsilon=0.01, C=1000)\nprint(round(m.coef[0], 2), round(m.intercept, 0), m.converged)");
    assert_eq!(line, "3 7 true");
}

#[test]
fn a_gaussian_process_finds_the_noise_and_keeps_what_it_is_given() {
    let noise: f64 = ok(&format!("{CURVE}print(sqrt(gaussian_process(X, y).noise))")).parse().unwrap();
    assert!((noise - 5.0).abs() < 1.0, "{noise}");
    assert_eq!(ok(&format!("{CURVE}m = gaussian_process(X, y, length_scale=[900, 1], noise=25)\nprint(m.length_scale, m.noise)")), "[900, 1] 25");
    assert_eq!(ok(&format!("{CURVE}m = gaussian_process(X, y, optimize=false)\nprint(m.sigma_f, m.noise)")), "1 1e-08");
    assert!(run(&format!("{CURVE}gaussian_process(X, y, length_scale=[1, 2, 3])")).unwrap_err().contains("one per column"));
    assert!(run(&format!("{CURVE}gaussian_process(X, y, noise=-1)")).unwrap_err().contains("noise"));
}

#[test]
fn probabilities_add_up_and_agree_with_the_labels() {
    let models = [
        "logistic_model(X, y)", "naive_bayes_model(X, y)", "lda_model(X, y)", "qda_model(X, y)", "knn_model(X, y, 5, kind=\"classification\")",
        "tree_model(X, y, max_depth=2, kind=\"classification\")", "random_forest_model(X, y, 25, seed=1, kind=\"classification\")",
    ];
    for m in models {
        let out = ok(&format!("{GROUPS}m = {m}\np = m.predict(X, proba=true)\nprint(size(p), max(abs(sum(p, axis=1) - 1)) < 1e-12, sum(m.classes[argmax(p, axis=1)] == m.predict(X)))"));
        assert_eq!(out, "[120, 3] true 120", "{m}");
        let two = ok(&format!("{TWO}m = {m}\np = m.predict(X, proba=true)\nprint(size(p), sum((p > 0.5) == (m.predict(X) == 1)) > 195, roc_auc(y, p) > 0.8)"));
        assert_eq!(two, "[200, 1] true true", "{m}");
    }
    let boost = ok(&format!("{TWO}m = gradient_boosting_model(X, y, 30, kind=\"classification\")\nprint(sum((m.predict(X, proba=true) >= 0.5) == (m.predict(X) == 1)))"));
    assert_eq!(boost, "200");
    assert_eq!(ok(&format!("{GROUPS}m = gmm_model(X, 3)\np = m.predict(X, proba=true)\nprint(sum(argmax(p, axis=1) == m.predict(X)))")), "120");
}

/// By hand: three of the four rows left of the split are of class 1.
#[test]
fn a_leaf_gives_the_share_of_its_rows() {
    let out = ok("X = [1; 2; 3; 4; 10; 11; 12]\ny = [1, 0, 1, 1, 0, 0, 0]\nm = tree_model(X, y, max_depth=1, kind=\"classification\")\nprint(m.predict([2.5; 12], proba=true))");
    assert_eq!(out, "[0.75, 0]");
}

#[test]
fn models_without_probabilities_say_what_to_use() {
    let err = |s: &str| run(&format!("{TWO}{s}")).unwrap_err();
    assert!(err("svm_model(X, y).predict(X, proba=true)").contains("decision=true"));
    assert!(err("ols_model(X, y).predict(X, proba=true)").contains("ols"));
    assert!(err("lda_model(X, y).predict(X, decision=true)").contains("SVM"));
    let agree = ok(&format!("{TWO}m = svm_model(X, y)\nprint(sum((m.predict(X, decision=true) >= 0) == (m.predict(X) == 1)))"));
    assert_eq!(agree, "200");
}

/// With labels in place of probabilities an AUC knows a single threshold.
#[test]
fn cross_validation_measures_how_sure_a_model_is() {
    for m in ["logistic_model", "svm_model", "naive_bayes_model", "lda_model"] {
        let auc: f64 = ok(&format!("{TWO}print(cross_val({m}, X, y, metric=\"roc_auc\", seed=1).mean)")).parse().unwrap();
        assert!(auc > 0.86, "{m}: {auc}");
    }
    let brier: f64 = ok(&format!("{TWO}print(cross_val(logistic_model, X, y, metric=\"brier\", seed=1).mean)")).parse().unwrap();
    assert!(brier < 0.17, "{brier}");
    assert!(run(&format!("{TWO}cross_val(svm_model, X, y, metric=\"brier\")")).unwrap_err().contains("probabilities"));
}

#[test]
fn a_fitted_pipeline_gives_probabilities_too() {
    let out = ok("seed(1)\nX = [randn(30, 2); randn(30, 2) + 3]\ny = [zeros(30), ones(30)]\ntwice(X) := 2 * X\nm = pipeline(\"twice\", \"logistic_model\").fit(X, y)\nd = logistic_model(2 * X, y)\nprint(max(abs(m.predict(X, proba=true) - d.predict(2 * X, proba=true))) < 1e-9)");
    assert_eq!(out, "true");
}

#[test]
fn a_vector_beside_columns_is_a_column() {
    assert_eq!(ok("x = [2, 3, 4]\nprint([ones(3, 1), x], [x, ones(3, 1), 2 * x], hstack(ones(3, 1), x))"), "[1, 2; 1, 3; 1, 4] [2, 1, 4; 3, 1, 6; 4, 1, 8] [1, 2; 1, 3; 1, 4]");
    assert_eq!(ok("x = [2, 3]\nprint([x, x], [x; x])"), "[2, 3, 2, 3] [2, 3; 2, 3]");
    assert!(run("[ones(3, 1), [1, 2]]").unwrap_err().contains("row counts"));
    assert!(run("[ones(3, 1), ones(1, 3)]").unwrap_err().contains("row counts"));
}

/// What the rounding leaves of a column of 0.3 is no signal; a small change of
/// a large number is one.
#[test]
fn a_constant_column_says_nothing_and_a_small_change_does() {
    let with = |c: &str| format!("{TWO}Z = [X, {c} + zeros(200, 1)]\nZ[:, 2] = {c}\n");
    for m in ["naive_bayes_model(A, y)", "logistic_model(A, y, l2=0)", "svm_model(A, y)", "svm_model(A, y, kernel=\"rbf\", gamma=0.5)"] {
        for c in ["0.3", "9.81", "1e9"] {
            let same = ok(&format!("{}A = X\na = ({m}).predict(X)\nA = Z\nm = {m}\nprint(sum(a == m.predict(Z)))", with(c)));
            assert_eq!(same, "200", "{m} with a column of {c}");
        }
    }
    assert_eq!(ok(&format!("{}m = logistic_model(Z, y, l2=0)\nprint(m.coef[2], m.converged, max(abs(m.coef)) < 1e6)", with("0.3"))), "0 true true");
    // Ten megahertz with a drift of microhertz, and a time stamp in ns.
    let drift = "seed(2)\nX = linspace(0, 1, 60) as matrix(60, 1)\ny = 1e7 + 4e-6 * sin(5 * X[:, 0])\n";
    let fit: f64 = ok(&format!("{drift}print(svr_model(X, y, kernel=\"rbf\", C=10).score(X, y))")).parse().unwrap();
    assert!(fit > 0.95, "{fit}");
    let time = "t = 1.8e18 + 1e6 * (0 to 99)\nX = t as matrix(100, 1)\ny = sin((0 to 99) / 15)\n";
    let fit: f64 = ok(&format!("{time}print(svr_model(X, y, kernel=\"rbf\", C=10).score(X, y))")).parse().unwrap();
    assert!(fit > 0.95, "{fit}");
}

/// Farad and ampere are small numbers.
#[test]
fn regression_does_not_depend_on_the_unit_of_the_answer() {
    for kernel in ["linear", "rbf"] {
        let r = ok(&format!(
            "seed(1)\nX = randn(60, 2)\ny = X[:, 0] + 0.2 * randn(60)\na = svr_model(X, y, kernel=\"{kernel}\")\nb = svr_model(X, 1e-12 * y, kernel=\"{kernel}\")\n\
             print(length(a.dual_coef) == length(b.dual_coef), max(abs(a.predict(X) - 1e12 * b.predict(X))) < 5e-3)"
        ));
        assert_eq!(r, "true true", "{kernel}");
    }
}

#[test]
fn the_labels_may_be_any_two_numbers() {
    for m in ["tree_model(X, y, kind=\"classification\")", "random_forest_model(X, y, 15, seed=1, kind=\"classification\")", "knn_model(X, y, 5, kind=\"classification\")", "logistic_model(X, y)", "svm_model(X, y)"] {
        let r = ok(&format!("{TWO}m = {m}\na = m.predict(X)\ns = m.score(X, y)\ny = 0.5 + 0.4 * y\nm = {m}\nprint(max(abs(m.predict(X) - 0.5 - 0.4 * a)) < 1e-12, abs(m.score(X, y) - s) < 1e-12)"));
        assert_eq!(r, "true true", "{m}");
    }
    // Scores that ask for a probability take the larger label.
    for metric in ["roc_auc", "brier"] {
        let r = ok(&format!(
            "{TWO}f(X, y) := logistic_model(X, y)\na = cross_val(f, X, y, seed=1, metric=\"{metric}\").mean\nb = cross_val(f, X, 2 * y - 1, seed=1, metric=\"{metric}\").mean\n\
             c = learning_curve(f, X, y + 1, sizes=[1.0], seed=1, metric=\"{metric}\").val_mean[0]\nprint(abs(a - b) < 1e-9, abs(a - c) < 0.05)"
        ));
        assert_eq!(r, "true true", "{metric}");
    }
    for (call, says) in [
        ("cross_val(logistic_model, X, floor(3 * rand(200)), metric=\"brier\")", "two classes and the model knows 3"),
        ("cross_val(svm_model, X, y, metric=\"brier\")", "knows no probabilities"),
        ("brier(2 * y - 1, y)", "labels must be 0 or 1"),
        ("svm_model(X, map(y, v => \"class {v}\"))", "label_encode(y)"),
        ("svm_model(X, y, kernel=\"poly\", degree=2.5)", "whole number"),
        ("svm_model(X, y, scale=\"false\")", "true or false"),
        ("gaussian_process(X, y, optimize=\"no\")", "true or false"),
        ("gaussian_process(X, y).predict(X, proba=true)", "predicts numbers"),
        ("logistic_model(X, y).predict(X, variance=true)", "proba=true"),
    ] {
        let why = run(&format!("{TWO}print({call})")).unwrap_err();
        assert!(why.contains(says), "{call}: {why}");
    }
}

#[test]
fn a_setting_without_a_score_is_not_the_best_one() {
    let search = |list: &str| run(&format!("{TWO}y = 1.0 * X[:, 1]\nf(X, y, p) := ols_model(X, p.times * y)\nr = grid_search(f, X, y, {{times = {list}}}, metric=\"r2\", seed=1)\nprint(r.scores, r.best_params.times)"));
    assert_eq!(search("[nan, 1, 0.5]").map(|s| s.trim().ends_with(" 1")), Ok(true));
    let why = search("[nan]").unwrap_err();
    assert!(why.contains("every setting has the score nan"), "{why}");
}

/// A comparison with nan is always false, so a tree went right and a vote named
/// the smallest label.
#[test]
fn a_gap_in_a_row_gives_no_label() {
    let q = "q = [nan, nan; nan, 1.0; 2e-4, 2.0]\n";
    for m in [
        "quick_mlp(X, y, seed=1, kind=\"classification\", epochs=50)",
        "svm_model(X, y)",
        "logistic_model(X, y)",
        "naive_bayes_model(X, y)",
        "lda_model(X, y)",
        "qda_model(X, y)",
        "knn_model(X, y, 3, kind=\"classification\")",
        "tree_model(X, y, kind=\"classification\")",
        "random_forest_model(X, y, 9, kind=\"classification\")",
        "gradient_boosting_model(X, y, 9, kind=\"classification\", method=\"exact\")",
        "kmeans_model(X, 2)",
    ] {
        let r = ok(&format!("{TWO}{q}p = ({m}).predict(q)\nprint(isnan(p))"));
        assert_eq!(r, "[T, T, F]", "{m}");
        if !m.starts_with("svm") && !m.starts_with("kmeans") {
            assert_eq!(ok(&format!("{TWO}{q}p = ({m}).predict(q, proba=true)\nprint(isnan(p))")), "[T, T, F]", "{m}");
        }
        // In the rows to learn from it is an error that names the row.
        let why = run(&format!("{TWO}X[4, 0] = nan\n{m}")).unwrap_err();
        assert!(why.to_lowercase().contains("nan"), "{m}: {why}");
    }
    let why = run(&format!("{TWO}y[2] = nan\nnaive_bayes_model(X, y)")).unwrap_err();
    assert!(why.contains("row 2"), "{why}");
}

#[test]
fn discriminants_do_not_depend_on_the_units() {
    for m in ["lda_model(X, y)", "qda_model(X, y)"] {
        let r = ok(&format!(
            "{TWO}X[:, 0] = 1e4 * X[:, 0]\na = ({m}).predict(X)\np = ({m}).predict(X, proba=true)\nX[:, 0] = 1e-7 * X[:, 0]\nX[:, 1] = 1e7 * X[:, 1] + 1e9\nm = {m}\n\
             print(sum(a == m.predict(X)), max(abs(p - m.predict(X, proba=true))) < 1e-6)"
        ));
        assert_eq!(r, "200 true", "{m}");
    }
}

/// The likelihood has a second top where everything is noise.
#[test]
fn a_gaussian_process_follows_many_periods() {
    let r = ok("X = linspace(0, 1, 80) as matrix(80, 1)\ny = sin(2 * pi * 12 * X[:, 0])\nm = gaussian_process(X, y)\n\
                q = linspace(0.05, 0.95, 77) as matrix(77, 1)\nprint(max(abs(m.predict(q) - sin(2 * pi * 12 * q[:, 0]))) < 0.05)");
    assert_eq!(r, "true");
    // One value says nothing about the height, so far away nothing is known.
    let one = ok("m = gaussian_process([1.0] as matrix(1, 1), [3.0])\np = m.predict([1.0; 9.0], variance=true)\nprint(p[0, 0], p[1, 1] > 0.9, m.sigma_f)");
    assert!(one.contains("one value of y only") && one.ends_with("3 true 1"), "{one}");
}

#[test]
fn boosting_learns_a_rare_class() {
    let r = ok("seed(1)\nX = randn(1000, 2)\ny = 0 * X[:, 0]\nfor i in 0 to 9\n  X[i, 0] = 8 + i / 10\n  y[i] = 1\nend\n\
                m = gradient_boosting_model(X, y, 50, kind=\"classification\", min_samples_leaf=5)\nprint(m.predict([8.5, 0.0]), m.predict([8.5, 0.0], proba=true) > 0.9)");
    assert_eq!(r, "[1] [T]");
}

/// `converged` used to be false at the very minimum, where no step goes down.
#[test]
fn a_logistic_fit_knows_that_it_has_arrived() {
    let r = ok("bad = 0\nfor s in 1 to 40\n  seed(s)\n  X = randn(50, 3)\n  y = X[:, 0] + randn(50) > 0\n  for l in [0, 0.01, 1]\n    bad = bad + (logistic_model(X, 1 * y, l2=l).converged ? 0 : 1)\n  end\nend\nprint(bad)");
    assert_eq!(r, "0");
}

/// A column that hardly differs says nothing: neither to the fit nor later to
/// `predict`, which used to see values of a thousand in it.
#[test]
fn a_column_that_is_constant_changes_nothing() {
    let r = ok("a = linspace(-2, 2, 100)\ny = 1.0 * (a > 0)\nk = 0 * a\nfor i in 0 to 99\n  k[i] = 1.8e18 + 512.0 * ((i * 3) mod 8)\nend\n\
                X = [a as matrix(100, 1), k as matrix(100, 1)]\nA = a as matrix(100, 1)\n\
                for kern in [\"linear\", \"rbf\"]\n  print(sum(svm_model(X, y, kernel=kern).predict(X) == y), abs(svr_model(X, y, kernel=kern).score(X, y) - svr_model(A, y, kernel=kern).score(A, y)) < 1e-3)\nend\n\
                print(sum(quick_mlp(X, y, kind=\"classification\", seed=1).predict(X) == y))\n\
                g = gaussian_process(X, a, length_scale=[1, 1])\nprint(max(abs(gaussian_process(X, a).predict(X) - a)) < 0.01)");
    assert_eq!(r, "100 true\n100 true\n100\ntrue");
    for c in ["0.1", "0.3", "9.81"] {
        let data = format!("seed(1)\ny = 0 * (0 to 1999)\ny[500 to 1999] = 1\nb = randn(2000) + 2 * y\nZ = b as matrix(2000, 1)\nX = [Z, ({c} + 0 * y) as matrix(2000, 1)]\n");
        assert_eq!(ok(&format!("{data}print(max(abs(lda_model(X, y).predict(X, proba=true) - lda_model(Z, y).predict(Z, proba=true))) < 1e-9)")), "true", "{c}");
        let why = run(&format!("{data}qda_model(X, y)")).unwrap_err();
        assert!(why.contains("singular"), "{why}");
    }
}

/// The trees stopped at a gain below 1e-12, whatever `y` was measured in.
#[test]
fn trees_do_not_depend_on_the_unit_of_the_target() {
    for m in ["tree_model(X, y, kind=\"regression\")", "random_forest_model(X, y, kind=\"regression\", seed=1)", "gradient_boosting_model(X, y, kind=\"regression\")"] {
        for (scale, shift) in [("1e-9", "0"), ("1", "1e7"), ("1e9", "0")] {
            let r = ok(&format!("seed(1)\nX = randn(100, 2)\ny = {scale} * (2 * X[:, 0] - X[:, 1]) + {shift}\nprint(({m}).score(X, y) > 0.97)"));
            assert_eq!(r, "true", "{m} {scale} {shift}");
        }
    }
    // Equal answers are a leaf, also where their mean has a rounding error.
    assert_eq!(ok("m = tree_model((0 to 6) as matrix(7, 1), 0.1 + zeros(7), kind=\"regression\")\nprint(m.predict([2.0]))"), "[0.1]");
}

/// No single question helps with `a xor b`; the second one does.
#[test]
fn trees_learn_a_balanced_xor() {
    let data = "X = [0, 0; 0, 1; 1, 0; 1, 1; 0, 0; 0, 1; 1, 0; 1, 1]\ny = [0, 1, 1, 0, 0, 1, 1, 0]\n";
    for m in ["tree_model(X, y, kind=\"classification\")", "tree_model(X, y, kind=\"regression\")", "gradient_boosting_model(X, y, kind=\"classification\")"] {
        assert_eq!(ok(&format!("{data}print(({m}).predict(X))")), "[0, 1, 1, 0, 0, 1, 1, 0]", "{m}");
    }
}

#[test]
fn labels_of_any_kind_are_not_averaged_without_a_word() {
    let x = "X = (0 to 9) as matrix(10, 1)\ny = [-1, -1, -1, -1, -1, 1, 1, 1, 1, 1]\n";
    let r = ok(&format!("{x}print(knn_model(X, y, 5).predict([4.4]))"));
    assert!(r.contains("inferred kind=\"classification\"") && r.ends_with("[-1]"), "{r}");
    let r = ok(&format!("{x}knn_model(X, 5 + 2 * y, 5);"));
    assert!(r.contains("holds only the numbers 3, 7") && r.contains("kind=\"classification\""), "{r}");
    // Whoever asks for the accuracy has labels; whoever asks for the error has not.
    let r = ok(&format!("{x}for m in [\"accuracy\", \"mae\"]\n  print(cross_val(knn_model, X, 5 + 2 * y, 3, metric=m, shuffle=false).mean)\nend"));
    let r: Vec<f64> = r.lines().map(|l| l.parse().unwrap()).collect();
    assert_eq!(r[0], 1.0);
    assert!(r[1] > 0.1, "{r:?}");
}

/// Folds that miss a label: 0 and 2 alone look like two levels.
#[test]
fn a_fold_follows_the_whole_target() {
    let r = ok("X = [0; 0.1; 0.2; 0.3; 5; 5.1; 5.2; 5.3; 9; 9.1; 9.2; 9.3]\ny = [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2]\n\
                r = cross_val(knn_model, X, y, 1, folds=3, shuffle=false)\nprint(r.scores)\n\
                g = grid_search((X, y, p) => knn_model(X, y, p.k), X, y, {k = [1, 2]}, folds=3, shuffle=false)\nprint(g.scores)");
    assert_eq!(r.matches("note:").count(), 2, "{r}");
    assert!(r.contains("[0, 0, 0]") && r.ends_with("[0, 0]"), "{r}");
}

/// Noise as strong as the signal: the search ended at a length of 0.0007.
#[test]
fn a_gaussian_process_finds_the_curve_in_strong_noise() {
    let r = ok("seed(5)\nX = randn(100)\ny = sin(2 * X) + randn(100)\na = gaussian_process(X, y)\n\
                b = gaussian_process(X, y, length_scale=0.7, sigma_f=0.7, noise=1, optimize=false)\n\
                print(a.log_marginal_likelihood > b.log_marginal_likelihood, a.length_scale > 0.1)");
    assert_eq!(r, "true true");
}

#[test]
fn fields_and_messages_say_what_the_handbook_says() {
    let r = ok("seed(1)\nX = [randn(30, 2); randn(30, 2) + 4]\nm = gmm_model(X, 2, seed=1)\n\
                print(m.log_likelihood == m.score(X), m.log_likelihood_history[end] == m.log_likelihood)\n\
                n = naive_bayes_model([1, 5; 2, 5; 3, 5; 8, 5; 9, 6; 10, 7], [0, 0, 0, 1, 1, 1], smoothing=0.5)\nprint(round(n.variances[0, 0], 3), n.variances[0, 1] > 0)\n\
                x = linspace(0, 1, 50)\ns = svr_model(x as matrix(50, 1), 0.02 * x, scale=false)\nprint(abs(s.epsilon - 0.002 * std(x)) < 1e-5, s.r2 > 0.99)");
    assert_eq!(r, "true true\n7.125 true\ntrue true");
    let why = run("quick_mlp(randn(20, 2), [zeros(10), ones(10)], kind=\"regression\", n_classes=2)").unwrap_err();
    assert!(why.contains("n_classes=") && !why.contains("unknown"), "{why}");
    for m in ["knn_model(X, [0, 0, 1, 1], 1)", "dbscan(X, 1, 2)"] {
        let why = run(&format!("X = [1; 2; nan; 4]\n{m}")).unwrap_err();
        assert!(why.contains("row 2") && why.contains("nan"), "{why}");
    }
}

/// A target of 1e-13 is as good as one of 1: every test for "the rows agree"
/// is relative.
#[test]
fn trees_learn_a_target_of_any_size() {
    let out = ok(
        "seed(1)\nX = randn(200, 2)\ny = X[:,0] + 0.5*X[:,1]\n\
         for s in [1e-19, 1e-13, 1, 1e13]\n\
         print(tree_model(X, y*s).r2 > 0.99, random_forest_model(X, y*s, seed=1).r2 > 0.9, gradient_boosting_model(X, y*s).r2 > 0.9)\n\
         end\nprint(tree_model(X, y*0 + 0.3).depth)",
    );
    assert_eq!(out, "true true true\ntrue true true\ntrue true true\ntrue true true\n0");
}

/// `metric=` speaks of the target that is cross-validated, not of labels that
/// the fit function makes for a first stage.
#[test]
fn a_metric_does_not_change_a_model_inside_the_fit_function() {
    let src = |metric: &str| format!(
        "seed(2)\nX = randn(120, 2)\ny = zeros(120)\n\
         for i in 0 to 119\ny[i] = i mod 6\nX[i,0] = y[i] + 0.8*randn()\nend\n\
         stages = []\n\
         function hurdle(X, y)\nglobal stages\nfirst = knn_model(X, (y > 0) * 1, 5)\np = first.predict(X)\nstages = [stages, length(unique(p))]\nreturn ols_model(X[p == 1, :], y[p == 1])\nend\n\
         c = cross_val(hurdle, X, y, folds=3{metric})\nprint(maximum(stages))"
    );
    for metric in ["", ", metric=\"r2\"", ", metric=\"rmse\""] {
        let out = ok(&src(metric));
        assert_eq!(out.lines().last(), Some("2"), "{metric}: {out}");
    }
    // A choice of the rows is still the target itself.
    let out = ok(
        "seed(2)\nX = randn(90, 2)\ny = zeros(90)\nfor i in 0 to 89\ny[i] = i mod 3\nX[i,0] = y[i] + 0.1*randn()\nend\n\
         function f(X, y)\nreturn knn_model(X[y > 0, :], y[y > 0], 7)\nend\n\
         c = cross_val(f, X, y, folds=3, metric=\"rmse\")\nprint(c.mean > 0)",
    );
    assert_eq!(out, "true", "taken as a quantity, so without a note");
}

/// Exact data: simulations, and tables of a function. The search used to fail
/// on them without a word and kept the values it began with.
#[test]
fn a_gaussian_process_learns_data_without_noise() {
    let out = ok(
        "seed(3)\nX = randn(60, 2)\ng = gaussian_process(X, 2*X[:,0] + 1)\n\
         print(g.log_marginal_likelihood > 300, abs(g.predict([0.5, -1])[0] - 2) < 1e-4, g.noise < 1e-6)\n\
         t = linspace(0, 1, 30)\ng = gaussian_process(t, sin(9*t))\nq = linspace(0.02, 0.98, 50)\n\
         print(max(abs(g.predict(q) - sin(9*q))) < 1e-4)",
    );
    assert_eq!(out, "true true true\ntrue");
}

#[test]
fn a_length_scale_can_be_given_back() {
    let out = ok(
        "seed(3)\nX = randn(40, 3)\nfor i in 0 to 39\nX[i,1] = 0.3\nend\ny = sin(X[:,0]) + 0.1*randn(40)\n\
         g = gaussian_process(X, y)\nh = gaussian_process(X, y, length_scale=g.length_scale, sigma_f=g.sigma_f, noise=g.noise)\n\
         print(g.length_scale[1], abs(g.log_marginal_likelihood - h.log_marginal_likelihood) < 1e-9, max(abs(g.predict(X) - h.predict(X))) < 1e-9)\n\
         p = g.predict([nan, 0.3, 0; 0, 0.3, 0], variance=true)\nprint(isnan(p[0,0]), isnan(p[0,1]), isnan(p[1,1]))",
    );
    assert_eq!(out, "inf true true\ntrue true false");
}

/// More training makes a network better or leaves it as good, whatever the
/// units of the columns, and says so in the units of y.
#[test]
fn quick_mlp_can_be_trained_on() {
    let out = ok(
        "seed(2)\nr = rand(200)\nX = zeros(200, 2)\nX[:,0] = 200 + 100*r\nX[:,1] = 0.001*rand(200)\ny = 2*X[:,0] + 5\n\
         m = quick_mlp(X, y, kind=\"regression\", seed=1)\n\
         a = m.fit(X, y, epochs=1)\nb = m.fit(X, y, epochs=100, validation=(X, y))\nc = b.fit(X, y, epochs=20, lr=0.001)\n\
         print(r2(y, m.predict(X)) > 0.99, r2(y, a.predict(X)) > 0.99, r2(y, b.predict(X)) > 0.999, r2(y, c.predict(X)) > 0.999)\n\
         e = mean((y - b.predict(X)).^2)\n\
         print(b.loss_history[0] < 2 * m.loss_history[end], abs(b.val_loss_history[end] - e) < 1e-6 * (1 + e), b.loss_history[end] < 3*e + 1)",
    );
    assert_eq!(out, "true true true true\ntrue true true");
    let out = ok(
        "seed(4)\nX = randn(150, 2)*[1000, 0; 0, 0.01]\ny = 3 + 4*((X[:,0]/1000 + X[:,1]*100) > 0)\n\
         m = quick_mlp(X, y, kind=\"classification\", seed=1, epochs=20)\nb = m.fit(X, y, epochs=200, validation=(X, y))\n\
         print(b.net.val_accuracy_history[end] == accuracy(y, b.predict(X)))\n\
         print(accuracy(y, b.predict(X)) >= accuracy(y, m.predict(X)), accuracy(y, b.predict(X)) > 0.97, b.loss_history[end] < m.loss_history[end], unique(b.predict(X)))\n\
         try\nm.fit(X, y + 1)\ncatch why\nprint(why.message)\nend",
    );
    assert!(out.starts_with("true\ntrue true true [3, 7]\n") && out.contains("has learnt the labels 3, 7, and y has"), "{out}");
}

/// `compile` says how to train; the second `fit` holds to it as well.
#[test]
fn a_second_fit_keeps_loss_and_optimizer() {
    let out = ok(
        "seed(5)\nX = randn(60, 2)\ny = (X[:,0] > 0) * 1\n\
         net = input(2) |> dense(8, activation=\"relu\") |> dense(2) |> compile(loss=\"cross_entropy\", optimizer=adam(lr=0.02))\n\
         a = net.fit(X, y, epochs=30)\nb = a.fit(X, y, epochs=30)\nprint(b.loss, b.optimizer.lr, b.loss_history[0] < a.loss_history[0], b.loss_history[end] < a.loss_history[end])",
    );
    assert_eq!(out, "cross_entropy 0.02 true true");
}

/// With and without enough steps, the number belongs to the model.
#[test]
fn the_likelihood_of_a_mixture_is_that_of_the_model() {
    let out = ok(
        "seed(1)\nX = [randn(40,2); randn(40,2)+1]\nfor n in [1, 2, 100]\ng = gmm_model(X, 3, seed=1, max_iter=n)\nprint(abs(g.log_likelihood - g.score(X)) < 1e-6)\nend",
    );
    assert_eq!(out, "true\ntrue\ntrue");
}

/// A table brings names. The columns were taken by their place, so the same
/// table in another order gave another answer, without a word.
#[test]
fn a_model_finds_the_columns_of_a_table_by_name() {
    let data = "seed(1)\na = randn(120)\nb = 3 * randn(120)\ny = 5 * a - b\nl = 1 * (y > 0)\nt = table(a=a, b=b)\nu = table(b=b, extra=y, a=a)\n";
    for m in [
        "ols_model(t, y)", "ridge_model(t, y, 0.1)", "svr_model(t, y)", "tree_model(t, y)", "random_forest_model(t, y, 9)",
        "gradient_boosting_model(t, y, 9)", "knn_model(t, y, 3)", "gaussian_process(t, y, optimize=false)", "quick_mlp(t, y, epochs=5)",
        "pls_model(t, y, 1)", "logistic_model(t, l)", "svm_model(t, l)", "naive_bayes_model(t, l)", "lda_model(t, l)", "qda_model(t, l)",
        "quick_mlp(t, l, epochs=5, kind=\"classification\")", "kmeans_model(t, 3)", "kmedoids_model(t, 3)", "gmm_model(t, 2)", "pca_model(t, 2)",
        "isolation_forest(t)", "quick_mlp(t, y, epochs=5).fit(t, y, epochs=2)",
    ] {
        let r = ok(&format!("{data}seed(1)\nm = {m}\np = m.predict(t)\nq = m.predict(u)\nprint(max(abs(p - q)) < 1e-12, max(abs(p)) > 0, m.feature_names)"));
        assert!(r.ends_with("true true (\"a\", \"b\")"), "{m}: {r}");
    }
    let r = ok(&format!("{data}m = logistic_model(t, l)\nprint(m.score(u, l) == m.score(t, l), all(m.predict(u, proba=true) == m.predict(t, proba=true)))"));
    assert_eq!(r, "true true");
    let why = run(&format!("{data}ols_model(t, y).predict(table(a=a, c=b))")).unwrap_err();
    assert!(why.contains("learned from the columns a, b") && why.contains("has no `b`") && why.contains("a, c"), "{why}");
    // Scaling is learned for each column as well.
    let r = ok(&format!("{data}s = fit_scaler(t)\nprint(all(s.transform(u) == s.transform(t)), size(s.transform(u)))"));
    assert_eq!(r, "true [120, 2]");
    // A matrix has no names; it goes by place, as ever.
    assert_eq!(ok(&format!("{data}m = ols_model(t, y)\nprint(max(abs(m.predict([1, 2; 3, 4]) - [3, 11])) < 1e-9)")), "true");
}
