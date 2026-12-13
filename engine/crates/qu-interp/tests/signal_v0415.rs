//! `istft`, `fftshift`, `ifftshift`, `envelope` and `phase_delay` (v0.4.15),
//! through the language.
//!
//! Expected values come from the definition worked by hand, from an identity
//! (a transform and its inverse), or from a second method written here, never
//! from reading back the code under test.

use qu_interp::{Interp, Value};
use std::f64::consts::PI;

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
        other => panic!("`{n}` is {other:?}"),
    }
}

/// A matrix, row by row.
fn rows(it: &Interp, n: &str) -> Vec<Vec<f64>> {
    match it.get(n) {
        Some(Value::Mat(m)) => (0..m.rows())
            .map(|r| (0..m.cols()).map(|c| m.get(r, c).unwrap()).collect())
            .collect(),
        other => panic!("`{n}` is not a matrix: {other:?}"),
    }
}

fn close(got: &[f64], want: &[f64], tol: f64) {
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() <= tol, "element {i}: {g} vs {w}\n{got:?}\n{want:?}");
    }
}

/// A deterministic broadband test signal, computed on both sides.
fn wiggle(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| {
            let t = i as f64;
            (0.31 * t).sin() + 0.5 * (1.7 * t + 0.4).cos() + ((i * 7919 % 101) as f64 / 101.0 - 0.5)
        })
        .collect()
}

const WIGGLE: &str = "n = 0:499\n\
    x = sin(0.31*n) + 0.5*cos(1.7*n + 0.4) + ((n*7919) mod 101)/101 - 0.5\n";

// ---------------------------------------------------------------- istft

#[test]
fn istft_inverts_stft_for_cola_and_non_cola_hops_odd_and_even_windows() {
    let x = wiggle(500);
    // (nfft, hop): 50% and 75% overlap are COLA for Hann; 23 and 63 are not.
    for (nfft, hop) in [(64usize, 32usize), (64, 16), (64, 23), (64, 63), (9, 4), (2, 1), (1, 1)] {
        let it = run(&format!("{WIGGLE}y = istft(stft(x, {nfft}, {hop}), {hop})"));
        let y = nums(&it, "y");
        // What the whole frames cover.
        let covered = (500 - nfft) / hop * hop + nfft;
        assert_eq!(y.len(), covered, "nfft {nfft} hop {hop}");
        // Sample 0 sits where the periodic Hann window is zero (nfft > 1).
        let first = usize::from(nfft > 1);
        if first == 1 {
            assert_eq!(y[0], 0.0);
        }
        close(&y[first..], &x[first..covered], 1e-9);
    }
}

#[test]
fn istft_default_hop_matches_stfts_default() {
    let x = wiggle(500);
    let it = run(&format!("{WIGGLE}y = istft(stft(x, 50))"));
    let y = nums(&it, "y");
    assert_eq!(y.len(), 500);
    close(&y[1..], &x[1..], 1e-9);
}

#[test]
fn istft_of_one_hand_made_frame_divides_by_the_window() {
    // One frame whose spectrum is fft([5,1,2,3]). The 4-point periodic Hann
    // window is [0, 0.5, 1, 0.5], and w*y/w^2 = y/w, with 0 where w = 0.
    let it = run("y = istft(fft([5,1,2,3])[0:3], 2)");
    close(&nums(&it, "y"), &[0.0, 2.0, 2.0, 6.0], 1e-12);
}

#[test]
fn istft_is_linear_and_length_pads_or_cuts() {
    let x = wiggle(500);
    let it = run(&format!(
        "{WIGGLE}S = stft(x, 64, 16)\n\
         y = istft(S * 2, 16)\n\
         short = istft(S, 16, length=100)\n\
         long = istft(S, 16, length=500)\n"
    ));
    let twice: Vec<f64> = x.iter().map(|v| 2.0 * v).collect();
    let y = nums(&it, "y");
    close(&y[1..], &twice[1..y.len()], 1e-9);
    assert_eq!(nums(&it, "short").len(), 100);
    close(&nums(&it, "short")[1..], &x[1..100], 1e-9);
    let long = nums(&it, "long");
    assert_eq!(long.len(), 500);
    // 496 samples are covered; the rest is zero filled.
    assert_eq!(&long[496..], &[0.0; 4]);
}

#[test]
fn istft_refuses_gaps_and_phaseless_input() {
    for hop in [64, 65, 200] {
        let m = err(&format!("{WIGGLE}y = istft(stft(x, 64, {hop}), {hop})"));
        assert!(m.contains(&format!("hop = {hop}")) && m.contains("at most 63"), "{m}");
    }
    let m = err(&format!("{WIGGLE}y = istft(abs(stft(x, 64, 16)), 16)"));
    assert!(m.contains("lost the phase"), "{m}");
    let m = err(&format!("{WIGGLE}y = istft(stft(x, 64, 16), 0)"));
    assert!(m.contains("hop must be"), "{m}");
    let m = err(&format!("{WIGGLE}y = istft(stft(x, 64, 16), 16, window=\"hann\")"));
    assert!(m.contains("window"), "{m}");
}

// ---------------------------------------------------------------- fftshift

#[test]
fn fftshift_and_ifftshift_odd_and_even_lengths() {
    let it = run(
        "a = fftshift([0,1,2,3,4])\n\
         b = ifftshift([0,1,2,3,4])\n\
         c = fftshift([0,1,2,3])\n\
         d = ifftshift([0,1,2,3])\n\
         e = ifftshift(fftshift([0,1,2,3,4,5,6]))\n\
         g = fftshift(ifftshift([0,1,2,3,4,5,6]))\n\
         h = fftshift([7])\n",
    );
    assert_eq!(nums(&it, "a"), vec![3.0, 4.0, 0.0, 1.0, 2.0]);
    assert_eq!(nums(&it, "b"), vec![2.0, 3.0, 4.0, 0.0, 1.0]);
    assert_eq!(nums(&it, "c"), vec![2.0, 3.0, 0.0, 1.0]);
    assert_eq!(nums(&it, "d"), vec![2.0, 3.0, 0.0, 1.0]);
    assert_eq!(nums(&it, "e"), (0..7).map(f64::from).collect::<Vec<_>>());
    assert_eq!(nums(&it, "g"), (0..7).map(f64::from).collect::<Vec<_>>());
    assert_eq!(nums(&it, "h"), vec![7.0]);
}

#[test]
fn fftshift_matrices_both_axes_or_one() {
    let it = run(
        "M = [1,2,3; 4,5,6; 7,8,9]\n\
         a = fftshift(M)\n\
         r = fftshift(M, axis=0)\n\
         c = fftshift(M, axis=1)\n\
         back = ifftshift(a)\n\
         rect = fftshift([1,2,3; 4,5,6])\n",
    );
    assert_eq!(rows(&it, "a"), vec![vec![9.0, 7.0, 8.0], vec![3.0, 1.0, 2.0], vec![6.0, 4.0, 5.0]]);
    assert_eq!(rows(&it, "r"), vec![vec![7.0, 8.0, 9.0], vec![1.0, 2.0, 3.0], vec![4.0, 5.0, 6.0]]);
    assert_eq!(rows(&it, "c"), vec![vec![3.0, 1.0, 2.0], vec![6.0, 4.0, 5.0], vec![9.0, 7.0, 8.0]]);
    assert_eq!(rows(&it, "back"), rows(&it, "a").iter().enumerate().map(|(i, _)| vec![(3 * i + 1) as f64, (3 * i + 2) as f64, (3 * i + 3) as f64]).collect::<Vec<_>>());
    assert_eq!(rows(&it, "rect"), vec![vec![6.0, 4.0, 5.0], vec![3.0, 1.0, 2.0]]);
}

#[test]
fn fftshift_complex_input_puts_dc_in_the_middle() {
    // A constant has all its energy in bin 0, which moves to bin n/2.
    let it = run(
        "m = abs(fftshift(fft([1,1,1,1,1])))\n\
         S = fftshift(stft([1,1,1,1,1,1,1,1], 8, 4), axis=0)\n\
         col = abs(S[:, 0])\n",
    );
    close(&nums(&it, "m"), &[0.0, 0.0, 5.0, 0.0, 0.0], 1e-12);
    // The window sums to 4, at the middle; its two neighbours hold half that.
    close(&nums(&it, "col"), &[0.0, 0.0, 0.0, 2.0, 4.0, 2.0, 0.0, 0.0], 1e-12);
}

#[test]
fn fftshift_rejects_bad_axis_and_extra_arguments() {
    assert!(err("y = fftshift([1,2,3], axis=1)").contains("axis=1"));
    assert!(err("y = fftshift([1,2;3,4], axis=2)").contains("axis=2"));
    assert!(err("y = fftshift([1,2;3,4], 0)").contains("fftshift"));
    assert!(err("y = fftshift([1,2;3,4], 7, axis=0)").contains("reads 1 argument"));
    assert!(err("y = fftshift([1,2;3,4], axis=0, dims=1)").contains("dims"));
}

// ---------------------------------------------------------------- envelope

#[test]
fn envelope_recovers_amplitude_modulation_exactly_on_whole_cycles() {
    // Carrier at bin 50 and modulation at bin 3 of 512 samples: the product
    // is band-limited and periodic, so the analytic magnitude is exact.
    let it = run(
        "n = 0:511\n\
         a = 1 + 0.5*cos(2*pi*3*n/512)\n\
         e = envelope(a .* cos(2*pi*50*n/512))\n",
    );
    let want: Vec<f64> = (0..512).map(|i| 1.0 + 0.5 * (2.0 * PI * 3.0 * i as f64 / 512.0).cos()).collect();
    close(&nums(&it, "e"), &want, 1e-10);
}

#[test]
fn envelope_keeps_a_signal_and_rejects_what_has_no_single_envelope() {
    let it = run("e = envelope(signal([0,1,0,-1,0,1,0,-1], 8))");
    match it.get("e") {
        Some(Value::Signal(x, fs, _)) => {
            assert_eq!(*fs, 8.0);
            close(x, &[1.0; 8], 1e-12);
        }
        other => panic!("{other:?}"),
    }
    assert!(err("e = envelope([1,2;3,4])").contains("2x2"));
    assert!(err("e = envelope(fft([1,2,3]))").contains("real"));
    assert!(err("e = envelope([1, nan, 3])").contains("NaN"));
}

// ---------------------------------------------------------------- phase_delay

#[test]
fn phase_delay_of_a_linear_phase_fir_is_half_its_order_everywhere() {
    // Including DC and every stopband null, matching group_delay.
    for order in [20, 31] {
        let it = run(&format!("d = phase_delay(fir1({order}, 100, fs=1000), 257)"));
        close(&nums(&it, "d"), &vec![order as f64 / 2.0; 257], 1e-6);
    }
    // A pure delay, and a 5-point average whose nulls fall exactly on the grid.
    let it = run(
        "d = phase_delay(filter_from_tf([0,0,0,1], [1]), 5)\n\
         m = phase_delay(filter_from_tf([0.2,0.2,0.2,0.2,0.2], [1]), 11)\n",
    );
    close(&nums(&it, "d"), &[3.0; 5], 1e-9);
    close(&nums(&it, "m"), &[2.0; 11], 1e-6);
}

#[test]
fn phase_delay_of_a_first_order_lowpass_matches_the_closed_form() {
    // H = 0.5 / (1 - 0.5 z^-1): phase = -atan2(0.5 sin w, 1 - 0.5 cos w),
    // and the limit at DC is a / (1 - a) = 1.
    let it = run("d = phase_delay(filter_from_tf([0.5], [1, -0.5]), 9)");
    let want: Vec<f64> = (0..9)
        .map(|k| {
            let w = PI * k as f64 / 8.0;
            if k == 0 { 1.0 } else { (0.5 * w.sin()).atan2(1.0 - 0.5 * w.cos()) / w }
        })
        .collect();
    close(&nums(&it, "d"), &want, 1e-9);
}

/// A second method: unwrap the angle of a very finely sampled `freqz`, taking
/// every step modulo pi so sign flips at nulls are not counted.
fn brute_force(design: &str, points: usize) -> Vec<f64> {
    let per = 2000;
    let fine = (points - 1) * per + 1;
    let it = run(&format!("H = freqz({design}, {fine})\nre = real(H)\nim = imag(H)"));
    let (re, im) = (nums(&it, "re"), nums(&it, "im"));
    let mut theta = 0.0f64;
    let mut out = vec![f64::NAN];
    for i in 1..fine {
        // Not an exact null, whose angle is noise. (A steep filter is far
        // below 1e-12 in its stopband and still has an exact phase there:
        // the sections are multiplied, so the error stays relative.)
        if re[i].hypot(im[i]) > 1e-250 {
            let step = im[i].atan2(re[i]) - theta;
            theta += step - PI * (step / PI).round();
        }
        if i % per == 0 {
            let w = PI * i as f64 / (fine - 1) as f64;
            out.push(-theta / w);
        }
    }
    out
}

#[test]
fn phase_delay_of_iir_designs_matches_brute_force_unwrapping() {
    for design in [
        "butter(4, \"low\", 100, 1000)",
        "butter(8, \"low\", 20, 1000)",
        "ellip(5, 1, 40, \"low\", 150, 1000)",
        "cheby1(3, 1, \"low\", 200, 1000)",
    ] {
        let it = run(&format!("d = phase_delay({design}, 33)\ng = group_delay({design}, 33)"));
        let got = nums(&it, "d");
        let want = brute_force(design, 33);
        // Up to, not including, Nyquist: several of these are zero there.
        close(&got[1..32], &want[1..32], 1e-3);
        // At DC the phase delay equals the group delay.
        assert!((got[0] - nums(&it, "g")[0]).abs() < 1e-9, "{design}: {}", got[0]);
    }
    // An order-4 Butterworth lowpass turns exactly 2*pi from DC to Nyquist.
    let it = run("d = phase_delay(butter(4, \"low\", 100, 1000), 9)");
    assert!((nums(&it, "d")[8] - 2.0).abs() < 1e-6, "{}", nums(&it, "d")[8]);
}

#[test]
fn phase_delay_of_asymmetric_firs_matches_brute_force_unwrapping() {
    for design in [
        "filter_from_tf([1, 0.5, 0.25, -0.1], [1])",
        // A zero pair just inside and just outside the unit circle: the phase
        // swings by nearly pi over a very short span, in opposite directions.
        "filter_from_tf([1, -1.0795, 0.998001], [1])",
        "filter_from_tf([1, -1.0817, 1.002001], [1])",
        // Delay 40 samples: more than a coarse grid could follow.
        "filter_from_tf([0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,0.3], [1])",
    ] {
        let it = run(&format!("d = phase_delay({design}, 9)"));
        let got = nums(&it, "d");
        let want = brute_force(design, 9);
        close(&got[1..8], &want[1..8], 1e-6);
    }
}

#[test]
fn phase_delay_without_dc_gain_is_nan_at_dc_only() {
    let it = run(
        "h = phase_delay(butter(2, \"high\", 100, 1000), 9)\n\
         n = phase_delay(filter_from_tf([-1], [1]), 5)\n",
    );
    let h = nums(&it, "h");
    assert!(h[0].is_nan() && h[1..].iter().all(|v| v.is_finite()), "{h:?}");
    // A second-order Butterworth highpass leads by pi/2 at its cutoff-warped
    // midpoint and has zero phase at Nyquist.
    assert!(h[8].abs() < 1e-6, "{h:?}");
    // A sign flip is a phase of pi: delay -pi/w away from DC.
    let n = nums(&it, "n");
    assert!(n[0].is_nan());
    close(&n[1..], &[-4.0, -2.0, -4.0 / 3.0, -1.0], 1e-9);
}

#[test]
fn phase_delay_default_length_and_errors() {
    let it = run("k = length(phase_delay(butter(2, \"low\", 100, 1000)))");
    assert_eq!(nums(&it, "k"), vec![512.0]);
    assert!(err("d = phase_delay(butter(2, \"low\", 100, 1000), 0)").contains("n must be"));
    assert!(err("d = phase_delay([1,2,3])").to_lowercase().contains("model"));
}
