//! `lqr` and `care` (v0.4.17), through the language: closed forms for the
//! scalar case and the double integrator, the Riccati residual and the
//! closed-loop poles of a harder plant (an inverted pendulum on a cart), and
//! the error paths.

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

fn num(it: &Interp, n: &str) -> f64 {
    nums(it, n)[0]
}

fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b}");
}

#[test]
fn scalar_riccati_matches_closed_form() {
    // a=1 b=1 q=3 r=1: S^2 - 2S - 3 = 0, S = 3, K = 3, closed-loop pole -2.
    let it = run("r = lqr(1, 1, 3, 1)\nk = r.K\ns = r.S\np = real(r.poles)\ns2 = care(1, 1, 3, 1)");
    close(num(&it, "k"), 3.0, 1e-12, "K");
    close(num(&it, "s"), 3.0, 1e-12, "S");
    close(num(&it, "p"), -2.0, 1e-12, "pole");
    close(num(&it, "s2"), 3.0, 1e-12, "care");
}

#[test]
fn double_integrator_matches_closed_form() {
    // K = [1, sqrt 3], poles are the roots of s^2 + sqrt3 s + 1.
    let it = run("r = lqr([0, 1; 0, 0], [0; 1], [1, 0; 0, 1], 1)\nk = r.K\ns = r.S\np = r.poles");
    let k = nums(&it, "k");
    close(k[0], 1.0, 1e-12, "K1");
    close(k[1], 3f64.sqrt(), 1e-12, "K2");
    let s = nums(&it, "s"); // column-major, symmetric
    close(s[0], 3f64.sqrt(), 1e-12, "S11");
    close(s[1], 1.0, 1e-12, "S21");
    close(s[3], 3f64.sqrt(), 1e-12, "S22");
    match it.get("p") {
        Some(Value::CVec(p)) => {
            assert_eq!(p.len(), 2);
            for c in p.iter() {
                close(c.re, -3f64.sqrt() / 2.0, 1e-12, "pole re");
                close(c.im.abs(), 0.5, 1e-12, "pole im");
            }
        }
        other => panic!("poles are {other:?}"),
    }
}

#[test]
fn cheaper_control_means_larger_gain() {
    let it = run(
        "A = [0, 1; 0, 0]\nB = [0; 1]\nQ = [1, 0; 0, 1]\n\
         lo = lqr(A, B, Q, 0.01).K\nhi = lqr(A, B, Q, 100).K",
    );
    let (lo, hi) = (nums(&it, "lo"), nums(&it, "hi"));
    assert!(lo[0] > hi[0] && lo[1] > hi[1], "{lo:?} vs {hi:?}");
    // For the double integrator K1 = sqrt(q1 / r).
    close(lo[0], 10.0, 1e-9, "K1 for R=0.01");
}

#[test]
fn cart_pendulum_residual_and_closed_loop_are_stable() {
    // Linearised cart + inverted pendulum, states [x, th, xd, thd].
    let it = run(
        "A = [0, 0, 1, 0; 0, 0, 0, 1; 0, 0.7, 0, 0; 0, 21.6, 0, 0]\n\
         B = [0; 0; 0.97; 2.9]\n\
         Q = [10, 0, 0, 0; 0, 100, 0, 0; 0, 0, 1, 0; 0, 0, 0, 1]\n\
         r = lqr(A, B, Q, 0.1)\n\
         S = r.S\n\
         K = r.K\n\
         res = norm(A' * S + S * A - K' * 0.1 * K + Q)\n\
         ol = max(real(eig(A).values))\n\
         cl = max(real(r.poles))\n\
         cl2 = max(real(eig(A - B * r.K).values))\n\
         sym = norm(S - S')",
    );
    assert!(num(&it, "res") < 1e-8, "residual {}", num(&it, "res"));
    assert!(num(&it, "ol") > 1.0, "the open loop is unstable");
    assert!(num(&it, "cl") < 0.0 && num(&it, "cl2") < 0.0);
    assert!(num(&it, "sym") < 1e-10);
}

#[test]
fn errors_say_what_is_wrong() {
    assert!(err("lqr([0, 1; 0, 0], [0; 1], [1, 0; 0, 1], -1)").contains("positive definite"));
    assert!(err("lqr([0, 1; 0, 0], [0; 1], [1, 0, 0; 0, 1, 0; 0, 0, 1], 1)").contains("Q must be 2x2"));
    // An unstable mode that B cannot reach.
    assert!(err("lqr([1, 0; 0, -1], [0; 1], [1, 0; 0, 1], 1)").contains("lqr:"));
    assert!(err("lqr([1, 2, 3], [0; 1], [1, 0; 0, 1], 1)").contains("A must be a square matrix"));
}
