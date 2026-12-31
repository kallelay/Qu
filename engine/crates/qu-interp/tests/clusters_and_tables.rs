//! k-means finds clear groups; a table of numbers goes where a matrix goes.
use qu_interp::Interp;

fn run(src: &str) -> Result<String, String> {
    let mut it = Interp::new();
    it.run(src).map_err(|e| e.msg)?;
    Ok(it.out)
}

#[test]
fn clear_groups_are_found_in_every_data_set() {
    let out = run("wrong = 0\nfor s in 1 to 100\n  seed(s)\n  X = [randn(40, 2); randn(40, 2) + 9; randn(40, 2) - 9]\n  if silhouette_score(X, kmeans(X, 3)) < 0.75\n    wrong += 1\n  end\nend\nprint(wrong)");
    assert_eq!(out.unwrap().trim(), "0");
}

#[test]
fn options_and_fields_of_the_cluster_models() {
    let data = "seed(2)\nX = [randn(30, 2); randn(30, 2) + 9; randn(30, 2) - 9]\n";
    let ok = |s: &str| run(&format!("{data}{s}")).unwrap_or_else(|e| panic!("{s}: {e}")).trim().to_string();
    let err = |s: &str| run(&format!("{data}{s}")).unwrap_err();
    assert_eq!(ok("m = kmeans_model(X, 3)\nprint(m.labels[0], m.labels[30], m.labels[89])"), "0 1 2");
    assert_eq!(ok("m = kmeans_model(X, 3)\nprint(abs(m.inertia - sum((X - m.centers[m.labels, :]).^2)) < 1e-9)"), "true");
    assert_eq!(ok("print(max(abs(kmeans_centers(X, 1)[0, :] - mean(X, axis=0))) < 1e-12)"), "true");
    assert_eq!(ok("print(kmeans(X, 3, init=[9, 9; -9, -9; 0, 0])[0])"), "2");
    assert_eq!(ok("print(kmeans_model(X, 3, init=\"random\", n_init=30, max_iter=50).labels[89])"), "2");
    assert_eq!(ok("print(size(kmedoids_model(X, 3).medoid_indices), kmedians_model(X, 3).labels[30])"), "[3, 1] 1");
    assert!(err("kmeans(X, 3, init=\"far\")").contains("kmeans++"));
    assert!(err("kmeans(X, 3, init=[1, 2])").contains("one centre per row"));
    assert!(err("X[4, 1] = nan\nkmeans(X, 3)").contains("row 4"));
    assert!(err("X[4, 1] = nan\ngmm_model(X, 3)").contains("gmm_model"));
}

#[test]
fn labels_stacked_as_rows_are_refused_and_not_scrambled() {
    let data = "seed(4)\nX = [randn(20, 2) - 4; randn(20, 2) + 4]\n";
    for call in ["knn_model(X, y, 3, kind=\"classification\")", "tree_model(X, y)", "ols_model(X, y)", "train_test_split(X, y)", "silhouette(X, y)", "logistic_model(X, y)"] {
        let err = run(&format!("{data}y = [zeros(20); ones(20)]\n{call}")).unwrap_err();
        assert!(err.contains("2 by 20 matrix") && err.contains("`[a, b]`"), "{call}: {err}");
        run(&format!("{data}y = [zeros(20), ones(20)]\n{call}")).unwrap_or_else(|e| panic!("{call}: {e}"));
        run(&format!("{data}y = [zeros(20, 1); ones(20, 1)]\n{call}")).unwrap_or_else(|e| panic!("{call}: {e}"));
    }
}

/// What a local model wrote for our tasks, and what a newcomer writes.
#[test]
fn traps_of_people_who_come_from_python() {
    let ok = |s: &str| run(s).unwrap_or_else(|e| panic!("{s}: {e}")).trim().to_string();
    let out = ok("r = []\nfor i in 1 to 50\n  append(r, i)\nend\nprint(length(r))");
    assert_eq!(out.matches("note:").count(), 1, "{out}");
    assert!(out.contains("r = append(r, ...)") && out.ends_with('0'), "{out}");
    assert!(!ok("r = []\nr = append(r, 1)\n@r.append(2)\nprint(r)").contains("note"));
    assert_eq!(ok("d = dict()\nd[\"a\"] = 1\nprint(contains(d, \"a\"), contains(d, \"b\"), contains({x = 1}, \"x\"))"), "true false true");
    assert_eq!(ok("print(maximum([1, 5, 2]), minimum([4, 3]), maximum([1, 5], [3, 4]))"), "5 3 [3, 5]");
    assert_eq!(ok("print(to_float([2.5]), to_int([3]))"), "2.5 3");
    let err = run("p = findpeaks([0, 1, 0, 2, 0])\nprint(length(p))").unwrap_err();
    assert!(err.contains("locations") && err.contains("length(r.peaks)"), "{err}");
    assert_eq!(ok("print(length(findpeaks([0, 1, 0, 2, 0]).peaks))"), "2");
    assert!(run("spectrum([1, 2, 3, 4], 4).amplitude").unwrap_err().contains("mag, phase"));
    assert!(run("kmeans([1; 2; 9], 2).labels").unwrap_err().contains("kmeans_model"));
}

#[test]
fn one_new_point_is_a_plain_vector() {
    let data = "seed(4)\nX = [randn(20, 2) - 4; randn(20, 2) + 4]\ny = [zeros(20), ones(20)]\n";
    for model in [
        "knn_model(X, y, 3, kind=\"classification\")", "tree_model(X, y, kind=\"classification\")", "random_forest_model(X, y, 20, kind=\"classification\")",
        "logistic_model(X, y)", "naive_bayes_model(X, y)", "lda_model(X, y)", "qda_model(X, y)", "svm_model(X, y)", "ols_model(X, y)", "ridge_model(X, y, 0.1)",
        "gradient_boosting_model(X, y, 20)", "gaussian_process(X, y)", "kmeans_model(X, 2)", "kmedoids_model(X, 2)", "gmm_model(X, 2)",
    ] {
        let same = run(&format!("{data}m = {model}\nprint(m.predict([4, 3]) == m.predict([4, 3] as matrix(1, 2)))"));
        assert!(same.as_ref().is_ok_and(|s| s.trim().ends_with("[T]")), "{model}: {same:?}");
        let err = run(&format!("{data}m = {model}\nm.predict([4, 3, 2])")).unwrap_err();
        assert!(err.contains("feature"), "{model}: {err}");
    }
    // One feature: a vector stays one value per point.
    assert_eq!(run("m = ols_model([1, 2, 3], [2, 4, 6])\nprint(length(m.predict([4, 5])))").unwrap().trim(), "2");
}

#[test]
fn a_table_of_numbers_is_taken_as_a_matrix() {
    let t = "t = table(a=[1, 2, 9, 10], b=[1, 1, 8, 9], y=[0, 0, 1, 1])\n";
    let ok = |s: &str| run(&format!("{t}{s}")).unwrap_or_else(|e| panic!("{s}: {e}")).trim().to_string();
    assert_eq!(ok("print(t as matrix)"), run("print([1, 1, 0; 2, 1, 0; 9, 8, 1; 10, 9, 1])").unwrap().trim());
    assert_eq!(ok("print(kmeans(t.select(\"a\", \"b\"), 2))"), "[0, 0, 1, 1]");
    assert_eq!(ok("m = random_forest_model(t.drop(\"y\"), t.y, 20, seed=1, kind=\"classification\")\nprint(m.predict(t.drop(\"y\")) > 0.5)"), ok("print([false, false, true, true])"));
    assert_eq!(ok("m = ols_model(t.select(\"a\"), t.b)\nprint(length(m.predict(t.select(\"a\"))))"), "4");
    let err = run("t = table(a=[1, 2], name=[\"x\", \"y\"], c=[3, 4])\nkmeans(t, 2)").unwrap_err();
    assert!(err.contains("`name` holds text") && err.contains("t.select(\"a\", \"c\")"), "{err}");
}
