//! Foreign-name hints (v0.4.15), through the language. The table's own
//! invariants (targets exist, no real function hinted) are unit tests in
//! `src/name_hints.rs`; these check what a script actually sees.

use qu_interp::Interp;

fn err(src: &str) -> String {
    let mut it = Interp::new();
    it.run(src).expect_err("expected an error").to_string()
}

#[test]
fn a_scipy_name_names_the_qu_function_and_its_call_form() {
    let m = err("y = savgol_filter([1,2,3,4,5], 5, 2)");
    assert!(m.contains("unknown function `savgol_filter`"), "{m}");
    assert!(m.contains("savgol(x, window, [order=2])"), "{m}");
}

#[test]
fn an_sklearn_name_names_the_model_builtin() {
    let m = err("m = linear_regression([1,2,3], [1,2,3])");
    assert!(m.contains("ols_model(X, y)"), "{m}");
    // The old near-spelling guess ("line, re") is replaced, not appended.
    assert!(!m.contains("did you mean"), "{m}");
}

#[cfg(feature = "pdf")]
#[test]
fn a_module_name_is_shown_with_a_dot() {
    let m = err("import pdf\ny = pdf.text(\"a.pdf\")");
    assert!(m.contains("unknown function `pdf.text`"), "{m}");
    assert!(m.contains("pdf.extract_text(src)"), "{m}");
}

#[test]
fn an_unrelated_unknown_name_keeps_the_spelling_suggestion() {
    let m = err("y = lenght([1,2,3])");
    assert!(m.contains("did you mean") && m.contains("length"), "{m}");
    assert!(!m.contains("in Qu:"), "{m}");
}

#[test]
fn a_user_function_with_a_hinted_name_still_wins() {
    let mut it = Interp::new();
    it.run("function convolve(a, b)\n    return a + b\nend function\ny = convolve(2, 3)")
        .expect("the user's function runs");
    assert!(matches!(it.get("y"), Some(qu_interp::Value::Num(v)) if *v == 5.0));
}

#[test]
fn help_gives_the_same_hint() {
    let mut it = Interp::new();
    it.run("help(\"accuracy_score\")").expect("help never fails");
    let out = it.out.clone();
    assert!(out.contains("accuracy(y_true, y_pred)"), "{out}");
}

#[test]
fn importing_a_library_that_is_built_in_says_so() {
    let m = err("import signal");
    assert!(m.contains("none is needed"), "{m}");
    // Any other unknown module keeps the list of real ones.
    let m = err("import nosuchthing");
    assert!(m.contains("This build knows"), "{m}");
}
