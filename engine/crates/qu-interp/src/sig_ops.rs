//! Signal builtins added in v0.4.15: `istft`, `fftshift`, `ifftshift`,
//! `envelope`, `phase_delay`, and the one-call `signal_summary` and
//! `denoise`, which only run the building blocks they document.
//!
//! The numerics live in `qu_core` (`transforms::istft`, `transforms::hilbert`,
//! `filter::phase_delay` and `filter::fir_phase_delay`); this file reads the
//! arguments and shapes the results. Arguments are read through `arg_get` and
//! `style_entry`, so a surplus argument or an unread keyword is rejected.

use super::{
    arg_get, check_cutoff_below_nyquist, e, filter_repr_from_value, numeric, repr_filtfilt, resolve_fs,
    same_rate_as, style_entry, to_cow, EvalError, FilterRepr, Value, R,
};
use qu_core::cmatrix::CMatrix;
use qu_core::matrix::Matrix;
use qu_core::Complex64;
use std::borrow::Cow;
use std::sync::Arc;

pub const NAMES: &[&str] = &[
    "denoise", "envelope", "fftshift", "ifftshift", "istft", "phase_delay", "signal_summary",
];

pub fn call(f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    match f {
        "istft" => istft(args, style),
        "fftshift" | "ifftshift" => fftshift(f, args, None),
        "envelope" => envelope(args),
        "phase_delay" => phase_delay(args),
        "signal_summary" => signal_summary(args, style),
        "denoise" => denoise(args, style),
        other => e(format!("sig_ops: unknown function `{other}`")),
    }
}

fn first<'a>(f: &str, sig: &str, args: &'a [Value]) -> R<&'a Value> {
    match arg_get(args, 0) {
        Some(v) => Ok(v),
        None => e(format!("{f}: missing the input of {sig}")),
    }
}

/// A whole number of at least `min`.
fn whole(f: &str, what: &str, v: &Value, min: usize) -> R<usize> {
    let x = v.as_num().map_err(|m| EvalError { msg: format!("{f}: {what}: {m}") })?;
    if !(x >= min as f64) || x.fract() != 0.0 || x > 1e9 {
        return e(format!("{f}: {what} must be a whole number of at least {min}, got {x}"));
    }
    Ok(x as usize)
}

/// `istft(S, [hop=nfft/2], [length=])`: the inverse of `stft(x, nfft, hop)`.
fn istft(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let single;
    let frames: &CMatrix = match first("istft", "istft(S, [hop])", args)? {
        Value::CMat(m) => m,
        // One frame that arrived as a plain complex vector, e.g. `S[:, 0]`.
        Value::CVec(v) => {
            single = CMatrix::from_col_major(v.len(), 1, v.to_vec());
            &single
        }
        other => {
            return e(format!(
                "istft: S must be the complex matrix `stft` returns, got {} -- a magnitude or power \
                 spectrogram has lost the phase and cannot be inverted",
                other.type_name()
            ))
        }
    };
    let nfft = frames.rows();
    let hop = match arg_get(args, 1) {
        Some(v) => whole("istft", "hop", v, 1)?,
        None => (nfft / 2).max(1),
    };
    let mut x = numeric::transforms::istft(frames, hop).map_err(|m| EvalError { msg: format!("istft: {m}") })?;
    if let Some((_, v)) = style_entry(style, "length") {
        let length = whole("istft", "length", v, 0)?;
        x.resize(length, 0.0);
    }
    Ok(Value::Vec(Arc::new(x)))
}

/// Circular shift of `data`, read as a column-major `rows x cols` block:
/// element `(r, c)` moves to `((r + down) % rows, (c + right) % cols)`.
fn roll<T: Copy>(data: &[T], rows: usize, cols: usize, down: usize, right: usize) -> Vec<T> {
    let mut out = data.to_vec();
    for c in 0..cols {
        for r in 0..rows {
            out[(r + down) % rows + ((c + right) % cols) * rows] = data[r + c * rows];
        }
    }
    out
}

/// `fftshift(x, [axis=])` / `ifftshift(x, [axis=])`.
///
/// `fftshift` moves element 0 of a length-`n` axis to position `n/2` (rounded
/// down); `ifftshift` moves it to position `n - n/2`, undoing that for odd and
/// even `n` alike. A matrix is shifted along both axes unless `axis=` picks
/// one (0: the row index, 1: the column index).
pub fn fftshift(f: &str, args: &[Value], axis: Option<usize>) -> R<Value> {
    let x = first(f, "fftshift(x, [axis=])", args)?;
    let amount = |n: usize| if f == "fftshift" { n / 2 } else { n - n / 2 };
    let vector_axis = || -> R<()> {
        match axis {
            Some(a) if a != 0 => e(format!(
                "{f}: axis={a} is out of range for a vector, which has only axis 0"
            )),
            _ => Ok(()),
        }
    };
    let matrix_shifts = |rows: usize, cols: usize| -> R<(usize, usize)> {
        match axis {
            None => Ok((amount(rows), amount(cols))),
            Some(0) => Ok((amount(rows), 0)),
            Some(1) => Ok((0, amount(cols))),
            Some(a) => e(format!("{f}: axis={a} is out of range for a matrix (0 or 1)")),
        }
    };
    let line = |xs: &[f64]| roll(xs, xs.len(), 1, amount(xs.len()), 0);
    let cline = |xs: &[Complex64]| roll(xs, xs.len(), 1, amount(xs.len()), 0);
    match x {
        Value::Mat(m) => {
            let (rows, cols) = m.shape();
            let (down, right) = matrix_shifts(rows, cols)?;
            if m.as_slice().is_empty() {
                return Ok(x.clone());
            }
            let data = roll(m.as_slice(), rows, cols, down, right);
            Ok(Value::Mat(Arc::new(Matrix::from_col_major(rows, cols, data))))
        }
        Value::CMat(m) => {
            let (rows, cols) = m.shape();
            let (down, right) = matrix_shifts(rows, cols)?;
            if m.as_slice().is_empty() {
                return Ok(x.clone());
            }
            let data = roll(m.as_slice(), rows, cols, down, right);
            Ok(Value::CMat(Arc::new(CMatrix::from_col_major(rows, cols, data))))
        }
        Value::CVec(v) => {
            vector_axis()?;
            let out = if v.is_empty() { Vec::new() } else { cline(v) };
            Ok(Value::CVec(Arc::new(out)))
        }
        // `fft` of a tagged signal: the shifted bins no longer start at DC, so
        // they come back as a plain complex vector.
        Value::Spectrum(v, ..) => {
            vector_axis()?;
            let out = if v.is_empty() { Vec::new() } else { cline(v) };
            Ok(Value::CVec(Arc::new(out)))
        }
        _ => {
            vector_axis()?;
            let xs = to_cow(x).map_err(|m| EvalError { msg: format!("{f}: {m}") })?;
            let out = if xs.is_empty() { Vec::new() } else { line(&xs) };
            Ok(Value::Vec(Arc::new(out)))
        }
    }
}

/// `envelope(x)`: `abs(hilbert(x))`. A `Signal` stays a `Signal`.
fn envelope(args: &[Value]) -> R<Value> {
    let x = first("envelope", "envelope(x)", args)?;
    if let Value::Mat(m) = x {
        if m.rows() > 1 && m.cols() > 1 {
            return e(format!(
                "envelope: x must be one signal, got a {}x{} matrix -- take one column at a time",
                m.rows(),
                m.cols()
            ));
        }
    }
    if matches!(x, Value::Complex(_) | Value::CVec(_) | Value::CMat(_)) {
        return e("envelope: x must be real; for a complex signal use abs(x)");
    }
    let xs = to_cow(x).map_err(|m| EvalError { msg: format!("envelope: {m}") })?;
    if xs.is_empty() {
        return e("envelope: x is empty");
    }
    if xs.iter().any(|v| !v.is_finite()) {
        return e("envelope: x contains NaN or Inf, which would spread over the whole result");
    }
    let analytic = numeric::transforms::hilbert(&xs).map_err(|ne| EvalError { msg: format!("envelope: {ne}") })?;
    Ok(same_rate_as(x, analytic.iter().map(|z| z.magnitude()).collect()))
}

/// `phase_delay(filt, [n=512])`, `group_delay`'s calling convention.
fn phase_delay(args: &[Value]) -> R<Value> {
    let repr = filter_repr_from_value(first("phase_delay", "phase_delay(filt, [n=512])", args)?)?;
    let n = match arg_get(args, 1) {
        Some(v) => whole("phase_delay", "n", v, 1)?,
        None => 512,
    };
    let delay = match &repr {
        FilterRepr::Iir(sos) => numeric::filter::phase_delay(sos, n),
        FilterRepr::Fir(b) => numeric::filter::fir_phase_delay(b, n),
    };
    Ok(Value::Vec(Arc::new(delay)))
}

// ---------------------------------------------------------------- one-call helpers

/// One real signal: a vector or `Signal`, not a 2-D matrix.
fn one_signal<'a>(f: &str, v: &'a Value) -> R<Cow<'a, [f64]>> {
    if let Value::Mat(m) = v {
        if m.rows() > 1 && m.cols() > 1 {
            return e(format!(
                "{f}: x must be one signal, got a {}x{} matrix -- take one column at a time",
                m.rows(),
                m.cols()
            ));
        }
    }
    if matches!(v, Value::Complex(_) | Value::CVec(_) | Value::CMat(_)) {
        return e(format!("{f}: x must be real"));
    }
    to_cow(v).map_err(|m| EvalError { msg: format!("{f}: x: {}", m.msg) })
}

/// A spectral peak counts only this far above the noise level per bin. For
/// white noise a bin exceeds it with probability exp(-25).
const PEAK_OVER_NOISE: f64 = 25.0;

/// `signal_summary(x, [fs], [n_peaks=3], [min_rel=0.05])`. What it computes
/// is spelled out in the signal-processing chapter; nothing is chosen from
/// the data.
fn signal_summary(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "signal_summary";
    let input = first(F, "signal_summary(x, fs)", args)?;
    let x = one_signal(F, input)?;
    let explicit = match arg_get(args, 1) {
        Some(v) => Some(v.as_num().map_err(|m| EvalError { msg: format!("{F}: fs: {m}") })?),
        None => None,
    };
    let fs = resolve_fs(F, input, explicit, None)?;
    if !(fs > 0.0 && fs.is_finite()) {
        return e(format!("{F}: the sample rate fs must be a positive number, got {fs}"));
    }
    let n_peaks = match style_entry(style, "n_peaks") {
        Some((_, v)) => whole(F, "n_peaks", v, 0)?,
        None => 3,
    };
    let min_rel = match style_entry(style, "min_rel") {
        Some((_, v)) => v.as_num().map_err(|m| EvalError { msg: format!("{F}: min_rel: {m}") })?,
        None => 0.05,
    };
    if !(0.0..=1.0).contains(&min_rel) {
        return e(format!("{F}: min_rel must be between 0 and 1, got {min_rel}"));
    }
    let n = x.len();
    if n < 8 {
        return e(format!("{F}: x needs at least 8 samples, got {n}"));
    }
    if x.iter().any(|v| !v.is_finite()) {
        return e(format!("{F}: x contains NaN or Inf (see `fill_missing`)"));
    }
    let nf = n as f64;
    let lowest = x.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // A constant is exactly its own mean, with nothing left over.
    let mean = if lowest == highest { lowest } else { x.iter().sum::<f64>() / nf };
    let centred: Vec<f64> = x.iter().map(|v| v - mean).collect();
    let power = centred.iter().map(|v| v * v).sum::<f64>() / nf;
    let rms = (x.iter().map(|v| v * v).sum::<f64>() / nf).sqrt();

    let window = numeric::transforms::hann_window(n);
    let windowed: Vec<f64> = centred.iter().zip(&window).map(|(v, w)| v * w).collect();
    let spectrum = numeric::rfft_real(&windowed).map_err(|ne| EvalError { msg: format!("{F}: {ne}") })?;
    let bins: Vec<f64> = spectrum.iter().map(|z| z.re * z.re + z.im * z.im).collect();
    let window_sum: f64 = window.iter().sum();
    let window_energy: f64 = window.iter().map(|w| w * w).sum();
    // Interior bins only: DC went with the mean, and the Nyquist bin of an
    // even length follows a different distribution.
    let mut interior = bins[1..n.div_ceil(2)].to_vec();
    interior.sort_by(f64::total_cmp);
    let m = interior.len();
    let median = 0.5 * (interior[(m - 1) / 2] + interior[m / 2]);
    // White noise gives exponentially distributed bins, whose median is
    // ln 2 times their mean, and that mean is variance * sum(w^2).
    let bin_noise = median / std::f64::consts::LN_2;
    let noise_variance = bin_noise / window_energy;
    let signal_power = power - noise_variance;
    let snr_db = if power == 0.0 {
        f64::NAN
    } else if signal_power <= 0.0 {
        f64::NEG_INFINITY
    } else {
        10.0 * (signal_power / noise_variance).log10()
    };

    // (frequency, amplitude) at every local maximum above the noise.
    let last = bins.len() - 1;
    let mut peaks: Vec<(f64, f64)> = (1..=last)
        .filter(|&k| {
            bins[k] > PEAK_OVER_NOISE * bin_noise
                && (k == 1 || bins[k] > bins[k - 1])
                && (k == last || bins[k] >= bins[k + 1])
        })
        .map(|k| {
            // One-sided amplitude: both halves of the spectrum, except at
            // Nyquist, which has only one.
            let sides = if 2 * k == n { 1.0 } else { 2.0 };
            (k as f64 * fs / nf, sides * bins[k].sqrt() / window_sum)
        })
        .collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.total_cmp(&b.0)));
    let largest = peaks.first().map_or(0.0, |p| p.1);
    peaks.retain(|p| p.1 >= min_rel * largest);
    peaks.truncate(n_peaks);

    let num = |v: f64| Value::Num(v);
    let fields = vec![
        ("n", num(nf)),
        ("fs", num(fs)),
        ("duration", num(nf / fs)),
        ("mean", num(mean)),
        ("std", num((power * nf / (nf - 1.0)).sqrt())),
        ("rms", num(rms)),
        ("min", num(lowest)),
        ("max", num(highest)),
        ("peak_to_peak", num(highest - lowest)),
        ("dominant_freqs", Value::Vec(Arc::new(peaks.iter().map(|p| p.0).collect()))),
        ("dominant_amplitudes", Value::Vec(Arc::new(peaks.iter().map(|p| p.1).collect()))),
        ("resolution", num(fs / nf)),
        ("noise_rms", num(noise_variance.sqrt())),
        ("snr_db", num(snr_db)),
    ];
    Ok(Value::Record(Arc::new(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())))
}

/// `denoise(x, [method="savgol"], ...)`: one of four named filters, run
/// exactly as the building block of the same name runs it.
///
/// - `savgol`: `savgol(x, window, order)`, `window=11`, `order=3`
/// - `median`: `medfilt(x, window)`, `window=5`
/// - `moving_average`: `rolling_mean(x, window)`, `window=5`
/// - `lowpass`: `filtfilt(butter(order, "low", cutoff, fs), x)`, `cutoff=`
///   required, `fs=` unless `x` carries it, `order=4`
fn denoise(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    const F: &str = "denoise";
    let input = first(F, "denoise(x)", args)?;
    let x = one_signal(F, input)?;
    let method = match style_entry(style, "method") {
        Some((_, Value::Str(s))) => s.clone(),
        Some((_, other)) => return e(format!("{F}: method= must be a string, got {}", other.type_name())),
        None => "savgol".to_string().into(),
    };
    let allowed: &[&str] = match method.as_str() {
        "savgol" => &["window", "order"],
        "median" | "moving_average" => &["window"],
        "lowpass" => &["cutoff", "fs", "order"],
        other => {
            return e(format!(
                "{F}: unknown method \"{other}\" -- savgol, median, moving_average or lowpass"
            ))
        }
    };
    // A keyword that belongs to another method gets its own message.
    for (key, owners) in [
        ("window", "\"savgol\", \"median\" or \"moving_average\""),
        ("order", "\"savgol\" or \"lowpass\""),
        ("cutoff", "\"lowpass\""),
        ("fs", "\"lowpass\""),
    ] {
        if !allowed.contains(&key) && style_entry(style, key).is_some() {
            return e(format!("{F}: {key}= applies only to method={owners}, not to \"{method}\""));
        }
    }
    let count = |key: &str, default: usize| -> R<usize> {
        match style_entry(style, key) {
            Some((_, v)) => whole(F, key, v, 0),
            None => Ok(default),
        }
    };
    let number = |key: &str| -> R<Option<f64>> {
        match style_entry(style, key) {
            Some((_, v)) => v
                .as_num()
                .map(Some)
                .map_err(|m| EvalError { msg: format!("{F}: {key}: {m}") }),
            None => Ok(None),
        }
    };
    let noise = |err: numeric::noise::NoiseError| EvalError { msg: format!("{F} ({method}): {err}") };
    let out = match method.as_str() {
        "savgol" => numeric::noise::savgol(&x, count("window", 11)?, count("order", 3)?).map_err(noise)?,
        "median" => numeric::noise::medfilt(&x, count("window", 5)?).map_err(noise)?,
        "moving_average" => numeric::noise::rolling_mean(&x, count("window", 5)?).map_err(noise)?,
        _ => {
            let Some(cutoff) = number("cutoff")? else {
                return e(format!("{F}: method=\"lowpass\" needs cutoff= (in Hz)"));
            };
            let fs = resolve_fs(F, input, number("fs")?, None)?;
            let order = count("order", 4)?;
            check_cutoff_below_nyquist(F, &[cutoff], fs)?;
            let sos = numeric::filter::butter(order, numeric::filter::FilterKind::Low, &[cutoff], fs)
                .map_err(|ne| EvalError { msg: format!("{F}: {ne}") })?;
            repr_filtfilt(&FilterRepr::Iir(sos), &x)?
        }
    };
    Ok(same_rate_as(input, out))
}
