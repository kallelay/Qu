//! `|` `&` `xor` `<<` `>>` `||` `&&`, and `and`/`or`/`not` on arrays
//! (v0.4.28).

use qu_interp::{Interp, Value};

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn fail(src: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("expected an error from:\n{src}"),
        Err(e) => e.to_string(),
    }
}

/// Every `(expression, printed form)` pair, after `setup`.
fn check(setup: &str, cases: &[(&str, &str)]) {
    for (expr, want) in cases {
        let it = run(&format!("{setup}\nprint({expr})"));
        // A mask prints as `[T, F]`.
        let want = if want.starts_with('[') { want.replace("true", "T").replace("false", "F") } else { want.to_string() };
        assert_eq!(it.out.trim_end(), want, "for `{expr}`");
    }
}

fn errors(setup: &str, cases: &[(&str, &str)]) {
    for (expr, needle) in cases {
        let msg = fail(&format!("{setup}\nr = {expr}"));
        assert!(msg.contains(needle), "`{expr}` gave: {msg}");
    }
}

fn mask(it: &Interp, name: &str) -> Vec<bool> {
    match it.get(name) {
        Some(Value::Mask(m)) => m.clone(),
        other => panic!("{name}: expected a mask, got {other:?}"),
    }
}

// ---- and / or / not on arrays ---------------------------------------------

#[test]
fn or_and_not_on_arrays_work_element_by_element() {
    let it = run(
        "a = [true, false, true]\n\
         b = [false, false, true]\n\
         o = a or b\n\
         n = a and b\n\
         i = not a\n\
         t = ~a",
    );
    assert_eq!(mask(&it, "o"), [true, false, true]);
    assert_eq!(mask(&it, "n"), [false, false, true]);
    assert_eq!(mask(&it, "i"), [false, true, false]);
    assert_eq!(mask(&it, "t"), [false, true, false]);
}

#[test]
fn indexing_with_a_combined_condition_selects_the_matching_samples() {
    // The reported bug: `s[a or b]` picked sample 1.
    check(
        "s = [10, 20, 30, 40]",
        &[
            ("s[s < 15 or s > 35]", "[10, 40]"),
            ("s[s > 15 and s < 35]", "[20, 30]"),
            ("s[not (s > 15)]", "[10]"),
        ],
    );
}

#[test]
fn array_logic_broadcasts_a_single_value_either_side() {
    check(
        "x = [1, 0, 2]\nf = true\ng = false",
        &[
            ("x and f", "[true, false, true]"),
            ("x or g", "[true, false, true]"),
            ("g or x", "[true, false, true]"),
            ("f and x", "[true, false, true]"),
            // The left side already decides, and the answer still has the
            // array's shape.
            ("f or x", "[true, true, true]"),
            ("g and x", "[false, false, false]"),
            ("f or x > 1", "[true, true, true]"),
        ],
    );
}

#[test]
fn array_logic_has_the_comparison_length_rule() {
    errors(
        "",
        &[
            ("[1, 0] or [1, 0, 1]", "length mismatch: 2 vs 3"),
            ("[1, 0] and [1]", "length mismatch"),
            ("[1, 0] or \"a\"", "cannot combine"),
            ("[] or [1]", "length mismatch"),
        ],
    );
}

#[test]
fn array_logic_on_empty_nan_and_matrices() {
    check(
        "e = []\nm = [1, 0; 0, 2]",
        &[
            ("len(e or true)", "0"),
            ("len(not e)", "0"),
            ("[nan, 0] or false", "[true, false]"),
            ("m and true", "[1, 0; 0, 1]"),
            ("not m", "[0, 1; 1, 0]"),
            ("m or [0, 1; 0, 0]", "[1, 1; 0, 1]"),
        ],
    );
}

#[test]
fn single_values_keep_short_circuiting() {
    check(
        "xs = [1, 2]\ni = 5\nname = \"\"",
        &[
            ("i < len(xs) and xs[i] > 0", "false"),
            ("i > len(xs) or xs[i] > 0", "true"),
            ("false and nosuch", "false"),
            ("true or 1 / 0 > nosuch", "true"),
            ("name or 3", "true"),
            ("3 and 4", "true"),
            ("not 0", "true"),
            ("not \"\"", "true"),
            ("i < len(xs) && xs[i] > 0", "false"),
            ("false || true", "true"),
            ("true && 0", "false"),
        ],
    );
}

#[test]
fn a_guard_whose_other_side_cannot_be_evaluated_stays_a_single_value() {
    check(
        "ok = false\na = [1, 2]\nb = [1, 2, 3]",
        &[("ok and a == b", "false"), ("true or a == b", "true")],
    );
}

#[test]
fn double_symbols_refuse_arrays() {
    errors(
        "m = [1, 0]\nt = true\nf = false",
        &[
            ("m || f", "takes single true/false"),
            ("f || m", "takes single true/false"),
            ("m && t", "takes single true/false"),
            ("t && m", "takes single true/false"),
            ("t || m", "takes single true/false"),
            ("f && m", "takes single true/false"),
        ],
    );
}

#[test]
fn if_on_a_combined_array_condition_asks_whether_any_element_holds() {
    let it = run("x = [1, 5]\nif x > 3 and x < 9\n  r = 1\nelse\n  r = 0\nend\nif x > 9 or x < 0\n  q = 1\nelse\n  q = 0\nend");
    assert!(matches!(it.get("r"), Some(Value::Num(n)) if *n == 1.0));
    assert!(matches!(it.get("q"), Some(Value::Num(n)) if *n == 0.0));
}

#[test]
fn signals_must_share_a_time_axis_and_give_a_mask() {
    let setup = "a = signal([1, 0, 1], 100)\nb = signal([1, 1, 0], 100)\nc = signal([1, 1, 0], 200)\nd = set_start_time(b, 1)";
    check(
        setup,
        &[
            ("a and b", "[true, false, false]"),
            ("a or false", "[true, false, true]"),
            ("not a", "[false, true, false]"),
        ],
    );
    errors(
        setup,
        &[
            ("a and c", "different sample rates"),
            ("a | c", "different sample rates"),
            ("a or d", "cannot combine"),
            ("a & d", "cannot combine"),
        ],
    );
    let it = run("a = set_start_time(signal([5, 6], 100), 2)\nm = a & 3\nt = m.t0\nfs = m.Fs");
    assert!(matches!(it.get("m"), Some(Value::Signal(xs, ..)) if xs.to_vec() == [1.0, 2.0]));
    assert!(matches!(it.get("t"), Some(Value::Num(n)) if *n == 2.0));
}

// ---- bit operators --------------------------------------------------------

#[test]
fn bit_operators_on_whole_numbers() {
    check(
        "",
        &[
            ("0xa | 0x1", "11"),
            ("0xF0 & 0x3C", "48"),
            ("6 xor 3", "5"),
            ("1 << 4", "16"),
            ("256 >> 4", "16"),
            ("[1, 2, 3] | 4", "[5, 6, 7]"),
            ("[5, 6] & [3, 3]", "[1, 2]"),
            ("1 << [0, 1, 2]", "[1, 2, 4]"),
            ("[1, 2; 3, 4] << 1", "[2, 4; 6, 8]"),
            ("len([] | 1)", "0"),
        ],
    );
}

#[test]
fn bit_operators_on_negative_numbers_use_twos_complement() {
    check(
        "n = -8",
        &[
            ("-1 & 255", "255"),
            ("-6 | 1", "-5"),
            ("-1 xor 0", "-1"),
            ("n >> 1", "-4"),
            ("-1 >> 200", "-1"),
            ("5 >> 200", "0"),
            ("-1 << 4", "-16"),
            ("0 << 5000", "0"),
        ],
    );
}

#[test]
fn bit_operators_on_booleans_are_logical() {
    check(
        "x = [1, 5, 9]\nm = [1, 0; 0, 1]",
        &[
            ("true | false", "true"),
            ("true & false", "false"),
            ("true xor true", "false"),
            ("(x > 2) & (x < 8)", "[false, true, false]"),
            ("(x < 2) | (x > 8)", "[true, false, true]"),
            ("(x > 2) xor (x > 8)", "[false, true, false]"),
            ("x[(x < 2) | (x > 8)]", "[1, 9]"),
            // 0/1 arrays count as flags next to a boolean.
            ("(m > 0) & true", "[1, 0; 0, 1]"),
            ("[1, 0] | false", "[true, false]"),
        ],
    );
}

#[test]
fn bit_operators_refuse_what_they_cannot_do_exactly() {
    errors(
        "big = 2 ^ 60\nflag = true",
        &[
            ("1.5 | 1", "needs whole numbers"),
            ("1 & [1, 2.5]", "needs whole numbers"),
            ("1 << 0.5", "needs whole numbers"),
            ("nan | 1", "found nan"),
            ("1 >> nan", "found nan"),
            ("(1 / 0) & 1", "needs whole numbers"),
            ("big | 1", "too large"),
            ("1 << 54", "does not fit"),
            ("1 << 5000", "does not fit"),
            ("3 << 52", "does not fit"),
            ("1 << -1", "shift count must be 0 or more"),
            ("1 >> -1", "shift count must be 0 or more"),
            ("flag | 2", "cannot mix"),
            ("flag & 1", "cannot mix"),
            ("flag xor 1", "cannot mix"),
            ("flag << 1", "true/false has none"),
            ("\"a\" | 1", "whole numbers and true/false"),
            ("5 V & 1", "whole numbers and true/false"),
            ("[1, 2] | [1, 2, 3]", "length mismatch"),
        ],
    );
    check("", &[("1 << 53", "9007199254740992")]);
}

#[test]
fn precedence_puts_bit_operators_above_comparisons() {
    check(
        "x = 6",
        &[
            ("x & 1 == 0", "true"),
            ("x & 2 != 0", "true"),
            ("x == 4 | 2", "true"),
            ("x & 3 > 1", "true"),
            ("1 | 2 & 3", "3"),
            ("1 << 2 + 1", "8"),
            ("1 + 1 << 2", "8"),
            ("x >> 1 & 1", "1"),
            ("x > 0 and x < 9", "true"),
            ("x > 0 xor x > 9", "true"),
            ("false and true or true", "true"),
            ("true || false && false", "true"),
            ("(x > 1) & (x < 9)", "true"),
            ("(x > 1 | 0) == true", "true"),
        ],
    );
}

#[test]
fn comparisons_mixed_with_bit_operators_without_parentheses_are_refused() {
    for src in [
        "r = x > 1 & x < 9",
        "r = x == 1 | x == 2",
        "r = x > 1 & x == 6",
        "r = x == 6 | x > 1",
    ] {
        let msg = fail(&format!("x = 6\n{src}"));
        assert!(msg.contains("parentheses"), "{src}: {msg}");
    }
    // One comparison next to a flag is caught when it runs.
    errors("x = 6\nflag = false", &[("x > 0 & flag", "cannot mix"), ("flag | x > 0", "cannot mix")]);
}

#[test]
fn xor_function_and_operator_agree() {
    check(
        "",
        &[
            ("xor(6, 3)", "5"),
            ("xor(true, false)", "true"),
            ("xor([true, false] , true)", "[false, true]"),
            ("xor(\"a\", \"\")", "true"),
            ("nand([1, 0], [1, 1])", "[false, true]"),
            ("nor([1, 0], [0, 0])", "[false, true]"),
        ],
    );
    // `xor` stays an ordinary name outside operator position.
    check("f = xor\ny = 1", &[("f(true, true)", "false"), ("y", "1")]);
}

#[test]
fn operators_continue_onto_the_next_line() {
    let it = run("a = 1 |\n  2\nb = 6 xor\n  3\nc = 1 <<\n  3\nd = false ||\n  true\ne = true &&\n  true\nf = 7 &\n 2");
    for (name, want) in [("a", 3.0), ("b", 5.0), ("c", 8.0), ("f", 2.0)] {
        assert!(matches!(it.get(name), Some(Value::Num(n)) if *n == want), "{name}");
    }
    assert!(matches!(it.get("d"), Some(Value::Bool(true))));
    assert!(matches!(it.get("e"), Some(Value::Bool(true))));
}

#[test]
fn bit_operators_work_inside_loops_functions_and_generics() {
    let it = run(
        "low(v) := v & 255\n\
         s = 0\n\
         for k = 1 to 4\n\
           s = s | (1 << k)\n\
         end\n\
         t = low(0x1234)\n\
         p = [1, 2] |> sum\n\
         function g(m: record<Tag>) return 1 end function",
    );
    assert!(matches!(it.get("s"), Some(Value::Num(n)) if *n == 30.0));
    assert!(matches!(it.get("t"), Some(Value::Num(n)) if *n == 52.0));
}

// ---- a condition must be one true/false, not a matrix ----------------------

#[test]
fn a_matrix_condition_is_an_error_naming_any_and_all() {
    let m = "M = [1, 2; 3, 4]\n";
    for src in [
        "if M > 100\n x = 1\nend",
        "if not (M > 0)\n x = 1\nend",
        "if M > 0 and true\n x = 1\nend",
        "if false\nelseif M > 0\n x = 1\nend",
        "if M\n x = 1\nend",
        "while M > 0\n break\nend",
        "do\n x = 1\nloop until M > 0",
        "x = M > 0 ? 1 : 2",
        "wait until M > 0
 x = 1
end",
        "select case M\ncase 1\n x = 1\nend select",
    ] {
        let msg = fail(&format!("{m}{src}"));
        assert!(msg.contains("any(") && msg.contains("all("), "{src}: {msg}");
    }
}

#[test]
fn reduced_matrix_conditions_and_vectors_behave_as_before() {
    let it = run(
        "M = [1, 2; 3, 4]\n\
         a = any(M > 3) ? 1 : 0\n\
         b = all(M > 3) ? 1 : 0\n\
         v = [1, 5]\n\
         c = v > 3 ? 1 : 0",
    );
    for (name, want) in [("a", 1.0), ("b", 0.0), ("c", 1.0)] {
        assert!(matches!(it.get(name), Some(Value::Num(n)) if *n == want), "{name}");
    }
    // v0.4.40: a vector of numbers was "true when not empty"; it is now an
    // error like a matrix.
    let err = Interp::new().run("d = [0, 0] ? 1 : 0").unwrap_err();
    assert!(err.msg.contains("any("), "{}", err.msg);
}

// ---- a literal of booleans is a mask ---------------------------------------

#[test]
fn a_boolean_literal_is_a_mask_and_selects() {
    let it = run(
        "s = [10, 20, 30]\n\
         t = true\n\
         x = 5\n\
         a = [true, false, false]\n\
         b = [t; false; x > 1]\n\
         c = [x > 1, x > 9]\n\
         d = [s > 15, false]\n\
         f = [[true], [false, true]]\n\
         g = []\n\
         g = [g, x > 1]",
    );
    assert_eq!(mask(&it, "a"), [true, false, false]);
    assert_eq!(mask(&it, "b"), [true, false, true]);
    assert_eq!(mask(&it, "c"), [true, false]);
    assert_eq!(mask(&it, "d"), [false, true, true, false]);
    assert_eq!(mask(&it, "f"), [true, false, true]);
    assert_eq!(mask(&it, "g"), [true]);
    check(
        "s = [10, 20, 30]",
        &[
            ("s[[true, false, false]]", "[10]"),
            ("s[[true, false, false] | [false, false, true]]", "[10, 30]"),
        ],
    );
}

#[test]
fn mixed_and_two_dimensional_boolean_literals_stay_numeric() {
    check(
        "x = [1, 5]",
        &[
            ("[true, 1]", "[1, 1]"),
            ("[x > 3, 7]", "[0, 1, 7]"),
            ("[x > 3, [2, 3]]", "[0, 1, 2, 3]"),
            ("[true, false; false, true]", "[1, 0; 0, 1]"),
            ("[x > 3; x > 0]", "[0, 1; 1, 1]"),
            ("type([x > 3, \"a\"])", "list"),
        ],
    );
}

#[test]
fn a_mask_still_does_what_a_0_1_vector_did() {
    check(
        "v = [true, false, true]\nn = [1, 0, 1]",
        &[
            ("sum(v)", "2"),
            ("mean(v) * 3", "2"),
            ("v + 1", "[2, 1, 2]"),
            ("v * 2", "[2, 0, 2]"),
            ("-v", "[-1, 0, -1]"),
            ("abs(v)", "[1, 0, 1]"),
            ("sqrt(v)", "[1, 0, 1]"),
            ("min(v, 0.5)", "[0.5, 0, 0.5]"),
            ("clip(v, 0, 0.5)", "[0.5, 0, 0.5]"),
            ("v == n", "[true, true, true]"),
            ("v == v", "[true, true, true]"),
            ("v != 0", "[true, false, true]"),
            ("v == true", "[true, false, true]"),
            ("v < 1", "[false, true, false]"),
            ("v[0]", "true"),
            ("v[1:2]", "[false, true]"),
            ("v[[0, 2]]", "[true, true]"),
            ("[v, v]", "[true, false, true, true, false, true]"),
            ("hstack(v, v)", "[1, 0, 1, 1, 0, 1]"),
            ("[v; v]", "[1, 0, 1; 1, 0, 1]"),
            ("v.T", "[1; 0; 1]"),
            ("v as vector", "[true, false, true]"),
            ("append(v, false)", "[true, false, true, false]"),
            ("append(v, 5)", "[1, 0, 1, 5]"),
            ("contains(v, 1)", "true"),
            ("indexof(v, false)", "1"),
            ("first(v)", "true"),
            ("head(v, 2)", "[true, false]"),
        ],
    );
    let it = run(
        "v = [true, false, true]\n\
         c = 0\n\
         for f in v\n if f\n  c += 1\n end\nend\n\
         w = [false, false]\n\
         w[1] = true\n\
         u = [false, false]\n\
         u[1] = 5\n\
         p = [true, true]\n\
         p += 1\n\
         q = [false, false, false]\n\
         parallel for i in 0 to 2\n q[i] = true\nend parallel\n\
         function g(x: vec)\n return len(x)\nend function\n\
         n = g(v)",
    );
    assert!(matches!(it.get("c"), Some(Value::Num(n)) if *n == 2.0));
    assert_eq!(mask(&it, "w"), [false, true]);
    assert!(matches!(it.get("u"), Some(Value::Vec(x)) if **x == vec![0.0, 5.0]));
    assert!(matches!(it.get("p"), Some(Value::Vec(x)) if **x == vec![2.0, 2.0]));
    assert_eq!(mask(&it, "q"), [true, true, true]);
    assert!(matches!(it.get("n"), Some(Value::Num(n)) if *n == 3.0));
}

// ---- bitshift --------------------------------------------------------------

#[test]
fn bitshift_reports_overflow_instead_of_wrapping() {
    errors("", &[("bitshift(1, 64)", "does not fit"), ("bitshift(1, 54)", "does not fit")]);
    check("", &[("bitshift(1, 4)", "16"), ("bitshift(16, -2)", "4"), ("bitshift(16, -64)", "0"), ("bitshift(-8, -1)", "-4")]);
}
