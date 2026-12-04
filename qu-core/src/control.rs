//! Continuous-time algebraic Riccati equation and the LQR gain (v0.4.17).
//!
//! `care` solves `A'S + SA - S B R^-1 B' S + Q = 0` for the stabilising
//! solution `S` (the one for which `A - B R^-1 B' S` is Hurwitz).
//!
//! Method: the matrix sign function of the Hamiltonian
//! `H = [A, -G; -Q, -A']` (`G = B R^-1 B'`), by the determinant-free scaled
//! Newton iteration `Z <- (c Z + Z^-1 / c) / 2` (Roberts 1971; Byers 1987),
//! then `S` from the overdetermined linear system
//! `[W12; W22 + I] S = -[W11 + I; W21]` with `W = sign(H)`. The result is
//! polished by Newton-Kleinman steps (a Lyapunov solve each) while that
//! lowers the Riccati residual, and the answer is only returned when the
//! residual is small and the closed loop is stable -- so a problem that is
//! not stabilisable/detectable is an error, never a quietly wrong gain.

use crate::lti::{solve, Dense};

/// A solved Riccati equation.
#[derive(Clone, Debug)]
pub struct Care {
    /// The stabilising solution, symmetric positive semidefinite.
    pub s: Dense,
    /// `R^-1 B' S`.
    pub k: Dense,
    /// `||A'S + SA - S G S + Q||_F`, relative to `||S||_F + ||Q||_F`.
    pub residual: f64,
}

fn t(a: &Dense) -> Dense {
    let mut o = Dense::zeros(a.c, a.r);
    for i in 0..a.r {
        for j in 0..a.c {
            o[(j, i)] = a[(i, j)];
        }
    }
    o
}

fn fro(a: &Dense) -> f64 {
    a.d.iter().map(|v| v * v).sum::<f64>().sqrt()
}

fn neg(a: &Dense) -> Dense {
    a.scale(-1.0)
}

fn riccati_residual(a: &Dense, g: &Dense, q: &Dense, s: &Dense) -> f64 {
    let at = t(a);
    let r = at.mul(s).add(&s.mul(a)).sub(&s.mul(g).mul(s)).add(q);
    fro(&r) / (fro(s) + fro(q)).max(f64::MIN_POSITIVE)
}

fn symmetrize(a: &Dense) -> Dense {
    a.add(&t(a)).scale(0.5)
}

fn is_symmetric(a: &Dense) -> bool {
    let scale = a.d.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-300);
    for i in 0..a.r {
        for j in 0..i {
            if (a[(i, j)] - a[(j, i)]).abs() > 1e-9 * scale {
                return false;
            }
        }
    }
    true
}

/// Matrix sign function by scaled Newton iteration.
fn sign_function(h: &Dense) -> Result<Dense, String> {
    let n = h.r;
    let eye = Dense::eye(n);
    let mut z = h.clone();
    for _ in 0..100 {
        let zi = solve(&z, &eye).ok_or("the Hamiltonian has an eigenvalue on the imaginary axis (the problem is not stabilisable/detectable)")?;
        let c = (fro(&zi) / fro(&z)).sqrt();
        let next = z.scale(c).add(&zi.scale(1.0 / c)).scale(0.5);
        let step = fro(&next.sub(&z));
        z = next;
        if !step.is_finite() {
            return Err("the sign-function iteration overflowed".into());
        }
        if step <= 1e-14 * fro(&z) {
            // One more plain step squeezes out the last digits.
            let zi = solve(&z, &eye).ok_or("sign iteration lost rank")?;
            return Ok(z.add(&zi).scale(0.5));
        }
    }
    Err("the sign-function iteration did not converge in 100 steps (an eigenvalue of the Hamiltonian is on or very near the imaginary axis)".into())
}

/// Solve `Ac' X + X Ac = -M` through the Kronecker form (small `n` only).
fn lyap(ac: &Dense, m: &Dense) -> Option<Dense> {
    let n = ac.r;
    let nn = n * n;
    let mut big = Dense::zeros(nn, nn);
    // vec stacks columns: index (i, j) -> i + j * n.
    // (I (x) Ac' + Ac' (x) I) vec(X) with the row-major `Dense`.
    for j in 0..n {
        for i in 0..n {
            let row = i + j * n;
            for k in 0..n {
                // (Ac' X)_{ij} = sum_k Ac'_{ik} X_{kj} = sum_k Ac_{ki} X_{kj}
                big[(row, k + j * n)] += ac[(k, i)];
                // (X Ac)_{ij} = sum_k X_{ik} Ac_{kj}
                big[(row, i + k * n)] += ac[(k, j)];
            }
        }
    }
    let mut rhs = Dense::zeros(nn, 1);
    for j in 0..n {
        for i in 0..n {
            rhs[(i + j * n, 0)] = -m[(i, j)];
        }
    }
    let x = solve(&big, &rhs)?;
    let mut out = Dense::zeros(n, n);
    for j in 0..n {
        for i in 0..n {
            out[(i, j)] = x[(i + j * n, 0)];
        }
    }
    Some(out)
}

/// The stabilising solution of the continuous algebraic Riccati equation,
/// with the LQR gain `K = R^-1 B' S`.
pub fn care(a: &Dense, b: &Dense, q: &Dense, r: &Dense) -> Result<Care, String> {
    let n = a.r;
    let m = b.c;
    if n == 0 {
        return Err("A is empty".into());
    }
    if a.c != n {
        return Err(format!("A must be square, found {}x{}", a.r, a.c));
    }
    if b.r != n {
        return Err(format!("B must have {n} rows to match A, found {}x{}", b.r, b.c));
    }
    if q.r != n || q.c != n {
        return Err(format!("Q must be {n}x{n} to match A, found {}x{}", q.r, q.c));
    }
    if r.r != m || r.c != m {
        return Err(format!("R must be {m}x{m} to match B's {m} input column(s), found {}x{}", r.r, r.c));
    }
    for (name, mat) in [("A", a), ("B", b), ("Q", q), ("R", r)] {
        if mat.d.iter().any(|v| !v.is_finite()) {
            return Err(format!("{name} contains NaN or infinity"));
        }
    }
    if !is_symmetric(q) {
        return Err("Q must be symmetric".into());
    }
    if !is_symmetric(r) {
        return Err("R must be symmetric".into());
    }
    let eye_m = Dense::eye(m);
    let rinv = solve(r, &eye_m).ok_or("R is singular (it must be positive definite)")?;
    // Positive definiteness of R: every pivot of a Cholesky-like sweep > 0.
    {
        let mut w = r.clone();
        for k in 0..m {
            if !(w[(k, k)] > 0.0) {
                return Err("R must be positive definite".into());
            }
            for i in k + 1..m {
                let f = w[(i, k)] / w[(k, k)];
                for j in k..m {
                    let v = w[(k, j)];
                    w[(i, j)] -= f * v;
                }
            }
        }
    }
    let g = b.mul(&rinv).mul(&t(b));

    let mut h = Dense::zeros(2 * n, 2 * n);
    h.put(0, 0, a);
    h.put(0, n, &neg(&g));
    h.put(n, 0, &neg(q));
    h.put(n, n, &neg(&t(a)));
    let w = sign_function(&h)?;

    let w11 = w.block(0, 0, n, n);
    let w12 = w.block(0, n, n, n);
    let w21 = w.block(n, 0, n, n);
    let w22 = w.block(n, n, n, n);
    let eye = Dense::eye(n);
    let mut mm = Dense::zeros(2 * n, n);
    mm.put(0, 0, &w12);
    mm.put(n, 0, &w22.add(&eye));
    let mut nn = Dense::zeros(2 * n, n);
    nn.put(0, 0, &neg(&w11.add(&eye)));
    nn.put(n, 0, &neg(&w21));
    let sol = crate::linalg::least_squares(&mm.to_matrix(), &nn.to_matrix(), None).map_err(|e| e.to_string())?;
    let mut s = symmetrize(&Dense::from_matrix(&sol));
    let mut res = riccati_residual(a, &g, q, &s);

    // Newton-Kleinman polish.
    if n <= 24 {
        for _ in 0..8 {
            let k = rinv.mul(&t(b)).mul(&s);
            let ac = a.sub(&b.mul(&k));
            let rhs = q.add(&t(&k).mul(r).mul(&k));
            let Some(x) = lyap(&ac, &rhs) else { break };
            let x = symmetrize(&x);
            let r2 = riccati_residual(a, &g, q, &x);
            if r2 < res {
                s = x;
                res = r2;
            } else {
                break;
            }
        }
    }

    if !(res < 1e-8) {
        return Err(format!(
            "no accurate stabilising solution (relative residual {res:.2e}); the pair (A, B) may not be stabilisable or (Q, A) not detectable"
        ));
    }
    let k = rinv.mul(&t(b)).mul(&s);
    let ac = a.sub(&b.mul(&k));
    let poles = crate::linalg::eig(&ac.to_matrix()).map_err(|e| e.to_string())?;
    if poles.values_re.iter().any(|&re| !(re < 0.0)) {
        return Err("the Riccati solution does not stabilise the system (the pair (A, B) may not be stabilisable or (Q, A) not detectable)".into());
    }
    Ok(Care { s, k, residual: res })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(rows: &[&[f64]]) -> Dense {
        Dense::from_rows(rows)
    }

    #[test]
    fn scalar_case_matches_closed_form() {
        // a=1, b=1, q=3, r=1: S^2 - 2S - 3 = 0 -> S = 3, K = 3, pole -2.
        let c = care(&d(&[&[1.0]]), &d(&[&[1.0]]), &d(&[&[3.0]]), &d(&[&[1.0]])).unwrap();
        assert!((c.s[(0, 0)] - 3.0).abs() < 1e-12, "S = {}", c.s[(0, 0)]);
        assert!((c.k[(0, 0)] - 3.0).abs() < 1e-12);
        // a=0, b=2, q=1, r=4: G = 1, S^2 = 1 -> S = 1, K = 2*1/4 = 0.5.
        let c = care(&d(&[&[0.0]]), &d(&[&[2.0]]), &d(&[&[1.0]]), &d(&[&[4.0]])).unwrap();
        assert!((c.s[(0, 0)] - 1.0).abs() < 1e-12);
        assert!((c.k[(0, 0)] - 0.5).abs() < 1e-12);
    }

    #[test]
    fn double_integrator_matches_closed_form() {
        // A=[0 1;0 0], B=[0;1], Q=I, R=1: S = [[sqrt3, 1],[1, sqrt3]], K = [1, sqrt3].
        let c = care(&d(&[&[0.0, 1.0], &[0.0, 0.0]]), &d(&[&[0.0], &[1.0]]), &Dense::eye(2), &d(&[&[1.0]])).unwrap();
        let r3 = 3.0f64.sqrt();
        assert!((c.s[(0, 0)] - r3).abs() < 1e-12);
        assert!((c.s[(0, 1)] - 1.0).abs() < 1e-12);
        assert!((c.s[(1, 1)] - r3).abs() < 1e-12);
        assert!((c.k[(0, 0)] - 1.0).abs() < 1e-12);
        assert!((c.k[(0, 1)] - r3).abs() < 1e-12);
    }

    #[test]
    fn unstabilisable_pair_is_an_error() {
        // The unstable mode is not reachable from B.
        let a = d(&[&[1.0, 0.0], &[0.0, -1.0]]);
        let b = d(&[&[0.0], &[1.0]]);
        assert!(care(&a, &b, &Dense::eye(2), &d(&[&[1.0]])).is_err());
    }

    #[test]
    fn shape_and_definiteness_errors() {
        let a = d(&[&[0.0, 1.0], &[0.0, 0.0]]);
        let b = d(&[&[0.0], &[1.0]]);
        assert!(care(&a, &b, &Dense::eye(3), &d(&[&[1.0]])).unwrap_err().contains("Q must be 2x2"));
        assert!(care(&a, &b, &Dense::eye(2), &d(&[&[-1.0]])).unwrap_err().contains("positive definite"));
    }
}
