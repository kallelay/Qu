//! `evaluate`, `signal_summary` and `denoise` (v0.4.15), through the
//! language.
//!
//! Expected values are worked by hand, or are what the building blocks the
//! wrapper is documented to run give for the same input.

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
        Some(Value::Signal(v, _, _)) => v.to_vec(),
        Some(Value::Num(x)) => vec![*x],
        Some(Value::Mat(m)) => m.as_slice().to_vec(),
        other => panic!("`{n}` is {other:?}"),
    }
}

fn num(it: &Interp, n: &str) -> f64 {
    nums(it, n)[0]
}

fn text(it: &Interp, n: &str) -> String {
    match it.get(n) {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("`{n}` is {other:?}"),
    }
}

/// The field names of a record, in order.
fn fields(it: &Interp, n: &str) -> Vec<String> {
    match it.get(n) {
        Some(Value::Record(f)) => f.iter().map(|(k, _)| k.clone()).collect(),
        other => panic!("`{n}` is not a record: {other:?}"),
    }
}

fn close(got: &[f64], want: &[f64], tol: f64) {
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= tol, "{got:?} vs {want:?}");
    }
}

// ---------------------------------------------------------------- evaluate

#[test]
fn evaluate_classification_record() {
    // Each class: two of its three rows predicted correctly, and two of the
    // three predictions of it correct.
    let it = run(
        "r = evaluate([0,0,1,1,1,0], [0,1,1,1,0,0])\n\
         k = r.kind\nn = r.n\nacc = r.accuracy\nbal = r.balanced_accuracy\n\
         p = r.precision\nrec = r.recall\nf = r.f1\nc = r.confusion\ncls = r.classes\n\
         sup = r.report.support\n",
    );
    assert_eq!(text(&it, "k"), "classification");
    assert_eq!(num(&it, "n"), 6.0);
    for name in ["acc", "bal", "p", "rec", "f"] {
        assert!((num(&it, name) - 2.0 / 3.0).abs() < 1e-12, "{name}: {}", num(&it, name));
    }
    // Column-major [[2,1],[1,2]].
    assert_eq!(nums(&it, "c"), vec![2.0, 1.0, 1.0, 2.0]);
    assert_eq!(nums(&it, "cls"), vec![0.0, 1.0]);
    assert_eq!(nums(&it, "sup"), vec![3.0, 3.0]);
    assert_eq!(
        fields(&it, "r"),
        ["kind", "n", "accuracy", "balanced_accuracy", "precision", "recall", "f1", "classes", "confusion", "report"]
    );
    assert!(it.out.contains("inferred kind=\"classification\""), "{}", it.out);
}

#[test]
fn evaluate_regression_record() {
    // predicted - actual = [-0.5, 0, 0.5, 0.25]
    let it = run(
        "r = evaluate([1.5, 2, 3.5, 5], [1, 2, 4, 5.25])\n\
         k = r.kind\nr2 = r.r2\nmse = r.mse\nrmse = r.rmse\nmae = r.mae\nmx = r.max_error\nme = r.mean_error\n",
    );
    assert_eq!(text(&it, "k"), "regression");
    let mse = (0.25 + 0.25 + 0.0625) / 4.0;
    assert!((num(&it, "mse") - mse).abs() < 1e-12);
    assert!((num(&it, "rmse") - f64::sqrt(mse)).abs() < 1e-12);
    assert!((num(&it, "mae") - 1.25 / 4.0).abs() < 1e-12);
    assert_eq!(num(&it, "mx"), 0.5);
    assert!((num(&it, "me") - 0.25 / 4.0).abs() < 1e-12);
    // mean 3, total sum of squares 2.25 + 1 + 0.25 + 4 = 7.5
    assert!((num(&it, "r2") - (1.0 - 4.0 * mse / 7.5)).abs() < 1e-12);
    assert_eq!(
        fields(&it, "r"),
        ["kind", "n", "r2", "mse", "rmse", "mae", "max_error", "mean_error"]
    );
    assert!(it.out.contains("inferred kind=\"regression\""), "{}", it.out);
}

#[test]
fn evaluate_kind_overrides_the_rule_silently() {
    let it = run(
        "a = evaluate([0,1,0,1], [0,0,0,1], kind=\"regression\")\n\
         mse = a.mse\n\
         b = evaluate([10,20,10,20], [10,20,20,20], kind=\"classification\")\n\
         acc = b.accuracy\n\
         s = evaluate((\"cat\",\"dog\",\"dog\"), (\"cat\",\"dog\",\"cat\"))\n\
         sk = s.kind\nsa = s.accuracy\n",
    );
    assert_eq!(num(&it, "mse"), 0.25);
    assert_eq!(num(&it, "acc"), 0.75);
    assert_eq!(text(&it, "sk"), "classification");
    assert!((num(&it, "sa") - 2.0 / 3.0).abs() < 1e-12);
    assert!(!it.out.contains("inferred"), "nothing was inferred: {}", it.out);
    // Labels that are not consecutive from 0 or 1 are not taken for classes.
    let it = run("r = evaluate([10,20,10,20], [10,20,20,20])\nk = r.kind");
    assert_eq!(text(&it, "k"), "regression");
    // A constant target has no R2.
    let it = run("r = evaluate([2.5,2.5], [2,3])\nv = r.r2\nm = r.mae");
    assert!(num(&it, "v").is_nan());
    assert_eq!(num(&it, "m"), 0.5);
}

#[test]
fn evaluate_errors() {
    for (call, needle) in [
        ("evaluate([0,1,0,1], [0.1,0.9,0.4,0.6])", "kind=\"regression\""),
        ("evaluate([0,1], [0.1,0.9], kind=\"classification\")", "not a class label"),
        ("evaluate([1,2], [1,2], kind=\"ranking\")", "ranking"),
        ("evaluate([1,2,3], [1,2])", "3"),
        ("evaluate([1.5,nan], [1,2])", "NaN"),
        ("evaluate([], [])", "empty"),
        ("evaluate((\"a\",\"b\"), (\"a\",\"b\"), kind=\"regression\")", "number"),
        ("evaluate([1,2], [1,2], threshold=0.5)", "threshold"),
    ] {
        let m = err(&format!("r = {call}"));
        assert!(m.contains(needle), "{call}: {m}");
    }
}

// ---------------------------------------------------------------- signal_summary

#[test]
fn signal_summary_of_two_tones_on_an_offset() {
    let it = run(
        "fs = 1000\nt = (0:999)/fs\n\
         x = 3 + sin(2*pi*50*t) + 0.5*sin(2*pi*120*t)\n\
         s = signal_summary(x, fs)\n\
         n = s.n\nrate = s.fs\nd = s.duration\nm = s.mean\nsd = s.std\nr = s.rms\n\
         lo = s.min\nhi = s.max\np = s.peak_to_peak\nf = s.dominant_freqs\na = s.dominant_amplitudes\n\
         res = s.resolution\nnr = s.noise_rms\nsnr = s.snr_db\n\
         lo2 = min(x)\nhi2 = max(x)\nsd2 = std(x)\n\
         one = signal_summary(signal(x, fs), n_peaks=1).dominant_freqs\n",
    );
    assert_eq!(num(&it, "n"), 1000.0);
    assert_eq!(num(&it, "rate"), 1000.0);
    assert_eq!(num(&it, "d"), 1.0);
    assert!((num(&it, "m") - 3.0).abs() < 1e-12);
    // Mean square 9 + 1/2 + 1/8; sample variance (1/2 + 1/8) * n/(n-1).
    assert!((num(&it, "r") - 9.625f64.sqrt()).abs() < 1e-12);
    assert!((num(&it, "sd") - (0.625f64 * 1000.0 / 999.0).sqrt()).abs() < 1e-12);
    assert!((num(&it, "sd") - num(&it, "sd2")).abs() < 1e-12);
    assert_eq!(num(&it, "lo"), num(&it, "lo2"));
    assert_eq!(num(&it, "hi"), num(&it, "hi2"));
    assert!((num(&it, "p") - (num(&it, "hi") - num(&it, "lo"))).abs() < 1e-12);
    assert_eq!(nums(&it, "f"), vec![50.0, 120.0]);
    close(&nums(&it, "a"), &[1.0, 0.5], 1e-9);
    assert_eq!(num(&it, "res"), 1.0);
    assert!(num(&it, "nr") < 1e-9, "{}", num(&it, "nr"));
    assert!(num(&it, "snr") > 150.0, "{}", num(&it, "snr"));
    assert_eq!(nums(&it, "one"), vec![50.0]);
}

#[test]
fn signal_summary_estimates_white_noise_under_a_tone() {
    // Tone power 1/2, noise variance 0.01: SNR = 10 log10(50) = 16.99 dB.
    // The tone sits between two bins to show leakage does not bias the median.
    for tone in ["125", "125.06"] {
        let it = run(&format!(
            "fs = 1000\nt = (0:8191)/fs\n\
             x = sin(2*pi*{tone}*t) + 0.1*randn(8192, seed=11)\n\
             s = signal_summary(x, fs)\n\
             nr = s.noise_rms\nsnr = s.snr_db\nf = s.dominant_freqs\n"
        ));
        assert!((num(&it, "nr") - 0.1).abs() < 0.006, "{}", num(&it, "nr"));
        assert!((num(&it, "snr") - 10.0 * 50f64.log10()).abs() < 0.8, "{}", num(&it, "snr"));
        let f = nums(&it, "f");
        assert_eq!(f.len(), 1, "{f:?}");
        assert!((f[0] - 125.0).abs() <= 1000.0 / 8192.0, "{f:?}");
    }
    // Noise alone has no dominant frequency and next to no signal.
    let it = run("s = signal_summary(randn(4096, seed=3), 1000)\nf = s.dominant_freqs\nsnr = s.snr_db");
    assert!(nums(&it, "f").is_empty());
    assert!(num(&it, "snr") < -5.0, "{}", num(&it, "snr"));
}

#[test]
fn signal_summary_of_a_constant_and_errors() {
    let it = run(
        "s = signal_summary(2*ones(16), 8)\nf = s.dominant_freqs\nsd = s.std\nsnr = s.snr_db\nnr = s.noise_rms",
    );
    assert!(nums(&it, "f").is_empty());
    assert_eq!(num(&it, "sd"), 0.0);
    assert_eq!(num(&it, "nr"), 0.0);
    assert!(num(&it, "snr").is_nan());
    for (call, needle) in [
        ("signal_summary(ones(16))", "sample rate"),
        ("signal_summary(signal(ones(16), 8), 9)", "disagree"),
        ("signal_summary(ones(7), 8)", "at least 8"),
        ("signal_summary([1,2,3,4,5,6,7,nan], 8)", "NaN"),
        ("signal_summary(ones(16), 0)", "positive"),
        ("signal_summary(ones(4,4), 8)", "4x4"),
        ("signal_summary(ones(16), 8, n_peaks=-1)", "n_peaks"),
        ("signal_summary(ones(16), 8, min_rel=2)", "min_rel"),
        ("signal_summary(ones(16), 8, trend=true)", "trend"),
    ] {
        let m = err(&format!("s = {call}"));
        assert!(m.contains(needle), "{call}: {m}");
    }
}

// ---------------------------------------------------------------- denoise

const NOISY: &str = "fs = 1000\nt = (0:999)/fs\n\
    clean = sin(2*pi*5*t)\n\
    x = clean + 0.2*randn(1000, seed=5)\n";

#[test]
fn denoise_runs_exactly_the_documented_building_block() {
    for (wrapper, block) in [
        ("denoise(x)", "savgol(x, 11, 3)"),
        ("denoise(x, method=\"savgol\", window=21, order=2)", "savgol(x, 21, 2)"),
        ("denoise(x, method=\"median\")", "medfilt(x, 5)"),
        ("denoise(x, method=\"median\", window=9)", "medfilt(x, 9)"),
        ("denoise(x, method=\"moving_average\")", "rolling_mean(x, 5)"),
        ("denoise(x, method=\"moving_average\", window=15)", "rolling_mean(x, 15)"),
        ("denoise(x, method=\"lowpass\", cutoff=20, fs=fs)", "filtfilt(butter(4, \"low\", 20, fs), x)"),
        ("denoise(x, method=\"lowpass\", cutoff=20, fs=fs, order=2)", "filtfilt(butter(2, \"low\", 20, fs), x)"),
        ("denoise(signal(x, fs), method=\"lowpass\", cutoff=20)", "filtfilt(butter(4, \"low\", 20, fs), x)"),
    ] {
        let it = run(&format!("{NOISY}a = {wrapper}\nb = {block}"));
        assert_eq!(nums(&it, "a"), nums(&it, "b"), "{wrapper} vs {block}");
    }
}

#[test]
fn denoise_reduces_the_error_and_keeps_a_signal() {
    for call in [
        "denoise(x)",
        "denoise(x, method=\"median\", window=11)",
        "denoise(x, method=\"moving_average\", window=11)",
        "denoise(x, method=\"lowpass\", cutoff=20, fs=fs)",
    ] {
        let it = run(&format!(
            "{NOISY}y = {call}\nbefore = sqrt(mean((x - clean).^2))\nafter = sqrt(mean((y - clean).^2))"
        ));
        assert!(num(&it, "after") < 0.6 * num(&it, "before"), "{call}: {}", num(&it, "after"));
    }
    let it = run("y = denoise(signal([1,5,2,8,3,9,4,7,2,6,1,5], 100))");
    match it.get("y") {
        Some(Value::Signal(v, fs, _)) => assert_eq!((v.len(), *fs), (12, 100.0)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn denoise_errors() {
    for (call, needle) in [
        ("denoise(x, method=\"wavelet\")", "savgol, median, moving_average or lowpass"),
        ("denoise(x, cutoff=20)", "cutoff= applies only to method=\"lowpass\""),
        ("denoise(x, method=\"median\", fs=1000)", "fs= applies only"),
        ("denoise(x, method=\"median\", order=2)", "order="),
        ("denoise(x, method=\"lowpass\", cutoff=20, fs=1000, window=5)", "window="),
        ("denoise(x, method=\"lowpass\", fs=1000)", "cutoff="),
        ("denoise(x, method=\"lowpass\", cutoff=20)", "sample rate"),
        ("denoise(x, method=\"lowpass\", cutoff=600, fs=1000)", "Nyquist"),
        ("denoise(x, method=\"median\", window=4)", "odd"),
        ("denoise(x, strength=2)", "strength"),
        ("denoise(x, \"median\")", "denoise"),
        ("denoise(ones(4,4))", "4x4"),
    ] {
        let m = err(&format!("{NOISY}y = {call}"));
        assert!(m.contains(needle), "{call}: {m}");
    }
}
