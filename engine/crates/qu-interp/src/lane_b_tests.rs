//! v0.4.21 regression tests: Qu answering plausibly and wrongly (resampling,
//! shadowed builtins, `{3}` in strings, float printing, argument shapes).
//! Each test names the old behaviour it would have caught.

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

fn vecv(it: &Interp, name: &str) -> Vec<f64> {
    match it.get(name) {
        Some(Value::Spectrum(xs, ..)) => xs.iter().map(|c| c.re).collect(),
        Some(Value::Vec(v)) => v.to_vec(),
        Some(Value::Signal(xs, _, _)) => xs.to_vec(),
        other => panic!("{name} is {other:?}"),
    }
}

fn num(it: &Interp, name: &str) -> f64 {
    match it.get(name) {
        Some(Value::Num(n)) => *n,
        other => panic!("{name} is {other:?}"),
    }
}

fn put(it: &mut Interp, name: &str, v: Value) {
    it.env.insert(name.to_string(), v);
}

fn tone(f: f64, fs: f64, n: usize) -> Vec<f64> {
    (0..n).map(|i| (2.0 * std::f64::consts::PI * f * i as f64 / fs).sin()).collect()
}

fn peak(v: &[f64]) -> f64 {
    v.iter().fold(0.0f64, |m, x| m.max(x.abs()))
}

/// Resample `x` (a 1 kHz unit tone at `fs_in`) through `call` and compare it
/// with the analytic tone at `fs_out`. Returns (peak of the middle, max error
/// of the middle against the analytic tone). A gain error and a time shift
/// both show up in the second number.
fn check_tone(call: &str, fs_in: f64, fs_out: f64, n_in: usize) -> (f64, f64) {
    let x = tone(1000.0, fs_in, n_in);
    let mut it = Interp::new();
    put(&mut it, "x", Value::Vec(Arc::new(x)));
    it.run(&format!("y = {call}")).unwrap_or_else(|e| panic!("{call}: {e}"));
    let y = vecv(&it, "y");
    let want = tone(1000.0, fs_out, y.len());
    let (lo, hi) = (y.len() / 5, y.len() * 4 / 5);
    let err = (lo..hi).map(|k| (y[k] - want[k]).abs()).fold(0.0f64, f64::max);
    (peak(&y[lo..hi]), err)
}

// ---- 1. resampling ----

#[test]
fn resample_int_48000_to_44100_keeps_unit_gain_and_no_delay() {
    // Old: peak 4.52 (order-60 filter, imaging passed with gain).
    let (pk, err) = check_tone("resample_int(x, 147, 160)", 48000.0, 44100.0, 9600);
    assert!((pk - 1.0).abs() < 0.01, "peak {pk}");
    assert!(err < 0.01, "error vs the analytic tone {err}");
}

#[test]
fn resample_int_44100_to_48000_keeps_unit_gain_and_no_delay() {
    let (pk, err) = check_tone("resample_int(x, 160, 147)", 44100.0, 48000.0, 8820);
    assert!((pk - 1.0).abs() < 0.01, "peak {pk}");
    assert!(err < 0.01, "error vs the analytic tone {err}");
}

#[test]
fn upsample_by_two_and_downsample_by_three_keep_unit_gain_and_no_delay() {
    // Old: both were delayed by order/2 samples (30 and 15 outputs).
    let (pk, err) = check_tone("upsample(x, 2)", 48000.0, 96000.0, 2400);
    assert!((pk - 1.0).abs() < 0.01, "upsample peak {pk}");
    assert!(err < 0.01, "upsample error {err}");
    let (pk, err) = check_tone("downsample(x, 3)", 48000.0, 16000.0, 9600);
    assert!((pk - 1.0).abs() < 0.01, "downsample peak {pk}");
    assert!(err < 0.01, "downsample error {err}");
}

#[test]
fn resampled_output_is_not_shifted_in_time() {
    // Peak of the cross-correlation with the analytic tone sits at lag 0.
    let x = tone(1000.0, 48000.0, 9600);
    let mut it = Interp::new();
    put(&mut it, "x", Value::Vec(Arc::new(x)));
    it.run("y = resample_int(x, 147, 160)").unwrap();
    let y = vecv(&it, "y");
    let want = tone(1000.0, 44100.0, y.len());
    let (lo, hi) = (y.len() / 5, y.len() * 4 / 5);
    let corr = |lag: i64| -> f64 {
        (lo..hi).map(|k| y[(k as i64 + lag) as usize] * want[k]).sum()
    };
    let best = (-40i64..=40).max_by(|a, b| corr(*a).total_cmp(&corr(*b))).unwrap();
    assert_eq!(best, 0, "output is shifted by {best} samples");
}

#[test]
fn resample_int_matches_a_direct_windowed_sinc_reference() {
    // Reference built the slow, obvious way inside the test: zero-stuff the
    // whole signal, convolve with an independently computed Kaiser-windowed
    // sinc (half-length 10*max(up,down), unity DC gain, times up), pick every
    // `down`th sample with the filter centred on it.
    let (up, down) = (3usize, 2usize);
    let n = 200;
    let x: Vec<f64> = (0..n).map(|i| ((i * 37 % 101) as f64 / 50.0 - 1.0) + (i as f64 * 0.1).sin()).collect();
    let half = 10 * up.max(down);
    let len = 2 * half + 1;
    let w = kaiser_window(len, 5.0);
    let fc = 1.0 / up.max(down) as f64;
    let mut h: Vec<f64> = (0..len)
        .map(|k| {
            let t = fc * (k as f64 - half as f64);
            let s = if t == 0.0 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
            fc * s * w[k]
        })
        .collect();
    let sum: f64 = h.iter().sum();
    h.iter_mut().for_each(|v| *v *= up as f64 / sum);
    let mut stuffed = vec![0.0; n * up];
    for (i, v) in x.iter().enumerate() {
        stuffed[i * up] = *v;
    }
    let n_out = (n * up).div_ceil(down);
    let reference: Vec<f64> = (0..n_out)
        .map(|k| {
            let centre = (k * down) as i64;
            (0..len as i64)
                .map(|j| {
                    let idx = centre + half as i64 - j;
                    if idx >= 0 && (idx as usize) < stuffed.len() { stuffed[idx as usize] * h[j as usize] } else { 0.0 }
                })
                .sum()
        })
        .collect();
    let mut it = Interp::new();
    put(&mut it, "x", Value::Vec(Arc::new(x)));
    it.run("y = resample_int(x, 3, 2)").unwrap();
    let y = vecv(&it, "y");
    assert_eq!(y.len(), n_out);
    let worst = y.iter().zip(&reference).map(|(a, b)| (a - b).abs()).fold(0.0f64, f64::max);
    assert!(worst < 1e-10, "differs from the direct reference by {worst}");
}

#[test]
fn resample_int_on_a_long_input_is_linear_in_memory_and_time() {
    // 2 M samples at 147/160. The old code zero-stuffed to 294 M samples and
    // filtered that twice over (several GB, and minutes); at the audit's
    // 28.8 M samples it asked for 33.8 GB and aborted the process.
    let n = 2_000_000;
    let mut it = Interp::new();
    put(&mut it, "x", Value::Vec(Arc::new(tone(1000.0, 48000.0, n))));
    let t0 = std::time::Instant::now();
    it.run("y = resample_int(x, 147, 160)\nm = len(y)").unwrap();
    let secs = t0.elapsed().as_secs_f64();
    assert_eq!(num(&it, "m") as usize, (n * 147).div_ceil(160));
    assert!(secs < 20.0, "took {secs} s");
    let y = vecv(&it, "y");
    assert!((peak(&y[1000..y.len() - 1000]) - 1.0).abs() < 0.01);
}

#[test]
fn resample_to_is_fast_zero_delay_and_unit_gain_when_going_down() {
    // Old: 24 s for 10 s of audio (a linear search per output sample) and a
    // 29-sample delay.
    let n = 480_000;
    let mut it = Interp::new();
    put(&mut it, "x", Value::Signal(Arc::new(tone(1000.0, 48000.0, n)), 48000.0, SigMeta::none()));
    let t0 = std::time::Instant::now();
    it.run("y = resample_to(x, 44100)").unwrap();
    let secs = t0.elapsed().as_secs_f64();
    assert!(secs < 10.0, "took {secs} s");
    let y = vecv(&it, "y");
    let want = tone(1000.0, 44100.0, y.len());
    let (lo, hi) = (y.len() / 5, y.len() * 4 / 5);
    let err = (lo..hi).map(|k| (y[k] - want[k]).abs()).fold(0.0f64, f64::max);
    assert!(err < 0.02, "error vs the analytic tone {err}");
}

#[test]
fn resample_options_order_window_and_own_fir_work_and_are_checked() {
    let it = run_ok(
        "x = sin(2*pi*0.05*(0 to 399))\n\
         a = resample_int(x, 3, 2, order=600)\n\
         b = resample_int(x, 3, 2, window=\"hamming\")\n\
         h = ones(5) / 5\n\
         c = upsample(x, 2, fir=[0.25, 0.5, 1, 0.5, 0.25] / 2)\n\
         n = len(c)",
    );
    assert_eq!(vecv(&it, "a").len(), 600);
    assert_eq!(vecv(&it, "b").len(), 600);
    assert_eq!(num(&it, "n") as usize, 800);
    assert!(err_of("y = resample_int([1,2,3,4], 3, 2, fir=[1, 1])").contains("odd number of taps"));
    assert!(err_of("y = resample_int([1,2,3,4], 3, 2, order=10, fir=[1])").contains("not both"));
    assert!(err_of("y = resample_int([1,2,3,4], 3, 2, window=\"nope\")").contains("unknown window"));
    assert!(err_of("y = resample_int([1,2,3,4], 3, 2, order=61)").contains("even"));
}

// ---- 2. a user function replacing a builtin ----

#[test]
fn defining_a_function_named_like_a_builtin_warns_once_and_still_wins() {
    let it = run_ok("function rms(x) return 42 end function\na = rms([1,2,3])\nb = rms([4])");
    assert_eq!(num(&it, "a"), 42.0, "the user function still wins");
    let warnings = it.out.matches("replaces the builtin `rms`").count();
    assert_eq!(warnings, 1, "output was: {}", it.out);
    assert!(it.out.contains("no longer reachable by this name in this script"));
}

#[test]
fn ignore_warning_silences_a_deliberate_override_and_other_names_are_quiet() {
    let it = run_ok("ignore warning rms\nfunction rms(x) return 42 end function\nfunction my_own_thing(x) return 1 end function");
    assert!(!it.out.contains("replaces the builtin"), "output was: {}", it.out);
    let it = run_ok("function my_own_thing(x) return 1 end function\nfunction another_one(x) return 2 end function");
    assert!(!it.out.contains("replaces the builtin"), "output was: {}", it.out);
}

// ---- 3. {3} in a string literal ----

#[test]
fn a_regex_repeat_count_in_a_plain_string_is_kept() {
    // Old: "^\\d{3}$" became ^\d3$ and matched nothing.
    let it = run_ok(
        r#"a = regex_match("123", "^\\d{3}$")
b = regex_match("12", "^\\d{3}$")
c = regex_match("12345", "^\\d{2,}$")
d = regex_match("1234", "^\\d{2,5}$")
e = regex_match("123456", "^\\d{2,5}$")"#,
    );
    assert!(matches!(it.get("a"), Some(Value::Bool(true))));
    assert!(matches!(it.get("b"), Some(Value::Bool(false))));
    assert!(matches!(it.get("c"), Some(Value::Bool(true))));
    assert!(matches!(it.get("d"), Some(Value::Bool(true))));
    assert!(matches!(it.get("e"), Some(Value::Bool(false))));
}

#[test]
fn real_interpolations_and_the_brace_escape_are_unchanged() {
    let it = run_ok(
        r#"x = 5
a = "{x}"
b = "{3 + 1}"
c = "{{3}}"
d = "v={x:.1f}""#,
    );
    let s = |n: &str| match it.get(n) {
        Some(Value::Str(s)) => s.to_string(),
        o => panic!("{o:?}"),
    };
    assert_eq!(s("a"), "5");
    assert_eq!(s("b"), "4");
    assert_eq!(s("c"), "{3}");
    assert_eq!(s("d"), "v=5.0");
}

// ---- 4. float printing ----

#[test]
fn large_and_tiny_floats_print_in_exponent_form_like_python() {
    // Old: print(1e25) -> 10000000000000000905969664
    let it = run_ok(
        "print(1e25)\nprint(-1e25)\nprint(1.5e-7)\nprint(1e16)\nprint(1.2345678901234567e30)\n\
         print(1000000)\nprint(9999999999999998)\nprint(0.5)\nprint(\"{1e25}\")\nprint(str(1e25))",
    );
    let lines: Vec<&str> = it.out.lines().collect();
    assert_eq!(
        lines,
        vec!["1e+25", "-1e+25", "1.5e-07", "1e+16", "1.2345678901234567e+30", "1000000", "9999999999999998", "0.5", "1e+25", "1e+25"]
    );
}

#[test]
fn explicit_format_specs_are_not_touched_by_the_new_number_form() {
    let it = run_ok("x = 1e25\ny = 2.5\nprint(\"{y:.2f}|{y:.1e}|{y:.3g}\")");
    assert_eq!(it.out.trim(), "2.50|2.5e+00|2.5");
}

// ---- 5. randi argument shape ----

#[test]
fn randi_with_a_reversed_range_is_an_error_naming_the_right_spelling() {
    // Old: randi(10, 5) silently returned 10.
    let m = err_of("x = randi(10, 5)");
    assert!(m.contains("randi(1, 10, 5)"), "{m}");
    let m = err_of("x = randi(6)");
    assert!(m.contains("randi(1, 6)"), "{m}");
    let it = run_ok("x = randi(1, 10, 5)\nn = len(x)\ny = randi(3, 3)");
    assert_eq!(num(&it, "n"), 5.0);
    assert_eq!(num(&it, "y"), 3.0);
}

// ---- 6. N-d constructors ----

#[test]
fn constructors_refuse_a_third_dimension() {
    // Old: zeros(2,3,4) returned a 2x3 matrix.
    for f in ["zeros", "ones", "rand", "randn"] {
        let m = err_of(&format!("x = {f}(2, 3, 4)"));
        assert!(m.contains("N-d arrays are not supported"), "{f}: {m}");
        let m = err_of(&format!("x = {f}([2, 3, 4])"));
        assert!(m.contains("N-d arrays are not supported"), "{f}: {m}");
    }
    let it = run_ok("a = zeros(2, 3)\nb = ones(4)\nc = zeros([2, 3])\nr = rand(2, 2)");
    assert!(matches!(it.get("a"), Some(Value::Mat(_))));
    assert!(matches!(it.get("b"), Some(Value::Vec(_))));
    assert!(matches!(it.get("c"), Some(Value::Mat(_))));
}

// ---- 7. matrix input to vector transforms ----

#[test]
fn fft_dct_conv_refuse_a_matrix_instead_of_flattening_it() {
    // Old: fft([1,2;3,4]) returned the transform of the flattened 4-vector.
    for call in ["fft(A)", "ifft(A)", "rfft(A)", "dct(A)", "idct(A)", "conv(A, [1, 1])", "conv([1, 1], A)"] {
        let m = err_of(&format!("A = [1,2;3,4]\ny = {call}"));
        assert!(m.contains("takes one signal, and this is a 2x2 matrix"), "{call}: {m}");
    }
    // A column or row stored as a matrix is still a vector.
    let it = run_ok("c = zeros(4, 1)\ny = fft(c)\nz = fft([1,2,3,4])");
    assert!(it.get("y").is_some());
}

// ---- 8. extra positional arguments to graph builtins ----

#[test]
fn add_edge_with_a_positional_weight_is_an_error() {
    // Old: add_edge(g, "a", "b", 5) made an edge of weight 1.
    let m = err_of("g = graph()\nadd_edge(g, \"a\", \"b\", 5)");
    assert!(m.contains("weight=5"), "{m}");
    let m = err_of("g = graph()\nadd_node(g, \"a\", \"b\")");
    assert!(m.contains("takes 2 positional arguments"), "{m}");
    let it = run_ok("g = graph()\nadd_edge(g, \"a\", \"b\", weight=5)\nok = has_edge(g, \"a\", \"b\")");
    assert!(matches!(it.get("ok"), Some(Value::Bool(true))));
}

// ---- 9. thousands separators in format specs ----

#[test]
fn comma_and_underscore_group_digits_in_format_specs() {
    // Old: "{x:,.2f}" -> 1234567.89
    let it = run_ok(
        "x = 1234567.891\nn = 1234567\nm = -9876543.5\n\
         print(\"{x:,.2f}\")\nprint(\"{n:,d}\")\nprint(\"{n:_d}\")\nprint(\"{m:,.1f}\")\nprint(\"{n:,.0f}\")\nprint(\"{123:,d}\")",
    );
    let lines: Vec<&str> = it.out.lines().collect();
    assert_eq!(lines, vec!["1,234,567.89", "1,234,567", "1_234_567", "-9,876,543.5", "1,234,567", "123"]);
}

// ---- 10. minimize(grad=) and welch(window=) ----

#[test]
fn minimize_accepts_the_gradient_as_a_function_value_or_a_name() {
    // Old: grad=g failed with "no user function named `<function g>`".
    let prog = |grad: &str| {
        format!(
            "function f(p) return sum((p - [1, 2]).^2) end function\n\
             function g(p) return 2 * (p - [1, 2]) end function\n\
             r = minimize(f, [5, 5], grad={grad})\nq = r.params"
        )
    };
    for g in ["g", "\"g\""] {
        let it = run_ok(&prog(g));
        let q = vecv(&it, "q");
        assert!((q[0] - 1.0).abs() < 1e-4 && (q[1] - 2.0).abs() < 1e-4, "grad={g}: {q:?}");
    }
}

#[test]
fn welch_and_periodogram_accept_a_window_vector() {
    // Old: "unknown window `[0, 0.0024, ...]`".
    let it = run_ok(
        "x = sin(2*pi*10*(0 to 999)/100)\n\
         a = welch(x, 100, window=hann(64), nperseg=64)\n\
         b = welch(x, 100, window=\"hann\", nperseg=64)\n\
         p = periodogram(x, 100, window=hann(1000))",
    );
    let (a, b) = (vecv(&it, "a"), vecv(&it, "b"));
    assert_eq!(a.len(), b.len());
    // A symmetric hann(64) differs a little from the periodic one welch builds
    // by name, but the peak lands in the same bin.
    let argmax = |v: &[f64]| v.iter().enumerate().max_by(|x, y| x.1.total_cmp(y.1)).unwrap().0;
    assert_eq!(argmax(&a), argmax(&b));
    let m = err_of("x = randn(500)\na = welch(x, 100, window=hann(32), nperseg=64)");
    assert!(m.contains("window= has 32 samples"), "{m}");
}
