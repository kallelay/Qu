//! What two reviews of v0.4.52 found, each case as it was reported.

use qu_interp::{display_value, Interp};

fn say(src: &str) -> String {
    let mut it = Interp::new();
    let (before, last) = src.rsplit_once("; ").unwrap_or(("", src));
    match it.run(&format!("{}\nr = {last}", before.replace("; ", "\n"))) {
        Ok(_) => display_value(it.get("r").unwrap()),
        Err(e) => format!("error: {}", e.msg),
    }
}

fn answers(cases: &[(&str, &str)]) {
    for (src, answer) in cases {
        assert_eq!(say(src), *answer, "{src}");
    }
}

fn refusals(cases: &[(&str, &str)]) {
    for (src, part) in cases {
        let got = say(src);
        assert!(got.starts_with("error: ") && got.contains(part), "{src}\n  gives {got}\n  not   {part}");
    }
}

#[test]
fn a_target_stacked_as_rows_is_refused_everywhere() {
    refusals(&[
        ("polyfit([1, 2, 3, 4], [1, 2;3, 4], 1)", "`y` is a 2 by 2 matrix"),
        ("rmse([1, 2;3, 4], [1, 3, 2, 4])", "`actual` is a 2 by 2 matrix"),
        ("rmse([1, 3, 2, 4], [1, 2;3, 4])", "`predicted` is a 2 by 2 matrix"),
        ("m = ols_model([1, 2, 3, 4], [1, 2, 3, 4]); score(m, [1, 2, 3, 4], [1, 2;3, 4])", "`y` is a 2 by 2 matrix"),
    ]);
    answers(&[("rmse([1, 2;3, 4], [1, 2;3, 5])", "0.5")]);
}

#[test]
fn flip_counts_axes_like_everything_else() {
    answers(&[
        ("flip([1, 2;3, 4], axis=0)", "[3, 4; 1, 2]"),
        ("flip([1, 2;3, 4], axis=1)", "[2, 1; 4, 3]"),
        ("flip([1, 2;3, 4], dim=1)", "[3, 4; 1, 2]"),
        ("flip([1, 2;3, 4], 2)", "[2, 1; 4, 3]"),
    ]);
    refusals(&[("flip([1, 2;3, 4], axis=2)", "0 (the rows change places) or 1")]);
}

#[test]
fn yes_and_no_options_read_one_and_zero() {
    answers(&[
        ("grep(\"a\\nb\", \"a\", invert=1)", "(\"b\")"),
        ("grep(\"a\\nb\", \"a\", invert=0)", "(\"a\")"),
        ("dense_layer(2, 3, per_step=1).per_step", "true"),
    ]);
    refusals(&[
        ("grep(\"a\\nb\", \"a\", invert=\"yes\")", "invert= is true or false, found the text"),
        ("adc(0.3, 3, dither=2)", "dither= is true or false, found 2"),
        ("windows([1, 2, 3, 4], 2, starts=\"x\")", "starts= is true or false"),
    ]);
}

#[test]
fn a_low_pass_has_one_cutoff() {
    refusals(&[
        ("butter(4, [0.2, 0.4], \"low\")", "has one cutoff, found 2"),
        ("butter(4, \"high\", [0.2, 0.4], 2)", "has one cutoff, found 2"),
        ("cheby1(4, 1, [0.2, 0.4], \"low\")", "has one cutoff, found 2"),
        ("fir1(10, [0.2, 0.4])", "has one cutoff, found 2"),
    ]);
    answers(&[
        ("max(abs(butter(order=2, cutoff=0.3).sos - butter(2, 0.3).sos))", "0"),
        ("butter(2, kind=\"high\", cutoff=0.3).sos[0, 0] == butter(2, 0.3, \"high\").sos[0, 0]", "true"),
        ("butter(order=2, cutoff=[0.3, 0.4]).sos[1, 3] == butter(2, [0.3, 0.4]).sos[1, 3]", "true"),
        ("butter(2, cutoff=30, fs=200).sos[0, 0] == butter(2, \"low\", 30, 200).sos[0, 0]", "true"),
    ]);
}

#[test]
fn a_size_beyond_the_memory_can_be_caught() {
    for call in [
        "linspace(0, 1, 1e13)", "logspace(0, 1, 1e13)", "hann(1e13)", "eye(1e7)", "reshape([1], 1e13, 1)", "fft([1, 2], 1e13)",
        "zeros(1e7, 1) - zeros(1, 1e7)", "zeros(1e7, 1) * zeros(1, 1e7)", "outer(zeros(1e7), zeros(1e7))", "meshgrid(zeros(1e7), zeros(1e7))",
        "repmat([1, 2], 1e7, 1e7)", "vander(zeros(1e7))", "toeplitz(zeros(1e7))", "hankel(zeros(1e7))", "upsample([1, 2], 1e13)", "resample_int([1, 2], 1e13, 1)", "histogram([1, 2], 1e13)",
    ] {
        let got = say(call);
        assert!(got.contains("not enough memory"), "{call}: {got}");
    }
}

#[test]
fn a_function_written_in_place_goes_by_name() {
    answers(&[
        ("round(quad(f=t => t^2, a=0, b=1), 6)", "0.333333"),
        ("map([1, 2], f=v => v + 1)", "(2, 3)"),
        ("round(curve_fit(model=(x, a, b) => a*x + b, xdata=[1, 2, 3], ydata=[2, 4, 7], p0=[1, 1]).params[0], 6)", "2.5"),
    ]);
}

#[test]
fn missing_values_in_the_data_of_a_fit_are_named() {
    refusals(&[
        ("curve_fit((x, a, b) => a*x + b, [0, 1, 2, 3], [3, 5, nan, 9], [1, 0])", "ydata[2] is NaN"),
        ("curve_fit((x, a, b) => a*x + b, [0, nan, 2, 3], [3, 5, 7, 9], [1, 0])", "xdata[1] is NaN"),
    ]);
    answers(&[(
        "x = [0, 1, 2, 3]; y = [3, 5, nan, 9]; ok = isfinite(x) and isfinite(y); round(curve_fit((x, a, b) => a*x + b, x[ok], y[ok], [1, 0]).params, 6)",
        "[2, 3]",
    )]);
}

#[test]
fn counts_are_whole_numbers() {
    refusals(&[
        ("curve_fit((x, a) => a*x, [1, 2], [1, 2], [1], max_iter=-1)", "whole number from 0 on"),
        ("rot90([1, 2;3, 4], 1.5)", "whole number of quarter turns"),
        ("stft(1 to 1000, 256, 64.5)", "`hop` is a whole number"),
        ("spectrogram(1 to 1000, 256, 64.5)", "`hop` is a whole number"),
        ("ste(1 to 1000, 256, 64.5)", "`hop` is a whole number"),
        ("randi(1.5, 3)", "both ends are whole numbers"),
        ("reshape([1, 2, 3], 0, 3)", "do not fit into 0 x 3"),
    ]);
    answers(&[("rot90([1, 2;3, 4], -1)", "[3, 1; 4, 2]"), ("kmeans([1, 2, 9, 10], 2, init=none)", "[0, 0, 1, 1]")]);
}

#[test]
fn a_function_that_calls_itself_takes_no_longer_than_the_script() {
    let mut it = Interp::new();
    it.set_profiling(true);
    let start = std::time::Instant::now();
    it.run("function fib(n)\n  if n < 2\n    return n\n  end\n  return fib(n - 1) + fib(n - 2)\nend\nx = fib(15)").unwrap();
    let whole = start.elapsed();
    let lines = it.line_stats();
    let five = lines.iter().find(|l| l.1 == 5).unwrap();
    assert_eq!(five.2, 986, "each visit counts");
    assert!(lines.iter().all(|l| l.3 <= whole), "{lines:?} of {whole:?}");
    let calls = it.profile_stats();
    assert_eq!((calls[0].0, calls[0].1), ("fib", 1973));
    assert!(calls[0].2 <= whole, "{calls:?} of {whole:?}");
}

#[test]
fn x_by_name_for_the_integrals_of_samples() {
    answers(&[
        ("trapz([1, 2, 3], x=[0, 2, 4])", "8"),
        ("trapz([0, 2, 4], [1, 2, 3])", "8"),
        ("cumtrapz([1, 2, 3], x=[0, 2, 4])", "[0, 3, 8]"),
    ]);
}

#[test]
fn networks_and_scalers_take_one_point_a_row_target_and_a_table() {
    let net = "X = randn(40, 2, seed=3); m = quick_mlp(X, X[:, 0], epochs=5, seed=1); ";
    answers(&[
        (&format!("{net}m.predict([1, 2])[0] == m.predict([1, 2;5, 6])[0, 0]"), "true"),
        (&format!("{net}max(abs(quick_mlp(X, reshape(X[:, 0], 1, 40), epochs=5, seed=1).predict(X) - m.predict(X)))"), "0"),
        ("s = fit_scaler([1, 2;3, 5;5, 1]); s.transform([1, 2]) - s.transform([1, 2;3, 4])[0, :]", "[0, 0]"),
        ("s = fit_scaler([1, 2;3, 5;5, 1]); round(s.inverse_transform(s.transform([1, 2])), 9)", "[1, 2]"),
        ("t = table(a=[1, 2, 3, 4], b=[2, 1, 5, 3]); fit_scaler(t).transform(t)[0, 1] == fit_scaler(t as matrix).transform(t as matrix)[0, 1]", "true"),
        ("t = table(a=[1, 2, 3, 4], b=[2, 1, 5, 3]); size(quick_mlp(t, [1, 2, 3, 4], epochs=2, seed=1).predict(t as matrix))", "[4, 1]"),
        ("transpose(table(a=[1, 2], b=[3, 4]))", "[1, 2; 3, 4]"),
    ]);
    refusals(&[(&format!("{net}m.predict([1, 2, 3])"), "takes 2 values per point, found a vector of 3")]);
}
