//! v0.4.48: comparison chains. `0 <= x < 5` means `0 <= x and x < 5`.
//!
//! Before this, `<` `<=` `>` `>=` folded to the left, so `0 <= x < 5` compared
//! the true/false of `0 <= x` with 5 and was true for every x.

use qu_interp::Interp;

fn out(src: &str) -> String {
    let mut it = Interp::new();
    if let Err(err) = it.run(src) {
        panic!("{src}\n-> {}", err.msg);
    }
    it.out.trim_end().replace("\r\n", "\n")
}

#[track_caller]
fn fails(src: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("should fail: {src}"),
        Err(err) => err.msg,
    }
}

// ------------------------------------------------------------------ scalars

#[test]
fn a_scalar_chain_is_true_only_when_every_link_is() {
    assert_eq!(out("x = 3\nprint(0 <= x < 5)"), "true");
    // The old answer for 7 was `true`: (0 <= 7) is true, and true < 5.
    assert_eq!(out("x = 7\nprint(0 <= x < 5)"), "false");
    assert_eq!(out("x = -1\nprint(0 <= x < 5)"), "false");
    assert_eq!(out("x = 5\nprint(0 <= x < 5)"), "false");
    assert_eq!(out("x = 5\nprint(0 <= x <= 5)"), "true");
    assert_eq!(out("print(1 < 5 < 3)"), "false");
    assert_eq!(out("print(1 < 2 < 3 < 4 < 5)"), "true");
    assert_eq!(out("print(1 < 2 < 3 < 4 < 4)"), "false");
}

#[test]
fn all_six_operators_chain_in_any_mix() {
    assert_eq!(out("print(5 == 5 == 5)"), "true");
    assert_eq!(out("print(5 == 5 == 1)"), "false");
    assert_eq!(out("print(1 != 2 != 1)"), "true");
    assert_eq!(out("print(1 < 2 > 1)"), "true");
    assert_eq!(out("print(1 < 3 > 5)"), "false");
    assert_eq!(out("print(1 <= 1 == 1)"), "true");
    assert_eq!(out("print(3 >= 2 > 1)"), "true");
    assert_eq!(out("print(3 > 2 > 2)"), "false");
    // `a < b != c` is `a < b and b != c`, not `(a < b) != c`.
    assert_eq!(out("print(1 < 2 != 2)"), "false");
    assert_eq!(out("print(1 < 2 != 3)"), "true");
}

#[test]
fn a_parenthesised_comparison_is_not_a_chain() {
    // `(0 <= x) < 5` keeps its old meaning: a bool compared with 5.
    assert_eq!(out("x = 7\nprint((0 <= x) < 5)"), "true");
    assert_eq!(out("print(2 < (1 < 2))"), "false");
    assert_eq!(out("print((1 < 2) == true)"), "true");
}

#[test]
fn a_single_comparison_is_unchanged() {
    assert_eq!(out("print(2 < 3)\nprint(2 == 3)\nprint(2 != 3)"), "true\nfalse\ntrue");
    assert_eq!(out("print(not 1 == 2)"), "true");
}

// ------------------------------------------------------ evaluation discipline

// A function cannot write a global, so the side effect is a line of output.
const TRACE: &str = "function t(v)\n    print(\"eval {v}\")\n    return v\nend function\n";

#[test]
fn the_middle_operand_is_evaluated_exactly_once() {
    let o = out(&format!("{TRACE}r = 0 <= t(3) < 5\nprint(r)"));
    assert_eq!(o, "eval 3\ntrue", "{o}");
}

#[test]
fn operands_run_left_to_right_and_a_false_link_stops_the_rest() {
    let o = out(&format!("{TRACE}r = t(1) < t(2) < t(3)\nprint(r)"));
    assert_eq!(o, "eval 1\neval 2\neval 3\ntrue", "{o}");
    // 5 < 2 is false: 9 is never evaluated.
    let o = out(&format!("{TRACE}r = t(5) < t(2) < t(9)\nprint(r)"));
    assert_eq!(o, "eval 5\neval 2\nfalse", "{o}");
    // Three links, the second one false: the fourth operand is not run.
    let o = out(&format!("{TRACE}r = t(1) < t(2) < t(2) < t(4)\nprint(r)"));
    assert_eq!(o, "eval 1\neval 2\neval 2\nfalse", "{o}");
}

#[test]
fn a_guard_in_a_later_operand_is_not_run_once_an_earlier_link_fails() {
    // The point of short-circuit: `xs[10]` would be an error.
    assert_eq!(out("xs = [1, 2, 3]\nprint(5 < 2 < xs[10])"), "false");
}

// ----------------------------------------------------------------- vectors

#[test]
fn a_chain_on_a_vector_is_the_elementwise_and_of_the_links() {
    let o = out("x = [-1, 2, 4, 9]\nm = 0 <= x < 5\nprint(m)\nprint(type(m))\nprint(m == ((0 <= x) & (x < 5)))");
    assert_eq!(o, "[F, T, T, F]\nmask\n[T, T, T, T]");
}

#[test]
fn a_vector_chain_selects_like_the_explicit_mask() {
    assert_eq!(out("x = [-1, 2, 4, 9]\nprint(x[0 <= x < 5])"), "[2, 4]");
    assert_eq!(out("x = [1, 2, 3, 4]\nprint(sum(1 < x <= 3))"), "2");
}

#[test]
fn a_chain_may_hold_two_vectors() {
    let o = out("lo = [0, 0, 0]\nx = [1, -1, 5]\nhi = [2, 2, 2]\nprint(lo < x < hi)");
    assert_eq!(o, "[T, F, F]");
}

#[test]
fn a_false_scalar_link_before_a_vector_still_gives_a_mask_of_that_shape() {
    // Same as `false and mask`.
    assert_eq!(out("x = [1, 2, 3]\nprint(5 < 2 < x)"), "[F, F, F]");
}

#[test]
fn mismatched_lengths_error_like_a_single_comparison() {
    let single = fails("a = [1, 2]\nb = [1, 2, 3]\nprint(a < b)");
    assert!(single.contains("length mismatch"), "{single}");
    let chain = fails("a = [1, 2]\nb = [1, 2, 3]\nprint(0 < a < b)");
    assert!(chain.contains("length mismatch"), "{chain}");
    let chain = fails("a = [1, 2]\nb = [1, 2, 3]\nprint(0 < b < a)");
    assert!(chain.contains("length mismatch"), "{chain}");
}

// ------------------------------------------------------------------- units

#[test]
fn quantities_chain_with_the_ordinary_unit_rules() {
    assert_eq!(out("v = 3 V\nprint(0 V <= v < 5 V)"), "true");
    assert_eq!(out("v = 7 V\nprint(0 V <= v < 5 V)"), "false");
    // Different scales of the same unit compare correctly.
    assert_eq!(out("v = 3 V\nprint(0 mV < v < 5000 mV)"), "true");
}

#[test]
fn a_unit_mismatch_in_a_link_is_the_same_error_as_a_single_comparison() {
    let single = fails("print(1 V < 2 A)");
    let chain = fails("v = 1 V\nprint(0 V < v < 2 A)");
    assert!(single.contains("cannot compare"), "{single}");
    assert!(chain.contains("cannot compare"), "{chain}");
    let bare = fails("v = 1 V\nprint(0 < v < 5)");
    assert!(bare.contains("plain number"), "{bare}");
}

// ----------------------------------------------------------------- contexts

#[test]
fn chains_work_in_if_while_and_ternary() {
    assert_eq!(out("x = 7\nif 0 <= x < 5 then\n print(\"in\")\nelse\n print(\"out\")\nend if"), "out");
    assert_eq!(out("x = 3\nif 0 <= x < 5 then\n print(\"in\")\nelse\n print(\"out\")\nend if"), "in");
    assert_eq!(out("n = 0\nwhile 0 <= n < 3\n n = n + 1\nend while\nprint(n)"), "3");
    assert_eq!(out("x = 7\nprint(0 <= x < 5 ? \"in\" : \"out\")"), "out");
}

#[test]
fn chains_work_in_assert() {
    assert_eq!(out("x = 3\nassert 0 <= x < 5\nprint(\"ok\")"), "ok");
    let m = fails("x = 7\nassert 0 <= x < 5");
    assert!(m.contains("assertion failed"), "{m}");
}

#[test]
fn chains_work_as_a_comprehension_filter() {
    assert_eq!(out("print([x for x in [-1, 2, 4, 9] if 0 <= x < 5])"), "[2, 4]");
}

#[test]
fn chains_work_with_and_or_not() {
    assert_eq!(out("x = 3\ny = 9\nprint(0 < x < 5 and 0 < y < 5)"), "false");
    assert_eq!(out("x = 3\ny = 9\nprint(0 < x < 5 or 0 < y < 5)"), "true");
    assert_eq!(out("x = 7\nprint(not 0 <= x < 5)"), "true");
}

#[test]
fn an_on_every_chain_reads_all_of_its_variables() {
    // Each of lo, x and hi is read by the condition; changing any fires it.
    let src = "lo = 0\nx = 9\nhi = 5\n\
               on every lo <= x < hi do\n print(\"in\", x)\nend\n\
               x = 3\n\
               x = 4\n\
               x = 9\n\
               hi = 20\n\
               print(\"end\")";
    let o = out(src);
    assert!(o.contains("in 3"), "{o}");
    assert!(o.contains("in 4"), "{o}");
    assert!(o.contains("in 9"), "a change to `hi` alone must re-test the chain: {o}");
    assert!(o.ends_with("end"), "{o}");
}

#[test]
fn a_chain_cannot_mix_bitwise_operators_unparenthesised() {
    let m = fails("x = 3\ny = 1\nprint(0 < x & y < 5)");
    assert!(m.contains("bind tighter than comparisons"), "{m}");
}

// --------------------------------------------------------------- formatter

#[test]
fn a_chain_is_left_alone_by_the_parser_round_trip() {
    // `parse_expr` accepts it and `Interp` evaluates it the same through
    // `eval`-style string interpolation.
    assert_eq!(out("x = 3\nprint(\"{0 <= x < 5}\")"), "true");
}
