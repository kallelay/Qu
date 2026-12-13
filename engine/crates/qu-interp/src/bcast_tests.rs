//! v0.4.22: a plain vector next to a matrix, in an ELEMENTWISE operator, is a
//! ROW (MATLAB/NumPy). Each test names the answer the old reading gave.
//! Expected matrices are worked out by hand in the comments.

use super::*;

fn run_ok(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\n--- script ---\n{src}"));
    it
}

fn err_of(src: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("expected an error from:\n{src}"),
        Err(e) => e.msg,
    }
}

/// The named variable as rows. A `Vec` is returned as one row.
fn rows(it: &Interp, name: &str) -> Vec<Vec<f64>> {
    match it.get(name) {
        Some(Value::Mat(m)) => (0..m.rows())
            .map(|r| (0..m.cols()).map(|c| m.get(r, c).unwrap()).collect())
            .collect(),
        Some(Value::Vec(v)) => vec![v.to_vec()],
        other => panic!("{name} is {other:?}"),
    }
}

fn warnings(it: &Interp) -> usize {
    it.out.matches("elementwise matrix op").count()
}

// ---- (a) n == c: the vector is a row ----

#[test]
fn square_matrix_plus_plain_vector_is_a_row_and_warns_once() {
    // Old answer: [11,12; 23,24] (the vector read as a column).
    let it = run_ok("x = [1,2;3,4] + [10,20]");
    assert_eq!(rows(&it, "x"), vec![vec![11.0, 22.0], vec![13.0, 24.0]]);
    assert_eq!(warnings(&it), 1, "output was: {}", it.out);
    assert!(it.out.contains("read as a ROW"), "output was: {}", it.out);
    assert!(it.out.contains("before v0.4.22"), "output was: {}", it.out);
    assert!(it.out.contains("[a, b].T"), "the fix must be named: {}", it.out);
    assert!(it.out.contains("ignore warning broadcast"), "output was: {}", it.out);
}

#[test]
fn every_elementwise_operator_reads_the_vector_as_a_row_in_both_orders() {
    let it = run_ok(
        "m = [1,2;3,4]\n\
         v = [10,20]\n\
         ignore warning broadcast\n\
         a = m + v\n\
         b = v + m\n\
         c = m - v\n\
         d = v - m\n\
         e = m .* v\n\
         f = m ./ [1,2]\n\
         g = [5,6;7,8] mod [3,4]\n\
         h = m .^ [2,1]\n",
    );
    // row [10,20] added to each row of [1,2;3,4]
    assert_eq!(rows(&it, "a"), vec![vec![11.0, 22.0], vec![13.0, 24.0]]);
    assert_eq!(rows(&it, "b"), vec![vec![11.0, 22.0], vec![13.0, 24.0]]);
    // 1-10, 2-20 / 3-10, 4-20
    assert_eq!(rows(&it, "c"), vec![vec![-9.0, -18.0], vec![-7.0, -16.0]]);
    // 10-1, 20-2 / 10-3, 20-4
    assert_eq!(rows(&it, "d"), vec![vec![9.0, 18.0], vec![7.0, 16.0]]);
    // 1*10, 2*20 / 3*10, 4*20
    assert_eq!(rows(&it, "e"), vec![vec![10.0, 40.0], vec![30.0, 80.0]]);
    // 1/1, 2/2 / 3/1, 4/2
    assert_eq!(rows(&it, "f"), vec![vec![1.0, 1.0], vec![3.0, 2.0]]);
    // 5%3, 6%4 / 7%3, 8%4
    assert_eq!(rows(&it, "g"), vec![vec![2.0, 2.0], vec![1.0, 0.0]]);
    // 1^2, 2^1 / 3^2, 4^1
    assert_eq!(rows(&it, "h"), vec![vec![1.0, 2.0], vec![9.0, 4.0]]);
    assert_eq!(warnings(&it), 0, "ignored, yet output was: {}", it.out);
}

#[test]
fn comparisons_and_two_argument_builtins_share_the_row_reading() {
    let it = run_ok(
        "ignore warning broadcast\n\
         m = [1,2;3,4]\n\
         gt = m > [2,3]\n\
         mx = max(m, [2,3])\n\
         mn = min(m, [2,3])\n\
         cl = clip(m, [2,3], [2,3])\n\
         hy = hypot([3,4;6,8], [4,3])\n",
    );
    // 1>2 0, 2>3 0 / 3>2 1, 4>3 1   (column reading: [0,0; 0,1])
    assert_eq!(rows(&it, "gt"), vec![vec![0.0, 0.0], vec![1.0, 1.0]]);
    // max: [2,3; 3,4]   (column reading: [2,2; 3,4])
    assert_eq!(rows(&it, "mx"), vec![vec![2.0, 3.0], vec![3.0, 4.0]]);
    // min: [1,2; 2,3]   (column reading: [1,2; 3,3])
    assert_eq!(rows(&it, "mn"), vec![vec![1.0, 2.0], vec![2.0, 3.0]]);
    // clip to exactly [2,3] per column
    assert_eq!(rows(&it, "cl"), vec![vec![2.0, 3.0], vec![2.0, 3.0]]);
    // hypot(3,4)=5 hypot(4,3)=5 / hypot(6,4) hypot(8,3)
    let hy = rows(&it, "hy");
    assert_eq!(hy[0], vec![5.0, 5.0]);
    assert!((hy[1][0] - 52f64.sqrt()).abs() < 1e-12 && (hy[1][1] - 73f64.sqrt()).abs() < 1e-12, "{hy:?}");
}

#[test]
fn rectangular_matrix_with_row_length_vector_is_unchanged_and_silent() {
    // n == c, r != c: already a row before v0.4.22 -- no change, no warning.
    let it = run_ok("x = [1,2,3;4,5,6] + [10,20,30]\ny = [1,2;3,4;5,6] + [10,20]");
    assert_eq!(rows(&it, "x"), vec![vec![11.0, 22.0, 33.0], vec![14.0, 25.0, 36.0]]);
    assert_eq!(rows(&it, "y"), vec![vec![11.0, 22.0], vec![13.0, 24.0], vec![15.0, 26.0]]);
    assert_eq!(warnings(&it), 0, "output was: {}", it.out);
}

// ---- (b) n == r, n != c: old column reading kept, loudly ----

#[test]
fn column_length_vector_keeps_the_old_result_but_warns() {
    // 2x3 + [10,20]: no row reading exists. Old answer kept: [11,12,13; 24,25,26].
    let it = run_ok("x = [1,2,3;4,5,6] + [10,20]");
    assert_eq!(rows(&it, "x"), vec![vec![11.0, 12.0, 13.0], vec![24.0, 25.0, 26.0]]);
    assert_eq!(warnings(&it), 1, "output was: {}", it.out);
    assert!(it.out.contains("COLUMN"), "output was: {}", it.out);
    assert!(it.out.contains("ROW"), "output was: {}", it.out);
    assert!(it.out.contains("[a, b].T"), "output was: {}", it.out);
    // 3x2 + [10,20,30]
    let it = run_ok("x = [1,2;3,4;5,6] + [10,20,30]");
    assert_eq!(rows(&it, "x"), vec![vec![11.0, 12.0], vec![23.0, 24.0], vec![35.0, 36.0]]);
    assert_eq!(warnings(&it), 1, "output was: {}", it.out);
    let it = run_ok("ignore warning broadcast\nx = [1,2,3;4,5,6] + [10,20]");
    assert_eq!(rows(&it, "x"), vec![vec![11.0, 12.0, 13.0], vec![24.0, 25.0, 26.0]]);
    assert_eq!(warnings(&it), 0);
}

// ---- (c) neither: an error that names both shapes and the fix ----

#[test]
fn a_vector_matching_neither_axis_is_an_error_naming_shapes_and_the_fix() {
    let m = err_of("x = [1,2,3;4,5,6] + [1,2,3,4]");
    assert!(m.contains("2x3"), "{m}");
    assert!(m.contains("do not broadcast"), "{m}");
    assert!(m.contains("ROW") && m.contains("needs 3 elements") && m.contains("it has 4"), "{m}");
    assert!(m.contains("[a, b].T"), "{m}");
    let m = err_of("x = max([1,2,3;4,5,6], [1,2,3,4])");
    assert!(m.contains("[a, b].T"), "min/max share the helper and the message: {m}");
    // the message is only added when a plain vector is involved
    let m = err_of("x = [1,2;3,4] + [1,2,3].T");
    assert!(m.contains("do not broadcast") && !m.contains("plain vector"), "{m}");
}

// ---- (d) explicit orientation ----

#[test]
fn explicit_columns_and_rows_broadcast_without_a_warning() {
    let it = run_ok(
        "c = [10,20].T\n\
         r = [10,20].T.T\n\
         a = [1,2;3,4] + c\n\
         b = [1,2;3,4] + r\n\
         d = [1,2,3].T + [10,20].T.T\n\
         e = [1,2,3].T .* [1,2].T.T\n",
    );
    // column [10;20] down each column
    assert_eq!(rows(&it, "a"), vec![vec![11.0, 12.0], vec![23.0, 24.0]]);
    // 1x2 row [10,20] along rows
    assert_eq!(rows(&it, "b"), vec![vec![11.0, 22.0], vec![13.0, 24.0]]);
    // Nx1 + 1xM -> NxM : 3x2
    assert_eq!(rows(&it, "d"), vec![vec![11.0, 21.0], vec![12.0, 22.0], vec![13.0, 23.0]]);
    assert_eq!(rows(&it, "e"), vec![vec![1.0, 2.0], vec![2.0, 4.0], vec![3.0, 6.0]]);
    assert_eq!(warnings(&it), 0, "output was: {}", it.out);
}

// ---- the warning: once per run, silenceable ----

#[test]
fn the_warning_is_once_per_run_across_a_long_loop_and_function_calls() {
    let it = run_ok(
        "m = [1,2;3,4]\n\
         s = 0\n\
         for i in 1 to 2000\n\
           y = m + [i, i]\n\
           s = s + y[0, 0]\n\
         end for\n\
         function f(a)\n\
           return a + [1, 1]\n\
         end function\n\
         z = f(m)\n\
         w = m - [1, 1]\n",
    );
    assert_eq!(warnings(&it), 1, "output was: {}", it.out);
    // s = sum over i=1..2000 of (1 + i) = 2000 + 2001000
    assert_eq!(it.get("s").map(|v| v.as_num().unwrap()), Some(2003000.0));
}

#[test]
fn ignore_warning_broadcast_silences_both_notes() {
    let it = run_ok("ignore warning broadcast\nx = [1,2;3,4] + [10,20]\ny = [1,2,3;4,5,6] + [10,20]");
    assert_eq!(warnings(&it), 0, "output was: {}", it.out);
    assert_eq!(rows(&it, "x"), vec![vec![11.0, 22.0], vec![13.0, 24.0]]);
}

#[test]
fn warns_even_when_the_statement_goes_on_to_fail() {
    let mut it = Interp::new();
    let r = it.run("x = ([1,2;3,4] + [10,20]) + [1,2,3,4]");
    assert!(r.is_err());
    assert_eq!(warnings(&it), 1, "output was: {}", it.out);
}

// ---- unchanged: linear algebra, scalars, vectors without a matrix ----

#[test]
fn matmul_and_solves_still_read_a_plain_vector_as_a_column() {
    let it = run_ok(
        "A = [1,2;3,4]\n\
         p = A * [10,20]\n\
         q = A \\ [5,6]\n\
         s = solve(A, [5,6])\n\
         t = [1,2,3,4;5,6,7,8] * [1,0,0,1]\n",
    );
    // [1*10+2*20; 3*10+4*20]
    assert_eq!(rows(&it, "p"), vec![vec![50.0], vec![110.0]]);
    // x = [-4; 4.5]:  1*-4+2*4.5 = 5, 3*-4+4*4.5 = 6 (a solve: compare with a tolerance)
    for name in ["q", "s"] {
        let r = rows(&it, name);
        assert_eq!(r.len(), 2, "{name}: {r:?}");
        assert!((r[0][0] + 4.0).abs() < 1e-9 && (r[1][0] - 4.5).abs() < 1e-9, "{name}: {r:?}");
    }
    // [1+4; 5+8]
    assert_eq!(rows(&it, "t"), vec![vec![5.0], vec![13.0]]);
    assert_eq!(warnings(&it), 0, "output was: {}", it.out);
}

#[test]
fn scalars_and_plain_vector_pairs_are_unchanged() {
    let it = run_ok(
        "m = [1,2;3,4]\n\
         a = m + 1\n\
         b = 2 * m\n\
         c = 10 - m\n\
         d = [1,2,3] + [10,20,30]\n\
         e = [1,2,3] .* 2\n",
    );
    assert_eq!(rows(&it, "a"), vec![vec![2.0, 3.0], vec![4.0, 5.0]]);
    assert_eq!(rows(&it, "b"), vec![vec![2.0, 4.0], vec![6.0, 8.0]]);
    assert_eq!(rows(&it, "c"), vec![vec![9.0, 8.0], vec![7.0, 6.0]]);
    assert_eq!(rows(&it, "d"), vec![vec![11.0, 22.0, 33.0]]);
    assert_eq!(rows(&it, "e"), vec![vec![2.0, 4.0, 6.0]]);
    assert_eq!(warnings(&it), 0, "output was: {}", it.out);
}

#[test]
fn bias_row_on_a_square_product_lands_on_the_right_axis() {
    // `X*W + b` with batch == out: the square case the autodiff benchmark's
    // comment warns about. X*W = [7,10;15,22]; + row [100,200].
    let it = run_ok("ignore warning broadcast\nX = [1,2;3,4]\nW = [1,2;3,4]\ny = X*W + [100,200]");
    assert_eq!(rows(&it, "y"), vec![vec![107.0, 210.0], vec![115.0, 222.0]]);
}

#[test]
fn gradient_of_a_vector_added_to_a_square_matrix_follows_the_row_reading() {
    // loss = sum((W + b) .* A) with b a row: d/db_j = column sum of A =
    // [1+3, 2+4] = [4, 6]. (Column reading gave the row sums [3, 7].)
    let it = run_ok(
        "ignore warning broadcast\n\
         W = param([1,2;3,4])\n\
         b = param([0.5, 1.5])\n\
         loss = sum((W + b) .* [1,2;3,4])\n\
         g = grad(loss, b)\n",
    );
    let g = rows(&it, "g");
    let flat: Vec<f64> = g.into_iter().flatten().collect();
    assert_eq!(flat, vec![4.0, 6.0]);
}

// ---- (n,1) matrix + plain vector of length n: the linear-model idiom ----

#[test]
fn a_single_column_matrix_with_a_plain_vector_stays_a_column_silently() {
    // `X*beta` is an n x 1 matrix; `+ noise` with a plain vector of length n
    // is the regression idiom. Result n x 1, no warning (NumPy/MATLAB would
    // give n x n; that is documented, and `.T.T` spells it).
    let it = run_ok(
        "X = [1,2;3,4;5,6]\n\
         beta = [1, 1]\n\
         y = X * beta + [100, 200, 300]\n\
         r = X * beta - [3, 7, 11]\n",
    );
    assert_eq!(rows(&it, "y"), vec![vec![103.0], vec![207.0], vec![311.0]]);
    assert_eq!(rows(&it, "r"), vec![vec![0.0], vec![0.0], vec![0.0]]);
    assert_eq!(warnings(&it), 0, "output was: {}", it.out);
    // the n x n expansion, spelled explicitly with a 1 x n row
    let it = run_ok("c = [1,2,3].T\nd = c + [10,20,30].T.T");
    assert_eq!(
        rows(&it, "d"),
        vec![vec![11.0, 21.0, 31.0], vec![12.0, 22.0, 32.0], vec![13.0, 23.0, 33.0]]
    );
}

#[test]
fn the_two_situations_each_warn_once_and_one_ignore_silences_both() {
    let it = run_ok(
        "a = [1,2;3,4] + [10,20]\n\
         b = [1,2,3;4,5,6] + [10,20]\n\
         c = [1,2;3,4] + [30,40]\n\
         d = [1,2,3;4,5,6] + [30,40]\n",
    );
    assert_eq!(warnings(&it), 2, "output was: {}", it.out);
    assert_eq!(it.out.matches("is read as a ROW (the MATLAB").count(), 1, "output was: {}", it.out);
    assert_eq!(it.out.matches("so it is read as a COLUMN").count(), 1, "output was: {}", it.out);
    let it = run_ok(
        "ignore warning broadcast\n\
         a = [1,2;3,4] + [10,20]\n\
         b = [1,2,3;4,5,6] + [10,20]\n",
    );
    assert_eq!(warnings(&it), 0, "output was: {}", it.out);
}

#[test]
fn dense_adds_its_bias_per_output_channel_even_when_batch_equals_output_size() {
    // x is 2 samples x 2 features, w the identity, b one value per OUTPUT
    // channel. Before v0.4.22, batch == out made the bias a column, adding
    // 10 to sample 0 and 20 to sample 1: [11,12; 23,24]. `dense` never
    // meant that, and says nothing now because it did not ask for a vector
    // reading -- it is a row by definition.
    let it = run_ok("y = dense([1,2;3,4], [1,0;0,1], [10,20])");
    assert_eq!(rows(&it, "y"), vec![vec![11.0, 22.0], vec![13.0, 24.0]]);
    assert_eq!(warnings(&it), 0, "output was: {}", it.out);
    // Same through autodiff: the gradient of sum(dense(..)) w.r.t. the bias is
    // one entry per output channel, each counting the 2 samples, and neither
    // the forward pass nor `grad` warns.
    let it = run_ok(
        "w = param([0.5, -0.3; 0.2, 0.8])\n\
         b = param([0.1, -0.1])\n\
         z = dense([1.0, 2.0; -0.5, 1.5], w, b)\n\
         loss = sum(z)\n\
         g = grad(loss, wrt = b)\n",
    );
    assert_eq!(warnings(&it), 0, "output was: {}", it.out);
    let flat: Vec<f64> = rows(&it, "g").into_iter().flatten().collect();
    assert_eq!(flat, vec![2.0, 2.0]);
}
