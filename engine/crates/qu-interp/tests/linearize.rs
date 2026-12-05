//! `linearize(f, x0, [u0=], [step=])` (v0.4.19), through the language: a
//! linear system recovers itself, a pendulum about its upright equilibrium
//! matches the hand-derived Jacobians, the result feeds `lqr`, and the error
//! paths.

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
        Some(Value::Mat(m)) => m.as_slice().to_vec(),
        other => panic!("`{n}` is {other:?}"),
    }
}

fn close_all(got: &[f64], want: &[f64], tol: f64, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length {got:?} vs {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= tol, "{what}: {got:?} vs {want:?}");
    }
}

const LINEAR: &str = "
function plant(x, u)
    return [1*x[0] + 2*x[1] + 5*u, 3*x[0] + 4*x[1] + 6*u]
end function
";

#[test]
fn a_linear_system_recovers_itself() {
    // Column-major storage: A = [1 2; 3 4] reads 1, 3, 2, 4.
    let it = run(&format!("{LINEAR}s = linearize(plant, [0.7, -1.3], u0 = 0.4)\nA = s.A\nB = s.B\nf0 = s.f0"));
    close_all(&nums(&it, "A"), &[1.0, 3.0, 2.0, 4.0], 1e-8, "A");
    close_all(&nums(&it, "B"), &[5.0, 6.0], 1e-8, "B");
    // f0 is the residual f(x0, u0) = A x0 + B u0.
    close_all(&nums(&it, "f0"), &[0.7 - 2.6 + 2.0, 2.1 - 5.2 + 2.4], 1e-12, "f0");
}

#[test]
fn state_only_form_has_no_b() {
    let it = run("function d(x)\n  return [-2*x[0], x[0] - x[1]]\nend function\ns = linearize(d, [1.0, 1.0])\nA = s.A\nhasb = has_key(s, \"B\")");
    close_all(&nums(&it, "A"), &[-2.0, 1.0, 0.0, -1.0], 1e-8, "A");
    assert!(matches!(it.get("hasb"), Some(Value::Bool(false))));
}

const PENDULUM: &str = "
G = 9.81
L = 0.5
function pend(x, u)
    # x = [angle from upright, rate]; u is a torque per unit inertia.
    return [x[1], (G / L) * sin(x[0]) + u]
end function
";

#[test]
fn pendulum_matches_the_hand_derived_jacobians() {
    // At theta = 0: d(w')/d(theta) = G/L cos 0 = G/L, d(w')/dw = 0, d(w')/du = 1.
    let it = run(&format!("{PENDULUM}s = linearize(pend, [0.0, 0.0], u0 = 0.0)\nA = s.A\nB = s.B\nf0 = s.f0"));
    close_all(&nums(&it, "A"), &[0.0, 9.81 / 0.5, 1.0, 0.0], 1e-6, "A");
    close_all(&nums(&it, "B"), &[0.0, 1.0], 1e-8, "B");
    close_all(&nums(&it, "f0"), &[0.0, 0.0], 1e-12, "f0 (equilibrium)");
}

#[test]
fn pendulum_away_from_equilibrium_has_a_nonzero_residual_and_cos_slope() {
    let it = run(&format!("{PENDULUM}s = linearize(pend, [0.3, 0.0], u0 = 0.0)\nA = s.A\nf0 = s.f0"));
    close_all(&nums(&it, "A"), &[0.0, (9.81 / 0.5) * 0.3f64.cos(), 1.0, 0.0], 1e-6, "A");
    close_all(&nums(&it, "f0"), &[0.0, (9.81 / 0.5) * 0.3f64.sin()], 1e-12, "f0");
}

#[test]
fn the_result_feeds_lqr_directly() {
    let it = run(&format!(
        "{PENDULUM}s = linearize(pend, [0.0, 0.0], u0 = 0.0)\nr = lqr(s.A, s.B, eye(2), 1)\np = real(r.poles)\nopen = s.A[1, 0]"
    ));
    let p = nums(&it, "p");
    assert!(p.iter().all(|x| *x < 0.0), "closed loop not stable: {p:?}");
    let open = nums(&it, "open");
    assert!(open.iter().any(|x| *x > 1.0), "the upright pendulum should be open-loop unstable: {open:?}");
}

#[test]
fn a_scalar_system_works_and_step_is_honoured() {
    let it = run("function d(x)\n  return x^3\nend function\ns = linearize(d, 2.0, step = 1e-4)\nA = s.A");
    // d/dx x^3 = 12 at 2; central difference error is h^2 * f'''/6 with h = 2e-4.
    close_all(&nums(&it, "A"), &[12.0], 1e-5, "A");
}

#[test]
fn non_finite_f_is_an_error_that_says_so() {
    let m = err("function d(x)\n  return [log(x[0]), 0]\nend function\ns = linearize(d, [0.0, 0.0])");
    assert!(m.contains("linearize") && m.contains("non-finite"), "got: {m}");
}

#[test]
fn wrong_shapes_are_errors() {
    let m = err("function d(x)\n  return [x[0], x[1], 0]\nend function\ns = linearize(d, [0.0, 0.0])");
    assert!(m.contains("same length as x"), "got: {m}");
    let m = err("s = linearize(5, [0.0])");
    assert!(m.contains("function"), "got: {m}");
    let m = err("function d(x)\n  return x\nend function\ns = linearize(d, \"a\")");
    assert!(m.contains("x0 must be"), "got: {m}");
    let m = err("function d(x)\n  return x\nend function\ns = linearize(d, [1.0], step = 0)");
    assert!(m.contains("step"), "got: {m}");
    let m = err("function d(x)\n  return x\nend function\ns = linearize(d, [1.0], [2.0])");
    assert!(m.contains("u0="), "got: {m}");
    let m = err("function d(x)\n  return x\nend function\ns = linearize(d)");
    assert!(m.contains("x0"), "got: {m}");
}

#[test]
fn an_unknown_keyword_is_rejected() {
    let m = err("function d(x)\n  return x\nend function\ns = linearize(d, [1.0], bogus = 1)");
    assert!(m.contains("bogus"), "got: {m}");
}
