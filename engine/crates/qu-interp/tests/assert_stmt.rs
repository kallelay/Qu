//! v0.4.46: the `assert` statement, `assert_close` and `assert_equal`.

use qu_interp::Interp;

fn out(src: &str) -> String {
    let mut it = Interp::new();
    if let Err(err) = it.run(src) {
        panic!("{src}\n-> {}", err.msg);
    }
    it.out.trim_end().replace("\r\n", "\n")
}

/// Run `src`, expect it to fail, return the message.
#[track_caller]
fn fails(src: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("should fail: {src}"),
        Err(err) => err.msg,
    }
}

#[track_caller]
fn fails_with(src: &str, part: &str) -> String {
    let m = fails(src);
    assert!(m.contains(part), "{src}\n-> {m}");
    m
}

// ------------------------------------------------------------- the statement

#[test]
fn a_true_condition_does_nothing() {
    assert_eq!(out("assert 1 + 1 == 2\nassert true\nassert not false\nprint(\"ok\")"), "ok");
    assert_eq!(out("x = 5\nassert x >= 3, \"x must be at least 3\"\nprint(\"ok\")"), "ok");
}

#[test]
fn a_false_condition_quotes_itself() {
    let m = fails("x = 1\nassert x >= 3");
    assert_eq!(m, "assertion failed: x >= 3");
    let m = fails("x = 1\nassert x >= 3, \"x must be at least 3\"");
    assert_eq!(m, "assertion failed: x >= 3 -- x must be at least 3");
}

#[test]
fn the_call_spelling_works_too() {
    assert_eq!(fails("x = 1\nassert(x >= 3, \"too small\")"), "assertion failed: x >= 3 -- too small");
    assert_eq!(fails("x = 1\nassert(x >= 3)"), "assertion failed: x >= 3");
    assert_eq!(out("assert(1 < 2, \"fine\")\nprint(\"ok\")"), "ok");
}

#[test]
fn the_message_may_be_computed_and_is_only_evaluated_on_failure() {
    assert_eq!(fails("n = 2\nassert n > 5, \"n was {n}\""), "assertion failed: n > 5 -- n was 2");
    // a message that would itself fail is never evaluated when the check passes
    assert_eq!(out("assert true, undefined_name_here\nprint(\"ok\")"), "ok");
}

#[test]
fn the_failure_names_its_line() {
    let mut it = Interp::new();
    let err = it.run("a = 1\nb = 2\nassert a == b\n").unwrap_err();
    assert!(err.msg.starts_with("assertion failed: a == b"), "{}", err.msg);
    let shown = format!("{err}");
    assert!(shown.contains("assertion failed"), "{shown}");
}

#[test]
fn non_boolean_conditions_are_errors_not_truthiness() {
    fails_with("assert 1", "assert needs true or false, found number 1");
    fails_with("n = 3\nassert n", "assert needs true or false, found number 3");
    fails_with("assert \"yes\"", "assert needs true or false, found string");
    fails_with("assert none", "assert needs true or false");
}

#[test]
fn a_mask_tells_you_to_use_all_or_any() {
    let m = fails_with("x = [1, 2, 3]\nassert x > 0", "found a mask of 3 elements");
    assert!(m.contains("all(") && m.contains("any("), "{m}");
    assert_eq!(out("x = [1, 2, 3]\nassert all(x > 0)\nassert any(x > 2)\nprint(\"ok\")"), "ok");
}

#[test]
fn it_is_catchable_with_its_own_type() {
    let src = "try\n  assert 2 < 1, \"order\"\ncatch e\n  print(e.type)\n  print(e.message)\nend";
    assert_eq!(out(src), "AssertionError\nassertion failed: 2 < 1 -- order");
}

#[test]
fn other_errors_keep_their_type() {
    let src = "try\n  y = [1,2][9]\ncatch e\n  print(e.type)\nend";
    assert_eq!(out(src), "IndexError");
}

#[test]
fn it_works_inside_functions_and_loops() {
    let src = "function check(v)\n  assert v > 0, \"v={v}\"\n  return v\nend\n\
               t = 0\nfor i in 1 to 3\n  t += check(i)\nend\nprint(t)\n\
               try\n  check(-4)\ncatch e\n  print(e.message)\nend";
    assert_eq!(out(src), "6\nassertion failed: v > 0 -- v=-4");
    let src2 = "for i in 1 to 5\n  assert i < 3, \"i={i}\"\nend";
    assert_eq!(fails(src2), "assertion failed: i < 3 -- i=3");
}

#[test]
fn on_error_handler_sees_it() {
    let src = "on error e\n  print(\"handled: \" + e.type + \" / \" + e.message)\nend\nassert false, \"boom\"\n";
    let mut it = Interp::new();
    let err = it.run(src).unwrap_err();
    assert_eq!(err.msg, "assertion failed: false -- boom");
    assert!(it.out.contains("handled: AssertionError / assertion failed: false -- boom"), "{}", it.out);
}

#[test]
fn assert_stays_usable_as_a_name_where_nothing_follows_it() {
    assert_eq!(out("assert = 4\nprint(assert)"), "4");
    assert_eq!(out("assert = [1, 2]\nassert[0] = 9\nprint(assert)"), "[9, 2]");
    assert_eq!(out("`assert` = 5\nprint(`assert` + 1)"), "6");
}

#[test]
fn multi_line_condition_is_quoted_on_one_line() {
    let m = fails("x = 1\nassert x >\n  5");
    assert_eq!(m, "assertion failed: x > 5");
}

// -------------------------------------------------------------- assert_close

#[test]
fn close_numbers_pass_and_far_ones_fail_with_the_gap() {
    assert_eq!(out("assert_close(0.1 + 0.2, 0.3)\nprint(\"ok\")"), "ok");
    let m = fails_with("assert_close(1.5, 1.4)", "assertion failed: assert_close: 1.5 vs 1.4");
    assert!(m.contains("differ by 0.1") && m.contains("rtol=1e-9") && m.contains("atol=0"), "{m}");
}

#[test]
fn tolerances_are_named_options() {
    assert_eq!(out("assert_close(1.0, 1.05, rtol=0.1)\nassert_close(0, 1e-12, atol=1e-9)\nprint(\"ok\")"), "ok");
    fails_with("assert_close(1.0, 1.05, rtol=0.01)", "differ by 0.05");
    fails_with("assert_close(1, 1, rtol=-1)", "rtol= must be 0 or more");
    fails_with("assert_close(1, 1, atol=\"x\")", "atol= must be a number");
}

#[test]
fn vectors_report_the_first_bad_element_and_the_max_errors() {
    assert_eq!(out("assert_close([1, 2, 3], [1, 2, 3])\nprint(\"ok\")"), "ok");
    let m = fails_with(
        "assert_close([1, 2, 3.5, 9], [1, 2, 3, 8])",
        "2 of 4 elements differ beyond the tolerance",
    );
    assert!(m.contains("first at [2]: 3.5 vs 3"), "{m}");
    assert!(m.contains("max abs error 1 at [3]"), "{m}");
    assert!(m.contains("max rel error"), "{m}");
}

#[test]
fn matrices_name_row_and_column() {
    assert_eq!(out("assert_close([1, 2; 3, 4], [1, 2; 3, 4])\nprint(\"ok\")"), "ok");
    let m = fails_with("assert_close([1, 2; 3, 4], [1, 2; 3, 5])", "first at [1, 1]: 4 vs 5");
    assert!(m.contains("1 of 4 elements"), "{m}");
}

#[test]
fn complex_values_compare_by_modulus_of_the_difference() {
    assert_eq!(out("assert_close(3 + 4i, 3 + 4i)\nassert_close(1i, 1.0000000001i, rtol=1e-6)\nprint(\"ok\")"), "ok");
    fails_with("assert_close(3 + 4i, 3 + 5i)", "assertion failed: assert_close");
}

#[test]
fn shape_mismatch_is_an_error_naming_both_shapes() {
    let m = fails_with("assert_close([1, 2, 3], [1, 2])", "shapes differ");
    assert!(m.contains("a vector of 3") && m.contains("a vector of 2"), "{m}");
    let m = fails_with("assert_close([1, 2; 3, 4], [1, 2, 3, 4])", "shapes differ");
    assert!(m.contains("2x2 matrix"), "{m}");
    fails_with("assert_close(1, [1, 1])", "shapes differ");
}

#[test]
fn nan_never_equals_nan_unless_asked() {
    let m = fails_with("assert_close(nan, nan)", "NaN never equals NaN");
    assert!(m.contains("equal_nan=true"), "{m}");
    assert_eq!(out("assert_close(nan, nan, equal_nan=true)\nassert_close([1, nan], [1, nan], equal_nan=true)\nprint(\"ok\")"), "ok");
    fails_with("assert_close(nan, 1, equal_nan=true)", "assertion failed");
    fails_with("assert_close([1, nan], [1, nan])", "NaN never equals NaN");
}

#[test]
fn infinities_match_only_themselves() {
    assert_eq!(out("assert_close(inf, inf)\nprint(\"ok\")"), "ok");
    fails_with("assert_close(inf, -inf)", "assertion failed");
    fails_with("assert_close(inf, 1e300)", "assertion failed");
}

#[test]
fn values_with_units_need_the_same_unit() {
    assert_eq!(out("assert_close(5 V, 5 V)\nassert_close(5 km, 5000000 mm)\nprint(\"ok\")"), "ok");
    let m = fails_with("assert_close(5 V, 6 V)", "assertion failed: assert_close");
    assert!(m.contains("V"), "{m}");
    fails_with("assert_close(5 V, 5 A)", "different units");
    fails_with("assert_close(5 V, 5)", "only one of the values has a unit");
}

#[test]
fn non_numbers_are_pointed_at_assert_equal() {
    let m = fails_with("assert_close(\"a\", \"a\")", "use assert_equal");
    assert!(m.contains("string"), "{m}");
}

#[test]
fn a_message_option_is_appended() {
    assert_eq!(
        fails("assert_close(1, 2, message=\"gain drifted\")").rsplit(" -- ").next().unwrap(),
        "gain drifted"
    );
    fails_with("assert_close(1, 2, message=5)", "message= must be text");
}

#[test]
fn assert_close_failure_is_an_assertion_error() {
    let src = "try\n  assert_close(1, 2)\ncatch e\n  print(e.type)\nend";
    assert_eq!(out(src), "AssertionError");
    // a shape error is also an error, but its own kind of mistake
    let src2 = "try\n  assert_close([1], [1, 2])\ncatch e\n  print(e.type)\nend";
    assert_eq!(out(src2), "ShapeError");
}

// -------------------------------------------------------------- assert_equal

#[test]
fn equal_values_pass() {
    let src = "assert_equal(1, 1)\nassert_equal(\"a\", \"a\")\nassert_equal([1, 2], [1, 2])\n\
               assert_equal([1, \"x\"], [1, \"x\"])\nassert_equal({a = 1, b = \"q\"}, {a = 1, b = \"q\"})\n\
               assert_equal(table(a=[1,2]), table(a=[1,2]))\nprint(\"ok\")";
    assert_eq!(out(src), "ok");
}

#[test]
fn strings_say_where_they_differ() {
    let m = fails_with("assert_equal(\"hello\", \"help\")", "assertion failed: assert_equal");
    assert!(m.contains("character 3") && m.contains("\"hello\"") && m.contains("\"help\""), "{m}");
}

#[test]
fn lists_say_which_element() {
    let m = fails_with("assert_equal([1, \"x\", 3], [1, \"y\", 3])", "at [1]");
    assert!(m.contains("\"x\"") && m.contains("\"y\""), "{m}");
    fails_with("assert_equal([\"a\"], [\"a\", 2])", "different lengths: 1 vs 2");
}

#[test]
fn records_say_which_field() {
    let m = fails_with("assert_equal({a = 1, b = 2}, {a = 1, b = 3})", "at .b");
    assert!(m.contains("2 vs 3"), "{m}");
    fails_with("assert_equal({a = 1}, {z = 1})", "different fields");
}

#[test]
fn vectors_and_tables_say_where() {
    let m = fails_with("assert_equal([1, 2, 3], [1, 9, 3])", "first difference at [1]: 2 vs 9");
    assert!(m.contains("assert_equal"), "{m}");
    fails_with("assert_equal([1, 2], [1, 2, 3])", "different lengths");
    let m = fails_with("assert_equal(table(a=[1,2], b=[\"x\",\"y\"]), table(a=[1,2], b=[\"x\",\"z\"]))", "column `b`, row 1");
    assert!(m.contains("\"y\" vs \"z\""), "{m}");
}

#[test]
fn types_that_differ_say_so() {
    fails_with("assert_equal(1, \"1\")", "number 1 vs string \"1\"");
}

#[test]
fn it_is_exact_so_a_rounding_error_fails() {
    fails_with("assert_equal(0.1 + 0.2, 0.3)", "assertion failed: assert_equal");
}

#[test]
fn assert_equal_message_and_type() {
    let src = "try\n  assert_equal(1, 2, message=\"ids\")\ncatch e\n  print(e.type)\n  print(e.message)\nend";
    assert_eq!(out(src), "AssertionError\nassertion failed: assert_equal: 1 vs 2 -- ids");
}

#[test]
fn extra_positional_arguments_are_refused() {
    fails_with("assert_close(1, 1, 0.5)", "assert_close");
    fails_with("assert_equal(1, 1, 1)", "assert_equal");
}
