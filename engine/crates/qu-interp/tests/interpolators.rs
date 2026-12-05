//! `pchip`, `cubic_hermite`, `cubic_spline` and `interp_eval` (v0.4.19):
//! callable interpolants checked against closed forms, not against themselves.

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
        other => panic!("`{n}` is {other:?}"),
    }
}

fn num(it: &Interp, n: &str) -> f64 {
    nums(it, n)[0]
}

// A cubic on awkward, non-uniform knots, and its derivative.
const CUBIC: &str = "
x = [0, 0.4, 1.1, 1.5, 2.6, 3.0, 4.2, 5.0]
y = 2*x.^3 - 3*x.^2 + x - 5
q = linspace(-1, 6, 71)
exact = 2*q.^3 - 3*q.^2 + q - 5
dexact = 6*q.^2 - 6*q + 1
";

#[test]
fn a_not_a_knot_spline_reproduces_a_cubic_exactly_even_outside_the_knots() {
    let it = run(&format!("{CUBIC}p = cubic_spline(x, y)\nerr = max(abs(p(q) - exact))\nderr = max(abs(interp_eval(p, q, deriv = 1) - dexact))"));
    assert!(num(&it, "err") < 1e-8, "value error {}", num(&it, "err"));
    assert!(num(&it, "derr") < 1e-7, "slope error {}", num(&it, "derr"));
}

#[test]
fn a_clamped_spline_with_the_true_end_slopes_reproduces_a_cubic() {
    let it = run(&format!(
        "{CUBIC}p = cubic_spline(x, y, bc = \"clamped\", slopes = [1, 6*25 - 30 + 1])\nxs = linspace(0, 5, 51)\nerr = max(abs(p(xs) - (2*xs.^3 - 3*xs.^2 + xs - 5)))"
    ));
    assert!(num(&it, "err") < 1e-8, "error {}", num(&it, "err"));
}

#[test]
fn a_natural_spline_does_not_reproduce_a_cubic_and_agrees_with_interp1() {
    // The natural end condition (f'' = 0) is wrong for this cubic, so the
    // error must be visible; this keeps the exactness tests above honest.
    let it = run(&format!(
        "{CUBIC}p = cubic_spline(x, y, bc = \"natural\")\nxs = linspace(0, 5, 51)\nerr = max(abs(p(xs) - (2*xs.^3 - 3*xs.^2 + xs - 5)))\nv = p(1.7)\nw = interp1(x, y, 1.7, \"spline\")"
    ));
    assert!(num(&it, "err") > 1e-3, "natural unexpectedly exact: {}", num(&it, "err"));
    // interp1's \"spline\" is the natural spline: the two must agree.
    assert!((num(&it, "v") - num(&it, "w")).abs() < 1e-9, "{} vs {}", num(&it, "v"), num(&it, "w"));
}

#[test]
fn a_spline_interpolates_and_is_c2_across_the_knots() {
    let it = run(
        "x = [0, 1, 2.5, 3, 4.5, 6]
y = [1, -2, 0.5, 4, 3, -1]
p = cubic_spline(x, y)
at_knots = p(x)
e = 1e-7
c0 = max(abs(p(x[1:4] - e) - p(x[1:4] + e)))
c1 = max(abs(interp_eval(p, x[1:4] - e, deriv = 1) - interp_eval(p, x[1:4] + e, deriv = 1)))
c2 = max(abs(interp_eval(p, x[1:4] - e, deriv = 2) - interp_eval(p, x[1:4] + e, deriv = 2)))
kerr = max(abs(at_knots - y))",
    );
    assert!(num(&it, "kerr") < 1e-12, "knots: {}", num(&it, "kerr"));
    assert!(num(&it, "c0") < 1e-5 && num(&it, "c1") < 1e-5 && num(&it, "c2") < 1e-4,
        "continuity {} {} {}", num(&it, "c0"), num(&it, "c1"), num(&it, "c2"));
}

#[test]
fn pchip_is_monotone_and_never_overshoots_monotone_data() {
    let it = run(
        "x = [0, 1, 2, 3, 4, 5, 6]
y = [0, 0.1, 0.2, 5, 5.1, 9, 9.05]
p = pchip(x, y)
q = linspace(0, 6, 601)
v = p(q)
dv = diff(v)
worst = min(dv)
lo = min(v)
hi = max(v)
kerr = max(abs(p(x) - y))",
    );
    assert!(num(&it, "worst") >= -1e-12, "not monotone: min step {}", num(&it, "worst"));
    assert!(num(&it, "lo") >= -1e-12 && num(&it, "hi") <= 9.05 + 1e-12, "overshoot {} {}", num(&it, "lo"), num(&it, "hi"));
    assert!(num(&it, "kerr") < 1e-12);
}

#[test]
fn pchip_keeps_a_flat_run_flat_where_a_plain_spline_rings() {
    let it = run(
        "x = [0, 1, 2, 3, 4, 5]
y = [0, 0, 0, 1, 1, 1]
p = pchip(x, y)
s = cubic_spline(x, y)
q = linspace(0, 2, 41)
flat = max(abs(p(q)))
ring = max(abs(s(q)))
q2 = linspace(3, 5, 41)
flat2 = max(abs(p(q2) - 1))",
    );
    assert!(num(&it, "flat") < 1e-12 && num(&it, "flat2") < 1e-12, "{} {}", num(&it, "flat"), num(&it, "flat2"));
    assert!(num(&it, "ring") > 1e-3, "the spline should ring on a step, got {}", num(&it, "ring"));
}

#[test]
fn hermite_honours_the_given_values_and_slopes() {
    let it = run(
        "x = [0, 1, 3, 4]
y = [2, -1, 5, 5]
d = [0.5, -3, 2, 0]
p = cubic_hermite(x, y, d)
kv = max(abs(p(x) - y))
ks = max(abs(interp_eval(p, x, deriv = 1) - d))",
    );
    assert!(num(&it, "kv") < 1e-12, "values {}", num(&it, "kv"));
    assert!(num(&it, "ks") < 1e-10, "slopes {}", num(&it, "ks"));
}

#[test]
fn hermite_with_true_slopes_reproduces_a_cubic() {
    let it = run(&format!(
        "{CUBIC}dy = 6*x.^2 - 6*x + 1\np = cubic_hermite(x, y, dy)\nerr = max(abs(p(q) - exact))"
    ));
    assert!(num(&it, "err") < 1e-8, "error {}", num(&it, "err"));
}

#[test]
fn the_callable_takes_numbers_and_vectors_and_extrapolation_can_be_off() {
    let it = run(
        "p = pchip([0, 1, 2], [0, 1, 4])
a = p(1)
b = p([0, 2])
c = pchip([0, 1, 2], [0, 1, 4], extrapolate = false)
inside = c(0.5)
outside = c(3)
far = p(3)",
    );
    assert!((num(&it, "a") - 1.0).abs() < 1e-12);
    assert_eq!(nums(&it, "b").len(), 2);
    assert!(num(&it, "inside").is_finite());
    assert!(num(&it, "outside").is_nan());
    assert!(num(&it, "far").is_finite());
}

#[test]
fn errors_say_what_is_wrong() {
    assert!(err("p = pchip([0, 1, 1], [0, 1, 2])").contains("strictly increasing"));
    assert!(err("p = pchip([0, 1], [0, 1, 2])").contains("2 points but y has 3"));
    assert!(err("p = pchip([0], [0])").contains("at least 2"));
    assert!(err("p = cubic_hermite([0, 1], [0, 1], [1])").contains("1 slopes but x has 2"));
    assert!(err("p = cubic_spline([0, 1, 2], [0, 1, 4], bc = \"wiggly\")").contains("unknown bc"));
    assert!(err("p = cubic_spline([0, 1, 2], [0, 1, 4], bc = \"clamped\")").contains("slopes"));
    assert!(err("p = cubic_spline([0, 1, 2], [0, 1, 4], slopes = [0, 1])").contains("only applies"));
    assert!(err("v = interp_eval(5, 1)").contains("interpolant"));
    assert!(err("p = pchip([0, 1, 2], [0, 1, 4])\nv = p(1, 2)").to_lowercase().contains("argument"));
    assert!(err("p = pchip([0, 1, 2], [0, 1, inf])").contains("finite"));
    assert!(err("p = pchip([0, 1, 2], [0, 1, 4], bogus = 1)").contains("bogus"));
}

#[test]
fn two_points_is_a_straight_line_and_three_points_not_a_knot_is_the_parabola() {
    let it = run(
        "l = cubic_spline([0, 2], [1, 5])
a = l(1)
t = cubic_spline([0, 1, 3], [0, 1, 9])
b = t(2)
c = pchip([0, 2], [1, 5])(1)",
    );
    assert!((num(&it, "a") - 3.0).abs() < 1e-12);
    // y = x^2 through (0,0), (1,1), (3,9): p(2) = 4.
    assert!((num(&it, "b") - 4.0).abs() < 1e-12, "{}", num(&it, "b"));
    assert!((num(&it, "c") - 3.0).abs() < 1e-12);
}

#[test]
fn interp1_is_unchanged() {
    let it = run("a = interp1([0, 1, 2, 3], [0, 10, 20, 30], 6)\nb = interp1([0, 1, 2], [0, 1, 4], 1.5)");
    assert!((num(&it, "a") - 60.0).abs() < 1e-12);
    assert!((num(&it, "b") - 2.5).abs() < 1e-12);
}
