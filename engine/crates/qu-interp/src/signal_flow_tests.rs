//! v0.4.26 regression tests: operations on a signal dropped its time origin,
//! unit and calibration, and two signals with different start times added
//! silently.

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

fn sig<'a>(it: &'a Interp, name: &str) -> (&'a [f64], f64, &'a SigMeta) {
    match it.get(name) {
        Some(Value::Signal(xs, fs, m)) => (xs.as_slice(), *fs, m),
        other => panic!("{name} is {other:?}"),
    }
}

/// A dated, calibrated pressure signal: 24 samples at 100 Hz from t = 5 s.
const B: &str = "b = signal([1.5,-2,3,4,-5,6,7,8,-9,10,11,12,13,14,15,16,1,2,3,4,5,6,7,8], 100)\n\
                 b = apply_calibration(set_start_time(b, 5), 2, unit = \"Pa\")\n";

/// Run `r = expr` on `B` and report (t0, unit, calibrated).
fn probe(expr: &str) -> (f64, Option<String>, bool) {
    let it = run_ok(&format!("{B}r = {expr}\n"));
    let (_, _, m) = sig(&it, "r");
    (m.t0, m.unit.clone(), m.cal.is_some())
}

#[track_caller]
fn expect(expr: &str, t0: f64, unit: Option<&str>, cal: bool) {
    let got = probe(expr);
    assert!((got.0 - t0).abs() < 1e-9, "{expr}: t0 = {}, want {t0}", got.0);
    assert_eq!(got.1.as_deref(), unit, "{expr}: unit");
    assert_eq!(got.2, cal, "{expr}: calibrated");
}

#[test]
fn a_gain_or_offset_written_as_an_operator_keeps_everything() {
    for expr in ["b * 2", "2 * b", "b / 2", "b + 1", "b - 1", "1 - b", "-b", "invert(b)", "b ^ 1"] {
        expect(expr, 5.0, Some("Pa"), true);
    }
    // and composes into the calibration like apply_gain/apply_offset
    let it = run_ok(&format!("{B}r = 1 - b * 3\n"));
    let c = sig(&it, "r").2.cal.clone().unwrap();
    assert_eq!((c.slope, c.offset), (-6.0, 1.0));
}

#[test]
fn compound_assignment_on_a_signal_works_and_keeps_the_axis() {
    // was: "expected a number, found signal"
    let it = run_ok(&format!("{B}b *= 2\nb += 1\n"));
    let (xs, _, m) = sig(&it, "b");
    assert_eq!(xs[0], 7.0);
    assert_eq!(m.t0, 5.0);
    assert_eq!(m.unit.as_deref(), Some("Pa"));
}

#[test]
fn the_unit_goes_when_the_quantity_changes() {
    for expr in ["2 / b", "b ^ 2", "b * b", "b / b", "sqrt(b)", "sign(b)", "b / 0"] {
        expect(expr, 5.0, None, false);
    }
}

#[test]
fn array_mixing_and_unit_preserving_functions_keep_the_unit_not_the_calibration() {
    for expr in [
        "b + ones(24)",
        "b * hann(24)",
        "abs(b)",
        "round(b)",
        "round(b, 1)",
        "floor(b)",
        "ceil(b)",
        "fix(b)",
        "b mod 3",
    ] {
        expect(expr, 5.0, Some("Pa"), false);
    }
    expect("real(b)", 5.0, Some("Pa"), true);
    expect("b + b", 5.0, Some("Pa"), true);
    expect("b - b", 5.0, Some("Pa"), true);
    expect("zeros_like(b)", 5.0, None, false);
    expect("b + zeros_like(b)", 5.0, Some("Pa"), false);
}

#[test]
fn slicing_dates_the_result_at_its_first_sample() {
    expect("b[3:8]", 5.03, Some("Pa"), true);
    expect("b[[3,4,5]]", 5.03, Some("Pa"), true);
    expect("b[0.05 s : 0.1 s]", 5.05, Some("Pa"), true);
    expect("cut(b, 0.05, 0.1)", 5.05, Some("Pa"), true);
    expect("blocks(b, 8)[1]", 5.08, Some("Pa"), true);
}

#[test]
fn filtering_and_resampling_keep_origin_unit_and_calibration() {
    for expr in [
        "sosfilt(butter(2, \"low\", 10, 100), b)",
        "filtfilt(butter(2, \"low\", 10, 100), b)",
        "filter_ba([0.5, 0.5], [1], b)",
        "resample_to(b, 50)",
        "upsample(b, 2)",
        "downsample(b, 2)",
        "resample_int(b, 2, 3)",
        "signal(b)",
    ] {
        expect(expr, 5.0, Some("Pa"), true);
    }
    // was: Fs = 1
    let it = run_ok(&format!("{B}r = signal(b)\np = pwm(b, 5)\n"));
    assert_eq!(sig(&it, "r").1, 100.0);
    assert_eq!(sig(&it, "p").1, 100.0);
    assert_eq!(sig(&it, "p").2.t0, 5.0);
}

#[test]
fn block_process_keeps_the_axis_and_takes_the_unit_from_the_blocks() {
    let it = run_ok(&format!(
        "{B}function same(x)\n  return x\nend\nfunction squared(x)\n  return x * x\nend\n\
         r = block_process(b, same, 8)\ns = block_process(b, squared, 8)\n"
    ));
    let (kept, lost) = (sig(&it, "r").2, sig(&it, "s").2);
    assert_eq!((kept.t0, kept.unit.as_deref(), kept.cal.is_some()), (5.0, Some("Pa"), true));
    assert_eq!((lost.t0, lost.unit.as_deref(), lost.cal.is_some()), (5.0, None, false));
}

#[test]
fn markers_follow_the_samples_they_name() {
    let marked = format!("{B}b = add_marker(b, 5.04, \"hit\")\n");
    let it = run_ok(&format!(
        "{marked}inside = b[3:8]\noutside = b[10:20]\nmoved = set_start_time(b, 7)\nsame = b + b\n"
    ));
    assert_eq!(sig(&it, "inside").2.markers.len(), 1);
    assert!(sig(&it, "outside").2.markers.is_empty());
    assert!((sig(&it, "moved").2.markers[0].time - 7.04).abs() < 1e-9);
    assert_eq!(sig(&it, "same").2.markers.len(), 1);
}

#[test]
fn different_start_times_are_an_error() {
    let head = "a = signal([1,2,3], 100)\nb = set_start_time(a, 5)\n";
    for expr in ["a + b", "a - b", "a * b", "a / b", "a == b", "add(a, b)", "beamform([a, b], [0, 0.1], 0)"] {
        let msg = err_of(&format!("{head}r = {expr}\n"));
        assert!(msg.contains("different start times"), "{expr}: {msg}");
        assert!(msg.contains("set_start_time"), "{expr}: no fix offered: {msg}");
    }
    let msg = err_of(&format!("{head}a += b\n"));
    assert!(msg.contains("different start times"), "{msg}");
}

#[test]
fn start_times_equal_up_to_rounding_are_the_same() {
    // 0.1 + 0.2 != 0.3 in floating point; a hundredth of a sample is allowed.
    let it = run_ok(
        "x = signal([1,2,3], 100)\n\
         r = set_start_time(x, 0.1 + 0.2) + set_start_time(x, 0.3)\n\
         z = x + set_start_time(x, 0)\n\
         e = set_start_time(x, 1700000000.5) + set_start_time(x, 1700000000.5)\n",
    );
    assert_eq!(sig(&it, "r").0, &[2.0, 4.0, 6.0]);
    assert_eq!(sig(&it, "z").2.t0, 0.0);
    assert_eq!(sig(&it, "e").2.t0, 1700000000.5);
    // 2% of a sample is not rounding
    let msg = err_of("x = signal([1,2,3], 100)\nr = x + set_start_time(x, 0.0002)\n");
    assert!(msg.contains("different start times"), "{msg}");
}

#[test]
fn adding_different_units_is_an_error() {
    let msg = err_of(
        "x = signal([1,2,3], 100)\nr = signal_unit(x, \"V\") + signal_unit(x, \"mV\")\n",
    );
    assert!(msg.contains("different units"), "{msg}");
    assert!(msg.contains("convert_unit"), "{msg}");
}

#[test]
fn generators_take_their_documented_parameters_by_name() {
    // was: "frequency 10 is outside (0, Nyquist)" because fs silently was 1
    for (named, positional) in [
        ("sine(10, fs=100, n=5)", "sine(10, 100, 5)"),
        ("sine(freq=10, fs=100, n=5)", "sine(10, 100, 5)"),
        ("multisine(freqs=[5,10], amps=[1,1], fs=100, n=8)", "multisine([5,10], [1,1], 100, 8)"),
        ("chirp(f0=1, f1=10, fs=100, n=8)", "chirp(1, 10, 100, 8)"),
        ("sweep(1, 10, fs=100, n=8)", "sweep(1, 10, 100, 8)"),
        ("square(freq=10, fs=100, n=8)", "square(10, 100, 8)"),
        ("sawtooth(10, fs=100, n=8)", "sawtooth(10, 100, 8)"),
        ("triangle(10, fs=100, n=8)", "triangle(10, 100, 8)"),
        ("pwm([0.2,0.5,-0.1], carrier_freq=10, fs=100)", "pwm([0.2,0.5,-0.1], 10, 100)"),
    ] {
        let it = run_ok(&format!("a = {named}\nb = {positional}\n"));
        let (a, b) = (sig(&it, "a"), sig(&it, "b"));
        assert_eq!((a.0, a.1), (b.0, b.1), "{named}");
    }
    run_ok("x = impulse(n=4)\n");
}

#[test]
fn a_stepped_slice_reports_the_stepped_rate_and_origin() {
    // was: Fs = 100, so `.t` ran at half the true spacing
    let it = run_ok(&format!(
        "{B}b = add_marker(b, 5.1, \"hit\")
         r = b[1:2:20]
t = r.t
k = 1:2:20
l = b[k]
e = b[0:4:end]
"
    ));
    for name in ["r", "l"] {
        let (xs, fs, m) = sig(&it, name);
        assert_eq!((xs.len(), fs), (10, 50.0), "{name}");
        assert!((m.t0 - 5.01).abs() < 1e-9, "{name}: t0 = {}", m.t0);
        assert_eq!(m.unit.as_deref(), Some("Pa"), "{name}");
        assert_eq!(m.markers.len(), 1, "{name}");
    }
    assert_eq!(sig(&it, "e").1, 25.0);
    match it.get("t") {
        Some(Value::Vec(t)) => assert!((t[9] - 5.19).abs() < 1e-9, "{t:?}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_selection_that_is_not_uniformly_sampled_claims_no_rate() {
    // reversed, repeated, irregular index lists and gappy masks
    for expr in [
        "b[[0,1,5]]",
        "b[[5,4,3]]",
        "b[[3,3,3]]",
        "b[(10:-1:0)]",
        "b[abs(b.t - 5.1) > 0.045]",
    ] {
        let it = run_ok(&format!("{B}r = {expr}
"));
        assert!(matches!(it.get("r"), Some(Value::Vec(_))), "{expr}: {:?}", it.get("r"));
    }
    // a mask that picks a regular grid is a signal on that grid
    expect("b[b.t > 5.045]", 5.05, Some("Pa"), true);
}
