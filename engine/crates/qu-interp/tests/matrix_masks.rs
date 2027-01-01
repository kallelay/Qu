//! Conditions on matrices, `axis=`, counting and distances. The numbers are
//! those of NumPy 2 and SciPy 1.17 unless they can be counted by hand.

use qu_interp::Interp;

fn run(src: &str) -> Result<String, String> {
    let mut it = Interp::new();
    it.run(src).map_err(|e| e.msg)?;
    Ok(it.out.trim_end().to_string())
}

/// `M` and a few points, then `print` of each call; one line for each.
const DATA: &str = "M = [1, 5, 2, 7; 8, 3, 9, 4; 2, 2, 6, 1]\n\
X = [0, 0, 1; 3, 4, 1; 1, -1, 2; 5, 2, 0.5; 2, 2, 2]\nY = [1, 2, 3; 0, 1, 0]\n";

fn shows(calls: &[(&str, &str)]) {
    for (call, want) in calls {
        let got = run(&format!("{DATA}print({call})")).unwrap_or_else(|err| panic!("{call}\n{err}"));
        assert_eq!(&got, want, "{call}");
    }
}

/// The numbers of `call`, a matrix down its columns.
fn close(call: &str, want: &[f64]) {
    let src = format!("{DATA}r = {call}\nfor v in r[:]\n  print(sprintf(\"%.17g\", v))\nend");
    let out = run(&src).unwrap_or_else(|err| panic!("{call}\n{err}"));
    let got: Vec<f64> = out.split_whitespace().map(|w| w.parse().unwrap()).collect();
    assert_eq!(got.len(), want.len(), "{call}: {got:?}");
    for (a, b) in got.iter().zip(want) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{call}: {got:?}, not {want:?}");
    }
}

fn fails(src: &str, words: &[&str]) {
    let why = run(&format!("{DATA}{src}")).expect_err(src);
    for w in words {
        assert!(why.contains(w), "{src}: {why}");
    }
}

#[test]
fn a_condition_selects_and_assigns_in_a_matrix() {
    shows(&[
        ("M > 4", "[0, 1, 0, 1; 1, 0, 1, 0; 0, 0, 1, 0]"),
        ("M[M > 4]", "[8, 5, 9, 6, 7]"),
        ("M[not (M > 4) and M > 2]", "[3, 4]"),
        ("M[M[:, 0] > 4, :]", "[8, 3, 9, 4]"),
        ("sum(M > 4)", "5"),
        ("where(M > 4)", "[1, 3, 7, 8, 9]"),
        ("where(M > 4, M, 0)", "[0, 5, 0, 7; 8, 0, 9, 0; 0, 0, 6, 0]"),
        ("isnan([1, nan; 3, 4])", "[0, 1; 0, 0]"),
        ("ind2sub(M, argmax(M))", "{row = 1, col = 2}"),
    ]);
    let after = |change: &str| run(&format!("{DATA}{change}\nprint(M)")).unwrap();
    assert_eq!(after("M[M > 4] = 0"), "[1, 0, 2, 0; 0, 3, 0, 4; 2, 2, 0, 1]");
    assert_eq!(after("M[M > 4] += 100"), "[1, 105, 2, 107; 108, 3, 109, 4; 2, 2, 106, 1]");
    assert_eq!(after("M[M > 6] = [1, 2, 3]"), "[1, 5, 2, 3; 1, 3, 2, 4; 2, 2, 6, 1]");
    assert_eq!(run("T = [20.1, nan; 19.8, 21.5]\nT[isnan(T)] = 0\nprint(T)").unwrap(), "[20.1, 0; 19.8, 21.5]");
    fails("M[X > 1]", &["3x4"]);
    fails("if M > 4\n  print(1)\nend", &["any(...)", "all(...)"]);
}

/// A condition stays one: a part of it selects as well, and does not count as
/// the positions 0 and 1.
#[test]
fn a_part_of_a_condition_is_a_condition() {
    let c = "M = [1, 2; 3, 4]\nx = [10, 20]\nc = M > 2\n";
    for (call, want) in [
        ("c", "[0, 0; 1, 1]"),
        ("c[:, 0]", "[F, T]"),
        ("c[1, 0]", "true"),
        ("x[c[:, 0]]", "[20]"),
        ("x[not c[:, 0]]", "[10]"),
        ("x[c'[0, :]]", "[20]"),
        ("M[c[:, 0], :]", "[3, 4]"),
        ("flipud(c)[0, :]", "[T, T]"),
        ("repmat(c, 1, 2)[1, :]", "[T, T, T, T]"),
        ("[true, false; false, true][0, :]", "[T, F]"),
        ("isin([1, 2; 3, 4], [1, 4])[0, :]", "[T, F]"),
        ("sum(c)", "2"),
        ("(c * 2)[1, :]", "[2, 2]"),
    ] {
        assert_eq!(run(&format!("{c}print({call})")).unwrap_or_else(|err| panic!("{call}\n{err}")), want, "{call}");
    }
    assert_eq!(run(&format!("{c}c[0, :] = [true, false]\nprint(c[:, 0])\nc[0, 0] = 7\nprint(c[0, :])")).unwrap(), "[T, T]\n[7, 0]");
}

/// What `M[M > 0]` gives is read down the columns, so a matrix that is put
/// in there is, too.
#[test]
fn a_matrix_goes_into_the_cells_of_a_condition() {
    let m = "M = [1, 2; 3, 4]\nB = [10, 20; 30, 40]\n";
    for (change, want) in [
        ("M[M > 0] = B", "[10, 20; 30, 40]"),
        ("M[M > 0] += B", "[11, 22; 33, 44]"),
        ("M[:] = B", "[10, 20; 30, 40]"),
        ("M[0:1, 0:1] = B", "[10, 20; 30, 40]"),
        ("M = M * 1i\nM[B > 0] = B", "[10, 20; 30, 40]"),
        ("M = M * 1 V\nM[M > 0 V] = B * 1 V", "[10, 20; 30, 40] V"),
        ("M = M * 1 V\nM[0:1, 0:1] = B * 1 V", "[10, 20; 30, 40] V"),
    ] {
        assert_eq!(run(&format!("{m}{change}\nprint(M)")).unwrap_or_else(|err| panic!("{change}\n{err}")), want, "{change}");
    }
}

#[test]
fn means_and_filters_of_complex_values_and_tables() {
    shows(&[
        ("mean([1+1i, 2; 3, 4], axis=0)", "[2 + 0.5j, 3]"),
        ("mean([1+1i, 2; 3, 4])", "2.5 + 0.25j"),
        ("sum([1+1i, 2; 3, 4])", "10 + 1j"),
        ("filter([0.5, 0.5], 1, [1+1i, 2, 3i])", "[0.5 + 0.5j, 1.5 + 0.5j, 1 + 1.5j]"),
        ("filter([0.5, 0.5], 1, table(a=[1, 3], b=[2, 4]), axis=0)", "[0.5, 1; 2, 3]"),
        ("trapz([0, 1], table(a=[1, 3], b=[2, 4]), axis=0)", "[2, 3]"),
        ("logsumexp([1, nan])", "NaN"),
    ]);
    fails("filter([0.5, 0.5], 1, table(a=[1, 3], b=[2, 4]))", &["axis=0"]);
    fails("mean([1, nan, 3], weights=[1, 1, 1], on_invalid=\"error\")", &["index 1"]);
}

#[test]
fn one_column_or_one_row_at_a_time() {
    shows(&[
        ("sort(M, axis=1)", "[1, 2, 5, 7; 3, 4, 8, 9; 1, 2, 2, 6]"),
        ("sort(M, \"desc\", axis=0)", "[8, 5, 9, 7; 2, 3, 6, 4; 1, 2, 2, 1]"),
        ("argsort(M, axis=0)", "[0, 2, 0, 2; 2, 1, 2, 1; 1, 0, 1, 0]"),
        ("cumsum(M, axis=0)", "[1, 5, 2, 7; 9, 8, 11, 11; 11, 10, 17, 12]"),
        ("diff(M, axis=1)", "[4, -3, 5; -5, 6, -5; 0, 4, -5]"),
        ("any(M > 8, axis=1)", "[F, T, F]"),
        ("all(M > 1, axis=0)", "[F, T, T, F]"),
        ("nnz(M > 4, axis=0)", "[1, 1, 2, 1]"),
        ("percentile(M, 50, axis=0)", "[2, 3, 6, 4]"),
        ("mode(M, axis=1)", "[1, 3, 2]"),
        ("trapz(M, axis=1)", "[11, 18, 9.5]"),
        ("trapz([0, 2, 3], M, axis=0)", "[14, 10.5, 18.5, 13.5]"),
        ("fft([1, 2; 3, 4], axis=0)", "[4, 6; -2, -2]"),
        ("sum([1 + 2j, 2; 3, 4j], axis=0)", "[4 + 2j, 2 + 4j]"),
    ]);
    close("skewness(M, axis=0)", &[0.6520121170440465, 0.3818017741606059, -0.17280054407865056, 0.0]);
    close("kurtosis(M, axis=1)", &[1.3956043956043955, 1.1479289940828403, 2.235277219189888]);
    close("norm(M, axis=0)", &[69f64.sqrt(), 38f64.sqrt(), 11.0, 66f64.sqrt()]);
    close("gradient(M, axis=1)", &[4.0, -5.0, 0.0, 0.5, 0.5, 2.0, 1.0, 0.5, -0.5, 5.0, -5.0, -5.0]);
    close("filter([1, 1], [1, -0.5], M, axis=0)", &[1.0, 9.5, 14.75, 5.0, 10.5, 10.25, 2.0, 12.0, 21.0, 7.0, 14.5, 12.25]);
    // Constants stay, and the matrix may be the third argument.
    close("filtfilt([0.2, 0.3], [1, -0.5], 3 * ones(2, 20), axis=1)", &[3.0; 40]);
    close("mean(M, axis=0, weights=[1, 2, 3])", &[23.0 / 6.0, 17.0 / 6.0, 19.0 / 3.0, 3.0]);
    // A table of numbers goes where a matrix goes.
    let table = "t = table(a=[1, 2], b=[3, 5])\n";
    assert_eq!(run(&format!("{table}print(mean(t, axis=0), max(t, axis=1), cumsum(t, axis=0))")).unwrap(), "[1.5, 4] [3, 5] [1, 3; 3, 8]");
    fails(&format!("{table}mean(t)"), &["`t.a`", "`t as matrix`"]);
    fails("mean(table(a=[1, 2], who=[\"x\", \"y\"]), axis=0)", &["`who`"]);
    // A unit stays, and a row that is one number is a vector.
    assert_eq!(run("print(cumsum([1, 2; 3, 4] * 1 V, axis=0))").unwrap(), "[1, 2; 4, 6] V");
}

#[test]
fn the_axis_of_other_languages_is_answered_with_axis() {
    for call in ["sum(M, 1)", "mean(M, 2)", "cumsum(M, 1)", "any(M > 4, 1)", "sort(M, 1)", "max(M, [], 1)", "min(M, [], 2)", "std(M, 0, 1)"] {
        let f = call.split('(').next().unwrap();
        fails(call, &[&format!("{f}(M, axis=0)"), &format!("{f}(M, axis=1)")]);
    }
    fails("fft(M)", &["3x4", "fft(M, axis=0)"]);
    fails("sum(M, axis=2)", &["0 or 1"]);
    fails("cumsum(M, axis=2)", &["axis 0", "axis 1"]);
    // Those that mean something else stay.
    shows(&[("max(M, 3)", "[3, 5, 3, 7; 8, 3, 9, 4; 3, 3, 6, 3]"), ("sort([3, 1, 2], true)", "[3, 2, 1]")]);
}

#[test]
fn positions_and_sums_of_groups() {
    shows(&[
        ("accumarray([0, 2, 0], [5, 7, 1])", "[6, 0, 7]"),
        ("accumarray([0, 2, 0], [5, 7, 1], max)", "[5, 0, 7]"),
        ("accumarray([0, 2, 0], [5, 7, 1], v => length(v), size=4, fill=-1)", "[2, -1, 1, -1]"),
        ("accumarray([0, 0; 1, 2; 0, 0], [5, 7, 1])", "[6, 0, 0; 0, 0, 7]"),
        ("accumarray([[0, 1, 0]; [0, 2, 0]]', 1)", "[2, 0, 0; 0, 0, 1]"),
        ("accumarray([0, 1, 0], [1 V, 2 V, 3 V])", "[4, 2] V"),
        ("sub2ind(M, 2, 3)", "11"),
        ("sub2ind([3, 4], [0, 2], [1, 3])", "[3, 11]"),
        ("M[sub2ind(M, 1, 2)]", "9"),
        ("ind2sub([3, 4], [0, 11])", "{row = [0, 2], col = [0, 3]}"),
        // Sizes of 2 are sizes, not a matrix of them.
        ("ind2sub([1; 5], 1)", "{row = 0, col = 1}"),
        ("sub2ind(zeros(1, 2), 0, 1)", "1"),
        // One row and one column, with one value.
        ("accumarray([[2]; [1]]', [5])", "[0, 0; 0, 0; 0, 5]"),
        ("accumarray([2, 1], [5], size=[3, 2])", "[0, 0; 0, 0; 0, 5]"),
        ("accumarray([2, 1], 5)", "[0, 5, 5]"),
    ]);
    fails("accumarray([0, 1.5], [1, 2])", &["accumarray"]);
    fails("accumarray([0, 1], [1, 2, 3])", &["2 positions", "3 values"]);
    fails("accumarray([[0, 1, 0], [0, 2, 0]], [1, 2, 3])", &["6 positions", "[r; c]'"]);
    fails("accumarray([0, 5], [1, 2], size=3)", &["6 or more"]);
    fails("sub2ind(M, 3, 0)", &["3x4"]);
    fails("ind2sub(M, 12)", &["3x4"]);
}

#[test]
fn counts_of_values_and_of_pairs() {
    shows(&[
        ("histcounts([1, 2, 2, 3, 9], [0, 2, 4])", "{counts = [1, 3], centers = [1, 3], edges = [0, 2, 4], outside = 1}"),
        ("histcounts([1, 2, 2, 3, 9], 2).counts", "[4, 1]"),
        ("histcounts([1, 2, 2, 3, 9], 5, range=[0, 5]).counts", "[0, 1, 2, 1, 0]"),
        ("histcounts([0, 1, 1, 3], 2, normalize=\"probability\").counts", "[0.75, 0.25]"),
        ("histcounts([0, 1, 1, 4], 2, normalize=\"density\").counts", "[0.375, 0.125]"),
        ("histcounts([0, 1, 1, 4], 2, normalize=\"cumulative\").counts", "[3, 4]"),
    ]);
    let table = "t = table(who=[\"a\", \"b\", \"a\", \"a\"], how=[\"yes\", \"no\", \"yes\", \"no\"])\nc = crosstab(t, \"who\", \"how\")\n";
    assert_eq!(run(&format!("{table}print(c.no, c.yes)")).unwrap(), "[1, 1] [2, 0]");
    // The names of the rows are no counts.
    assert!(run(&format!("{table}print(chi2test(c, correction=false).df)")).unwrap().ends_with("\n1"));
    assert_eq!(run(&format!("{table}print(round(fisher_exact(c).p, 6))")).unwrap(), "1");
    // Values that look alike when printed are two columns all the same.
    assert_eq!(run("print(colnames(crosstab([1, 1, 1], [0.1, 0.1000000001, 0.1])))").unwrap(), "(\"group\", \"0.1\", \"0.1000000001\")");
    fails("histcounts([1, nan, 2])", &["place 1", "isfinite"]);
    fails("histcounts([1, 2], [3, 2])", &["must rise"]);
    fails("crosstab([1, 2], [1, 2, 3])", &["crosstab"]);
}

#[test]
fn distances_between_points() {
    close("distances([0, 0; 3, 4])", &[0.0, 5.0, 5.0, 0.0]);
    close("distances(X, Y, metric=\"manhattan\")", &[5.0, 6.0, 4.0, 6.5, 2.0, 2.0, 7.0, 5.0, 6.5, 5.0]);
    close("distances(X, Y, metric=\"chebyshev\")", &[2.0, 2.0, 3.0, 4.0, 1.0, 1.0, 3.0, 2.0, 5.0, 2.0]);
    close("distances(X, Y, metric=(a, b) => max(abs(a - b)))", &[2.0, 2.0, 3.0, 4.0, 1.0, 1.0, 3.0, 2.0, 5.0, 2.0]);
    close(
        "distances(X, Y, metric=\"minkowski\", p=1.5)",
        &[3.5387186276812526, 4.160167646103807, 3.3735052869592628, 5.227743155817348, 1.5874010519681994, 1.5874010519681994, 5.062997719741169, 3.5387186276812526, 5.395818444400141, 3.5387186276812526],
    );
    close("distances(X, Y, metric=\"cosine\")[:, 0]", &[0.1982162742627268, 0.26620061429465713, 0.454455274410019, 0.4811254783372292, 0.07417990022744847]);
    close("distances(X, metric=\"mahalanobis\")[:, 0]", &[0.0, 2.362644609804616, 2.362644609804615, 2.8231452767669154, 2.7426972234830242]);
    // The spread is that of the first set, or of the only one with more than a point.
    let far = [0.8429272304235246, 0.6282808624375432, 1.3278395591097751, 1.6858544608470492, 1.8848425873126298];
    close("distances([0, 0; 1, 0; 0, 2; 3, 3; 1, 4], [1, 1], metric=\"mahalanobis\")", &far);
    close("distances([1, 1], [0, 0; 1, 0; 0, 2; 3, 3; 1, 4], metric=\"mahalanobis\")", &far);
    close("distances([0, 0; 3, 4], metric=\"minkowski\", p=inf)", &[0.0, 4.0, 4.0, 0.0]);
    let r = run("print(distances([0, nan; 1, 1], metric=\"chebyshev\")[0, 1], distances([nan, 0; 1, 1], metric=\"chebyshev\")[0, 1])");
    assert_eq!(r.unwrap(), "NaN NaN");
    // A vector beside a matrix is one point.
    close("distances(X, [1, 2, 3], metric=\"squared\")", &[9.0, 12.0, 10.0, 22.25, 2.0]);
    fails("distances(X, Y, metric=\"cos\")", &["\"cosine\""]);
    fails("distances(X, [1, 2; 3, 4])", &["3 coordinates"]);
    fails("distances([1, 1, 1; 2, 2, 2; 1, 5, 2], metric=\"correlation\")", &["point 0"]);
    fails("distances(X[0:2, :], metric=\"mahalanobis\")", &["more than 3"]);
}

#[test]
fn trees_of_clusters_and_their_pictures() {
    close("linkage(X).height", &[1.7320508075688772, 2.449489742783178, 3.3166247903554, 6.603029607687671]);
    close("linkage(X, \"average\").height", &[1.7320508075688772, 2.449489742783178, 3.1131916447593495, 4.54466390047855]);
    close("linkage(X, method=\"complete\").height", &[1.7320508075688772, 2.449489742783178, 3.3541019662496847, 5.477225575051661]);
    close("linkage(X, \"single\").height", &[1.7320508075688772, 2.449489742783178, 2.8722813232690143, 3.0]);
    shows(&[
        ("linkage(X).size", "[2, 2, 3, 5]"),
        ("agglomerative(X, height=3)", "[0, 1, 0, 2, 1]"),
        ("agglomerative(X, height=3) == agglomerative(X, 3)", "[T, T, T, T, T]"),
    ]);
    for call in ["dendrogram(X)", "dendrogram(linkage(X, \"single\"), labels=[\"a\", \"b\", \"c\", \"d\", \"e\"], cut=2)", "qqplot(X[:])", "qqplot(X[:], Y[:], label=\"both\")"] {
        run(&format!("{DATA}{call}")).unwrap_or_else(|err| panic!("{call}\n{err}"));
    }
    // The writers of PNG and PDF read no names of colours.
    let mut it = Interp::new();
    it.run(&format!("{DATA}qqplot(X[:], color=\"red\")\nfigure()\ndendrogram(X)")).unwrap();
    let svg = it.all_figures_svg(600.0, 400.0, false).concat();
    assert!(svg.contains("#808080") && svg.contains("#ff0000") && !svg.contains("\"gray\""));
    fails("agglomerative(X, 2, height=3)", &["one of them"]);
    fails("linkage(X, \"single\", method=\"ward\")", &["twice"]);
    fails("dendrogram(X, labels=[\"a\"])", &["1 names", "5 rows"]);
    fails("qqplot([1, 2])", &["3 or more"]);
}

#[test]
fn special_matrices_correlations_and_volumes() {
    shows(&[
        ("blkdiag([1, 2; 3, 4], 5)", "[1, 2, 0; 3, 4, 0; 0, 0, 5]"),
        ("blkdiag([], [1, 2])", "[1, 2]"),
        ("magic(3)", "[8, 1, 6; 3, 5, 7; 4, 9, 2]"),
        ("magic(4)", "[16, 2, 3, 13; 5, 11, 10, 8; 9, 7, 6, 12; 4, 14, 15, 1]"),
        ("hadamard(4)", "[1, 1, 1, 1; 1, -1, 1, -1; 1, 1, -1, -1; 1, -1, -1, 1]"),
    ]);
    for n in [5, 6, 10, 12] {
        let src = format!("A = magic({n})\nprint(unique([sum(A, axis=0), sum(A, axis=1), trace(A)]))\nprint(all(sort(A[:]) == (1:{})))", n * n);
        let out = run(&src).unwrap();
        assert!(out.starts_with(&format!("[{}]", n * (n * n + 1) / 2)) && out.ends_with("true"), "{n}: {out}");
    }
    for n in [1, 2, 12, 20, 24, 40] {
        let src = format!("H = hadamard({n})\nprint(max(abs(H * H' - {n} * eye({n}))))");
        assert_eq!(run(&src).unwrap(), "0", "{n}");
    }
    close("[corr([1, 2, 3, 4, 5], [2, 1, 4, 3, 9], method=\"spearman\"), corr([1, 2, 2, 4, 5], [2, 1, 4, 3, 9], method=\"kendall\")]", &[0.8, 0.5270462766947299]);
    close("[integral3((x, y, z) => exp(-x - y * z), 0, 1, 0, x => x, 0, (x, y) => x + y), 0]", &[0.19304879874620692, 0.0]);
    fails("magic(2)", &["no magic square"]);
    fails("hadamard(6)", &["n=6"]);
    fails("corr([1, 2], [1, 2], method=\"rank\")", &["\"spearman\""]);
}

const MODEL: &str = "a = randn(200, 1, seed=1)\nb = 5 * randn(200, 1, seed=2) + 3\nc = randn(200, 1, seed=3)\ny = 10 * a + b\n\
t = table(a=a, b=b, c=c)\nother = table(c=c, b=b, a=a)\nm = ols_model(t, y)\n";

#[test]
fn explanations_and_pipelines_take_columns_by_name() {
    let shows = |src: &str, want: &str| assert_eq!(run(&format!("{MODEL}{src}")).unwrap_or_else(|err| panic!("{src}\n{err}")), want, "{src}");
    shows("print(max(abs(predict(m, t) - predict(m, other))) < 1e-9)", "true");
    shows("p = shap_values(m, t.head(5), background=t)\nq = shap_values(m, t.head(5), background=other)\nprint(p.base == q.base)", "true");
    shows("p = permutation_importance(m, t, y, seed=1)\nprint(argmax(p), abs(p[2]) < 1e-9)", "0 true");
    // A pipeline is asked only for the columns that its stages look at.
    let stages = "feats(X) := X.select(\"a\", \"b\")\nest(X, y) := ols_model(X, y)\n\
                  p = pipeline(\"feats\", \"est\").fit(table(id=0:199, a=a, b=b), y)\n";
    shows(&format!("{stages}print(max(abs(p.predict(table(b=b, a=a)) - y)) < 1e-9)"), "true");
    let why = run(&format!("{MODEL}{stages}p.predict(table(a=a))")).unwrap_err();
    assert!(why.contains('b'), "{why}");
    // The answers follow the columns of the model, and say which they are.
    shows("print(shap_values(m, other.head(3), background=t).features, lime_explain(m, other, 0, seed=1).features)", "(\"a\", \"b\", \"c\") (\"a\", \"b\", \"c\")");
    shows("print(max(abs(partial_dependence(m, other, \"a\").average - partial_dependence(m, t, 0).average)) < 1e-9)", "true");
    shows("print(size(shap_values(m, [1, 2, 3], background=t).values))", "[1, 3]");
    // Stages that ask for a column by its name are explained, too.
    let named = "feats(X) := X.select(\"a\", \"b\")\nest(X, y) := ols_model(X, y)\np = pipeline(\"feats\", \"est\").fit(table(a=a, b=b), y)\n";
    shows(&format!("{named}s = shap_values(p, table(b=b, a=a).head(3), background=table(a=a, b=b))\ni = permutation_importance(p, table(a=a, b=b), y, seed=1)\nprint(size(s.values), length(i))"), "[3, 2] 2");
    // A stage that asks a missing column only for one value (here 1) is found.
    let rare = "feats(d) := table(x=d.x, one=where(d.group == 1, 1, 0))\nest(X, y) := ols_model(X, y)\n\
                p = pipeline(\"feats\", \"est\").fit(table(x=1:6, group=[1, 2, 1, 2, 1, 2]), [11, 2, 13, 4, 15, 6])\n";
    shows(&format!("{rare}print(round(p.predict(table(group=[1], x=[7])), 6))"), "[17]");
    let why = run(&format!("{rare}p.predict(table(x=[7]))")).unwrap_err();
    assert!(why.contains("`group`"), "{why}");
    // A scaler gives its columns back by name.
    let scaled = "u = table(a=[1, 2, 3], b=[20, 10, 50])\ns = fit_scaler(u)\nz = s.transform(u)\n";
    shows(&format!("{scaled}print(round(s.inverse_transform(table(b=z[:, 1], a=z[:, 0])), 6))"), "[1, 20; 2, 10; 3, 50]");
    let why = run(&format!("{scaled}s.inverse_transform(table(b=z[:, 1], other=z[:, 0]))")).unwrap_err();
    assert!(why.contains("`a`"), "{why}");
    for call in ["partial_dependence(m, t, \"d\")", "shap_values(m, table(b=b, a=a))", "partial_dependence(m, table(b=b, a=a), 0)", "lime_explain(m, table(b=b, a=a), 0, seed=1)", "predict(m, table(b=b, a=a))"] {
        let why = run(&format!("{MODEL}{call}")).expect_err(call);
        assert!(why.contains("`c`") || why.contains("`d`"), "{call}: {why}");
    }
}
