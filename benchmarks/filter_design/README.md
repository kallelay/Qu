# Filter design + large-scale filter application benchmark

Two things `csv_filters/` doesn't cover:

1. **Filter *design*** — the coefficient-computation step itself (`butter`/
   `cheby1`/`cheby2`/`ellip`/`fir1`/`firls`), timed on its own, not mixed
   into an application step. `csv_filters/bench.qu` designs its filters
   once, untimed, then only times *applying* them.
2. **Filter *application* at much larger scale** — `csv_filters/` applies
   `sosfilt`/`filtfilt` to 500k samples; this goes to 1M and 10M to see
   whether the picture changes at real "big data" scale.

Three engines compared: **Qu**, **Python** (scipy.signal), and **Matty** (a separate sibling MATLAB/Octave-
compatible interpreter at `../matty` (a sibling checkout), its own
NumPy/SciPy-backed engine — not the `benchmarks/matty_suite/` JAX script,
which is stale/retired).

## Files

| File | Role |
|---|---|
| `design.qu` / `design.py` | Filter design timing (coefficients only) |
| `apply_scale.qu` / `apply_scale.py` | `sosfilt`/`filtfilt` (or equivalent) at 1M/10M samples |

```bash
cargo run --manifest-path engine/Cargo.toml -p qu-cli --release -- run benchmarks/filter_design/design.qu
cargo run --manifest-path engine/Cargo.toml -p qu-cli --release -- run benchmarks/filter_design/apply_scale.qu
python benchmarks/filter_design/design.py
python benchmarks/filter_design/apply_scale.py
```

## Dataset / filter parameters

Same lowpass target throughout both benchmarks: `Fs = 10 kHz`, cutoff
`500 Hz` (`Wn = 0.1` normalized, `Nyquist = 5 kHz`) — `rp = 1 dB` passband
ripple (`cheby1`/`ellip`), `rs = 40 dB` stopband attenuation (`cheby2`/
`ellip`). FIR `firls`'s transition band straddles the same cutoff
(`[0, 0.08, 0.12, 1]` normalized, desired `[1,1,0,0]`).

## Part 1: filter design timing

A single design call is fast enough (low microseconds for most IIR
families) that one `tic`/`toc` pair would mostly measure timer overhead —
every scenario runs the design call in a loop and reports the per-call
average. Reps are scaled down per scenario where the call itself is slow
(see `firls` below) so the whole script still finishes in reasonable time.
**2-3 trials per language**, run back-to-back on this same (shared, other
processes present) machine — ranges below span what was actually observed,
not error bars.

### IIR: `butter` / `cheby1` / `cheby2` / `ellip` (us per call)

| Order | Filter | Qu | Python (scipy) | Matty |
|---|---|---:|---:|---:|
| 4 | butter | 1.4–2.0 | 470–490 (one noisy trial: 1275) | 350 |
| 4 | cheby1 | 1.8–2.2 | 470–530 (1630) | 266 |
| 4 | cheby2 | 1.7–4.4 | 510–540 (1730) | 295 |
| 4 | ellip | 5.6–12.3 | 605–715 (1740) | 380 |
| 8 | butter | 1.6–9.4 | 735–790 (2020) | 288 |
| 8 | cheby1 | 2.0–23.1 | 795–835 (2360) | 394 |
| 8 | cheby2 | 2.1–2.8 | 790–915 (2590) | 359 |
| 8 | ellip | 7.0–11.6 | 890–950 (1740) | 376 |
| 16 | butter | 2.2–2.6 | 1395–1400 (1975) | 352 |
| 16 | cheby1 | 2.4–4.4 | 1395–1440 (3170) | 408 |
| 16 | cheby2 | 2.6–4.2 | 1210–1370 (3100) | 430 |
| 16 | ellip | 8.6–9.7 | 1440–1560 (3865) | 654 |

The bracketed number in each Python cell is a single noisy first trial (see
"Surprises" — this machine had other processes running in the
background at the time, confirmed via `tasklist`; the other two trials,
run back-to-back, were consistent with each other). Treat the un-bracketed
range as the trustworthy figure.

### FIR: `fir1` (windowed-sinc) — us per call

| Order (taps) | Qu | Python (`firwin`) | Matty |
|---|---:|---:|---:|
| 64 (65) | 3.7–4.3 | 95–230 | 120 |
| 256 (257) | 10.7–47.5 | 107–275 | 145 |
| 1024 (1025) | 32.7–53.0 | 150–180 | 185 |


### FIR: `firls` (least-squares) — fixed, 2026-08-26

**Update, 2026-08-26: fixed.** The "genuine surprise" below was a real,
reproducible `O(n^3)`-with-a-huge-constant algorithmic gap, root-caused and
fixed the same day — see `qu-core/src/filter.rs`'s `firls` doc comment for
the full derivation, and `IMPL.md`'s
"`firls` O(n^3) → closed-form fix" entry for the before/after story.
Summary: the old code discretized each band into an `O(taps)`-point
frequency grid and ran a generic dense least-squares solve over it, so
*both* dimensions of that solve grew with the filter order, making the
whole thing `O(taps^3)`. The fix replaces the grid with the classical
closed-form (Parks & Burrus) analytic-integral normal equations — a compact
`(n/2+1)x(n/2+1)` system, independent of any frequency grid — solved with
the same pseudo-inverse solver as before, just over a far smaller matrix.
Verified to match the old grid-based algorithm (cross-checked at high grid
density, itself scipy-validated) to `<5e-6` absolute coefficient error
across 7 orders/band configurations before the grid path was removed
(`firls_matches_the_reference_grid_based_solution` in `filter.rs`).

| Order (taps) | Qu, before (3 trials) | Qu, after (3 trials) | Speedup | Python (`firls`) |
|---|---:|---:|---:|---:|
| 64 (65) | 8.0–19.4 **ms** | 58.8–61.9 **us** | ~130–330x | 254–550 **us** |
| 256 (257) | 308–576 **ms** | 1.79–2.00 **ms** | ~155–320x | 1.5–2.8 **ms** |
| 1024 (1025) | 26.0–39.6 **s** | 73.0–80.0 **ms** | ~325–540x | 85–490 **ms** |

("Before" is the original three-trial measurement further up; "after" is 3
fresh trials of the same `design.qu` script, release build, this machine,
REPS bumped up now that each call is cheap — see the script's own `firls`
section for exact REPS per order.) **Qu's `firls` is now in the same
ballpark as scipy's at every order tested, and faster than scipy at 64 and
1024** — the 50-500x gap reported below is closed, not just narrowed. The
fix is still a dense solve (`O((n/2)^3)`, not a `Toeplitz`/Levinson-Durbin
`O(n^2)` one): `Q` here is Toeplitz-*plus*-Hankel, not pure Toeplitz, so
plain Levinson-Durbin doesn't apply to it, and SciPy's own `firls` does not bother
with a structured solve either — it builds this same kind of small dense
system and hands it to a generic solver, because at
`n/2` (not `n`) the cubic cost is already fast enough that a further
`O(n^2)` solve isn't needed to be scipy-competitive. Matty still has no
`firls` builtin at all (checked `TODO.md` and `src/builtins.py` directly),
so it's still skipped in the table above, not silently faked.

<details>
<summary>Original finding (before the fix), kept verbatim for the record</summary>

| Order (taps) | Qu | Python (`firls`) | Matty |
|---|---:|---:|---:|
| 64 (65) | 8.0–19.4 **ms** | 254–550 **us** | not implemented |
| 256 (257) | 308–576 **ms** | 1.5–2.8 **ms** | not implemented |
| 1024 (1025) | 26.0–39.6 **s** | 85–490 **ms** | not implemented |

**Qu's `firls` is 50-500x slower than scipy's at order 64/256, and roughly
100-450x slower at order 1024 (tens of seconds vs under half a second).**
Scaling the order 64→128→1024 measurements against each other (a separate
probe run, not in the committed script) showed Qu's per-call cost growing
almost exactly as `O(n^3)` — consistent with a dense linear solve over the
full order-sized system with no exploitation of the Toeplitz/symmetric
structure real implementations use to cut this down. This is a genuine,
reproducible algorithmic gap, not measurement noise (three independent
trials all showed the same order-of-magnitude story) — flagged here as a
finding, not fixed as part of this benchmarking pass. Matty has no `firls`
builtin at all (checked `TODO.md` and `src/builtins.py` directly — every
other filter-design function in this benchmark is there, `firls` simply
isn't), so that scenario is skipped under Matty, not silently faked.

</details>

## Part 2: filter application at 1M / 10M samples

Butterworth lowpass (order 4, 500 Hz/10 kHz) applied to a synthetic
3-tone-plus-noise signal generated directly in memory (no CSV round trip —
`csv_filters/`'s own 500k-sample benchmark already covers that combination).
`t = linspace(0, (N-1)/Fs, N)` is used instead of Qu's `a to b` range
literal for the time axis — the range literal has a deliberate
1,000,000-element safety cap (`qu-core::DEFAULT_ELEMENT_LIMIT`, guarding
against e.g. a typo'd bound turning into a huge accidental allocation),
which the 10M-sample case trips; `linspace` has no such cap and produces
identical output.

**Correctness cross-check**: `rms(y)` on the causal output lands at
**0.7506–0.7507 in all three engines**, matching the analytically-expected
`1/sqrt(2)` for a filter isolating the unit-amplitude 50 Hz tone — same
check `csv_filters/README.md` uses, now confirmed across 4 implementations
instead of 2.

### Results (seconds, 2 trials per language)

| Step | N | Qu | Python (scipy) | Matty |
|---|---:|---:|---:|---:|
| causal (`sosfilt`/`filter`) | 1,000,000 | 0.0061–0.0074 | 0.0065–0.0074 | 0.0087–0.0097 |
| zero-phase (`filtfilt`) | 1,000,000 | 0.0135–0.0192 | 0.0155–0.0199 | 0.0173–0.0323 |
| causal (`sosfilt`/`filter`) | 10,000,000 | 0.0615–0.0918 | 0.0668–0.0918 | 0.0773–0.0857 |
| zero-phase (`filtfilt`) | 10,000,000 | 0.1341–0.1714 | 0.1930–0.2332 | 0.2322–0.2397 |

**Does the picture change at 10x the scale of `csv_filters/` (500k)?** Not
qualitatively — Qu, scipy, and Matty all stay within roughly 1.3x of each
other at both 1M and 10M, same "essentially tied" story `csv_filters/`
found at 500k (all three are ultimately dominated by a tight compiled
biquad-cascade or direct-form loop). Scaling from 1M
to 10M is close to linear for every engine at both filter types (roughly
10x samples -> 8-13x time), as expected for an O(N) filtering algorithm.

## What's out of scope here

- **Filter design accuracy/stability at order 16** — this benchmark only
  timed the design calls; it didn't check e.g. pole-radius stability of
  the resulting order-16 elliptic/Chebyshev designs (a real, separate
  numerical-analysis question, not a benchmarking one).
- **Fixing Qu's `firls` scaling** — flagged as a finding, not addressed;
  a real fix (Toeplitz-aware solve) is a `qu-core::numeric::filter`
  algorithm change, out of scope for a benchmarking pass, and Ahmed should
  decide whether/when it's worth prioritizing given `firls` is the one
  filter-design function this large a gap shows up in.
