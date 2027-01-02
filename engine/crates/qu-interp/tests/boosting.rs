//! `gradient_boosting_model`: regression, two and many classes, missing
//! values, categories, stopping in time, and the same answer every time.
use qu_interp::Interp;

fn run(src: &str) -> Result<String, String> {
    let mut it = Interp::new();
    it.run(src).map_err(|e| e.msg)?;
    Ok(it.out)
}

fn ok(src: &str) -> String {
    run(src).unwrap_or_else(|e| panic!("{src}: {e}")).trim().to_string()
}

fn number(src: &str) -> f64 {
    let out = ok(src);
    out.lines().last().unwrap().parse().unwrap_or_else(|_| panic!("{src}: {out}"))
}

/// A curve in two of four columns, 600 rows to learn from and 300 new ones.
const CURVE: &str = "seed(4)\nZ = rand(900, 4)\nt = sin(6 * Z[:, 0]) + 2 * Z[:, 1] .^ 2\nw = t + 0.2 * randn(900)\n\
                     X = Z[0:599, :]\ny = w[0:599]\nXn = Z[600:899, :]\ntn = t[600:899]\n";
/// Four groups, one in each quarter of the plane.
const FOUR: &str = "seed(6)\nZ = 2 * rand(900, 3) - 1\nc = 3 + 2 * (Z[:, 0] > 0) + (Z[:, 1] > 0)\nX = Z[0:599, :]\ny = c[0:599]\nXn = Z[600:899, :]\nyn = c[600:899]\n";

#[test]
fn numbers_two_classes_and_many() {
    let r2 = number(&format!("{CURVE}m = gradient_boosting_model(X, y)\nprint(r2(tn, m.predict(Xn)))"));
    assert!(r2 > 0.95, "{r2}");
    let four = number(&format!("{FOUR}m = gradient_boosting_model(X, y, kind=\"classification\")\nprint(m.score(Xn, yn))"));
    assert!(four > 0.96, "{four}");
    let shape = ok(&format!("{FOUR}m = gradient_boosting_model(X, y, 20, kind=\"classification\")\np = m.predict(Xn, proba=true)\nprint(m.classes, cols(p), max(abs(sum(p, axis=1) - 1)) < 1e-12)"));
    assert_eq!(shape, "[3, 4, 5, 6] 4 true");
    let two = ok(&format!("{FOUR}y = 1 * (y > 4)\nyn = 1 * (yn > 4)\nm = gradient_boosting_model(X, y, kind=\"classification\")\np = m.predict(Xn, proba=true)\nprint(m.score(Xn, yn) > 0.98, sum((p >= 0.5) == (m.predict(Xn) == 1)), roc_auc(yn, p) > 0.99)"));
    assert_eq!(two, "true 300 true");
}

#[test]
fn every_loss_aims_at_its_own_value() {
    // Skewed noise: the mean, the median and the 0.9 quantile are 1, 0.69, 2.3.
    let data = "seed(9)\nX = rand(3000, 1)\ny = -log(rand(3000))\n";
    for (option, want) in [("", 1.0), (", loss=\"absolute\"", 0.693), (", quantile=0.9", 2.303), (", loss=\"quantile\", quantile=0.25", 0.288)] {
        let got = number(&format!("{data}m = gradient_boosting_model(X, y, 30{option})\nprint(mean(m.predict(X)))"));
        assert!((got - want).abs() < 0.12, "{option}: {got}, not {want}");
    }
    let counts = number("seed(3)\nX = rand(2000)\ny = floor(exp(2 * X) + rand(2000))\nm = gradient_boosting_model(X, y, loss=\"poisson\")\nprint(mean(abs(m.predict([0.1; 0.5; 0.9]) - [1.22, 2.72, 6.05])))");
    assert!(counts < 0.35, "{counts}");
}

#[test]
fn a_missing_value_goes_where_it_helps() {
    // Whether the first column is missing is all that matters.
    let r = ok("seed(2)\nX = randn(400, 2)\ny = 0 * X[:, 0]\nfor i in 0 to 399 step 3\n  X[i, 0] = nan\n  y[i] = 5\nend\n\
                m = gradient_boosting_model(X, y, kind=\"regression\")\nprint(round(m.predict([nan, 0.1; 0.3, 0.1; -2.0, 0.1]), 1))");
    assert_eq!(r, "[5, 0, 0]");
    let label = ok("seed(2)\nX = randn(400, 2)\ny = 0 * X[:, 0]\nfor i in 0 to 399 step 3\n  X[i, 0] = nan\n  y[i] = 1\nend\n\
                    m = gradient_boosting_model(X, y, kind=\"classification\")\nprint(m.predict([nan, 0.1; 0.3, 0.1]), m.predict([nan, 0.1; 0.3, 0.1], proba=true) > 0.5)");
    assert_eq!(label, "[1, 0] [T, F]");
}

/// Ten rows of 5000. One step of Newton's method was so long there that the
/// model was sure of everything after the first tree: the loss was 50 times
/// that of a model that always says "one in 500".
#[test]
fn a_very_rare_class_does_not_blow_the_model_up() {
    let r = ok("worst = 0\nfor s in 1 to 4\n  seed(s)\n  X = randn(5000, 4)\n  y = zeros(5000)\n  for i in 0 to 9\n    y[i] = 1\n    X[i, 0] = X[i, 0] + 4\n    X[i, 1] = X[i, 1] + 2\n  end\n  Z = randn(5000, 4)\n\
                  p = gradient_boosting_model(X, y, kind=\"classification\").predict(Z, proba=true)\n  worst = maximum(worst, mean(-log(1 - p)))\nend\nprint(worst < 0.02)");
    assert_eq!(r, "true");
}

/// The mean of counts of a rare event, which the first trees overshot by far.
#[test]
fn counts_of_a_rare_event_stay_near_their_mean() {
    let r = ok("worst = 0\nfor s in 1 to 4\n  seed(s)\n  X = randn(4000, 2)\n  rate(X) := 0.02 * exp(2 * X[:, 0])\n  y = 1 * (rand(4000) < rate(X))\n  Z = randn(4000, 2)\n\
                  m = gradient_boosting_model(X, y, loss=\"poisson\").predict(Z)\n  worst = maximum(worst, max(m))\nend\nprint(worst < 20)");
    assert_eq!(r, "true");
}

/// Two switches that only act together, as numbers and as words.
#[test]
fn a_complete_experiment_is_learned() {
    let data = "a = [0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1]\nb = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1]\ny = [1.5, 4, 4, 1.5, 1.5, 4, 4, 1.5, 1.5, 4, 4, 1.5]\nwords = [\"low\", \"high\"]\n";
    for x in ["[a as matrix(12, 1), b as matrix(12, 1)]", "table(a=map(a, i => words[i]), b=map(b, i => words[i]))"] {
        let r = ok(&format!("{data}X = {x}\nm = gradient_boosting_model(X, y, kind=\"regression\")\nprint(max(abs(m.predict(X) - y)) < 0.01, round(sum(m.importance), 6))"));
        assert_eq!(r, "true 1", "{x}");
    }
}

/// A gap where there was none, and a category that is new.
#[test]
fn what_the_model_has_never_seen_is_said() {
    let r = ok(&format!("{TOWNS}m = gradient_boosting_model(t, y)\np = m.predict(table(town=[\"Paris\", \"Aachen\"], x=[0.0, 0.0]))\nprint(length(p))"));
    assert!(r.contains("column 0 (`town`)") && r.contains("new to the model") && r.ends_with('2'), "{r}");
    let r = ok(&format!("{TOWNS}m = gradient_boosting_model(table(k=k, x=x), y, categories=\"k\")\nprint(m.predict([17, 0.3]) == m.predict([nan, 0.3]))"));
    assert!(r.contains("column 0") && r.ends_with("[T]"), "{r}");
    let r = ok("seed(2)\nX = randn(200, 2)\nX[0:20, 1] = nan\nm = gradient_boosting_model(X, X[:, 0])\nprint(length(m.predict([0.1, nan])), m.missing_in)");
    assert_eq!(r, "1 [1]");
}

/// The names have no order that a cut could use.
const TOWNS: &str = "seed(5)\nnames = [\"Berlin\", \"Aachen\", \"Chemnitz\", \"Dresden\", \"Essen\", \"Fulda\"]\nk = floor(6 * rand(600))\nx = randn(600)\n\
                     town = map(k, i => names[i])\ny = [3, 0, 3, 0, 3, 0][k] + 0.5 * x\nt = table(town=town, x=x)\n";

#[test]
fn text_in_a_table_is_a_category() {
    let r = ok(&format!(
        "{TOWNS}m = gradient_boosting_model(t, y)\nq = table(town=[\"Aachen\", \"Berlin\", \"Paris\"], x=[0.0, 0.0, 0.0])\np = m.predict(q)\n\
         print(abs(p[0]) < 0.3, abs(p[1] - 3) < 0.3, m.categories, m.feature_names, m.score(t, y) > 0.97)"
    ));
    assert!(r.ends_with("true true [0] (\"town\", \"x\") true"), "{r}");
    // Numbers that are names, by the number of the column or by its name.
    for (x, which) in [("[k as matrix(600, 1), x as matrix(600, 1)]", "[0]"), ("table(k=k, x=x)", "\"k\""), ("table(k=k, x=x)", "[\"k\"]")] {
        let r = ok(&format!("{TOWNS}X = {x}\nm = gradient_boosting_model(X, y, 60, categories={which}, max_leaves=4)\nprint(m.categories, m.score(X, y) > 0.95)"));
        assert_eq!(r, "[0] true", "{which}");
    }
    let why = run(&format!("{TOWNS}gradient_boosting_model(t, y, 5).predict(table(town=[1.0], x=[0.0]))")).unwrap_err();
    assert!(why.contains("town") && why.contains("had text"), "{why}");
}

#[test]
fn it_stops_when_new_trees_help_no_more() {
    let r = ok(&format!("{CURVE}m = gradient_boosting_model(X, y, early_stopping=true, seed=1)\nh = m.validation_loss_history\nprint(m.n_trees < 500, m.n_trees > 10, argmin(h) + 1 == m.n_trees, r2(tn, m.predict(Xn)) > 0.94)"));
    assert_eq!(r, "true true true true");
    let slow = ok(&format!("{CURVE}a = gradient_boosting_model(X, y, 400, early_stopping=5, seed=1).n_trees\nb = gradient_boosting_model(X, y, 400, seed=1).n_trees\nprint(a < b, b)"));
    assert_eq!(slow, "true 400");
}

/// Sums of many numbers must not depend on how many cores add them.
#[test]
fn the_same_answer_every_time_and_after_saving() {
    let twice = ok(&format!(
        "{CURVE}f() := gradient_boosting_model(X, y, 40, subsample=0.7, colsample=0.5, seed=3).predict(Xn)\na = f()\nprint(all(a == f()), all(a == gradient_boosting_model(X, y, 40, subsample=0.7, colsample=0.5, seed=4).predict(Xn)))"
    ));
    assert_eq!(twice, "true false");
    let path = std::env::temp_dir().join(format!("qu_boost_{}.json", std::process::id()));
    let p = path.to_string_lossy().replace('\\', "/");
    let kept = ok(&format!("{TOWNS}m = gradient_boosting_model(t, y, 30)\np = m.predict(t)\nq = m\nsave(\"{p}\", m, p, replace=true)\nm = 0\nload(\"{p}\")\nprint(all(m.predict(t) == p), sum(abs(p)) > 0)"));
    let _ = std::fs::remove_file(path);
    assert_eq!(kept, "true true");
}

#[test]
fn it_works_where_models_are_compared() {
    let r = ok(&format!(
        "{FOUR}y = 1 * (y > 4)\nf(X, y, p) := gradient_boosting_model(X, y, p.n, kind=\"classification\")\ng = grid_search(f, X, y, {{n = [1, 40]}}, metric=\"brier\", seed=1)\n\
         print(g.best_params.n, g.best_score < 0.05, cross_val(gradient_boosting_model, X, y, 30, seed=1).mean > 0.95)"
    ));
    assert!(r.ends_with("40 true true"), "{r}");
    let old = number(&format!("{CURVE}m = gradient_boosting_model(X, y, 100, method=\"exact\", max_depth=3)\nprint(r2(tn, m.predict(Xn)))"));
    assert!(old > 0.9, "{old}");
}

#[test]
fn the_important_columns_are_named() {
    let r = ok(&format!("{CURVE}m = gradient_boosting_model(X, y)\ni = m.importance\nprint(length(i), abs(sum(i) - 1) < 1e-9, i[0] + i[1] > 0.9)"));
    assert_eq!(r, "4 true true");
}

#[test]
fn a_wrong_option_says_what_is_right() {
    for (call, says) in [
        ("gradient_boosting_model(X, y, 0)", "at least 1"),
        ("gradient_boosting_model(X, y, loss=\"huber\")", "\"absolute\""),
        ("gradient_boosting_model(X, y, loss=\"quantile\")", "quantile=0.9"),
        ("gradient_boosting_model(X, y, quantile=90)", "between 0 and 1"),
        ("gradient_boosting_model(X, -1 - y .^ 2, loss=\"poisson\")", "0 or larger"),
        ("gradient_boosting_model(X, y, subsample=2)", "at most 1"),
        ("gradient_boosting_model(X, y, learning_rate=0)", "larger than 0"),
        ("gradient_boosting_model(X, y, learning_rate=inf)", "a number larger than 0"),
        ("gradient_boosting_model(X, y, learning_rate=nan, method=\"exact\")", "must be positive"),
        ("gradient_boosting_model(X, y, early_stopping=-3)", "found -3"),
        ("gradient_boosting_model(X, y, categories=true)", "0 to 3"),
        ("gradient_boosting_model(X, y, categories=[true, false])", "2 times true or false"),
        ("gradient_boosting_model(X, y, max_bins=1000)", "at most 255"),
        ("gradient_boosting_model(X, y, validation=0.2)", "without early_stopping"),
        ("gradient_boosting_model(X, y, early_stopping=\"yes\")", "true, false or the number"),
        ("gradient_boosting_model(X, y, categories=[7])", "0 to 3"),
        ("gradient_boosting_model(X, y, categories=\"town\")", "X is a matrix"),
        ("gradient_boosting_model(X, y, method=\"fast\")", "\"hist\""),
        ("gradient_boosting_model(X, y, kind=\"classification\")", "measured quantity"),
        ("gradient_boosting_model(X, y * nan)", "row 0"),
        ("gradient_boosting_model(X, y, 5).predict(X[:, 0:1])", "4 feature"),
    ] {
        let why = run(&format!("{CURVE}print({call})")).unwrap_err();
        assert!(why.contains(says), "{call}: {why}");
    }
    let flat = ok("X = ones(50, 2)\ny = 1.0 * (0 to 49)\nm = gradient_boosting_model(X, y)\nprint(m.predict([1.0, 1.0]))");
    assert!(flat.contains("holds one value only") && flat.ends_with("[24.5]"), "{flat}");
    let same = ok("X = rand(50, 2)\nm = gradient_boosting_model(X, 3 * ones(50))\nprint(m.predict([1.0, 1.0]))");
    assert!(same.contains("every y is the same") && same.ends_with("[3]"), "{same}");
    let far = run(&format!("{CURVE}gradient_boosting_model(X, y, 400, learning_rate=20)")).unwrap_err();
    assert!(far.contains("ran away") && far.contains("learning_rate=20"), "{far}");
}

/// A column of 400 towns: the ones beyond 255 were thrown together.
#[test]
fn many_categories_are_all_told_apart() {
    let r = ok("seed(3)\nk = floor(400 * rand(8000))\neffect = randn(400)\ny = effect[k]\nX = [k as matrix(8000, 1), randn(8000) as matrix(8000, 1)]\n\
                m = gradient_boosting_model(X, y, categories=[0], kind=\"regression\", min_samples_leaf=5)\nprint(length(m.category_codes[0]), m.score(X, y) > 0.99, m.missing_in)");
    assert_eq!(r, "400 true []");
}

/// Missing values may belong to the categories with a large `y` or to those with
/// a small one. They always went with the small ones.
#[test]
fn missing_categories_go_to_either_side() {
    for (y, want) in [("[10, 0, 10]", "[10, 0, 10]"), ("[0, 10, 0]", "[0, 10, 0]")] {
        let r = ok(&format!(
            "k = [zeros(100), ones(100), nan * ones(100)]\nl = {y}\ny = [l[0] * ones(100), l[1] * ones(100), l[2] * ones(100)]\n\
             m = gradient_boosting_model([k as matrix(300, 1)], y, 1, learning_rate=1, max_leaves=2, categories=[0], kind=\"regression\")\nprint(round(m.predict([0.0; 1.0; nan]), 6))"
        ));
        assert_eq!(r, want);
    }
}

/// A sensor that is at its limit nine times of ten took the bins from every
/// value below the limit, but not from those above it.
#[test]
fn a_frequent_value_leaves_the_others_their_bins() {
    let r = ok("r = 0 to 99\nout = []\nfor side in [1, -1]\n  x = side * [r, 200 * ones(900)]\n  y = [r .^ 2, zeros(900)]\n\
                  m = gradient_boosting_model([x as matrix(1000, 1)], y, 200, max_bins=10, min_samples_leaf=1, kind=\"regression\")\n  p = m.predict([x as matrix(1000, 1)])\n\
                  out = append(out, length(unique(round(p, 6))))\nend\nprint(out)");
    assert_eq!(r, "[10, 10]");
}

/// Ten steps of at most 2, each at a rate of 0.1, do not lead from 1 in 20 to
/// even odds, so no row was ever called the rare class.
#[test]
fn few_steps_are_long_enough_for_a_rare_class() {
    let r = ok("seed(1)\nX = randn(4000, 3)\ny = 1 * (X[:, 0] > 1.6)\nout = []\nn = [100, 10, 100]\nr = [0.01, 0.1, 0.1]\nfor i in 0 to 2\n  m = gradient_boosting_model(X, y, n[i], learning_rate=r[i], kind=\"classification\")\n\
                  out = append(out, abs(sum(m.predict(X)) - sum(y)) < 20)\nend\nprint(all(out))");
    assert_eq!(r, "true");
}

#[test]
fn small_classes_have_rows_to_watch() {
    let r = ok("seed(2)\ny = floor((0 to 39) / 4)\nX = randn(40, 3)\nX[:, 0] = X[:, 0] + 4 * y\nm = gradient_boosting_model(X, y, early_stopping=3, kind=\"classification\")\n\
                n = length(m.validation_loss_history)\nprint(n < 1000, n > 3, length(m.classes))\n\
                one = gradient_boosting_model(X, y, early_stopping=1, kind=\"classification\")\nprint(length(one.validation_loss_history) - one.n_trees)");
    assert_eq!(r, "true true 10\n1");
}

#[test]
fn the_size_of_y_does_not_matter() {
    let r = ok("seed(8)\nX = randn(300, 2)\ny = X[:, 0] + 0.1 * randn(300)\np = gradient_boosting_model(X, y).predict(X)\n\
                for s in [2.0 ^ 160, 2.0 ^ -170]\n  q = gradient_boosting_model(X, y * s).predict(X) / s\n  print(max(abs(p - q)) < 1e-12)\nend\n\
                a = gradient_boosting_model(X, y, loss=\"absolute\", max_step=0.1)\nprint(max(abs(a.value)) <= 0.1)");
    assert_eq!(r, "true\ntrue\ntrue");
}

/// A cell without text says nothing, whatever the column held.
#[test]
fn a_column_stays_what_it_was() {
    let r = ok(&format!("{TOWNS}t = table(town=town, note=map(k, i => \"\"), x=x)\nm = gradient_boosting_model(t, y)\nprint(m.score(t, y) > 0.97, length(m.predict(table(town=[nan], note=[\"\"], x=[0.1]))))"));
    assert!(r.contains("(`town`)") && r.ends_with("true 1"), "{r}");
    let why = run(&format!("{TOWNS}m = gradient_boosting_model(table(x=x), y)\nm.predict(table(x=[\"-2\", \"n/a\"]))")).unwrap_err();
    assert!(why.contains("`x` holds text (such as \"-2\")"), "{why}");
    let r = ok(&format!("{TOWNS}X = [x as matrix(600, 1), k as matrix(600, 1)]\nprint(gradient_boosting_model(X, y, categories=[false, true]).categories)"));
    assert_eq!(r, "[1]");
}

/// What comes after a fit: its checks and its explanations.
#[test]
fn text_columns_work_in_the_helpers() {
    let r = ok(&format!(
        "{TOWNS}f(X, y) := gradient_boosting_model(X, y)\nm = f(t, y)\nprint(cross_val(f, t, y, seed=1).mean > 0.95)\ni = permutation_importance(m, t, y, seed=1)\nprint(i[0] > 0.5, i[1] > 0.05)\n\
         d = partial_dependence(m, t, \"town\")\nprint(d.names, max(abs(d.average - [0, 3, 3, 0, 3, 0] - mean(0.5 * x))) < 0.3)\n\
         s = shap_values(m, t.head(4), background=t, seed=1)\nprint(max(abs(sum(s.values, axis=1) + s.base - m.predict(t.head(4)))) < 1e-9)\n\
         l = lime_explain(m, t, 0, seed=1)\nprint(sign(l.weights[0]) == sign(y[0] - 1.5))\nh = train_test_split(t, y, test_size=0.25, seed=1)"
    ));
    assert_eq!(r, "true\ntrue true\n(\"Aachen\", \"Berlin\", \"Chemnitz\", \"Dresden\", \"Essen\", \"Fulda\") true\ntrue\ntrue");
    let why = run(&format!("{TOWNS}partial_dependence(gradient_boosting_model(t, y), t, \"city\")")).unwrap_err();
    assert!(why.contains("learned from the columns town, x") && why.contains("`city`"), "{why}");
}

/// Enough rows for every part of the work to be shared among the cores.
#[test]
fn the_same_answer_with_one_core_and_with_four() {
    let src = "seed(1)\nX = randn(140000, 4)\ny = 1 * (X[:, 0] + X[:, 1] + randn(140000) > 0)\nm = gradient_boosting_model(X, y, 3, max_leaves=8, subsample=0.8, kind=\"classification\", early_stopping=3, seed=2)\n\
               print(sprintf(\"%.17g\", sum(m.predict(X, proba=true))), sprintf(\"%.17g\", sum(m.train_loss_history)))";
    let with = |threads: usize| {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).stack_size(1 << 26).build().unwrap();
        pool.install(|| ok(src))
    };
    assert_eq!(with(1), with(4));
}
