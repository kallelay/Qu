# Builtin Index

Every function the engine will answer to, with a line saying what it
does and where it is documented properly.

The names come from the interpreter's own dispatch table, so this page
cannot claim a function the engine lacks or omit one it has. The
descriptions come from the chapters, joined on the name -- so a
description is written in exactly one place, the chapter that teaches
the subject, and this page is a view onto it rather than a second copy
that can drift.

**1576 builtins, all of them described.**

`apropos("filter")` searches these names from inside a running
program, and a misspelled call suggests the nearest match.

## A

| | | |
|---|---|---|
| [`ablation_study`](../fn/ablation_study.html) | Computes one importance score per feature column of an `N`-row, `D`-column `X` and length-`N` `y`, using `cv_folds` folds (integer, default 3): the full model's cross-validated score minus.. | [Statistics & ML](statistics-ml.md) |
| [`abs`](../fn/abs.html) | Absolute value on a real scalar/`Vec`/`Mat`; magnitude (`sqrt(re^2 + im^2)`) on a `Complex` scalar, `CVec`, or `CMat` | [Core maths](core-math.md) |
| [`accessed_at`](../fn/accessed_at.html) | When the file or folder was last read, as the file system records it, in seconds since 1970-01-01 UTC | [File I/O](file-io.md) |
| [`accumarray`](../fn/accumarray.html) | Adds up the `values` that share an index: `accumarray([0, 2, 0], [5, 7, 1])` is `[6, 0, 7]` | [Core maths](core-math.md) |
| [`accuracy`](../fn/accuracy.html) | The fraction of predictions that are right | [Statistics & ML](statistics-ml.md) |
| [`acf`](../fn/acf.html) | Returns a vector of length `max_lag+1` (lag 0 through `max_lag`), the autocorrelation function | [Signal processing](signal-processing.md) |
| [`acos`](../fn/acos.html) | Inverse trigonometric functions, single-argument only (the two-argument form is `atan2`, below) | [Core maths](core-math.md) |
| [`acosh`](../fn/acosh.html) | Inverse hyperbolics. `asinh` is defined and finite on the whole real line | [Core maths](core-math.md) |
| [`adabelief`](../fn/adabelief.html) | Newer optimizers, written as recipes for `fit(optimizer=...)` and for `dqn`/`ppo`/`reinforce` | [Statistics & ML](statistics-ml.md) |
| [`adadelta`](../fn/adadelta.html) | Per-parameter learning rates derived from the running gradient history, given `params` (a Tensor to optimize) and `lr` (a number, default 0.001, or 0.01 for `adagrad`; `adadelta` has none) | [Statistics & ML](statistics-ml.md) |
| [`adagrad`](../fn/adagrad.html) | Per-parameter learning rates derived from the running gradient history, given `params` (a Tensor to optimize) and `lr` (a number, default 0.001, or 0.01 for `adagrad`; `adadelta` has none) | [Statistics & ML](statistics-ml.md) |
| [`adam`](../fn/adam.html) | The Adam family of per-parameter adaptive-learning-rate optimizers, given `params` (a Tensor to optimize) and a learning rate `lr` (a number, default 0.001, or 0.002 for `nadam` and.. | [Statistics & ML](statistics-ml.md) |
| [`adamax`](../fn/adamax.html) | The Adam family of per-parameter adaptive-learning-rate optimizers, given `params` (a Tensor to optimize) and a learning rate `lr` (a number, default 0.001, or 0.002 for `nadam` and.. | [Statistics & ML](statistics-ml.md) |
| [`adamw`](../fn/adamw.html) | The Adam family of per-parameter adaptive-learning-rate optimizers, given `params` (a Tensor to optimize) and a learning rate `lr` (a number, default 0.001, or 0.002 for `nadam` and.. | [Statistics & ML](statistics-ml.md) |
| [`adaptive_threshold`](../fn/adaptive_threshold.html) | Locally adaptive, unlike `threshold`/`otsu` above: each pixel's own threshold is `mean(neighborhood) - offset`, where the neighborhood mean is a uniform box average (`method="mean"`) or a.. | [Images](images.md) |
| [`adc`](../fn/adc.html) | Quantises `x` (a length-N number vector) the way a converter does — with a reference range, not just a step size, so a signal outside `[vmin, vmax]` clips instead of being quantised as if.. | [Noise](noise.md) |
| [`add`](../fn/add.html) | The operators as named functions, so an operation can be passed where a name is what you can pass | [Core maths](core-math.md) |
| [`add_edge`](../fn/add_edge.html) | Nodes are named; an edge carries an optional weight, defaulting to 1 | [Collections & strings](collections-strings.md) |
| [`add_marker`](../fn/add_marker.html) | Added in v0.2.4. Annotates an instant — an impact, a fault injection — at `time` seconds on the signal's own (origin-aware) axis | [Signal processing](signal-processing.md) |
| [`add_node`](../fn/add_node.html) | Nodes are named; an edge carries an optional weight, defaulting to 1 | [Collections & strings](collections-strings.md) |
| [`add_noise`](../fn/add_noise.html) | Adds noise of the named `kind` (a string — see the kinds table near the top of this chapter) to `x`, a length-N number vector or an `Image` (noise is added per-pixel, per-channel) | [Noise](noise.md) |
| [`add_region`](../fn/add_region.html) | Added in v0.2.4. Annotates an interval rather than an instant | [Signal processing](signal-processing.md) |
| [`ademamix`](../fn/ademamix.html) | Newer optimizers, written as recipes for `fit(optimizer=...)` and for `dqn`/`ppo`/`reinforce` | [Statistics & ML](statistics-ml.md) |
| [`adjust_p`](../fn/adjust_p.html) | The p-values of many tests, corrected so that each may be compared with `alpha` | [Statistics & ML](statistics-ml.md) |
| [`affine_identity`](../fn/affine_identity.html) | Returns the 3x3 identity `Mat` — a no-op transform, useful as a composition base case | [Images](images.md) |
| [`affine_rotate`](../fn/affine_rotate.html) | Returns a new 3x3 `Mat` encoding a CCW rotation matrix in standard math convention (see the clockwise-on-screen note above for the visual difference from `imrotate`) | [Images](images.md) |
| [`affine_scale`](../fn/affine_scale.html) | Builds a scaling transform for `imwarp` | [Images](images.md) |
| [`affine_shear`](../fn/affine_shear.html) | Returns a new 3x3 `Mat` encoding that shear | [Images](images.md) |
| [`affine_translate`](../fn/affine_translate.html) | Returns a new 3x3 homogeneous-coordinate `Mat` encoding that translation | [Images](images.md) |
| [`after`](../fn/after.html) | `after` returns the piece of `s` past the first `mark`; `before` returns the piece up to it | [Collections & strings](collections-strings.md) |
| [`after_last`](../fn/after_last.html) | Returns a `Str`: like `after`/`before` but searching from the end — the pair to reach for on a path or a dotted name | [Collections & strings](collections-strings.md) |
| [`agglomerative`](../fn/agglomerative.html) | Bottom-up hierarchical clustering of the rows of `X`, cut at `k` clusters, or with `height=` instead of `k` at a distance: what merges above it stays apart (*Added in v0.4.53*) | [Statistics & ML](statistics-ml.md) |
| [`algorigram`](../fn/algorigram.html) | Renders a flowchart of the named function's control flow: `if`/`else` as a decision diamond with `yes`/`no` branches that rejoin, `while`/`for`/`do...loop` as a decision with a routed.. | [Plotting](plotting.md) |
| [`all`](../fn/all.html) | With ONE argument, `any(mask)` / `all(mask)` take a boolean mask or numeric `Vec`/`Mat` and return whether any / every element is true (non-zero) — `any(x > 3)`; an empty mask is `false`.. | [Collections & strings](collections-strings.md) |
| [`allpass`](../fn/allpass.html) | Returns a `Model` (kind `"filter"`, field `sos`, one section) | [Signal processing](signal-processing.md) |
| [`and`](../fn/and.html) | Single values are read by truthiness and give a `bool`; they short-circuit: the right side is not evaluated when the left already decides the answer, so `i < len(xs) and xs[i] > 0` is a.. | [Collections & strings](collections-strings.md) |
| [`angle`](../fn/angle.html) | Complex argument — the angle from the positive real axis, in radians (`atan2(im, re)`) — on a `Complex`/`CVec`/`CMat`; on a signed real scalar or real `Vec`/`Mat` it degrades to `0` for a.. | [Core maths](core-math.md) |
| [`animate`](../fn/animate.html) | Calls function `"fn"` (string) once per frame index from `0` to `frames - 1` (integer) and writes the sequence to `path` (string) as one animated SVG, no JavaScript | [Plotting](plotting.md) |
| [`annotate`](../fn/annotate.html) | Same as `text` — label `text` (string) at `(x, y)` (numbers, data units) — but also draws a marker dot at that point | [Plotting](plotting.md) |
| [`anova`](../fn/anova.html) | One-way analysis of variance: can all groups have the same mean? The groups are vectors, the columns of a matrix or table, or one vector with `group=` | [Statistics & ML](statistics-ml.md) |
| [`any`](../fn/any.html) | With ONE argument, `any(mask)` / `all(mask)` take a boolean mask or numeric `Vec`/`Mat` and return whether any / every element is true (non-zero) — `any(x > 3)`; an empty mask is `false`.. | [Collections & strings](collections-strings.md) |
| [`append`](../fn/append.html) | Returns a NEW `Vec`/`List` with `value` added at the end | [Collections & strings](collections-strings.md) |
| [`append_all`](../fn/append_all.html) | Appends `s` to the end of the file at `path`, creating it if absent | [Collections & strings](collections-strings.md) |
| [`append_entry`](../fn/append_entry.html) | Adds members to an existing zip or tar-family archive, same `sources`/`data=` as `archive` | [File I/O](file-io.md) |
| [`append_text`](../fn/append_text.html) | Appends `s` to the end of the file at `path`, creating it if absent | [Collections & strings](collections-strings.md) |
| [`apply`](../fn/apply.html) | Returns the SAME container type and shape as `x` (a `Signal(xs, fs)` comes back as a new `Signal` at the same `fs`, a vector/matrix keeps its own shape, a bare number/boolean applies the.. | [Signal processing](signal-processing.md) |
| [`apply_calibration`](../fn/apply_calibration.html) | Added in v0.2.4. The general linear calibration `physical = slope*raw + offset` that the two `calibrate` forms are specific instances of | [Signal processing](signal-processing.md) |
| [`apply_calibration_curve`](../fn/apply_calibration_curve.html) | Added in v0.2.4. A non-linear calibration: a lookup table from raw reading to physical value, interpolated piecewise-linearly — what a thermocouple or a certificated load cell actually.. | [Signal processing](signal-processing.md) |
| [`apply_edits`](../fn/apply_edits.html) | Applies many replacements at once, each given as `[pos, length, text]` with positions in the original `s` | [Collections & strings](collections-strings.md) |
| [`apply_gain`](../fn/apply_gain.html) | Added in v0.2.4. Multiplies every sample by a linear gain factor and composes it into the calibration record, so a calibrated signal stays calibrated and its level rises accordingly | [Signal processing](signal-processing.md) |
| [`apply_offset`](../fn/apply_offset.html) | Added in v0.2.4. Adds a constant to every sample (a DC trim, a tare), composed into the calibration record like any other linear step | [Signal processing](signal-processing.md) |
| [`apropos`](../fn/apropos.html) | Returns a `List` of strings: every builtin name containing that substring, in engine-registration order | [REPL & diagnostics](repl-diagnostics.md) |
| [`ar_model`](../fn/ar_model.html) | Fits an autoregressive AR(`p`) model by Yule-Walker to a length-`N` numeric vector `x`, using the integer lag order `order` (this is `p`) | [Statistics & ML](statistics-ml.md) |
| [`arc`](../fn/arc.html) | Draws part of a circle, as an open stroke | [Plotting](plotting.md) |
| [`archive`](../fn/archive.html) | Creates an archive at `path`; the format comes from its ending (`.zip`, `.7z`, `.tar`, `.tar.gz`, `.tar.bz2`, `.tar.xz`, `.tar.zst`) or `format=` | [File I/O](file-io.md) |
| [`archive_defaults`](../fn/archive_defaults.html) | Sets defaults for every archive call that follows in this script; a per-call option still wins | [File I/O](file-io.md) |
| [`area`](../fn/area.html) | Filled area under the curve `(x, y)` (equal-length numeric Vecs) down to `y=0`; the zero-baseline special case of `fill_between` | [Plotting](plotting.md) |
| [`arg`](../fn/arg.html) | Complex argument — the angle from the positive real axis, in radians (`atan2(im, re)`) — on a `Complex`/`CVec`/`CMat`; on a signed real scalar or real `Vec`/`Mat` it degrades to `0` for a.. | [Core maths](core-math.md) |
| [`argmax`](../fn/argmax.html) | 0-based index of the first-occurring minimum/maximum element of `x` (a scalar, `Vec`, or `Mat`/`Signal`, flattened) | [Core maths](core-math.md) |
| [`argmean`](../fn/argmean.html) | Index into `x` (a `Vec` or flattened `Mat`/`Signal`) of the element closest to `mean(x)` (ties broken by first occurrence) — not a true order-statistic index like the others above, since.. | [Core maths](core-math.md) |
| [`argmedian`](../fn/argmedian.html) | Index into `x` (a `Vec` or flattened `Mat`/`Signal`) of the element sitting at the median position | [Core maths](core-math.md) |
| [`argmin`](../fn/argmin.html) | 0-based index of the first-occurring minimum/maximum element of `x` (a scalar, `Vec`, or `Mat`/`Signal`, flattened) | [Core maths](core-math.md) |
| [`argquantile`](../fn/argquantile.html) | Index into `x` (a `Vec` or flattened `Mat`/`Signal`) nearest the `q`-quantile rank, computed as `round(q*(n-1))` where `n = len(x)`; `q` is a scalar in `[0, 1]` | [Core maths](core-math.md) |
| [`argsort`](../fn/argsort.html) | Returns a `Vec` of `number` (0-based indices): the permutation that would sort `x` — the index-returning sibling of `sort`, same convention as `argmin`/`argmax` | [Collections & strings](collections-strings.md) |
| [`argv`](../fn/argv.html) | Returns a list of strings: what follows the script on the command line (`qu analyse.qu data.csv 1000` gives `("data.csv", "1000")`) | [File I/O](file-io.md) |
| [`arima`](../fn/arima.html) | Fits an ARIMA(`p`, `d`, `q`) model to a length-`N` numeric vector `x`: `d` (integer, default 0) rounds of differencing, then an ARMA fit with `p` (integer, default 1) autoregressive lags.. | [Statistics & ML](statistics-ml.md) |
| [`arrow`](../fn/arrow.html) | Draws an arrow from `(x0, y0)` to `(x1, y1)` (numbers, data units), no label | [Plotting](plotting.md) |
| [`arrowtext`](../fn/arrowtext.html) | Same as `arrow` — from `(x0, y0)` to `(x1, y1)` (numbers, data units) — but the arrowhead ends in a point labeled with `text` (string) | [Plotting](plotting.md) |
| [`as_text`](../fn/as_text.html) | Returns a `List` of `Str` (each element formatted the way `print` would), so `[1, 2, 3].as_text().join(", ")` works | [Collections & strings](collections-strings.md) |
| [`asc`](../fn/asc.html) | Returns a `number`: the code point of its first character | [Collections & strings](collections-strings.md) |
| [`asin`](../fn/asin.html) | Inverse trigonometric functions, single-argument only (the two-argument form is `atan2`, below) | [Core maths](core-math.md) |
| [`asinh`](../fn/asinh.html) | Inverse hyperbolics. `asinh` is defined and finite on the whole real line | [Core maths](core-math.md) |
| [`assert_close`](../fn/assert_close.html) | Raises an AssertionError unless `a` and `b` match element by element within `atol + rtol * abs(b)`; returns nothing when they do | [REPL & diagnostics](repl-diagnostics.md) |
| [`assert_equal`](../fn/assert_equal.html) | Raises an AssertionError unless `a` and `b` are exactly equal, and returns nothing when they are | [REPL & diagnostics](repl-diagnostics.md) |
| [`astar_mrmr`](../fn/astar_mrmr.html) | A guided (A*) search on an `N`-row, `D`-column `X` and length-`N` `y` for a feature subset of size `n_features` (integer) that is relevant to the target and not redundant with itself.. | [Statistics & ML](statistics-ml.md) |
| [`at`](../fn/at.html) | Returns a `Record`: one row of the table by position, always positional even when the table carries a string index | [Collections & strings](collections-strings.md) |
| [`atan`](../fn/atan.html) | Inverse trigonometric functions, single-argument only (the two-argument form is `atan2`, below) | [Core maths](core-math.md) |
| [`atan2`](../fn/atan2.html) | Four-quadrant arctangent in radians, `(-π, π]`: the angle of the point `(x, y)`, so `atan2(1, -1)` is `3π/4` where `atan(1/-1)` would say `-π/4` | [Core maths](core-math.md) |
| [`atanh`](../fn/atanh.html) | Inverse hyperbolics. `asinh` is defined and finite on the whole real line | [Core maths](core-math.md) |
| [`auc`](../fn/auc.html) | Area under any curve by the trapezoid rule; `x` must be monotonic | [Statistics & ML](statistics-ml.md) |
| [`available`](../fn/available.html) | How many bytes can be read from `src` (any byte source) right now, without waiting | [Concurrency](concurrency.md) |
| [`avgpool2d`](../fn/avgpool2d.html) | Downsamples an `(H, W)` matrix `x` the same way as `maxpool2d` — `size` x `size` windows, `stride` defaulting to `size` — but takes the mean of each window instead of the max | [Statistics & ML](statistics-ml.md) |
| [`avgpool_layer`](../fn/avgpool_layer.html) | Average pooling over an image sample; `stride` defaults to `size` | [Statistics & ML](statistics-ml.md) |

## B

| | | |
|---|---|---|
| [`balanced_accuracy`](../fn/balanced_accuracy.html) | The mean recall over the classes that occur in `y_true`, so a rare class counts as much as a common one: predicting the majority class everywhere scores `1/K` | [Statistics & ML](statistics-ml.md) |
| [`band_power`](../fn/band_power.html) | Returns the power in that frequency band by Parseval, normalised by `N^2` so a tone of amplitude `A` reads `A^2/2` | [Signal processing](signal-processing.md) |
| [`band_zero`](../fn/band_zero.html) | Returns a new `spectrum` at the same `Fs`, `N` and scaling with that band cleared — an ideal brick-wall notch | [Signal processing](signal-processing.md) |
| [`bandwidth`](../fn/bandwidth.html) | The bandwidth of `A` as a record `{lower, upper}`: how far from the main diagonal the farthest nonzero lies below and above it (`{lower: 1, upper: 1}` for a tridiagonal matrix, `{lower: 2,.. | [Core maths](core-math.md) |
| [`bar`](../fn/bar.html) | Bar chart: `x` (Vec of numbers or strings, category positions/labels) and `y` (Vec of numbers, bar heights) must be equal length | [Plotting](plotting.md) |
| [`base64_decode`](../fn/base64_decode.html) | The byte buffer that a standard base64 text stands for | [Collections & strings](collections-strings.md) |
| [`base64_encode`](../fn/base64_encode.html) | Standard base64 (with `+`, `/` and `=` padding) of a text or byte buffer: `base64_encode("hey")` is `"aGV5"` | [Collections & strings](collections-strings.md) |
| [`basin_hopping`](../fn/basin_hopping.html) | Returns a `Model` (kind `"minimize"`, same fields as `minimize`) | [Signal processing](signal-processing.md) |
| [`batchnorm_layer`](../fn/batchnorm_layer.html) | Batch normalization per channel or feature, with running statistics used by `predict` | [Statistics & ML](statistics-ml.md) |
| [`beamform`](../fn/beamform.html) | Delay-and-sum beamformer. `signals`: a list of `Signal`s, one per array element, all at the same `Fs` and the same length; `positions`: a matching-length vector of element coordinates.. | [Signal processing](signal-processing.md) |
| [`beeswarm`](../fn/beeswarm.html) | Every sample drawn, nudged sideways only as far as it must be to clear its neighbours, so the WIDTH is the count | [Plotting](plotting.md) |
| [`before`](../fn/before.html) | `after` returns the piece of `s` past the first `mark`; `before` returns the piece up to it | [Collections & strings](collections-strings.md) |
| [`before_last`](../fn/before_last.html) | Returns a `Str`: like `after`/`before` but searching from the end — the pair to reach for on a path or a dotted name | [Collections & strings](collections-strings.md) |
| [`berncdf`](../fn/berncdf.html) | Cumulative Bernoulli distribution `P(X <= k)`, a step function of `floor(k)` | [Statistics & ML](statistics-ml.md) |
| [`bernfit`](../fn/bernfit.html) | Maximum-likelihood fit: a result with the named parameters `p`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`berninv`](../fn/berninv.html) | Inverse of `berncdf`: the smallest support point whose CDF reaches `q` (so `berninv(berncdf(k, ...), ...)` is `k`), for `q` in `[0, 1]` (outside is an error) | [Statistics & ML](statistics-ml.md) |
| [`bernpdf`](../fn/bernpdf.html) | Probability mass of the Bernoulli distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k` | [Statistics & ML](statistics-ml.md) |
| [`bernrnd`](../fn/bernrnd.html) | Random draws from the Bernoulli distribution | [Statistics & ML](statistics-ml.md) |
| [`bernstat`](../fn/bernstat.html) | Mean and variance of the Bernoulli distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`bessel`](../fn/bessel.html) | Returns a `Model` (kind `"filter"`, field `sos`) | [Signal processing](signal-processing.md) |
| [`besseli`](../fn/besseli.html) | Modified Bessel function of the first kind `I_nu(x)` of real order `nu` (`\|nu\| <= 1e6`) and real `x`, same argument shapes and methods as `besselj` (computed scaled by `e^-x` and unscaled.. | [Core maths](core-math.md) |
| [`besselj`](../fn/besselj.html) | Bessel function of the first kind `J_nu(x)` of real order `nu` and real argument `x`; `nu` and `x` are numbers or same-shape `Vec`/`Mat`s (a number pairs with every element) | [Core maths](core-math.md) |
| [`besselk`](../fn/besselk.html) | Modified Bessel function of the second kind `K_nu(x)` of real order `nu` (`\|nu\| <= 1e6`, `K_{-nu} = K_nu`) and `x > 0`, same argument shapes and methods as `besselj` (computed scaled by.. | [Core maths](core-math.md) |
| [`bessely`](../fn/bessely.html) | Bessel function of the second kind `Y_nu(x)` for real order `nu` (`\|nu\| <= 1e6`) and `x > 0`, same argument shapes, methods and accuracy as `besselj` (median 2e-16 and 99% within 1e-12.. | [Core maths](core-math.md) |
| [`beta`](../fn/beta.html) | The beta function `B(a, b) = Γ(a) Γ(b) / Γ(a + b)` for `a, b > 0`, elementwise (number, or same-shape `Vec`/`Mat`s) | [Core maths](core-math.md) |
| [`betacdf`](../fn/betacdf.html) | Beta cumulative distribution on `[0, 1]` -- the regularized incomplete beta function `I_x(a, b)` | [Statistics & ML](statistics-ml.md) |
| [`betafit`](../fn/betafit.html) | Maximum-likelihood fit: a result with the named parameters `a`, `b`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`betainc`](../fn/betainc.html) | Regularized incomplete beta function `I_x(a, b)` for `0 <= x <= 1`, `a, b > 0`: `betainc(x, 1, 1) = x` and `betainc(x, a, b) = 1 - betainc(1 - x, b, a)` | [Core maths](core-math.md) |
| [`betainv`](../fn/betainv.html) | Inverse of `betacdf`. Returns the same shape as `p`, in `[0, 1]` | [Statistics & ML](statistics-ml.md) |
| [`betapdf`](../fn/betapdf.html) | Beta probability density. Returns the same shape as `x` | [Statistics & ML](statistics-ml.md) |
| [`betarnd`](../fn/betarnd.html) | Random draws from the beta distribution | [Statistics & ML](statistics-ml.md) |
| [`betastat`](../fn/betastat.html) | Mean and variance of the beta distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`bin2dec`](../fn/bin2dec.html) | Reads a binary digit string as a number | [Collections & strings](collections-strings.md) |
| [`binary_dataset`](../fn/binary_dataset.html) | A dataset over files of fixed-size records, label byte(s) then pixel bytes (the CIFAR batch files); files are memory-mapped | [Statistics & ML](statistics-ml.md) |
| [`bincount`](../fn/bincount.html) | How often each of 0, 1, 2, ... occurs in `x`, at least `n` counts long | [Collections & strings](collections-strings.md) |
| [`binocdf`](../fn/binocdf.html) | Cumulative binomial distribution `P(X <= k)`, a step function of `floor(k)` | [Statistics & ML](statistics-ml.md) |
| [`binofit`](../fn/binofit.html) | Maximum-likelihood fit: a result with the named parameters `p`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`binoinv`](../fn/binoinv.html) | Inverse of `binocdf`: the smallest support point whose CDF reaches `q` (so `binoinv(binocdf(k, ...), ...)` is `k`), for `q` in `[0, 1]` (outside is an error) | [Statistics & ML](statistics-ml.md) |
| [`binomial`](../fn/binomial.html) | Exact binomial draws. `n_trials` (a positive integer) is how many trials each draw counts successes over; `p` (a number in `[0, 1]`) is the success probability of one trial; `rows` and.. | [Statistics & ML](statistics-ml.md) |
| [`binopdf`](../fn/binopdf.html) | Probability mass of the binomial distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k` | [Statistics & ML](statistics-ml.md) |
| [`binornd`](../fn/binornd.html) | Random draws from the binomial distribution | [Statistics & ML](statistics-ml.md) |
| [`binostat`](../fn/binostat.html) | Mean and variance of the binomial distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`bitand`](../fn/bitand.html) | Returns a `number`: the bitwise AND of `a` and `b` as 64-bit integers | [Collections & strings](collections-strings.md) |
| [`bitcmp`](../fn/bitcmp.html) | Returns a `number`: the bitwise complement (`!a`) as a 64-bit integer | [Collections & strings](collections-strings.md) |
| [`bitor`](../fn/bitor.html) | Returns a `number`: the bitwise OR | [Collections & strings](collections-strings.md) |
| [`bitshift`](../fn/bitshift.html) | Shifts an integer's bits left or right | [Collections & strings](collections-strings.md) |
| [`bitxor`](../fn/bitxor.html) | Returns a `number`: the bitwise XOR | [Collections & strings](collections-strings.md) |
| [`blackman`](../fn/blackman.html) | Returns a length-`n` real vector | [Signal processing](signal-processing.md) |
| [`blkdiag`](../fn/blkdiag.html) | The matrices along the diagonal of a larger one, zeros elsewhere: `blkdiag([1, 2; 3, 4], 5)` is `[1, 2, 0; 3, 4, 0; 0, 0, 5]` | [Core maths](core-math.md) |
| [`blob_stats`](../fn/blob_stats.html) | Per-region area, centroid and bounding box, from a labelled image (identical operation to `regionprops` above) | [Images](images.md) |
| [`block_process`](../fn/block_process.html) | Cuts `x` into consecutive blocks, calls `f` on each, and concatenates the results | [Signal processing](signal-processing.md) |
| [`blocks`](../fn/blocks.html) | Returns a list of blocks, so `for b in s.blocks(4096)` iterates it with the ordinary `for` loop | [Signal processing](signal-processing.md) |
| [`blur`](../fn/blur.html) | Applies a fixed 3x3 box-average blur kernel | [Images](images.md) |
| [`blur_backdrop`](../fn/blur_backdrop.html) | Figure-level (not per-panel) depth-of-field effect: `(x0,y0)`–`(x1,y1)` (numbers, fractions `0..1` of the whole rendered canvas) name the rectangle that stays sharp; everything else is.. | [Plotting](plotting.md) |
| [`bode`](../fn/bode.html) | Draws a complete two-panel Bode figure — magnitude in dB above, phase in degrees below, both against a log frequency axis — and returns `Nothing` | [Signal processing](signal-processing.md) |
| [`bode_magnitude`](../fn/bode_magnitude.html) | Magnitude half of a Bode plot: `20*log10(\|Z\|)` vs. log-scaled frequency | [Signal processing](signal-processing.md) |
| [`bode_phase`](../fn/bode_phase.html) | Phase half of a Bode plot: `arg(Z)` in degrees vs. log-scaled frequency | [Signal processing](signal-processing.md) |
| [`bootstrap`](../fn/bootstrap.html) | How sure is a number computed from data? Draws `n` samples of the rows of `x`, calls `f` for each, and gives `value`, the limits `low` and `high`, the standard `error` and the `bias` | [Statistics & ML](statistics-ml.md) |
| [`bootstrap_ci`](../fn/bootstrap_ci.html) | Percentile bootstrap interval of `"r2"`, `"rmse"` or `"mae"`, resampling the pairs `n` times (at least 100) | [Statistics & ML](statistics-ml.md) |
| [`box`](../fn/box.html) | Toggles the panel's bounding box | [Plotting](plotting.md) |
| [`boxplot`](../fn/boxplot.html) | One group per argument (each a Vec of numbers), placed at `x = 0, 1, 2, ...`; draws a Tukey five-number summary (min/Q1/median/Q3/max plus outliers) per group as a box-and-whisker | [Plotting](plotting.md) |
| [`brier`](../fn/brier.html) | Brier score of a two class forecast: the mean of `(probability of class 1 - label)^2`, 0 is best and 1 worst | [Statistics & ML](statistics-ml.md) |
| [`bubble`](../fn/bubble.html) | Scatter where marker radius encodes a third variable: `x`, `y`, `sizes` are equal-length numeric Vecs; the drawn radius is scaled from `sizes`'s own min/max | [Plotting](plotting.md) |
| [`builtins`](../fn/builtins.html) | Returns a `List` of strings: every name the engine answers to (hundreds of entries; the exact count grows as builtins are added) | [REPL & diagnostics](repl-diagnostics.md) |
| [`butter`](../fn/butter.html) | Returns a `Model` (kind `"filter"`, field `sos`) | [Signal processing](signal-processing.md) |
| [`buttord`](../fn/buttord.html) | Returns a record `{order, wn, kind}`: the lowest Butterworth order meeting the specification, the -3 dB frequency to design it with (Hz; a number, or `[low, high]`) and the band shape as.. | [Signal processing](signal-processing.md) |
| [`bvp`](../fn/bvp.html) | Solves the two-point boundary value problem `y' = f(x, y)` with boundary conditions `bc(y(a), y(b)) = 0` for `a = x[0]`, `b = x[end]` | [Signal processing](signal-processing.md) |
| [`bvp_eval`](../fn/bvp_eval.html) | Evaluates a `bvp` solution at the query point(s) `xq` (a number or a vector) with the cubic Hermite interpolant that the residual estimate is based on, so it is as accurate as the solution.. | [Signal processing](signal-processing.md) |
| [`bwareaopen`](../fn/bwareaopen.html) | Labels internally (8-connectivity, matching MATLAB's default) and zeroes out every blob whose pixel count is below `min_area` | [Images](images.md) |
| [`bwlabel`](../fn/bwlabel.html) | Connected-component labeling. Returns a `Model` (kind `"blobs"`) with fields `.labels` (a `Mat` of the same height/width as `binary_img`, integer label ids, background = 0), `.count` (a.. | [Images](images.md) |
| [`byte_stream`](../fn/byte_stream.html) | Makes an in-memory stream over `data` (a vector of bytes 0-255, or text), read with the same `read_*`, `peek_*`, `seek` and `eof` as a file | [File I/O](file-io.md) |
| [`bytes_read`](../fn/bytes_read.html) | Reads a file as a byte buffer (a vector of 0 to 255) without opening a handle | [File I/O](file-io.md) |
| [`bytes_write`](../fn/bytes_write.html) | Writes a byte buffer or a text (as UTF-8) to a file, replacing it, and returns the number of bytes written | [File I/O](file-io.md) |

## C

| | | |
|---|---|---|
| [`cache_clear`](../fn/cache_clear.html) | Empties a memoized function's cache | [Collections & strings](collections-strings.md) |
| [`cache_info`](../fn/cache_info.html) | Reports a memoized function's cache statistics | [Collections & strings](collections-strings.md) |
| [`calculate`](../fn/calculate.html) | Works out a sum that is given as text and returns its value | [Collections & strings](collections-strings.md) |
| [`calibrate`](../fn/calibrate.html) | Added in v0.2.4. Turns a raw `Signal` into a physically calibrated one, scaling the samples and stamping the resulting unit | [Signal processing](signal-processing.md) |
| [`cancel`](../fn/cancel.html) | Asks a worker from `spawn(...)` to stop, or removes a handler (`on ... as h`, `every ... as h`) for good and asks a running `worker=true` firing to stop | [Concurrency](concurrency.md) |
| [`cancelled`](../fn/cancelled.html) | True once `cancel(h)` was called on `h` | [Concurrency](concurrency.md) |
| [`capacitor`](../fn/capacitor.html) | `1/(jwC)` | [Signal processing](signal-processing.md) |
| [`capitalize`](../fn/capitalize.html) | Uppercases the first character, leaves the rest untouched | [Collections & strings](collections-strings.md) |
| [`capture`](../fn/capture.html) | Runs the named drawing function `"fn"` (string, a function you defined) into a scratch panel, passing along any further positional `args...`, and keeps what it drew as a value (a "layer") | [Plotting](plotting.md) |
| [`care`](../fn/care.html) | Returns `S`, the stabilising solution of the continuous algebraic Riccati equation `A'S + SA - S B R^-1 B' S + Q = 0`, with the arguments, method and errors of `lqr` | [Signal processing](signal-processing.md) |
| [`cartesian`](../fn/cartesian.html) | The Cartesian product of two or more lists/vectors as a `List` of rows, last argument varying fastest: `cartesian([1, 2], ["x", "y"])` is `([1,"x"], [1,"y"], [2,"x"], [2,"y"])` | [Collections & strings](collections-strings.md) |
| [`casefold`](../fn/casefold.html) | A lower case form of `s` for comparing texts without regard to case | [Collections & strings](collections-strings.md) |
| [`cast`](../fn/cast.html) | Returns a value of that kind. A conversion that is not defined is an error, not a best effort | [Collections & strings](collections-strings.md) |
| [`cat`](../fn/cat.html) | MATLAB-style concatenation: `dim` (a scalar, `1` or `2`) selects the axis, then the 2+ remaining arguments (same shape rules as `hstack`/`vstack`) are joined along it — `dim=1` vertical.. | [Core maths](core-math.md) |
| [`cbrt`](../fn/cbrt.html) | Real cube root, elementwise — unlike `x^(1/3)`, correctly handles a negative `x` (`cbrt(-8) = -2`, not `NaN`) | [Core maths](core-math.md) |
| [`cd`](../fn/cd.html) | Changes the working directory to `path` (a `Str`) for the whole process, so every later relative path in the script resolves from there | [File I/O](file-io.md) |
| [`ceil`](../fn/ceil.html) | Standard rounding functions, elementwise: `floor` toward negative infinity, `ceil` toward positive infinity, `round` to the nearest integer (half away from zero), or to `digits` decimals:.. | [Core maths](core-math.md) |
| [`channel`](../fn/channel.html) | Creates a new, empty channel. Returns a `Channel` handle (`type(ch) == "channel"`); cloning it shares the same underlying queue, not a separate copy | [Concurrency](concurrency.md) |
| [`channel_dropped`](../fn/channel_dropped.html) | How many messages a bounded channel has thrown away so far under `on_full="drop_oldest"` or `"drop_newest"`; `0` for a plain channel | [Concurrency](concurrency.md) |
| [`channel_len`](../fn/channel_len.html) | How many messages are queued right now on channel `ch`, without consuming any of them | [Concurrency](concurrency.md) |
| [`channel_recv`](../fn/channel_recv.html) | Blocks the calling thread until a value is available on channel `ch`, then pops and returns it (FIFO — oldest `channel_send`d value first) | [Concurrency](concurrency.md) |
| [`channel_send`](../fn/channel_send.html) | Pushes `value` (any value, any type) onto channel `ch`'s queue and wakes one waiting `channel_recv` | [Concurrency](concurrency.md) |
| [`channel_try_recv`](../fn/channel_try_recv.html) | Non-blocking counterpart to `channel_recv`: returns `none` (`Nothing`) immediately if nothing is queued on channel `ch` right now, instead of waiting; otherwise pops and returns the next.. | [Concurrency](concurrency.md) |
| [`chars`](../fn/chars.html) | Returns a `List` of one-character `Str`s | [Collections & strings](collections-strings.md) |
| [`cheb1ord`](../fn/cheb1ord.html) | Same arguments and record as `buttord`, for `cheby1(r.order, rp, r.kind, r.wn, fs)` | [Signal processing](signal-processing.md) |
| [`cheb2ord`](../fn/cheb2ord.html) | Same arguments and record as `buttord`, for `cheby2(r.order, rs, r.kind, r.wn, fs)` | [Signal processing](signal-processing.md) |
| [`chebdiff`](../fn/chebdiff.html) | Chebyshev spectral differentiation (the `cheb` of Trefethen's *Spectral Methods in MATLAB*) | [Signal processing](signal-processing.md) |
| [`cheby1`](../fn/cheby1.html) | Returns a `Model` (kind `"filter"`, field `sos`) | [Signal processing](signal-processing.md) |
| [`cheby2`](../fn/cheby2.html) | Returns a `Model` (kind `"filter"`, field `sos`) | [Signal processing](signal-processing.md) |
| [`check_grads`](../fn/check_grads.html) | Verifies the analytic reverse-mode gradient of scalar-valued `f` at `x` against central finite differences of `f` itself — an independent route to the same number, which is the point: a.. | [REPL & diagnostics](repl-diagnostics.md) |
| [`checkpoint`](../fn/checkpoint.html) | Stores module variables and the state of timers and `on` handlers | [File I/O](file-io.md) |
| [`chi2cdf`](../fn/chi2cdf.html) | Chi-square cumulative distribution `P(X <= x)` at `x` (a number or vector, elementwise) with `k` degrees of freedom | [Statistics & ML](statistics-ml.md) |
| [`chi2inv`](../fn/chi2inv.html) | Inverse of `chi2cdf`: the chi-square critical value with `k` degrees of freedom, `chi2inv(0.95, 1)` = 3.841 | [Statistics & ML](statistics-ml.md) |
| [`chi2pdf`](../fn/chi2pdf.html) | Chi-square probability density at `x` (a number or vector, elementwise) with `k` degrees of freedom (a positive number), computed in log space so it survives modest `k` without overflowing | [Statistics & ML](statistics-ml.md) |
| [`chi2rnd`](../fn/chi2rnd.html) | Random draws from the chi-square distribution | [Statistics & ML](statistics-ml.md) |
| [`chi2stat`](../fn/chi2stat.html) | Mean and variance of the chi-square distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`chi2test`](../fn/chi2test.html) | Chi-square test of counts. A matrix or table: do its rows and columns depend on each other? A vector: does it fit `expected` (counts, or shares that sum to 1; without it all the same)?.. | [Statistics & ML](statistics-ml.md) |
| [`chirp`](../fn/chirp.html) | Identical to `sweep` above — same four positional arguments (start frequency, end frequency, sample rate, sample count) and the same `method=` (string, `"linear"` default or.. | [Plotting](plotting.md) |
| [`chisquare`](../fn/chisquare.html) | Draws from the chi-square distribution with `k` degrees of freedom (a positive integer), same `rows`/`cols`/`seed=` shape as `rand` | [Statistics & ML](statistics-ml.md) |
| [`choice`](../fn/choice.html) | One element of `x` by chance, or `k` of them | [Statistics & ML](statistics-ml.md) |
| [`chol`](../fn/chol.html) | Lower-triangular Cholesky factor `L` of `A = L·Lᵀ`, where `A` is a symmetric positive-definite `n×n` `Mat`; errors clearly if `A` isn't positive-definite | [Core maths](core-math.md) |
| [`chr`](../fn/chr.html) | Returns a one-character `Str` from `chr`, and a `number` — the code point — from `ord` | [Collections & strings](collections-strings.md) |
| [`circle`](../fn/circle.html) | Draws a circle centered at `(cx, cy)` (numbers, data units) with radius `r` (number, data units) | [Plotting](plotting.md) |
| [`circshift`](../fn/circshift.html) | Moves every element `k` places on; the last ones come to the front: `roll([1, 2, 3, 4], 1)` is `[4, 1, 2, 3]`, a negative `k` moves the other way | [Collections & strings](collections-strings.md) |
| [`circuit`](../fn/circuit.html) | Builds a circuit from a spec string and a flat parameter vector | [Signal processing](signal-processing.md) |
| [`circuit_fit`](../fn/circuit_fit.html) | Nonlinear least-squares fit of a circuit's parameters to measured impedance | [Signal processing](signal-processing.md) |
| [`circuit_impedance`](../fn/circuit_impedance.html) | Complex impedance of the circuit written as a spec string, such as `"R-p(R,C)"`, at the frequencies `freqs` in Hz with the parameters in the order of the spec | [Signal processing](signal-processing.md) |
| [`clahe`](../fn/clahe.html) | Contrast-Limited Adaptive Histogram Equalization: `imequalize`'s tile-based local counterpart, with a clipped per-tile histogram (clip threshold `clip_limit * tile_pixel_count / 256`) and —.. | [Images](images.md) |
| [`clamp`](../fn/clamp.html) | Elementwise clamp of `x` (a scalar, `Vec`, or `Mat`/`Signal`) into `[lo, hi]` | [Core maths](core-math.md) |
| [`classification_report`](../fn/classification_report.html) | A table with one row per class (every class in either vector, sorted) and columns `class`, `precision`, `recall`, `f1`, `support` (rows of `y_true` in that class) | [Statistics & ML](statistics-ml.md) |
| [`clear_bit`](../fn/clear_bit.html) | A copy of the byte buffer with bit `i` set to 0, numbered as in `get_bit` | [Collections & strings](collections-strings.md) |
| [`clip`](../fn/clip.html) | Elementwise clamp of `x` (a scalar, `Vec`, or `Mat`/`Signal`) into `[lo, hi]` | [Core maths](core-math.md) |
| [`close`](../fn/close.html) | Flushes and releases a file handle | [File I/O](file-io.md) |
| [`cm`](../fn/cm.html) | Length units as functions for `figure_size(mm(180), mm(120))`, converting a scalar `v` (millimetres/centimetres/inches/points as named) to the figure's own coordinate space — a tenth of a.. | [Core maths](core-math.md) |
| [`cmyk`](../fn/cmyk.html) | Builds a colour from the printer's subtractive space: cyan `c`, magenta `m`, yellow `y`, key/black `k`, each a number 0–1 | [Plotting](plotting.md) |
| [`codepoints`](../fn/codepoints.html) | The Unicode code point of every character of `s`, as a vector | [Collections & strings](collections-strings.md) |
| [`coherence`](../fn/coherence.html) | Returns a single number: the largest inner product between any two different normalised columns of `A` | [Noise](noise.md) |
| [`colnames`](../fn/colnames.html) | Returns a `List` of its column names, in column order: `colnames(table(a=[1,2], b=[3,4]))` is `("a", "b")` | [Collections & strings](collections-strings.md) |
| [`colorbar`](../fn/colorbar.html) | Accepted, with or without a `[extend=]`-style argument in the function form (so MATLAB-style scripts parse) but currently a documented no-op in both forms — no colorbar is actually drawn | [Plotting](plotting.md) |
| [`colormap`](../fn/colormap.html) | Sets the current panel's categorical/sequential palette to `name` (string — see the Markers & Styling reference below for the full list) | [Plotting](plotting.md) |
| [`cols`](../fn/cols.html) | Row / column count of `A`. On a `Vec` (shape `(n, 1)`), a `Mat`/`Signal` (shape `(r, c)`), or a bare scalar (shape `(1, 1)`), returns the corresponding dimension as a scalar `Num` | [Core maths](core-math.md) |
| [`combinations`](../fn/combinations.html) | All `k`-element subsets of `xs` as a `List` of rows, in lexicographic order of input position: `combinations([1, 2, 3, 4], 2)` is `([1,2], [1,3], [1,4], [2,3], [2,4], [3,4])` | [Collections & strings](collections-strings.md) |
| [`combinatorics_limit`](../fn/combinatorics_limit.html) | With no argument, returns the current default result-count limit of `permutations`/`combinations`/`powerset`/`cartesian` (10000000 unless changed) | [Collections & strings](collections-strings.md) |
| [`compare`](../fn/compare.html) | Returns a `number`: −1, 0 or 1, so it can drive a sort directly | [Collections & strings](collections-strings.md) |
| [`compare_groups`](../fn/compare_groups.html) | Which groups differ: a table with a row for each pair, with the difference of the means, its confidence limits and a `p` that allows for the number of pairs | [Statistics & ML](statistics-ml.md) |
| [`compile`](../fn/compile.html) | Attaches an optimizer Record (from `sgd`/`adam`/etc., default `adam()`) and a loss name string (`"mse"` or `"cross_entropy"`, default `"mse"`) to an `input(n) \|> dense(...) \|> ...`.. | [Statistics & ML](statistics-ml.md) |
| [`complex`](../fn/complex.html) | Returns a `Complex`. `3 + 4j` is the literal form; this is for computed components | [Collections & strings](collections-strings.md) |
| [`compose`](../fn/compose.html) | Returns a function value applying the LAST function first, as in maths: `compose(f, g)(x)` is `f(g(x))` | [Collections & strings](collections-strings.md) |
| [`compress_bytes`](../fn/compress_bytes.html) | The same for all five codecs: `"gzip"`, `"bzip2"`, `"xz"`, `"zstd"`, `"brotli"` (short names `gz`, `bz2`, `zst`, `br` work) | [File I/O](file-io.md) |
| [`cond`](../fn/cond.html) | The 2-norm condition number of `A` (an `r×c` `Mat` or `CMat`) — the ratio of its largest to smallest singular value | [Core maths](core-math.md) |
| [`conformal`](../fn/conformal.html) | Half width `q` of a split conformal prediction interval `prediction ± q`, from errors on data that the model was not fitted on | [Statistics & ML](statistics-ml.md) |
| [`confusion_matrix`](../fn/confusion_matrix.html) | Draws a confusion-matrix heatmap comparing a length-`N` vector of true labels `actual` against a length-`N` vector of predicted labels `predicted`, over an optional integer `n_classes`.. | [Statistics & ML](statistics-ml.md) |
| [`conj`](../fn/conj.html) | Complex conjugate (negates the imaginary part); passes a real `x` through unchanged | [Core maths](core-math.md) |
| [`contains`](../fn/contains.html) | Returns a `bool`: membership test via structural equality | [Collections & strings](collections-strings.md) |
| [`contour`](../fn/contour.html) | Iso-lines through scalar field `Z` (a Mat with `len(y)` rows and `len(x)` columns) over axis vectors `x`, `y` (Vecs of numbers); `contourf` fills the bands between levels instead of only.. | [Plotting](plotting.md) |
| [`contourf`](../fn/contourf.html) | Iso-lines through scalar field `Z` (a Mat with `len(y)` rows and `len(x)` columns) over axis vectors `x`, `y` (Vecs of numbers); `contourf` fills the bands between levels instead of only.. | [Plotting](plotting.md) |
| [`conv`](../fn/conv.html) | Returns a vector of the length implied by `mode` | [Signal processing](signal-processing.md) |
| [`conv1d`](../fn/conv1d.html) | Slides a length-`K` learnable `kernel` vector over a length-`N` signal `x`, one position at a time and without padding | [Statistics & ML](statistics-ml.md) |
| [`conv2d`](../fn/conv2d.html) | Slides a `(Kh, Kw)` learnable `kernel` matrix over an `(H, W)` image matrix `x`, moving `stride` positions at a time (integer, default 1) with `padding` — `"valid"` (no padding) or `"same"`.. | [Statistics & ML](statistics-ml.md) |
| [`conv_layer`](../fn/conv_layer.html) | 2-D convolution over an image sample; `padding` is `"same"` (default), `"valid"` or a number, `activation` defaults to `"relu"` | [Statistics & ML](statistics-ml.md) |
| [`convert_unit`](../fn/convert_unit.html) | Added in v0.2.4. Rescales the samples into another unit of the same physical quantity and moves the unit tag with them, so the two cannot disagree; a calibration's dB reference is.. | [Signal processing](signal-processing.md) |
| [`copy_file`](../fn/copy_file.html) | Copies `src` to `dst`, leaving the original in place | [File I/O](file-io.md) |
| [`corr`](../fn/corr.html) | Correlation between two length-`N` numeric vectors `x` and `y`: `"pearson"` for a straight line, `"spearman"` or `"kendall"` for "the more, the more" along any curve | [Statistics & ML](statistics-ml.md) |
| [`corr_heatmap`](../fn/corr_heatmap.html) | Computes the pairwise Pearson correlation of Table `t`'s numeric columns | [Plotting](plotting.md) |
| [`corr_test`](../fn/corr_test.html) | Is there a correlation at all? `method` is `"pearson"` (a straight line; also gives the limits `low` and `high`), `"spearman"` or `"kendall"` (any rising or falling curve) | [Statistics & ML](statistics-ml.md) |
| [`corrcoef`](../fn/corrcoef.html) | Called on an `N`-row, `D`-column matrix or table `M`, returns the full `(D, D)` matrix of pairwise Pearson correlations between its columns | [Statistics & ML](statistics-ml.md) |
| [`corrmat`](../fn/corrmat.html) | Computes the pairwise Pearson correlation of Table `t`'s numeric columns | [Plotting](plotting.md) |
| [`corrplot`](../fn/corrplot.html) | Computes the pairwise Pearson correlation of Table `t`'s numeric columns | [Plotting](plotting.md) |
| [`cos`](../fn/cos.html) | Standard trigonometric functions, computed elementwise | [Core maths](core-math.md) |
| [`cosh`](../fn/cosh.html) | Hyperbolic sine/cosine/tangent, elementwise | [Core maths](core-math.md) |
| [`coth`](../fn/coth.html) | The other three hyperbolics: `coth(x) = cosh(x)/sinh(x)`, `sech(x) = 1/cosh(x)`, `csch(x) = 1/sinh(x)` | [Core maths](core-math.md) |
| [`count`](../fn/count.html) | Returns a `number`: how many non-overlapping times `sub` occurs in `s` (non-overlapping so it agrees with `replace`) | [Collections & strings](collections-strings.md) |
| [`cov`](../fn/cov.html) | Sample covariance between two length-`N` numeric vectors `x` and `y`, `N-1` denominator — the same convention `var` and `std` use | [Statistics & ML](statistics-ml.md) |
| [`coverage`](../fn/coverage.html) | The fraction of values with `lower <= actual <= upper`, both ends included, to check a stated interval | [Statistics & ML](statistics-ml.md) |
| [`cpe`](../fn/cpe.html) | `1/(Q (jw)^n)` — constant-phase element | [Signal processing](signal-processing.md) |
| [`cqt`](../fn/cqt.html) | Constant-Q transform: log-spaced bins sharing one `Q = f/bandwidth`, so a musical interval spans the same number of bins at every pitch | [Signal processing](signal-processing.md) |
| [`crc`](../fn/crc.html) | Textbook unreflected, zero-initialized polynomial division: the message is shifted left by the CRC width and divided mod 2 | [Signal processing](signal-processing.md) |
| [`crc32`](../fn/crc32.html) | Returns the standard CRC-32 (IEEE 802.3, reflected, initial value and final XOR `0xFFFFFFFF`) as a number: `crc32("123456789")` is `3421780262`, i.e. `0xCBF43926` | [Collections & strings](collections-strings.md) |
| [`crc_check`](../fn/crc_check.html) | Divides the whole codeword and reports whether the remainder is all zeros | [Signal processing](signal-processing.md) |
| [`crc_value`](../fn/crc_value.html) | The check value `read_frame(..., crc=kind)` expects for `bytes` (a byte vector or text): a number | [Concurrency](concurrency.md) |
| [`create_file`](../fn/create_file.html) | `make_file` with a collision policy: `"error"` (default) refuses if `path` already exists, `"overwrite"` truncates it like `make_file` does unconditionally, `"skip"` does nothing and.. | [File I/O](file-io.md) |
| [`created_at`](../fn/created_at.html) | When the file or folder was created, in seconds since 1970-01-01 UTC with a fraction | [File I/O](file-io.md) |
| [`crest_factor`](../fn/crest_factor.html) | `peak(x) / rms(x)`, a dimensionless ratio (a sine wave's is `sqrt(2)` ≈ 1.414) — the same quantity `sinad_estimate(bits, crest_factor)` takes as its second argument | [Core maths](core-math.md) |
| [`crop`](../fn/crop.html) | Extracts that sub-rectangle. Returns a new `Image` of exactly `width` x `height` pixels | [Images](images.md) |
| [`cross`](../fn/cross.html) | Cross product of two 3-element vectors, returned as a `Vec`: `cross([1, 0, 0], [0, 1, 0])` is `[0, 0, 1]` | [Core maths](core-math.md) |
| [`cross_val`](../fn/cross_val.html) | k-fold cross-validation of anything that fits a model | [Statistics & ML](statistics-ml.md) |
| [`crosstab`](../fn/crosstab.html) | How often each pair occurs: a table with a row for each value of `a` and a column for each value of `b` | [Statistics & ML](statistics-ml.md) |
| [`cs_guarantee`](../fn/cs_guarantee.html) | Returns a single number: the largest sparsity level that the matrix's coherence alone can *prove* recoverable | [Noise](noise.md) |
| [`cs_recover`](../fn/cs_recover.html) | Compressed-sensing reconstruction of a sparse vector `x` from an M×N sensing matrix `A` and a length-M measurement vector `y` | [Noise](noise.md) |
| [`csch`](../fn/csch.html) | The other three hyperbolics: `coth(x) = cosh(x)/sinh(x)`, `sech(x) = 1/cosh(x)`, `csch(x) = 1/sinh(x)` | [Core maths](core-math.md) |
| [`csd`](../fn/csd.html) | Returns a length-`nperseg/2 + 1` complex vector (`CVec`), the one-sided cross-spectral density `Pxy` — Welch's method, sharing `welch`'s own framing/windowing/averaging exactly, so it lines.. | [Signal processing](signal-processing.md) |
| [`csv2json`](../fn/csv2json.html) | Not `jsonify(parse_csv(str))` — it emits a plain JSON array of one flat `{"col": value, ...}` object per row (the natural shape for feeding to another JSON-consuming tool), rather than.. | [File I/O](file-io.md) |
| [`csv2xml`](../fn/csv2xml.html) | `str` (string, CSV text) is converted to XML: exactly `xmlify(parse_csv(str))`, with the options of `parse_csv`. Returns a string | [File I/O](file-io.md) |
| [`csvify`](../fn/csvify.html) | Converts `table` (Table) to CSV text — exactly `write_csv`'s own formatting (`Table::to_csv`), just returned as a string instead of written to a file | [File I/O](file-io.md) |
| [`ctranspose`](../fn/ctranspose.html) | Conjugate transpose (Hermitian): transpose plus elementwise complex conjugation | [Core maths](core-math.md) |
| [`cubic_hermite`](../fn/cubic_hermite.html) | Returns a callable (see `pchip`): the piecewise cubic that passes through `(x, y)` with the slope `dydx` at every point, all three vectors the same length | [Signal processing](signal-processing.md) |
| [`cubic_spline`](../fn/cubic_spline.html) | Returns a callable (see `pchip`): the cubic spline through the points with continuous value, slope and curvature | [Signal processing](signal-processing.md) |
| [`cummax`](../fn/cummax.html) | The largest (smallest) value so far, same length as `x`: `cummax([1, 3, 2, 5])` is `[1, 3, 3, 5]` | [Collections & strings](collections-strings.md) |
| [`cummin`](../fn/cummin.html) | The largest (smallest) value so far, same length as `x`: `cummax([1, 3, 2, 5])` is `[1, 3, 3, 5]` | [Collections & strings](collections-strings.md) |
| [`cumprod`](../fn/cumprod.html) | Running product, same type/length as `x` (`cumprod([1, 2, 3, 4])` is `[1, 2, 6, 24]`); a `Signal` stays a `Signal`; a `Mat` is read column-major and comes back as a `Vec`, exactly like.. | [Core maths](core-math.md) |
| [`cumsum`](../fn/cumsum.html) | Returns the running sum, same type/length as `x`; a `Signal` input stays a `Signal` with the same `Fs` | [Collections & strings](collections-strings.md) |
| [`cumtrapz`](../fn/cumtrapz.html) | Running trapezoid integral: the result has the shape of `y`, starts at 0, and its last element equals `trapz` | [Signal processing](signal-processing.md) |
| [`cur_dir`](../fn/cur_dir.html) | `cur_dir` says what it gives back and `pwd` is what anyone who has used a shell types first, so both spellings exist rather than one being renamed out from under existing scripts | [File I/O](file-io.md) |
| [`curve_fit`](../fn/curve_fit.html) | Returns a `Model` (kind `"curve_fit"`) with fields `params` (a length-P vector), `cost` (a number, residual sum of squares), `converged` (a boolean) | [Signal processing](signal-processing.md) |
| [`cut`](../fn/cut.html) | Returns a new `Signal` at the SAME `Fs`, shorter than `sig` | [Signal processing](signal-processing.md) |
| [`cv_stability`](../fn/cv_stability.html) | Repeats cross-validation `n_repeats` times (integer, default 10) with `cv_folds` folds each (integer, default 5) on an `N`-row `X` and length-`N` `y`, reshuffling between repeats | [Statistics & ML](statistics-ml.md) |
| [`cwt`](../fn/cwt.html) | Continuous wavelet transform: one column per input sample, with no framing and no decimation — unlike `dwt`, which halves its length at every level and visits only dyadic scales | [Signal processing](signal-processing.md) |

## D

| | | |
|---|---|---|
| [`daily_profile`](../fn/daily_profile.html) | Returns a length-7 real vector, one bin per day-of-week -- so a weekday-against-weekend difference separates out | [Signal processing](signal-processing.md) |
| [`dataset_batch`](../fn/dataset_batch.html) | Decodes some samples of a dataset into a Record with `X` and `y` | [Statistics & ML](statistics-ml.md) |
| [`db`](../fn/db.html) | Alias of `mag2db(x)` above (`20*log10(x)`, amplitude convention) — the bare SciPy/general-DSP-flavored spelling | [Signal processing](signal-processing.md) |
| [`db2mag`](../fn/db2mag.html) | Returns the same shape: `10^(db/20)` — inverse of `mag2db` | [Signal processing](signal-processing.md) |
| [`db2pow`](../fn/db2pow.html) | Returns the same shape: `10^(db/10)` — inverse of `pow2db`/`db_power` | [Signal processing](signal-processing.md) |
| [`db_power`](../fn/db_power.html) | Alias of `pow2db(x)` above (`10*log10(x)`, power convention) — the bare SciPy/general-DSP-flavored spelling | [Signal processing](signal-processing.md) |
| [`dbfs`](../fn/dbfs.html) | Peak level relative to full scale: `20*log10(peak(abs(x)) / full_scale)` | [Core maths](core-math.md) |
| [`dbscan`](../fn/dbscan.html) | Density-based clustering on an `N`-row, `D`-column data matrix `X`: a number `eps` (the neighbourhood radius, in `X`'s own units) and an integer `min_samples` (the minimum neighbourhood.. | [Statistics & ML](statistics-ml.md) |
| [`dct`](../fn/dct.html) | Returns a length-N real vector | [Signal processing](signal-processing.md) |
| [`dec2bin`](../fn/dec2bin.html) | Returns a `Str` of `0`/`1` digits, no prefix | [Collections & strings](collections-strings.md) |
| [`dec2hex`](../fn/dec2hex.html) | Returns a `Str`: uppercase hex digits, no prefix | [Collections & strings](collections-strings.md) |
| [`decode_can`](../fn/decode_can.html) | Added in v0.3.0. `bus`: one `Digital` value — the differential pair has already been resolved to a logic level by the transceiver or by the scope's own threshold | [Signal processing](signal-processing.md) |
| [`decode_i2c`](../fn/decode_i2c.html) | Added in v0.3.0. `scl`, `sda`: two `Digital` values from `to_digital`, clock first, data second — I2C framing is defined by SDA moving while SCL is held high, so neither wire decodes alone.. | [Signal processing](signal-processing.md) |
| [`decode_spi`](../fn/decode_spi.html) | Decodes clocked SPI traffic into bytes, sampling each data line at whichever clock edge CPOL and CPHA select | [Signal processing](signal-processing.md) |
| [`decode_uart`](../fn/decode_uart.html) | Decodes asynchronous serial frames into bytes at a stated bit rate | [Signal processing](signal-processing.md) |
| [`decompress_bytes`](../fn/decompress_bytes.html) | The same for all five codecs: `"gzip"`, `"bzip2"`, `"xz"`, `"zstd"`, `"brotli"` (short names `gz`, `bz2`, `zst`, `br` work) | [File I/O](file-io.md) |
| [`deconv`](../fn/deconv.html) | Polynomial long division of the real coefficient `Vec` `b` by `a` (highest power first, the inverse of `conv`): returns the record `{q, r}` with `conv(a, q) + r == b` | [Statistics & ML](statistics-ml.md) |
| [`dedent`](../fn/dedent.html) | Removes the leading spaces and tabs that all lines of `s` share | [Collections & strings](collections-strings.md) |
| [`deg2rad`](../fn/deg2rad.html) | Degrees to radians and back, element by element | [Core maths](core-math.md) |
| [`delay`](../fn/delay.html) | Returns the SAME length as `x`, shifted later by `n` with the vacated head zero-filled and whatever runs off the end dropped | [Signal processing](signal-processing.md) |
| [`delta_e`](../fn/delta_e.html) | Compares colours `a` and `b` (each any accepted colour string) in CIE76 Lab space and returns a single number: the perceptual distance | [Plotting](plotting.md) |
| [`dendrogram`](../fn/dendrogram.html) | Draws that tree; `dendrogram(linkage(X))` draws one made before | [Statistics & ML](statistics-ml.md) |
| [`denoise`](../fn/denoise.html) | One of four named filters, with the output the building block gives (a `Signal` stays a `Signal`): `"savgol"` (the default) is `savgol(x, window, order)` with `window=11`, `order=3`;.. | [Signal processing](signal-processing.md) |
| [`dense`](../fn/dense.html) | One fully-connected layer on an `N`-row, `D`-column input matrix `x`, a `(D, H)` weight matrix `w`, and a length-`H` bias vector `b`: computes `x * w + b`, broadcasting `b` over every row | [Statistics & ML](statistics-ml.md) |
| [`dense_layer`](../fn/dense_layer.html) | Builds one unfitted dense-layer spec: `in_dim`/`out_dim` (positive integers) the layer's input and output widths, `activation` a string: `"none"` (default, a bare affine layer), `"relu"`,.. | [Statistics & ML](statistics-ml.md) |
| [`describe`](../fn/describe.html) | Pandas-style `describe()`: returns a `Table` with one row per summary statistic (`count`, `mean`, `std`, `min`, `25%`, `50%`, `75%`, `max`) and one column per NUMERIC column of `df` (text.. | [Collections & strings](collections-strings.md) |
| [`det`](../fn/det.html) | Determinant of a square `Mat` or `CMat`, via LU decomposition | [Core maths](core-math.md) |
| [`detect_saturation`](../fn/detect_saturation.html) | Has `x` hit the rails of an `adc_bits`-bit converter: the clipping question for a converter whose range is *known* rather than inferred, so no flat run is required and a single sample.. | [Signal processing](signal-processing.md) |
| [`detrend`](../fn/detrend.html) | Subtracts a least-squares polynomial trend from `x`, a length-N number vector | [Noise](noise.md) |
| [`device_used`](../fn/device_used.html) | Returns a struct-like value with two fields: `.device` (a string, e.g. `"cpu"` or a GPU device name) and `.gpu_dispatches` (a number, the count of operations actually dispatched to the GPU) | [REPL & diagnostics](repl-diagnostics.md) |
| [`dft`](../fn/dft.html) | Returns a length-N `CVec`. The direct, textbook O(n²) transform, kept as an independent reference implementation to validate `fft` against and as the definitional basis `goertzel`.. | [Signal processing](signal-processing.md) |
| [`diag`](../fn/diag.html) | Overloaded on argument type: `diag(M)`, where `M` is an `r×c` `Mat`, returns its main diagonal as a length-`min(r,c)` `Vec`; `diag(v)`, where `v` is a length-`n` `Vec` (or scalar/other.. | [Core maths](core-math.md) |
| [`diagram_pipeline`](../fn/diagram_pipeline.html) | Renders a `\|>` pipe chain as a left-to-right chain of labeled boxes, one per stage | [Plotting](plotting.md) |
| [`dict`](../fn/dict.html) | With named arguments: the names are the keys (*since v0.4.52*) | [Collections & strings](collections-strings.md) |
| [`diff`](../fn/diff.html) | Returns the first difference (`x[i+1] - x[i]`), length N-1, same base type as `x`; a `Signal` input stays a `Signal` with the same `Fs` | [Collections & strings](collections-strings.md) |
| [`diff_lines`](../fn/diff_lines.html) | A line diff of two texts. `a` and `b` are each a `List` of strings, or one string that is split into lines (CRLF or LF) | [Collections & strings](collections-strings.md) |
| [`dir`](../fn/dir.html) | The bare names inside `path` (a `Str`), sorted — `"a.qu"`, not `"tools/a.qu"` | [File I/O](file-io.md) |
| [`dir_exists`](../fn/dir_exists.html) | Whether `path` (a `Str`) exists and is a regular file / a directory | [File I/O](file-io.md) |
| [`disk`](../fn/disk.html) | Builds a disk-shaped structuring-element mask `Image`: a `(2*radius+1) x (2*radius+1)` binary mask, foreground wherever `dx*dx + dy*dy <= radius*radius` relative to its own center pixel | [Images](images.md) |
| [`disp`](../fn/disp.html) | Writes its arguments, space-separated, and a newline, to stdout | [Collections & strings](collections-strings.md) |
| [`distances`](../fn/distances.html) | The distance of each row of `X` from each row of `Y`, without `Y` from the other rows of `X` | [Statistics & ML](statistics-ml.md) |
| [`distinct`](../fn/distinct.html) | Returns the same type: the unique values, in the order they first appear — which `unique` does not promise, since it sorts | [Collections & strings](collections-strings.md) |
| [`distort`](../fn/distort.html) | Put the signal through a nonlinearity: `clip`, `soft`, `crossover`, `harmonic`, `quantize` | [Noise](noise.md) |
| [`div`](../fn/div.html) | The operators as named functions, so an operation can be passed where a name is what you can pass | [Core maths](core-math.md) |
| [`dominant_frequency`](../fn/dominant_frequency.html) | Returns a single number: the frequency of the largest non-DC bin in `x`'s one-sided spectrum, accurate to the bin's own resolution `fs/N` | [Signal processing](signal-processing.md) |
| [`donut`](../fn/donut.html) | Pie chart with a hollow center | [Plotting](plotting.md) |
| [`dot`](../fn/dot.html) | Dot product of two equal-length vectors `a`, `b` (each a `Vec`; a length mismatch errors) | [Core maths](core-math.md) |
| [`double_buffer`](../fn/double_buffer.html) | Returns a `double_buffer` handle; front AND back both start equal to `initial` | [Collections & strings](collections-strings.md) |
| [`downsample`](../fn/downsample.html) | Lowers the sample rate by an integer factor, anti-aliasing first: applies a lowpass at the new Nyquist (`fs/(2*M)`, at the input rate) and only then keeps every `M`th sample | [Signal processing](signal-processing.md) |
| [`dqn`](../fn/dqn.html) | Deep Q-network: replayed past steps, a target network and double Q-learning | [Statistics & ML](statistics-ml.md) |
| [`draw_arrow`](../fn/draw_arrow.html) | A zero-length shaft draws only the (single-point) shaft, with no head, since it has no defined direction | [Images](images.md) |
| [`draw_circle`](../fn/draw_circle.html) | `filled=true` fills the digital disk (every pixel with `dx^2+dy^2 <= radius^2`); `filled=false` (default) strokes the boundary using the textbook midpoint (Bresenham) circle algorithm at.. | [Images](images.md) |
| [`draw_line`](../fn/draw_line.html) | Returns a new `Image`, same dimensions as `img` | [Images](images.md) |
| [`draw_rect`](../fn/draw_rect.html) | `filled=true` paints the whole interior (`thickness` is ignored — a fill has no stroke width); `filled=false` (default) strokes the four edges with the given `thickness` | [Images](images.md) |
| [`draw_scale_bar`](../fn/draw_scale_bar.html) | Draws a horizontal bar whose PIXEL length is `length_physical / pixel_size`, rounded to the nearest pixel — with the `pixel_size=` and `unit=` of `image.regions` | [Images](images.md) |
| [`drop`](../fn/drop.html) | Returns the same type as `xs`: the first `n` elements (`take`) or everything after them (`drop`) | [Collections & strings](collections-strings.md) |
| [`drop_row`](../fn/drop_row.html) | Returns a `Table` without those rows, by position | [Collections & strings](collections-strings.md) |
| [`dropna`](../fn/dropna.html) | Without the rows that have a missing cell (`nan`, or an empty text), in any column or in those named | [Collections & strings](collections-strings.md) |
| [`dropout`](../fn/dropout.html) | Zeroes a random share of the entries of `x` (a vector or matrix of any shape) at probability `rate` (a number in `[0, 1)`), and scales the surviving entries up by `1 / (1 - rate)`, so the.. | [Statistics & ML](statistics-ml.md) |
| [`dropout_layer`](../fn/dropout_layer.html) | Builds one unfitted dropout-layer spec for use inside a `sequential` stack: `rate` a number in `[0, 1)`, the fraction of activations to zero during training | [Statistics & ML](statistics-ml.md) |
| [`duration`](../fn/duration.html) | The length of a `Signal` in seconds, its number of samples divided by its sample rate: 10 samples at 100 Hz give 0.1 | [Signal processing](signal-processing.md) |
| [`duty_cycle`](../fn/duty_cycle.html) | Returns a single number: mean high time over mean period, as a fraction in `[0, 1]`, not a percentage — multiply by 100 for the figure a scope's front panel shows | [Signal processing](signal-processing.md) |
| [`dwt`](../fn/dwt.html) | Returns a `(2, N/2)` matrix — row 0 is the approximation band, row 1 is the detail band (Qu has no multi-return) | [Signal processing](signal-processing.md) |

## E

| | | |
|---|---|---|
| [`ecdf`](../fn/ecdf.html) | Empirical cumulative distribution, one staircase per argument | [Plotting](plotting.md) |
| [`echo`](../fn/echo.html) | Writes its arguments, space-separated, and a newline, to stdout | [Collections & strings](collections-strings.md) |
| [`eda`](../fn/eda.html) | One-call exploratory overview: a correlation heatmap in the first grid cell, plus one histogram per numeric column in the remaining cells, auto-gridded (`ceil(sqrt(n))` columns for `n`.. | [Plotting](plotting.md) |
| [`edge_detect`](../fn/edge_detect.html) | Applies a fixed 3x3 discrete Laplacian edge filter, highlighting intensity discontinuities | [Images](images.md) |
| [`edges`](../fn/edges.html) | Same `hysteresis` as `find_edges`, same return shape (a `Model`, kind `"edges"`, with `indices`/`directions`/`positions`/`rising`/`falling`/`count`) — `d.edges()` is `find_edges(x,.. | [Signal processing](signal-processing.md) |
| [`eig`](../fn/eig.html) | Eigenvalues (and, for symmetric `A`, real eigenvectors) of a square `n×n` `Mat` `A` | [Core maths](core-math.md) |
| [`elapsed`](../fn/elapsed.html) | Returns a number: elapsed seconds so far | [REPL & diagnostics](repl-diagnostics.md) |
| [`elastic_net_model`](../fn/elastic_net_model.html) | Lasso and ridge combined: minimises `1/(2N)*‖y - b - X w‖² + alpha*l1_ratio*‖w‖₁ + alpha*(1 - l1_ratio)/2*‖w‖²` (scikit-learn's `ElasticNet`) | [Statistics & ML](statistics-ml.md) |
| [`elediv`](../fn/elediv.html) | The `.*`, `./` and `.^` family: always elementwise, whatever the shapes | [Core maths](core-math.md) |
| [`elemul`](../fn/elemul.html) | The `.*`, `./` and `.^` family: always elementwise, whatever the shapes | [Core maths](core-math.md) |
| [`elepow`](../fn/elepow.html) | The `.*`, `./` and `.^` family: always elementwise, whatever the shapes | [Core maths](core-math.md) |
| [`ellip`](../fn/ellip.html) | Returns a `Model` (kind `"filter"`, field `sos`) | [Signal processing](signal-processing.md) |
| [`ellipke`](../fn/ellipke.html) | Complete elliptic integrals of the first and second kind with parameter `m = k²`, returned as a record `{K, E}` shaped like `m` (number, `Vec` or `Mat`): `ellipke(0)` has `K = E = pi/2`,.. | [Core maths](core-math.md) |
| [`ellipord`](../fn/ellipord.html) | Same arguments and record as `buttord`, for `ellip(r.order, rp, rs, r.kind, r.wn, fs)` | [Signal processing](signal-processing.md) |
| [`ellipse`](../fn/ellipse.html) | Draws an ellipse centered at `(cx, cy)` (numbers) with semi-axis radii `rx` and `ry` (numbers, data units along x and y respectively) | [Plotting](plotting.md) |
| [`embedding_layer`](../fn/embedding_layer.html) | Looks up a learned `dim`-vector for each token id `0  | [Statistics & ML](statistics-ml.md) |
| [`emd`](../fn/emd.html) | Empirical Mode Decomposition: splits `x` into oscillatory intrinsic mode functions (IMFs, highest frequency first) plus a residual trend, via the standard sifting algorithm | [Signal processing](signal-processing.md) |
| [`emf`](../fn/emf.html) | Adds simulated switching/EMI interference to `x`, a length-N signal vector, given the sample rate `fs` in Hz: an amplitude-modulated carrier plus damped bursts at each switching edge | [Noise](noise.md) |
| [`end_time`](../fn/end_time.html) | Added in v0.2.4. `start_time + duration`, i.e. the end of the record — one sample period after the last sample's own timestamp, so that `end_time - start_time` is exactly the duration | [Signal processing](signal-processing.md) |
| [`ends_with`](../fn/ends_with.html) | Returns a `bool`: `true` if `s` ends with `suffix` | [Collections & strings](collections-strings.md) |
| [`energy`](../fn/energy.html) | Returns a single number, `sum(x.^2)` — total signal energy | [Signal processing](signal-processing.md) |
| [`enob`](../fn/enob.html) | Returns a single number, bits — effective number of bits, inverting `6.02·bits + 1.76` on the measured SINAD | [Signal processing](signal-processing.md) |
| [`enob_estimate`](../fn/enob_estimate.html) | Returns a single number: `sinad_estimate` in dB, `enob_estimate` in bits | [Signal processing](signal-processing.md) |
| [`entropy`](../fn/entropy.html) | Shannon entropy of the byte values of a text or byte buffer, with the base 2 logarithm, so in bits per byte from 0 to 8 | [Collections & strings](collections-strings.md) |
| [`enum_values`](../fn/enum_values.html) | Returns a `List` of `EnumVal`s: every variant of the declared type, in declaration order — makes the type a real enumeration rather than just a handful of named constants, and lets code.. | [Collections & strings](collections-strings.md) |
| [`envelope`](../fn/envelope.html) | The amplitude envelope of a real signal: exactly `abs(hilbert(x))`, the magnitude of the analytic signal | [Signal processing](signal-processing.md) |
| [`eof`](../fn/eof.html) | Checks whether `f` (a readable file or in-memory stream) has any bytes left to read from the current position | [File I/O](file-io.md) |
| [`eps`](../fn/eps.html) | Machine epsilon: `eps()` is `2.220446049250313e-16`, the gap between `1` and the next double, and `eps(x)` is the spacing of doubles at `abs(x)` (as MATLAB): `eps(1) = 2^-52`, `eps(1e10) =.. | [Core maths](core-math.md) |
| [`erf`](../fn/erf.html) | The error function and its complement (`erfc(x) = 1 - erf(x)`, computed directly rather than by subtraction so it stays accurate for large `x`, where `erf(x)` itself has already saturated.. | [Core maths](core-math.md) |
| [`erfc`](../fn/erfc.html) | The error function and its complement (`erfc(x) = 1 - erf(x)`, computed directly rather than by subtraction so it stays accurate for large `x`, where `erf(x)` itself has already saturated.. | [Core maths](core-math.md) |
| [`erfcinv`](../fn/erfcinv.html) | Inverse complementary error function, elementwise: `erfc(erfcinv(y)) = y` for `y` in `[0, 2]`, with `erfcinv(0) = inf`, `erfcinv(2) = -inf` and `erfcinv(1) = 0` | [Core maths](core-math.md) |
| [`erfinv`](../fn/erfinv.html) | Inverse error function, elementwise: `erf(erfinv(y)) = y` for `y` in `[-1, 1]`, with `erfinv(1) = inf` and `erfinv(-1) = -inf` | [Core maths](core-math.md) |
| [`error`](../fn/error.html) | Never returns normally — control passes to the nearest enclosing `try`/`catch`, where the caught exception object exposes the string as `.message`; uncaught, it aborts the script | [REPL & diagnostics](repl-diagnostics.md) |
| [`errorbar`](../fn/errorbar.html) | Draws one capped whisker plus a marker per sample: `x`, `y`, `yerr` are equal-length numeric Vecs, `yerr` the (symmetric) half-height of each whisker in data units | [Plotting](plotting.md) |
| [`estimate`](../fn/estimate.html) | Estimation-family only: reads a point estimate off a filter state Record `state` with no arguments | [Statistics & ML](statistics-ml.md) |
| [`estimate_complexity`](../fn/estimate_complexity.html) | Takes two same-length numeric vectors/lists: `sizes` (the problem sizes swept over) and `times` (the matching elapsed times in seconds, e.g. from `toc()` at each size) — at least 3 matching.. | [REPL & diagnostics](repl-diagnostics.md) |
| [`estimate_frequency`](../fn/estimate_frequency.html) | Returns a single number: the frequency of the largest non-DC bin in `x`'s one-sided spectrum, accurate to the bin's own resolution `fs/N` | [Signal processing](signal-processing.md) |
| [`evaluate`](../fn/evaluate.html) | The whole metric record for a set of predictions, as a classification or a regression | [Statistics & ML](statistics-ml.md) |
| [`exec`](../fn/exec.html) | Runs `program` (a `Str`) and waits, capturing what it printed | [File I/O](file-io.md) |
| [`exists`](../fn/exists.html) | Whether `path` (a `Str`, anything else is an error) exists as a file or a directory; a path that is not there is `false` | [File I/O](file-io.md) |
| [`exit`](../fn/exit.html) | Ends the script with the exit code `code`, also from inside a function | [REPL & diagnostics](repl-diagnostics.md) |
| [`exp`](../fn/exp.html) | Returns exactly the same type and shape as `x` | [Core maths](core-math.md) |
| [`exp2`](../fn/exp2.html) | Returns exactly the same type and shape as `x` | [Core maths](core-math.md) |
| [`expcdf`](../fn/expcdf.html) | Exponential cumulative distribution with mean `mu` (MATLAB's convention; note `exponential(rate)` draws take a rate) | [Statistics & ML](statistics-ml.md) |
| [`expfit`](../fn/expfit.html) | Maximum-likelihood fit: a result with the named parameters `mu`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`expint`](../fn/expint.html) | The exponential integral `E1(x) = ∫ₓ^∞ e^-t / t dt` for `x > 0`, elementwise (real scalar, `Vec`, `Mat` or `Signal`) | [Core maths](core-math.md) |
| [`expinv`](../fn/expinv.html) | Inverse of `expcdf`, `-mu * log(1 - p)` | [Statistics & ML](statistics-ml.md) |
| [`explain`](../fn/explain.html) | The report says whether that function is running the fast register-only ("soft-compiled") tier or falls back to the ordinary tree-walking interpreter, and — when interpreted — which.. | [REPL & diagnostics](repl-diagnostics.md) |
| [`explore`](../fn/explore.html) | Writes a self-contained HTML page to `path` (string) with one slider per parameter of function `"fn"` (string) | [Plotting](plotting.md) |
| [`expm`](../fn/expm.html) | Matrix exponential `e^A` of a real square `Mat` by scaling-and-squaring with a degree-13 Padé approximant (Higham 2005, as SciPy): `expm([0, -t; t, 0])` is the rotation `[cos t, -sin t; sin.. | [Core maths](core-math.md) |
| [`expm1`](../fn/expm1.html) | `e^x - 1`, computed so it stays accurate for `x` near zero (`expm1(1e-15)` does not lose precision to the cancellation that `exp(x) - 1` would hit there) | [Core maths](core-math.md) |
| [`exponential`](../fn/exponential.html) | Exponential draws. `rate` (a positive number) is the rate, not the scale: the mean is `1/rate`, and NumPy instead takes `scale = 1/rate` directly, so a value copied from NumPy needs.. | [Statistics & ML](statistics-ml.md) |
| [`exppdf`](../fn/exppdf.html) | Exponential probability density with mean `mu` | [Statistics & ML](statistics-ml.md) |
| [`exprnd`](../fn/exprnd.html) | Random draws from the exponential distribution | [Statistics & ML](statistics-ml.md) |
| [`expstat`](../fn/expstat.html) | Mean and variance of the exponential distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`extend`](../fn/extend.html) | Returns a NEW `List` holding `list`'s elements followed by `other`'s: it CONCATENATES, where `append(list, other)` NESTS `other` as one element (so `append(["a"], ["b","c"])` has length 2.. | [Collections & strings](collections-strings.md) |
| [`extract`](../fn/extract.html) | Unpacks `archive` (zip, tar, tar.gz/bz2/xz/zst/br, 7z, or a single `.gz`/`.bz2`/`.xz`/`.zst`/`.br` file) under the folder `dest`, which is always given (it never unpacks into the current.. | [File I/O](file-io.md) |
| [`eye`](../fn/eye.html) | The identity matrix: ones on the diagonal, zeros elsewhere | [Core maths](core-math.md) |

## F

| | | |
|---|---|---|
| [`f1`](../fn/f1.html) | Classification metrics on a length-`N` vector of true labels `actual` and a length-`N` vector of predicted labels `predicted`, each returning a single number macro-averaged over every class.. | [Statistics & ML](statistics-ml.md) |
| [`factor`](../fn/factor.html) | Prime factors of the positive integer `n`, ascending and with multiplicity, as a `Vec` whose product is `n`; `factor(1)` is `[1]` | [Core maths](core-math.md) |
| [`factorial`](../fn/factorial.html) | `n!` for a non-negative integer number or `Vec` of them | [Core maths](core-math.md) |
| [`fall_time`](../fn/fall_time.html) | Returns a single number: the transition time of the first complete rising (resp | [Signal processing](signal-processing.md) |
| [`falling_edges`](../fn/falling_edges.html) | Returns a vector of the interpolated crossing positions of one polarity only — seconds for a `Signal`, samples otherwise (the same convention `find_pulses`'s `widths` field uses) | [Signal processing](signal-processing.md) |
| [`fcdf`](../fn/fcdf.html) | F cumulative distribution at `x` with `d1` (numerator) and `d2` (denominator) degrees of freedom | [Statistics & ML](statistics-ml.md) |
| [`fft`](../fn/fft.html) | On the FULL (two-sided) spectrum this returns, a real tone occupies TWO conjugate-symmetric bins, and scaling makes each of them independently read the tone's full peak amplitude (or RMS).. | [Signal processing](signal-processing.md) |
| [`fftc`](../fn/fftc.html) | `rfft` returns a length-`floor(N/2)+1` complex vector, the one-sided half-spectrum; `fftc` returns a length-N complex vector, the full spectrum | [Signal processing](signal-processing.md) |
| [`fftr`](../fn/fftr.html) | Deprecated — use `irfft`. The same function under a name that reads as `rfft`'s forward partner; it is actually `rfft`'s inverse, so the pair reads backwards | [Signal processing](signal-processing.md) |
| [`fftshift`](../fn/fftshift.html) | Moves the zero-frequency bin to the middle: element 0 of a length-`n` axis goes to index `floor(n/2)` (circular shift) | [Signal processing](signal-processing.md) |
| [`fifo`](../fn/fifo.html) | Returns a `fifo` handle: a new, empty ring buffer | [Collections & strings](collections-strings.md) |
| [`figure`](../fn/figure.html) | Clears the whole figure (all panels) and starts a fresh one | [Plotting](plotting.md) |
| [`figure_background`](../fn/figure_background.html) | Sets the current figure's background to `color` (string: `"#rrggbb"` hex or a CSS named colour; default `"#ffffff"`; `"none"` leaves an SVG see-through) | [Plotting](plotting.md) |
| [`figure_data`](../fn/figure_data.html) | The current figure as data, for a program that draws it again or reads values from it | [Plotting](plotting.md) |
| [`figure_size`](../fn/figure_size.html) | Sets canvas size either from `w`, `h` (numbers, raw units) or from a named journal-column preset string (e.g. `"ieee1"`) | [Plotting](plotting.md) |
| [`file_exists`](../fn/file_exists.html) | Whether `path` (a `Str`) exists and is a regular file / a directory | [File I/O](file-io.md) |
| [`file_history`](../fn/file_history.html) | The saved versions of `path`, newest first, as a table with columns `version` (the id), `saved` (UTC time) and `bytes` | [File I/O](file-io.md) |
| [`file_info`](../fn/file_info.html) | One record about a file or folder: `path`, `size` in bytes, `is_file`, `is_dir`, `is_symlink`, `readonly`, `created_at`, `accessed_at` and `modified_at` (times as in `created_at`) | [File I/O](file-io.md) |
| [`file_size`](../fn/file_size.html) | Reports a file's size without opening it | [File I/O](file-io.md) |
| [`file_versioning`](../fn/file_versioning.html) | Turns file history on (`true`) or off (`false`) for the rest of the run; with no argument, changes nothing | [File I/O](file-io.md) |
| [`fill_between`](../fn/fill_between.html) | A filled band between two curves: `x`, `y_lo`, `y_hi` are equal-length numeric Vecs giving the lower and upper boundary at each `x`, e.g. a confidence interval | [Plotting](plotting.md) |
| [`fill_missing`](../fn/fill_missing.html) | `x` with the missing samples patched, same length, so a `Signal` keeps its `Fs` | [Noise](noise.md) |
| [`fillna`](../fn/fillna.html) | Replaces every `NaN` (the missing-value marker) in a vector or matrix, or every missing cell of a table (*since v0.4.53*, `value` then may be a record with one for each column), by `value`,.. | [Statistics & ML](statistics-ml.md) |
| [`filter`](../fn/filter.html) | Keeps what passes: rows of a table or elements of a vector or list | [Collections & strings](collections-strings.md) |
| [`filter_ba`](../fn/filter_ba.html) | Returns a same-length vector or `Signal` | [Signal processing](signal-processing.md) |
| [`filter_from_sos`](../fn/filter_from_sos.html) | Returns a `Model` (kind `"filter"`, field `sos`) that works with `sosfilt`, `filtfilt`, `freqz`, `fvtool`, `filter_info`, `bode` and the rest, for coefficients designed elsewhere | [Signal processing](signal-processing.md) |
| [`filter_from_tf`](../fn/filter_from_tf.html) | Returns a `Model` (kind `"filter"`) | [Signal processing](signal-processing.md) |
| [`filter_from_zpk`](../fn/filter_from_zpk.html) | Returns a `Model` (kind `"filter"`, field `sos`) for `H(z) = k * prod(z - z_i) / prod(z - p_i)` | [Signal processing](signal-processing.md) |
| [`filter_info`](../fn/filter_info.html) | Returns one record of the numbers shown beside a filter's plots: `fs`, `stable`, `stability_margin` (1 minus the largest pole radius), `dc_gain`, `dc_gain_db`, `delay` (group delay at DC,.. | [Signal processing](signal-processing.md) |
| [`filter_init`](../fn/filter_init.html) | Returns a `Model` (kind `"filter_state"`) holding fresh all-zero streaming state for sample-at-a-time filtering: field is an `(n_sections, 2)` biquad-state matrix for an IIR (`sos`) filter,.. | [Signal processing](signal-processing.md) |
| [`filter_next`](../fn/filter_next.html) | Returns a new `"filter_state"` `Model` (field `y`, a number, holds the filtered output) | [Signal processing](signal-processing.md) |
| [`filtfilt`](../fn/filtfilt.html) | A matrix or a table takes `axis=0` or `axis=1` | [Signal processing](signal-processing.md) |
| [`find`](../fn/find.html) | One argument: identical to `where(mask)` — the indices where a boolean `mask` is true, as a `Vec` | [Core maths](core-math.md) |
| [`find_clipping`](../fn/find_clipping.html) | Same detection as `is_clipped`, same keywords, but returns *where* | [Signal processing](signal-processing.md) |
| [`find_edges`](../fn/find_edges.html) | The reported positions are taken at `level` either way, so switching hysteresis on to reject glitches does not move the measurements it protects | [Signal processing](signal-processing.md) |
| [`find_hex`](../fn/find_hex.html) | The position (from 0) of the first place at or after `from` where the bytes written in hex as `pattern` occur, or -1 | [Collections & strings](collections-strings.md) |
| [`find_missing`](../fn/find_missing.html) | The indices of the missing samples, as a number vector | [Noise](noise.md) |
| [`find_outliers`](../fn/find_outliers.html) | The indices of the samples a criterion flags, as a number vector (same shape of answer as `find_peaks`) | [Noise](noise.md) |
| [`find_peaks`](../fn/find_peaks.html) | Kwarg names match SciPy; the original `min_height`/`min_distance`/`min_prominence` names are still accepted as aliases | [Signal processing](signal-processing.md) |
| [`find_pulses`](../fn/find_pulses.html) | Returns a `Model` (kind `"pulses"`) with fields `starts`, `stops` (vectors of integer sample indices — `stops`, not `ends`, because `end` is a Qu keyword), `widths` (a vector of times:.. | [Signal processing](signal-processing.md) |
| [`find_trigger`](../fn/find_trigger.html) | Returns a vector of 0-indexed integer sample indices, one per crossing, each being the first sample of the new state — a rising crossing at `i` means `x[i-1] < level <= x[i]` | [Signal processing](signal-processing.md) |
| [`find_zero_crossings`](../fn/find_zero_crossings.html) | `find_trigger` at level zero. The default is both directions, unlike `find_trigger`'s own default: the zero-crossing rate is a count of every sign change, so `len(find_zero_crossings(x))`.. | [Signal processing](signal-processing.md) |
| [`findpeaks`](../fn/findpeaks.html) | MATLAB-style `[peaks, locations] = findpeaks(x, ...)` | [Signal processing](signal-processing.md) |
| [`finv`](../fn/finv.html) | Inverse of `fcdf` -- the F critical value: `finv(0.95, 5, 10)` = 3.326 | [Statistics & ML](statistics-ml.md) |
| [`fir1`](../fn/fir1.html) | Returns a `Model` (kind `"filter"`, field `b`, a length-`n+1` vector) | [Signal processing](signal-processing.md) |
| [`firls`](../fn/firls.html) | Returns a `Model` (kind `"filter"`, field `b`, a length-`n+1` vector) | [Signal processing](signal-processing.md) |
| [`firpm`](../fn/firpm.html) | The MATLAB name for `remez`: same arguments, same result | [Signal processing](signal-processing.md) |
| [`first`](../fn/first.html) | Returns the first (`first`) or last (`last`) element (same element type as `xs` holds), or `none` when `xs` is empty | [Collections & strings](collections-strings.md) |
| [`fisher_exact`](../fn/fisher_exact.html) | Fisher's exact test for a table with two rows and two columns of counts, however small | [Statistics & ML](statistics-ml.md) |
| [`fit`](../fn/fit.html) | Runs a pipeline Record `pipe` (from `pipeline(...)`) on an `N`-row feature matrix `X` and a length-`N` target vector `y`: applies every transform stage in order, then calls the final.. | [Statistics & ML](statistics-ml.md) |
| [`fit_scaler`](../fn/fit_scaler.html) | Fits and stores scaling parameters from an `N`-row, `D`-column matrix (or vector, or table) `X`, for reuse on new data — the fit-once path, as opposed to the four one-shot verbs above | [Statistics & ML](statistics-ml.md) |
| [`fix`](../fn/fix.html) | Rounds toward zero (`fix(-2.7)` is `-2`, `fix(2.7)` is `2`); the MATLAB name for `trunc` | [Core maths](core-math.md) |
| [`flat_map`](../fn/flat_map.html) | Map then concatenate. `xs` is a `Vec`/`List`; `f` is a one-argument function (lambda, user function, or builtin such as `primes`) that must return a list or vector | [Collections & strings](collections-strings.md) |
| [`flatten`](../fn/flatten.html) | Returns a flat `List`: one level of nesting removed | [Collections & strings](collections-strings.md) |
| [`flip`](../fn/flip.html) | Reverses row order (`flipud`, `dim=1`) or column order (`fliplr`/`mirror`, `dim=2`) of `A`, a `Str`, `Vec`, `Mat`, or `Image` | [Core maths](core-math.md) |
| [`fliplr`](../fn/fliplr.html) | Reverses row order (`flipud`, `dim=1`) or column order (`fliplr`/`mirror`, `dim=2`) of `A`, a `Str`, `Vec`, `Mat`, or `Image` | [Core maths](core-math.md) |
| [`flipud`](../fn/flipud.html) | Reverses row order (`flipud`, `dim=1`) or column order (`fliplr`/`mirror`, `dim=2`) of `A`, a `Str`, `Vec`, `Mat`, or `Image` | [Core maths](core-math.md) |
| [`float_range`](../fn/float_range.html) | A real-valued parameter between `low` and `high`; `log=true` spreads trials evenly over orders of magnitude (needs `low > 0`), the right choice for learning rates | [Statistics & ML](statistics-ml.md) |
| [`floor`](../fn/floor.html) | Standard rounding functions, elementwise: `floor` toward negative infinity, `ceil` toward positive infinity, `round` to the nearest integer (half away from zero), or to `digits` decimals:.. | [Core maths](core-math.md) |
| [`fminbnd`](../fn/fminbnd.html) | Minimises a function of one number on a closed interval | [Signal processing](signal-processing.md) |
| [`fold`](../fn/fold.html) | Returns the final accumulated value (whatever type `f` produces) | [Collections & strings](collections-strings.md) |
| [`fontfamily`](../fn/fontfamily.html) | Sets the figure-wide font (string `name`, inherited by every title/label/tick/legend) | [Plotting](plotting.md) |
| [`fontsize`](../fn/fontsize.html) | Sets tick, label and title text to one size `n`; named arguments `tick=`, `label=`, `title=` set each on its own (and win over `n`) | [Plotting](plotting.md) |
| [`fopen`](../fn/fopen.html) | Opens a file for reading, writing, or appending | [File I/O](file-io.md) |
| [`foreground_mask`](../fn/foreground_mask.html) | Thresholds `img` at `level`, then applies `imopen(radius)` to remove noise specks | [Images](images.md) |
| [`format`](../fn/format.html) | Interpolation (`{x:.2f}`) reads better inline; `format` is for a pattern held in a variable | [Collections & strings](collections-strings.md) |
| [`forward`](../fn/forward.html) | Runs the forward algorithm on an `hmm` model `hmm` for a length-`T` integer observation-symbol sequence `obs` (each entry a 0-based column index into `emission`) | [Statistics & ML](statistics-ml.md) |
| [`fpdf`](../fn/fpdf.html) | F probability density. Returns the same shape as `x` | [Statistics & ML](statistics-ml.md) |
| [`frame_stats`](../fn/frame_stats.html) | What `read_frame` has done on `src` so far, as a record: `frames` returned, `bad_crc` (candidates whose check failed), `bad_length` (a length over `max_len`), `truncated` (candidates cut.. | [Concurrency](concurrency.md) |
| [`freqz`](../fn/freqz.html) | Returns a length-`n` complex vector (`CVec`), the response `H(e^{jω})` at `n` points from DC to Nyquist inclusive | [Signal processing](signal-processing.md) |
| [`frnd`](../fn/frnd.html) | Random draws from the F distribution | [Statistics & ML](statistics-ml.md) |
| [`fsolve`](../fn/fsolve.html) | Solves the nonlinear system `f(x) = 0` | [Signal processing](signal-processing.md) |
| [`fstat`](../fn/fstat.html) | Mean and variance of the F distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`fuzzy_pid_init`](../fn/fuzzy_pid_init.html) | A Mamdani fuzzy PD-type controller's initial state — the classic 2-input (`error`, `error_dot`), 1-output textbook fuzzy inference system | [Signal processing](signal-processing.md) |
| [`fvtool`](../fn/fvtool.html) | MATLAB's Filter Visualization Tool: a 2x2 figure (magnitude response in dB, phase, group delay, impulse response) built from `freqz`/`group_delay`/`sosfilt` | [Signal processing](signal-processing.md) |
| [`fzero`](../fn/fzero.html) | Returns a single number, the root | [Signal processing](signal-processing.md) |

## G

| | | |
|---|---|---|
| [`gain`](../fn/gain.html) | Returns the same shape as `x`, scaled by `10^(db/20)` — the AMPLITUDE convention, the same factor of 20 as `db2mag` | [Signal processing](signal-processing.md) |
| [`gamcdf`](../fn/gamcdf.html) | Gamma cumulative distribution with shape `a` and scale `b` (mean `a*b`) -- MATLAB's parameterisation, not a rate | [Statistics & ML](statistics-ml.md) |
| [`gamfit`](../fn/gamfit.html) | Maximum-likelihood fit: a result with the named parameters `a`, `b`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`gaminv`](../fn/gaminv.html) | Inverse of `gamcdf`, same shape/scale parameters | [Statistics & ML](statistics-ml.md) |
| [`gamma`](../fn/gamma.html) | The gamma function (`gamma(n) = (n-1)!` for a positive integer `n`) and its natural log (`lgamma(x) = ln\|gamma(x)\|`) | [Core maths](core-math.md) |
| [`gammainc`](../fn/gammainc.html) | Regularized incomplete gamma function: `P(a, x) = γ(a, x) / Γ(a)` for `tail = "lower"` (the default) or `Q(a, x) = 1 - P(a, x)` for `tail = "upper"`, with `P(1, x) = 1 - exp(-x)` and.. | [Core maths](core-math.md) |
| [`gampdf`](../fn/gampdf.html) | Gamma probability density, shape `a`, scale `b` | [Statistics & ML](statistics-ml.md) |
| [`gamrnd`](../fn/gamrnd.html) | Random draws from the gamma distribution | [Statistics & ML](statistics-ml.md) |
| [`gamstat`](../fn/gamstat.html) | Mean and variance of the gamma distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`gaussian_process`](../fn/gaussian_process.html) | Gaussian-process regression on an `N`-row, `D`-column matrix `X` and a length-`N` target `y`: a smooth curve that says how sure it is | [Statistics & ML](statistics-ml.md) |
| [`gcd`](../fn/gcd.html) | Greatest common divisor of two integers (always non-negative; `gcd(0, 0)` is `0`) | [Core maths](core-math.md) |
| [`generate`](../fn/generate.html) | Runs greedy (argmax, no sampling knobs, no temperature) text completion on a model handle `model` from `llm_load`, given a string `prompt` and an integer cap `max_tokens` (default 64) on.. | [Statistics & ML](statistics-ml.md) |
| [`geocdf`](../fn/geocdf.html) | Cumulative geometric distribution `P(X <= k)`, a step function of `floor(k)` | [Statistics & ML](statistics-ml.md) |
| [`geofit`](../fn/geofit.html) | Maximum-likelihood fit: a result with the named parameters `p`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`geoinv`](../fn/geoinv.html) | Inverse of `geocdf`: the smallest support point whose CDF reaches `q` (so `geoinv(geocdf(k, ...), ...)` is `k`), for `q` in `[0, 1]` (outside is an error) | [Statistics & ML](statistics-ml.md) |
| [`geopdf`](../fn/geopdf.html) | Probability mass of the geometric distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k` | [Statistics & ML](statistics-ml.md) |
| [`geornd`](../fn/geornd.html) | Random draws from the geometric distribution | [Statistics & ML](statistics-ml.md) |
| [`geostat`](../fn/geostat.html) | Mean and variance of the geometric distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`gerischer`](../fn/gerischer.html) | `Zg/sqrt(k + jw)` — a coupled chemical reaction | [Signal processing](signal-processing.md) |
| [`get`](../fn/get.html) | `get` returns the stored value (any type) or `default` (`none` when you give none) if `key` is absent -- the optional third argument is new in v0.4.7; before it was accepted and ignored | [Collections & strings](collections-strings.md) |
| [`get_bit`](../fn/get_bit.html) | Bit `i` of a byte buffer, as 0 or 1 | [Collections & strings](collections-strings.md) |
| [`getenv`](../fn/getenv.html) | Reads one environment variable | [File I/O](file-io.md) |
| [`glob`](../fn/glob.html) | Every file matching a whole-path wildcard, as full paths, sorted — never a directory, which is what makes the content and size filters mean something on every entry | [File I/O](file-io.md) |
| [`global_avg_pool_layer`](../fn/global_avg_pool_layer.html) | Mean over the pixels of each channel, or over the time steps of a sequence | [Statistics & ML](statistics-ml.md) |
| [`gmm_model`](../fn/gmm_model.html) | Gaussian mixture model with `k` components fitted by EM on an `N`-row, `D`-column matrix `X`, started from a `kmeans` run (optional integer `seed=`, and `max_iter` capping the EM.. | [Statistics & ML](statistics-ml.md) |
| [`goertzel`](../fn/goertzel.html) | Returns a single complex scalar for a scalar `k`, or a length-K `CVec` for a vector — the K-point DFT this is named for: K arbitrary points in O(n·K), each independently, instead of every.. | [Signal processing](signal-processing.md) |
| [`goertzel_freq`](../fn/goertzel_freq.html) | Returns a single complex scalar or a length-K `CVec`, same batching as `goertzel` above | [Signal processing](signal-processing.md) |
| [`gpu_matmul`](../fn/gpu_matmul.html) | WebGPU-accelerated matmul via `qu-gpu`, same `A`/`B` shape requirements and `r×c` `Mat` return as `matmul`; only present in builds compiled with `--features gpu` | [Core maths](core-math.md) |
| [`gpu_probe_info`](../fn/gpu_probe_info.html) | Returns a struct-like value with three fields: `.available` (a boolean, whether a GPU backend was found), `.crossover` (a number, the measured matrix/problem size above which the GPU wins.. | [REPL & diagnostics](repl-diagnostics.md) |
| [`grad`](../fn/grad.html) | Takes `loss` — a tracked scalar that is the result of a computation built from `track`ed inputs — plus either a keyword argument `wrt=X` (one tracked tensor `X`) or one or more positional.. | [REPL & diagnostics](repl-diagnostics.md) |
| [`gradient`](../fn/gradient.html) | Numerical derivative of the samples in the `Vec` `v` (at least two): central differences in the interior, `(v[i+1]-v[i-1])/(x[i+1]-x[i-1])`, which is exact for a quadratic on a uniform.. | [Core maths](core-math.md) |
| [`gradient_boosting_model`](../fn/gradient_boosting_model.html) | Small trees one after the other, each fitted to what the ones before leave over: often the best model for a table | [Statistics & ML](statistics-ml.md) |
| [`graph`](../fn/graph.html) | Optional named `directed` (`bool`, default `false`) | [Collections & strings](collections-strings.md) |
| [`grayscale`](../fn/grayscale.html) | Converts RGB → luma via ITU-R BT.601 weights (matches `plotting.rs`'s `contrast_text_color`) | [Images](images.md) |
| [`grep`](../fn/grep.html) | Returns a `List` of the matching (or non-matching) LINES — `regex_find_all` returns the matched substrings themselves, a different thing | [Collections & strings](collections-strings.md) |
| [`grid`](../fn/grid.html) | Calling `grid(...)` as a function is accepted but is a no-op — only the bare command form actually changes anything | [Plotting](plotting.md) |
| [`grid_search`](../fn/grid_search.html) | Cross-validates `fit(X, y, params)` over every combination of `grid`, a record of lists such as `{k = [1, 3, 5], tag = [10, 20]}` (a single value counts as a one-point list; the last name.. | [Statistics & ML](statistics-ml.md) |
| [`gridworld_env`](../fn/gridworld_env.html) | Builds an `n x n` grid environment (integer `n`), with `start`/`goal` (optional integer state indices, defaulting to opposite corners), `step_reward` (number, default -1, given on every.. | [Statistics & ML](statistics-ml.md) |
| [`group_by_agg`](../fn/group_by_agg.html) | One row for each group: `group_by_agg(t, "g", "v", "sum")` has the columns `g` and `sum_v` | [Collections & strings](collections-strings.md) |
| [`group_delay`](../fn/group_delay.html) | Returns a length-`n` real vector, `-dφ/dω` in samples, same `n`-point/frequency-axis convention as `freqz` | [Signal processing](signal-processing.md) |
| [`groupbar`](../fn/groupbar.html) | Grouped (side-by-side) bar chart: `x` (Vec, category positions) and `y` (Mat or list of Vecs, one series per group of bars) | [Plotting](plotting.md) |
| [`gru_cell`](../fn/gru_cell.html) | One GRU timestep: `x_t` (length-`input_size` input vector), `h_prev` (length-`hidden_size` previous hidden state), `weights` (a Record with the nine gate fields `gru_init` produces) | [Statistics & ML](statistics-ml.md) |
| [`gru_forward`](../fn/gru_forward.html) | Unrolls `gru_cell` over a whole sequence: `x_sequence` an `(input_size, seq_len)` matrix, `h0` a length-`hidden_size` initial hidden state, `weights` the same Record `gru_cell` takes | [Statistics & ML](statistics-ml.md) |
| [`gru_init`](../fn/gru_init.html) | Builds fresh GRU weights for an input of size `input_size` (integer) and a hidden state of size `hidden_size` (integer): Xavier-scaled weight matrices and zero biases for the update, reset.. | [Statistics & ML](statistics-ml.md) |
| [`gru_layer`](../fn/gru_layer.html) | Gated recurrent unit layer, same options as `rnn_layer` | [Statistics & ML](statistics-ml.md) |
| [`gunzip`](../fn/gunzip.html) | Returns the compressed (or decompressed) bytes as a byte vector; `gunzip(..., as="text")` returns a string | [File I/O](file-io.md) |
| [`gzip`](../fn/gzip.html) | Returns the compressed (or decompressed) bytes as a byte vector; `gunzip(..., as="text")` returns a string | [File I/O](file-io.md) |

## H

| | | |
|---|---|---|
| [`h5info`](../fn/h5info.html) | Lists what is inside an HDF5 file | [File I/O](file-io.md) |
| [`h5read`](../fn/h5read.html) | Reads one dataset from an HDF5 file with a built-in pure-Rust reader (no HDF5 library needed) | [File I/O](file-io.md) |
| [`hadamard`](../fn/hadamard.html) | A matrix of `1` and `-1` whose rows are at right angles, so `H * H'` is `n` times `eye(n)` | [Core maths](core-math.md) |
| [`hamming`](../fn/hamming.html) | Returns a length-`n` real vector | [Signal processing](signal-processing.md) |
| [`hamming74_decode`](../fn/hamming74_decode.html) | Computes each block's syndrome, flips the bit it names, and recovers the data | [Signal processing](signal-processing.md) |
| [`hamming74_encode`](../fn/hamming74_encode.html) | Hamming(7,4) systematic encoder, 7 bits out per 4 in, laid out `[p1, p2, d1, p4, d2, d3, d4]` with the parity bits at the power-of-two positions — the layout that makes a nonzero syndrome.. | [Signal processing](signal-processing.md) |
| [`hampel`](../fn/hampel.html) | Outlier removal: replaces a sample by the local median only when it is more than `n_sigma` robust deviations (`1.4826 × MAD`) from it | [Noise](noise.md) |
| [`handler_stats`](../fn/handler_stats.html) | A record `{handler, fired, skipped, running, removed}` for a handler handle | [Concurrency](concurrency.md) |
| [`hankel`](../fn/hankel.html) | Hankel matrix (constant anti-diagonals) with first column `c`; with `r` (the last row, whose first element is ignored in favour of `c`'s last) it is `length(c)×length(r)`, without it.. | [Core maths](core-math.md) |
| [`hann`](../fn/hann.html) | Returns a length-`n` real vector | [Signal processing](signal-processing.md) |
| [`has_edge`](../fn/has_edge.html) | `has_edge(g, a, b)` returns a `bool`; `neighbors(g, name)` returns a `List` of `Str` node ids | [Collections & strings](collections-strings.md) |
| [`has_key`](../fn/has_key.html) | Returns a `bool`: whether the dict has that key, without reading it | [Collections & strings](collections-strings.md) |
| [`havriliak_negami`](../fn/havriliak_negami.html) | `Rh/(1 + (jw tau)^a)^g` | [Signal processing](signal-processing.md) |
| [`head`](../fn/head.html) | Returns the first (`head`) or last (`tail`) `n` elements/rows, same type as `s` | [Collections & strings](collections-strings.md) |
| [`heatmap`](../fn/heatmap.html) | Grid of colored cells: `matrix` is a Mat, each cell coloured by its own value scaled to the matrix's own min/max | [Plotting](plotting.md) |
| [`help`](../fn/help.html) | Prints what is known about that name directly to the console and returns `none` — that it exists, near matches when it does not (e.g. `help("not_a_real_fn")` suggests close spellings), and.. | [REPL & diagnostics](repl-diagnostics.md) |
| [`hessian`](../fn/hessian.html) | Takes a scalar-valued function `f` and a point `x`, and returns the `n x n` matrix of second derivatives, symmetrized | [REPL & diagnostics](repl-diagnostics.md) |
| [`hex2dec`](../fn/hex2dec.html) | Reads a hexadecimal digit string as a number | [Collections & strings](collections-strings.md) |
| [`hex_decode`](../fn/hex_decode.html) | The byte buffer that a hex text stands for | [Collections & strings](collections-strings.md) |
| [`hex_encode`](../fn/hex_encode.html) | The bytes of a text or byte buffer as lower case hex, two digits per byte: `hex_encode("Hi")` is `"4869"` | [Collections & strings](collections-strings.md) |
| [`hexbin`](../fn/hexbin.html) | The plane tiled with hexagons, each shaded by how many points fell in it — for the case a scatter cannot do, where past a few thousand marks the picture saturates into a blob | [Plotting](plotting.md) |
| [`hexdump`](../fn/hexdump.html) | A text with one line per `width` bytes (1 to 64): the offset in hex, the bytes in hex and the printable ASCII characters, with `.` for the others | [Collections & strings](collections-strings.md) |
| [`high_time`](../fn/high_time.html) | Returns a single number: the sum of the widths of every complete pulse above (`high_time`) or below (`low_time`) the threshold, in seconds for a `Signal` and samples otherwise | [Signal processing](signal-processing.md) |
| [`hilb`](../fn/hilb.html) | The `n×n` Hilbert matrix, `H(i,j) = 1/(i+j-1)` (1-based): symmetric, positive definite and famously ill-conditioned (`cond(hilb(8))` is about `1.5e10`) | [Core maths](core-math.md) |
| [`hilbert`](../fn/hilbert.html) | Returns a length-N complex vector (`CVec`), the analytic signal `x + j*H[x]` | [Signal processing](signal-processing.md) |
| [`hist`](../fn/hist.html) | Bins `samples` (Vec of numbers) into equal-width buckets and renders as bars; `bins` (integer, positional or `bins=` keyword) defaults to `ceil(sqrt(n))` for `n = len(samples)` | [Plotting](plotting.md) |
| [`histcounts`](../fn/histcounts.html) | How many values fall in each bin, what `hist` draws | [Statistics & ML](statistics-ml.md) |
| [`histeq`](../fn/histeq.html) | Global histogram equalization: builds a BT.601-luma cumulative distribution and remaps intensities to spread across the full range | [Images](images.md) |
| [`histogram`](../fn/histogram.html) | Bins `samples` (Vec of numbers) into equal-width buckets and renders as bars; `bins` (integer, positional or `bins=` keyword) defaults to `ceil(sqrt(n))` for `n = len(samples)` | [Plotting](plotting.md) |
| [`hit_miss`](../fn/hit_miss.html) | The morphological hit-or-miss transform: output pixel `(x, y)` is foreground iff EVERY foreground pixel of `se_fg` (relative to its own center) lands on a foreground pixel of `img` at that.. | [Images](images.md) |
| [`hline`](../fn/hline.html) | Draws a horizontal reference line spanning the whole panel at `y` (number, data units) | [Plotting](plotting.md) |
| [`hmm`](../fn/hmm.html) | Builds a discrete hidden Markov model from an `(S, S)` row-stochastic hidden-state transition matrix `transition`, an `(S, O)` row-stochastic emission matrix `emission` (`O` the number of.. | [Statistics & ML](statistics-ml.md) |
| [`hourly_profile`](../fn/hourly_profile.html) | Returns a length-24 real vector, one bin per hour-of-day | [Signal processing](signal-processing.md) |
| [`hsl`](../fn/hsl.html) | Builds a colour from hue `h` (number, degrees, 0–360), saturation `s` (number, 0–1) and lightness `l` (number, 0–1, symmetric about 0.5 — "the same colour, lighter" is one number going up) | [Plotting](plotting.md) |
| [`hstack`](../fn/hstack.html) | Named equivalents of bracket-literal block concatenation (`[a, b]` horizontally / `[a; b]` vertically) | [Core maths](core-math.md) |
| [`hsv`](../fn/hsv.html) | Builds a colour from hue `h` (number, degrees, 0–360), saturation `s` (number, 0–1) and value/brightness `v` (number, 0–1) | [Plotting](plotting.md) |
| [`html2md`](../fn/html2md.html) | Converts the same subset back to Markdown; malformed HTML degrades to its text rather than erroring | [Collections & strings](collections-strings.md) |
| [`http_file`](../fn/http_file.html) | What a handler returns to answer with a file, which may lie outside the served folder | [Concurrency](concurrency.md) |
| [`http_get`](../fn/http_get.html) | Issues an HTTP(S) GET request and returns the response body as a string (UTF-8, decoded lossily — the same convention `read_all_text`/text-mode `read_all` already use) | [Concurrency](concurrency.md) |
| [`http_reply`](../fn/http_reply.html) | What a handler returns to answer something other than plain JSON | [Concurrency](concurrency.md) |
| [`huffman_decode`](../fn/huffman_decode.html) | Inverse of `huffman_encode`: `enc` is the whole `Record` that call returned, passed back unchanged; `as_str` (named boolean, default `false`) asks for text instead of bytes | [File I/O](file-io.md) |
| [`huffman_encode`](../fn/huffman_encode.html) | Canonical Huffman coding of `data` (a `Str`, or a `Vec` of 0-255 byte values) | [File I/O](file-io.md) |
| [`hum`](../fn/hum.html) | Adds simulated mains pickup to `x`, a length-N signal vector, given the sample rate `fs` in Hz | [Noise](noise.md) |
| [`hurst_exponent`](../fn/hurst_exponent.html) | Returns a single number: 0.5 is a random walk, above that persistent, below it mean-reverting — long-range dependence | [Signal processing](signal-processing.md) |
| [`hygecdf`](../fn/hygecdf.html) | Cumulative hypergeometric distribution `P(X <= k)`, a step function of `floor(k)` | [Statistics & ML](statistics-ml.md) |
| [`hygeinv`](../fn/hygeinv.html) | Inverse of `hygecdf`: the smallest support point whose CDF reaches `p` (so `hygeinv(hygecdf(k, ...), ...)` is `k`), for `p` in `[0, 1]` (outside is an error) | [Statistics & ML](statistics-ml.md) |
| [`hygepdf`](../fn/hygepdf.html) | Probability mass of the hypergeometric distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k` | [Statistics & ML](statistics-ml.md) |
| [`hygernd`](../fn/hygernd.html) | Random draws from the hypergeometric distribution | [Statistics & ML](statistics-ml.md) |
| [`hygestat`](../fn/hygestat.html) | Mean and variance of the hypergeometric distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`hypot`](../fn/hypot.html) | `sqrt(x² + y²)` without overflow/underflow in the intermediate squares: `hypot(3, 4)` is `5`, `hypot(1e200, 1e200)` is `1.414…e200` where `sqrt(x^2 + y^2)` gives `inf` | [Core maths](core-math.md) |

## I

| | | |
|---|---|---|
| [`ica`](../fn/ica.html) | The `(N, k)` recovered sources directly, as `pca(X, k)` sits beside `pca_model` | [Statistics & ML](statistics-ml.md) |
| [`ica_model`](../fn/ica_model.html) | Independent component analysis (FastICA, logcosh contrast, symmetric decorrelation) recovering `k` sources from the `D` mixed columns of `X` | [Statistics & ML](statistics-ml.md) |
| [`idct`](../fn/idct.html) | Returns a length-N real vector | [Signal processing](signal-processing.md) |
| [`identity`](../fn/identity.html) | The identity matrix: ones on the diagonal, zeros elsewhere | [Core maths](core-math.md) |
| [`idft`](../fn/idft.html) | Returns a length-N `CVec`. Inverse of `dft`, same O(n²) direct implementation | [Signal processing](signal-processing.md) |
| [`idwt`](../fn/idwt.html) | Returns a length-`2N` real vector, reconstructing the original signal | [Signal processing](signal-processing.md) |
| [`idx_dataset`](../fn/idx_dataset.html) | A dataset over a pair of IDX files (the MNIST format, `.gz` accepted), decoded batch by batch | [Statistics & ML](statistics-ml.md) |
| [`ifft`](../fn/ifft.html) | Inverse DFT, same underlying kernel as `fft` run in reverse | [Signal processing](signal-processing.md) |
| [`ifftshift`](../fn/ifftshift.html) | Undoes `fftshift` for odd and even lengths alike: element 0 goes to index `ceil(n/2)` | [Signal processing](signal-processing.md) |
| [`im`](../fn/im.html) | Imaginary component of a `Complex`/`CVec`/`CMat` (`0` elementwise when `x` is real) | [Core maths](core-math.md) |
| [`imadjust`](../fn/imadjust.html) | MATLAB-style contrast stretch, applied identically and independently to each of R/G/B | [Images](images.md) |
| [`imag`](../fn/imag.html) | Imaginary component of a `Complex`/`CVec`/`CMat` (`0` elementwise when `x` is real) | [Core maths](core-math.md) |
| [`image`](../fn/image.html) | Adds a picture file as a figure to the report `r` from `report(title)` and returns a handle to that element | [File I/O](file-io.md) |
| [`image_folder_dataset`](../fn/image_folder_dataset.html) | A dataset over a folder with one sub-folder of PNG/JPEG/BMP/TIFF images per class; each image is decoded and resized when its batch is needed | [Statistics & ML](statistics-ml.md) |
| [`image_from_matrix`](../fn/image_from_matrix.html) | Builds a grayscale `Image` directly from `matrix`, a 2-D `Mat` of numbers; each value is rounded and clamped to 0–255 and written to R=G=B for that pixel (matrix rows become image rows,.. | [Images](images.md) |
| [`image_new`](../fn/image_new.html) | Creates a blank solid-color canvas | [Images](images.md) |
| [`image_regions`](../fn/image_regions.html) | The spelling of `image.regions` that needs no `import image`, with fewer columns: a table with `label`, `area`, `centroid_x`, `centroid_y`, `bbox_width`, `bbox_height` and `extent` | [Images](images.md) |
| [`imagesc`](../fn/imagesc.html) | False-color raster display of the plain numeric matrix (no pixel buffer produced) — pushes a dense `Heatmap` onto the current plot panel, reusing the same renderer as `heatmap`, just.. | [Images](images.md) |
| [`imbothat`](../fn/imbothat.html) | Bottom-hat: `imclose(img, radius) - img`, extracts small dark features / corrects a slowly-varying dark background | [Images](images.md) |
| [`imclose`](../fn/imclose.html) | Morphological closing (dilate then erode) — fills small background holes without enlarging the overall shape | [Images](images.md) |
| [`imdilate`](../fn/imdilate.html) | Performs binary morphological dilation, growing foreground regions | [Images](images.md) |
| [`imequalize`](../fn/imequalize.html) | Histogram equalisation, spreading the intensities to fill the range (identical operation to `histeq` above) | [Images](images.md) |
| [`imerode`](../fn/imerode.html) | Binary morphological erosion — shrinks foreground regions and removes specks smaller than the element | [Images](images.md) |
| [`imfilter`](../fn/imfilter.html) | Generic 2-D convolution with edge-clamped borders — the escape hatch when `blur`/`sharpen`/`edge_detect`'s fixed kernels aren't enough | [Images](images.md) |
| [`imhist`](../fn/imhist.html) | Computes raw per-bin BT.601-luma intensity counts | [Images](images.md) |
| [`imnoise`](../fn/imnoise.html) | For `"gaussian"`: `mean`/`sigma` are optional named numbers (defaults 0.0/0.05), the additive per-channel Gaussian noise's mean/standard-deviation in normalized `[0,1]` intensity units | [Images](images.md) |
| [`imopen`](../fn/imopen.html) | Morphological opening (erode then dilate) — removes specks smaller than the structuring element while leaving larger shapes their size | [Images](images.md) |
| [`impedance`](../fn/impedance.html) | Returns a complex vector, one impedance per frequency — this is the forward form, which evaluates a circuit model; see *Measured impedance* below for `impedance(voltage, current)`, which.. | [Signal processing](signal-processing.md) |
| [`impedance_from_reflection`](../fn/impedance_from_reflection.html) | Returns `z = z0(1 + Γ)/(1 - Γ)`, the exact inverse | [Signal processing](signal-processing.md) |
| [`impulse`](../fn/impulse.html) | Returns a length-`n` plain vector (not a `Signal`, since no `fs` is given — wrap in `signal(impulse(n), fs)` if a sample rate is needed): a Kronecker delta, all zeros except `amplitude` at.. | [Signal processing](signal-processing.md) |
| [`impute`](../fn/impute.html) | Replaces each `NaN` by a statistic of the observed (non-`NaN`) values of its own column (a vector is one column): `strategy` is `"mean"`, `"median"` (the mean of the two middle values for.. | [Statistics & ML](statistics-ml.md) |
| [`impz`](../fn/impz.html) | Returns the impulse response as a length-`n` real vector | [Signal processing](signal-processing.md) |
| [`imrotate`](../fn/imrotate.html) | Rotates an image about its own center | [Images](images.md) |
| [`imscale`](../fn/imscale.html) | Implemented as `imwarp` + `affine_scale` | [Images](images.md) |
| [`imshow`](../fn/imshow.html) | Places it inline in the current plot panel as a native SVG `<image>` element at its own resolution | [Images](images.md) |
| [`imtophat`](../fn/imtophat.html) | The image minus its opening: what the opening removed | [Images](images.md) |
| [`imtranslate`](../fn/imtranslate.html) | Implemented as `imwarp` + `affine_translate` | [Images](images.md) |
| [`imwarp`](../fn/imwarp.html) | Applies `M` to `img` in one resampling pass via inverse mapping | [Images](images.md) |
| [`inch`](../fn/inch.html) | Length units as functions for `figure_size(mm(180), mm(120))`, converting a scalar `v` (millimetres/centimetres/inches/points as named) to the figure's own coordinate space — a tenth of a.. | [Core maths](core-math.md) |
| [`ind2sub`](../fn/ind2sub.html) | The other way round: a record with `row` and `col`, numbers or vectors as `k` is | [Core maths](core-math.md) |
| [`indent`](../fn/indent.html) | Puts a prefix before every line of `s` that is not blank, by default four spaces | [Collections & strings](collections-strings.md) |
| [`index`](../fn/index.html) | Returns a `Table`: `t` with its row index set to that column, so rows can afterwards be looked up by label | [Collections & strings](collections-strings.md) |
| [`index_of`](../fn/index_of.html) | Returns a `number` (0-based character position of the first occurrence) or `none` if `sub` is absent | [Collections & strings](collections-strings.md) |
| [`indexof`](../fn/indexof.html) | Returns a `number` (0-based index of the first match) or `Nothing` if absent (composes with `??`: `indexof(xs, v) ?? -1`) | [Collections & strings](collections-strings.md) |
| [`inductor`](../fn/inductor.html) | `jwL` | [Signal processing](signal-processing.md) |
| [`input`](../fn/input.html) | Starts the pipeline sugar: `n` (a positive integer) is the number of input features | [Statistics & ML](statistics-ml.md) |
| [`insert`](../fn/insert.html) | Returns a new `Str`; `s` itself is untouched | [Collections & strings](collections-strings.md) |
| [`insert_column`](../fn/insert_column.html) | A name that already exists is an error unless `replace=true` (*Added in v0.4.51*), which keeps the column's place, or moves it when `pos=` is given | [Collections & strings](collections-strings.md) |
| [`insert_row`](../fn/insert_row.html) | Inserts one row into a table at a chosen position | [Collections & strings](collections-strings.md) |
| [`int_range`](../fn/int_range.html) | A whole-number parameter from `low` to `high` inclusive | [Statistics & ML](statistics-ml.md) |
| [`integral2`](../fn/integral2.html) | Adaptive double integral of `f(x, y)` over the region `xa <= x <= xb`, `ya(x) <= y <= yb(x)` | [Signal processing](signal-processing.md) |
| [`integral3`](../fn/integral3.html) | Triple integral of `f(x, y, z)`, `integral2` with one more variable: `ya` and `yb` are numbers or functions of `x`, `za` and `zb` numbers or functions of `x` and `y` | [Signal processing](signal-processing.md) |
| [`interp1`](../fn/interp1.html) | 1-D interpolation through `(x, y)` (MATLAB's `interp1`) | [Signal processing](signal-processing.md) |
| [`interp2`](../fn/interp2.html) | 2-D grid interpolation (MATLAB's `interp2`): a query exactly at a grid coordinate returns that exact stored value, not an approximation; extrapolation beyond the grid is always on, matching.. | [Signal processing](signal-processing.md) |
| [`interp_eval`](../fn/interp_eval.html) | Evaluates an interpolant made by `pchip`, `cubic_hermite` or `cubic_spline` (this is what calling it does) at a number or vector `xq` | [Signal processing](signal-processing.md) |
| [`interpolate_at`](../fn/interpolate_at.html) | A `Signal`-aware `interp1`: instead of an explicit `x`, the signal's OWN implicit time axis (`sig.t`, i.e. `i/Fs`) is used as `x` and `sig`'s samples as `y` | [Signal processing](signal-processing.md) |
| [`interpolate_nan`](../fn/interpolate_nan.html) | Exactly `fill_missing(x, method="linear")` — the same engine, not a second implementation — kept under its own name because that is the operation people go looking for by name | [Noise](noise.md) |
| [`intersect`](../fn/intersect.html) | Every value that is in `a` and in `b`, once, in ascending order | [Collections & strings](collections-strings.md) |
| [`inv`](../fn/inv.html) | True inverse of `A` (a square `Mat` or `CMat`); requires full rank, errors otherwise | [Core maths](core-math.md) |
| [`inverse_transform`](../fn/inverse_transform.html) | Undoes a fitted scaler Record `scaler`'s transform on an already-scaled matrix/vector/table `newX`, returning it to the original units | [Statistics & ML](statistics-ml.md) |
| [`invert`](../fn/invert.html) | The negative of `x`: 255 minus each channel of an image, the samples of a `Signal` with the sign changed, `1 - x` for a number vector or matrix, and `not` for a `bool` | [Images](images.md) |
| [`invhilb`](../fn/invhilb.html) | The exact inverse of `hilb(n)` | [Core maths](core-math.md) |
| [`iqr`](../fn/iqr.html) | Interquartile range: `percentile(x,75) - percentile(x,25)` — a spread measure robust to outliers, unlike `std`/`var` | [Core maths](core-math.md) |
| [`irfft`](../fn/irfft.html) | Inverse of `rfft`. `half_spectrum` is a length-`floor(n/2)+1` complex vector (`CVec`); `n` (required number), the real output length, can't be recovered from the half-spectrum's length.. | [Signal processing](signal-processing.md) |
| [`is_clipped`](../fn/is_clipped.html) | Returns a `Bool`: does `x` contain a flat run at an extreme | [Signal processing](signal-processing.md) |
| [`is_empty`](../fn/is_empty.html) | Whether the fixed-capacity ring buffer `q` (a `Fifo` handle created by `fifo(capacity)`) currently holds nothing, or has no room left for another `push` without evicting the oldest element | [Core maths](core-math.md) |
| [`is_full`](../fn/is_full.html) | Whether the fixed-capacity ring buffer `q` (a `Fifo` handle created by `fifo(capacity)`) currently holds nothing, or has no room left for another `push` without evicting the oldest element | [Core maths](core-math.md) |
| [`is_readonly`](../fn/is_readonly.html) | Whether the read only flag of the file or folder is set, as a `bool` | [File I/O](file-io.md) |
| [`is_stable`](../fn/is_stable.html) | Returns a boolean, `true` iff every pole lies strictly inside the unit circle — the standard causal-LTI stability criterion | [Signal processing](signal-processing.md) |
| [`isbanded`](../fn/isbanded.html) | `true` when every nonzero of `A` lies within `lower` diagonals below and `upper` diagonals above the main diagonal, so `isbanded(A, 0, 0)` is `isdiag(A)` and `isbanded(A, 1, 1)` asks for.. | [Core maths](core-math.md) |
| [`isdiag`](../fn/isdiag.html) | `true` when every entry off the main diagonal is exactly `0` (any shape; an all-zero matrix is diagonal) | [Core maths](core-math.md) |
| [`isfinite`](../fn/isfinite.html) | A scalar gives a `bool`; a `Vec`/`Signal` gives a `mask`, so `x[isfinite(x)]` drops the bad samples and `sum(isnan(x))` counts them; a `Mat` gives a matrix of 0 and 1 (*Changed in v0.4.53*;.. | [Core maths](core-math.md) |
| [`isin`](../fn/isin.html) | Is each element of `x` one of `values`? A mask for a vector or a list of texts, `true` or `false` for one value, a 0/1 matrix for a matrix | [Collections & strings](collections-strings.md) |
| [`isinf`](../fn/isinf.html) | A scalar gives a `bool`; a `Vec`/`Signal` gives a `mask`, so `x[isfinite(x)]` drops the bad samples and `sum(isnan(x))` counts them; a `Mat` gives a matrix of 0 and 1 (*Changed in v0.4.53*;.. | [Core maths](core-math.md) |
| [`isnan`](../fn/isnan.html) | A scalar gives a `bool`; a `Vec`/`Signal` gives a `mask`, so `x[isfinite(x)]` drops the bad samples and `sum(isnan(x))` counts them; a `Mat` gives a matrix of 0 and 1 (*Changed in v0.4.53*;.. | [Core maths](core-math.md) |
| [`isolation_forest`](../fn/isolation_forest.html) | Anomaly detection on an `N`-row, `D`-column matrix `X` by random partitioning (Liu, Ting & Zhou 2008): grows `n_trees` (integer, default 100) trees, each on its own subsample of.. | [Statistics & ML](statistics-ml.md) |
| [`isposdef`](../fn/isposdef.html) | `true` when `A` is symmetric and positive definite, that is when the Cholesky factorisation succeeds | [Core maths](core-math.md) |
| [`isprime`](../fn/isprime.html) | Whether the integer `n` is prime: a `Bool` for a number, a `Mask` for a `Vec` of integers | [Core maths](core-math.md) |
| [`issymmetric`](../fn/issymmetric.html) | `true` when `A` equals its transpose | [Core maths](core-math.md) |
| [`istft`](../fn/istft.html) | The inverse of `stft`: rebuilds the real signal from the complex `nfft`×`frames` matrix `S`, given the same `hop` (positional, default `nfft/2`) | [Signal processing](signal-processing.md) |
| [`istril`](../fn/istril.html) | `true` when `A` is lower triangular: every entry above the main diagonal is exactly `0` (any shape; diagonal matrices qualify) | [Core maths](core-math.md) |
| [`istriu`](../fn/istriu.html) | `true` when `A` is upper triangular: every entry below the main diagonal is exactly `0` (any shape; diagonal matrices qualify) | [Core maths](core-math.md) |
| [`items`](../fn/items.html) | Returns a `List`: its keys (`keys`), its values (`values`), or `(key, value)` tuples (`items`) — insertion order, not sorted | [Collections & strings](collections-strings.md) |

## J

| | | |
|---|---|---|
| [`jacobian`](../fn/jacobian.html) | Takes a function `f` and a point `x` (number, vector, or matrix), and returns the full Jacobian matrix of `f` at `x` as an `m x n` matrix, where `J[i][j]` is the derivative of output.. | [REPL & diagnostics](repl-diagnostics.md) |
| [`join`](../fn/join.html) | Three unrelated forms selected by the argument's type | [Concurrency](concurrency.md) |
| [`js_exec`](../fn/js_exec.html) | Runs `code` (string, source in the guest language) as a subprocess | [File I/O](file-io.md) |
| [`json2csv`](../fn/json2csv.html) | `str` (string, JSON text) is converted to CSV text: `csvify(parse_json(str))`, and rows with `true`, `false`, `null` or a missing field are a table, too (*since v0.4.54*): 1, 0 and an empty.. | [File I/O](file-io.md) |
| [`json2xml`](../fn/json2xml.html) | `str` (string, JSON text) is converted to XML: exactly `xmlify(parse_json(str))`. Returns a string | [File I/O](file-io.md) |
| [`json_delete`](../fn/json_delete.html) | A new JSON text without the entry at `path` | [File I/O](file-io.md) |
| [`json_get`](../fn/json_get.html) | The value at `path` in a JSON text | [File I/O](file-io.md) |
| [`json_set`](../fn/json_set.html) | A new JSON text with the value at `path` set | [File I/O](file-io.md) |
| [`jsonify`](../fn/jsonify.html) | Converts any `value` (any `Value` — number, string, `Vec`, `Table`, `Record`, ...) to a JSON string — exactly the `save`/`load` on-disk shape (see the link above: a `{"type": ..., ...}`.. | [File I/O](file-io.md) |

## K

| | | |
|---|---|---|
| [`k_fold`](../fn/k_fold.html) | Splits an `N`-row feature matrix `X` and a length-`N` target vector `y` into an integer number of `folds` cross-validation folds | [Statistics & ML](statistics-ml.md) |
| [`kaiser`](../fn/kaiser.html) | Returns a length-`n` real vector, `w[i] = I0(beta*sqrt(1-((2i/(n-1))-1)^2)) / I0(beta)` | [Signal processing](signal-processing.md) |
| [`kaiserord`](../fn/kaiserord.html) | Returns Kaiser's estimate of the FIR order and window `beta` for a ripple specification, as a record `{order, beta, wn, kind}` for `fir1(r.order, r.wn, kind=r.kind, window="kaiser",.. | [Signal processing](signal-processing.md) |
| [`kalman_init`](../fn/kalman_init.html) | Initial linear-Kalman state: `x0` a length-`D` initial state estimate vector, `P0` a `(D, D)` initial covariance matrix | [Statistics & ML](statistics-ml.md) |
| [`kapur_threshold`](../fn/kapur_threshold.html) | Same "compute, don't apply" shape as `otsu_threshold`, but using Kapur's entropy-maximizing criterion instead of Otsu's between-class variance — tends to handle unequal class sizes better | [Images](images.md) |
| [`keys`](../fn/keys.html) | Returns a `List`: its keys (`keys`), its values (`values`), or `(key, value)` tuples (`items`) — insertion order, not sorted | [Collections & strings](collections-strings.md) |
| [`kfold`](../fn/kfold.html) | Splits the row positions 0 to `n - 1` into `k` random folds for cross validation and returns a list of records `{fold, train, test}` of positions | [Statistics & ML](statistics-ml.md) |
| [`kill`](../fn/kill.html) | Ends the process with the id `pid`, such as the number `shell` returns, and returns `true`, or `false` if it could not | [File I/O](file-io.md) |
| [`kmeans`](../fn/kmeans.html) | Groups the rows of an `N`-row, `D`-column `X` (matrix, or table of numbers) into `k` clusters with the smallest sum of squared distances to their means (Lloyd's algorithm) | [Statistics & ML](statistics-ml.md) |
| [`kmeans_centers`](../fn/kmeans_centers.html) | The same run as `kmeans` with the same arguments, returning the `(k, D)` matrix of the centres instead of the labels: row `c` is the mean of cluster `c` | [Statistics & ML](statistics-ml.md) |
| [`kmeans_model`](../fn/kmeans_model.html) | k-means as a model, with the options of `kmeans`: `.predict(Xnew)` gives the nearest centre of every new row | [Statistics & ML](statistics-ml.md) |
| [`kmedians_model`](../fn/kmedians_model.html) | The outlier-resistant sibling of `kmeans_model`, with the same options and fields: L1 distance, and the median of every column as centre; `inertia` is the sum of the L1 distances | [Statistics & ML](statistics-ml.md) |
| [`kmedoids_model`](../fn/kmedoids_model.html) | Like `kmeans_model`, with the same options, but every centre is one of the rows of `X`, never an average: the row with the smallest sum of Euclidean distances to its cluster | [Statistics & ML](statistics-ml.md) |
| [`knn_model`](../fn/knn_model.html) | k-nearest-neighbours on an `N`-row, `D`-column `X` and a length-`N` target `y`, with integer neighbour count `k`, an optional `metric` string (distance function name), and `kind`.. | [Statistics & ML](statistics-ml.md) |
| [`kron`](../fn/kron.html) | Kronecker product: every `A[i,j]` replaced by the block `A[i,j]·B`, so an `m×n` and a `p×q` input give `mp×nq` | [Core maths](core-math.md) |
| [`kruskal`](../fn/kruskal.html) | Kruskal-Wallis test: `anova` with ranks, for any shape of the values | [Statistics & ML](statistics-ml.md) |
| [`kstest`](../fn/kstest.html) | Kolmogorov-Smirnov test: do two samples have the same distribution? `y` may also be a distribution function, `v => normcdf(v, 5, 2)`, with parameters that are known beforehand; with.. | [Statistics & ML](statistics-ml.md) |
| [`kurtosis`](../fn/kurtosis.html) | Fourth standardized moment, population form, of a length-`N` numeric vector `x` | [Statistics & ML](statistics-ml.md) |

## L

| | | |
|---|---|---|
| [`lab`](../fn/lab.html) | Builds a colour from CIE L\*a\*b\* coordinates: `L` (number, lightness, 0–100), `a` and `b` (numbers, roughly -128..127, green–red and blue–yellow axes) | [Plotting](plotting.md) |
| [`label_blobs`](../fn/label_blobs.html) | Connected-component labelling: every separate region gets its own integer (identical operation to `bwlabel` above) | [Images](images.md) |
| [`label_decode`](../fn/label_decode.html) | The inverse of `label_encode`: the `classes` entry at each 0-based code, a `Vec` when `classes` is numeric and a list when it holds strings | [Statistics & ML](statistics-ml.md) |
| [`label_encode`](../fn/label_encode.html) | Replaces each label by the 0-based index of its class in sorted class order | [Statistics & ML](statistics-ml.md) |
| [`lamb`](../fn/lamb.html) | Newer optimizers, written as recipes for `fit(optimizer=...)` and for `dqn`/`ppo`/`reinforce` | [Statistics & ML](statistics-ml.md) |
| [`lasso_model`](../fn/lasso_model.html) | Linear regression with an L1 penalty, which sets weak coefficients to exactly zero: minimises `1/(2N)*‖y - b - X w‖² + alpha*‖w‖₁` (scikit-learn's `Lasso`) by coordinate descent | [Statistics & ML](statistics-ml.md) |
| [`last`](../fn/last.html) | Returns the first (`first`) or last (`last`) element (same element type as `xs` holds), or `none` when `xs` is empty | [Collections & strings](collections-strings.md) |
| [`last_index_of`](../fn/last_index_of.html) | Returns a `number` (0-based character position of the last occurrence, searching from the end) or `none` if absent — so a miss cannot be mistaken for a position | [Collections & strings](collections-strings.md) |
| [`layer_norm`](../fn/layer_norm.html) | Normalizes each row of an `N`-row, `D`-column matrix `x` independently to zero mean and unit variance, then applies a learned length-`D` per-feature scale `gamma` and shift `beta`, with.. | [Statistics & ML](statistics-ml.md) |
| [`layernorm_layer`](../fn/layernorm_layer.html) | Layer normalization over the last dimension | [Statistics & ML](statistics-ml.md) |
| [`lcase`](../fn/lcase.html) | BASIC's names for `upper`/`lower`; `toupper`/`tolower` are C's names for the same thing | [Collections & strings](collections-strings.md) |
| [`lcm`](../fn/lcm.html) | Least common multiple of two integers, non-negative (`0` if either is `0`); same argument shapes as `gcd` | [Core maths](core-math.md) |
| [`lda_model`](../fn/lda_model.html) | Linear discriminant analysis on an `N`-row, `D`-column `X` and a length-`N` vector of numeric class labels `y` (at least 2 classes) | [Statistics & ML](statistics-ml.md) |
| [`learning_curve`](../fn/learning_curve.html) | How a model's score changes with the amount of training data | [Statistics & ML](statistics-ml.md) |
| [`least_squares`](../fn/least_squares.html) | Nonlinear least squares on a residual function, via Levenberg-Marquardt (*since v0.4.52* the trust-region form of MINPACK, which SciPy uses too) | [Core maths](core-math.md) |
| [`left`](../fn/left.html) | The first `n` characters of a string | [Collections & strings](collections-strings.md) |
| [`legend`](../fn/legend.html) | Shows the key for the current panel | [Plotting](plotting.md) |
| [`legendre`](../fn/legendre.html) | Associated Legendre functions `P_n^m(x)` for `m = 0..n`, unnormalised and with the Condon-Shortley phase `(-1)^m`, as MATLAB | [Core maths](core-math.md) |
| [`len`](../fn/len.html) | Returns a `number`: the current element count (via the same generic length dispatch every collection uses) | [Collections & strings](collections-strings.md) |
| [`length`](../fn/length.html) | Total element count of `x`: `1` for a scalar, its length for a `Vec`/`CVec`/`Signal`, `rows*cols` for a `Mat`, a Unicode-aware character count for a `Str`, and the element/node count for.. | [Core maths](core-math.md) |
| [`levene`](../fn/levene.html) | Do groups have the same spread? Taken from the distances to the median (Brown-Forsythe), which is safe for values that are not normal; `center="mean"` is Levene's first form | [Statistics & ML](statistics-ml.md) |
| [`levenshtein`](../fn/levenshtein.html) | Edit distance between two texts: the fewest insertions, deletions and replacements of one character, each costing 1 | [Collections & strings](collections-strings.md) |
| [`lfilter`](../fn/lfilter.html) | Returns a same-length vector or `Signal` | [Signal processing](signal-processing.md) |
| [`lgamma`](../fn/lgamma.html) | The gamma function (`gamma(n) = (n-1)!` for a positive integer `n`) and its natural log (`lgamma(x) = ln\|gamma(x)\|`) | [Core maths](core-math.md) |
| [`like`](../fn/like.html) | BASIC's wildcard match, anchored at both ends: `*` any run, `?` any one character, `#` any digit, `[abc]`/`[!abc]` a set | [Collections & strings](collections-strings.md) |
| [`lime_explain`](../fn/lime_explain.html) | LIME for tabular data. `row` is a row number of `X` or a vector | [Statistics & ML](statistics-ml.md) |
| [`line`](../fn/line.html) | Builds a line-segment structuring-element mask `Image` by Bresenham-rasterizing a `length`-pixel segment centered on its own middle pixel | [Images](images.md) |
| [`line_at`](../fn/line_at.html) | Line `n` of `s`, without its newline | [Collections & strings](collections-strings.md) |
| [`line_col`](../fn/line_col.html) | The line and column of character position `pos` (from 0), as a record `{line, col, pos}` with `line` and `col` counted from 1 | [Collections & strings](collections-strings.md) |
| [`line_count`](../fn/line_count.html) | The number of lines of `s`. A final newline does not start another line: `line_count("a\nb\n")` is 2 and `line_count("")` is 0 | [Collections & strings](collections-strings.md) |
| [`line_delete`](../fn/line_delete.html) | A copy of `s` without `count` lines (default 1) starting at line `n` (from 1) | [Collections & strings](collections-strings.md) |
| [`line_insert`](../fn/line_insert.html) | A copy of `s` with `text` inserted as a new line before line `n` (from 1), or after it with `where="after"` | [Collections & strings](collections-strings.md) |
| [`line_range`](../fn/line_range.html) | Lines `first` to `last` of `s` as one text, both included, numbered from 1 | [Collections & strings](collections-strings.md) |
| [`line_set`](../fn/line_set.html) | A copy of `s` with line `n` (from 1) replaced by `text` | [Collections & strings](collections-strings.md) |
| [`linearize`](../fn/linearize.html) | Returns the linearisation of the dynamics `x' = f(x)` (or `x' = f(x, u)` when `u0=` is given) about the operating point `x0` (and `u0`) as a record `{A, B, f0}`: `A = df/dx` (`n x n`), `B =.. | [Signal processing](signal-processing.md) |
| [`lines`](../fn/lines.html) | Splits on either line ending, with no spurious empty last element when the text ends in a newline | [Collections & strings](collections-strings.md) |
| [`linkage`](../fn/linkage.html) | The tree behind `agglomerative`: which clusters merge, and at which distance | [Statistics & ML](statistics-ml.md) |
| [`linked_list`](../fn/linked_list.html) | Returns a `linked_list` handle: a new, empty double-ended list | [Collections & strings](collections-strings.md) |
| [`linprog`](../fn/linprog.html) | Linear programming: minimises `c'x` subject to `A x <= b`, `Aeq x = beq` and `lb <= x <= ub` | [Signal processing](signal-processing.md) |
| [`linspace`](../fn/linspace.html) | Returns a length-`n` real vector, `n` linearly spaced points from `a` to `b` inclusive — the standard companion for building a time or frequency axis to plot alongside a.. | [Signal processing](signal-processing.md) |
| [`lion`](../fn/lion.html) | Newer optimizers, written as recipes for `fit(optimizer=...)` and for `dqn`/`ppo`/`reinforce` | [Statistics & ML](statistics-ml.md) |
| [`list_archive`](../fn/list_archive.html) | Lists the members without unpacking | [File I/O](file-io.md) |
| [`list_dir`](../fn/list_dir.html) | The bare names inside `path` (a `Str`), sorted — `"a.qu"`, not `"tools/a.qu"` | [File I/O](file-io.md) |
| [`list_files`](../fn/list_files.html) | Every file matching a whole-path wildcard, as full paths, sorted — never a directory, which is what makes the content and size filters mean something on every entry | [File I/O](file-io.md) |
| [`listdir`](../fn/listdir.html) | The bare names inside `path` (a `Str`), sorted — `"a.qu"`, not `"tools/a.qu"` | [File I/O](file-io.md) |
| [`listen_pool`](../fn/listen_pool.html) | Binds `port` and blocks forever (this call never returns under normal operation), accepting job requests over TCP and running only functions named in `allow` | [Concurrency](concurrency.md) |
| [`llm_load`](../fn/llm_load.html) | Loads a chat model, identified by `name`: a string, either a bundled name like `"tinyllama"` or a local filesystem path to a `.gguf` weights file with a `tokenizer.json` beside it | [Statistics & ML](statistics-ml.md) |
| [`lms_init`](../fn/lms_init.html) | The least-mean-squares (LMS) adaptive FIR filter's initial state | [Signal processing](signal-processing.md) |
| [`ln`](../fn/ln.html) | Natural logarithm, elementwise (`log` is an alias for `ln` — it is not base-10; see `log10` for that) | [Core maths](core-math.md) |
| [`load`](../fn/load.html) | Restores every variable a `save`/`save_all` call wrote | [File I/O](file-io.md) |
| [`load_figure`](../fn/load_figure.html) | Reopens a figure saved with `savefig("name.qufig")` (*Added in v0.4.16*): `path` (string, a filesystem path) replaces the live figure with the saved one, so `title`, `legend`, `theme`,.. | [Plotting](plotting.md) |
| [`load_image`](../fn/load_image.html) | Reads the file from disk and decodes it — PNG, BMP, JPEG and TIFF | [Images](images.md) |
| [`load_library`](../fn/load_library.html) | Loads a native shared library (`.dll` on Windows, `.so` on Linux, `.dylib` on macOS) so its C functions can be called with `native_call` | [File I/O](file-io.md) |
| [`load_model`](../fn/load_model.html) | Reads a model previously written by `save_model` back from the HDF5 file at the string `path` | [Statistics & ML](statistics-ml.md) |
| [`load_sim`](../fn/load_sim.html) | Reads a `.qusim` file back into the same dict `save_sim` was given | [File I/O](file-io.md) |
| [`load_svg`](../fn/load_svg.html) | Reads an SVG file back. Returns a `Record` with fields `width`, `height` (from the `width`/`height` attributes, falling back to the `viewBox` when those are absent or a percentage; absolute.. | [Images](images.md) |
| [`load_weights`](../fn/load_weights.html) | Returns `net` with the weights from a `save_weights` file; the architecture must match | [Statistics & ML](statistics-ml.md) |
| [`log`](../fn/log.html) | Natural logarithm, elementwise (`log` is an alias for `ln` — it is not base-10; see `log10` for that) | [Core maths](core-math.md) |
| [`log10`](../fn/log10.html) | Base-10 / base-2 logarithm, elementwise, same domain behavior as `ln` on a non-positive element | [Core maths](core-math.md) |
| [`log1p`](../fn/log1p.html) | `ln(1 + x)`, computed so it stays accurate for `x` near zero (`log1p(1e-15)` does not underflow to exactly `0`, unlike naively computing `1.0 + x` first) | [Core maths](core-math.md) |
| [`log2`](../fn/log2.html) | Base-10 / base-2 logarithm, elementwise, same domain behavior as `ln` on a non-positive element | [Core maths](core-math.md) |
| [`log_loss`](../fn/log_loss.html) | Cross-entropy of predicted probabilities, the mean of `-ln(probability given to the true class)`; smaller is better | [Statistics & ML](statistics-ml.md) |
| [`logistic_model`](../fn/logistic_model.html) | Logistic regression on an `N`-row, `D`-column `X` and the `N` class labels `y`, two or more | [Statistics & ML](statistics-ml.md) |
| [`loglog`](../fn/loglog.html) | Plots equal-length numeric Vecs `x`, `y` like `plot` and additionally sets both axes to log scale | [Plotting](plotting.md) |
| [`logm`](../fn/logm.html) | Principal matrix logarithm of a dense real square matrix, the inverse of `expm`: `expm(logm(A)) = A` | [Core maths](core-math.md) |
| [`logncdf`](../fn/logncdf.html) | Cumulative log-normal distribution `P(X <= x)` | [Statistics & ML](statistics-ml.md) |
| [`lognfit`](../fn/lognfit.html) | Maximum-likelihood fit: a result with the named parameters `mu`, `sigma`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`logninv`](../fn/logninv.html) | Inverse of `logncdf`: the `x` with `logncdf(x) = p`, for `p` in `[0, 1]` (outside is an error) | [Statistics & ML](statistics-ml.md) |
| [`lognpdf`](../fn/lognpdf.html) | Probability density of the log-normal distribution at `x` (a number, vector or matrix, elementwise) | [Statistics & ML](statistics-ml.md) |
| [`lognrnd`](../fn/lognrnd.html) | Random draws from the log-normal distribution | [Statistics & ML](statistics-ml.md) |
| [`lognstat`](../fn/lognstat.html) | Mean and variance of the log-normal distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`logspace`](../fn/logspace.html) | Returns a length-`n` real vector, `n` logarithmically spaced points, `10^linspace(a, b, n)` — used for frequency axes in Bode-style plots and rLKK's default DRT grid | [Signal processing](signal-processing.md) |
| [`logsumexp`](../fn/logsumexp.html) | Numerically stable `log(sum(exp(x)))`, via the usual max-shift so a large input can't overflow `exp` | [Core maths](core-math.md) |
| [`low_time`](../fn/low_time.html) | Returns a single number: the sum of the widths of every complete pulse above (`high_time`) or below (`low_time`) the threshold, in seconds for a `Signal` and samples otherwise | [Signal processing](signal-processing.md) |
| [`lower`](../fn/lower.html) | Unicode-aware lowercase conversion | [Collections & strings](collections-strings.md) |
| [`lqr`](../fn/lqr.html) | Returns a record `{K, S, poles}` for the continuous-time linear-quadratic regulator of `x' = A x + B u` that minimises the integral of `x'Qx + u'Ru` | [Signal processing](signal-processing.md) |
| [`lr_adaptive`](../fn/lr_adaptive.html) | Learning-rate controllers that wrap a base optimizer rather than replacing it | [Statistics & ML](statistics-ml.md) |
| [`lr_plateau`](../fn/lr_plateau.html) | Learning-rate controllers that wrap a base optimizer rather than replacing it | [Statistics & ML](statistics-ml.md) |
| [`lse`](../fn/lse.html) | Numerically stable `log(sum(exp(x)))`, via the usual max-shift so a large input can't overflow `exp` | [Core maths](core-math.md) |
| [`lstm_cell`](../fn/lstm_cell.html) | One LSTM timestep: `x_t` (length-`input_size` input vector), `h_prev`/`c_prev` (length-`hidden_size` previous hidden/cell state vectors), and `weights` (a Record with the twelve gate fields.. | [Statistics & ML](statistics-ml.md) |
| [`lstm_forward`](../fn/lstm_forward.html) | Unrolls `lstm_cell` over a whole sequence: `x_sequence` an `(input_size, seq_len)` matrix (one column per timestep), `h0`/`c0` length-`hidden_size` initial states, `weights` the same.. | [Statistics & ML](statistics-ml.md) |
| [`lstm_init`](../fn/lstm_init.html) | Builds fresh LSTM weights for an input of size `input_size` (integer, number of features per timestep) and a hidden state of size `hidden_size` (integer): Xavier-scaled weight matrices and.. | [Statistics & ML](statistics-ml.md) |
| [`lstm_layer`](../fn/lstm_layer.html) | Long short-term memory layer (forget bias starts at 1), same options as `rnn_layer` | [Statistics & ML](statistics-ml.md) |
| [`lstsq`](../fn/lstsq.html) | Minimum-norm least-squares solution of `A·x ≈ b` through the SVD pseudo-inverse, always (so a rank-deficient or under-determined `A` returns the shortest solution: `lstsq([1, 1; 1, 1], [2,.. | [Core maths](core-math.md) |
| [`lti_bode`](../fn/lti_bode.html) | Returns a record `{w, mag_db, phase_deg}`: magnitude in dB and phase in degrees at each frequency | [Signal processing](signal-processing.md) |
| [`lti_c2d`](../fn/lti_c2d.html) | Returns the discrete system with sample time `dt` that corresponds to the continuous `sys`, in state-space form | [Signal processing](signal-processing.md) |
| [`lti_d2c`](../fn/lti_d2c.html) | Returns the continuous system that `lti_c2d` with the same `method` would turn into the discrete `sys`, in state-space form | [Signal processing](signal-processing.md) |
| [`lti_dcgain`](../fn/lti_dcgain.html) | Returns the steady-state gain, `H(0)` for a continuous system and `H(1)` for a discrete one: a number for one input and one output, an `outputs x inputs` matrix otherwise | [Signal processing](signal-processing.md) |
| [`lti_feedback`](../fn/lti_feedback.html) | Returns the closed loop with `plant` in the forward path and `controller` in the return path, `plant / (1 + plant * controller)` for the default negative feedback, as an `"lti"` model in.. | [Signal processing](signal-processing.md) |
| [`lti_freqresp`](../fn/lti_freqresp.html) | Returns the frequency response as a complex vector, one value per entry of `w` (a complex number when `w` is a number): `H(jw)` with `w` in rad/s for a continuous system, `H(e^{jw})` with.. | [Signal processing](signal-processing.md) |
| [`lti_impulse`](../fn/lti_impulse.html) | Returns a record `{t, y, x}`: the response from rest to an impulse at `t = 0`, with the arguments of `lti_step` | [Signal processing](signal-processing.md) |
| [`lti_is_stable`](../fn/lti_is_stable.html) | Returns `true` when every pole is strictly inside the stable region: real part below 0 for a continuous system, magnitude below 1 for a discrete one | [Signal processing](signal-processing.md) |
| [`lti_lsim`](../fn/lti_lsim.html) | Returns a record `{t, y, x}`: the response to the input `u` sampled at times `t`, starting from state `x0` | [Signal processing](signal-processing.md) |
| [`lti_margin`](../fn/lti_margin.html) | Returns a record `{gm, gm_db, pm, w_gm, w_pm, stable}` for the loop transfer function `sys` closed with unity negative feedback | [Signal processing](signal-processing.md) |
| [`lti_parallel`](../fn/lti_parallel.html) | Returns the sum of two systems driven by the same input (`a + b`) as an `"lti"` model in state-space form | [Signal processing](signal-processing.md) |
| [`lti_poles`](../fn/lti_poles.html) | Returns the poles as a complex vector: the eigenvalues of `A`, or the roots of the denominator (or the `p` given) for a system built by `lti_tf` or `lti_zpk` | [Signal processing](signal-processing.md) |
| [`lti_series`](../fn/lti_series.html) | Returns the cascade `u -> a -> b -> y` as an `"lti"` model in state-space form (the transfer function `b * a`) | [Signal processing](signal-processing.md) |
| [`lti_ss`](../fn/lti_ss.html) | Returns the system `x' = A x + B u`, `y = C x + D u` (or `x[k+1] = A x[k] + B u[k]` when `dt > 0`) as an `"lti"` model | [Signal processing](signal-processing.md) |
| [`lti_step`](../fn/lti_step.html) | Returns a record `{t, y, x}`: the response from rest to a unit step applied at `t = 0` | [Signal processing](signal-processing.md) |
| [`lti_tf`](../fn/lti_tf.html) | Returns the single-input single-output system with transfer function `num(s)/den(s)` (or `num(z)/den(z)` when `dt > 0`) as an `"lti"` model | [Signal processing](signal-processing.md) |
| [`lti_to_ss`](../fn/lti_to_ss.html) | Returns the same system with `form = "ss"`: only the realization `A`, `B`, `C`, `D`, `dt` is kept | [Signal processing](signal-processing.md) |
| [`lti_to_tf`](../fn/lti_to_tf.html) | Returns the same system with `form = "tf"` and fields `num`, `den` (highest power first) | [Signal processing](signal-processing.md) |
| [`lti_to_zpk`](../fn/lti_to_zpk.html) | Returns the same system with `form = "zpk"` and fields `z`, `p` (complex vectors) and `k` | [Signal processing](signal-processing.md) |
| [`lti_zeros`](../fn/lti_zeros.html) | Returns the zeros of the transfer function as a complex vector (empty when there are none) | [Signal processing](signal-processing.md) |
| [`lti_zpk`](../fn/lti_zpk.html) | Returns the single-input single-output system `k * prod(s - z_i) / prod(s - p_i)` as an `"lti"` model | [Signal processing](signal-processing.md) |
| [`ltrim`](../fn/ltrim.html) | Same parameters as `trim`, restricted to one end only (`ltrim` the left, `rtrim` the right) | [Collections & strings](collections-strings.md) |
| [`lu`](../fn/lu.html) | LU decomposition with partial pivoting of a square `n×n` `Mat` `A`, `P·A = L·U` | [Core maths](core-math.md) |
| [`lyap`](../fn/lyap.html) | Solves the continuous Lyapunov equation `A X + X A' + Q = 0` for `X`, with `A` and `Q` real `n×n` | [Core maths](core-math.md) |

## M

| | | |
|---|---|---|
| [`mae`](../fn/mae.html) | The regression-error trio, each taking a length-`N` vector of true values `actual` and a length-`N` vector of predictions `predicted`, and returning a single number: `mae` the mean absolute.. | [Statistics & ML](statistics-ml.md) |
| [`mag2db`](../fn/mag2db.html) | Returns the same shape: `20*log10(x)` | [Signal processing](signal-processing.md) |
| [`magic`](../fn/magic.html) | The `n×n` magic square of MATLAB: `1` to `n²`, with the same sum in every row, column and diagonal | [Core maths](core-math.md) |
| [`magnitude`](../fn/magnitude.html) | An exact alias of `abs` — the same match arm, so the two names cannot drift apart | [Signal processing](signal-processing.md) |
| [`make_file`](../fn/make_file.html) | Creates an empty file at `path` (a `Str`), truncating it if it is already there — the same promise `fopen(path, "w")` makes, so the two agree | [File I/O](file-io.md) |
| [`make_optimizer`](../fn/make_optimizer.html) | An optimizer chosen by its name as text, any of the above or `sgd`, `adam`, `adamw`, `adamax`, `nadam`, `rmsprop`, `adagrad`, `adadelta`, `nesterov_sgd`, with that optimizer's options | [Statistics & ML](statistics-ml.md) |
| [`map`](../fn/map.html) | Returns a `List`: `f` applied to every element | [Collections & strings](collections-strings.md) |
| [`markers`](../fn/markers.html) | Added in v0.2.4. The signal's markers as a list of records with `time` and `label`, in time order | [Signal processing](signal-processing.md) |
| [`markov_chain`](../fn/markov_chain.html) | Builds a discrete Markov chain from an `(S, S)` row-stochastic transition matrix `P` (every row must sum to 1 — rows that don't are rejected outright, never quietly renormalized) and an.. | [Statistics & ML](statistics-ml.md) |
| [`matlab_exec`](../fn/matlab_exec.html) | The same contract as `python_exec`/`js_exec`, run through a local MATLAB installation instead: `code`'s result is written to an injected `qu_output_path` variable (no leading underscore —.. | [File I/O](file-io.md) |
| [`matmul`](../fn/matmul.html) | Matrix multiplication of `A` (`r×k`) and `B` (`k×c`), both `Mat` (inner dimensions must agree) | [Core maths](core-math.md) |
| [`max`](../fn/max.html) | In the one-argument form on a `Mat`, the optional `axis=` keyword (`0` or `1`) reduces along just that dimension instead, returning a length-`cols`/`rows` `Vec` rather than a single scalar | [Core maths](core-math.md) |
| [`maximum`](../fn/maximum.html) | Elementwise larger/smaller of two arguments — exactly `max(a, b)` / `min(a, b)` (which already worked elementwise), under the names NumPy users type | [Core maths](core-math.md) |
| [`maxpool2d`](../fn/maxpool2d.html) | Downsamples an `(H, W)` matrix `x` by taking the largest value in each `size` x `size` window (integer `size`), moving `stride` positions at a time (integer, defaults to `size` —.. | [Statistics & ML](statistics-ml.md) |
| [`maxpool_layer`](../fn/maxpool_layer.html) | Max pooling over an image sample; `stride` defaults to `size` | [Statistics & ML](statistics-ml.md) |
| [`md2html`](../fn/md2html.html) | Converts headings, paragraphs, lists, fenced code with its language, blockquotes, pipe tables, rules, and inline code/bold/italic/links/images | [Collections & strings](collections-strings.md) |
| [`mean`](../fn/mean.html) | Arithmetic mean of every element of `x` — a scalar, `Vec`, or `Mat`/`Signal` | [Core maths](core-math.md) |
| [`mean_shift`](../fn/mean_shift.html) | Clustering that finds the number of clusters itself: from every row, repeatedly moves to the mean of the rows within `bandwidth` (flat kernel, Euclidean) until it stops, then merges end.. | [Statistics & ML](statistics-ml.md) |
| [`measure_snr`](../fn/measure_snr.html) | Computes the achieved signal-to-noise ratio by treating `noisy - clean` as the noise | [Noise](noise.md) |
| [`medfilt`](../fn/medfilt.html) | Replaces each sample by the median of `window` samples centred on it | [Noise](noise.md) |
| [`medfilt2`](../fn/medfilt2.html) | Synonyms for `medfilt` at the Qu level: `x` is a length-N number vector or an `Image`, `window` an optional positional/named odd integer, default `3` | [Noise](noise.md) |
| [`median`](../fn/median.html) | Middle order statistic of `x` (a scalar, `Vec`, or `Mat`/`Signal`, flattened): the middle element for an odd-length input, the average of the two middle elements when `len(x)` is even | [Core maths](core-math.md) |
| [`median_filter`](../fn/median_filter.html) | Synonyms for `medfilt` at the Qu level: `x` is a length-N number vector or an `Image`, `window` an optional positional/named odd integer, default `3` | [Noise](noise.md) |
| [`mel_spectrogram`](../fn/mel_spectrogram.html) | Mel-scale spectrogram: an `stft` power spectrogram folded onto perceptually-spaced bands by triangular filters laid out on `mel = 2595*log10(1+f/700)` | [Signal processing](signal-processing.md) |
| [`melt`](../fn/melt.html) | From wide to long, the way back from `pivot`: the columns `keep` stay, every other one (or only those of `columns`) becomes rows, its name in the column `name` and its cells in `value` | [Collections & strings](collections-strings.md) |
| [`mem_usage`](../fn/mem_usage.html) | Returns this process's resident-set size right now, in bytes (a `Num`) — what THIS run has actually mapped in, not the machine's total memory (`sysinfo()`'s job) | [Concurrency](concurrency.md) |
| [`memoize`](../fn/memoize.html) | Returns a function value that calls `f` once per distinct argument list and replays the stored result afterwards: `m = memoize(slow); m(4); m(4)` runs `slow` once | [Collections & strings](collections-strings.md) |
| [`meshgrid`](../fn/meshgrid.html) | The two coordinate matrices a surface or contour needs, from two axis vectors `x` (length `nx`) and `y` (length `ny`) | [Core maths](core-math.md) |
| [`metadata`](../fn/metadata.html) | Added in v0.2.4. Returns a `Record` of the signal's metadata | [Signal processing](signal-processing.md) |
| [`mid`](../fn/mid.html) | Plain aliases of the same implementation (`mid` exists purely for BASIC/Excel discoverability) | [Collections & strings](collections-strings.md) |
| [`min`](../fn/min.html) | In the one-argument form on a `Mat`, the optional `axis=` keyword (`0` or `1`) reduces along just that dimension instead, returning a length-`cols`/`rows` `Vec` rather than a single scalar | [Core maths](core-math.md) |
| [`minimize`](../fn/minimize.html) | Returns a `Model` (kind `"minimize"`) with fields `params` (length-P vector), `value` (a number), `converged` (a boolean) | [Signal processing](signal-processing.md) |
| [`minimum`](../fn/minimum.html) | Elementwise larger/smaller of two arguments — exactly `max(a, b)` / `min(a, b)` (which already worked elementwise), under the names NumPy users type | [Core maths](core-math.md) |
| [`minutely_profile`](../fn/minutely_profile.html) | Returns a length-60 real vector | [Signal processing](signal-processing.md) |
| [`mirror`](../fn/mirror.html) | Reverses row order (`flipud`, `dim=1`) or column order (`fliplr`/`mirror`, `dim=2`) of `A`, a `Str`, `Vec`, `Mat`, or `Image` | [Core maths](core-math.md) |
| [`mismatch_loss`](../fn/mismatch_loss.html) | Returns `-10 log10(1 - \|Γ\|²)` in dB: the incident power not delivered to the load | [Signal processing](signal-processing.md) |
| [`mkdir`](../fn/mkdir.html) | Creates the directory `path` (a `Str`), including any missing parents — `mkdir -p`, not bare `mkdir` | [File I/O](file-io.md) |
| [`mlp_classifier`](../fn/mlp_classifier.html) | Shortcut that builds a `dense_layer(..., activation="relu")` for every size in `hidden_dims` (a vector of positive integers, e.g. `[64, 32]`) followed by a final `dense_layer(...,.. | [Statistics & ML](statistics-ml.md) |
| [`mm`](../fn/mm.html) | Length units as functions for `figure_size(mm(180), mm(120))`, converting a scalar `v` (millimetres/centimetres/inches/points as named) to the figure's own coordinate space — a tenth of a.. | [Core maths](core-math.md) |
| [`mmap_len`](../fn/mmap_len.html) | Reports the mapped file's size | [File I/O](file-io.md) |
| [`mmap_open`](../fn/mmap_open.html) | Memory-maps `path` (string, filesystem path) read-only | [File I/O](file-io.md) |
| [`mmap_read`](../fn/mmap_read.html) | Reads a byte range out of a mapping without moving any cursor | [File I/O](file-io.md) |
| [`mod`](../fn/mod.html) | Returns a `number`: the remainder with the sign of the divisor, so `-1 mod 3` is 2 rather than -1 | [Collections & strings](collections-strings.md) |
| [`mode`](../fn/mode.html) | The most frequent value in a numeric or categorical vector `x` of length `N` | [Statistics & ML](statistics-ml.md) |
| [`modified_at`](../fn/modified_at.html) | When the file or folder was last changed, in seconds since 1970-01-01 UTC | [File I/O](file-io.md) |
| [`monte_carlo`](../fn/monte_carlo.html) | Returns a length-`n` vector collecting every result | [Signal processing](signal-processing.md) |
| [`monthly_profile`](../fn/monthly_profile.html) | Returns a length-12 real vector, one bin per equal-width twelfth of a Julian year | [Signal processing](signal-processing.md) |
| [`move`](../fn/move.html) | Exactly `predict(dt)` on a `kind="particle_tracker"` state — the row above — under a verb that says what the step is: for this filter the predict step really is a concrete constant-velocity.. | [Statistics & ML](statistics-ml.md) |
| [`move_file`](../fn/move_file.html) | Moves `src` to `dst`, falling back to copy-then-remove-the-original when a plain rename fails (e.g. across drives) — the `on_exists` collision check happens first either way, so the.. | [File I/O](file-io.md) |
| [`mrmr`](../fn/mrmr.html) | Plain greedy minimum-redundancy-maximum-relevance: picks the column with the most mutual information with `y` first, then repeatedly the column whose relevance, minus `redundancy_weight`.. | [Statistics & ML](statistics-ml.md) |
| [`mse`](../fn/mse.html) | The regression-error trio, each taking a length-`N` vector of true values `actual` and a length-`N` vector of predictions `predicted`, and returning a single number: `mae` the mean absolute.. | [Statistics & ML](statistics-ml.md) |
| [`mtimes`](../fn/mtimes.html) | Matrix multiplication of `A` (`r×k`) and `B` (`k×c`), both `Mat` (inner dimensions must agree) | [Core maths](core-math.md) |
| [`mul`](../fn/mul.html) | The operators as named functions, so an operation can be passed where a name is what you can pass | [Core maths](core-math.md) |
| [`multi_head_attention`](../fn/multi_head_attention.html) | Runs several attention heads over the same `(N, D)` input `x` in parallel: `heads` is a tuple of `n_heads` (integer) Records, each with fields `wq`, `wk`, `wv` (per-head projection.. | [Statistics & ML](statistics-ml.md) |
| [`multi_otsu`](../fn/multi_otsu.html) | The `n_classes - 1`-threshold generalization of `otsu_threshold` | [Images](images.md) |
| [`multisine`](../fn/multisine.html) | Returns a length-`n` `Signal`. Sum of cosines at the given frequencies/amplitudes | [Signal processing](signal-processing.md) |
| [`multithreshold`](../fn/multithreshold.html) | Quantizes into `len(levels)+1` bands at the given cut points | [Images](images.md) |
| [`muon`](../fn/muon.html) | Newer optimizers, written as recipes for `fit(optimizer=...)` and for `dqn`/`ppo`/`reinforce` | [Statistics & ML](statistics-ml.md) |
| [`mutex`](../fn/mutex.html) | Creates a shared mutable cell holding `initial` (any value, of any type — the mutex has no fixed element type) | [Concurrency](concurrency.md) |
| [`mutex_add`](../fn/mutex_add.html) | Atomic read-modify-write in a single lock acquisition (unlike `mutex_set(m, mutex_get(m) + delta)`, which would race) | [Concurrency](concurrency.md) |
| [`mutex_get`](../fn/mutex_get.html) | Reads the current value out of mutex handle `m` | [Concurrency](concurrency.md) |
| [`mutex_set`](../fn/mutex_set.html) | Overwrites the value stored in mutex handle `m` with `v` (any value, any type), discarding the old one unconditionally — no read of the previous value is involved | [Concurrency](concurrency.md) |
| [`mutex_update`](../fn/mutex_update.html) | Atomic read-modify-write via an arbitrary user function called with the current value as its one argument — for accumulations `mutex_add` can't express (a running max, an append-only log) | [Concurrency](concurrency.md) |
| [`mutual_info_classif`](../fn/mutual_info_classif.html) | k-nearest-neighbour mutual information between each column of an `N`-row, `D`-column `X` and a length-`N` discrete label vector `y`, using `k` neighbours (integer, default 3) | [Statistics & ML](statistics-ml.md) |
| [`mutual_info_regression`](../fn/mutual_info_regression.html) | Nearest-neighbour (Kraskov) mutual information between each column of `X` and a continuous `y` | [Statistics & ML](statistics-ml.md) |
| [`mvnpdf`](../fn/mvnpdf.html) | Multivariate Gaussian density at a length-`D` point `x`, with a length-`D` mean vector `mu` and a `(D, D)` covariance matrix `Sigma`, evaluated through `Sigma`'s Cholesky factor rather than.. | [Statistics & ML](statistics-ml.md) |

## N

| | | |
|---|---|---|
| [`n_permutations`](../fn/n_permutations.html) | Number of ordered selections `n! / (n-k)!` for non-negative integers, exact; `k` defaults to `n` | [Core maths](core-math.md) |
| [`nadam`](../fn/nadam.html) | The Adam family of per-parameter adaptive-learning-rate optimizers, given `params` (a Tensor to optimize) and a learning rate `lr` (a number, default 0.001, or 0.002 for `nadam` and.. | [Statistics & ML](statistics-ml.md) |
| [`naive_bayes_model`](../fn/naive_bayes_model.html) | Gaussian naive Bayes classifier on an `N`-row, `D`-column `X` and the `N` class labels `y` | [Statistics & ML](statistics-ml.md) |
| [`nand`](../fn/nand.html) | `not (a and b)`: a `bool` for single values read by truthiness, element by element on arrays | [Collections & strings](collections-strings.md) |
| [`native_call`](../fn/native_call.html) | Calls the C function `name` in a `load_library` handle, with its C `signature` stated as a string, because a library does not record its argument types | [File I/O](file-io.md) |
| [`nbincdf`](../fn/nbincdf.html) | Cumulative negative binomial distribution `P(X <= k)`, a step function of `floor(k)` | [Statistics & ML](statistics-ml.md) |
| [`nbinfit`](../fn/nbinfit.html) | Maximum-likelihood fit: a result with the named parameters `r`, `p`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`nbininv`](../fn/nbininv.html) | Inverse of `nbincdf`: the smallest support point whose CDF reaches `q` (so `nbininv(nbincdf(k, ...), ...)` is `k`), for `q` in `[0, 1]` (outside is an error) | [Statistics & ML](statistics-ml.md) |
| [`nbinpdf`](../fn/nbinpdf.html) | Probability mass of the negative binomial distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k` | [Statistics & ML](statistics-ml.md) |
| [`nbinrnd`](../fn/nbinrnd.html) | Random draws from the negative binomial distribution | [Statistics & ML](statistics-ml.md) |
| [`nbinstat`](../fn/nbinstat.html) | Mean and variance of the negative binomial distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`nbytes`](../fn/nbytes.html) | The number of bytes `s` takes in UTF-8 | [Collections & strings](collections-strings.md) |
| [`nchoosek`](../fn/nchoosek.html) | The binomial coefficient `n` choose `k` for non-negative integers, computed exactly | [Core maths](core-math.md) |
| [`ncol`](../fn/ncol.html) | Returns a `number`: the column count | [Collections & strings](collections-strings.md) |
| [`neighbors`](../fn/neighbors.html) | `has_edge(g, a, b)` returns a `bool`; `neighbors(g, name)` returns a `List` of `Str` node ids | [Collections & strings](collections-strings.md) |
| [`nesterov_sgd`](../fn/nesterov_sgd.html) | Plain stochastic gradient descent (`sgd`) and its look-ahead variant (`nesterov_sgd`, which evaluates the gradient after applying the momentum step rather than before it), given `params` (a.. | [Statistics & ML](statistics-ml.md) |
| [`net_evaluate`](../fn/net_evaluate.html) | Loss, accuracy (classification losses) and sample count over a dataset or over `X` and `y`, in batches | [Statistics & ML](statistics-ml.md) |
| [`newton`](../fn/newton.html) | Returns a single number, the root | [Signal processing](signal-processing.md) |
| [`nextpow2`](../fn/nextpow2.html) | The smallest whole `p` with `2^p >= abs(n)`: `2^nextpow2(1000)` is 1024 | [Core maths](core-math.md) |
| [`nmf`](../fn/nmf.html) | Non-negative matrix factorization `X ≈ W H` of an `N`-row, `D`-column non-negative matrix `X`, by Lee & Seung's multiplicative updates on the Frobenius objective (a negative or non-finite.. | [Statistics & ML](statistics-ml.md) |
| [`nnls`](../fn/nnls.html) | Non-negative least squares by Lawson-Hanson, for when a negative coefficient would be physically meaningless — a concentration, a mass, a relaxation strength | [Core maths](core-math.md) |
| [`nnz`](../fn/nnz.html) | Number of nonzero elements of a scalar, `Vec`, `Mat` or `mask`: `nnz([0, 1, nan, 0, 2])` is `3` (`NaN` is nonzero, as in MATLAB) | [Core maths](core-math.md) |
| [`nor`](../fn/nor.html) | `not (a or b)`: a `bool` for single values read by truthiness, element by element on arrays | [Collections & strings](collections-strings.md) |
| [`norm`](../fn/norm.html) | Euclidean (L2) norm; for a matrix this is the Frobenius norm (every element treated as one long vector), not a matrix operator norm | [Core maths](core-math.md) |
| [`normal`](../fn/normal.html) | Draws from a Gaussian. `mu` (number) is the mean; `sigma` (number) is the standard deviation; `rows` and `cols` (numbers, optional) give the shape of the draw, one number for a vector and.. | [Statistics & ML](statistics-ml.md) |
| [`normalize`](../fn/normalize.html) | Min-max scaling of `X` (a vector, an `N`-row/`D`-column matrix scaled column-wise, or a table scaled per numeric column) to `[0, 1]`: `(x - min) / (max - min)` | [Statistics & ML](statistics-ml.md) |
| [`normcdf`](../fn/normcdf.html) | Normal cumulative distribution `P(X <= x)` at `x` (a number, vector or matrix, elementwise), mean `mu`, standard deviation `sigma` (positive) | [Statistics & ML](statistics-ml.md) |
| [`normfit`](../fn/normfit.html) | Maximum-likelihood fit: a result with the named parameters `mu`, `sigma`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`norminv`](../fn/norminv.html) | Inverse of `normcdf`: the `x` with `normcdf(x) = p`, for probabilities `p` in `[0, 1]` (anything outside is an error, not NaN); `p = 0`/`1` give `-inf`/`inf` | [Statistics & ML](statistics-ml.md) |
| [`normpdf`](../fn/normpdf.html) | Gaussian probability density at `x` (a number or vector, elementwise) with mean `mu` (default 0) and standard deviation `sigma` (default 1) | [Statistics & ML](statistics-ml.md) |
| [`normrnd`](../fn/normrnd.html) | Random draws from the normal distribution | [Statistics & ML](statistics-ml.md) |
| [`normstat`](../fn/normstat.html) | Mean and variance of the normal distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`notch`](../fn/notch.html) | Returns a `Model` (kind `"filter"`, field `sos`, one section) | [Signal processing](signal-processing.md) |
| [`now`](../fn/now.html) | Returns the current time (UTC) as a `Record` with integer fields `.year`, `.month`, `.day`, `.hour`, `.minute`, `.second`, plus `.unix` (number, Unix epoch seconds, for arithmetic) and.. | [Concurrency](concurrency.md) |
| [`nrow`](../fn/nrow.html) | Returns a `number`: the row count | [Collections & strings](collections-strings.md) |
| [`null`](../fn/null.html) | Orthonormal basis of the null space of a real `Mat` (or column `Vec`) `A`, from the SVD: an `n×(n-rank)` `Mat`, so `A*null(A)` is zero to rounding | [Core maths](core-math.md) |
| [`numel`](../fn/numel.html) | Total element count of `x`: `1` for a scalar, its length for a `Vec`/`CVec`/`Signal`, `rows*cols` for a `Mat`, a Unicode-aware character count for a `Str`, and the element/node count for.. | [Core maths](core-math.md) |
| [`nyquist`](../fn/nyquist.html) | The standard EIS plot: `Re(Z)` on x, `-Im(Z)` on y (the impedance-spectroscopy sign convention every EIS instrument uses, so capacitive/inductive behavior plots in the upper half-plane) | [Signal processing](signal-processing.md) |

## O

| | | |
|---|---|---|
| [`ode23`](../fn/ode23.html) | Bogacki-Shampine 3(2), the cheaper low-order pair: better than `ode45` at loose tolerances or when `f` is not smooth | [Signal processing](signal-processing.md) |
| [`ode45`](../fn/ode45.html) | Dormand-Prince 5(4) with adaptive step size and the 4th-order continuous extension, for non-stiff problems | [Signal processing](signal-processing.md) |
| [`ode_stiff`](../fn/ode_stiff.html) | Stiff solver: the Shampine-Reichelt Rosenbrock 2(3) pair (MATLAB's `ode23s`), A-stable, with a forward-difference Jacobian recomputed after every accepted step (n + 1 extra evaluations of.. | [Signal processing](signal-processing.md) |
| [`ols_model`](../fn/ols_model.html) | Fits ordinary least squares with an automatic intercept on an `N`-row, `D`-column feature matrix `X` and a length-`N` target vector `y` | [Statistics & ML](statistics-ml.md) |
| [`one_hot`](../fn/one_hot.html) | One-hot encoding of a length-`N` label vector (numbers or a list of strings) with one column per distinct label in sorted order (numbers ascending, strings in byte order) | [Statistics & ML](statistics-ml.md) |
| [`one_of`](../fn/one_of.html) | A choice among two or more values of any type (text, numbers, ...), or among the items of one list | [Statistics & ML](statistics-ml.md) |
| [`ones`](../fn/ones.html) | A vector or matrix of ones, with the same shape rules as `zeros` above, a pair included | [Core maths](core-math.md) |
| [`ones_like`](../fn/ones_like.html) | A vector or matrix of the same shape as `x` (a `Vec` or `Mat`), filled with one or zero respectively — the shape is read directly from `x`, so it cannot fall out of step with it | [Core maths](core-math.md) |
| [`open_app`](../fn/open_app.html) | Shows a folder's page in a window of its own and answers it with `api=`, until the window is closed; returns `none` | [Windows & forms](windows-forms.md) |
| [`optimizer_step`](../fn/optimizer_step.html) | One optimizer update, for when you are writing the training loop yourself instead of calling `train_loop`: `opt` an optimizer Record (from `sgd`/`adam`/etc.), `grads` the gradient value.. | [Statistics & ML](statistics-ml.md) |
| [`or`](../fn/or.html) | Single values are read by truthiness and give a `bool`; they short-circuit: the right side is not evaluated when the left already decides the answer, so `i < len(xs) and xs[i] > 0` is a.. | [Collections & strings](collections-strings.md) |
| [`ord`](../fn/ord.html) | Returns a one-character `Str` from `chr`, and a `number` — the code point — from `ord` | [Collections & strings](collections-strings.md) |
| [`orth`](../fn/orth.html) | Orthonormal basis of the range (column space) of a real `Mat` `A`: an `m×rank` `Mat` from the left singular vectors, same rank tolerance as `null`; a zero matrix gives an `m×0` `Mat` | [Core maths](core-math.md) |
| [`otsu`](../fn/otsu.html) | Compute-and-apply convenience: `otsu_threshold` followed immediately by `threshold` in one call | [Images](images.md) |
| [`otsu_threshold`](../fn/otsu_threshold.html) | Computes (does not apply) the classic Otsu optimal threshold from `x`'s histogram (`Image` reads per-pixel luma; `Vec`/`Signal` read their own values) | [Images](images.md) |
| [`outer`](../fn/outer.html) | Outer product `u·vᵀ`: a `len(u)×len(v)` `Mat` of `u[i]·v[j]`, whatever the orientation of the two vectors | [Core maths](core-math.md) |
| [`overshoot`](../fn/overshoot.html) | Returns a single number, a percent of the step's own size `abs(final - initial)`: `overshoot` is how far the response travels *past its settled value* in the direction the step was going,.. | [Signal processing](signal-processing.md) |

## P

| | | |
|---|---|---|
| [`pack`](../fn/pack.html) | Returns a byte buffer, a `Vec` of integers in `0..=255` | [Collections & strings](collections-strings.md) |
| [`pad_bytes`](../fn/pad_bytes.html) | The byte buffer filled up to `length` bytes with `value` (0 to 255) on the `"right"` or `"left"` | [Collections & strings](collections-strings.md) |
| [`pad_left`](../fn/pad_left.html) | Pads on the left to `width` characters; a string already that wide is returned unchanged, never truncated | [Collections & strings](collections-strings.md) |
| [`pad_right`](../fn/pad_right.html) | Same parameters and return as `pad_left`, padding on the right instead | [Collections & strings](collections-strings.md) |
| [`page_send`](../fn/page_send.html) | Sends `value` (anything `to_json` can write) to every open page, which gets it with `qu.on(event, function)` | [Concurrency](concurrency.md) |
| [`palette`](../fn/palette.html) | Generates `n` (integer) categorical colours of equal perceptual weight by walking hue at fixed saturation/value | [Plotting](plotting.md) |
| [`panel`](../fn/panel.html) | Selects cell `k` (integer, 1-based, row-major) of a `rows`-by-`cols` (integers) grid as the target for further drawing | [Plotting](plotting.md) |
| [`parallel`](../fn/parallel.html) | Two or more circuits in parallel; admittances add | [Signal processing](signal-processing.md) |
| [`param`](../fn/param.html) | Wraps a plain number, vector, or matrix `v` as a fresh, differentiable Tensor — a new leaf node on the autodiff tape with no inputs of its own, so `grad` treats it as something to.. | [Statistics & ML](statistics-ml.md) |
| [`parse_as`](../fn/parse_as.html) | scanf backwards: `"hello world 12".parse_as("hello world %d")` gives 12 | [Collections & strings](collections-strings.md) |
| [`parse_csv`](../fn/parse_csv.html) | Converts `str` (string, CSV text) to a `Table`, as `read_csv` does with a file and with the same options (*since v0.4.54*) | [File I/O](file-io.md) |
| [`parse_json`](../fn/parse_json.html) | `jsonify`'s inverse. `str` (string) is JSON text — either a `jsonify`/`save`-style `{"type": ...}` envelope, or ordinary JSON from anywhere else (e.g. an HTTP API response), which is mapped.. | [File I/O](file-io.md) |
| [`parse_xml`](../fn/parse_xml.html) | `xmlify`'s inverse. `str` (string) is XML text in `xmlify`'s own element-naming convention | [File I/O](file-io.md) |
| [`partial`](../fn/partial.html) | Returns a function value with the leading arguments fixed: `partial((a, b) := a - b, 10)(3)` is 7 | [Collections & strings](collections-strings.md) |
| [`partial_dependence`](../fn/partial_dependence.html) | Average prediction as one column is moved over its range with the others left as they are | [Statistics & ML](statistics-ml.md) |
| [`particle_filter`](../fn/particle_filter.html) | The specialized constant-velocity tracker: `n_particles` (integer), `initial_state` (a length-`D` position/velocity vector), `process_noise`/`obs_noise` (numbers, the built-in noise levels.. | [Statistics & ML](statistics-ml.md) |
| [`particle_filter_init`](../fn/particle_filter_init.html) | Generic particle filter state: `x0` a length-`D` centre vector, `n` (integer) the particle count scattered around it with spread `spread` (a number, default 1.0), and an optional integer.. | [Statistics & ML](statistics-ml.md) |
| [`path_absolute`](../fn/path_absolute.html) | `path` made absolute against the current directory and normalized | [File I/O](file-io.md) |
| [`path_extension`](../fn/path_extension.html) | The last extension without its dot: `"gz"` for `x.tar.gz`, `""` when there is none | [File I/O](file-io.md) |
| [`path_is_absolute`](../fn/path_is_absolute.html) | Whether `path` (a `Str`, anything else is an error) names a location from its root: `/x`, `\x`, `\server\share` and `C:/x` are, and so are `~/x` and `documents:/x` (v0.4.54), while `x/y`,.. | [File I/O](file-io.md) |
| [`path_join`](../fn/path_join.html) | Joins with one `/` between pieces; a later absolute piece replaces everything before it, as `os.path.join` does | [File I/O](file-io.md) |
| [`path_name`](../fn/path_name.html) | The last component of `path`, extension included: `path_name("a/b/c.txt")` is `"c.txt"` | [File I/O](file-io.md) |
| [`path_normalize`](../fn/path_normalize.html) | Resolves `.` and `..` and repeated separators lexically (the disk is not consulted, so symlinks are not followed and the path need not exist) | [File I/O](file-io.md) |
| [`path_parent`](../fn/path_parent.html) | Everything before the last component (`"a/b"` for `a/b/c.txt`, `"/"` for `/etc`, `""` for a bare name) | [File I/O](file-io.md) |
| [`path_relative_to`](../fn/path_relative_to.html) | The relative path from `base` to `path`, e.g. `../b/x.txt`; `.` for the same location | [File I/O](file-io.md) |
| [`path_split_ext`](../fn/path_split_ext.html) | `(root, ext)` as a two-element `List`: the path without its last extension and that extension without its dot, so `path_split_ext("dir/c.tar.gz")` is `("dir/c.tar", "gz")` | [File I/O](file-io.md) |
| [`path_stem`](../fn/path_stem.html) | The last component without its extension: `"c"` for `a/b/c.txt`; a leading dot is not an extension (`.gitignore` stays whole) | [File I/O](file-io.md) |
| [`pause`](../fn/pause.html) | Waits for Enter, waits for a time, or freezes a timer | [REPL & diagnostics](repl-diagnostics.md) |
| [`pca`](../fn/pca.html) | Projects an `N`-row, `D`-column matrix `X` onto its top `k` principal components (columns mean-centered first) | [Statistics & ML](statistics-ml.md) |
| [`pca_components`](../fn/pca_components.html) | Fits the same PCA as `pca` on `X` and `k`, returning the `(k, D)` loading matrix instead — each row is a unit-length direction in the original `D`-dimensional feature space | [Statistics & ML](statistics-ml.md) |
| [`pca_explained_variance`](../fn/pca_explained_variance.html) | Fits the same PCA as `pca` on `X` and `k`, returning a length-`k` vector giving the fraction of the total variance in `X` that each kept component carries, in decreasing order | [Statistics & ML](statistics-ml.md) |
| [`pca_model`](../fn/pca_model.html) | PCA as a reusable handle: fits the top `k` principal components on an `N`-row, `D`-column matrix `X`, so `.predict(Xnew)` projects new rows onto the same fitted components instead of.. | [Statistics & ML](statistics-ml.md) |
| [`pchip`](../fn/pchip.html) | Returns a FUNCTION (call it: `p = pchip(x, y)`, then `p(0.5)` or `p([0.1, 0.2])`) that is the shape-preserving piecewise cubic Hermite interpolant (Fritsch-Carlson, SciPy's end formula).. | [Signal processing](signal-processing.md) |
| [`peak`](../fn/peak.html) | `max(abs(x))` over every element of `x` — a scalar, `Vec`, or `Mat`/`Signal`, flattened | [Core maths](core-math.md) |
| [`peek`](../fn/peek.html) | On a `fifo` handle `q`: `push(q, x)` adds `x` at the back (returns `Nothing`); `pop(q)` removes and returns the front element; `peek(q)` looks at it without removing | [Collections & strings](collections-strings.md) |
| [`peek_byte`](../fn/peek_byte.html) | Looks at the next raw byte of `f` (any readable byte source) without consuming it | [File I/O](file-io.md) |
| [`peek_char`](../fn/peek_char.html) | Looks at the next character of `f` (any readable byte source) without consuming it | [File I/O](file-io.md) |
| [`peek_line`](../fn/peek_line.html) | Looks at the next line of `f` (any readable byte source) without consuming it | [File I/O](file-io.md) |
| [`percentile`](../fn/percentile.html) | Same computation as `quantile`, with `p` on a `0..100` scale instead of `0..1` (`p=50` is the median) | [Core maths](core-math.md) |
| [`periodic_profile`](../fn/periodic_profile.html) | Returns a length-`n_bins` real vector, one summary statistic per bin | [Signal processing](signal-processing.md) |
| [`periodogram`](../fn/periodogram.html) | Returns a `spectrum` of `N/2 + 1` one-sided bins stamped `norm = "density"`, same scaling as `welch` (changed in v0.2.4 from a bare vector, back-compatibly — see `welch`) | [Signal processing](signal-processing.md) |
| [`permutation_importance`](../fn/permutation_importance.html) | Shuffles one column of an `N`-row, `D`-column `X` at a time and re-scores an already-fitted model Record `model` against the matching length-`N` target `y`, over `n_repeats` shuffles per.. | [Statistics & ML](statistics-ml.md) |
| [`permutations`](../fn/permutations.html) | All orderings of a list. `xs` is a `Vec` or `List` of anything | [Collections & strings](collections-strings.md) |
| [`phase`](../fn/phase.html) | Complex argument — the angle from the positive real axis, in radians (`atan2(im, re)`) — on a `Complex`/`CVec`/`CMat`; on a signed real scalar or real `Vec`/`Mat` it degrades to `0` for a.. | [Core maths](core-math.md) |
| [`phase_delay`](../fn/phase_delay.html) | The phase delay `-θ(ω)/ω` in samples, with `group_delay`'s arguments and frequency axis: how far a steady sinusoid at each frequency is shifted | [Signal processing](signal-processing.md) |
| [`pick_file`](../fn/pick_file.html) | Asks for a file with the dialog of the system and returns its path, or `none` when it was cancelled | [Windows & forms](windows-forms.md) |
| [`pick_folder`](../fn/pick_folder.html) | The same for a folder. *Added in v0.4.52* | [Windows & forms](windows-forms.md) |
| [`pid_init`](../fn/pid_init.html) | A discrete PID controller's initial state | [Signal processing](signal-processing.md) |
| [`pie`](../fn/pie.html) | Ordinary pie chart, called like `donut`: `values` a Vec of numbers, and optional names of the slices as a list or one string after another, as in `pie([30, 20, 50], ["a", "b", "c"])` | [Plotting](plotting.md) |
| [`pinv`](../fn/pinv.html) | Moore-Penrose pseudo-inverse (SVD-based) of `A`, an `r×c` `Mat` or `CMat` | [Core maths](core-math.md) |
| [`pipeline`](../fn/pipeline.html) | Composes one or more stage names (strings naming functions already defined in the program) into a single unfitted pipeline spec — every stage but the last must be a function `(X) -> X`; the.. | [Statistics & ML](statistics-ml.md) |
| [`pivot`](../fn/pivot.html) | From long to wide: a row for each value of the column `rows`, a column for each value of `columns`, and in the cells what `values` holds there; rows and columns are sorted | [Collections & strings](collections-strings.md) |
| [`plot`](../fn/plot.html) | Draws a basic line (or, with a positional or `marker=` marker string such as `"o"`, a scatter-style) plot of `y` versus `x` | [Plotting](plotting.md) |
| [`plot_compare`](../fn/plot_compare.html) | True and predicted over time (or any `x=`), with a band of one standard deviation of the error around the prediction | [Statistics & ML](statistics-ml.md) |
| [`plot_confusion`](../fn/plot_confusion.html) | Confusion matrix as a labelled heatmap with the count in each cell and the accuracy in the title (rows are the actual class, columns the predicted one) | [Statistics & ML](statistics-ml.md) |
| [`plot_history`](../fn/plot_history.html) | Training and validation loss per epoch with the best validation epoch marked, and a second panel with validation accuracy when the model has one | [Statistics & ML](statistics-ml.md) |
| [`plot_lime`](../fn/plot_lime.html) | Bar chart of a LIME explanation's weights; the title gives the model's prediction and the local fit's | [Statistics & ML](statistics-ml.md) |
| [`plot_pr`](../fn/plot_pr.html) | Precision-recall curve with the no-skill line and average precision in the legend | [Statistics & ML](statistics-ml.md) |
| [`plot_pred_vs_true`](../fn/plot_pred_vs_true.html) | Predicted against true values with the y = x line; R2 and RMSE in the title | [Statistics & ML](statistics-ml.md) |
| [`plot_residuals`](../fn/plot_residuals.html) | Two panels: residual against predicted value with a zero line (mean and standard deviation in the title), and a histogram of the residuals | [Statistics & ML](statistics-ml.md) |
| [`plot_rewards`](../fn/plot_rewards.html) | Episode returns of a `dqn`/`ppo`/`reinforce` agent (or a plain vector of returns) with a moving average and a band of one standard deviation over `window` episodes (default one twentieth of.. | [Statistics & ML](statistics-ml.md) |
| [`plot_roc`](../fn/plot_roc.html) | ROC curve with the chance diagonal and the AUC in the legend | [Statistics & ML](statistics-ml.md) |
| [`plot_shap`](../fn/plot_shap.html) | Bar chart of the mean absolute SHAP value per feature, largest first | [Statistics & ML](statistics-ml.md) |
| [`plot_tune`](../fn/plot_tune.html) | A `tune(...)` result: every trial's value with the best so far, and the parameter importances as bars | [Statistics & ML](statistics-ml.md) |
| [`pls_model`](../fn/pls_model.html) | Partial least squares regression (PLS2, NIPALS) with `k` components on centered `X` (`N` x `D`) and `Y` (a length-`N` vector or an `N` x `Q` matrix) | [Statistics & ML](statistics-ml.md) |
| [`pmap`](../fn/pmap.html) | Returns a `List`: `f` applied to every element | [Collections & strings](collections-strings.md) |
| [`point`](../fn/point.html) | Marks a single position `(x, y)` (numbers, data units) with a dot | [Plotting](plotting.md) |
| [`poisscdf`](../fn/poisscdf.html) | Cumulative Poisson distribution `P(X <= k)`, a step function of `floor(k)` | [Statistics & ML](statistics-ml.md) |
| [`poissfit`](../fn/poissfit.html) | Maximum-likelihood fit: a result with the named parameters `lambda`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`poissinv`](../fn/poissinv.html) | Inverse of `poisscdf`: the smallest support point whose CDF reaches `p` (so `poissinv(poisscdf(k, ...), ...)` is `k`), for `p` in `[0, 1]` (outside is an error) | [Statistics & ML](statistics-ml.md) |
| [`poisson`](../fn/poisson.html) | Exact Poisson draws. `lambda` (a positive number) is the rate, which is also the mean and the variance of the result; `rows` and `cols` (numbers, optional) give the shape of the draw, one.. | [Statistics & ML](statistics-ml.md) |
| [`poisspdf`](../fn/poisspdf.html) | Probability mass of the Poisson distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k` | [Statistics & ML](statistics-ml.md) |
| [`poissrnd`](../fn/poissrnd.html) | Random draws from the Poisson distribution | [Statistics & ML](statistics-ml.md) |
| [`poisstat`](../fn/poisstat.html) | Mean and variance of the Poisson distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`polarplot`](../fn/polarplot.html) | Converts polar coordinates `theta` (Vec of numbers, radians) and `r` (Vec of numbers, radius) to Cartesian (`x=r·cos θ`, `y=r·sin θ`) and draws an ordinary line/scatter series | [Plotting](plotting.md) |
| [`poles`](../fn/poles.html) | Returns a complex vector (`CVec`), one entry per pole across all sections/taps | [Signal processing](signal-processing.md) |
| [`poly`](../fn/poly.html) | Coefficients (highest power first, leading `1`) of the monic polynomial with the roots `r`, a `Vec`, `CVec` or scalar; `poly([])` is `[1]` | [Statistics & ML](statistics-ml.md) |
| [`polyder`](../fn/polyder.html) | Derivative of the polynomial with real coefficient `Vec` `p` (highest power first); returns a `Vec` one shorter than `p` with leading zeros removed, and `[0]` for a constant | [Statistics & ML](statistics-ml.md) |
| [`polyfit`](../fn/polyfit.html) | Fits a least-squares polynomial of the given integer `degree` to a length-`N` vector `x` and a length-`N` vector `y` | [Statistics & ML](statistics-ml.md) |
| [`polygon`](../fn/polygon.html) | Draws a closed shape connecting the points `(xs[i], ys[i])` in order and back to the first | [Plotting](plotting.md) |
| [`polyint`](../fn/polyint.html) | Antiderivative of the polynomial with real coefficient `Vec` `p`: a `Vec` one longer than `p`, whose last entry is the constant of integration `k` (a number, default `0`) | [Statistics & ML](statistics-ml.md) |
| [`polynomial_features`](../fn/polynomial_features.html) | Expands the columns of `X` (a vector is one column) into every product of total degree 1 to `degree`, degree by degree and by column index within a degree: for columns `a, b` at degree 2,.. | [Statistics & ML](statistics-ml.md) |
| [`polyval`](../fn/polyval.html) | Evaluates a coefficient vector `coeffs` (as returned by `polyfit`, highest-degree first) at `x`, either a single number or a length-`N` vector, by Horner's method | [Statistics & ML](statistics-ml.md) |
| [`pool`](../fn/pool.html) | Returns a `Pool` handle, unregistered and scoped to wherever it's used | [Concurrency](concurrency.md) |
| [`pop`](../fn/pop.html) | On a `fifo` handle `q`: `push(q, x)` adds `x` at the back (returns `Nothing`); `pop(q)` removes and returns the front element; `peek(q)` looks at it without removing | [Collections & strings](collections-strings.md) |
| [`pop_back`](../fn/pop_back.html) | Removes and returns the element from the front (`pop_front`) or back (`pop_back`) in O(1) | [Collections & strings](collections-strings.md) |
| [`pop_front`](../fn/pop_front.html) | Removes and returns the element from the front (`pop_front`) or back (`pop_back`) in O(1) | [Collections & strings](collections-strings.md) |
| [`porous`](../fn/porous.html) | `sqrt(Rp Zi)/tanh(sqrt(Rp/Zi))`, `Zi = 1/(Q (jw)^n)` — de Levie porous electrode | [Signal processing](signal-processing.md) |
| [`pos_of`](../fn/pos_of.html) | The character position, counted from 0, of a line and column that are both counted from 1 | [Collections & strings](collections-strings.md) |
| [`positional_layer`](../fn/positional_layer.html) | Adds sinusoidal position encoding to a sequence | [Statistics & ML](statistics-ml.md) |
| [`pow`](../fn/pow.html) | The operators as named functions, so an operation can be passed where a name is what you can pass | [Core maths](core-math.md) |
| [`pow2db`](../fn/pow2db.html) | Returns the same shape: `10*log10(x)` | [Signal processing](signal-processing.md) |
| [`powerset`](../fn/powerset.html) | All `2^n` subsets of `xs` as a `List` of rows: by size (the empty set first), and within a size in input-position order: `powerset([1, 2, 3])` is `([], [1], [2], [3], [1,2], [1,3], [2,3],.. | [Collections & strings](collections-strings.md) |
| [`ppo`](../fn/ppo.html) | Proximal policy optimisation: learns the action probabilities and a value network, in rounds of at least `horizon` steps | [Statistics & ML](statistics-ml.md) |
| [`pr_curve`](../fn/pr_curve.html) | Precision-recall curve of `score` against 0/1 labels `actual` | [Statistics & ML](statistics-ml.md) |
| [`preciseTimer`](../fn/preciseTimer.html) | Makes a timer object that can be started, paused and read on its own | [REPL & diagnostics](repl-diagnostics.md) |
| [`precision`](../fn/precision.html) | Classification metrics on a length-`N` vector of true labels `actual` and a length-`N` vector of predicted labels `predicted`, each returning a single number macro-averaged over every class.. | [Statistics & ML](statistics-ml.md) |
| [`predict`](../fn/predict.html) | Applies a fitted `model` to `M` new rows (same `D` columns as in the fit; one point may be a plain vector) | [Statistics & ML](statistics-ml.md) |
| [`primes`](../fn/primes.html) | All primes `<= n` as an ascending `Vec`, by a sieve of Eratosthenes; `n < 2` gives an empty `Vec` | [Core maths](core-math.md) |
| [`print`](../fn/print.html) | Writes its arguments, space-separated, and a newline, to stdout | [Collections & strings](collections-strings.md) |
| [`printf`](../fn/printf.html) | `sprintf` that prints the result, with no newline added (write `\n` yourself), like C | [Collections & strings](collections-strings.md) |
| [`printtex`](../fn/printtex.html) | Same conversion as `tex(x)` on value `x` (number, Vec, Mat, or complex), but prints it directly instead of returning a string | [Plotting](plotting.md) |
| [`process`](../fn/process.html) | Returns the processed signal, applying `p`'s function block by block and carrying state across the block boundaries | [Signal processing](signal-processing.md) |
| [`process_is_running`](../fn/process_is_running.html) | Whether the program of the handle `p` still runs: true or false | [File I/O](file-io.md) |
| [`process_kill`](../fn/process_kill.html) | Stops the program of the handle `p` | [File I/O](file-io.md) |
| [`process_pid`](../fn/process_pid.html) | The process id of the program of the handle `p`, a number | [File I/O](file-io.md) |
| [`process_poll`](../fn/process_poll.html) | Asks without waiting whether the program of the handle `p` has ended | [File I/O](file-io.md) |
| [`process_read`](../fn/process_read.html) | What the program of the handle `p` has printed since the last call, as a string, without waiting; empty when there is nothing new | [File I/O](file-io.md) |
| [`process_read_line`](../fn/process_read_line.html) | Waits for the next line the program prints and returns it without its line break | [File I/O](file-io.md) |
| [`process_read_stderr`](../fn/process_read_stderr.html) | The same for what it has written to its error output | [File I/O](file-io.md) |
| [`process_spawn`](../fn/process_spawn.html) | Starts a program and goes on at once; returns a handle for the functions below | [File I/O](file-io.md) |
| [`process_wait`](../fn/process_wait.html) | Waits until the program of the handle `p` has ended and returns the record of `exec` | [File I/O](file-io.md) |
| [`process_write`](../fn/process_write.html) | Sends `text` (a string) to the input of a program started with `stdin=true`, at once; most programs wait for the `\n` at the end of a line | [File I/O](file-io.md) |
| [`processor`](../fn/processor.html) | Returns a `Model` (kind `"processor"`) with fields `fn`, `block`, `latency` (samples), `stateful`, plus `state` when stateful and `rate`/`latency_ms` when a rate was given | [Signal processing](signal-processing.md) |
| [`prod`](../fn/prod.html) | Product of every element of `x` — a scalar, `Vec`, or `Mat`/`Signal`, real only (unlike `sum`, does not accept a `CVec`/`CMat`) | [Core maths](core-math.md) |
| [`profile_end`](../fn/profile_end.html) | Closes the window and returns a `Record` with fields `time` (elapsed seconds) and `mem` (RSS delta in bytes, `NaN` if either sample was `NaN`, e.g. on an unsupported platform) | [REPL & diagnostics](repl-diagnostics.md) |
| [`profile_start`](../fn/profile_start.html) | Starts a named profiling window and returns a `Record` handle -- `t0` (wall-clock seconds) and `mem0` (RSS bytes, `NaN` if unsupported) -- to pass unmodified to `profile_end` | [REPL & diagnostics](repl-diagnostics.md) |
| [`profile_stats`](../fn/profile_stats.html) | `profiling_mode` takes one argument, a boolean (`true` to start recording, `false` to stop), and returns `none` | [REPL & diagnostics](repl-diagnostics.md) |
| [`profiling_mode`](../fn/profiling_mode.html) | `profiling_mode` takes one argument, a boolean (`true` to start recording, `false` to stop), and returns `none` | [REPL & diagnostics](repl-diagnostics.md) |
| [`program_file`](../fn/program_file.html) | The full path of a file or folder that belongs to the program: inside the built program, else beside the script | [Windows & forms](windows-forms.md) |
| [`program_folder`](../fn/program_folder.html) | The folder in which the script or the built program lies; at the prompt the current folder | [Windows & forms](windows-forms.md) |
| [`progress`](../fn/progress.html) | A tqdm-style progress bar, called once per loop iteration: `i` is the 0-based index (`0` through `n - 1`), `n` is the total count | [REPL & diagnostics](repl-diagnostics.md) |
| [`proper`](../fn/proper.html) | Uppercases every word's first character, lowercases the rest — VB's `StrConv(s, vbProperCase)` | [Collections & strings](collections-strings.md) |
| [`psd`](../fn/psd.html) | Returns a `spectrum` of `nfft/2 + 1` one-sided bins stamped `norm = "density"`, the Welch PSD in SciPy's `"density"` scaling, exactly as `welch` does — literally the same code path, so.. | [Signal processing](signal-processing.md) |
| [`pt`](../fn/pt.html) | Length units as functions for `figure_size(mm(180), mm(120))`, converting a scalar `v` (millimetres/centimetres/inches/points as named) to the figure's own coordinate space — a tenth of a.. | [Core maths](core-math.md) |
| [`pulse_frequency`](../fn/pulse_frequency.html) | Returns a single number: the mean interval between successive rising crossings (`pulse_period`) or its reciprocal (`pulse_frequency`) — seconds and Hz for a `Signal`, samples and.. | [Signal processing](signal-processing.md) |
| [`pulse_period`](../fn/pulse_period.html) | Returns a single number: the mean interval between successive rising crossings (`pulse_period`) or its reciprocal (`pulse_frequency`) — seconds and Hz for a `Signal`, samples and.. | [Signal processing](signal-processing.md) |
| [`pulse_width`](../fn/pulse_width.html) | Returns a single number: the mean width of the complete pulses, in seconds for a `Signal` and samples otherwise | [Signal processing](signal-processing.md) |
| [`pump_watches`](../fn/pump_watches.html) | Checks every registered `watch ... end` (§ Watches, below) exactly ONCE, right now, against its real current external state, firing the body of any whose state has genuinely changed since.. | [Concurrency](concurrency.md) |
| [`push`](../fn/push.html) | On a `fifo` handle `q`: `push(q, x)` adds `x` at the back (returns `Nothing`); `pop(q)` removes and returns the front element; `peek(q)` looks at it without removing | [Collections & strings](collections-strings.md) |
| [`push_all`](../fn/push_all.html) | Pushes every element of a vector or list `values` onto the ring or `fifo` `r`, oldest first, overwriting the oldest elements as needed (counted in `ring_overflow`) | [Collections & strings](collections-strings.md) |
| [`push_back`](../fn/push_back.html) | Grows `l` at the back (`push_back`) or front (`push_front`) in O(1) | [Collections & strings](collections-strings.md) |
| [`push_front`](../fn/push_front.html) | Grows `l` at the back (`push_back`) or front (`push_front`) in O(1) | [Collections & strings](collections-strings.md) |
| [`pwd`](../fn/pwd.html) | `cur_dir` says what it gives back and `pwd` is what anyone who has used a shell types first, so both spellings exist rather than one being renamed out from under existing scripts | [File I/O](file-io.md) |
| [`pwl`](../fn/pwl.html) | Continuous piecewise-linear least-squares fit through equal-length numeric Vecs `x`, `y` | [Plotting](plotting.md) |
| [`pwm`](../fn/pwm.html) | Natural-sampling pulse-width modulation: `modulator` is a Vec of numbers (any signal, conventionally in `[-1, 1]`), `carrier_freq` and `fs` are numbers (Hz) | [Plotting](plotting.md) |
| [`python_exec`](../fn/python_exec.html) | Runs `code` (string, source in the guest language) as a subprocess | [File I/O](file-io.md) |
| [`pzplot`](../fn/pzplot.html) | Pole-zero plot (MATLAB's `zplane` concept): an `x` marker at each pole, `o` at each zero, and the unit circle as a reference polyline, titled with the filter's stability verdict | [Signal processing](signal-processing.md) |

## Q

| | | |
|---|---|---|
| [`q_learning`](../fn/q_learning.html) | Tabular temporal-difference learning on a `gridworld_env` `env` for an integer number of `episodes`, with learning rate `alpha`, discount factor `gamma`, and epsilon-greedy exploration rate.. | [Statistics & ML](statistics-ml.md) |
| [`qam_demodulate`](../fn/qam_demodulate.html) | Nearest-constellation-point decision, the exact inverse of `qam_modulate` on clean symbols | [Signal processing](signal-processing.md) |
| [`qam_modulate`](../fn/qam_modulate.html) | Maps each group of `log2(order)` bits to one point of the standard Gray-coded square constellation — the first half of the group labels the in-phase level, the second half the quadrature one | [Signal processing](signal-processing.md) |
| [`qda_model`](../fn/qda_model.html) | Quadratic discriminant analysis: like `lda_model` but each class has its own covariance, so the boundaries are quadratic | [Statistics & ML](statistics-ml.md) |
| [`qqplot`](../fn/qqplot.html) | Is `x` normal? Draws its values against those that a normal distribution would give: points on the grey line say yes, ends that bend away say how it differs | [Statistics & ML](statistics-ml.md) |
| [`qr`](../fn/qr.html) | Thin QR decomposition of `A` (`r×c` `Mat`), `A = Q·R` | [Core maths](core-math.md) |
| [`quad`](../fn/quad.html) | Adaptive Gauss-Kronrod (G7K15, QUADPACK's rule and error scaling) integral of `f(x)` over `[a, b]`; `f` takes and returns a number | [Signal processing](signal-processing.md) |
| [`quad_info`](../fn/quad_info.html) | `quad` returning a record `{value, error, nfev, intervals, status}` instead of failing: `error` is the estimated absolute error, `nfev` the number of evaluations of `f`, `status` is `"ok"`,.. | [Signal processing](signal-processing.md) |
| [`quadprog`](../fn/quadprog.html) | Convex quadratic programming: minimises `0.5 x'Hx + f'x` subject to `A x <= b`, `Aeq x = beq` and `lb <= x <= ub`, with the same constraint conventions, bound defaults (`-Inf`/`+Inf`) and.. | [Signal processing](signal-processing.md) |
| [`quantile`](../fn/quantile.html) | Linear-interpolation quantile (NumPy's default `interpolation="linear"` method) | [Core maths](core-math.md) |
| [`quantile_normalize`](../fn/quantile_normalize.html) | Rank-based scaling of `X` (vector, matrix column-wise, or table per numeric column): each value is replaced by its rank against its own column, rescaled uniform onto `[0, 1]` | [Statistics & ML](statistics-ml.md) |
| [`queue`](../fn/queue.html) | Creates an empty deferred-job list | [Concurrency](concurrency.md) |
| [`quick_mlp`](../fn/quick_mlp.html) | Fits a neural network with one hidden layer of `clamp(2*D, 8, 64)` units in one call, on an `N`-row, `D`-column `X` and a length-`N` target `y` | [Statistics & ML](statistics-ml.md) |
| [`qwen_layer`](../fn/qwen_layer.html) | Qwen/Llama-style causal decoder block: RMSNorm, grouped-query attention with rotary position embeddings and query/key/value biases, then a SwiGLU feed-forward (`ff` defaults to 8/3 of the.. | [Statistics & ML](statistics-ml.md) |

## R

| | | |
|---|---|---|
| [`r2`](../fn/r2.html) | Coefficient of determination, `1 - sum of squared errors / sum of squared deviations of actual from its mean` | [Statistics & ML](statistics-ml.md) |
| [`rad2deg`](../fn/rad2deg.html) | Degrees to radians and back, element by element | [Core maths](core-math.md) |
| [`radam`](../fn/radam.html) | Newer optimizers, written as recipes for `fit(optimizer=...)` and for `dqn`/`ppo`/`reinforce` | [Statistics & ML](statistics-ml.md) |
| [`raincloud`](../fn/raincloud.html) | Allen et al. (2019) raincloud plot: one group per argument (each a Vec of numbers) at `x = 0, 1, 2, ...`, each rendered as a Gaussian KDE "cloud" + boxplot + jittered raw points ("rain") | [Plotting](plotting.md) |
| [`rand`](../fn/rand.html) | Draws from the uniform distribution on `[0, 1)` | [Statistics & ML](statistics-ml.md) |
| [`randi`](../fn/randi.html) | Draws random integers. `lo` (number) is the smallest value that can come out; `hi` (number) is the largest, inclusive at both ends (MATLAB's convention, not NumPy's half-open one, so.. | [Statistics & ML](statistics-ml.md) |
| [`randn`](../fn/randn.html) | Draws from the standard normal distribution (mean 0, std 1), same `rows`/`cols`/`seed=` shape as `rand` | [Statistics & ML](statistics-ml.md) |
| [`random_forest_model`](../fn/random_forest_model.html) | `n_trees` CART trees on an `N`-row, `D`-column `X` and length-`N` `y`, each grown on its own bootstrap sample of the rows and on `ceil(sqrt(D))` random columns at each split | [Statistics & ML](statistics-ml.md) |
| [`random_walk`](../fn/random_walk.html) | Generates a discretized Wiener-process path: `n_steps` (a positive integer) increments, each drawn `~ Normal(drift, volatility)`, cumulatively summed, with an optional integer `seed=` | [Statistics & ML](statistics-ml.md) |
| [`randperm`](../fn/randperm.html) | The numbers 0 to `n-1` in random order, or `k` of them | [Statistics & ML](statistics-ml.md) |
| [`range`](../fn/range.html) | Inclusive numeric range as a `Vec`, from `a` to `b` (both scalars) in increments of `step` (an optional positional scalar, default `1` — `step=` as a keyword is rejected, unlike most.. | [Core maths](core-math.md) |
| [`range_decode`](../fn/range_decode.html) | Inverse of `range_encode`: `enc` is the `Record` that call returned; `as_str` (named boolean, default `false`) asks for text instead of bytes | [File I/O](file-io.md) |
| [`range_encode`](../fn/range_encode.html) | Byte-oriented adaptive range coding of `data` (a `Str`, or a `Vec` of 0-255 byte values) | [File I/O](file-io.md) |
| [`rank`](../fn/rank.html) | Numerical rank of `A` (an `r×c` `Mat` or `CMat`) — the count of singular values clearing the tolerance | [Core maths](core-math.md) |
| [`ranksum`](../fn/ranksum.html) | Mann-Whitney test, also called Wilcoxon rank sum test: does one of two samples tend to larger values? It only uses the order, so outliers and any shape are fine | [Statistics & ML](statistics-ml.md) |
| [`rans_decode`](../fn/rans_decode.html) | Inverse of `rans_encode`: `enc` is the `Record` that call returned; `as_str` (named boolean, default `false`) asks for text instead of bytes | [File I/O](file-io.md) |
| [`rans_encode`](../fn/rans_encode.html) | rANS entropy coding of `data` (a `Str`, or a `Vec` of 0-255 byte values) — a static frequency table, unlike `range_encode`'s adaptive model, so the table travels with the payload | [File I/O](file-io.md) |
| [`rcond`](../fn/rcond.html) | Reciprocal condition number of a square matrix in the 1-norm, `1 / (norm(A, 1) * norm(inv(A), 1))`, between `0` (singular) and `1` (perfectly conditioned, `rcond(eye(n)) = 1`), the quantity.. | [Core maths](core-math.md) |
| [`re`](../fn/re.html) | Real component of a `Complex`/`CVec`/`CMat` (identity — `x` passed through unchanged — when `x` is already real) | [Core maths](core-math.md) |
| [`read`](../fn/read.html) | `swap` atomically exchanges front and back (returns `Nothing`); `read` returns the stable front value | [Collections & strings](collections-strings.md) |
| [`read_all`](../fn/read_all.html) | Reads every remaining byte from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_all_text`](../fn/read_all_text.html) | Reads `path` (string) in full. Returns the whole file's content as one string | [File I/O](file-io.md) |
| [`read_array`](../fn/read_array.html) | Reads a whole binary file as one typed array, without an explicit `fopen` | [File I/O](file-io.md) |
| [`read_bin`](../fn/read_bin.html) | Reads up to `n` (a number) raw bytes from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_bit`](../fn/read_bit.html) | Reads one bit from `f` (any readable byte source), MSB-first, advancing a sub-byte cursor that only moves to the next byte once all 8 bits of it are consumed | [File I/O](file-io.md) |
| [`read_byte`](../fn/read_byte.html) | Reads one raw byte from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_bytes`](../fn/read_bytes.html) | Reads up to `n` bytes from any byte source, as a vector of 0-255 | [Concurrency](concurrency.md) |
| [`read_char`](../fn/read_char.html) | Reads one character from `f` (any readable byte source), UTF-8 aware | [File I/O](file-io.md) |
| [`read_chars`](../fn/read_chars.html) | Reads exactly `n` (number, count of Unicode characters, UTF-8 aware) characters from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_csv`](../fn/read_csv.html) | Reads a CSV file into a `Table` | [File I/O](file-io.md) |
| [`read_data`](../fn/read_data.html) | Reads a `.csv`, `.json`, `.bin`, `.npy`, `.npz` or `.mat` file, chosen by the ending | [File I/O](file-io.md) |
| [`read_double`](../fn/read_double.html) | Reads a 64-bit IEEE-754 float from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_entry`](../fn/read_entry.html) | Reads one member without unpacking anything | [File I/O](file-io.md) |
| [`read_float`](../fn/read_float.html) | Reads a 32-bit IEEE-754 float from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_frame`](../fn/read_frame.html) | Reads the next good frame from any byte source and returns it, or `none` when none arrives in time | [Concurrency](concurrency.md) |
| [`read_input`](../fn/read_input.html) | Reads one line of interactive input, returned as a string with its trailing newline stripped | [File I/O](file-io.md) |
| [`read_int`](../fn/read_int.html) | The width-as-a-value counterpart of the fixed-width family above: reads `bytes` (a number, `1`/`2`/`4`/`8` only) from `f` (any readable byte source) and decodes them as an integer, with.. | [File I/O](file-io.md) |
| [`read_int16`](../fn/read_int16.html) | Reads a signed 16-bit integer from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_int32`](../fn/read_int32.html) | Reads a signed 32-bit integer from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_int64`](../fn/read_int64.html) | Reads a signed 64-bit integer from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_int8`](../fn/read_int8.html) | Reads a signed 8-bit integer from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_line`](../fn/read_line.html) | Reads one line from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_mat`](../fn/read_mat.html) | Reads a MATLAB `.mat` file (via the `matfile` crate) without needing a MATLAB installation | [File I/O](file-io.md) |
| [`read_npy`](../fn/read_npy.html) | Reads a NumPy `.npy` file (format versions 1-3, little- or big-endian, C or Fortran order) without NumPy | [File I/O](file-io.md) |
| [`read_npz`](../fn/read_npz.html) | Reads a NumPy `.npz` archive (stored or DEFLATE members, CRC-checked) as a record with one field per array, named without the `.npy` suffix; each array is converted as `read_npy` does | [File I/O](file-io.md) |
| [`read_struct`](../fn/read_struct.html) | Reads one fixed-width binary record from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_structs`](../fn/read_structs.html) | Reads up to `n` (number) fixed-width binary records from `f` (any readable byte source), using the same `fields` layout `read_struct` takes | [File I/O](file-io.md) |
| [`read_text`](../fn/read_text.html) | Reads `path` (string) in full. Returns the whole file's content as one string | [File I/O](file-io.md) |
| [`read_uint16`](../fn/read_uint16.html) | Reads an unsigned 16-bit integer from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_uint32`](../fn/read_uint32.html) | Reads an unsigned 32-bit integer from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_uint64`](../fn/read_uint64.html) | Reads an unsigned 64-bit integer from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_uint8`](../fn/read_uint8.html) | Reads an unsigned 8-bit integer from `f` (any readable byte source) | [File I/O](file-io.md) |
| [`read_until`](../fn/read_until.html) | Reads from `f` (any readable byte source) up to and including the next occurrence of `delimiter` (string), consuming it | [File I/O](file-io.md) |
| [`read_values`](../fn/read_values.html) | Reads `n` (number, count) typed values from an already-open handle | [File I/O](file-io.md) |
| [`read_version`](../fn/read_version.html) | The content of one saved version of `path` as a `Str` | [File I/O](file-io.md) |
| [`real`](../fn/real.html) | Real component of a `Complex`/`CVec`/`CMat` (identity — `x` passed through unchanged — when `x` is already real) | [Core maths](core-math.md) |
| [`rearm`](../fn/rearm.html) | Allows one more firing of a used-up handler and returns `true`; returns `false`, adding nothing, if a firing was still left | [REPL & diagnostics](repl-diagnostics.md) |
| [`recall`](../fn/recall.html) | Classification metrics on a length-`N` vector of true labels `actual` and a length-`N` vector of predicted labels `predicted`, each returning a single number macro-averaged over every class.. | [Statistics & ML](statistics-ml.md) |
| [`rect`](../fn/rect.html) | Draws an axis-aligned rectangle | [Plotting](plotting.md) |
| [`rectangle`](../fn/rectangle.html) | Draws an axis-aligned rectangle | [Plotting](plotting.md) |
| [`reduce`](../fn/reduce.html) | Returns the final accumulated value (whatever type `f` produces) | [Collections & strings](collections-strings.md) |
| [`reflection_coefficient`](../fn/reflection_coefficient.html) | Returns `Γ = (z - z0)/(z + z0)`, complex | [Signal processing](signal-processing.md) |
| [`regex_count`](../fn/regex_count.html) | Returns a `number`: how many non-overlapping matches occur | [Collections & strings](collections-strings.md) |
| [`regex_find`](../fn/regex_find.html) | Returns a `Str` (the first match) or `none` — not an empty string, so "matched empty" and "did not match" stay apart | [Collections & strings](collections-strings.md) |
| [`regex_find_all`](../fn/regex_find_all.html) | Returns a `List` of `Str` — every match, in order | [Collections & strings](collections-strings.md) |
| [`regex_groups`](../fn/regex_groups.html) | Returns a `List` of `Str` — the capture groups of the first match, group 1 onward; a group that did not participate is an empty string | [Collections & strings](collections-strings.md) |
| [`regex_match`](../fn/regex_match.html) | Returns a `bool`: whether the pattern occurs anywhere in `s` | [Collections & strings](collections-strings.md) |
| [`regex_replace`](../fn/regex_replace.html) | Replaces every match of the regular expression `pattern` in `s` with `repl` | [Collections & strings](collections-strings.md) |
| [`regex_split`](../fn/regex_split.html) | Returns a `List` of `Str`, split on every match of the pattern | [Collections & strings](collections-strings.md) |
| [`regionprops`](../fn/regionprops.html) | Takes that result and returns a `List` of one `Record` per blob, in label-id order, each with fields: `label` (integer id), `area` (pixel count), `centroid_x`, `centroid_y` (real.. | [Images](images.md) |
| [`regions`](../fn/regions.html) | Added in v0.2.4. The signal's regions as a list of records with `start`, `end` and `label`, in start order | [Signal processing](signal-processing.md) |
| [`reinforce`](../fn/reinforce.html) | The plain policy gradient with a value-network baseline: one update per round, no clipping | [Statistics & ML](statistics-ml.md) |
| [`relu`](../fn/relu.html) | Elementwise activation applied to a number, vector, or matrix `x` of any shape — `relu` clips negative values to zero, `sigmoid` squashes to `(0, 1)` | [Statistics & ML](statistics-ml.md) |
| [`rem`](../fn/rem.html) | Remainder with the sign of the dividend (MATLAB `rem`, C `fmod`): `rem(-7, 3)` is `-1`, `rem(7, -3)` is `1` | [Core maths](core-math.md) |
| [`remez`](../fn/remez.html) | Returns the Parks-McClellan equiripple linear-phase FIR filter as a `Model` (kind `"filter"`, field `b`), like `fir1` | [Signal processing](signal-processing.md) |
| [`remove`](../fn/remove.html) | Two overloads, picked by the type of the second argument: `text` (`Str`) deletes every occurrence of it; `start` (number, 0-based index) with optional `count` (number of characters,.. | [Collections & strings](collections-strings.md) |
| [`remove_dir`](../fn/remove_dir.html) | Deletes the directory `path`, to the Recycle Bin/Trash by default and outright with `permanent=true`, as `remove_file` | [File I/O](file-io.md) |
| [`remove_file`](../fn/remove_file.html) | Deletes `path` (a `Str`) to the OS Recycle Bin/Trash by default, so it can be recovered; `permanent=true` deletes it outright (*default changed in v0.4.5*; the older `recycle_bin=false`.. | [File I/O](file-io.md) |
| [`remove_nan`](../fn/remove_nan.html) | `x` with the missing samples dropped | [Noise](noise.md) |
| [`remove_noise`](../fn/remove_noise.html) | `x` is a length-N number vector or `Signal`. `method="wiener"` (default): a local adaptive Wiener filter — for each sample, compares the local variance in a `window`-wide neighborhood.. | [Noise](noise.md) |
| [`remove_outliers`](../fn/remove_outliers.html) | The same criterion, with the flagged samples dropped | [Noise](noise.md) |
| [`remove_small_blobs`](../fn/remove_small_blobs.html) | Drop connected components below that area, after labelling internally (identical operation to `bwareaopen` above) | [Images](images.md) |
| [`rename`](../fn/rename.html) | A table with another name for a column, or for several: `rename(t, {v = "voltage", i = "current"})` | [Collections & strings](collections-strings.md) |
| [`rename_file`](../fn/rename_file.html) | Renames `old` to `new` (both `Str`), generally within the same filesystem | [File I/O](file-io.md) |
| [`repeat_str`](../fn/repeat_str.html) | `s * n` is the shorter spelling for the same thing; the function is not called `repeat` because that is a loop keyword | [Collections & strings](collections-strings.md) |
| [`replace`](../fn/replace.html) | Every literal (non-regex) occurrence of `old` in `s` is replaced by `new` | [Collections & strings](collections-strings.md) |
| [`replace_bytes`](../fn/replace_bytes.html) | A copy of the byte buffer with every non-overlapping occurrence of `pattern` replaced by `replacement`, both written in hex | [Collections & strings](collections-strings.md) |
| [`replace_outliers`](../fn/replace_outliers.html) | The same criterion, with the flagged samples patched in place | [Noise](noise.md) |
| [`repmat`](../fn/repmat.html) | Tiles `A` `m` times down and `n` times across: `repmat([1, 2; 3, 4], 2, 3)` is `4×6` | [Core maths](core-math.md) |
| [`resample_int`](../fn/resample_int.html) | Rational rate change by `L/M` in a single pass with one shared filter (cutoff `1/max(L, M)` of the intermediate Nyquist, gain `L`) | [Signal processing](signal-processing.md) |
| [`resample_to`](../fn/resample_to.html) | Returns a new `Signal` at `Fs=new_fs`, whose length is whatever it takes to span the *same* start/end time as the input (generally not N) | [Signal processing](signal-processing.md) |
| [`reset`](../fn/reset.html) | Returns the environment `env`'s starting state — a plain integer state index | [Statistics & ML](statistics-ml.md) |
| [`reshape`](../fn/reshape.html) | Reinterprets a value as a matrix of a given shape | [Core maths](core-math.md) |
| [`residual_acf`](../fn/residual_acf.html) | Autocorrelation of the residuals at `lag` samples: the sum of lagged products of the deviations from the mean over the sum of squared deviations | [Statistics & ML](statistics-ml.md) |
| [`residual_layer`](../fn/residual_layer.html) | Adds the block input to the output of `layers` (a 1x1 projection is added when the shape changes), then applies `activation` | [Statistics & ML](statistics-ml.md) |
| [`resistor`](../fn/resistor.html) | `R` | [Signal processing](signal-processing.md) |
| [`resize`](../fn/resize.html) | Returns a new `Image` of exactly `width` x `height` pixels | [Images](images.md) |
| [`resnet`](../fn/resnet.html) | Small untrained ResNet-style classifier: three stages of residual blocks with batch normalization | [Statistics & ML](statistics-ml.md) |
| [`restart`](../fn/restart.html) | Returns a number: the elapsed time up to this call (the completed "lap"), then resets the object to zero and immediately starts it running again — a one-call lap/checkpoint pattern for.. | [REPL & diagnostics](repl-diagnostics.md) |
| [`restore`](../fn/restore.html) | Puts a checkpoint back onto the running script: variables, timers, and the state of the handlers it has registered | [File I/O](file-io.md) |
| [`restore_version`](../fn/restore_version.html) | Writes that version back to `path`, first keeping the current content as a new version, so a restore can itself be undone | [File I/O](file-io.md) |
| [`return_loss`](../fn/return_loss.html) | Returns `-20 log10 \|Γ\|` in dB, positive for a passive load — the engineering convention in which "20 dB return loss" means well matched | [Signal processing](signal-processing.md) |
| [`reverse`](../fn/reverse.html) | Unicode-aware character reversal for a `Str` (same type back); element-order reversal for a `List`/`Vec`/`Mask` (same type and shape back) | [Collections & strings](collections-strings.md) |
| [`reverse_bytes`](../fn/reverse_bytes.html) | The byte buffer in reverse order | [Collections & strings](collections-strings.md) |
| [`rewind`](../fn/rewind.html) | Resets `f`'s (a readable file or in-memory stream) read cursor to the beginning — exactly `seek(f, 0)` | [File I/O](file-io.md) |
| [`rfe`](../fn/rfe.html) | Recursive feature elimination on an `N`-row, `D`-column `X` and length-`N` `y`, down to an integer target `n_features`: repeatedly drops the weakest-scoring remaining column and refits | [Statistics & ML](statistics-ml.md) |
| [`rfft`](../fn/rfft.html) | Real-optimized half-spectrum FFT | [Signal processing](signal-processing.md) |
| [`rgb`](../fn/rgb.html) | Builds a colour from channel numbers: `r`, `g`, `b` (and, for `rgba`, a fourth channel `a`) | [Plotting](plotting.md) |
| [`rgba`](../fn/rgba.html) | Builds a colour from channel numbers: `r`, `g`, `b` (and, for `rgba`, a fourth channel `a`) | [Plotting](plotting.md) |
| [`ridge`](../fn/ridge.html) | Tikhonov-regularized (L2) least squares on an `N`-row, `D`-column feature matrix `X` and a length-`N` target vector `y`, with regularization strength `alpha` (a non-negative number; plain.. | [Statistics & ML](statistics-ml.md) |
| [`ridge_model`](../fn/ridge_model.html) | The same fit as `ols_model` on an `N`-row, `D`-column `X` and a length-`N` `y`, but with L2 regularization strength `alpha` (a non-negative number) shrinking the coefficients toward zero;.. | [Statistics & ML](statistics-ml.md) |
| [`right`](../fn/right.html) | The last `n` characters of a string | [Collections & strings](collections-strings.md) |
| [`ring`](../fn/ring.html) | A `fifo` of `n` elements (a whole number >= 1) for streams of samples: the same handle type, `push`, `pop`, `peek` and `len`, plus `push_all`, `read` and `ring_overflow` | [Collections & strings](collections-strings.md) |
| [`ring_overflow`](../fn/ring_overflow.html) | How many elements have been overwritten to make room since `r` was made, on a ring or any `fifo` | [Collections & strings](collections-strings.md) |
| [`rise_time`](../fn/rise_time.html) | Returns a single number: the transition time of the first complete rising (resp | [Signal processing](signal-processing.md) |
| [`rising_edges`](../fn/rising_edges.html) | Returns a vector of the interpolated crossing positions of one polarity only — seconds for a `Signal`, samples otherwise (the same convention `find_pulses`'s `widths` field uses) | [Signal processing](signal-processing.md) |
| [`rk4`](../fn/rk4.html) | Classical fixed-step Runge-Kutta of order 4 with step `h > 0`; the last step is shortened to land exactly on `tf`, and every step is reported | [Signal processing](signal-processing.md) |
| [`rl_env`](../fn/rl_env.html) | Builds an environment from your functions `reset()` and `step(state, action)`, with `actions` possible actions | [Statistics & ML](statistics-ml.md) |
| [`rl_evaluate`](../fn/rl_evaluate.html) | Plays without exploring or learning | [Statistics & ML](statistics-ml.md) |
| [`rlkk_extrapolate`](../fn/rlkk_extrapolate.html) | Returns a single length-M `CVec`, not a model | [Signal processing](signal-processing.md) |
| [`rlkk_reconstruct`](../fn/rlkk_reconstruct.html) | Returns a `Model` (kind `"rlkk"`) with fields `z` (a length-N `CVec`, the reconstructed spectrum) and `gamma` (a length-M real vector, the fitted DRT coefficients) | [Signal processing](signal-processing.md) |
| [`rlkk_validate`](../fn/rlkk_validate.html) | Returns a `Model` (kind `"rlkk_validation"`) with fields `valid` (a boolean, true iff every point's percent residual is under `threshold`), `residuals` (a length-N real vector, percent),.. | [Signal processing](signal-processing.md) |
| [`rms`](../fn/rms.html) | Root-mean-square, `sqrt(mean(x.^2))`, of every element of `x` — a scalar, `Vec`, or `Mat`/`Signal`, flattened | [Core maths](core-math.md) |
| [`rmse`](../fn/rmse.html) | The regression-error trio, each taking a length-`N` vector of true values `actual` and a length-`N` vector of predictions `predicted`, and returning a single number: `mae` the mean absolute.. | [Statistics & ML](statistics-ml.md) |
| [`rmsnorm_layer`](../fn/rmsnorm_layer.html) | Root-mean-square normalization over the last dimension (no mean subtraction, no bias), as in Llama and Qwen | [Statistics & ML](statistics-ml.md) |
| [`rmsprop`](../fn/rmsprop.html) | Per-parameter learning rates derived from the running gradient history, given `params` (a Tensor to optimize) and `lr` (a number, default 0.001, or 0.01 for `adagrad`; `adadelta` has none) | [Statistics & ML](statistics-ml.md) |
| [`rnn_layer`](../fn/rnn_layer.html) | Elman recurrent layer with `tanh`; returns the last state, or every state with `sequences = true` | [Statistics & ML](statistics-ml.md) |
| [`robust_scale`](../fn/robust_scale.html) | Outlier-resistant scaling of `X` (vector, matrix column-wise, or table per numeric column): `(x - median) / IQR` | [Statistics & ML](statistics-ml.md) |
| [`roc_auc`](../fn/roc_auc.html) | Area under the ROC curve, from 0 to 1, computed from ranks: the chance that a positive case scores above a negative one, a tie counting one half | [Statistics & ML](statistics-ml.md) |
| [`roc_curve`](../fn/roc_curve.html) | ROC curve of any real-valued `score` against 0/1 labels `actual` | [Statistics & ML](statistics-ml.md) |
| [`roll`](../fn/roll.html) | Moves every element `k` places on; the last ones come to the front: `roll([1, 2, 3, 4], 1)` is `[4, 1, 2, 3]`, a negative `k` moves the other way | [Collections & strings](collections-strings.md) |
| [`rolling_max`](../fn/rolling_max.html) | Maximum over a centred window. Same shape/type rules as `rolling_mean` | [Noise](noise.md) |
| [`rolling_mean`](../fn/rolling_mean.html) | Mean over a window centred on each sample | [Noise](noise.md) |
| [`rolling_min`](../fn/rolling_min.html) | Minimum over a centred window. Same shape/type rules as `rolling_mean` | [Noise](noise.md) |
| [`rolling_rms`](../fn/rolling_rms.html) | Root-mean-square over a centred window — a moving level, e.g. for an RMS trigger threshold | [Noise](noise.md) |
| [`rolling_std`](../fn/rolling_std.html) | Sample (N-1, unbiased) standard deviation over a centred window, matching `std`/`var` exactly, so `rolling_std(x, w)[i]` equals `std` of that window — a property you can check | [Noise](noise.md) |
| [`roots`](../fn/roots.html) | Roots of the polynomial whose coefficients `p` (a real `Vec`, highest power first, the order `polyfit`/`polyval` use) are given, as the eigenvalues of the companion matrix | [Statistics & ML](statistics-ml.md) |
| [`rot90`](../fn/rot90.html) | Rotates `A` (a `Mat`, or anything coercible to one) 90°×`k` counterclockwise; `k` is an optional scalar defaulting to `1`, may be negative for clockwise rotation, and is taken mod 4 | [Core maths](core-math.md) |
| [`round`](../fn/round.html) | Standard rounding functions, elementwise: `floor` toward negative infinity, `ceil` toward positive infinity, `round` to the nearest integer (half away from zero), or to `digits` decimals:.. | [Core maths](core-math.md) |
| [`row_mean`](../fn/row_mean.html) | Collapses each row of `M` (an `r×c` `Mat`, or anything coercible to one) to one number, returning an `r×1` column `Mat` (not a plain `Vec`) | [Core maths](core-math.md) |
| [`row_sum`](../fn/row_sum.html) | Collapses each row of `M` (an `r×c` `Mat`, or anything coercible to one) to one number, returning an `r×1` column `Mat` (not a plain `Vec`) | [Core maths](core-math.md) |
| [`rows`](../fn/rows.html) | Row / column count of `A`. On a `Vec` (shape `(n, 1)`), a `Mat`/`Signal` (shape `(r, c)`), or a bare scalar (shape `(1, 1)`), returns the corresponding dimension as a scalar `Num` | [Core maths](core-math.md) |
| [`rtrim`](../fn/rtrim.html) | Same parameters as `trim`, restricted to one end only (`ltrim` the left, `rtrim` the right) | [Collections & strings](collections-strings.md) |
| [`run_for`](../fn/run_for.html) | Drives every registered `every`/`after`/`at` timer across a simulated virtual timeline, not a real wall-clock sleep | [Concurrency](concurrency.md) |
| [`run_for_stats`](../fn/run_for_stats.html) | Reports how the most recent `run_for` went against the wall clock, as a record `{steps, overruns, max_lateness_ms, mean_lateness_ms, paced, pace, wall_ms, lateness_ms, missed, skipped,.. | [Concurrency](concurrency.md) |
| [`run_script`](../fn/run_script.html) | Runs a Qu script, or the text `code=`, in a second Qu and waits for it | [File I/O](file-io.md) |

## S

| | | |
|---|---|---|
| [`sample_to_time`](../fn/sample_to_time.html) | The time in seconds of sample `index` (from 0) of a `Signal`, `start_time + index / fs` | [Signal processing](signal-processing.md) |
| [`sandbox_mode`](../fn/sandbox_mode.html) | From here on the script and its workers cannot write files, use the network or start programs: after `sandbox_mode(true)`, `fopen(path, "w")` is an error that `try` can catch | [REPL & diagnostics](repl-diagnostics.md) |
| [`sarsa`](../fn/sarsa.html) | Tabular temporal-difference learning on a `gridworld_env` `env` for an integer number of `episodes`, with learning rate `alpha`, discount factor `gamma`, and epsilon-greedy exploration rate.. | [Statistics & ML](statistics-ml.md) |
| [`sauvola_threshold`](../fn/sauvola_threshold.html) | Sauvola's local threshold, `T = mean * (1 + k * (stddev/r - 1))` computed per pixel over `window_size`, purpose-built for document/text images whose illumination drifts across the frame — a.. | [Images](images.md) |
| [`save`](../fn/save.html) | Writes variables to `path` (string) as type-tagged JSON; with no variables, the whole workspace | [File I/O](file-io.md) |
| [`save_all`](../fn/save_all.html) | Like `save(path)`, but also writes Qu's built-in constants (`pi`, `e`, `tau`, `none`, the `Qu*` characters) | [File I/O](file-io.md) |
| [`save_image`](../fn/save_image.html) | Encodes `img` and writes it to `path`, dispatching on the path's own extension: `.png` writes a PNG (compressed since v0.4.52); `.jpg`/`.jpeg` writes a baseline JPEG; `.tif`/`.tiff` writes.. | [Images](images.md) |
| [`save_model`](../fn/save_model.html) | Writes a fitted `kind="sequential"` model Record `m` (from `sequential`/`compile`/`quick_mlp`/`mlp_classifier`/etc.) to an HDF5 file at the string `path`, weights and all, in a.. | [Statistics & ML](statistics-ml.md) |
| [`save_sim`](../fn/save_sim.html) | Writes the data of an interactive simulation (the dict `sim_data(s)` of the `sim` module, see [Interactive simulations](sim.md)) to `path` as a `.qusim` file: a versioned JSON.. | [File I/O](file-io.md) |
| [`save_svg`](../fn/save_svg.html) | Writes a standalone SVG document with an XML declaration, the SVG namespace, and both `width`/`height` and a matching `viewBox` — a `viewBox` alone renders at the container's size rather.. | [Images](images.md) |
| [`save_weights`](../fn/save_weights.html) | Writes the weights of a `sequential` model to a compact binary file, replacing it only once the new one is complete | [Statistics & ML](statistics-ml.md) |
| [`savefig`](../fn/savefig.html) | Exports the current figure to `path` (string, a filesystem path); format is chosen by the file extension | [Plotting](plotting.md) |
| [`savgol`](../fn/savgol.html) | Savitzky-Golay: fits a degree-`order` polynomial over each `window`-wide neighbourhood and keeps its centre value, preserving peak height/width that a moving average would flatten | [Noise](noise.md) |
| [`sawtooth`](../fn/sawtooth.html) | Each generates one period-repeating waveform: `freq` (number, Hz), `fs` (number, sample rate in Hz), `n` (integer, sample count) are all scalars, in that order | [Plotting](plotting.md) |
| [`scaled_dot_product_attention`](../fn/scaled_dot_product_attention.html) | Core attention computation: an `(Nq, D)` query matrix `q`, an `(Nk, D)` key matrix `k`, and an `(Nk, Dv)` value matrix `v` (`k` and `v` share the same row count `Nk`) | [Statistics & ML](statistics-ml.md) |
| [`scan`](../fn/scan.html) | scanf backwards: `"hello world 12".parse_as("hello world %d")` gives 12 | [Collections & strings](collections-strings.md) |
| [`scatter`](../fn/scatter.html) | Same machinery as `plot` — `x`, `y` are equal-length Vecs of numbers — but defaults its marker to `"o"` (dots) instead of `"line"` | [Plotting](plotting.md) |
| [`scatterfit`](../fn/scatterfit.html) | Draws a scatter of equal-length numeric Vecs `x`, `y` plus a `polyfit` trend line | [Plotting](plotting.md) |
| [`schur`](../fn/schur.html) | Real Schur decomposition of a dense real square matrix, returned as a record `{T, U}` with `U` orthogonal, `T` real quasi-upper-triangular (1×1 blocks for real eigenvalues, 2×2 blocks for.. | [Core maths](core-math.md) |
| [`sci`](../fn/sci.html) | Returns a `Str`. A value whose exponent is 0 prints as the bare mantissa (`1.50`), and a value that rounds up into the next power of ten carries into the exponent (`9.999e4` at 2 digits is.. | [Collections & strings](collections-strings.md) |
| [`score`](../fn/score.html) | Scores a fitted model Record `model` against an `N`-row feature matrix `X` and, for a supervised kind, the matching length-`N` target vector `y` | [Statistics & ML](statistics-ml.md) |
| [`score_classifier`](../fn/score_classifier.html) | A record with `accuracy`, `precision`, `recall`, `f1`, `n` and `average`, plus `roc_auc` when `scores=` (the predicted probability of class 1, for two classes) is given | [Statistics & ML](statistics-ml.md) |
| [`score_regressor`](../fn/score_regressor.html) | A record with `r2`, `rmse`, `mae`, `mean_error` (the bias), `std_error` (sample standard deviation of the errors), `max_error`, `mean_actual`, `std_actual` and `n` | [Statistics & ML](statistics-ml.md) |
| [`scpi`](../fn/scpi.html) | Sends `command` to an instrument on a serial port or TCP connection and returns its reply: `idn = scpi(port, "*IDN?")` | [Concurrency](concurrency.md) |
| [`search_space`](../fn/search_space.html) | Names a set of parameters: `search_space(lr=float_range(1e-4, 0.1, log=true), width=int_range(4, 64))` | [Statistics & ML](statistics-ml.md) |
| [`searchsorted`](../fn/searchsorted.html) | The position at which `x` (a number or a vector) belongs in the ascending `edges`: how many of them are smaller | [Collections & strings](collections-strings.md) |
| [`sech`](../fn/sech.html) | The other three hyperbolics: `coth(x) = cosh(x)/sinh(x)`, `sech(x) = 1/cosh(x)`, `csch(x) = 1/sinh(x)` | [Core maths](core-math.md) |
| [`seed`](../fn/seed.html) | Reseeds the shared random stream with integer `n`, so subsequent calls to `rand`/`randn`/etc | [Statistics & ML](statistics-ml.md) |
| [`seek`](../fn/seek.html) | Moves `f`'s (a readable file or in-memory stream) read cursor | [File I/O](file-io.md) |
| [`select`](../fn/select.html) | Returns a `Table` containing only the named columns, in the order given | [Collections & strings](collections-strings.md) |
| [`semaphore`](../fn/semaphore.html) | Creates a counting semaphore with `n` (integer, must be non-negative) initial permits | [Concurrency](concurrency.md) |
| [`semaphore_acquire`](../fn/semaphore_acquire.html) | Blocks the calling thread until a permit is free on semaphore handle `s`, then takes it (decrementing the available count by one) | [Concurrency](concurrency.md) |
| [`semaphore_available`](../fn/semaphore_available.html) | Non-blocking snapshot of how many permits are free right now on semaphore handle `s` | [Concurrency](concurrency.md) |
| [`semaphore_release`](../fn/semaphore_release.html) | Returns one permit to semaphore handle `s` (incrementing the available count by one) | [Concurrency](concurrency.md) |
| [`semilogx`](../fn/semilogx.html) | Plots equal-length numeric Vecs `x`, `y` like `plot` and additionally sets the x-axis to log scale | [Plotting](plotting.md) |
| [`semilogy`](../fn/semilogy.html) | Plots equal-length numeric Vecs `x`, `y` like `plot` and additionally sets the y-axis to log scale | [Plotting](plotting.md) |
| [`separable_conv_layer`](../fn/separable_conv_layer.html) | Depthwise then 1x1 convolution (the Xception building block), same options as `conv_layer` | [Statistics & ML](statistics-ml.md) |
| [`sequential`](../fn/sequential.html) | Initializes a stack of layer specs (a list of `dense_layer`/`dropout_layer` Records, or a single one) into a trainable model: weights use He initialization (`sqrt(2/in_dim)`) on a layer.. | [Statistics & ML](statistics-ml.md) |
| [`sequential_split`](../fn/sequential_split.html) | The same shape as `train_test_split` on `X`/`y`/`test_size`, but never shuffles: the first rows become the training set, the last rows the test set, in their original order | [Statistics & ML](statistics-ml.md) |
| [`serial_flush`](../fn/serial_flush.html) | Throws away input that has arrived on the serial port `port` and has not been read: the late reply to a request that timed out, which would otherwise be read as the answer to the next one | [Concurrency](concurrency.md) |
| [`serial_mock`](../fn/serial_mock.html) | Makes a virtual port with a scripted device on it | [Concurrency](concurrency.md) |
| [`serial_open`](../fn/serial_open.html) | Opens a real OS serial port. `port` (string) is the OS device name, e.g. `"COM3"` on Windows or `"/dev/ttyUSB0"` on Linux/macOS | [Concurrency](concurrency.md) |
| [`serial_pair`](../fn/serial_pair.html) | Makes two connected virtual ports and returns them as a list: what one writes, the other reads | [Concurrency](concurrency.md) |
| [`serial_ports`](../fn/serial_ports.html) | Lists the short names of every serial device the OS currently reports (e.g. `"COM3"` on Windows, `"/dev/ttyUSB0"` on Linux/macOS) | [Concurrency](concurrency.md) |
| [`series`](../fn/series.html) | Two or more circuits in series; impedances add | [Signal processing](signal-processing.md) |
| [`serve`](../fn/serve.html) | Serves a folder over HTTP, optionally with a JSON API handler written in Qu, and blocks until interrupted | [Concurrency](concurrency.md) |
| [`set`](../fn/set.html) | `get` returns the stored value (any type) or `default` (`none` when you give none) if `key` is absent -- the optional third argument is new in v0.4.7; before it was accepted and ignored | [Collections & strings](collections-strings.md) |
| [`set_bit`](../fn/set_bit.html) | A copy of the byte buffer with bit `i` set to 1, numbered as in `get_bit` | [Collections & strings](collections-strings.md) |
| [`set_metadata`](../fn/set_metadata.html) | Added in v0.2.4. Writes one field of the named schema: `channel`, `comment`, `experiment`, `gain`, `instrument`, `offset`, `operator`, `sample`, `sampling_rate`, `sensor`, `start_time`,.. | [Signal processing](signal-processing.md) |
| [`set_start_time`](../fn/set_start_time.html) | Added in v0.2.4. Dates the signal: sets the time of sample 0 in seconds | [Signal processing](signal-processing.md) |
| [`setdiff`](../fn/setdiff.html) | Every value of `a` that is not in `b`, once, in ascending order | [Collections & strings](collections-strings.md) |
| [`setenv`](../fn/setenv.html) | Sets an environment variable for this running program and the programs it starts afterwards, not for the system or the calling shell | [File I/O](file-io.md) |
| [`sfdr`](../fn/sfdr.html) | With no excitation named, the largest non-DC FFT bin is taken as the fundamental (the single-tone case); `tones=`/`freqs=` (a vector, Hz, needs `fs=`/`rate=` too) or `bins=` (a vector of.. | [Signal processing](signal-processing.md) |
| [`sgd`](../fn/sgd.html) | Plain stochastic gradient descent (`sgd`) and its look-ahead variant (`nesterov_sgd`, which evaluates the gradient after applying the momentum step rather than before it), given `params` (a.. | [Statistics & ML](statistics-ml.md) |
| [`sha256`](../fn/sha256.html) | The SHA-256 digest of a text (UTF-8) or byte buffer, as 64 lower case hex digits | [Collections & strings](collections-strings.md) |
| [`shap_values`](../fn/shap_values.html) | Shapley values of each row of `X`: how much each feature moved the prediction away from the average prediction over `background` (default `X`; pass your training data when explaining fewer.. | [Statistics & ML](statistics-ml.md) |
| [`shape`](../fn/shape.html) | The full shape of `A` as a 2-element `Vec`, `[rows, cols]`, using the same per-type shape rules as `rows`/`cols` above | [Core maths](core-math.md) |
| [`shapiro`](../fn/shapiro.html) | Shapiro-Wilk test for 3 to 5000 values: a small `p` says that `x` does not come from a normal distribution | [Statistics & ML](statistics-ml.md) |
| [`sharpen`](../fn/sharpen.html) | Applies a fixed 3x3 unsharp-mask sharpen kernel | [Images](images.md) |
| [`shell`](../fn/shell.html) | Hands `command` (a `Str`) to the OS shell and returns immediately, without waiting — Visual Basic's `Shell`, which is where the window styles come from too | [File I/O](file-io.md) |
| [`shortest_path`](../fn/shortest_path.html) | Returns a `number` (the shortest total edge weight, via Dijkstra) or `none` if `to` is unreachable from `from` — disconnected is an answer, not an error | [Collections & strings](collections-strings.md) |
| [`shuffle`](../fn/shuffle.html) | The elements of a vector or a list in random order, as a new one | [Statistics & ML](statistics-ml.md) |
| [`sigma_delta`](../fn/sigma_delta.html) | Returns a same-length vector or `Signal` (preserving `x`'s `Fs` when it's a `Signal`), each sample `+1`/`-1` | [Signal processing](signal-processing.md) |
| [`sigmoid`](../fn/sigmoid.html) | Elementwise activation applied to a number, vector, or matrix `x` of any shape — `relu` clips negative values to zero, `sigmoid` squashes to `(0, 1)` | [Statistics & ML](statistics-ml.md) |
| [`sign`](../fn/sign.html) | The sign of each element, using Rust's `f64::signum` semantics: `-1` for a negative value (including `-0.0`), `+1` for a non-negative value (including `+0.0` — so `sign(0)` returns `1`,.. | [Core maths](core-math.md) |
| [`signal`](../fn/signal.html) | Tags Vec `x` (numbers) with sample rate `fs` (number, Hz), so later calls (like `rfft`) do not have to be told it again | [Plotting](plotting.md) |
| [`signal_slice_time`](../fn/signal_slice_time.html) | Returns a new `Signal` at the same `Fs` | [Signal processing](signal-processing.md) |
| [`signal_summary`](../fn/signal_summary.html) | A record describing one real signal (`fs` may come from a `Signal`; at least 8 finite samples): `n`, `fs`, `duration` (`n/fs`, seconds), `mean`, `std` (as `std`), `rms`, `min`, `max`,.. | [Signal processing](signal-processing.md) |
| [`signal_unit`](../fn/signal_unit.html) | Added in v0.2.4. With one argument, reads the sample unit (`Nothing` if unset) | [Signal processing](signal-processing.md) |
| [`signrank`](../fn/signrank.html) | Wilcoxon signed rank test for pairs, or for one sample and the number `mu` | [Statistics & ML](statistics-ml.md) |
| [`silhouette`](../fn/silhouette.html) | Per-sample silhouette values of a clustering, as a `Vec` with one value in `[-1, 1]` per row of `X`: `(b - a) / max(a, b)`, where `a` is the point's mean Euclidean distance to the other.. | [Statistics & ML](statistics-ml.md) |
| [`silhouette_score`](../fn/silhouette_score.html) | The mean of `silhouette(X, labels)`, a number in `[-1, 1]`; the usual single figure for choosing the number of clusters `k` (largest wins) | [Statistics & ML](statistics-ml.md) |
| [`similar`](../fn/similar.html) | How alike two texts are, from 0 to 1 | [Collections & strings](collections-strings.md) |
| [`simple_cnn`](../fn/simple_cnn.html) | Builds an untrained conv → relu → maxpool → dense image classifier: `[height, width]` a 2-element vector giving the image size, `n_classes` a positive integer, and an optional integer.. | [Statistics & ML](statistics-ml.md) |
| [`simple_rnn_classifier`](../fn/simple_rnn_classifier.html) | Builds an untrained GRU-backed sequence classifier: `input_size`/`hidden_size`/`n_classes` positive integers (features per timestep, hidden width, and number of classes), plus an optional.. | [Statistics & ML](statistics-ml.md) |
| [`simpson`](../fn/simpson.html) | Composite Simpson's rule on sampled data, with the same `x`/matrix conventions as `trapz` | [Signal processing](signal-processing.md) |
| [`simulate`](../fn/simulate.html) | Draws one random trajectory from a `markov_chain` `chain`, starting at its `initial_state`, for an integer `n_steps` transitions (with an optional integer `seed=`) | [Statistics & ML](statistics-ml.md) |
| [`sin`](../fn/sin.html) | Standard trigonometric functions, computed elementwise | [Core maths](core-math.md) |
| [`sinad`](../fn/sinad.html) | With no excitation named, the largest non-DC FFT bin is taken as the fundamental (the single-tone case); `tones=`/`freqs=` (a vector, Hz, needs `fs=`/`rate=` too) or `bins=` (a vector of.. | [Signal processing](signal-processing.md) |
| [`sinad_estimate`](../fn/sinad_estimate.html) | Returns a single number: `sinad_estimate` in dB, `enob_estimate` in bits | [Signal processing](signal-processing.md) |
| [`sinc`](../fn/sinc.html) | `sin(pi x) / (pi x)`, and 1 at 0, as in MATLAB and NumPy | [Core maths](core-math.md) |
| [`sine`](../fn/sine.html) | Returns a length-`n` `Signal` (carries `Fs=fs`) | [Signal processing](signal-processing.md) |
| [`sinh`](../fn/sinh.html) | Hyperbolic sine/cosine/tangent, elementwise | [Core maths](core-math.md) |
| [`size`](../fn/size.html) | The full shape of `A` as a 2-element `Vec`, `[rows, cols]`, using the same per-type shape rules as `rows`/`cols` above | [Core maths](core-math.md) |
| [`sizeof`](../fn/sizeof.html) | Deprecated — use `shape`. The same function under a name that means a byte count in every language it could have come from | [Collections & strings](collections-strings.md) |
| [`skewness`](../fn/skewness.html) | Third standardized moment, population form, of a length-`N` numeric vector `x` | [Statistics & ML](statistics-ml.md) |
| [`sleep`](../fn/sleep.html) | Pauses the calling thread for that long, first flushing printed output | [Concurrency](concurrency.md) |
| [`slice_at`](../fn/slice_at.html) | The `length` characters of `s` starting at position `pos` (from 0) | [Collections & strings](collections-strings.md) |
| [`smc_init`](../fn/smc_init.html) | A first-order sliding-mode controller's initial state | [Signal processing](signal-processing.md) |
| [`smith`](../fn/smith.html) | Impedance on the reflection-coefficient plane: `z = Z/z0`, `Γ = (z−1)/(z+1)`, drawn on the unit disc ruled by constant-resistance circles and constant-reactance arcs | [Plotting](plotting.md) |
| [`smooth`](../fn/smooth.html) | One word for the smoothers. `x` is a length-N number vector; `window` is a named/positional odd integer, default `5`; `method` is a named string, one of `"savgol"` (default), `"moving"`,.. | [Noise](noise.md) |
| [`smoothmax`](../fn/smoothmax.html) | Smooth (differentiable) approximation to `max(x)`: `(1/beta) * logsumexp(beta * x)`, which tracks the true maximum more tightly as `beta` grows (at the cost of a stiffer gradient) | [Core maths](core-math.md) |
| [`snr`](../fn/snr.html) | With no excitation named, the largest non-DC FFT bin is taken as the fundamental (the single-tone case); `tones=`/`freqs=` (a vector, Hz, needs `fs=`/`rate=` too) or `bins=` (a vector of.. | [Signal processing](signal-processing.md) |
| [`sns_bar`](../fn/sns_bar.html) | Aggregates column `valuecol` (string, column name) within each distinct value of `groupcol` (string, column name) of Table `df`, using aggregator `agg` (string, positional, default.. | [Plotting](plotting.md) |
| [`sns_box`](../fn/sns_box.html) | One `boxplot` group per distinct value of column `groupcol` (string, first-seen order) in Table `df`, each group's values drawn from column `valuecol` (string) and labeled with the group's.. | [Plotting](plotting.md) |
| [`sns_scatter`](../fn/sns_scatter.html) | Seaborn-style scatter pulling columns from Table `df`: `xcol`, `ycol` (strings, column names) give the coordinates; optional `huecol` (string, column name) draws one series per distinct hue.. | [Plotting](plotting.md) |
| [`softmax`](../fn/softmax.html) | Elementwise `exp(x_i) / sum(exp(x))` — the gradient of `logsumexp`, and a probability distribution that sums to 1 | [Core maths](core-math.md) |
| [`softmax_rows`](../fn/softmax_rows.html) | Softmax along each row of an `N`-row, `D`-column matrix `M` of scores, shifted by the row maximum first so a large score cannot overflow the exponential | [Statistics & ML](statistics-ml.md) |
| [`solve`](../fn/solve.html) | Solves `A·x = b` for `x` by LU with partial pivoting (or, for a `CMat`/`CVec` `A`/`b`, by complex SVD least squares) | [Core maths](core-math.md) |
| [`sort`](../fn/sort.html) | Anything else is an error (*Fixed in v0.4.40*; before, it silently meant ascending) | [Collections & strings](collections-strings.md) |
| [`sort_by`](../fn/sort_by.html) | The rows of the table `df` in the order of a column, or of several: `sort_by(t, ["g", "v"])` sorts by `v` where `g` is equal | [Collections & strings](collections-strings.md) |
| [`sortperm`](../fn/sortperm.html) | The 0-based indices that sort `x`, so `x[sortperm(x)]` is sorted | [Collections & strings](collections-strings.md) |
| [`sosfilt`](../fn/sosfilt.html) | Returns a same-length vector or `Signal` (keeping `x`'s own `Fs` on the way out, when `x` is a `Signal`) | [Signal processing](signal-processing.md) |
| [`spawn`](../fn/spawn.html) | Runs an already-defined user function on `rayon`'s global thread pool (the `Worker` abstraction) | [Concurrency](concurrency.md) |
| [`spectral_coherence`](../fn/spectral_coherence.html) | Returns a length-`nperseg/2 + 1` real vector, the magnitude-squared coherence `\|Pxy\|^2 / (Pxx*Pyy)` in `[0, 1]` — `1` at a frequency where `y` is an exact linear/time-invariant function.. | [Signal processing](signal-processing.md) |
| [`spectral_entropy`](../fn/spectral_entropy.html) | Returns a vector of length `num_frames` (one value per STFT frame), each the Shannon entropy of that frame's normalized power spectrum, scaled to `[0, 1]`: low when energy concentrates in a.. | [Signal processing](signal-processing.md) |
| [`spectrogram`](../fn/spectrogram.html) | If `x` is a `Signal`, its own `Fs` is used and `fs` need not be passed; passing one that disagrees with the signal's rate is an error rather than a silent relabelling (see *Which rate is.. | [Signal processing](signal-processing.md) |
| [`spectrum`](../fn/spectrum.html) | Returns a `spectrum` of `floor(N/2)+1` one-sided bins (DC to Nyquist) | [Signal processing](signal-processing.md) |
| [`spectrum_at`](../fn/spectrum_at.html) | Returns the single complex bin nearest that physical frequency (`round(freq/df)`, clamped to the available bins) — addressing the spectrum in Hz instead of by index | [Signal processing](signal-processing.md) |
| [`spectrum_normalize`](../fn/spectrum_normalize.html) | Returns a new `spectrum` with that convention applied — the same conversion `fft`/`rfft(..., scaling=)` do at transform time, usable afterward on a spectrum that already went through.. | [Signal processing](signal-processing.md) |
| [`spectrum_unnormalize`](../fn/spectrum_unnormalize.html) | Returns a new `raw_transform`-scaled `spectrum` — the exact inverse of `spectrum_normalize`/`scaling=` | [Signal processing](signal-processing.md) |
| [`spiderplot`](../fn/spiderplot.html) | Radar chart; each argument (a Vec of numbers, one value per spoke/category) becomes its own series, layered onto the current panel's spider chart (repeated calls add more series) | [Plotting](plotting.md) |
| [`spl`](../fn/spl.html) | Added in v0.2.4. Sound pressure level of a calibrated `Signal`: `20*log10(rms/reference)` using the calibration's own reference (20 µPa for pressure), AC-coupled | [Signal processing](signal-processing.md) |
| [`splice`](../fn/splice.html) | A copy of `s` with the `length` characters at position `pos` (from 0) replaced by `text` | [Collections & strings](collections-strings.md) |
| [`splineplot`](../fn/splineplot.html) | Natural cubic spline through the control points `(x[i], y[i])` (equal-length numeric Vecs), resampled onto 200 points for a smooth line | [Plotting](plotting.md) |
| [`split`](../fn/split.html) | `s` and `delim` are `Str`s; optional `limit` (number of pieces, default: unlimited) stops after that many pieces and leaves the remainder undivided as the last one — `split(line, ": ", 2)`.. | [Collections & strings](collections-strings.md) |
| [`split_time`](../fn/split_time.html) | A split that keeps the order, for time series: returns `{train, test}` with the last `horizon` positions as the test set and all earlier ones for training | [Statistics & ML](statistics-ml.md) |
| [`splitlines`](../fn/splitlines.html) | Splits on `\n`, `\r\n` and a lone `\r`, so a file from any system gives the same lines | [Collections & strings](collections-strings.md) |
| [`sprintf`](../fn/sprintf.html) | C/MATLAB-style formatting: `fmt` is a `Str` with conversions `%d %i %u` (integers), `%f` `%e` `%E` `%g` `%G` (reals), `%s` (any value as text), `%c`, `%x` `%X` `%o` and `%%`, each with.. | [Collections & strings](collections-strings.md) |
| [`sqrt`](../fn/sqrt.html) | Elementwise square root. `x` is a scalar, `Vec`, or `Mat`/`Signal`; a negative element gives `NaN` (there is no automatic promotion to a complex result) | [Core maths](core-math.md) |
| [`sqrtm`](../fn/sqrtm.html) | Principal square root of a dense real square matrix (the root whose eigenvalues have non-negative real part), by the Bjorck-Hammarling recurrence on the complex Schur form:.. | [Core maths](core-math.md) |
| [`square`](../fn/square.html) | A bipolar (±1) periodic pulse train | [Plotting](plotting.md) |
| [`stackbar`](../fn/stackbar.html) | Stacked bar chart: `x` (Vec, category positions) and `y` (Mat or list of Vecs, one row/series per stack segment) with the same `values=`/`hatch=` options as `bar` | [Plotting](plotting.md) |
| [`stair`](../fn/stair.html) | Step (staircase) plot of equal-length numeric Vecs `x`, `y` | [Plotting](plotting.md) |
| [`stamp`](../fn/stamp.html) | Places a transformed copy of a captured `layer` (the value `capture` returned) at position `(x, y)` (numbers, data units) | [Plotting](plotting.md) |
| [`standardize`](../fn/standardize.html) | z-score scaling of `X` (vector, matrix column-wise, or table per numeric column): `(x - mean) / std` | [Statistics & ML](statistics-ml.md) |
| [`start`](../fn/start.html) | Begins counting, or resumes from `pause` | [REPL & diagnostics](repl-diagnostics.md) |
| [`start_time`](../fn/start_time.html) | Added in v0.2.4. The time of sample 0, in seconds (`0` unless `set_start_time` was called, so nothing about an un-dated signal changes) | [Signal processing](signal-processing.md) |
| [`starts_with`](../fn/starts_with.html) | Returns a `bool`: `true` if `s` starts with `prefix` | [Collections & strings](collections-strings.md) |
| [`stationary`](../fn/stationary.html) | Computes the long-run state distribution of a `markov_chain` `chain` by power iteration; converges for any irreducible, aperiodic chain | [Statistics & ML](statistics-ml.md) |
| [`std`](../fn/std.html) | Sample standard deviation (N-1, unbiased, denominator) of every element of `x` — a scalar, `Vec`, or `Mat`/`Signal` | [Core maths](core-math.md) |
| [`ste`](../fn/ste.html) | Returns a vector of length `num_frames`, one energy value per frame | [Signal processing](signal-processing.md) |
| [`steer_delays`](../fn/steer_delays.html) | The geometry half of `beamform` on its own: the per-element steering delays `tau_m = x_m*sin(theta)/c`, in seconds, for element coordinates `positions` and a direction `angle_degrees`.. | [Signal processing](signal-processing.md) |
| [`stem`](../fn/stem.html) | Discrete stem plot: `x`, `y` are equal-length Vecs of numbers; draws a vertical line plus a dot from the baseline up to each `(x[i], y[i])` (marker `"stem"`) | [Plotting](plotting.md) |
| [`step`](../fn/step.html) | Applies one `action` (an integer 0-3) from the current integer `state` index in environment `env` | [Statistics & ML](statistics-ml.md) |
| [`step_info`](../fn/step_info.html) | Returns a record `{final, rise_time (10-90 %), settling_time (2 %), overshoot_pct, peak, peak_time, tau (first time at 63.2 % of final), delay_time (50 %)}` | [Signal processing](signal-processing.md) |
| [`stepz`](../fn/stepz.html) | Same arguments and length rule as `impz` | [Signal processing](signal-processing.md) |
| [`stft`](../fn/stft.html) | Returns an `nfft`×`num_frames` complex matrix (`CMat`, the full per-frame spectrum, not one-sided) — one column per frame, built from a periodic-Hann-windowed FFT per frame | [Signal processing](signal-processing.md) |
| [`stop`](../fn/stop.html) | Freezes the timer and resets the count to zero (unlike `pause`, which keeps it); returns `none` | [REPL & diagnostics](repl-diagnostics.md) |
| [`stop_grad`](../fn/stop_grad.html) | Returns the plain, untracked inner value (same numeric content and shape) detached from the tape, so gradients don't flow through it — e.g. holding a target/label steady, or truncating.. | [REPL & diagnostics](repl-diagnostics.md) |
| [`stop_server`](../fn/stop_server.html) | Ends the running `open_app` or `serve` once the current answer is sent; a window is closed | [Concurrency](concurrency.md) |
| [`str`](../fn/str.html) | Renders `x` (any value/type) the same way `print`/`disp` would | [Collections & strings](collections-strings.md) |
| [`stratified_split`](../fn/stratified_split.html) | The same shape as `train_test_split` on `X`/`y`/`test_size`/`seed=`, but splits each class of `y` separately before combining, so a rare class keeps its proportion in both sets every time.. | [Statistics & ML](statistics-ml.md) |
| [`strip_ansi`](../fn/strip_ansi.html) | Removes terminal escape sequences (colours, cursor moves, window titles) from `s` | [Collections & strings](collections-strings.md) |
| [`sub2ind`](../fn/sub2ind.html) | The place of row `r` and column `c` when the elements of a matrix are counted down its columns, the `k` of `M[k]` | [Core maths](core-math.md) |
| [`subplot`](../fn/subplot.html) | Selects cell `k` (integer, 1-based, row-major) of a `rows`-by-`cols` (integers) grid as the target for further drawing | [Plotting](plotting.md) |
| [`substr`](../fn/substr.html) | Plain aliases of the same implementation (`mid` exists purely for BASIC/Excel discoverability) | [Collections & strings](collections-strings.md) |
| [`subtract`](../fn/subtract.html) | The operators as named functions, so an operation can be passed where a name is what you can pass | [Core maths](core-math.md) |
| [`sum`](../fn/sum.html) | Sum of every element of `x` — a scalar, `Vec`, or `Mat`/`Signal` (real; additionally accepts a `CVec`/`CMat` and returns a `Complex` in that case) | [Core maths](core-math.md) |
| [`summary`](../fn/summary.html) | The parameter table of a least-squares fit (`curve_fit`, `least_squares`, `circuit_fit`/`sysid`): one row per parameter with estimate, stderr, t, P> | [Signal processing](signal-processing.md) |
| [`svd`](../fn/svd.html) | Thin SVD of `A` (`r×c` `Mat` or `CMat`), `A = U·diag(s)·Vᵀ` | [Core maths](core-math.md) |
| [`svdvals`](../fn/svdvals.html) | The singular values of `A` (any real `r×c` matrix) as a `Vec`, descending, of length `min(r,c)`: `svdvals(diag([3, 2, 1]))` is `[3, 2, 1]` | [Core maths](core-math.md) |
| [`svm_model`](../fn/svm_model.html) | Support-vector machine for classification on an `N`-row, `D`-column `X` and the `N` class labels `y` | [Statistics & ML](statistics-ml.md) |
| [`svr_model`](../fn/svr_model.html) | Support-vector regression on an `N`-row, `D`-column `X` and a length-`N` target `y` | [Statistics & ML](statistics-ml.md) |
| [`swap`](../fn/swap.html) | `swap` atomically exchanges front and back (returns `Nothing`); `read` returns the stable front value | [Collections & strings](collections-strings.md) |
| [`swap_endian`](../fn/swap_endian.html) | Reverses the byte order within each `width`-byte chunk (big-endian `u32`s become little-endian and back), unlike `reverse_bytes`, which reverses the whole buffer | [Collections & strings](collections-strings.md) |
| [`sweep`](../fn/sweep.html) | Generates a linear (or, with `method="logarithmic"`, log) frequency sweep from `f0` to `f1` (numbers, Hz) sampled at rate `fs` (number, Hz) for `n` (integer) samples | [Plotting](plotting.md) |
| [`sylvester`](../fn/sylvester.html) | Solves the Sylvester equation `A X + X B = C` for `X`, with `A` `n×n`, `B` `m×m` and `C` `n×m` (real matrices; `X` is `n×m`) | [Core maths](core-math.md) |
| [`sysid`](../fn/sysid.html) | Model selection: fits a ladder of standard topologies and picks one by an information criterion | [Signal processing](signal-processing.md) |
| [`sysinfo`](../fn/sysinfo.html) | Returns a `Record` describing this machine: `.os`/`.arch`/`.hostname`/`.cpu`/`.qu_version`/`.build` (strings), `.logical_cores` (integer), `.physical_cores` and `.total_memory` (number, or.. | [Concurrency](concurrency.md) |

## T

| | | |
|---|---|---|
| [`table`](../fn/table.html) | Each named argument is a column: `values` is either a numeric `Vec` / `List` of `Str` (a real column) or a scalar `number`/`Str` (broadcast to every row) | [Collections & strings](collections-strings.md) |
| [`tail`](../fn/tail.html) | Returns the first (`head`) or last (`tail`) `n` elements/rows, same type as `s` | [Collections & strings](collections-strings.md) |
| [`take`](../fn/take.html) | Returns the same type as `xs`: the first `n` elements (`take`) or everything after them (`drop`) | [Collections & strings](collections-strings.md) |
| [`tan`](../fn/tan.html) | Standard trigonometric functions, computed elementwise | [Core maths](core-math.md) |
| [`tanh`](../fn/tanh.html) | Hyperbolic sine/cosine/tangent, elementwise | [Core maths](core-math.md) |
| [`tape_reset`](../fn/tape_reset.html) | Discards every entry recorded so far on the autodiff tape, freeing the memory a chain of `param`/`grad` calls has built up | [Statistics & ML](statistics-ml.md) |
| [`tcdf`](../fn/tcdf.html) | Student t cumulative distribution at `t` with `nu` (positive, need not be an integer) degrees of freedom | [Statistics & ML](statistics-ml.md) |
| [`tcp_accept`](../fn/tcp_accept.html) | Returns a `TcpListener` handle from `tcp_listen`, and a `TcpConn` handle from `tcp_accept` | [Concurrency](concurrency.md) |
| [`tcp_close`](../fn/tcp_close.html) | `sock` must be a `TcpConn` handle (from `tcp_accept`/`tcp_connect`) — not a `TcpListener`; calling it on a listener errors, since a listener has no explicit close and simply releases its OS.. | [Concurrency](concurrency.md) |
| [`tcp_connect`](../fn/tcp_connect.html) | `tcp_connect(host, port)`: `host` (string, hostname or IP) and `port` (integer 0-65535) — blocks until connected (or the OS gives up and errors), returning a `TcpConn` handle, the.. | [Concurrency](concurrency.md) |
| [`tcp_listen`](../fn/tcp_listen.html) | Returns a `TcpListener` handle from `tcp_listen`, and a `TcpConn` handle from `tcp_accept` | [Concurrency](concurrency.md) |
| [`tcp_port`](../fn/tcp_port.html) | `tcp_connect(host, port)`: `host` (string, hostname or IP) and `port` (integer 0-65535) — blocks until connected (or the OS gives up and errors), returning a `TcpConn` handle, the.. | [Concurrency](concurrency.md) |
| [`tcp_recv`](../fn/tcp_recv.html) | Neither call frames the message for you — TCP is a stream, so a length prefix or delimiter is yours to add if you need distinct messages | [Concurrency](concurrency.md) |
| [`tcp_send`](../fn/tcp_send.html) | Neither call frames the message for you — TCP is a stream, so a length prefix or delimiter is yours to add if you need distinct messages | [Concurrency](concurrency.md) |
| [`tell`](../fn/tell.html) | Reports `f`'s (a readable file or in-memory stream) current read position | [File I/O](file-io.md) |
| [`tex`](../fn/tex.html) | Not figure export — converts a single Qu value `x` (number, Vec, Mat, or complex) to a LaTeX math-mode string (e.g. a matrix becomes a `bmatrix` environment) and returns it as a string | [Plotting](plotting.md) |
| [`text`](../fn/text.html) | Plain text label `text` (string) placed at `(x, y)` (numbers, data units), no marker dot -- by default just up and to the right of the point | [Plotting](plotting.md) |
| [`tf`](../fn/tf.html) | Returns a record `{b, a}`: the transfer-function coefficients in ascending powers of `z^-1`, with `a[0] = 1` (an FIR filter's `a` is `[1]`) | [Signal processing](signal-processing.md) |
| [`thd`](../fn/thd.html) | Returns a single number, dB below the fundamental | [Signal processing](signal-processing.md) |
| [`thd_n`](../fn/thd_n.html) | Returns a single number, dB below the fundamental: harmonics *and* noise together against the signal (`-sinad_db`, the same `noise_power` `sinad` already totals over every non-excitation.. | [Signal processing](signal-processing.md) |
| [`theme`](../fn/theme.html) | Sets the whole-figure visual theme from `name` (string): one of `"default"`, `"publication"`, `"bw"`, `"minimal"`, `"grey"`, `"classic"` | [Plotting](plotting.md) |
| [`threshold`](../fn/threshold.html) | Elementwise binary threshold, general-purpose (not image-specific) | [Images](images.md) |
| [`tic`](../fn/tic.html) | Starts (or restarts) the single global stopwatch | [REPL & diagnostics](repl-diagnostics.md) |
| [`time_to_sample`](../fn/time_to_sample.html) | The index (from 0) of the sample nearest to `time`, given in seconds or with a unit such as `20 ms`, on the signal's own time axis | [Signal processing](signal-processing.md) |
| [`timer`](../fn/timer.html) | Makes a timer object that can be started, paused and read on its own | [REPL & diagnostics](repl-diagnostics.md) |
| [`timestamps`](../fn/timestamps.html) | Added in v0.2.4. The absolute time axis as a vector, `start_time + i/Fs` for each sample | [Signal processing](signal-processing.md) |
| [`tinv`](../fn/tinv.html) | Inverse of `tcdf` -- the t critical value: `tinv(0.975, 10)` is 2.228 | [Statistics & ML](statistics-ml.md) |
| [`title`](../fn/title.html) | Sets the current panel's title to `text` (string) | [Plotting](plotting.md) |
| [`tkeo`](../fn/tkeo.html) | Returns a length-`(N-2)` vector (like `diff`, doesn't pad — the definition needs a neighbor on each side) | [Signal processing](signal-processing.md) |
| [`tmp_file`](../fn/tmp_file.html) | Creates a new empty file under the OS temp directory with a name nothing else will collide with (process id, nanosecond clock, and a counter — any one alone has a plausible collision window) | [File I/O](file-io.md) |
| [`to_bool`](../fn/to_bool.html) | For a `Str`, `x` is parsed, not weighed: `"true"`/`"false"` (any case) and any number spelling work, and anything else errors — because a config file holding `"false"` means false, and.. | [Collections & strings](collections-strings.md) |
| [`to_cmyk`](../fn/to_cmyk.html) | Takes apart any colour the language accepts (`color`, a string) into that space's own coordinates, returned as a Vec of numbers — `to_rgb` gives `(r,g,b)`, `to_hsl` gives `(h,s,l)`,.. | [Plotting](plotting.md) |
| [`to_digital`](../fn/to_digital.html) | Returns a `Digital` value (a `Model`, kind `"digital"`) remembering `x` and `threshold` together, so `edges`/`rising_edges`/`falling_edges`/`high_time`/`low_time`/`duty_cycle` below can be.. | [Signal processing](signal-processing.md) |
| [`to_float`](../fn/to_float.html) | The parsing half of `to_int` without the rounding — mostly for turning text read from a file or an instrument into a number | [Collections & strings](collections-strings.md) |
| [`to_hsl`](../fn/to_hsl.html) | Takes apart any colour the language accepts (`color`, a string) into that space's own coordinates, returned as a Vec of numbers — `to_rgb` gives `(r,g,b)`, `to_hsl` gives `(h,s,l)`,.. | [Plotting](plotting.md) |
| [`to_hsv`](../fn/to_hsv.html) | Takes `color` (any string/value the language accepts as a colour — name, hex, `rgb(...)`, etc.) and returns its `(h, s, v)` triple as a Vec of numbers | [Plotting](plotting.md) |
| [`to_int`](../fn/to_int.html) | Rounds to the nearest whole number, ties away from zero — the same primitive `round` uses, so the two agree by construction rather than by coincidence | [Collections & strings](collections-strings.md) |
| [`to_json`](../fn/to_json.html) | Converts `value` to ordinary JSON text, the kind every other tool reads (unlike `jsonify`, which writes Qu's own `{"type": ...}` save envelope) | [File I/O](file-io.md) |
| [`to_lab`](../fn/to_lab.html) | Takes apart any colour the language accepts (`color`, a string) into that space's own coordinates, returned as a Vec of numbers — `to_rgb` gives `(r,g,b)`, `to_hsl` gives `(h,s,l)`,.. | [Plotting](plotting.md) |
| [`to_rgb`](../fn/to_rgb.html) | Takes apart any colour the language accepts (`color`, a string) into that space's own coordinates, returned as a Vec of numbers — `to_rgb` gives `(r,g,b)`, `to_hsl` gives `(h,s,l)`,.. | [Plotting](plotting.md) |
| [`to_unit`](../fn/to_unit.html) | Added in v0.2.4. Alias of `convert_unit(s, unit)` above — the spec's own second spelling, kept so a reader following `toolkit-signal.md` §10 literally finds it | [Signal processing](signal-processing.md) |
| [`to_vec`](../fn/to_vec.html) | Returns a `List`: the linked list's elements, front to back | [Collections & strings](collections-strings.md) |
| [`toc`](../fn/toc.html) | Returns a number: elapsed seconds (float, fractional) since the last `tic()` | [REPL & diagnostics](repl-diagnostics.md) |
| [`toeplitz`](../fn/toeplitz.html) | Toeplitz matrix with first column `c` and first row `r` (real `Vec`s), a `length(c)×length(r)` `Mat` with constant diagonals; without `r` it is the symmetric Toeplitz matrix of `c` | [Core maths](core-math.md) |
| [`toggle_bit`](../fn/toggle_bit.html) | A copy of the byte buffer with bit `i` flipped, numbered as in `get_bit` | [Collections & strings](collections-strings.md) |
| [`tolower`](../fn/tolower.html) | Returns a `Str`: C's names for `upper`/`lower`, accepted so a ported line does not have to be edited | [Collections & strings](collections-strings.md) |
| [`touch`](../fn/touch.html) | Unix `touch` semantics. `path` (string) is the filesystem path: creates an empty file if it doesn't exist; if it already exists, updates its modification time WITHOUT altering its content | [File I/O](file-io.md) |
| [`toupper`](../fn/toupper.html) | Returns a `Str`: C's names for `upper`/`lower`, accepted so a ported line does not have to be edited | [Collections & strings](collections-strings.md) |
| [`tpdf`](../fn/tpdf.html) | Student t probability density at `t` with `nu` degrees of freedom | [Statistics & ML](statistics-ml.md) |
| [`trace`](../fn/trace.html) | The sum of the diagonal of `M`, a square (or rectangular — only `min(rows,cols)` diagonal entries are summed) `Mat` | [Core maths](core-math.md) |
| [`trace_diff`](../fn/trace_diff.html) | Compares two traces sample by sample and returns a record instead of raising, so a test can assert on it and a report can print it | [Signal processing](signal-processing.md) |
| [`trace_load`](../fn/trace_load.html) | Reads a `.csv` or `.npz` trace and returns a record with one `Vec` per signal, in the order they were saved, whichever format it came from | [Signal processing](signal-processing.md) |
| [`trace_save`](../fn/trace_save.html) | Writes a trace (a record of real vectors or a table of numeric columns, all the same length) to `path` | [Signal processing](signal-processing.md) |
| [`track`](../fn/track.html) | Wraps a plain number, vector, or matrix `v` as a fresh, differentiable Tensor — a new leaf node on the autodiff tape with no inputs of its own, so `grad` treats it as something to.. | [Statistics & ML](statistics-ml.md) |
| [`train_loop`](../fn/train_loop.html) | Runs the fit loop inside the engine rather than stepping it from Qu: `loss_fn_name` a string naming an in-scope function `(params) -> number`, `params` the Tensor (from `param(...)`) or.. | [Statistics & ML](statistics-ml.md) |
| [`train_test_split`](../fn/train_test_split.html) | Splits an `N`-row feature matrix `X` and a length-`N` target vector `y` into training and test sets, `X` and `y` permuted together by the same random order (unless `shuffle=false`) | [Statistics & ML](statistics-ml.md) |
| [`train_val_test_split`](../fn/train_val_test_split.html) | Three-way split of `X`/`y` into training, validation, and test sets: `val_size`/`test_size` are numbers in `(0, 1)` (both default 0.2); `val_size` is rescaled against the remainder left.. | [Statistics & ML](statistics-ml.md) |
| [`transfer_function`](../fn/transfer_function.html) | Returns an `frf` model carrying the frequency response of the system taking `input` to `output`, with fields `h` (length-`nperseg/2 + 1` `CVec`), `freq` (the matching Hz axis), `coherence`,.. | [Signal processing](signal-processing.md) |
| [`transform`](../fn/transform.html) | Applies a fitted scaler Record `scaler`'s stored parameters to a new matrix/vector/table `newX` with the same columns it was fitted on | [Statistics & ML](statistics-ml.md) |
| [`transformer_block`](../fn/transformer_block.html) | One transformer block on an `(N, D)` input `x`: multi-head self-attention plus a two-layer feed-forward network, each wrapped in a residual connection and a `layer_norm` | [Statistics & ML](statistics-ml.md) |
| [`transformer_layer`](../fn/transformer_layer.html) | Pre-norm transformer block: multi-head self-attention and a GELU feed-forward (`ff` defaults to four times the width); `causal = true` hides later steps | [Statistics & ML](statistics-ml.md) |
| [`transpose`](../fn/transpose.html) | Matrix/vector transpose: swaps rows and columns | [Core maths](core-math.md) |
| [`trapz`](../fn/trapz.html) | Trapezoid-rule integral of the samples `y` against `x` (unit spacing when `x` is omitted; `trapz(y, x=t)` names it, *since v0.4.52*), summed with compensated (Neumaier) summation | [Signal processing](signal-processing.md) |
| [`tree_model`](../fn/tree_model.html) | One CART decision tree on an `N`-row, `D`-column matrix `X` and a length-`N` target `y`; `max_depth` limits its depth, `min_samples_split` is the smallest node that is split | [Statistics & ML](statistics-ml.md) |
| [`triangle`](../fn/triangle.html) | Each generates one period-repeating waveform: `freq` (number, Hz), `fs` (number, sample rate in Hz), `n` (integer, sample count) are all scalars, in that order | [Plotting](plotting.md) |
| [`tril`](../fn/tril.html) | Lower/upper triangle of `A`, other entries set to `0` | [Core maths](core-math.md) |
| [`trim`](../fn/trim.html) | Strips characters from both ends of a string | [Collections & strings](collections-strings.md) |
| [`triu`](../fn/triu.html) | Lower/upper triangle of `A`, other entries set to `0` | [Core maths](core-math.md) |
| [`trnd`](../fn/trnd.html) | Random draws from the Student t distribution | [Statistics & ML](statistics-ml.md) |
| [`tsne`](../fn/tsne.html) | t-SNE embedding of an `N`-row, `D`-column matrix `X` into `n_components` dimensions (an integer, default 2), controlled by `perplexity` (a number balancing local vs. global structure; unset.. | [Statistics & ML](statistics-ml.md) |
| [`tstat`](../fn/tstat.html) | Mean and variance of the Student t distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`ttest`](../fn/ttest.html) | Compares the mean of `x` with the number `mu`, or the means of `x` and `y` | [Statistics & ML](statistics-ml.md) |
| [`tune`](../fn/tune.html) | Runs `trials` trials. `objective` is a function that takes a record of parameter values (`p.lr`, `p.width`) and returns a number; `direction="maximize"` if bigger is better | [Statistics & ML](statistics-ml.md) |
| [`tv_denoise`](../fn/tv_denoise.html) | Total-variation denoising: `y` is a length-N number vector; `lambda` is an optional positional number, the smoothing penalty, default `1.0` — larger values remove more variation | [Noise](noise.md) |
| [`type`](../fn/type.html) | Returns a `Str`: the value's type, e.g. `"number"`, `"string"`, `"vector"`, `"matrix"`, `"table"`, `"layer"` | [Collections & strings](collections-strings.md) |

## U

| | | |
|---|---|---|
| [`ucase`](../fn/ucase.html) | BASIC's names for `upper`/`lower`; `toupper`/`tolower` are C's names for the same thing | [Collections & strings](collections-strings.md) |
| [`ui_button`](../fn/ui_button.html) | Declares a push-button, labeled `label` (string); `id=` (string) as above | [Plotting](plotting.md) |
| [`ui_checkbox`](../fn/ui_checkbox.html) | Declares an on/off toggle, labeled `label` (string) | [Plotting](plotting.md) |
| [`ui_number`](../fn/ui_number.html) | Declares a free-entry number box (for a value you type exactly rather than sweep), labeled `label` (string) | [Plotting](plotting.md) |
| [`ui_select`](../fn/ui_select.html) | Declares a dropdown, labeled `label` (string), choosing among `options` (a List of strings — or of any values, displayed via their string form) | [Plotting](plotting.md) |
| [`ui_slider`](../fn/ui_slider.html) | Declares a slider control (for a value you sweep) in an `explore` page or Qu Studio, labeled `label` (string) with range `min`..`max` (numbers) | [Plotting](plotting.md) |
| [`ui_text`](../fn/ui_text.html) | Declares a free-text field, labeled `label` (string) | [Plotting](plotting.md) |
| [`undershoot`](../fn/undershoot.html) | Returns a single number, a percent of the step's own size `abs(final - initial)`: `overshoot` is how far the response travels *past its settled value* in the direction the step was going,.. | [Signal processing](signal-processing.md) |
| [`unidcdf`](../fn/unidcdf.html) | Cumulative discrete uniform distribution `P(X <= k)`, a step function of `floor(k)` | [Statistics & ML](statistics-ml.md) |
| [`unidinv`](../fn/unidinv.html) | Inverse of `unidcdf`: the smallest support point whose CDF reaches `p` (so `unidinv(unidcdf(k, ...), ...)` is `k`), for `p` in `[0, 1]` (outside is an error) | [Statistics & ML](statistics-ml.md) |
| [`unidpdf`](../fn/unidpdf.html) | Probability mass of the discrete uniform distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k` | [Statistics & ML](statistics-ml.md) |
| [`unidrnd`](../fn/unidrnd.html) | Random draws from the discrete uniform distribution | [Statistics & ML](statistics-ml.md) |
| [`unidstat`](../fn/unidstat.html) | Mean and variance of the discrete uniform distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`unifcdf`](../fn/unifcdf.html) | Cumulative continuous uniform distribution `P(X <= x)` | [Statistics & ML](statistics-ml.md) |
| [`unifinv`](../fn/unifinv.html) | Inverse of `unifcdf`: the `x` with `unifcdf(x) = p`, for `p` in `[0, 1]` (outside is an error) | [Statistics & ML](statistics-ml.md) |
| [`unifit`](../fn/unifit.html) | Maximum-likelihood fit: a result with the named parameters `a`, `b`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`uniform`](../fn/uniform.html) | Draws from the uniform distribution on `[a, b)`, two numbers `a < b`, with the same `rows`/`cols`/`seed=` shape as `rand` | [Statistics & ML](statistics-ml.md) |
| [`unifpdf`](../fn/unifpdf.html) | Probability density of the continuous uniform distribution at `x` (a number, vector or matrix, elementwise) | [Statistics & ML](statistics-ml.md) |
| [`unifrnd`](../fn/unifrnd.html) | Random draws from the continuous uniform distribution | [Statistics & ML](statistics-ml.md) |
| [`unifstat`](../fn/unifstat.html) | Mean and variance of the continuous uniform distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`union`](../fn/union.html) | Every value of `a` and `b` once, in ascending order | [Collections & strings](collections-strings.md) |
| [`unique`](../fn/unique.html) | Returns a sorted, de-duplicated copy: a `Vec` for numbers, a `List` for strings (*Changed in v0.4.51*: strings were an error) | [Collections & strings](collections-strings.md) |
| [`unit_scale`](../fn/unit_scale.html) | Returns the scale factor a `unit name = ...` declaration registered, or errors naming `name` if nothing was ever declared under it | [REPL & diagnostics](repl-diagnostics.md) |
| [`units`](../fn/units.html) | With no argument, returns the active domain as a string (`"electrical"` when nothing was declared) | [REPL & diagnostics](repl-diagnostics.md) |
| [`unpack`](../fn/unpack.html) | The inverse of `pack`: `bytes` is a byte buffer, `spec` the same field list | [Collections & strings](collections-strings.md) |
| [`unsetenv`](../fn/unsetenv.html) | Removes an environment variable from this running program | [File I/O](file-io.md) |
| [`unwrap`](../fn/unwrap.html) | Takes the jumps of a full turn out of a phase in radians, so that it runs on smoothly | [Signal processing](signal-processing.md) |
| [`update`](../fn/update.html) | Estimation-family only: the measurement-update half of a filter, called on a state Record `state` with filter-specific arguments (an observation matrix/function, a measurement vector, and a.. | [Statistics & ML](statistics-ml.md) |
| [`update_plot`](../fn/update_plot.html) | Puts new data into a line already on the current axes, for a plot that follows an acquisition: titles, limits, colours and labels stay, and no new figure is made | [Plotting](plotting.md) |
| [`upper`](../fn/upper.html) | Unicode-aware uppercase conversion | [Collections & strings](collections-strings.md) |
| [`upsample`](../fn/upsample.html) | Raises the sample rate by an integer factor: conceptually inserts `L-1` zeros between samples, then interpolates with a lowpass at the original Nyquist (`fs/2`) scaled by `L` to preserve.. | [Signal processing](signal-processing.md) |
| [`user_folder`](../fn/user_folder.html) | A folder of the user, asked from the system: `"home"`, `"documents"`, `"desktop"`, `"downloads"`, `"pictures"`, `"music"`, `"videos"`, `"temp"`; or a folder that this program has for itself.. | [Windows & forms](windows-forms.md) |

## V

| | | |
|---|---|---|
| [`val`](../fn/val.html) | Materializes a value; currently the identity on any `x` (`:=` is already eager pre-M4) but will force evaluation of a deferred binding once M4 lazy fusion lands | [Core maths](core-math.md) |
| [`value_and_grad`](../fn/value_and_grad.html) | Takes a function `f` and a point `x`, and returns a two-element list `[f(x), grad_f(x)]` from a single forward pass, with the gradient shaped like `x` | [REPL & diagnostics](repl-diagnostics.md) |
| [`value_counts`](../fn/value_counts.html) | Returns a `Table` with columns `value` and `count`, one row per distinct value | [Collections & strings](collections-strings.md) |
| [`values`](../fn/values.html) | Returns a `List`: its keys (`keys`), its values (`values`), or `(key, value)` tuples (`items`) — insertion order, not sorted | [Collections & strings](collections-strings.md) |
| [`vander`](../fn/vander.html) | Vandermonde matrix: row `i` is `[v[i]^(n-1), ..., v[i], 1]`, a `length(v)×n` `Mat` (`n` defaults to `length(v)`; `0^0` is `1`) | [Core maths](core-math.md) |
| [`vanicek`](../fn/vanicek.html) | Returns a length-M real vector, the power spectrum at each requested frequency — Vanicek's Least-Squares Spectral Analysis, valid for unevenly-sampled `(t, x)` where `fft`/`dft`/`goertzel`.. | [Signal processing](signal-processing.md) |
| [`var`](../fn/var.html) | Sample variance, same N-1 (unbiased) denominator as `std`, so `var(x) == std(x)^2` always holds | [Core maths](core-math.md) |
| [`verify_archive`](../fn/verify_archive.html) | Reads every member to the end so its checksum is tested (CRC for zip and 7z, the stream's own check for the rest) | [File I/O](file-io.md) |
| [`verify_signal`](../fn/verify_signal.html) | Structural sanity before any of the semantic diagnostics above is worth running — deliberately narrow: it answers "are these samples a usable record", not "is this signal any good" | [Signal processing](signal-processing.md) |
| [`vgg_net`](../fn/vgg_net.html) | Small untrained VGG-style classifier: stacked 3x3 convolutions and max pooling | [Statistics & ML](statistics-ml.md) |
| [`violin`](../fn/violin.html) | The same Gaussian KDE and Tukey summary as `raincloud`, arranged the other way: the density is MIRRORED about the category into the closed symmetric shape, with the box inside it and the.. | [Plotting](plotting.md) |
| [`viterbi`](../fn/viterbi.html) | Runs the Viterbi algorithm on an `hmm` model `hmm` for a length-`T` integer observation sequence `obs` (same encoding as `forward`) | [Statistics & ML](statistics-ml.md) |
| [`vline`](../fn/vline.html) | Draws a vertical reference line spanning the whole panel at `x` (number, data units) | [Plotting](plotting.md) |
| [`vmap`](../fn/vmap.html) | Applies `f` across the leading batch axis of `xs` — rows of a matrix, elements of a vector, items of a list — and stacks the results: a vector when every result is a scalar, a matrix (one.. | [REPL & diagnostics](repl-diagnostics.md) |
| [`vmd`](../fn/vmd.html) | Variational Mode Decomposition: decomposes `x` into exactly `k` band-limited modes by minimizing each mode's bandwidth around its own center frequency, solved by ADMM (not sifting, unlike.. | [Signal processing](signal-processing.md) |
| [`voronoi`](../fn/voronoi.html) | Computes the Voronoi diagram of an `(N, 2)` point matrix `points`, built on a real Delaunay triangulation | [Statistics & ML](statistics-ml.md) |
| [`vstack`](../fn/vstack.html) | Named equivalents of bracket-literal block concatenation (`[a, b]` horizontally / `[a; b]` vertically) | [Core maths](core-math.md) |
| [`vswr`](../fn/vswr.html) | Returns `(1 + \|Γ\|)/(1 - \|Γ\|)` | [Signal processing](signal-processing.md) |

## W

| | | |
|---|---|---|
| [`wait_any`](../fn/wait_any.html) | Waits until one of `sources` (a list of channels and byte sources: serial ports, TCP connections, streams, files, processes; a single source also works) has something, or `timeout=` seconds.. | [Concurrency](concurrency.md) |
| [`warburg`](../fn/warburg.html) | `Aw (1-j)/sqrt(w)` — semi-infinite diffusion, a constant −45° phase at every frequency | [Signal processing](signal-processing.md) |
| [`warburg_open`](../fn/warburg_open.html) | `Rw coth(x)/x`, `x = sqrt(jw tau)` — finite length, reflecting boundary | [Signal processing](signal-processing.md) |
| [`warburg_short`](../fn/warburg_short.html) | `Rw tanh(x)/x`, `x = sqrt(jw tau)` — finite length, transmissive boundary | [Signal processing](signal-processing.md) |
| [`warn`](../fn/warn.html) | Non-fatal — execution continues on the next line, unlike `error` | [REPL & diagnostics](repl-diagnostics.md) |
| [`waterfall`](../fn/waterfall.html) | A 2-D approximation of the stacked-trace look — no true 3-D projection yet | [Plotting](plotting.md) |
| [`wblcdf`](../fn/wblcdf.html) | Cumulative Weibull distribution `P(X <= x)` | [Statistics & ML](statistics-ml.md) |
| [`wblfit`](../fn/wblfit.html) | Maximum-likelihood fit: a result with the named parameters `a`, `b`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate) | [Statistics & ML](statistics-ml.md) |
| [`wblinv`](../fn/wblinv.html) | Inverse of `wblcdf`: the `x` with `wblcdf(x) = p`, for `p` in `[0, 1]` (outside is an error) | [Statistics & ML](statistics-ml.md) |
| [`wblpdf`](../fn/wblpdf.html) | Probability density of the Weibull distribution at `x` (a number, vector or matrix, elementwise) | [Statistics & ML](statistics-ml.md) |
| [`wblrnd`](../fn/wblrnd.html) | Random draws from the Weibull distribution | [Statistics & ML](statistics-ml.md) |
| [`wblstat`](../fn/wblstat.html) | Mean and variance of the Weibull distribution with these parameters, as a result with fields `.mean` and `.var` | [Statistics & ML](statistics-ml.md) |
| [`welch`](../fn/welch.html) | Returns a `spectrum` of `nperseg/2 + 1` one-sided bins (DC to Nyquist), stamped `norm = "density"` — SciPy's `"density"` scaling, units²/Hz | [Signal processing](signal-processing.md) |
| [`where`](../fn/where.html) | A matrix gives the places of its elements counted down the columns, as `M[k]` reads them; `ind2sub` turns them into rows and columns | [Core maths](core-math.md) |
| [`wigner_ville`](../fn/wigner_ville.html) | Wigner-Ville distribution: the quadratic time-frequency distribution `W(t,f) = ∫ x(t+τ/2)*conj(x(t-τ/2))*exp(-2πifτ) dτ`, discretized over the analytic signal | [Signal processing](signal-processing.md) |
| [`window`](../fn/window.html) | Returns the named window as a length-`n` real vector | [Signal processing](signal-processing.md) |
| [`windows`](../fn/windows.html) | The overlapping frames of a signal as a list, so `for frame in windows(x, 1024, hop = 256)` visits each one | [Signal processing](signal-processing.md) |
| [`word_wrap`](../fn/word_wrap.html) | Breaks `s` into lines of at most `width` characters, which may also be given as the second argument | [Collections & strings](collections-strings.md) |
| [`worker_done`](../fn/worker_done.html) | Non-blocking check of whether worker `w` (a `Worker` handle from `spawn`) has finished | [Concurrency](concurrency.md) |
| [`wrap`](../fn/wrap.html) | Returns the same shape as `x`, each value reduced modulo `hi - lo` into that range — the standard fix for angle/phase data that has accumulated past a full turn (`atan2` output, an.. | [Signal processing](signal-processing.md) |
| [`write`](../fn/write.html) | Dispatches on the type of the first argument | [REPL & diagnostics](repl-diagnostics.md) |
| [`write_array`](../fn/write_array.html) | Writes a whole `Vec`/`Mat`/`Signal` (or a bare number/`bool`) to a binary file in one call, without an explicit `fopen` — the write-side counterpart `read_array` never had | [File I/O](file-io.md) |
| [`write_atomic`](../fn/write_atomic.html) | Like `write_text`, but the file is never left half-written: the text goes to a temporary file in the same folder and is then renamed over `path`, so a reader (or a crash, or a full disk).. | [Collections & strings](collections-strings.md) |
| [`write_bin`](../fn/write_bin.html) | The inverse of `read_bin`: writes raw bytes to `f` (any writable byte source) | [File I/O](file-io.md) |
| [`write_bit`](../fn/write_bit.html) | Writes one bit to `f` (any writable byte source) | [File I/O](file-io.md) |
| [`write_byte`](../fn/write_byte.html) | Writes one raw byte to `f` (any writable byte source) | [File I/O](file-io.md) |
| [`write_char`](../fn/write_char.html) | Writes `s` (string) to `f` (any writable byte source) with no newline added | [File I/O](file-io.md) |
| [`write_csv`](../fn/write_csv.html) | Writes a `Table` to a CSV file | [File I/O](file-io.md) |
| [`write_data`](../fn/write_data.html) | Writes data to `path` in the format its ending names: `.csv`, `.json`, `.bin` or `.npy` | [File I/O](file-io.md) |
| [`write_double`](../fn/write_double.html) | Writes `n` (number) to `f` (any writable byte source) as a 64-bit IEEE-754 float | [File I/O](file-io.md) |
| [`write_float`](../fn/write_float.html) | Writes `n` (number) to `f` (any writable byte source) as a 32-bit IEEE-754 float | [File I/O](file-io.md) |
| [`write_int`](../fn/write_int.html) | The mirror of `read_int`, writing `value` (a number) to `f` (any writable byte source) in the given width and byte order | [File I/O](file-io.md) |
| [`write_int16`](../fn/write_int16.html) | Writes `n` (number) to `f` (any writable byte source) as a signed 16-bit integer | [File I/O](file-io.md) |
| [`write_int32`](../fn/write_int32.html) | Writes `n` (number) to `f` (any writable byte source) as a signed 32-bit integer | [File I/O](file-io.md) |
| [`write_int64`](../fn/write_int64.html) | Writes `n` (number) to `f` (any writable byte source) as a signed 64-bit integer | [File I/O](file-io.md) |
| [`write_int8`](../fn/write_int8.html) | Writes `n` to `f` (any writable byte source) as a signed 8-bit integer | [File I/O](file-io.md) |
| [`write_line`](../fn/write_line.html) | Writes `s` (string) to `f` (any writable byte source) plus a trailing `\n` | [File I/O](file-io.md) |
| [`write_npy`](../fn/write_npy.html) | Writes a number, bool, vector, matrix or complex form of those as a version-1 `.npy` file NumPy can load: `float64`, `bool` or `complex128`, C order, bit-exact (NaN, infinities and `-0.0`.. | [File I/O](file-io.md) |
| [`write_npz`](../fn/write_npz.html) | Writes the fields of a record as an uncompressed `.npz` (what `numpy.savez` makes); each field is stored as `write_npy` would store it | [File I/O](file-io.md) |
| [`write_report`](../fn/write_report.html) | Writes a standalone HTML report to `path` (string) — every figure, table, and printed line the script has produced up to this point in execution, bundled into one file with nothing linked.. | [File I/O](file-io.md) |
| [`write_text`](../fn/write_text.html) | Writes the whole string to a file, overwriting it, as UTF-8 with no byte-order mark | [Collections & strings](collections-strings.md) |
| [`write_uint16`](../fn/write_uint16.html) | Writes `n` (number) to `f` (any writable byte source) as an unsigned 16-bit integer | [File I/O](file-io.md) |
| [`write_uint32`](../fn/write_uint32.html) | Writes `n` (number) to `f` (any writable byte source) as an unsigned 32-bit integer | [File I/O](file-io.md) |
| [`write_uint64`](../fn/write_uint64.html) | Writes `n` (number) to `f` (any writable byte source) as an unsigned 64-bit integer | [File I/O](file-io.md) |
| [`write_uint8`](../fn/write_uint8.html) | Writes `n` to `f` (any writable byte source) as an unsigned 8-bit integer | [File I/O](file-io.md) |
| [`writeline`](../fn/writeline.html) | Writes its arguments, space-separated, and a newline, to stdout | [Collections & strings](collections-strings.md) |

## X

| | | |
|---|---|---|
| [`xbreak`](../fn/xbreak.html) | Reshapes the *main* x-axis's coordinate mapping with a fixed-width "//" jag that squeezes out the skipped range `[lo, hi]` (numbers, data units) — linear-scale axes only | [Plotting](plotting.md) |
| [`xception_net`](../fn/xception_net.html) | Small untrained Xception-style classifier: separable convolutions in residual blocks | [Statistics & ML](statistics-ml.md) |
| [`xcorr`](../fn/xcorr.html) | Returns a length-`N+M-1` vector, the full lag range (zero lag at the middle for equal-length inputs) | [Signal processing](signal-processing.md) |
| [`xlabel`](../fn/xlabel.html) | Labels the current panel's x-axis with `text` (string) | [Plotting](plotting.md) |
| [`xlim`](../fn/xlim.html) | Fixes an axis range from `lo`, `hi` (numbers, data units) | [Plotting](plotting.md) |
| [`xml2csv`](../fn/xml2csv.html) | `str` (string, XML text) is converted to CSV text: exactly `csvify(parse_xml(str))`. Returns a string | [File I/O](file-io.md) |
| [`xml2json`](../fn/xml2json.html) | Like `csv2json`, this produces the same plain array-of-row-objects shape, not `jsonify(parse_xml(str))`'s type-tagged envelope | [File I/O](file-io.md) |
| [`xmlify`](../fn/xmlify.html) | Converts any `value` (any `Value`) to an XML string — see "The `Value`<->XML mapping" below | [File I/O](file-io.md) |
| [`xor`](../fn/xor.html) | The function spelling of `a xor b` | [Collections & strings](collections-strings.md) |
| [`xscale`](../fn/xscale.html) | Sets that axis's scale from a string, `"linear"` or `"log"` | [Plotting](plotting.md) |
| [`xspan`](../fn/xspan.html) | Draws a translucent vertical band covering `x` in `[x0, x1]` (numbers, data units) across the panel's full height | [Plotting](plotting.md) |
| [`xticklabels`](../fn/xticklabels.html) | Sets categorical x tick labels from the given strings (variadic positional arguments); without an `xticks(...)` call, spread evenly across the current x-extent | [Plotting](plotting.md) |
| [`xticks`](../fn/xticks.html) | Sets explicit x tick positions from `positions` (Vec of numbers, data units), paired in order with `xticklabels(...)` when both are set | [Plotting](plotting.md) |

## Y

| | | |
|---|---|---|
| [`ybreak`](../fn/ybreak.html) | Same as `xbreak`, on the y-axis: squeezes out `[lo, hi]` (numbers, data units) | [Plotting](plotting.md) |
| [`ylabel`](../fn/ylabel.html) | Labels the current panel's y-axis with `text` (string) | [Plotting](plotting.md) |
| [`ylim`](../fn/ylim.html) | Fixes an axis range from `lo`, `hi` (numbers, data units) | [Plotting](plotting.md) |
| [`yscale`](../fn/yscale.html) | Sets that axis's scale from a string, `"linear"` or `"log"` | [Plotting](plotting.md) |
| [`yspan`](../fn/yspan.html) | Draws a translucent horizontal band covering `y` in `[y0, y1]` (numbers, data units) across the panel's full width | [Plotting](plotting.md) |
| [`yticklabels`](../fn/yticklabels.html) | `yticks` takes a Vec of numbers (tick positions, data units); `yticklabels` takes variadic strings to relabel them in order | [Plotting](plotting.md) |
| [`yticks`](../fn/yticks.html) | `yticks` takes a Vec of numbers (tick positions, data units); `yticklabels` takes variadic strings to relabel them in order | [Plotting](plotting.md) |

## Z

| | | |
|---|---|---|
| [`zeros`](../fn/zeros.html) | A vector or matrix of zeros. One numeric argument `n` gives a length-`n` `Vec`; two arguments `rows`, `cols` give a `rows×cols` `Mat` — even a degenerate two-argument shape like `zeros(n,.. | [Core maths](core-math.md) |
| [`zeros_like`](../fn/zeros_like.html) | A vector or matrix of the same shape as `x` (a `Vec` or `Mat`), filled with one or zero respectively — the shape is read directly from `x`, so it cannot fall out of step with it | [Core maths](core-math.md) |
| [`zeta`](../fn/zeta.html) | The Riemann zeta function for real `s`, elementwise (number, `Vec` or `Mat`): `zeta(2) = pi²/6`, `zeta(4) = pi⁴/90`, `zeta(0) = -1/2`, `zeta(-1) = -1/12`, the trivial zeros `zeta(-2k) = 0`,.. | [Core maths](core-math.md) |
| [`zip`](../fn/zip.html) | Returns a `List` of tuples, pairing up the collections element by element, stopping at the shortest | [Collections & strings](collections-strings.md) |
| [`zlib_decompress`](../fn/zlib_decompress.html) | Inflates a zlib stream (RFC 1950 wrapper around RFC 1951 DEFLATE): `data` is a `Str` or a `Vec` of 0-255 byte values; `as_str` (named boolean, default `false`) asks for text instead of bytes | [File I/O](file-io.md) |
| [`zoom_inset`](../fn/zoom_inset.html) | Magnifies the data region `x` in `[x0, x1]`, `y` in `[y0, y1]` (numbers, data units) into an auto-placed inset panel, with a dashed zoom-box drawn over the source region and connector lines.. | [Plotting](plotting.md) |
| [`zpk`](../fn/zpk.html) | Returns a record `{z, p, k}`: zeros and poles as complex vectors and the gain, for `H(z) = k * prod(z - z_i) / prod(z - p_i)` | [Signal processing](signal-processing.md) |

## Native modules

Not builtins, and deliberately not in the count above: these
come from modules compiled into the engine, and a program
reaches them with `import`, which opens the bare name and
leaves the qualified one available too.

| | | |
|---|---|---|
| [`codec.decode_flac`](../fn/codec.decode_flac.html) | Decodes a FLAC file to samples | [File I/O](file-io.md) |
| [`codec.decode_mp3`](../fn/codec.decode_mp3.html) | Decodes an MP3 file. Same arguments and same two return forms as `codec.decode_flac` | [File I/O](file-io.md) |
| [`codec.decode_wav`](../fn/codec.decode_wav.html) | Decodes a WAV file. Same arguments and same two return forms as `codec.decode_flac` | [File I/O](file-io.md) |
| [`codec.encode_wav`](../fn/codec.encode_wav.html) | The same encoder as `codec.write_wav`, returning the file's bytes as a `Vec` of whole numbers 0-255 instead of writing them — the exact inverse of what `codec.decode_wav` accepts, so a.. | [File I/O](file-io.md) |
| [`codec.flac_info`](../fn/codec.flac_info.html) | Reads a FLAC file's header without decoding any audio, which is how to check a file is what you expect before paying for the samples | [File I/O](file-io.md) |
| [`codec.write_wav`](../fn/codec.write_wav.html) | Writes audio out as a WAV file | [File I/O](file-io.md) |
| [`xlsx.add_chart`](../fn/xlsx.add_chart.html) | Adds a native Excel chart that refers to the cells, so it follows later edits in Excel/LibreOffice | [File I/O](file-io.md) |
| [`xlsx.add_comment`](../fn/xlsx.add_comment.html) | Attaches a note to a cell (the red corner; the text shows on hover) | [File I/O](file-io.md) |
| [`xlsx.add_image`](../fn/xlsx.add_image.html) | Places a PNG, JPEG or GIF with its top-left corner at cell `at` (default: two columns right of the used range, row 2, like `add_chart`) | [File I/O](file-io.md) |
| [`xlsx.add_nyquist_chart`](../fn/xlsx.add_nyquist_chart.html) | A Nyquist plot for impedance spectroscopy: Z' (range `re`) along x, -Z'' up, the axes on the SAME scale with square gridlines, so a semicircle stays round | [File I/O](file-io.md) |
| [`xlsx.add_sheet`](../fn/xlsx.add_sheet.html) | Adds an empty sheet. `xlsx.rename_sheet(wb, sheet, new)` and `xlsx.delete_sheet(wb, sheet)` rename and remove (the last sheet cannot be removed) | [File I/O](file-io.md) |
| [`xlsx.add_validation`](../fn/xlsx.add_validation.html) | Restricts what can be typed into `range` | [File I/O](file-io.md) |
| [`xlsx.autofilter`](../fn/xlsx.autofilter.html) | Puts filter buttons on the header row of `range` (header row plus the data below it) | [File I/O](file-io.md) |
| [`xlsx.clear`](../fn/xlsx.clear.html) | Empties a range: `what="contents"` removes values and formulas and keeps the formatting, `"formats"` removes the formatting and keeps the values, `"all"` both | [File I/O](file-io.md) |
| [`xlsx.color_scale`](../fn/xlsx.color_scale.html) | Colours every cell of `range` on a scale from its lowest value (`low`) to its highest (`high`); with `mid=` a three-colour scale centred on the 50th percentile | [File I/O](file-io.md) |
| [`xlsx.column_width`](../fn/xlsx.column_width.html) | Column width in Excel's character units (0-255); `xlsx.row_height(wb, sheet, row, points)` sets a row's height | [File I/O](file-io.md) |
| [`xlsx.conditional_format`](../fn/xlsx.conditional_format.html) | Highlights the cells of `range` that satisfy `rule`: `"greater_than"`, `"less_than"`, `"greater_equal"`, `"less_equal"`, `"equal"`, `"not_equal"`, `"between"`/`"not_between"` (two values,.. | [File I/O](file-io.md) |
| [`xlsx.copy_sheet`](../fn/xlsx.copy_sheet.html) | Copies a sheet to a new one named `new_name`, appended after the last sheet: cells, formulas, formatting, merges, column widths, freeze panes, conditional formats, validations, and the.. | [File I/O](file-io.md) |
| [`xlsx.create_table`](../fn/xlsx.create_table.html) | Turns `range` into an Excel Table named `name` (letters, digits, `_` and `.`, starting with a letter or `_`, not a cell address like `A1`; unique in the workbook): banded rows, filter.. | [File I/O](file-io.md) |
| [`xlsx.define_name`](../fn/xlsx.define_name.html) | A workbook-level defined name, e.g. `xlsx.define_name(wb, "Frequency", "Data!$A$2:$A$100")` | [File I/O](file-io.md) |
| [`xlsx.delete_columns`](../fn/xlsx.delete_columns.html) | not described in a chapter yet | |
| [`xlsx.delete_rows`](../fn/xlsx.delete_rows.html) | not described in a chapter yet | |
| [`xlsx.delete_sheet`](../fn/xlsx.delete_sheet.html) | not described in a chapter yet | |
| [`xlsx.discard`](../fn/xlsx.discard.html) | Releases the handle early; handles otherwise live until the run ends | [File I/O](file-io.md) |
| [`xlsx.fill_formula`](../fn/xlsx.fill_formula.html) | Stores `formula` in every cell of `range`, shifting its relative references from the range's first cell the way Excel's fill-down does (`$`-anchored parts, string literals and quoted sheet.. | [File I/O](file-io.md) |
| [`xlsx.format_cells`](../fn/xlsx.format_cells.html) | Formats every cell of `range`: colours as `#rrggbb`, `number_format` in Excel's own codes (`0.00`, `0.00E+00`, `yyyy-mm-dd`), `align` left/center/right | [File I/O](file-io.md) |
| [`xlsx.formula`](../fn/xlsx.formula.html) | The formula in a cell without its leading `=`, or `none` | [File I/O](file-io.md) |
| [`xlsx.freeze_panes`](../fn/xlsx.freeze_panes.html) | Freezes the rows above and the columns left of `cell`: `"A2"` keeps the header row in view, `"B2"` the header row and first column | [File I/O](file-io.md) |
| [`xlsx.get_cell`](../fn/xlsx.get_cell.html) | The value of one cell, `cell` as Excel shows it (`"B3"`); `sheet` is a name or a 0-based index | [File I/O](file-io.md) |
| [`xlsx.get_range`](../fn/xlsx.get_range.html) | A rectangular range (`"A1:C20"`) as a list of rows of cell values; with `numeric=true`, a matrix with `NaN` for anything that is not a number | [File I/O](file-io.md) |
| [`xlsx.hide_sheet`](../fn/xlsx.hide_sheet.html) | Hides a sheet: `state="hidden"` (Excel's Hide; the user can Unhide it), `"very_hidden"` (not in Excel's Unhide list -- only reachable from the VBA editor or by calling this again) or.. | [File I/O](file-io.md) |
| [`xlsx.insert_columns`](../fn/xlsx.insert_columns.html) | not described in a chapter yet | |
| [`xlsx.insert_rows`](../fn/xlsx.insert_rows.html) | Inserts `n` rows before 1-based `row`, shifting references | [File I/O](file-io.md) |
| [`xlsx.merge`](../fn/xlsx.merge.html) | Merges a range into one cell | [File I/O](file-io.md) |
| [`xlsx.move_range`](../fn/xlsx.move_range.html) | Moves `range` so its top-left corner lands on cell `to` (on `to_sheet`, default the same sheet), taking values, formulas and formatting and overwriting what was there; blanks in the source.. | [File I/O](file-io.md) |
| [`xlsx.new`](../fn/xlsx.new.html) | A new workbook with one empty sheet, `Sheet1` | [File I/O](file-io.md) |
| [`xlsx.open`](../fn/xlsx.open.html) | Opens an existing workbook for editing in place and returns a handle (a small `Model`); every `xlsx.*` edit below changes the workbook behind it until `xlsx.save_as` | [File I/O](file-io.md) |
| [`xlsx.read`](../fn/xlsx.read.html) | Reads one worksheet of a workbook into a `Table`, the same type `read_csv` produces, so everything that consumes a CSV consumes a spreadsheet unchanged | [File I/O](file-io.md) |
| [`xlsx.rename_sheet`](../fn/xlsx.rename_sheet.html) | not described in a chapter yet | |
| [`xlsx.row_height`](../fn/xlsx.row_height.html) | not described in a chapter yet | |
| [`xlsx.save_as`](../fn/xlsx.save_as.html) | Writes the workbook to `path` (overwriting) | [File I/O](file-io.md) |
| [`xlsx.set_cell`](../fn/xlsx.set_cell.html) | Sets one cell to a number, string, boolean, or `none` (empty) | [File I/O](file-io.md) |
| [`xlsx.set_formula`](../fn/xlsx.set_formula.html) | Stores a formula (the `=` is optional) | [File I/O](file-io.md) |
| [`xlsx.set_range`](../fn/xlsx.set_range.html) | Writes a `Table` (its column names first, unless `header=false`), a matrix, a vector (one column) or a list of rows, with its top-left corner at `anchor` | [File I/O](file-io.md) |
| [`xlsx.sheets`](../fn/xlsx.sheets.html) | Names a workbook's worksheets without reading any of them, so a program can find out what it is holding before deciding what to load | [File I/O](file-io.md) |
| [`xlsx.sort_range`](../fn/xlsx.sort_range.html) | Sorts the rows of `range` by one or more key columns: `by="C"` is a column of the sheet, `by=2` the second column of the range, a list (`by=["B", "A"]`) breaks ties by the next key, and.. | [File I/O](file-io.md) |
| [`xlsx.to_pdf`](../fn/xlsx.to_pdf.html) | Converts the workbook to PDF through LibreOffice (see `docx.to_pdf`) | [File I/O](file-io.md) |
| [`xlsx.used_range`](../fn/xlsx.used_range.html) | The smallest range covering every non-empty cell, e.g. `"A1:D20"`, or `none` for an empty sheet | [File I/O](file-io.md) |
| [`xlsx.write`](../fn/xlsx.write.html) | Writes a `Table` out as a one-worksheet workbook | [File I/O](file-io.md) |
| [`pptx.new`](../fn/pptx.new.html) | A new, empty 16:9 presentation with four layouts: Title Slide, Title and Content, Title Only, Blank | [File I/O](file-io.md) |
| [`pptx.open`](../fn/pptx.open.html) | Opens a presentation for reading and editing and returns a handle -- surgical editing, as `docx.open` | [File I/O](file-io.md) |
| [`pptx.save_as`](../fn/pptx.save_as.html) | Writes the presentation. Refused under `--sandbox` | [File I/O](file-io.md) |
| [`pptx.discard`](../fn/pptx.discard.html) | not described in a chapter yet | |
| [`pptx.info`](../fn/pptx.info.html) | Document properties plus `slides`, `width_mm`, `height_mm` and `layouts` | [File I/O](file-io.md) |
| [`pptx.set_info`](../fn/pptx.set_info.html) | not described in a chapter yet | |
| [`pptx.slide_count`](../fn/pptx.slide_count.html) | The number of slides. `pptx.slides(p)` returns every slide's text; `pptx.slide_text(p, i)` one slide's (a line per paragraph, tables included); `pptx.slide_title(p, i)` its title.. | [File I/O](file-io.md) |
| [`pptx.slides`](../fn/pptx.slides.html) | not described in a chapter yet | |
| [`pptx.slide_text`](../fn/pptx.slide_text.html) | not described in a chapter yet | |
| [`pptx.slide_title`](../fn/pptx.slide_title.html) | not described in a chapter yet | |
| [`pptx.notes`](../fn/pptx.notes.html) | not described in a chapter yet | |
| [`pptx.find_text`](../fn/pptx.find_text.html) | Indices of the slides containing `text` | [File I/O](file-io.md) |
| [`pptx.replace_text`](../fn/pptx.replace_text.html) | Replaces across every slide (and the speaker notes unless `notes=false`), across formatting runs, keeping each match's formatting | [File I/O](file-io.md) |
| [`pptx.layouts`](../fn/pptx.layouts.html) | The layout names `add_slide` can use | [File I/O](file-io.md) |
| [`pptx.add_slide`](../fn/pptx.add_slide.html) | Adds a slide from a layout (by name, case-insensitive, or index; default Title and Content), filling its title placeholder and its body placeholder (`body` a string, one bullet per line, or.. | [File I/O](file-io.md) |
| [`pptx.delete_slide`](../fn/pptx.delete_slide.html) | Deletes a slide with its notes, and removes it from any section | [File I/O](file-io.md) |
| [`pptx.move_slide`](../fn/pptx.move_slide.html) | not described in a chapter yet | |
| [`pptx.duplicate_slide`](../fn/pptx.duplicate_slide.html) | not described in a chapter yet | |
| [`pptx.hide_slide`](../fn/pptx.hide_slide.html) | not described in a chapter yet | |
| [`pptx.unhide_slide`](../fn/pptx.unhide_slide.html) | not described in a chapter yet | |
| [`pptx.add_text`](../fn/pptx.add_text.html) | Adds a text box to slide `i`. Positions are millimetres from the top-left corner or lengths (`20 mm`); `size` in points | [File I/O](file-io.md) |
| [`pptx.add_image`](../fn/pptx.add_image.html) | Adds a PNG/JPEG/GIF; give one of `w`/`h` and the other follows the aspect ratio, neither and it is centred at 96 dpi | [File I/O](file-io.md) |
| [`pptx.add_table`](../fn/pptx.add_table.html) | Adds a table (from a `Table`, matrix or list of rows) in PowerPoint's built-in Medium Style 2 | [File I/O](file-io.md) |
| [`pptx.to_markdown`](../fn/pptx.to_markdown.html) | One `## Slide N: title` section per slide, the other text as bullets and the notes as a quote | [File I/O](file-io.md) |
| [`pptx.to_pdf`](../fn/pptx.to_pdf.html) | Converts to PDF through LibreOffice, as `docx.to_pdf` | [File I/O](file-io.md) |
| [`pptx.set_notes`](../fn/pptx.set_notes.html) | Sets slide `i`'s speaker notes (newlines start paragraphs) | [File I/O](file-io.md) |
| [`pptx.shapes`](../fn/pptx.shapes.html) | The slide's top-level shapes, back to front, as records with `id`, `name`, `kind` (`text`, `placeholder`, `shape`, `picture`, `table`, `chart`, `graphic`, `group`, `connector`),.. | [File I/O](file-io.md) |
| [`pptx.set_shape_text`](../fn/pptx.set_shape_text.html) | Replaces a text box's, placeholder's or shape's text, one paragraph per line, keeping the first run's formatting | [File I/O](file-io.md) |
| [`pptx.delete_shape`](../fn/pptx.delete_shape.html) | Deletes a shape; a relationship only it used goes too, and an image no other part uses is removed from the package | [File I/O](file-io.md) |
| [`pptx.move_shape`](../fn/pptx.move_shape.html) | Moves a shape (mm or lengths); `pptx.resize_shape(p, i, shape, [w=], [h=])` resizes it | [File I/O](file-io.md) |
| [`pptx.resize_shape`](../fn/pptx.resize_shape.html) | not described in a chapter yet | |
| [`pptx.set_slide_title`](../fn/pptx.set_slide_title.html) | Sets the slide's title placeholder text, adding the title placeholder from the slide's layout if the slide has none | [File I/O](file-io.md) |
| [`pptx.bring_to_front`](../fn/pptx.bring_to_front.html) | Draws the shape on top of the others; `pptx.send_to_back(p, i, shape)` behind them | [File I/O](file-io.md) |
| [`pptx.send_to_back`](../fn/pptx.send_to_back.html) | not described in a chapter yet | |
| [`pptx.set_link`](../fn/pptx.set_link.html) | Makes every occurrence of `text` in the shape a hyperlink to `url` (splitting a run where the match is only part of it; the pieces keep its formatting), or without `text=` all of the.. | [File I/O](file-io.md) |
| [`pptx.links`](../fn/pptx.links.html) | not described in a chapter yet | |
| [`pptx.theme_colors`](../fn/pptx.theme_colors.html) | The theme's colour scheme as a record of `#RRGGBB` strings: `dk1`, `lt1`, `dk2`, `lt2`, `accent1`...`accent6`, `hlink`, `folHlink` | [File I/O](file-io.md) |
| [`pptx.theme_fonts`](../fn/pptx.theme_fonts.html) | not described in a chapter yet | |
| [`pptx.set_theme_colors`](../fn/pptx.set_theme_colors.html) | Sets colour-scheme slots (`"#RRGGBB"`); `pptx.set_theme_fonts(p, [major=], [minor=])` sets the heading/body typefaces | [File I/O](file-io.md) |
| [`pptx.set_theme_fonts`](../fn/pptx.set_theme_fonts.html) | not described in a chapter yet | |
| [`pptx.add_chart`](../fn/pptx.add_chart.html) | Adds a native, scalable PowerPoint chart to slide `i` from numbers given directly (a vector or a table column such as `data.z`); returns the new shape's id | [File I/O](file-io.md) |
| [`pptx.add_nyquist_chart`](../fn/pptx.add_nyquist_chart.html) | A Nyquist plot for impedance spectroscopy on slide `i`: Z' along x, -Z'' up, both axes on the SAME scale with square gridlines, so a semicircle stays round | [File I/O](file-io.md) |
| [`pptx.add_shape`](../fn/pptx.add_shape.html) | Adds a shape to slide `i` and returns its id | [File I/O](file-io.md) |
| [`pptx.align_shapes`](../fn/pptx.align_shapes.html) | Lines `shapes` (a list of ids and/or names) up: `how` is `"left"`, `"right"`, `"top"`, `"bottom"`, `"center"` (horizontally) or `"middle"` (vertically) | [File I/O](file-io.md) |
| [`pptx.rotate_shape`](../fn/pptx.rotate_shape.html) | Sets the shape's rotation to `degrees` clockwise (0 or 360 clears it; a negative angle turns it the other way) | [File I/O](file-io.md) |
| [`docx.new`](../fn/docx.new.html) | A new, empty A4 document with Normal, Title and Heading 1-3 styles | [File I/O](file-io.md) |
| [`docx.open`](../fn/docx.open.html) | Opens a Word document for reading and editing and returns a handle | [File I/O](file-io.md) |
| [`docx.save_as`](../fn/docx.save_as.html) | Writes the document (overwriting) | [File I/O](file-io.md) |
| [`docx.discard`](../fn/docx.discard.html) | not described in a chapter yet | |
| [`docx.full_text`](../fn/docx.full_text.html) | Every paragraph's text in document order -- body, tables, text boxes -- one per line, tabs and line breaks included | [File I/O](file-io.md) |
| [`docx.paragraphs`](../fn/docx.paragraphs.html) | The body-level paragraphs as a `List` of `Str` | [File I/O](file-io.md) |
| [`docx.headings`](../fn/docx.headings.html) | A `List` of `{level, text}` records for heading-styled paragraphs, resolved through the document's own style names (so a German `Überschrift 1` counts); the Title style is level 0 | [File I/O](file-io.md) |
| [`docx.find_text`](../fn/docx.find_text.html) | Indices of the body paragraphs containing `text`, as a vector | [File I/O](file-io.md) |
| [`docx.replace_text`](../fn/docx.replace_text.html) | Replaces `old` with `new` everywhere text lives -- body, tables, text boxes, headers, footers, footnotes, endnotes, comments -- even where Word split the text across formatting runs | [File I/O](file-io.md) |
| [`docx.set_paragraph`](../fn/docx.set_paragraph.html) | Replaces body paragraph `i`'s text, keeping its paragraph style and its first run's character formatting | [File I/O](file-io.md) |
| [`docx.insert_paragraph`](../fn/docx.insert_paragraph.html) | Inserts a paragraph so it becomes body paragraph `i`; takes the same keywords as `add_paragraph` | [File I/O](file-io.md) |
| [`docx.remove_paragraph`](../fn/docx.remove_paragraph.html) | not described in a chapter yet | |
| [`docx.add_heading`](../fn/docx.add_heading.html) | Appends a heading; level 0 is the Title style, 1-9 the Heading styles (created in the document's style sheet if it lacks them) | [File I/O](file-io.md) |
| [`docx.add_paragraph`](../fn/docx.add_paragraph.html) | Appends a paragraph. `size` in points, `color` `#rrggbb`, `align` left/center/right/justify, `style` a paragraph style id (`Quote`) | [File I/O](file-io.md) |
| [`docx.add_page_break`](../fn/docx.add_page_break.html) | Appends a page break | [File I/O](file-io.md) |
| [`docx.add_table`](../fn/docx.add_table.html) | Appends a bordered table from a `Table` (its column names become a bold header row that repeats on each page), a matrix or a list of rows | [File I/O](file-io.md) |
| [`docx.add_image`](../fn/docx.add_image.html) | Appends a PNG, JPEG or GIF as its own paragraph | [File I/O](file-io.md) |
| [`docx.tables`](../fn/docx.tables.html) | Every body table as a list of rows of cell texts | [File I/O](file-io.md) |
| [`docx.set_cell`](../fn/docx.set_cell.html) | not described in a chapter yet | |
| [`docx.comments`](../fn/docx.comments.html) | `{author, date, text}` records | [File I/O](file-io.md) |
| [`docx.footnotes`](../fn/docx.footnotes.html) | not described in a chapter yet | |
| [`docx.endnotes`](../fn/docx.endnotes.html) | not described in a chapter yet | |
| [`docx.info`](../fn/docx.info.html) | A record of the document properties (title, creator, created, modified, ...) plus counts: paragraphs, words, characters, tables, images, comments, headings | [File I/O](file-io.md) |
| [`docx.set_info`](../fn/docx.set_info.html) | not described in a chapter yet | |
| [`docx.accept_changes`](../fn/docx.accept_changes.html) | Accepts every tracked change (insertions kept, deletions dropped, formatting changes kept) in every part of the document; `docx.reject_changes(doc)` does the opposite | [File I/O](file-io.md) |
| [`docx.reject_changes`](../fn/docx.reject_changes.html) | not described in a chapter yet | |
| [`docx.to_markdown`](../fn/docx.to_markdown.html) | The content as Markdown: headings as `#`, tables as pipe tables, list paragraphs as `-` items | [File I/O](file-io.md) |
| [`docx.to_latex`](../fn/docx.to_latex.html) | The content as LaTeX: Title as `\title`, headings as `\section`/`\subsection`, bold/italic/underline kept, list paragraphs as `itemize`, tables as `tabular`, images as `\includegraphics`,.. | [File I/O](file-io.md) |
| [`docx.to_pdf`](../fn/docx.to_pdf.html) | Converts to PDF by running LibreOffice headless in a private profile (so it neither needs nor disturbs an open LibreOffice) | [File I/O](file-io.md) |
| [`docx.links`](../fn/docx.links.html) | Every hyperlink in the body (tables included) as `{text, url}` records; internal links come back as `#name` | [File I/O](file-io.md) |
| [`docx.add_link`](../fn/docx.add_link.html) | Makes body paragraph `i` -- all of it, or the first occurrence of the text `on` (case-sensitive) -- a hyperlink to `url` | [File I/O](file-io.md) |
| [`docx.add_comment`](../fn/docx.add_comment.html) | Attaches a comment to body paragraph `i` (or to the text `on` in it), creating the document's comments part when it has none | [File I/O](file-io.md) |
| [`docx.bookmarks`](../fn/docx.bookmarks.html) | not described in a chapter yet | |
| [`docx.add_bookmark`](../fn/docx.add_bookmark.html) | Puts a bookmark named `name` around body paragraph `i` (or the text `on` in it) -- the target for `add_cross_ref` and `#name` links | [File I/O](file-io.md) |
| [`docx.add_cross_ref`](../fn/docx.add_cross_ref.html) | Appends a cross-reference to bookmark `name` at the end of body paragraph `i`: `show="text"` shows the bookmarked text (a `REF` field, filled in now with the true text), `"page"` its page.. | [File I/O](file-io.md) |
| [`docx.fields`](../fn/docx.fields.html) | not described in a chapter yet | |
| [`docx.add_field`](../fn/docx.add_field.html) | Appends any field -- `"PAGE"`, `"NUMPAGES"`, `"DATE \\@ \"d MMMM yyyy\""`, `"REF name \\h"` -- to the end of body paragraph `i`, marked dirty so the word processor computes it on open;.. | [File I/O](file-io.md) |
| [`docx.add_toc`](../fn/docx.add_toc.html) | Inserts a table-of-contents field for heading levels 1 to `levels`, before body paragraph `at` (or at the end), optionally under a `title` paragraph | [File I/O](file-io.md) |
| [`docx.sections`](../fn/docx.sections.html) | Each section's page setup as a record: `width`, `height`, `top`, `bottom`, `left`, `right` (mm), `orientation` (`"portrait"`/`"landscape"`), `start` (`next_page`, `continuous`, `even_page`,.. | [File I/O](file-io.md) |
| [`docx.page_setup`](../fn/docx.page_setup.html) | Changes page size (`"A4"`, `"A3"`, `"A5"`, `"B5"`, `"Letter"`, `"Legal"`, or `[width, height]`), orientation (`"portrait"`/`"landscape"`, which swaps width and height) and margins.. | [File I/O](file-io.md) |
| [`docx.add_section_break`](../fn/docx.add_section_break.html) | Ends the current section at the end of the document; what is added next is a new section starting `next_page`, `continuous`, `even_page` or `odd_page`, with the same page setup until.. | [File I/O](file-io.md) |
| [`docx.header_text`](../fn/docx.header_text.html) | The text of a section's header (following inheritance from earlier sections), one line per paragraph, or `none` if it has none | [File I/O](file-io.md) |
| [`docx.footer_text`](../fn/docx.footer_text.html) | not described in a chapter yet | |
| [`docx.set_header`](../fn/docx.set_header.html) | Sets a header's text, replacing its content (creating the header part if there is none) | [File I/O](file-io.md) |
| [`docx.set_footer`](../fn/docx.set_footer.html) | not described in a chapter yet | |
| [`docx.add_list_item`](../fn/docx.add_list_item.html) | Appends a bulleted (`kind="bullet"`) or numbered (`kind="number"`) list paragraph at nesting `level` 0-8, creating the document's numbering definitions when it has none | [File I/O](file-io.md) |
| [`docx.set_list`](../fn/docx.set_list.html) | Makes existing body paragraph `i` a list item, or plain again with `kind="none"` | [File I/O](file-io.md) |
| [`docx.add_column`](../fn/docx.add_column.html) | Inserts a column so it becomes grid column `at` (default: appended), with one value per row | [File I/O](file-io.md) |
| [`docx.add_footnote`](../fn/docx.add_footnote.html) | Creates a footnote with `text` (`\n` starts a new paragraph in it) anchored after the first occurrence of `on` in body paragraph `i`, or at the end of the paragraph | [File I/O](file-io.md) |
| [`docx.add_row`](../fn/docx.add_row.html) | Inserts a row into body table `table` (0-based) so it becomes row `at` (default: appended) | [File I/O](file-io.md) |
| [`docx.format_text`](../fn/docx.format_text.html) | Formats existing text in body paragraph `i`: the first occurrence of `on`, every occurrence with `all=true`, or the whole paragraph when `on` is omitted | [File I/O](file-io.md) |
| [`docx.line_spacing`](../fn/docx.line_spacing.html) | Sets spacing for body paragraphs `i` through `to` (default: just `i`) | [File I/O](file-io.md) |
| [`docx.merge_cells`](../fn/docx.merge_cells.html) | Merges the rectangle of cells from (`row1`,`col1`) to (`row2`,`col2`), inclusive and 0-based, into one cell (a column span across, a vertical merge down) | [File I/O](file-io.md) |
| [`docx.move_paragraph`](../fn/docx.move_paragraph.html) | Moves body paragraph `from` so that it becomes body paragraph `to` (as numbered after the move) | [File I/O](file-io.md) |
| [`docx.split_cell`](../fn/docx.split_cell.html) | Undoes a merge: the merged cell containing grid cell (`row`,`col`) becomes its individual cells again, the text staying in the top-left one | [File I/O](file-io.md) |
| [`docx.track_delete`](../fn/docx.track_delete.html) | Marks text in body paragraph `i` as a tracked deletion (`w:del`, the text kept as `w:delText`): the first occurrence of `on`, every occurrence with `all=true`, or all of the paragraph --.. | [File I/O](file-io.md) |
| [`docx.track_insert`](../fn/docx.track_insert.html) | Inserts `text` into body paragraph `i` as a tracked insertion (`w:ins` by `author`, ISO 8601 `date`, default now): directly after the first occurrence of `after`, directly before the first.. | [File I/O](file-io.md) |
| [`pdf.add_annotation`](../fn/pdf.add_annotation.html) | Adds a simple annotation to a page (`page` counts from 1) | [File I/O](file-io.md) |
| [`pdf.add_attachment`](../fn/pdf.add_attachment.html) | Embeds a file under `filename` | [File I/O](file-io.md) |
| [`pdf.add_bookmark`](../fn/pdf.add_bookmark.html) | Adds a new outline entry titled `title`, pointing at `page_index` (one-based) | [File I/O](file-io.md) |
| [`pdf.add_link`](../fn/pdf.add_link.html) | Adds a `/Link` annotation over `rect=` that jumps to `target_page=` (one-based) of the SAME document | [File I/O](file-io.md) |
| [`pdf.add_page`](../fn/pdf.add_page.html) | Inserts a blank page at `index` (numbered from 1; one past the last page appends) | [File I/O](file-io.md) |
| [`pdf.add_text`](../fn/pdf.add_text.html) | Stamps one line of text on a page with its baseline starting at `(x, y)` in PDF points from the bottom-left of the unrotated page (`/Rotate` and `/CropBox` are not compensated) | [File I/O](file-io.md) |
| [`pdf.annotations`](../fn/pdf.annotations.html) | A page's annotations as a `List` of `Record`s: `index` (`Num`, the handle `pdf.remove_annotation` takes), `type` (`Str`, the annotation's `/Subtype` verbatim — `"Text"`, `"Square"`,.. | [File I/O](file-io.md) |
| [`pdf.attachments`](../fn/pdf.attachments.html) | The document's embedded files, listed via the catalog's `/Names`/`EmbeddedFiles` name tree, as a `List` of `Record`s: `filename` (`Str`) and `size` (`Num`, the decompressed byte length) | [File I/O](file-io.md) |
| [`pdf.compress`](../fn/pdf.compress.html) | The same document stored smaller (*Added in v0.4.15*): objects nothing refers to are dropped, streams are deflated (again) at the highest level and objects are packed into object streams | [File I/O](file-io.md) |
| [`pdf.content_box`](../fn/pdf.content_box.html) | The tight box of what a page visibly shows (*Added in v0.4.15*), as a `Record` `{x0, y0, x1, y1}` in the space of `pdf.crop_box`, or `none` for a page that shows nothing | [File I/O](file-io.md) |
| [`pdf.crop_box`](../fn/pdf.crop_box.html) | The page's `/CropBox` -- the region a viewer actually shows, which can be smaller than `/MediaBox` | [File I/O](file-io.md) |
| [`pdf.crop_page`](../fn/pdf.crop_page.html) | Sets a page's `/CropBox` to the given rectangle (PDF points) | [File I/O](file-io.md) |
| [`pdf.crop_to_content`](../fn/pdf.crop_to_content.html) | Auto-crops (*Added in v0.4.15*): sets each page's `/CropBox` to its `pdf.content_box` grown by `padding` points and kept inside the media box; every page when `pages` is omitted | [File I/O](file-io.md) |
| [`pdf.decrypt`](../fn/pdf.decrypt.html) | The document with its encryption removed (*Added in v0.4.15*), given the user or owner password; reads RC4, AES-128 and AES-256 files | [File I/O](file-io.md) |
| [`pdf.delete_page`](../fn/pdf.delete_page.html) | Removes `page` -- one page number, or (from v0.4.15) a `Vec`/`List` of them, all numbered as in the document given (a page listed twice is an error) | [File I/O](file-io.md) |
| [`pdf.duplicate_page`](../fn/pdf.duplicate_page.html) | Inserts a copy of `page` immediately after it | [File I/O](file-io.md) |
| [`pdf.encrypt`](../fn/pdf.encrypt.html) | A password-protected copy (*Added in v0.4.15*): AES-256, security handler revision 6, the strongest scheme PDF has (files it writes were opened with qpdf, MuPDF, pypdf and PDFium) | [File I/O](file-io.md) |
| [`pdf.extract_attachment`](../fn/pdf.extract_attachment.html) | The raw bytes of the first embedded file named `filename`; a name that is not there is a named error | [File I/O](file-io.md) |
| [`pdf.extract_image`](../fn/pdf.extract_image.html) | Decodes image number `index` (from `pdf.images`) of page `page` to an `Image` | [File I/O](file-io.md) |
| [`pdf.extract_pages`](../fn/pdf.extract_pages.html) | A new PDF holding just the pages asked for | [File I/O](file-io.md) |
| [`pdf.extract_text`](../fn/pdf.extract_text.html) | Text reconstructed from a PDF's content streams | [File I/O](file-io.md) |
| [`pdf.fill_form`](../fn/pdf.fill_form.html) | Fills form fields (*Added in v0.4.15*) | [File I/O](file-io.md) |
| [`pdf.find_text`](../fn/pdf.find_text.html) | Searches every page's `pdf.extract_text` output for `query` (built on that function, not a separate reconstruction — the same warning below applies: a page `extract_text` cannot read is a.. | [File I/O](file-io.md) |
| [`pdf.fix_field_names`](../fn/pdf.fix_field_names.html) | Repairs a form in which separate fields share one name, so that typing in one box fills them all (*Added in v0.4.16*) | [File I/O](file-io.md) |
| [`pdf.fonts`](../fn/pdf.fonts.html) | The fonts the pages use (*Added in v0.4.15*), including those inside Form XObjects: a `List` of `Record`s `name` (`/BaseFont`, with any `ABCDEF+` subset prefix; `""` for a Type3 font.. | [File I/O](file-io.md) |
| [`pdf.form_fields`](../fn/pdf.form_fields.html) | The fields of a fillable form (*Added in v0.4.15*), as a `List` of `Record`s in the document's order: `name` (fully qualified, such as `address.city`), `type` (`"text"`, `"checkbox"`,.. | [File I/O](file-io.md) |
| [`pdf.from_html`](../fn/pdf.from_html.html) | A web page as a PDF. `src` is the path of an `.html` file, an `http(s)` address, or the HTML text itself (it begins with `<`) | [File I/O](file-io.md) |
| [`pdf.from_images`](../fn/pdf.from_images.html) | A new PDF with one page per picture (*Added in v0.4.15*), in list order | [File I/O](file-io.md) |
| [`pdf.images`](../fn/pdf.images.html) | Lists the embedded images (image XObjects) of the pages asked for, default every page, as a `List` of `Record`s: `page` (`Num`), `index` (`Num`, from 1 within the page -- the number.. | [File I/O](file-io.md) |
| [`pdf.info`](../fn/pdf.info.html) | Reads what a PDF says about itself, without extracting any content | [File I/O](file-io.md) |
| [`pdf.media_box`](../fn/pdf.media_box.html) | The page's `/MediaBox` -- the boundary a PDF prints on, in PDF points (1/72 inch) | [File I/O](file-io.md) |
| [`pdf.merge`](../fn/pdf.merge.html) | Joins several PDFs into one, in list order, keeping every page | [File I/O](file-io.md) |
| [`pdf.move_page`](../fn/pdf.move_page.html) | Relocates page `from` so it becomes page `to`, keeping every other page's relative order | [File I/O](file-io.md) |
| [`pdf.objects`](../fn/pdf.objects.html) | What is on one page and where (*Added in v0.4.15*) | [File I/O](file-io.md) |
| [`pdf.outlines`](../fn/pdf.outlines.html) | The document's bookmark/outline tree, flattened into a `Table` — one row per entry, depth-first | [File I/O](file-io.md) |
| [`pdf.page_count`](../fn/pdf.page_count.html) | Counts a PDF's pages. `src` (string path, or `Vec` of bytes) is the document | [File I/O](file-io.md) |
| [`pdf.page_size`](../fn/pdf.page_size.html) | The size of a page as displayed (*Added in v0.4.15*): a `Record` `{width, height}` in points of its crop box (within the media box), swapped when `/Rotate` is 90 or 270 | [File I/O](file-io.md) |
| [`pdf.remove_annotation`](../fn/pdf.remove_annotation.html) | Removes the `index`-th entry of a page's `/Annots` array (the `index` `pdf.annotations` reports), deleting the underlying object too | [File I/O](file-io.md) |
| [`pdf.render`](../fn/pdf.render.html) | Renders one page (numbered from 1) to an `Image` -- text, vector graphics, images and annotations, composited onto white -- at `dpi` dots per inch (a page is `width_in_points * dpi / 72`.. | [File I/O](file-io.md) |
| [`pdf.replace_text`](../fn/pdf.replace_text.html) | Changes text in an existing PDF and returns the edited file as a `Vec` of bytes (save with `bytes_write`) | [File I/O](file-io.md) |
| [`pdf.reverse_pages`](../fn/pdf.reverse_pages.html) | Reverses page order: the last page becomes the first and vice versa | [File I/O](file-io.md) |
| [`pdf.rotate_page`](../fn/pdf.rotate_page.html) | Sets a page's `/Rotate` -- degrees a viewer turns the page CLOCKWISE before display | [File I/O](file-io.md) |
| [`pdf.set_metadata`](../fn/pdf.set_metadata.html) | Writes into a PDF's `/Info` dictionary (creating it if the file has none), touching only the fields passed — a keyword left out is left exactly as it was, never cleared | [File I/O](file-io.md) |
| [`pdf.split_at`](../fn/pdf.split_at.html) | Splits `src` into exactly two documents at `index` (numbered from 1): the first holds pages `1..index`, the second `index..page_count` | [File I/O](file-io.md) |
| [`pdf.split_every`](../fn/pdf.split_every.html) | Splits `src` into consecutive chunks of up to `n` pages each, in document order (the last chunk may be shorter) | [File I/O](file-io.md) |
| [`pdf.strip_metadata`](../fn/pdf.strip_metadata.html) | Removes a PDF's `/Info` dictionary entirely, and its catalog's `/Metadata` XMP stream reference if it has one (the XMP stream's own contents are not parsed — only the reference to it is.. | [File I/O](file-io.md) |
| [`pdf.structural_diff`](../fn/pdf.structural_diff.html) | A coarse, non-content comparison: page count, per-page `/MediaBox` size, whether each document has an outline (`/Outlines`) and each document's total annotation count | [File I/O](file-io.md) |
| [`pdf.text_diff`](../fn/pdf.text_diff.html) | Page-by-page text diff of two documents, built entirely on `pdf.extract_text`/`pdf.page_count` | [File I/O](file-io.md) |
| [`pdf.to_html`](../fn/pdf.to_html.html) | A simple HTML fragment for the pages asked for (default all; `pages` is a page number or a list of them): one `<section class="page" data-page="N">` per page holding one `<p>` per.. | [File I/O](file-io.md) |
| [`pdf.watermark`](../fn/pdf.watermark.html) | Stamps `text` across the middle of each page (*Added in v0.4.15*), or of the pages in `pages=`, over the content, with real transparency | [File I/O](file-io.md) |
| [`pdf.write_merge`](../fn/pdf.write_merge.html) | Exactly `pdf.merge`, written to a file instead of returned | [File I/O](file-io.md) |
| [`pdf.write_pages`](../fn/pdf.write_pages.html) | Exactly `pdf.extract_pages`, written to a file instead of returned | [File I/O](file-io.md) |
| [`image.load`](../fn/image.load.html) | not described in a chapter yet | |
| [`image.luma`](../fn/image.luma.html) | not described in a chapter yet | |
| [`image.regions`](../fn/image.regions.html) | Returns a `Table`, one row per non-empty label, ordered by label id — the `regionprops`-shaped measurement but as columns rather than a `List` of `Record`s, so a measurement can be.. | [Images](images.md) |
| [`image.blur`](../fn/image.blur.html) | not described in a chapter yet | |
| [`image.canny`](../fn/image.canny.html) | not described in a chapter yet | |
| [`image.bilateral`](../fn/image.bilateral.html) | not described in a chapter yet | |
| [`image.distance_transform`](../fn/image.distance_transform.html) | not described in a chapter yet | |
| [`image.skeleton`](../fn/image.skeleton.html) | not described in a chapter yet | |
| [`image.fill_holes`](../fn/image.fill_holes.html) | not described in a chapter yet | |
| [`image.contours`](../fn/image.contours.html) | not described in a chapter yet | |
| [`image.autocrop`](../fn/image.autocrop.html) | not described in a chapter yet | |
| [`image.sobel`](../fn/image.sobel.html) | Computes the 3x3 Sobel gradient over `img`'s BT.601 luma (replicate/clamped border) | [Images](images.md) |
| [`image.scharr`](../fn/image.scharr.html) | Same signature, same `direction=` convention, and the same border/luma handling as `image.sobel`, but with the Scharr 3x3 kernel (`[-3,0,3; -10,0,10; -3,0,3]`, transposed for the.. | [Images](images.md) |
| [`image.laplacian`](../fn/image.laplacian.html) | Any other `kernel_size` is refused by name | [Images](images.md) |
| [`image.gradient_magnitude`](../fn/image.gradient_magnitude.html) | Gradient magnitude `sqrt(gx^2 + gy^2)` from the Sobel gradient over `img`'s BT.601 luma — the same value `image.sobel(img)`/`image.sobel(img, direction="both")` returns, under its own more.. | [Images](images.md) |
| [`image.rgb2hsv`](../fn/image.rgb2hsv.html) | Per-pixel RGB→HSV conversion (the whole-`Image` counterpart to the scalar `to_hsv`), reusing the exact same conversion the scalar builtin uses | [Images](images.md) |
| [`image.hsv2rgb`](../fn/image.hsv2rgb.html) | Converts back to 8-bit RGB, rounding and clamping each channel to `0..255` | [Images](images.md) |
| [`image.rgb2lab`](../fn/image.rgb2lab.html) | Per-pixel sRGB→CIE L\*a\*b\* conversion (D65 white point), the whole-`Image` counterpart to the scalar `to_lab`, reusing its exact conversion math | [Images](images.md) |
| [`image.lab2rgb`](../fn/image.lab2rgb.html) | Converts back to 8-bit sRGB, clamped into gamut | [Images](images.md) |
| [`image.watershed`](../fn/image.watershed.html) | Marker-controlled watershed segmentation (priority-flood/Meyer's algorithm): floods strictly by ascending `surface` value, 4-connected, growing each marker's labeled region outward; where.. | [Images](images.md) |
| [`svg.rect`](../fn/svg.rect.html) | An axis-aligned rectangle with its top-left corner at (`x`, `y`) | [Images](images.md) |
| [`svg.circle`](../fn/svg.circle.html) | A circle of radius `r` centred on (`cx`, `cy`); `r` must be 0 or more | [Images](images.md) |
| [`svg.line`](../fn/svg.line.html) | A straight segment from (`x1`, `y1`) to (`x2`, `y2`) | [Images](images.md) |
| [`svg.path`](../fn/svg.path.html) | An arbitrary path from the SVG path-data string `d` | [Images](images.md) |
| [`svg.text`](../fn/svg.text.html) | A text run anchored at (`x`, `y`) — which in SVG is the *baseline start*, not the top-left corner | [Images](images.md) |
| [`sparse.from_triplets`](../fn/sparse.from_triplets.html) | not described in a chapter yet | |
| [`sparse.from_dense`](../fn/sparse.from_dense.html) | not described in a chapter yet | |
| [`sparse.eye`](../fn/sparse.eye.html) | not described in a chapter yet | |
| [`sparse.diag`](../fn/sparse.diag.html) | not described in a chapter yet | |
| [`sparse.random`](../fn/sparse.random.html) | not described in a chapter yet | |
| [`sparse.size`](../fn/sparse.size.html) | not described in a chapter yet | |
| [`sparse.nnz`](../fn/sparse.nnz.html) | not described in a chapter yet | |
| [`sparse.density`](../fn/sparse.density.html) | not described in a chapter yet | |
| [`sparse.to_dense`](../fn/sparse.to_dense.html) | not described in a chapter yet | |
| [`sparse.get`](../fn/sparse.get.html) | not described in a chapter yet | |
| [`sparse.triplets`](../fn/sparse.triplets.html) | not described in a chapter yet | |
| [`sparse.transpose`](../fn/sparse.transpose.html) | not described in a chapter yet | |
| [`sparse.add`](../fn/sparse.add.html) | not described in a chapter yet | |
| [`sparse.sub`](../fn/sparse.sub.html) | not described in a chapter yet | |
| [`sparse.scale`](../fn/sparse.scale.html) | not described in a chapter yet | |
| [`sparse.mul`](../fn/sparse.mul.html) | not described in a chapter yet | |
| [`sparse.hadamard`](../fn/sparse.hadamard.html) | not described in a chapter yet | |
| [`sparse.solve`](../fn/sparse.solve.html) | not described in a chapter yet | |
| [`sparse.cg`](../fn/sparse.cg.html) | not described in a chapter yet | |
| [`sparse.gmres`](../fn/sparse.gmres.html) | not described in a chapter yet | |
| [`sparse.bicgstab`](../fn/sparse.bicgstab.html) | not described in a chapter yet | |
| [`sparse.diffmat`](../fn/sparse.diffmat.html) | not described in a chapter yet | |
| [`sparse.laplacian`](../fn/sparse.laplacian.html) | not described in a chapter yet | |

