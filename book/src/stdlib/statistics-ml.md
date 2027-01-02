# Statistics & Machine Learning

Every statistics, machine-learning and estimation builtin that runs today.
The list is read off the interpreter's own dispatch table, so nothing here
is aspirational. Plain descriptive statistics — `mean`, `std`, `var`,
`median` — are in [Core Maths](core-math.md); this chapter starts at
correlation and goes up.

## Example data

A regression problem and a held-out set. Every example below runs against
these.

```qu
X    = randn(120, 3, seed = 3)   # 120 samples, 3 features
beta = [2.0, -1.0, 0.5]
y    = X * beta + 0.1 * randn(120, seed = 4)
Xnew = randn(30, 3, seed = 5)
ynew = Xnew * beta
```

## Descriptive statistics

| Function | Signature | Description |
|---|---|---|
| `corr` <br> *Changed in v0.4.53* | `corr(x, y, [method="pearson"])` | Correlation between two length-`N` numeric vectors `x` and `y`: `"pearson"` for a straight line, `"spearman"` or `"kendall"` for "the more, the more" along any curve. Returns one number in `[-1, 1]`. `corr_test` says whether it is more than chance. `xcorr` is the lag-by-lag version. |
| `cov` | `cov(x, y)` | Sample covariance between two length-`N` numeric vectors `x` and `y`, `N-1` denominator — the same convention `var` and `std` use. Returns a single number. |
| `histcounts` <br> *Added in v0.4.53* | `histcounts(x, [bins], [range=], [normalize="count"])` | How many values fall in each bin, what `hist` draws. `bins` is how many (by default the square root of the number of values), or their edges: `histcounts(x, [0, 1, 2, 5])`. `range=[lo, hi]` spans a number of bins over other limits than the smallest and largest value. `normalize` is `"count"`, `"probability"` (sum 1), `"density"` (area 1) or `"cumulative"`. A record: `counts`, `centers`, `edges`, and `outside`, how many values lie in no bin. A bin holds its lower edge, the last one its upper edge, too. `nan` is an error that says where it is. Values may have a unit. |
| `crosstab` <br> *Added in v0.4.53* | `crosstab(a, b)` or `crosstab(t, "a", "b")` | How often each pair occurs: a table with a row for each value of `a` and a column for each value of `b`. `chi2test` and `fisher_exact` take it as it is. |
| `distances` <br> *Added in v0.4.53* | `distances(X, [Y], [metric="euclidean"], [p=3])` | The distance of each row of `X` from each row of `Y`, without `Y` from the other rows of `X`. `metric` is `"euclidean"`, `"squared"`, `"manhattan"`, `"chebyshev"`, `"minkowski"` (with the power `p`; `p=inf` is `"chebyshev"`), `"cosine"`, `"correlation"`, `"hamming"` (the share of coordinates that differ), `"mahalanobis"` (in units of the spread of the rows of `X`, as `pdist2` does; of `Y` if `X` is one point), or a function of two points, `(a, b) => max(abs(a - b))`. A vector beside a matrix is one point. |
| `mode` | `mode(x)` | The most frequent value in a numeric or categorical vector `x` of length `N`. Returns one scalar; ties go to the smallest, matching MATLAB. |
| `skewness` | `skewness(x)` | Third standardized moment, population form, of a length-`N` numeric vector `x`. Returns a single number: zero if symmetric, positive for a long upper tail. |
| `kurtosis` | `kurtosis(x)` | Fourth standardized moment, population form, of a length-`N` numeric vector `x`. Returns a single number — **not** excess kurtosis, so a normal distribution scores 3. |

Two conventions worth knowing before you compare a number against another
tool: `kurtosis` follows MATLAB (normal = 3), not SciPy's default
(`fisher=True`, normal = 0); and `corr(x, y)` is exactly
`cov(x, y) / (std(x) * std(y))`, because all three share the `N-1`
denominator.

`corr` and `cov` both answer "how do these two vectors move together",
just on different scales: `cov` keeps the original units (so it changes if
you rescale `a` or `b`), while `corr` divides that out and always lands in
`[-1, 1]`, which is why `corr` is the one worth reporting and `cov` is the
one worth using inside a formula. The example below builds `b` as a known
mix of `a` and independent noise, prints both numbers, then plots the
scatter so the number and the shape it describes sit side by side.

```qu
a = randn(200, seed = 11)
b = 0.8 * a + 0.6 * randn(200, seed = 12)
print("corr(a, b): {round(corr(a, b), 3)}")
print("cov(a, b):  {round(cov(a, b), 3)}")
scatter(a, b, color = "#4169e1", alpha = 0.6)
title("corr = {round(corr(a, b), 3)}, cov = {round(cov(a, b), 3)}")
xlabel("a")
ylabel("b")
```

`mode`, `skewness` and `kurtosis` describe the shape of one sample rather
than a relationship between two. `mode` just answers "which value showed up
most", useful on counts or categories where a mean would land between
categories that do not average into anything meaningful. `skewness` and
`kurtosis` are about the tails: a skewed sample has one tail longer than
the other, and a sample with heavy or light tails relative to a normal
distribution shows up as a `kurtosis` above or below 3. The example below
takes nine scores with one obvious outlier and reports all three in one
go:

```qu
scores = [3, 5, 5, 5, 6, 7, 7, 9, 20]
print("mode: {mode(scores)}")
print("skewness: {round(skewness(scores), 3)}")
print("kurtosis: {round(kurtosis(scores), 3)}")
```

The one outlier at 20 pulls the tail out to the right, which is exactly
what a positive `skewness` means, and pushes `kurtosis` well past the
normal distribution's 3.

## Regression

| Function | Signature | Description |
|---|---|---|
| `polyfit` | `polyfit(x, y, degree)` | Fits a least-squares polynomial of the given integer `degree` to a length-`N` vector `x` and a length-`N` vector `y`. Returns a length-`degree + 1` coefficient vector, highest-degree term first, ready for `polyval`. |
| `polyval` | `polyval(coeffs, x)` | Evaluates a coefficient vector `coeffs` (as returned by `polyfit`, highest-degree first) at `x`, either a single number or a length-`N` vector, by Horner's method. Returns a number or a length-`N` vector matching the shape of `x`. |
| `roots` <br> *Added in v0.4.14* | `roots(p)` | Roots of the polynomial whose coefficients `p` (a real `Vec`, highest power first, the order `polyfit`/`polyval` use) are given, as the eigenvalues of the companion matrix. Leading zeros are dropped; trailing zeros come back as exact `0` roots (last); a constant or all-zero `p` has no roots and gives an empty `Vec`. Returns a `Vec` when every root is real, otherwise a `CVec`. The order of the roots is unspecified (`sort` the result if you need one). Every answer is checked against the polynomial, and if the eigenvalue solver fails or is inaccurate the roots are recomputed by an Aberth iteration polished with Newton steps, so a result is never returned unverified. A multiple root of multiplicity `m` can only be found to about `eps^(1/m)` (a double root to ~1e-8), which is a property of the problem, not of the method. Errors: empty `p`, non-finite or complex coefficients, a non-vector, wrong argument count. |
| `poly` <br> *Added in v0.4.14* | `poly(r)` | Coefficients (highest power first, leading `1`) of the monic polynomial with the roots `r`, a `Vec`, `CVec` or scalar; `poly([])` is `[1]`. Returns a real `Vec` when the roots are real or come in conjugate pairs (matched to a tolerance of `1e-8` relative to each root), otherwise a `CVec`. The inverse of `roots` up to the leading coefficient. A matrix argument (characteristic polynomial) is an **error**. Errors: non-numeric or non-finite roots. |
| `deconv` <br> *Added in v0.4.14* | `deconv(b, a)` | Polynomial long division of the real coefficient `Vec` `b` by `a` (highest power first, the inverse of `conv`): returns the record `{q, r}` with `conv(a, q) + r == b`. `q` has `length(b) - length(a) + 1` coefficients, `r` has the length of `b`. When `a` is longer than `b`, `q` is `[0]` and `r` is `b`. Leading zeros of `a` are ignored. Errors: an empty argument, `a` all zeros, complex or non-finite coefficients. |
| `polyder` <br> *Added in v0.4.14* | `polyder(p)` | Derivative of the polynomial with real coefficient `Vec` `p` (highest power first); returns a `Vec` one shorter than `p` with leading zeros removed, and `[0]` for a constant. Errors: empty or non-finite `p`. |
| `polyint` <br> *Added in v0.4.14* | `polyint(p, [k])` | Antiderivative of the polynomial with real coefficient `Vec` `p`: a `Vec` one longer than `p`, whose last entry is the constant of integration `k` (a number, default `0`). Errors: empty or non-finite `p`, non-numeric `k`. |
| `ridge` | `ridge(X, y, alpha)` | Tikhonov-regularized (L2) least squares on an `N`-row, `D`-column feature matrix `X` and a length-`N` target vector `y`, with regularization strength `alpha` (a non-negative number; plain OLS at `alpha = 0`). Returns only the length-`D` coefficient vector, with **no intercept term**. |

`ridge` adds **no intercept** — append a column of ones yourself if you
want one. `ridge_model` does add one, which is the difference between the
two names.

`polyfit` and `polyval` are a matched pair: fit once, then evaluate the
same coefficients anywhere you like, whether that is the original `x`
values (to check the fit) or a finer grid (to draw a smooth curve). The
example below fits a noisy cubic, prints the recovered coefficients, and
overlays the fitted curve on the noisy points so you can see how well a
degree-3 polynomial tracks a signal that really is degree 3:

```qu
xs = -3 to 3 step 0.25
truth = 0.5 * xs .^ 3 - 2 * xs
noisy = truth + 1.5 * randn(len(xs), seed = 7)
c = polyfit(xs, noisy, 3)
print("polyfit coefficients (highest degree first): {round(c, 3)}")
scatter(xs, noisy, color = "#94a3b8", label = "measured")
plot(xs, polyval(c, xs), color = "#4169e1", width = 2, label = "cubic fit")
legend()
title("polyfit degree 3")
```

`ridge` is for when a plain OLS fit would be unstable — collinear columns,
or more columns than rows — and a small amount of shrinkage toward zero
buys back stability at the cost of a little bias. Because `ridge` never
learns an intercept, the example below sets up a design matrix `X` with
zero mean by construction (`randn`), so the "true" coefficients really are
recoverable without one:

```qu
X    = randn(120, 3, seed = 3)
beta = [2.0, -1.0, 0.5]
y    = X * beta + 0.1 * randn(120, seed = 4)
c = ridge(X, y, 0.5)
print("ridge coef: {round(c, 3)}")   # close to [2.0, -1.0, 0.5]
```

## Time series: autoregressive models

An AR(`p`) model forecasts its own future from its own fitted history, so
`predict` takes a horizon rather than new data — the one place in this
chapter where `predict` does not mean "apply to new rows".

| Function | Signature | Description |
|---|---|---|
| `ar_model` | `ar_model(x, order)` | Fits an autoregressive AR(`p`) model by Yule-Walker to a length-`N` numeric vector `x`, using the integer lag order `order` (this is `p`). Returns a fitted model Record with fields `coef` (a length-`p` vector of AR coefficients), `order` (`p` back), `mean` (the scalar series mean subtracted before fitting), `history` (the last `p` values of `x`, used to seed forecasting), `fitted` (a length-`N` vector of in-sample fitted values), and `residuals` (a length-`N` vector, `x` minus `fitted`). |
| `predict` (AR) | `ar.predict(n_ahead)` | Forecasts `n_ahead` (a positive integer) values beyond the end of the series the model was fitted on, by recursively applying the AR coefficients. Returns a length-`n_ahead` vector. |
| `arima` | `arima(x, [p=1], [d=0], [q=0])` | Fits an ARIMA(`p`, `d`, `q`) model to a length-`N` numeric vector `x`: `d` (integer, default 0) rounds of differencing, then an ARMA fit with `p` (integer, default 1) autoregressive lags and `q` (integer, default 0) moving-average lags. Estimated by Hannan-Rissanen — a long pure-AR pass to recover usable shock estimates, then one linear least-squares solve on the lagged series and those shocks — **not** exact maximum likelihood, so coefficients differ slightly from R's `arima()` on short series. Returns a fitted model Record with fields `ar` (length-`p`), `ma` (length-`q`), `mu` (the differenced series' mean), `p`, `d`, `q`, `fitted` and `residuals` (in the differenced series' space), plus `history`, `shock_history` and `levels`, which seed forecasting. `arima(x, p=k, d=0, q=0)` models the same thing `ar_model(x, k)` does, by a different estimator. Added in v0.3.0. |
| `predict` (ARIMA) | `arima.predict(n_ahead)` | Forecasts `n_ahead` (a positive integer) values beyond the end of the series, recursively, with future shocks set to their expectation of zero and past shocks taken from the fit's own residual tail. Values come back in the **original** series' units — the `d` rounds of differencing are undone. Returns a length-`n_ahead` vector. Added in v0.3.0. |

Past the first `p` steps the recursion is conditioning on its own earlier
forecasts, because an out-of-sample future is not available to condition
on. That is not a shortcut — it is what a multi-step AR forecast is — but
it does mean the uncertainty grows with the horizon in a way the returned
numbers do not show.

```qu
x = zeros(500)
x[0] = randn(seed = 21)
x[1] = randn(seed = 22)
for t = 2 to 499
    x[t] = 0.6 * x[t - 1] - 0.3 * x[t - 2] + 0.1 * randn()
end for
m = ar_model(x, 2)
print("generating: [0.6, -0.3]")
print("recovered:  {round(m.coef, 3)}")

future = m.predict(30)
plot(460 to 499, x[460:499], color = "#0f172a", label = "measured")
plot(500 to 529, future, color = "#e11d48", width = 2, label = "forecast")
legend()
title("AR(2), 30 steps ahead")
```

How close the recovery gets depends on how much record you give it. At 500
samples it lands within a few hundredths; at 100 it does not, and the
forecast inherits that error compounded once per step.

## Clustering and dimensionality reduction

These describe the dataset they were given and have no `.predict`. Where a
reusable model makes sense there is a `_model` sibling — see
[the fitted-model protocol](#the-fitted-model-protocol).

| Function | Signature | Description |
|---|---|---|
| `kmeans` <br> *Changed in v0.4.52* | `kmeans(X, k, [seed=0], [init="kmeans++"], [n_init=10], [max_iter=300])` | Groups the rows of an `N`-row, `D`-column `X` (matrix, or table of numbers) into `k` clusters with the smallest sum of squared distances to their means (Lloyd's algorithm). Returns the cluster of every row, a length-`N` vector of whole numbers `0..k-1`. Options, the same for all clusterings around `k` centres: `seed=` (whole number, default `0`); `init="kmeans++"` (starts far apart, Arthur and Vassilvitskii 2007), `"random"` (any `k` rows), or a `(k, D)` matrix of your own starts; `n_init=10`: how many starts are tried, the one with the smallest `inertia` is kept; `max_iter=300` steps per start. Clusters are numbered in the order of their first row (with your own starts: in the order of these). A row with nan or inf is an error. |
| `kmeans_centers` | `kmeans_centers(X, k, [seed=0], [init="kmeans++"], [n_init=10], [max_iter=300])` | The same run as `kmeans` with the same arguments, returning the `(k, D)` matrix of the centres instead of the labels: row `c` is the mean of cluster `c`. *Changed in v0.4.52* |
| `dbscan` | `dbscan(X, eps, min_samples)` | Density-based clustering on an `N`-row, `D`-column data matrix `X`: a number `eps` (the neighbourhood radius, in `X`'s own units) and an integer `min_samples` (the minimum neighbourhood size to count as a dense core point). Returns a length-`N` vector of integer cluster labels; points that fall in no dense cluster get label `-1`. |
| `pca` | `pca(X, k)` | Projects an `N`-row, `D`-column matrix `X` onto its top `k` principal components (columns mean-centered first). Returns the `(N, k)` projected coordinate matrix. |
| `pca_components` | `pca_components(X, k)` | Fits the same PCA as `pca` on `X` and `k`, returning the `(k, D)` loading matrix instead — each row is a unit-length direction in the original `D`-dimensional feature space. Returns a `(k, D)` `Mat`. |
| `pca_explained_variance` | `pca_explained_variance(X, k)` | Fits the same PCA as `pca` on `X` and `k`, returning a length-`k` vector giving the fraction of the total variance in `X` that each kept component carries, in decreasing order. Returns a length-`k` `Vec`. |
| `tsne` | `tsne(X, [n_components=2], [perplexity=], [seed=], [max_iter=300])` | t-SNE embedding of an `N`-row, `D`-column matrix `X` into `n_components` dimensions (an integer, default 2), controlled by `perplexity` (a number balancing local vs. global structure; unset uses the implementation's default), an optional integer `seed=`, and `max_iter` (an integer iteration budget, default 300). Returns the `(N, n_components)` embedded coordinate matrix — for looking at structure rather than measuring it. |

For labels and centres of one run use `kmeans_model` (fields `labels`,
`centers`, `inertia`). `dbscan` has no
`_model` sibling on purpose: a point's cluster depends on the whole
dataset's local density, so there is no honest `.predict(Xnew)` to write.
`eps` is in `X`'s own units and nothing is auto-scaled, which is the usual
reason a first DBSCAN run returns one cluster or all noise.

```qu
G = vstack(randn(40, 2, seed = 31) + 4,
           randn(40, 2, seed = 32) - 4,
           randn(40, 2, seed = 33))
labels = kmeans(G, 3, seed = 5)
centers = kmeans_centers(G, 3, seed = 5)
xs = G[:, 0]
ys = G[:, 1]
for k in 0 to 2
    inside = labels == k
    print("cluster {k}: {len(xs[inside])} points")
    scatter(xs[inside], ys[inside], label = "cluster {k}")
end for
scatter(centers[:, 0], centers[:, 1], marker = "x", color = "#0f172a", size = 12, label = "centroids")
legend()
title("kmeans, k = 3")
```

The three blobs really do have 40 points each; k-means recovers 40, 39 and
41, and the one it misplaces sits between two clusters. A mask indexes a
vector directly -- `xs[labels == k]` -- which is how you draw one cluster
at a time, since `color =` takes one colour for the whole series rather
than one per point.

`dbscan` needs an `eps` sized to the data rather than a cluster count;
`pca`/`pca_components`/`pca_explained_variance` describe the same fit
three different ways; `tsne` is for a quick look at a handful of points,
not a metric to report:

```qu
G = vstack(randn(40, 2, seed = 31) + 4,
           randn(40, 2, seed = 32) - 4,
           randn(40, 2, seed = 33))
d = dbscan(G, 1.5, 4)
print("dbscan labels: {distinct(d)}")

proj  = pca(G, 2)                    # the (n, 2) projected coordinates
comps = pca_components(G, 2)         # the (2, 2) loading matrix
ev    = pca_explained_variance(G, 2)
print("pca projected shape: {rows(proj)} x {cols(proj)}")
print("pca components:\n{round(comps, 3)}")
print("explained variance: {round(ev, 3)}")

small = vstack(randn(6, 2, seed = 41) + 3, randn(6, 2, seed = 42) - 3)
low = tsne(small, n_components = 2, perplexity = 3, seed = 1, max_iter = 100)
print("tsne output rows: {rows(low)}")
```

`G` already carries three well-separated blobs, so `eps = 1.5` finds them
without also finding noise; a smaller `eps` on the same data returns
mostly `-1`. `pca` on a two-column input is not reducing anything -- it is
here to show the three functions agree with each other -- the real use is
`k < d`.

## The fitted-model protocol

Every estimator fits with a constructor call and returns a handle: named
read-only fields, plus `predict`/`score` (and `update`/`estimate` for the
filters) reached through ordinary method sugar.

```qu
m = ols_model(X, y)
print(round(m.coef, 3))            # a field, not a method call
yhat = m.predict(Xnew)
print(round(m.score(Xnew, ynew), 4))
```

`predict`, `update`, `estimate`, `score`, `fit` and `pipeline` are each one
builtin that switches on the model's own `.kind`, not a separate builtin
per model type. That is why the same `predict` means "apply to new rows"
for a regression and "time update" for a Kalman filter.

### Constructors

| Function | Signature | Description |
|---|---|---|
| `ols_model` | `ols_model(X, y)` | Fits ordinary least squares with an automatic intercept on an `N`-row, `D`-column feature matrix `X` and a length-`N` target vector `y`. Returns a fitted model Record with fields `coef` (length-`D` slope vector), `intercept` (a number), `fitted` (length-`N` in-sample predictions), `residuals` (length-`N`), and `r2` (a number, the in-sample R²). |
| `ridge_model` | `ridge_model(X, y, alpha)` | The same fit as `ols_model` on an `N`-row, `D`-column `X` and a length-`N` `y`, but with L2 regularization strength `alpha` (a non-negative number) shrinking the coefficients toward zero; `ols_model` is this at `alpha = 0`. Returns a fitted model Record with the same fields as `ols_model`. |
| `kmeans_model` | `kmeans_model(X, k, [seed=0], [init="kmeans++"], [n_init=10], [max_iter=300])` | k-means as a model, with the options of `kmeans`: `.predict(Xnew)` gives the nearest centre of every new row. Fields: `centers` (`(k, D)`), `labels`, and `inertia`, the sum of squared distances to the centres (to compare different `k`; added in v0.4.52). *Changed in v0.4.52* |
| `kmedians_model` | `kmedians_model(X, k, [seed=0], [init="kmeans++"], [n_init=10], [max_iter=300])` | The outlier-resistant sibling of `kmeans_model`, with the same options and fields: L1 distance, and the median of every column as centre; `inertia` is the sum of the L1 distances. *Changed in v0.4.52* |
| `kmedoids_model` | `kmedoids_model(X, k, [seed=0], [init="kmeans++"], [n_init=10], [max_iter=300])` | Like `kmeans_model`, with the same options, but every centre is one of the rows of `X`, never an average: the row with the smallest sum of Euclidean distances to its cluster. Fields as `kmeans_model`, plus `medoid_indices` (the rows); `inertia` is the sum of the distances. *Changed in v0.4.52* |
| `gmm_model` <br> *Changed in v0.4.53* | `gmm_model(X, k, [seed=], [max_iter=100])` | Gaussian mixture model with `k` components fitted by EM on an `N`-row, `D`-column matrix `X`, started from a `kmeans` run (optional integer `seed=`, and `max_iter` capping the EM iterations, default 100). Returns a fitted model Record with fields `means` (`(k, D)`), `covariances` (one `(D, D)` matrix per component), `weights` (length-`k` mixing proportions), `log_likelihood` (a number, the total training log-likelihood) and `log_likelihood_history` (its value at the start and after every step of EM; until v0.4.52 that was `log_likelihood`). |
| `isolation_forest` | `isolation_forest(X, [n_trees=100], [max_samples=256], [contamination=], [seed=])` | Anomaly detection on an `N`-row, `D`-column matrix `X` by random partitioning (Liu, Ting & Zhou 2008): grows `n_trees` (integer, default 100) trees, each on its own subsample of `max_samples` rows (integer, default 256, capped at `N`) drawn without replacement, splitting on a uniformly random feature at a uniformly random cut point, and measures how few cuts it takes to isolate each row. It does not model "normal" and flag the misfits — a point in a sparse region is simply cut off sooner. `contamination` (optional number strictly between 0 and 1) is the expected fraction of anomalies and sets `.threshold` to the matching score quantile; without it the threshold is the paper's conventional `0.5`. An optional integer `seed=` fixes every draw. Returns a fitted model Record with fields `scores` (length-`N`, on `(0, 1)`, higher is more anomalous), `labels` (length-`N`, `1` anomalous / `0` normal), `threshold`, `n_trees`, `max_samples`, `n_features`, and the stored forest (`nodes`, `roots`). `.predict(Xnew)` gives the same score for `M` rows the forest was never fit on. Added in v0.3.0. |
| `gaussian_process` <br> *Changed in v0.4.53* | `gaussian_process(X, y, [kernel="rbf"], [length_scale=], [sigma_f=], [noise=], [optimize=true], [seed=0])` | Gaussian-process regression on an `N`-row, `D`-column matrix `X` and a length-`N` target `y`: a smooth curve that says how sure it is. `.predict(X)` gives the mean, `.predict(X, variance=true)` an `(M, 2)` matrix with the mean and its **variance**, small near the data and rising to `sigma_f^2` far from it. `kernel` is `"rbf"` or `"matern32"` (less smooth). `length_scale` (the distance over which the answer changes; one number, or one per column, `inf` for a column that says nothing), `sigma_f` (its height) and `noise` (the variance of the measurement noise) are the ones that make the data most likely, unless you give them; more than 300 rows are searched on a random 300 (`seed`), and fitted on all. `optimize=false` takes fixed values instead: median distance of the rows, 1 and 1e-8. Fields `length_scale`, `sigma_f`, `noise`, `log_marginal_likelihood`, `fitted`, `fitted_variance`, `x`, `y`, `l`, `alpha`, `y_mean`, `kernel`, `n_features`. Added in v0.3.0. |
| `nmf` | `nmf(X, [n_components=], [max_iter=200], [tol=1e-4], [seed=])` | Non-negative matrix factorization `X ≈ W H` of an `N`-row, `D`-column **non-negative** matrix `X`, by Lee & Seung's multiplicative updates on the Frobenius objective (a negative or non-finite entry is a named error, not silently clipped). Because nothing may be negative, components can only add to a reconstruction and never cancel, so the factors read as parts that make up the whole rather than the signed directions `pca_model` returns — which is what makes it usable on spectra, concentrations and counts. `n_components` (integer) defaults to `min(N, D)`; `max_iter` (integer, default 200) caps the iterations and `tol` (number, default 1e-4) stops early once the relative improvement falls below it; an optional integer `seed=` fixes the random initialization. Returns a fitted model Record with fields `w` (`(N, k)`), `h` (`(k, D)`), `n_components`, `n_iter`, `reconstruction_error` (the final `‖X − WH‖_F`), `errors` (its value at every iteration, non-increasing by construction) and `n_features`. `.predict(Xnew)` returns the `(M, k)` non-negative encoding of new rows against the fitted `H` — a transform, not a reconstruction; multiply by `.h` to approximate `Xnew` itself. Added in v0.3.0. |
| `pca_model` | `pca_model(X, k)` | PCA as a reusable handle: fits the top `k` principal components on an `N`-row, `D`-column matrix `X`, so `.predict(Xnew)` projects new rows onto the same fitted components instead of refitting. Returns a fitted model Record whose `.predict` gives an `(M, k)` matrix for an `M`-row `Xnew`. |
| `tree_model` | `tree_model(X, y, [max_depth=20], [min_samples_split=2], [kind=], [seed=0])` | One CART decision tree on an `N`-row, `D`-column matrix `X` and a length-`N` target `y`; `max_depth` limits its depth, `min_samples_split` is the smallest node that is split. `kind` is `"regression"` or `"classification"`; without it the labels 0, 1, 2, ... or 1, 2, 3, ... or -1 and 1 are taken as classes, and a note says so. Splits by variance reduction for regression, by Gini impurity for classification. `.predict` and `.score`; for classes also `.predict(X, proba=true)`, the share of each class in the leaf (since v0.4.53). |
| `random_forest_model` | `random_forest_model(X, y, [n_trees=100], [max_depth=20], [seed=], [kind=])` | `n_trees` CART trees on an `N`-row, `D`-column `X` and length-`N` `y`, each grown on its own bootstrap sample of the rows and on `ceil(sqrt(D))` random columns at each split. `seed` makes the forest repeatable; `kind` as in `tree_model`. `.predict` averages (regression) or takes the majority (classification); `.predict(X, proba=true)` gives the share of the trees that vote for each class (since v0.4.53). |
| `gradient_boosting_model` <br> *Changed in v0.4.54* | `gradient_boosting_model(X, y, [n_trees=100], [learning_rate=0.1], [max_leaves=31], [max_depth=], [min_samples_leaf=], [l1=0], [l2=0], [min_gain=0], [max_step=], [max_bins=255], [subsample=1], [colsample=1], [loss="squared"], [quantile=], [categories=], [early_stopping=false], [validation=0.1], [kind=], [seed=0], [method="hist"])` | Small trees one after the other, each fitted to what the ones before leave over: often the best model for a table. It works for numbers, for two classes and for many. `X` is an `N`-row, `D`-column matrix or a table, `y` has `N` values; `kind` as in `tree_model`. **Missing values** (`nan`) may stay in `X`: each split learns to which side they go. **Text columns** of a table are taken as categories; `categories` names number columns that are categories, too (`[0, 3]`, `["town"]`, or true and false for each column). A category with fewer rows than half of the smallest leaf is not asked about by itself; it goes with the missing ones. So does a category that `predict` meets for the first time, and a missing value in a column that had none: a note says so. `early_stopping=true` watches a share `validation` of the rows and stops after 10 rounds without a gain (a number sets the rounds), up to `n_trees`, then 1000. `loss` for numbers is `"squared"` (the mean), `"absolute"` (the median), `"quantile"` with `quantile=0.9` (a curve with that share of the values below it) or `"poisson"` (counts and rates). `max_leaves` and `max_depth` limit each tree, `min_samples_leaf` is the smallest leaf (default: an eighth of the rows, for classes a fifth, from 1 to 20), `l1`, `l2` and `min_gain` hold back weak splits, `max_step` is the largest value of a leaf (for classes in units of the logarithm of the odds; by default 2, so that a rare class does not make the model too sure, and more when `n_trees` times `learning_rate` is small; no limit for numbers), `subsample` and `colsample` give each tree a random share of rows and columns. Numbers are sorted into at most `max_bins` groups, as in LightGBM and XGBoost, so many rows are quick; categories are all kept apart. `.predict`, `.score`, for classes `.predict(X, proba=true)`. Fields: `importance` (the share of each column in the gain), `n_trees`, `train_loss_history`, `validation_loss_history`, `feature_names`, `missing_in` (the columns that had missing values), `categories` and `category_names`. `cross_val`, `grid_search`, `learning_curve`, `permutation_importance`, `shap_values`, `partial_dependence` and `lime_explain` take a table with text for this model, too. `method="exact"` is the way until v0.4.53: every value is a possible split, `max_depth` is 3, and the options are `learning_rate`, `max_depth` and `kind`; for classes the leaves are computed as in Friedman (2001) now, so those numbers differ from v0.4.52. |
| `svm_model` <br> *Changed in v0.4.53* | `svm_model(X, y, [kernel="linear"], [C=1], [gamma=], [degree=3], [coef0=1], [scale=true])` | Support-vector machine for classification on an `N`-row, `D`-column `X` and the `N` class labels `y`. `kernel` is `"linear"` (a straight boundary), `"rbf"` (any shape) or `"poly"`; `C` weighs errors against a wide margin; `gamma` is the reach of `"rbf"`/`"poly"` (default: 1 over columns times variance); `degree` (a whole number) and `coef0` belong to `"poly"`. The columns are brought to mean 0 and deviation 1 inside the model, so units do not matter; `scale=false` takes them as they are. More than two classes: one machine per pair, and each has a vote. `.predict(X)` gives labels, `.predict(X, decision=true)` the distance to the boundary for two classes (positive: the larger label), `.score(X, y)` the accuracy. |
| `knn_model` | `knn_model(X, y, k, [metric=], [kind=])` | k-nearest-neighbours on an `N`-row, `D`-column `X` and a length-`N` target `y`, with integer neighbour count `k`, an optional `metric` string (distance function name), and `kind` (`"regression"` or `"classification"`; without it guessed as in `tree_model`). Fitting only stores `X`/`y`; all the work happens inside `.predict`, which returns a length-`M` vector for an `M`-row query matrix. Returns a fitted `Model` of kind `"knn"` — the handle `.predict`/`.score` are called on. |
| `lda_model` | `lda_model(X, y)` | Linear discriminant analysis on an `N`-row, `D`-column `X` and a length-`N` vector of numeric class labels `y` (at least 2 classes). Shared (pooled) covariance, class priors from the class frequencies. `.predict(Xnew)` returns the predicted labels -- the same values `y` used, not 0-based indices; `.transform(Xnew)` projects onto the `min(classes - 1, D)` discriminant axes. Fields include `means`, `priors`, `scalings`, `explained_variance_ratio`. Added in v0.4.3. |
| `qda_model` | `qda_model(X, y, [reg=0])` | Quadratic discriminant analysis: like `lda_model` but each class has its own covariance, so the boundaries are quadratic. A class whose covariance is singular (a constant feature, or fewer rows than features) is an error naming `reg=`, which shrinks each covariance's eigenvalues towards 1 (`(1 - reg) * lambda + reg`, `reg` in `[0, 1]`). `.predict(Xnew)` returns labels. Added in v0.4.3. |
| `pls_model` | `pls_model(X, Y, k)` | Partial least squares regression (PLS2, NIPALS) with `k` components on centered `X` (`N` x `D`) and `Y` (a length-`N` vector or an `N` x `Q` matrix). Scale columns first (`scaler_model`) if they are in different units. `.predict(Xnew)` returns fitted `Y` (a vector when `Y` was one); `.transform(Xnew)` returns the `k` X-scores. With `k = D` it reproduces ordinary least squares. Fields: `coef`, `x_weights`, `x_loadings`, `y_loadings`, `x_rotations`. Added in v0.4.3. |
| `ica_model` | `ica_model(X, k, [max_iter=1000], [tol=1e-6], [seed=0])` | Independent component analysis (FastICA, logcosh contrast, symmetric decorrelation) recovering `k` sources from the `D` mixed columns of `X`. Sources are defined only up to order, sign and scale -- that is the model -- and come back with unit variance. `seed=` fixes the starting rotation, so results repeat run to run. `.transform(Xnew)` returns the `(M, k)` sources; fields `unmixing` (`k` x `D`), `mixing` (`D` x `k`), `mean`, `n_iter`. Not converging is an error, not a silently rough answer. Added in v0.4.3. |
| `ica` | `ica(X, k, [max_iter=], [tol=], [seed=])` | The `(N, k)` recovered sources directly, as `pca(X, k)` sits beside `pca_model`. Added in v0.4.3. |
| `naive_bayes_model` <br> *Changed in v0.4.53* | `naive_bayes_model(X, y, [smoothing=1e-3])` | Gaussian naive Bayes classifier on an `N`-row, `D`-column `X` and the `N` class labels `y`. Fields `classes`, `means`, `variances` (with the smoothing), `priors`. `smoothing` adds this share of a column's own variance to that of every class, so that a column which is almost constant in one class does not decide alone. `.predict(X)` gives labels, `.predict(X, proba=true)` probabilities; it defines `predict` but not `score`. |
| `logistic_model` <br> *Changed in v0.4.53* | `logistic_model(X, y, [l2=1], [scale=true], [max_iter=100])` | Logistic regression on an `N`-row, `D`-column `X` and the `N` class labels `y`, two or more. `l2` is the penalty on large coefficients; `l2=0` gives the maximum-likelihood fit. The columns are scaled inside the model; `coef` and `intercept` are in the units of the data (for more than two classes one row per entry of `classes`). `.predict(X)` gives labels, `.predict(X, proba=true)` probabilities, `.score(X, y)` the accuracy. |
| `svr_model` <br> *Changed in v0.4.53* | `svr_model(X, y, [kernel="linear"], [C=1], [epsilon=], [gamma=], [degree=3], [coef0=1], [scale=true])` | Support-vector regression on an `N`-row, `D`-column `X` and a length-`N` target `y`. Errors up to `epsilon` (in the units of `y`, default a tenth of its deviation) cost nothing. `kernel`, `C`, `gamma`, `degree`, `coef0` and `scale` as in `svm_model`; use `kernel="rbf"` for a curve. Fields `r2`, `epsilon`, `converged`, and for the linear kernel `coef` and `intercept` in the units of the data. `.predict`, and `.score` giving R². |

Four things about this table are easy to get wrong:

- **`kind=` is a guess when you leave it out.** The labels 0, 1, 2, ... or
  1, 2, 3, ... (at most ten) or -1 and 1 are taken as classes, and a note
  says so. Counts look the same, so say `kind = "regression"` when that is
  what you mean. Other targets with a few whole numbers, such as 3 and 7, are
  taken as quantities, also with a note; `kind = "classification"` makes
  labels of them. `cross_val`, `grid_search` and `learning_curve` decide by
  the metric: `accuracy` is about labels, `rmse` about a quantity. That holds
  for the target they hand out, not for labels that your function makes itself.
- **More trees are not always better in `gradient_boosting_model`.** Each one
  follows the data a little closer, in the end also the noise.
  `early_stopping = true` finds the number itself.
- **Scaling is done inside** `svm_model`, `svr_model`, `logistic_model`,
  `quick_mlp` and `gaussian_process`. `knn_model` measures plain distances:
  scale the columns first when their units differ.
- **One `seed=` reproduces a whole forest.** It seeds a master stream that
  each tree draws its own seed from, so the forest is deterministic and no
  two trees share a stream.

```qu
Xc = randn(200, 2, seed = 41)
yc = zeros(200)
for i in 0 to 199
    if Xc[i, 0] + Xc[i, 1] > 0
        yc[i] = 1
    end if
end for
s = train_test_split(Xc, yc, test_size = 0.3, seed = 9)

function accuracy(model)
    yhat = model.predict(s.X_test)
    hit = yhat == s.y_test
    return len(yhat[hit]) / len(yhat)
end function

names = ("knn", "tree", "forest", "bayes")
scores = (
    accuracy(knn_model(s.X_train, s.y_train, 5, kind = "classification")),
    accuracy(tree_model(s.X_train, s.y_train, kind = "classification")),
    accuracy(random_forest_model(s.X_train, s.y_train, 40, seed = 3, kind = "classification")),
    accuracy(naive_bayes_model(s.X_train, s.y_train))
)
for i in 0 to 3
    print("{names[i]}: {round(scores[i], 3)}")
end for
bar(0 to 3, scores, color = "#4169e1", values = true)
xticks(0 to 3)
xticklabels(names)
ylim(0, 1)
ylabel("test accuracy")
title("held-out accuracy, same split")
```

Accuracy is computed here rather than taken from `.score` because
`naive_bayes` defines `predict` and not `score`, and a comparison where one
model is measured differently from the others is not a comparison. The
boundary is a straight line, which is why the two that can draw one do
best and the forest's extra capacity buys nothing.

A label says which class; `proba = true` says how sure the model is, and
that is what a ROC curve needs:

```qu
m = logistic_model(s.X_train, s.y_train)
p = m.predict(s.X_test, proba = true)
r = roc_curve(s.y_test, p)
print("AUC {round(r.auc, 3)}, first row {round(p[0], 3)}")

mix = gmm_model([randn(50, 2, seed = 7); randn(50, 2, seed = 8) + 3], 2, seed = 1)
print(round(mix.predict([1.5, 1.5], proba = true), 2))
```

The remaining constructors round out the table: two more clustering
handles, a mixture model, boosting and two more classifiers.

```qu
km = kmedians_model(G, 3, seed = 5)
kd = kmedoids_model(G, 3, seed = 5)
gm = gmm_model(G, 3, seed = 5)
print("kmedians label for row 0: {km.predict(G)[0]}")
print("kmedoids label for row 0: {kd.predict(G)[0]}")
print("gmm log-likelihood: {round(gm.log_likelihood, 1)}")

gb = gradient_boosting_model(X, y, 20)
print("gradient boosting r2: {round(gb.score(X, y), 3)}")

sv = svm_model(Xc, yc, kernel = "linear", C = 1.0)
lg = logistic_model(Xc, yc)
print("svm accuracy:      {round(sv.score(Xc, yc), 3)}")
print("logistic accuracy: {round(lg.score(Xc, yc), 3)}")

svr = svr_model(X, y)
print("svr r2: {round(svr.score(X, y), 3)}")
```

`kmedoids_model` picks its centres from among the rows it was given, so
`kd.predict` can only ever return a label matching an actual data point's
neighbourhood -- never an averaged one the way `kmeans_model` would.

#### Overloads: `tree_model`

#### Case: regression

`kind = "regression"` splits each node by variance reduction and predicts
the mean of a leaf's training targets -- a continuous number.

```qu
Xtr = randn(80, 2, seed = 53)
ytr = Xtr[:, 0] * 3 + Xtr[:, 1] * -2 + 0.1 * randn(80, seed = 55)
Xte = randn(20, 2, seed = 54)
yte = Xte[:, 0] * 3 + Xte[:, 1] * -2
trm = tree_model(Xtr, ytr, max_depth = 4, kind = "regression")
print("tree_model regression R2 on new data: {round(trm.score(Xte, yte), 3)}")
```

#### Case: classification

`kind = "classification"` splits each node by Gini impurity instead and
predicts the majority class among a leaf's training labels.

```qu
Xtrc = randn(80, 2, seed = 56)
ytrc = zeros(80)
for i in 0 to 79
    if Xtrc[i, 0] + Xtrc[i, 1] > 0
        ytrc[i] = 1
    end if
end for
Xtec = randn(20, 2, seed = 57)
ytec = zeros(20)
for i in 0 to 19
    if Xtec[i, 0] + Xtec[i, 1] > 0
        ytec[i] = 1
    end if
end for
tcm = tree_model(Xtrc, ytrc, max_depth = 4, kind = "classification")
print("tree_model classification accuracy on new data: {round(tcm.score(Xtec, ytec), 3)}")
```

`random_forest_model` takes the same `kind=` and branches the same way,
tree by tree.

#### Overloads: `svm_model`

#### Case: linear

`kernel = "linear"` fits a straight decision boundary -- fast, but blind
to a relationship that isn't linearly separable.

```qu
Xx = [0.0, 0.0; 0.0, 1.0; 1.0, 0.0; 1.0, 1.0; 0.1, 0.1; 0.1, 0.9; 0.9, 0.1; 0.9, 0.9]
Yx = [0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0]
svl = svm_model(Xx, Yx, kernel = "linear", C = 1.0)
print("linear kernel accuracy on XOR: {round(svl.score(Xx, Yx), 3)}")
```

#### Case: rbf

`kernel = "rbf"` maps into an implicit, much higher-dimensional space
through a Gaussian kernel scaled by `gamma`, so it can separate a boundary
no straight line can.

```qu
Xx = [0.0, 0.0; 0.0, 1.0; 1.0, 0.0; 1.0, 1.0; 0.1, 0.1; 0.1, 0.9; 0.9, 0.1; 0.9, 0.9]
Yx = [0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0]
svr = svm_model(Xx, Yx, kernel = "rbf", gamma = 2.0, C = 1.0)
print("rbf kernel accuracy on XOR:    {round(svr.score(Xx, Yx), 3)}")
```

#### Case: poly

`kernel = "poly"` raises the dot product to `degree` (shifted by
`coef0`) -- a middle ground between `"linear"` and `"rbf"`.

```qu
Xx = [0.0, 0.0; 0.0, 1.0; 1.0, 0.0; 1.0, 1.0; 0.1, 0.1; 0.1, 0.9; 0.9, 0.1; 0.9, 0.9]
Yx = [0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0]
svp = svm_model(Xx, Yx, kernel = "poly", degree = 3, coef0 = 1.0, C = 1.0)
print("poly kernel accuracy on XOR:   {round(svp.score(Xx, Yx), 3)}")
```

#### Overloads: `knn_model`

#### Case: regression

`kind = "regression"` predicts the mean of the `k` nearest neighbours'
target values -- a number that can fall between any two training targets.

```qu
Xk = [0.0; 1.0; 2.0; 3.0]
yk = [10.0, 12.0, 30.0, 32.0]
knr = knn_model(Xk, yk, 2, kind = "regression")
q = [1.5] as matrix(1, 1)
print("knn_model regression predict(1.5): {knr.predict(q)}")   # mean of the 2 nearest y's
```

#### Case: classification

`kind = "classification"` predicts the majority label among the `k`
nearest neighbours instead -- always one of the training labels, never an
average.

```qu
Xkc = [0.0; 1.0; 2.0; 3.0]
ykc = [0, 0, 1, 1]
knc = knn_model(Xkc, ykc, 3, kind = "classification")
q = [1.5] as matrix(1, 1)
print("knn_model classification predict(1.5): {knc.predict(q)}")   # majority vote among 3 nearest labels
```

### The shared verbs

| Verb | Signature | Description |
|---|---|---|
| `predict` | `model.predict(Xnew, [proba=], [decision=], [variance=])` | Applies a fitted `model` to `M` new rows (same `D` columns as in the fit; one point may be a plain vector). A model that learned from a table takes the columns of another table by their names, in any order and with more columns beside them (since v0.4.53); `model.feature_names` has the names. Returns `M` predictions for a supervised or clustering model. `proba=true` (since v0.4.53) asks a classifier how sure it is: for two classes the probability of the larger label, for more an `(M, K)` matrix in the order of `model.classes`; for `gmm_model` the share of each group. `decision=true` (since v0.4.53) gives the distance to the boundary of a two-class `svm_model`. `variance=true` gives mean and variance of a `gaussian_process`. A row with a missing value (`nan`) gets `nan` instead of a label (since v0.4.53); `gradient_boosting_model` answers such a row, because it learns where missing values go. For a Kalman or particle filter, called as `state.predict(...)`, this is the time-update step and returns a new filter state. |
| `score` | `model.score(X, [y])` | Scores a fitted model Record `model` against an `N`-row feature matrix `X` and, for a supervised kind, the matching length-`N` target vector `y`. Returns a single number: R² for a regression, accuracy for a classifier, negative inertia (within-cluster sum of squared distances) for k-means, an explained-variance sum for PCA, or total log-likelihood for a GMM; `y` is required for a supervised kind and refused for a clustering one. |
| `estimate` | `state.estimate()` | Estimation-family only: reads a point estimate off a filter state Record `state` with no arguments. Returns the particle filter's weighted-mean particle vector, or a Kalman/EKF/UKF filter's `state.x` vector directly. |
| `update` | `state.update(...)` | Estimation-family only: the measurement-update half of a filter, called on a state Record `state` with filter-specific arguments (an observation matrix/function, a measurement vector, and a noise covariance, see the Estimation section below). Returns a new filter state Record; nothing is mutated in place. |
| `pipeline` | `pipeline(stage1, ..., finalStage)` | Composes one or more stage names (strings naming functions already defined in the program) into a single unfitted pipeline spec — every stage but the last must be a function `(X) -> X`; the last must be `(X, y) -> Model`. Returns an unfitted pipeline Record ready for `.fit`. |
| `fit` | `pipe.fit(X, y)` | Runs a pipeline Record `pipe` (from `pipeline(...)`) on an `N`-row feature matrix `X` and a length-`N` target vector `y`: applies every transform stage in order, then calls the final estimator stage. Returns a fitted pipeline Record whose `.predict`/`.score` replay the same transform stages before delegating to the fitted model inside. |

`score` needs `y` for a supervised kind and refuses it for a clustering
one; the GMM returns a total log-likelihood, not scikit-learn's
mean-per-sample. Stages are named by string, the same convention `pmap`
and `spawn` use.

#### Overloads: `predict`

#### Case: supervised or clustering model

`model.predict(Xnew)` returns a length-`M` vector -- one prediction per
row of `Xnew`.

```qu
Xp = randn(30, 2, seed = 71)
yp = Xp * [1.0, -1.0] + 0.05 * randn(30, seed = 72)
mp = ols_model(Xp, yp)
print("model .predict returns a prediction vector: {round(mp.predict(Xp[0:1, :]), 3)}")
```

#### Case: estimation filter state

`state.predict(...)` on a Kalman/EKF/UKF/particle state instead returns a
whole new state Record -- the time-update step, not a prediction vector.
The Estimation section below covers the filter-specific argument shapes.

```qu
s0 = kalman_init([0.0, 0.0], [1.0, 0, 0, 1.0] as matrix(2, 2))
F = [1, 0, 1, 1] as matrix(2, 2)
Q = [0.01, 0, 0, 0.01] as matrix(2, 2)
s1 = s0.predict(F, Q)
print("filter .predict returns a new state Record; its x field: {round(s1.x, 3)}")
```

#### Overloads: `score`

#### Case: regression

On a regression model (`ols_model`, `ridge_model`, `svr_model`, ...),
`.score(X, y)` returns R².

```qu
Xr = randn(60, 2, seed = 61)
beta = [1.5, -0.7]
yr = Xr * beta + 0.05 * randn(60, seed = 62)
om = ols_model(Xr, yr)
print("regression score is R2: {round(om.score(Xr, yr), 4)}")
```

#### Case: classification

On a classifier (`logistic_model`, `tree_model(kind="classification")`,
...), `.score(X, y)` returns accuracy instead.

```qu
Xc2 = randn(60, 2, seed = 63)
yc2 = zeros(60)
for i in 0 to 59
    if Xc2[i, 0] + Xc2[i, 1] > 0
        yc2[i] = 1
    end if
end for
lgm = logistic_model(Xc2, yc2)
print("classification score is accuracy: {round(lgm.score(Xc2, yc2), 4)}")
```

#### Case: k-means

On a `kmeans_model`, `.score(X)` takes no `y` and returns negative inertia
(the negated within-cluster sum of squared distances -- negative so that
"higher is better" still holds).

```qu
Gs = vstack(randn(20, 2, seed = 64) + 4, randn(20, 2, seed = 65) - 4)
km = kmeans_model(Gs, 2, seed = 5)
print("kmeans score is negative inertia: {round(km.score(Gs), 4)}")
```

#### Case: PCA

On a `pca_model`, `.score(X)` returns the summed explained-variance
fraction of the fitted components.

```qu
Gs = vstack(randn(20, 2, seed = 64) + 4, randn(20, 2, seed = 65) - 4)
pm = pca_model(Gs, 1)
print("pca score is summed explained variance: {round(pm.score(Gs), 4)}")
```

#### Case: GMM

On a `gmm_model`, `.score(X)` returns the total log-likelihood of `X`
under the fitted mixture.

```qu
Gs = vstack(randn(20, 2, seed = 64) + 4, randn(20, 2, seed = 65) - 4)
gm = gmm_model(Gs, 2, seed = 5)
print("gmm score is total log-likelihood: {round(gm.score(Gs), 2)}")
```

## Recurrent cells: LSTM

Part of the tracked-tensor family with `dense`, `relu`, `conv2d` and
`gru_cell`: a weight passed through `param(...)` gets a real gradient from
`grad(loss, wrt=...)`, backpropagated through time by the ordinary tape. No
separate recurrent machinery.

| Function | Signature | Description |
|---|---|---|
| `lstm_init` | `lstm_init(input_size, hidden_size, [seed=])` | Builds fresh LSTM weights for an input of size `input_size` (integer, number of features per timestep) and a hidden state of size `hidden_size` (integer): Xavier-scaled weight matrices and zero biases for all four gates (forget, input, output, candidate), plus an optional integer `seed=`. Returns a plain, untracked Record with fields `wf`, `uf`, `bf`, `wi`, `ui`, `bi`, `wo`, `uo`, `bo`, `wg`, `ug`, `bg` — wrap the ones you want trained in `param(...)` before use. |
| `lstm_cell` | `lstm_cell(x_t, h_prev, c_prev, weights)` | One LSTM timestep: `x_t` (length-`input_size` input vector), `h_prev`/`c_prev` (length-`hidden_size` previous hidden/cell state vectors), and `weights` (a Record with the twelve gate fields `lstm_init` produces, `param`-wrapped where you want gradients). Returns a Record `{h, c}` — two length-`hidden_size` states thread through an LSTM, unlike GRU's single `h`. |
| `lstm_forward` | `lstm_forward(x_sequence, h0, c0, weights)` | Unrolls `lstm_cell` over a whole sequence: `x_sequence` an `(input_size, seq_len)` matrix (one column per timestep), `h0`/`c0` length-`hidden_size` initial states, `weights` the same gate-weights Record as `lstm_cell`. Returns a length-`seq_len` list of length-`hidden_size` hidden-state vectors, one per timestep; the cell state threads through internally and is not returned. |

`lstm_forward` is what you reach for when you have a whole sequence up
front and just want the hidden states out the other end; it is also how
gradients flow back through time here — because every step reuses the
*same* tracked weight Tensors, `grad` sees the whole unrolled computation
as one graph and backpropagates through every timestep in one call. The
example below runs a 3-step sequence through a freshly initialized LSTM,
computes a toy loss on the last hidden state, and takes the gradient with
respect to one of the twelve weight matrices:

```qu
raw = lstm_init(2, 3, seed = 1)
w = {wf=param(raw.wf), uf=param(raw.uf), bf=param(raw.bf),
     wi=param(raw.wi), ui=param(raw.ui), bi=param(raw.bi),
     wo=param(raw.wo), uo=param(raw.uo), bo=param(raw.bo),
     wg=param(raw.wg), ug=param(raw.ug), bg=param(raw.bg)}
Xseq = [0.5, -0.3, 0.8; 0.2, 0.4, -0.1]   # (input_size, seq_len)
hs = lstm_forward(Xseq, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0], w)
h_last = hs[length(hs) - 1]
loss = sum(h_last .^ 2)
g = grad(loss, wrt = w.wf)                # through time, on the same tape
print("loss: {round(loss, 4)}")
print("dL/dwf: {round(g, 4)}")
```

`lstm_cell` is the single timestep `lstm_forward` unrolls — useful on its
own when you are stepping a sequence by hand, e.g. inside a control loop
that needs to look at `h`/`c` between steps:

```qu
w1 = {wf=0.5, uf=0.5, bf=0.0, wi=0.3, ui=0.2, bi=0.0,
      wo=0.4, uo=0.1, bo=0.0, wg=0.6, ug=0.3, bg=0.0}
hc = lstm_cell(1.0, 0.0, 0.0, w1)
print("h = {round(hc.h, 4)}, c = {round(hc.c, 4)}")
```

## Recurrent cells: GRU

The gated recurrent unit: fewer gates than an LSTM (one hidden state, not
two), so `gru_cell` returns `h` directly rather than a `{h, c}` record.

| Function | Signature | Description |
|---|---|---|
| `gru_init` | `gru_init(input_size, hidden_size, [seed=])` | Builds fresh GRU weights for an input of size `input_size` (integer) and a hidden state of size `hidden_size` (integer): Xavier-scaled weight matrices and zero biases for the update, reset and candidate gates, plus an optional integer `seed=`. Returns a plain, untracked Record with fields `wz`, `uz`, `bz`, `wr`, `ur`, `br`, `wh`, `uh`, `bh` — wrap the ones you want trained in `param(...)`. |
| `gru_cell` | `gru_cell(x_t, h_prev, weights)` | One GRU timestep: `x_t` (length-`input_size` input vector), `h_prev` (length-`hidden_size` previous hidden state), `weights` (a Record with the nine gate fields `gru_init` produces). Returns the length-`hidden_size` new hidden state vector `h` directly, not a record — a GRU has no separate cell state to carry alongside it. |
| `gru_forward` | `gru_forward(x_sequence, h0, weights)` | Unrolls `gru_cell` over a whole sequence: `x_sequence` an `(input_size, seq_len)` matrix, `h0` a length-`hidden_size` initial hidden state, `weights` the same Record `gru_cell` takes. Returns a length-`seq_len` list of length-`hidden_size` hidden-state vectors, one per timestep. |

The example below mirrors the LSTM one: unroll a GRU over a short
sequence with `gru_forward`, take a gradient of a toy loss on the last
hidden state back through every timestep, then reset the tape and show
`gru_cell` stepping a single timestep by hand:

```qu
raw = gru_init(2, 3, seed = 1)
w = {wz=param(raw.wz), uz=param(raw.uz), bz=param(raw.bz),
     wr=param(raw.wr), ur=param(raw.ur), br=param(raw.br),
     wh=param(raw.wh), uh=param(raw.uh), bh=param(raw.bh)}
Xseq = [0.5, -0.3, 0.8; 0.2, 0.4, -0.1]   # (input_size, seq_len)
hs = gru_forward(Xseq, [0.0, 0.0, 0.0], w)
h_last = hs[length(hs) - 1]
print("gru_forward last hidden state: {round(h_last, 4)}")

loss = sum(h_last .^ 2)
g = grad(loss, wrt = w.wz)
print("dL/dwz: {round(g, 4)}")
tape_reset()

h1 = gru_cell([1.0], [1.0], {wz=0.5, uz=0.5, bz=0.0, wr=0.3, ur=0.3, br=0.0, wh=0.2, uh=0.2, bh=0.0})
print("gru_cell one step: {round(h1, 4)}")
```

## Local LLM inference (experimental)

Only in builds with `--features llm`. Runs on-device, CPU only, no API key.
This build of the engine was compiled without that feature, so the two
functions below are documented but not exercised by a runnable example
here — calling either one on a plain build fails with a message naming the
missing feature flag, the same pattern `save_model`/`load_model` use for
`--features h5-models` further down this chapter.

| Function | Signature | Description |
|---|---|---|
| `llm_load` | `llm_load(name)` | Loads a chat model, identified by `name`: a string, either a bundled name like `"tinyllama"` or a local filesystem path to a `.gguf` weights file with a `tokenizer.json` beside it. Returns a model handle Record with a `.generate` method; loading is eager, so the call blocks until the whole model is read into memory. |
| `generate` | `model.generate(prompt, [max_tokens=64])` | Runs greedy (argmax, no sampling knobs, no temperature) text completion on a model handle `model` from `llm_load`, given a string `prompt` and an integer cap `max_tokens` (default 64) on how many tokens to generate. Returns the completion as a plain string. There is no streaming and no hidden conversation state — each call is independent, so a multi-turn chat has to concatenate prior turns into `prompt` itself. |

## Feedforward layers and activations

The plain building blocks every network above is made from. All of them
are tracked-tensor aware: pass a `param(...)`-wrapped weight and `grad`
sees through them.

| Function | Signature | Description |
|---|---|---|
| `param`, `track` | `param(v)` / `track(v)` | Wraps a plain number, vector, or matrix `v` as a fresh, differentiable Tensor — a new leaf node on the autodiff tape with no inputs of its own, so `grad` treats it as something to differentiate *with respect to* rather than something computed. `param` and `track` do exactly the same thing; the two names exist so a program can say which values are trainable weights (`param`) versus intermediate values you also want a gradient through (`track`) — a note to the reader, not a mechanical difference. Returns a Tensor of the same shape as `v` (a bare vector is promoted to a column matrix, matching `to_matrix`'s convention). |
| `dense` | `dense(x, w, b)` | One fully-connected layer on an `N`-row, `D`-column input matrix `x`, a `(D, H)` weight matrix `w`, and a length-`H` bias vector `b`: computes `x * w + b`, broadcasting `b` over every row. Returns an `(N, H)` matrix. |
| `relu`, `sigmoid` | `relu(x)` | Elementwise activation applied to a number, vector, or matrix `x` of any shape — `relu` clips negative values to zero, `sigmoid` squashes to `(0, 1)`. Returns a value of the same shape as `x`, differentiable through the tape. |
| `softmax_rows` | `softmax_rows(M)` | Softmax along each row of an `N`-row, `D`-column matrix `M` of scores, shifted by the row maximum first so a large score cannot overflow the exponential. Returns an `(N, D)` matrix where each row sums to 1. |
| `dropout` | `dropout(x, rate)` | Zeroes a random share of the entries of `x` (a vector or matrix of any shape) at probability `rate` (a number in `[0, 1)`), and scales the surviving entries up by `1 / (1 - rate)`, so the expected value of the output equals `x`. Returns a value the same shape as `x`, freshly randomized on every call. |
| `tape_reset` | `tape_reset()` | Discards every entry recorded so far on the autodiff tape, freeing the memory a chain of `param`/`grad` calls has built up. Takes no arguments; call it between independent computations, since a program that never calls it keeps every tracked operation alive for as long as it runs. Returns `Nothing`. |

The next example threads a small computation through every piece here at
once: a `dense` layer feeds `relu` then `sigmoid`, `grad` differentiates a
toy loss with respect to the weight matrix, `tape_reset` clears that
computation before an unrelated `softmax_rows` call, and a final block
shows `dropout` zeroing roughly half of eight ones and rescaling the rest.

```qu
w = param([0.5, -0.3; 0.2, 0.8])
b = param([0.1, -0.1])
x = [1.0, 2.0; -0.5, 1.5]      # two examples, two features each
z = dense(x, w, b)
a = relu(z)
p = sigmoid(a)
loss = sum(p .^ 2)
g = grad(loss, wrt = w)
print("relu:    {round(a, 4)}")
print("sigmoid: {round(p, 4)}")
print("dL/dw:   {round(g, 4)}")
tape_reset()                    # clear the tape before the next computation

scores = [2.0, 1.0, 0.1; 0.5, 0.5, 0.5]
probs = softmax_rows(scores)
print("softmax row 0: {round(probs[0, :], 4)}")

seed(3)
kept = dropout(ones(1, 8), 0.5)
print("dropout output: {kept}")
print("survivors:      {sum(kept > 0)} of 8, each scaled by 1/(1-rate)")
```

## Convolution and pooling

`conv1d` slides one learnable kernel over a signal; `conv2d` does the same
over an image. `maxpool2d`/`avgpool2d` downsample by window.

| Function | Signature | Description |
|---|---|---|
| `conv1d` | `conv1d(x, kernel)` | Slides a length-`K` learnable `kernel` vector over a length-`N` signal `x`, one position at a time and without padding. Returns `N - K + 1` numbers, `y[i] = x[i]*kernel[0] + x[i+1]*kernel[1] + ...`: the kernel is not reversed. A matrix `x` holds one signal per row; each row gets the same kernel. |
| `conv2d` | `conv2d(x, kernel, [stride], [padding])` | Slides a `(Kh, Kw)` learnable `kernel` matrix over an `(H, W)` image matrix `x`, moving `stride` positions at a time (integer, default 1) with `padding` — `"valid"` (no padding) or `"same"` (output keeps `x`'s `(H, W)` shape); default `"valid"`. Returns an `(H', W')` convolved output matrix. |
| `maxpool2d` | `maxpool2d(x, size, [stride=])` | Downsamples an `(H, W)` matrix `x` by taking the largest value in each `size` x `size` window (integer `size`), moving `stride` positions at a time (integer, defaults to `size` — non-overlapping windows). Returns a smaller `(H', W')` matrix. |
| `avgpool2d` | `avgpool2d(x, size, [stride=])` | Downsamples an `(H, W)` matrix `x` the same way as `maxpool2d` — `size` x `size` windows, `stride` defaulting to `size` — but takes the mean of each window instead of the max. Returns a smaller `(H', W')` matrix. |

The four functions below cover both dimensionalities you meet in
practice: `conv1d` for a signal, `conv2d` for an image, and the two
pooling functions for shrinking a feature map afterward. The example
convolves a short signal with an edge-detecting kernel, convolves a small
image with a diagonal-edge kernel, and then shows `maxpool2d`/`avgpool2d`
shrinking the same image by taking the largest and the average value in
each 2x2 block.

```qu
x1d = [1.0, 2.0, 3.0, 4.0, 5.0]
edge_kernel = [1.0, 0.0, -1.0]
y1d = conv1d(x1d, edge_kernel)
print("conv1d edge response: {y1d}")

img = [1, 5, 2, 8; 4, 3, 9, 1; 7, 2, 6, 0; 1, 1, 1, 1]
k2d = [1, 0; 0, -1]
y2d = conv2d(img, k2d, 1, "valid")
print("conv2d output:\n{y2d}")

print("maxpool2d: {maxpool2d(img, 2)}")
print("avgpool2d: {avgpool2d(img, 2)}")
```

## Layer normalization and attention

The transformer building blocks: `layer_norm` normalizes each row of its
input independently (unlike batch norm, it needs no other rows in the
batch to work); `scaled_dot_product_attention` is the core attention
computation; `multi_head_attention` runs several of those in parallel over
learned projections; `transformer_block` wraps attention and a
feed-forward layer, each behind a residual connection and a layer norm.

| Function | Signature | Description |
|---|---|---|
| `layer_norm` | `layer_norm(x, gamma, beta, [eps=])` | Normalizes each row of an `N`-row, `D`-column matrix `x` independently to zero mean and unit variance, then applies a learned length-`D` per-feature scale `gamma` and shift `beta`, with `eps` (a small positive number, default a tiny constant) added inside the variance's square root for numerical stability. Returns an `(N, D)` matrix, the same shape as `x`. |
| `scaled_dot_product_attention` | `scaled_dot_product_attention(q, k, v, [mask=])` | Core attention computation: an `(Nq, D)` query matrix `q`, an `(Nk, D)` key matrix `k`, and an `(Nk, Dv)` value matrix `v` (`k` and `v` share the same row count `Nk`). Scores are `q * kᵀ` scaled by `1/sqrt(D)` before the softmax, so the softmax does not saturate as `D` grows; an optional `mask` matrix (same shape as the score matrix, `(Nq, Nk)`) adds large negative values to positions that should not be attended to before the softmax. Returns an `(Nq, Dv)` matrix. |
| `multi_head_attention` | `multi_head_attention(x, heads, n_heads)` | Runs several attention heads over the same `(N, D)` input `x` in parallel: `heads` is a tuple of `n_heads` (integer) Records, each with fields `wq`, `wk`, `wv` (per-head projection matrices) and `wo` (the head's output projection), and self-attention (`q = k = v = x` projected through each head's own weights) is computed per head, then the results are combined through each head's `wo` and summed. Returns an `(N, D)` matrix. |
| `transformer_block` | `transformer_block(x, weights)` | One transformer block on an `(N, D)` input `x`: multi-head self-attention plus a two-layer feed-forward network, each wrapped in a residual connection and a `layer_norm`. `weights` is a Record with fields `heads` (the tuple `multi_head_attention` expects), `ln1_gamma`/`ln1_beta` and `ln2_gamma`/`ln2_beta` (length-`D` layer-norm parameters for the two sublayers), and `w1`/`b1`/`w2`/`b2` (the feed-forward layer's weights and biases). Returns an `(N, D)` matrix, the same shape as `x`. |

The example below builds up from the smallest piece to the whole block:
`layer_norm` on a two-row matrix with very different scales per row shows
that each row is normalized independently of the other; a hand-built
`q`/`k`/`v` triple runs through `scaled_dot_product_attention` directly;
wrapping the identity matrix as a single attention head shows that
`multi_head_attention` with one identity head reduces to plain
self-attention, which is a useful sanity check when you are debugging a
custom set of head weights; and a full `transformer_block` runs the same
`q` through attention, a feed-forward layer, and two layer norms in one
call.

```qu
x = [1.0, 2.0, 3.0; 10.0, 20.0, 30.0]
normed = layer_norm(x, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0])
print("layer_norm (scale-invariant per row): {normed}")

q = [1.0, 0.5; -0.5, 1.0; 0.2, -0.3]
k = [1.0, 0.0; 0.0, 1.0; 0.5, 0.5]
v = [1.0, 2.0; 3.0, 4.0; 5.0, 6.0]
attn = scaled_dot_product_attention(q, k, v)
print("attention output: {round(attn, 3)}")

eye2 = [1.0, 0.0; 0.0, 1.0]
head = {wq = eye2, wk = eye2, wv = eye2, wo = eye2}
mh = multi_head_attention(q, (head,), 1)
plain = scaled_dot_product_attention(q, q, q)
print("multi_head_attention with 1 identity head matches plain self-attention: {sum(abs(mh - plain)) < 1e-9}")

weights = {heads = (head,), ln1_gamma = [1.0, 1.0], ln1_beta = [0.0, 0.0],
           w1 = [0.2, -0.1; 0.1, 0.3], b1 = [0.0, 0.0],
           w2 = [0.1, -0.2; 0.3, 0.1], b2 = [0.0, 0.0],
           ln2_gamma = [1.0, 1.0], ln2_beta = [0.0, 0.0]}
block_out = transformer_block(q, weights)
print("transformer_block: {round(block_out, 3)}")
```

## Training loops and optimizers

Three ways to train, from least to most control. `quick_mlp` fits a whole
network in one call. `compile`/`.fit` builds a `sequential` pipeline and
trains it with a chosen optimizer. `train_loop`/`optimizer_step` run
underneath both, and are also callable directly when you are writing the
loop yourself.

| Function | Signature | Description |
|---|---|---|
| `compile` | `compile(pipeline, [optimizer=], [loss=], [device=], [engine=], [seed=])` | Attaches an optimizer Record (from `sgd`/`adam`/etc., default `adam()`) and a loss name string (`"mse"` or `"cross_entropy"`, default `"mse"`) to an `input(n) \|> dense(...) \|> ...` pipeline Record (built by piping through `input`/`dense`, see the layer-spec subsection below). Returns a fitted-model-ready `kind="sequential"` Model whose weights are already initialized (but not yet trained) — the same Model `sequential(...)` itself returns. Returns a `Model` of kind `"sequential"`. |
| `train_loop` | `train_loop(loss_fn_name, params, epochs, optimizer=)` | Runs the fit loop inside the engine rather than stepping it from Qu: `loss_fn_name` a string naming an in-scope function `(params) -> number`, `params` the Tensor (from `param(...)`) or Record of Tensors to optimize, `epochs` an integer number of iterations, and `optimizer=` an optimizer Record (from `sgd`/`adam`/etc., referenced here by the string name of the variable holding it). Returns a length-`epochs` vector of the loss value after each epoch. |
| `optimizer_step` | `optimizer_step(opt, grads)` | One optimizer update, for when you are writing the training loop yourself instead of calling `train_loop`: `opt` an optimizer Record (from `sgd`/`adam`/etc.), `grads` the gradient value (same shape as the parameter being optimized) from `grad(...)`. Returns a new optimizer Record with the updated parameter value in its `._params` field and any internal state (momentum, running averages) advanced by one step. |
| `sgd`, `nesterov_sgd` | `sgd(params, [lr=0.01])`, `nesterov_sgd(params, [lr=0.01], [momentum=0.9])` | Plain stochastic gradient descent (`sgd`) and its look-ahead variant (`nesterov_sgd`, which evaluates the gradient after applying the momentum step rather than before it), given `params` (a Tensor to optimize) and a learning rate `lr` (a number, default 0.01; `nesterov_sgd` also takes a `momentum=` number). Returns an optimizer Record ready for `optimizer_step` or `optimizer=`. Called with no positional argument at all (e.g. `adam(lr=0.01)`) any of these instead returns a spec-only "recipe" Record for passing as `optimizer=` to `compile`/`train_loop`, without binding to a specific parameter yet. |
| `adam`, `adamw`, `nadam`, `adamax` | `adam(params, [lr=0.001], [beta1=0.9], [beta2=0.999], [eps=1e-8])`, `adamw(params, [lr=0.001], [beta1=0.9], [beta2=0.999], [eps=1e-8], [weight_decay=0.01])`, `nadam(params, [lr=0.002], [beta1=0.9], [beta2=0.999], [eps=1e-8])`, `adamax(params, [lr=0.002], [beta1=0.9], [beta2=0.999], [eps=1e-8])` | The Adam family of per-parameter adaptive-learning-rate optimizers, given `params` (a Tensor to optimize) and a learning rate `lr` (a number, default 0.001, or 0.002 for `nadam` and `adamax`). `adamw` decouples weight decay from the gradient update; `nadam` folds in Nesterov-style look-ahead momentum; `adamax` swaps Adam's second-moment estimate for an infinity norm. Returns an optimizer Record, or (with no `params`) a recipe Record for `optimizer=`. |
| `rmsprop`, `adagrad`, `adadelta` | `rmsprop(params, [lr=0.001], [decay=0.9], [eps=1e-8])`, `adagrad(params, [lr=0.01], [eps=1e-8])`, `adadelta(params, [rho=0.95], [eps=1e-8])` | Per-parameter learning rates derived from the running gradient history, given `params` (a Tensor to optimize) and `lr` (a number, default 0.001, or 0.01 for `adagrad`; `adadelta` has none). `adagrad` accumulates the full gradient history and so its effective rate only shrinks over time; `rmsprop` and `adadelta` use a decaying average instead, so they keep adapting late in training. Returns an optimizer Record, or a recipe Record when called with no `params`. |
| `lr_adaptive`, `lr_plateau` | `lr_adaptive([lr=0.01], [increase_factor=1.1], [decrease_factor=0.5])`, `lr_plateau([lr=0.01], [patience=10], [factor=0.5], [min_lr=0], [base="sgd"])` | Learning-rate controllers that wrap a base optimizer rather than replacing it. `lr=` is the starting learning rate (number). `lr_adaptive` multiplies the rate by `increase_factor` after each step that lowers the loss; a step that would raise it is not taken but tried again with the rate multiplied by `decrease_factor`. `lr_plateau` waits `patience` epochs for an improvement and then multiplies the rate by `factor` (a number in `(0, 1)`), down to `min_lr`; `base` is the wrapped optimizer, `"sgd"` or `"adam"`. Passed as `optimizer=` wherever a plain optimizer recipe would go. Returns an optimizer-recipe Record. |
| `lion`, `radam`, `adabelief`, `lamb`, `ademamix`, `muon` | `lion([lr=0.0001], [beta1=0.9], [beta2=0.99], [weight_decay=0])`, `radam([lr=0.001], [beta1=0.9], [beta2=0.999], [eps=1e-8])`, `adabelief([lr=0.001], [beta1=0.9], [beta2=0.999], [eps=1e-8], [weight_decay=0])`, `lamb([lr=0.001], [beta1=0.9], [beta2=0.999], [eps=1e-8], [weight_decay=0.01])`, `ademamix([lr=0.001], [beta1=0.9], [beta2=0.999], [beta3=0.9999], [alpha=5], [eps=1e-8], [weight_decay=0])`, `muon([lr=0.02], [momentum=0.95], [nesterov=true], [ns_steps=5], [weight_decay=0])` | Newer optimizers, written as recipes for `fit(optimizer=...)` and for `dqn`/`ppo`/`reinforce`. `lion` steps by the sign of an interpolated momentum (Chen et al., 2023) and wants a learning rate several times smaller than Adam's. `radam` (Liu et al., 2020) is Adam with a variance rectification that removes the need for a warm-up. `adabelief` (Zhuang et al., 2020) divides by how far the gradient is from its running mean. `lamb` (You et al., 2019) scales each tensor's step by its weight size over its update size, for very large batches (default `weight_decay=0.01`). `ademamix` (Pagliardini et al., 2024) adds a second, very slow momentum to Adam (`beta3=0.9999`, `alpha=5`). `muon` (Jordan et al., 2024, default `lr=0.02`, `momentum=0.95`, `ns_steps=5`) makes the momentum of each weight matrix orthogonal by Newton-Schulz iteration; biases and vectors get AdamW at one twentieth of `lr`. Unlike `sgd`/`adam` they take no tensor, so they work in `fit` and the agents, not in `optimizer_step`/`train_loop`. *(Added in v0.4.34)* |
| `make_optimizer` | `make_optimizer(name, [lr=], ...)` | An optimizer chosen by its name as text, any of the above or `sgd`, `adam`, `adamw`, `adamax`, `nadam`, `rmsprop`, `adagrad`, `adadelta`, `nesterov_sgd`, with that optimizer's options. Made for hyperparameter searches, where the optimizer is one of the choices. *(Added in v0.4.34)* |
| `quick_mlp` <br> *Changed in v0.4.53* | `quick_mlp(X, y, [seed=], [epochs=200], [lr=0.01], [kind=], [n_classes=])` | Fits a neural network with one hidden layer of `clamp(2*D, 8, 64)` units in one call, on an `N`-row, `D`-column `X` and a length-`N` target `y`. `kind` is `"regression"` or `"classification"` as in `tree_model`. For numbers it returns a fitted `sequential` model whose `.predict` gives numbers. For labels (since v0.4.53) `.predict` gives labels, `.predict(X, proba=true)` the probabilities and `.score(X, y)` the share that is right; `net` is the `sequential` model inside. A `y` with a column for each class (one-hot) gives the `sequential` model itself, whose `.predict` gives the last layer before the softmax. It learns on columns (and numbers) with mean 0 and deviation 1, and the network you get back takes and gives the original units. `.fit(X, y, [epochs=100])` trains it further, in the same way. `loss_history` has one value per epoch. |

`sgd(w, 0.01)`/`adam(w, lr=0.01)` take the tensor to optimize as their
first argument; called with no positional argument at all (`adam(lr=0.01)`)
they instead return a spec-only "recipe" for `optimizer=`. Every other
update rule below plugs into the exact same `optimizer_step(opt, grad)`
call — only the constructor changes:

```qu
x = [1.0, 2.0, 3.0, 4.0]
y_true = [2.0, 4.0, 6.0, 8.0]
w = param(0.0)
function loss_fn(w)
    pred = w * x
    diff = pred - y_true
    return mean(diff .^ 2)
end function
opt = sgd(w, 0.01)
losses = train_loop("loss_fn", w, 100, optimizer = "opt")
print("train_loop (sgd): loss {round(losses[0], 3)} -> {round(losses[99], 5)}")
tape_reset()

w2v = 0.0
opt2 = adam(param(w2v), lr = 0.1)
for t = 0 to 19
    tape_reset()
    w2 = param(w2v)
    pred = w2 * x
    loss2 = mean((pred - y_true) .^ 2)
    g = grad(loss2, wrt = w2)
    opt2 = optimizer_step(opt2, g)
    w2v = opt2._params[0]
end for
print("optimizer_step (adam): w -> {round(w2v, 4)} (target 2.0)")
tape_reset()

# One step each from w=1.0, grad=3.0 -- same optimizer_step(opt, grad) call.
w3 = param(1.0)
grad3 = [3.0]
r1 = optimizer_step(nesterov_sgd(w3, lr = 0.05, momentum = 0.9), grad3)
r2 = optimizer_step(adamw(w3, lr = 0.05), grad3)
r3 = optimizer_step(nadam(w3, lr = 0.05), grad3)
r4 = optimizer_step(adamax(w3, lr = 0.05), grad3)
r5 = optimizer_step(rmsprop(w3, lr = 0.05), grad3)
r6 = optimizer_step(adagrad(w3, lr = 0.05), grad3)
r7 = optimizer_step(adadelta(w3), grad3)
print("nesterov_sgd -> {round(r1._params[0], 4)}, adamw -> {round(r2._params[0], 4)}, nadam -> {round(r3._params[0], 4)}")
print("adamax -> {round(r4._params[0], 4)}, rmsprop -> {round(r5._params[0], 4)}, adagrad -> {round(r6._params[0], 4)}, adadelta -> {round(r7._params[0], 4)}")

Xxor = [0.0, 0.0; 0.0, 1.0; 1.0, 0.0; 1.0, 1.0]
Yxor = [0.0; 1.0; 1.0; 2.0]
net = input(2) |> dense(4, activation = "relu") |> dense(1, activation = "none") |>
      compile(optimizer = lr_plateau(lr = 0.1, patience = 5, base = "adam"), loss = "mse", seed = 7)
net = net.fit(Xxor, Yxor, epochs = 60)
n = length(net.loss_history)
print("compile + fit(lr_plateau): loss {round(net.loss_history[0], 4)} -> {round(net.loss_history[n - 1], 4)}")

net2 = input(2) |> dense(4, activation = "relu") |> dense(1, activation = "none") |>
       compile(optimizer = lr_adaptive(lr = 0.05), loss = "mse", seed = 7)
net2 = net2.fit(Xxor, Yxor, epochs = 60)
n2 = length(net2.loss_history)
print("compile + fit(lr_adaptive): loss {round(net2.loss_history[0], 4)} -> {round(net2.loss_history[n2 - 1], 4)}")

quick = quick_mlp(Xxor, Yxor, kind = "regression", seed = 3)
nq = length(quick.loss_history)
print("quick_mlp: loss {round(quick.loss_history[0], 4)} -> {round(quick.loss_history[nq - 1], 4)}")
```

#### Overloads: `sgd`

| Call | What it returns |
|---|---|
| `sgd(params, [lr=])` | An optimizer Record bound to `params`, with `_params` holding the tensor's current value -- ready for `optimizer_step`. |
| `sgd([lr=])` (no positional argument) | An unbound "recipe" Record with no `_params` -- for passing as `optimizer=` to `compile`/`train_loop`, to be bound to a parameter later. |

`nesterov_sgd`, `adam`, `adamw`, `nadam`, `adamax`, `rmsprop`, `adagrad`
and `adadelta` all share this same two-call-shape overload.

```qu
wv = param(1.0)
bound = sgd(wv, lr = 0.1)
print("bound optimizer's _params: {bound._params}")   # [1] -- ready for optimizer_step

recipe = sgd(lr = 0.1)
print(recipe)                                          # model(sgd) {lr} -- no _params yet
```

### Building the network: layer specs and `sequential`

The `input(2) |> dense(4, activation = "relu") |> ... |> compile(...)`
pipeline used above is sugar over a smaller set of primitives: `dense_layer`
and `dropout_layer` build plain, unfitted layer-spec Records (no weights
yet), and `sequential` takes a list of them and returns an initialized —
but not yet trained — `kind="sequential"` Model, exactly the same shape
`compile` itself returns. `mlp_classifier` is a shortcut over the same two
steps for the common "stack of dense+relu layers ending in raw class
logits" case.

| Function | Signature | Description |
|---|---|---|
| `input` | `input(n)` | Starts the pipeline sugar: `n` (a positive integer) is the number of input features. Returns a `pipeline_input` Record tracking the running output width and an (initially empty) layer list, ready to be piped into `dense(...)` stages and finished with `compile(...)`. |
| `dense_layer` | `dense_layer(in_dim, out_dim, [activation=])` | Builds one unfitted dense-layer spec: `in_dim`/`out_dim` (positive integers) the layer's input and output widths, `activation` a string: `"none"` (default, a bare affine layer), `"relu"`, `"leaky_relu"` (negative-side slope `alpha=`, default `0.01`), `"gelu"` (tanh approximation), `"silu"`, `"tanh"` or `"sigmoid"` — He initialization is used for the relu family. `backend="pytorch"` / `engine="torch"` fits accept only `"relu"`/`"none"` and say so. Returns a layer-spec Record with no weights yet — `sequential` does the actual initialization. Piping several calls together (`dense_layer(2, 8, activation = "relu") \|> dense_layer(8, 1)`) accumulates them into a single list, ready for `sequential`. With `sequential(..., input=)`, `dense_layer(out_dim)` infers the input size. *(Added in v0.4.28)* |
| `dropout_layer` | `dropout_layer(rate)` | Builds one unfitted dropout-layer spec for use inside a `sequential` stack: `rate` a number in `[0, 1)`, the fraction of activations to zero during training. Returns a layer-spec Record with no weights (dropout has none) — `sequential_forward` turns it into a `dropout(...)` call during training and a no-op passthrough during `.predict`. |
| `sequential` | `sequential(layers, [seed=])` | Initializes a stack of layer specs (a list of `dense_layer`/`dropout_layer` Records, or a single one) into a trainable model: weights use He initialization (`sqrt(2/in_dim)`) on a layer whose activation is `"relu"`, Xavier-style (`sqrt(1/in_dim)`) otherwise, biases start at zero, and an optional integer `seed=` makes the draw reproducible. Returns an initialized, not-yet-fitted `kind="sequential"` Model with `.fit`/`.predict`. |
| `mlp_classifier` | `mlp_classifier(in_dim, hidden_dims, n_classes, [seed=])` | Shortcut that builds a `dense_layer(..., activation="relu")` for every size in `hidden_dims` (a vector of positive integers, e.g. `[64, 32]`) followed by a final `dense_layer(..., activation="none")` down to `n_classes` (a positive integer) raw logits, then initializes them with `sequential` (optional integer `seed=`). Returns an initialized, not-yet-fitted `kind="sequential"` Model; pair `.fit(X, Y, loss = "cross_entropy")` (one-hot `Y`) with `softmax_rows`/`argmax` on `.predict`'s output yourself. |

The example below builds the *same kind* of network two different ways.
First, directly from primitives: two `dense_layer` calls with a
`dropout_layer` in between, assembled by `sequential`, then fitted like
any other `kind="sequential"` model. Second, via `mlp_classifier`, which
skips writing out the layer list by hand for the common classification
shape — its output is raw per-class logits, so a real classifier would
still run them through `softmax_rows` before reading off a class.

```qu
dl1 = dense_layer(2, 8, activation = "relu")
dl2 = dropout_layer(0.3)
dl3 = dense_layer(8, 1, activation = "none")
net = sequential((dl1, dl2, dl3), seed = 3)
print("layer count: {length(net.layers)}")

Xxor = [0.0, 0.0; 0.0, 1.0; 1.0, 0.0; 1.0, 1.0]
Yxor = [0.0; 1.0; 1.0; 2.0]
net = net.fit(Xxor, Yxor, epochs = 60, optimizer = adam(lr = 0.05), loss = "mse")
n = length(net.loss_history)
print("sequential + dropout_layer: loss {round(net.loss_history[0], 4)} -> {round(net.loss_history[n - 1], 4)}")

mc = mlp_classifier(2, [8], 2, seed = 3)
Yc = [0, 1, 1, 0]
mc = mc.fit(Xxor, Yc, epochs = 60, loss = "cross_entropy")
nc = length(mc.loss_history)
print("mlp_classifier: loss {round(mc.loss_history[0], 4)} -> {round(mc.loss_history[nc - 1], 4)}")
preds = mc.predict(Xxor)
print("mlp_classifier raw logits shape: {rows(preds)} x {cols(preds)}")
```

With `loss = "cross_entropy"`, `Y` can be either a plain vector of 0-based
class indices (as above, `[0, 1, 1, 0]`) or explicit one-hot rows (an
`n` x `n_classes` matrix, `[1,0; 0,1; 0,1; 1,0]`); the two give the same
fit (here `0.7699 -> 0.6288`). A label that is not an integer in
`0 .. n_classes-1` is an error that names the range. *(Index vectors are
accepted from v0.4.25; before that they trained against the wrong loss and
stuck at `ln(n_classes)`.)*

### Training options for `.fit` on a `sequential` model

| Option | Meaning |
|---|---|
| `loss=` | `"mse"` (default), `"cross_entropy"` (raw logits; `Y` index vector or one-hot rows), `"huber"` (`delta=` switch point, default `1`; robust to outliers) or `"bce"` (binary cross-entropy on raw logits; `Y` is 0/1 with the shape of the output). |
| `batch_size=` | Minibatches: one optimizer step per batch. Rows are reshuffled every epoch (`shuffle=false` keeps their order). `loss_history` still holds one entry per epoch, the mean over its batches. Not combinable with `lr_adaptive`/`lr_plateau`, which judge a whole-epoch loss. Without `batch_size=` the whole data set is one batch, exactly as before. |
| `clip_grad=` | Largest allowed global gradient norm; a bigger gradient is scaled down to it (like PyTorch's `clip_grad_norm_`) before the optimizer sees it. |

```qu
X = [0.0, 0.0; 0.0, 1.0; 1.0, 0.0; 1.0, 1.0; 0.1, 0.3; 0.2, 0.8; 0.9, 0.2; 0.8, 0.7]
Y = [0, 0, 1, 1, 0, 0, 1, 1]
net = sequential((dense_layer(2, 8, activation = "gelu"), dense_layer(8, 2)), seed = 5)
net = net.fit(X, Y, epochs = 40, loss = "cross_entropy", optimizer = adam(lr = 0.05),
              batch_size = 4, clip_grad = 5)
n = length(net.loss_history)
print("gelu + minibatches + clipping: {n} epochs, loss {round(net.loss_history[0], 4)} -> {round(net.loss_history[n - 1], 4)}")

xs = reshape([-2.0, -1.0, 0.0, 1.0, 2.0, 3.0], 6, 1)
ys = [-2.0, -1.0, 0.0, 1.0, 2.0, 30.0]
reg = sequential((dense_layer(1, 4, activation = "leaky_relu", alpha = 0.1), dense_layer(4, 1)), seed = 2)
reg = reg.fit(xs, ys, epochs = 200, loss = "huber", delta = 1.0, optimizer = adam(lr = 0.02))
m = length(reg.loss_history)
print("huber on data with an outlier: loss {round(reg.loss_history[0], 4)} -> {round(reg.loss_history[m - 1], 4)}")

lg = sequential((dense_layer(2, 1),), seed = 1)
lg = lg.fit(X, Y, epochs = 100, loss = "bce", optimizer = adam(lr = 0.1))
k = length(lg.loss_history)
print("bce (binary, one logit): loss {round(lg.loss_history[0], 4)} -> {round(lg.loss_history[k - 1], 4)}")
```

Output (v0.4.28):

```text
gelu + minibatches + clipping: 40 epochs, loss 0.9936 -> 0.0009
huber on data with an outlier: loss 5.4504 -> 1.6764
bce (binary, one logit): loss 0.5937 -> 0.0623
```

## Image, sequence and token networks

Give `sequential` the shape of one sample with `input=` and it accepts
convolutional, recurrent and transformer layers. Every row of `X` is one
sample, flattened: images as channel, height, width (`input = (1, 28, 28)`),
sequences as time, features (`input = (steps, features)`), token ids as
`input = length`. `.fit` and `.predict` work as for dense networks, including
every optimizer, `batch_size=`, `clip_grad=` and the four losses.
`dense_layer(units)` infers its input size and flattens what reaches it.
These models train on the CPU with the native engine; `backend="pytorch"`,
`engine="torch"` and `lr_adaptive` are not available for them.

| Function | Signature | Description |
|---|---|---|
| `conv_layer` | `conv_layer(filters, [kernel=3], [stride=1], [padding=], [activation=])` | 2-D convolution over an image sample; `padding` is `"same"` (default), `"valid"` or a number, `activation` defaults to `"relu"`. *(Added in v0.4.28)* |
| `separable_conv_layer` | `separable_conv_layer(filters, [kernel=3], [stride=1], [padding=], [activation=])` | Depthwise then 1x1 convolution (the Xception building block), same options as `conv_layer`. *(Added in v0.4.28)* |
| `maxpool_layer` | `maxpool_layer([size=2], [stride=])` | Max pooling over an image sample; `stride` defaults to `size`. *(Added in v0.4.28)* |
| `avgpool_layer` | `avgpool_layer([size=2], [stride=])` | Average pooling over an image sample; `stride` defaults to `size`. *(Added in v0.4.28)* |
| `global_avg_pool_layer` | `global_avg_pool_layer()` | Mean over the pixels of each channel, or over the time steps of a sequence. *(Added in v0.4.28)* |
| `batchnorm_layer` | `batchnorm_layer()` | Batch normalization per channel or feature, with running statistics used by `predict`. *(Added in v0.4.28)* |
| `layernorm_layer` | `layernorm_layer()` | Layer normalization over the last dimension. *(Added in v0.4.28)* |
| `residual_layer` | `residual_layer(layers, [activation=])` | Adds the block input to the output of `layers` (a 1x1 projection is added when the shape changes), then applies `activation`. *(Added in v0.4.28)* |
| `rnn_layer` | `rnn_layer(hidden, [sequences=false])` | Elman recurrent layer with `tanh`; returns the last state, or every state with `sequences = true`. *(Added in v0.4.28)* |
| `gru_layer` | `gru_layer(hidden, [sequences=false])` | Gated recurrent unit layer, same options as `rnn_layer`. *(Added in v0.4.28)* |
| `lstm_layer` | `lstm_layer(hidden, [sequences=false])` | Long short-term memory layer (forget bias starts at 1), same options as `rnn_layer`. *(Added in v0.4.28)* |
| `embedding_layer` | `embedding_layer(vocab, dim)` | Looks up a learned `dim`-vector for each token id `0 .. vocab-1`. *(Added in v0.4.28)* |
| `rmsnorm_layer` | `rmsnorm_layer()` | Root-mean-square normalization over the last dimension (no mean subtraction, no bias), as in Llama and Qwen. *(Added in v0.4.36)* |
| `qwen_layer` | `qwen_layer([heads=2], [kv_heads=heads], [ff=], [rope_base=10000])` | Qwen/Llama-style causal decoder block: RMSNorm, grouped-query attention with rotary position embeddings and query/key/value biases, then a SwiGLU feed-forward (`ff` defaults to 8/3 of the width, rounded up to a multiple of 8). `kv_heads` must divide `heads`; `kv_heads = heads` is ordinary multi-head attention and `1` is multi-query attention. Needs no `positional_layer`. *(Added in v0.4.36)* |
| `positional_layer` | `positional_layer()` | Adds sinusoidal position encoding to a sequence. *(Added in v0.4.28)* |
| `transformer_layer` | `transformer_layer([heads=2], [ff=], [causal=false])` | Pre-norm transformer block: multi-head self-attention and a GELU feed-forward (`ff` defaults to four times the width); `causal = true` hides later steps. *(Added in v0.4.28)* |
| `vgg_net` | `vgg_net(input, n_classes, [width=8], [blocks=2], [seed=])` | Small untrained VGG-style classifier: stacked 3x3 convolutions and max pooling. *(Added in v0.4.28)* |
| `resnet` | `resnet(input, n_classes, [width=8], [blocks=2], [seed=])` | Small untrained ResNet-style classifier: three stages of residual blocks with batch normalization. *(Added in v0.4.28)* |
| `xception_net` | `xception_net(input, n_classes, [width=8], [blocks=2], [seed=])` | Small untrained Xception-style classifier: separable convolutions in residual blocks. *(Added in v0.4.28)* |

The presets are small, CIFAR-scale versions built from the layers above, with
no pretrained weights.

```qu
seed(1)
# class 0: a bright left half, class 1: a bright top half (4x4 images, one channel)
X = 0.1 * randn(40, 16)
y = zeros(40)
for i = 0 to 39
    c = i mod 2
    for k = 0 to 7
        if c == 0
            X[i, 4 * floor(k / 2) + (k mod 2)] += 1
        else
            X[i, k] += 1
        end if
    end for
    y[i] = c
end for
net = sequential((conv_layer(4), maxpool_layer(2), dense_layer(2)), input = (1, 4, 4), seed = 3)
net = net.fit(X, y, epochs = 20, batch_size = 8, loss = "cross_entropy", optimizer = adam(lr = 0.02))
n = length(net.loss_history)
print("CNN: loss {round(net.loss_history[0], 3)} -> {round(net.loss_history[n - 1], 3)}")

seq = sequential((lstm_layer(6), dense_layer(1)), input = (5, 1), seed = 3)
Xs = randn(32, 5)
target = Xs[:, 0] + Xs[:, 4]
seq = seq.fit(Xs, target, epochs = 150, optimizer = adam(lr = 0.03))
n = length(seq.loss_history)
print("LSTM regression: mse {round(seq.loss_history[0], 3)} -> {round(seq.loss_history[n - 1], 3)}")

block = residual_layer((conv_layer(4), batchnorm_layer(), conv_layer(4, activation = "none")), activation = "relu")
res = sequential((conv_layer(4), block, global_avg_pool_layer(), dense_layer(2)), input = (1, 4, 4), seed = 3)
res = res.fit(X, y, epochs = 15, batch_size = 8, loss = "cross_entropy", optimizer = adam(lr = 0.02))
n = length(res.loss_history)
print("residual block: loss {round(res.loss_history[0], 3)} -> {round(res.loss_history[n - 1], 3)}")
```

Output (v0.4.28):

```text
CNN: loss 0.534 -> 0
LSTM regression: mse 2.409 -> 0.001
residual block: loss 0.559 -> 0
```

`example_codes/deep_learning_zoo.qu` runs every architecture on held-out data.

## Training on large datasets

A dataset describes files; samples are decoded only when a batch needs them,
so `net.fit(data, ...)` (no `Y`) trains on more data than would fit in memory
as numbers. Pixels are scaled by `scale` (default `1/255`) and then `mean` is
subtracted; images are channel, height, width. `classes=` picks classes and
renumbers them from 0 (`(3, 5)` keeps CIFAR's cats and dogs); `limit=` keeps an
evenly spread subset; `flip=` and `shift=` augment training batches only.
`.length`, `.sample_shape` and `.class_names` describe a dataset.

| Function | Signature | Description |
|---|---|---|
| `idx_dataset` | `idx_dataset(images, labels, [classes=], [limit=], [scale=], [mean=], [flip=], [shift=])` | A dataset over a pair of IDX files (the MNIST format, `.gz` accepted), decoded batch by batch. *(Added in v0.4.31)* |
| `binary_dataset` | `binary_dataset(files, shape, [label_bytes=1], [header=0], [classes=], [limit=], [scale=], [mean=], [flip=], [shift=])` | A dataset over files of fixed-size records, label byte(s) then pixel bytes (the CIFAR batch files); files are memory-mapped. *(Added in v0.4.31)* |
| `image_folder_dataset` | `image_folder_dataset(dir, [size=(64, 64)], [classes=], [limit=], [scale=], [mean=], [flip=], [shift=])` | A dataset over a folder with one sub-folder of PNG/JPEG/BMP/TIFF images per class; each image is decoded and resized when its batch is needed. *(Added in v0.4.31)* |
| `dataset_batch` | `dataset_batch(data, [start=0], [count=32])` | Decodes some samples of a dataset into a Record with `X` and `y`. *(Added in v0.4.31)* |
| `save_weights` | `save_weights(net, path)` | Writes the weights of a `sequential` model to a compact binary file, replacing it only once the new one is complete. *(Added in v0.4.31)* |
| `load_weights` | `load_weights(net, path)` | Returns `net` with the weights from a `save_weights` file; the architecture must match. *(Added in v0.4.31)* |
| `net_evaluate` | `net_evaluate(net, data, [y], [loss="cross_entropy"])` | Loss, accuracy (classification losses) and sample count over a dataset or over `X` and `y`, in batches. *(Added in v0.4.31)* |

Options of `.fit` for long runs:

| Option | Meaning |
|---|---|
| `batch_size=` | With a dataset the default is 32. |
| `validation=` | A dataset or `(X, Y)`; scored after every epoch into `val_loss_history` and `val_accuracy_history`. |
| `verbose=true` | One progress line per epoch. |
| `patience=` | Stop after this many epochs without a better validation loss (training loss without `validation=`), and return the best weights. |
| `checkpoint=` | A file that always holds the best weights so far. |
| `schedule="cosine"`, `warmup=` | Cosine decay of the learning rate, after `warmup` optimizer steps of linear ramp-up. |

`dense_layer(units, per_step = true)` applies the same layer to every step of a
sequence; with `loss = "cross_entropy"` and `Y` an `n x steps` matrix of class
indices this trains next-token models.

Three complete programs are in `example_codes/deep_learning/`: `mnist.qu`,
`cats_vs_dogs.qu` (CIFAR-10 batch files) and `char_transformer.qu` (a small
causal transformer that learns this book's text).

## Ready-made architectures

One call each fits a whole network, for when the question is about your
data rather than about the network.

| Function | Signature | Description |
|---|---|---|
| `simple_cnn` | `simple_cnn([height, width], n_classes, [seed=])` | Builds an untrained conv → relu → maxpool → dense image classifier: `[height, width]` a 2-element vector giving the image size, `n_classes` a positive integer, and an optional integer `seed=`. Returns a `kind="simple_cnn"` Model with `.fit(images, labels, [epochs=], [lr=])`, where `images` is a tuple of `height` x `width` matrices (one per sample) and `labels` a length-`M` integer vector, `epochs` an integer and `lr` a number (learning rate); `.fit` returns the trained Model, and `.predict(images)` on it returns a length-`M` vector of predicted classes. |
| `simple_rnn_classifier` | `simple_rnn_classifier(input_size, hidden_size, n_classes, [seed=])` | Builds an untrained GRU-backed sequence classifier: `input_size`/`hidden_size`/`n_classes` positive integers (features per timestep, hidden width, and number of classes), plus an optional integer `seed=`. Returns a `kind="simple_rnn_classifier"` Model with `.fit(sequences, labels, [epochs=], [lr=])`, where `sequences` is a tuple of `(input_size, seq_len)` matrices and `labels` a length-`M` integer vector; `.predict(sequences)` returns a length-`M` vector of predicted classes. |

The two examples below build the smallest possible dataset for each
architecture — two hand-drawn 6x6 images with different dot patterns for
`simple_cnn`, and two short rising/falling sequences for
`simple_rnn_classifier` — fit for a handful of epochs, and check that
`.predict` comes back with one row per input sample:

```qu
net = simple_cnn([6, 6], 2, seed = 3)
img1 = zeros(6, 6)
img1[2, 2] = 1.0
img1[2, 3] = 1.0
img1[3, 2] = 1.0
img1[3, 3] = 1.0
img2 = zeros(6, 6)
img2[1, 2] = 1.0
img2[2, 1] = 1.0
img2[2, 3] = 1.0
img2[3, 2] = 1.0
net = net.fit((img1, img2), [0, 1], epochs = 5, lr = 0.1)
print("simple_cnn predict rows: {rows(net.predict((img1, img2)))}")

rnn = simple_rnn_classifier(1, 6, 2, seed = 5)
seq1 = [0.1, 0.3, 0.5, 0.7, 0.9] as matrix(1, 5)
seq2 = [0.9, 0.7, 0.5, 0.3, 0.1] as matrix(1, 5)
rnn = rnn.fit((seq1, seq2), [0, 1], epochs = 5, lr = 0.1)
print("simple_rnn_classifier predict rows: {rows(rnn.predict((seq1, seq2)))}")
```

## Scoring and plotting results

One call each, for the figures a paper or a report needs. Every `plot_*` draws
into the current figure with the ordinary plotting builtins, so `title(...)`,
`savefig(...)`, `panel(...)`, themes and `figure()` work on the result as on
any other plot. `title="..."` replaces a plot's default title.

| Function | Signature | Description |
|---|---|---|
| `score_classifier` | `score_classifier(actual, predicted, [scores=], [average="macro"], [pos_label=1])` | A record with `accuracy`, `precision`, `recall`, `f1`, `n` and `average`, plus `roc_auc` when `scores=` (the predicted probability of class 1, for two classes) is given. *(Added in v0.4.34)* |
| `score_regressor` | `score_regressor(actual, predicted)` | A record with `r2`, `rmse`, `mae`, `mean_error` (the bias), `std_error` (sample standard deviation of the errors), `max_error`, `mean_actual`, `std_actual` and `n`. *(Added in v0.4.34)* |
| `plot_confusion` | `plot_confusion(actual, predicted, [labels=], [normalize=false], [colormap="blues"])` | Confusion matrix as a labelled heatmap with the count in each cell and the accuracy in the title (rows are the actual class, columns the predicted one). `labels=("cat", "dog")` names the classes; `normalize=true` shows each row as fractions of that class. *(Added in v0.4.34)* |
| `plot_roc` | `plot_roc(actual, scores)` | ROC curve with the chance diagonal and the AUC in the legend. *(Added in v0.4.34)* |
| `plot_pr` | `plot_pr(actual, scores)` | Precision-recall curve with the no-skill line and average precision in the legend. *(Added in v0.4.34)* |
| `plot_pred_vs_true` | `plot_pred_vs_true(actual, predicted)` | Predicted against true values with the y = x line; R2 and RMSE in the title. *(Added in v0.4.34)* |
| `plot_residuals` | `plot_residuals(actual, predicted, [bins=20])` | Two panels: residual against predicted value with a zero line (mean and standard deviation in the title), and a histogram of the residuals. *(Added in v0.4.34)* |
| `plot_compare` | `plot_compare(actual, predicted, [x=], [band=true], [xlabel=])` | True and predicted over time (or any `x=`), with a band of one standard deviation of the error around the prediction. *(Added in v0.4.34)* |
| `plot_history` | `plot_history(model)` | Training and validation loss per epoch with the best validation epoch marked, and a second panel with validation accuracy when the model has one. Takes the model `.fit` returned (use `validation=` to record validation curves). *(Added in v0.4.34)* |
| `plot_rewards` | `plot_rewards(agent, [window=])` | Episode returns of a `dqn`/`ppo`/`reinforce` agent (or a plain vector of returns) with a moving average and a band of one standard deviation over `window` episodes (default one twentieth of the run). *(Added in v0.4.34)* |
| `plot_tune` | `plot_tune(study)` | A `tune(...)` result: every trial's value with the best so far, and the parameter importances as bars. *(Added in v0.4.34)* |
| `auc` | `auc(x, y)` | Area under any curve by the trapezoid rule; `x` must be monotonic. `auc(r.fpr, r.tpr)` of a `roc_curve` result equals `roc_auc`. *(Added in v0.4.34)* |

`f1`, `precision` and `recall` take `average=` (`"macro"` the default,
`"micro"`, `"weighted"` or `"binary"` with `pos_label=`) from v0.4.34. For a
progress bar while training, `fit(..., verbose="bar")` prints one line per
epoch with a bar, the loss, the validation loss, seconds per epoch and the
time remaining; `verbose=true` keeps the plain lines.

```qu
net = net.fit(Xtr, Ytr, epochs = 40, validation = (Xte, Yte), verbose = "bar")
plot_history(net)
print(score_classifier(Yte, guess, scores = p1))
plot_confusion(Yte, guess, labels = ("same sign", "opposite sign"))
```

See `example_codes/deep_learning/evaluate_and_plot.qu`.

## Hyperparameter search

`tune` is Qu's counterpart to Optuna. Say what may vary, write a function that
runs one trial and returns a number, and `tune` proposes the next values from
what has worked best so far (a tree-structured Parzen estimator, the sampler
Optuna uses by default). `grid_search` tries every combination; `tune` is for
spaces too large for that.

| Function | Signature | Description |
|---|---|---|
| `float_range` | `float_range(low, high, [log=false])` | A real-valued parameter between `low` and `high`; `log=true` spreads trials evenly over orders of magnitude (needs `low > 0`), the right choice for learning rates. *(Added in v0.4.34)* |
| `int_range` | `int_range(low, high, [log=false])` | A whole-number parameter from `low` to `high` inclusive. *(Added in v0.4.34)* |
| `one_of` | `one_of(a, b, ...)` | A choice among two or more values of any type (text, numbers, ...), or among the items of one list. *(Added in v0.4.34)* |
| `search_space` | `search_space(name=range, ...)` | Names a set of parameters: `search_space(lr=float_range(1e-4, 0.1, log=true), width=int_range(4, 64))`. You can also pass the ranges straight to `tune` as options. *(Added in v0.4.34)* |
| `tune` | `tune(objective, space, [trials=50], [sampler="tpe"], [direction="minimize"], [startup=10], [candidates=24], [patience=], [stop_at=], [timeout=], [verbose=false], [seed=])` | Runs `trials` trials. `objective` is a function that takes a record of parameter values (`p.lr`, `p.width`) and returns a number; `direction="maximize"` if bigger is better. The first `startup` trials are random; later ones come from `sampler="tpe"` (the default) or stay random with `sampler="random"`. `patience` stops after that many trials without improvement, `stop_at` once a value that good is reached, `timeout` after that many seconds. Returns a record with `best` (the best parameter values), `best_value`, `best_trial`, `values` (every trial's result), `trials` (a list of records with `number`, `value` and `params`) and `importance` (each parameter's share of the variation in the results, a rough guide that also catches U-shaped effects). Trials run one after another; there is no pruning of unpromising trials yet. *(Added in v0.4.34)* |

The example trains a small network for each trial, with the optimizer, its
learning rate, the width and the activation all searched together:

```qu
function train_one(p)
    net = sequential((dense_layer(2, p.width, activation = p.act), dense_layer(p.width, 2)), seed = 1)
    net = net.fit(Xtrain, Ytrain, epochs = 60, loss = "cross_entropy",
                  optimizer = make_optimizer(p.opt, lr = p.lr))
    return net_evaluate(net, Xval, Yval).loss
end function

study = tune(train_one,
             search_space(opt = one_of("adam", "lion", "muon"),
                          lr = float_range(1e-4, 0.1, log = true),
                          width = int_range(4, 64),
                          act = one_of("relu", "tanh")),
             40, seed = 1)
print(study.best)
```

## Explaining models

*Changed in v0.4.53:* a model that learned from a table takes the columns by
their names here, too. The numbers in the answers follow the columns of the
model, `m.feature_names`, whatever order `X` has; `features` in the answer
repeats the names, and the pictures use them.

These work on any fitted model (`ols_model`, trees, forests, boosting, a `sequential` network) or on your own function of a matrix, because they only ask it for predictions. A model that returns several numbers per row, such as a network's class scores, needs `output=` to say which one to explain.

```qu
forest = random_forest_model(X, y, 60, kind = "classification", seed = 1)
s = shap_values(forest, X[0:49, :], background = X)   # one Shapley value per row and column
plot_shap(s, names = ("a", "b", "c", "d"))
l = lime_explain(forest, X, 0)                         # a local linear model around row 0
plot_lime(l)
```

| Function | Signature | Description |
|---|---|---|
| `shap_values` | `shap_values(model, X, [background=], [output=], [method="auto"], [samples=100], [max_background=100], [seed=])` | Shapley values of each row of `X`: how much each feature moved the prediction away from the average prediction over `background` (default `X`; pass your training data when explaining fewer than 5 rows). Returns a record with `values` (rows by columns), `base` (the average background prediction), `prediction`, `importance` (mean absolute value per column), `method`, `background` and, for a model that learned from a table, `features`. One point may be a plain vector if `background` is given. `values` of a row plus `base` equal its prediction. `method="auto"` is exact for up to 8 columns (every subset is tried; `"exact"` allows up to 12) and otherwise samples `samples` feature orderings with their reverses, which is approximate. `background` is cut to at most `max_background` rows. This is the interventional kind of SHAP, so correlated features share credit. *(Added in v0.4.35)* |
| `lime_explain` | `lime_explain(model, X, row, [output=], [samples=2000], [kernel_width=], [n_features=], [alpha=1], [seed=])` | LIME for tabular data. `row` is a row number of `X` or a vector. A category (of `gradient_boosting_model`) counts as the one of the row or another one, and a value that the row lacks as the mean of its column. Draws `samples` points around the training distribution of `X`, weights them by closeness to the row, and fits a ridge regression to the model's predictions. Returns `weights` (per standard deviation of each column, so columns compare), `slopes` (per original unit), `intercept`, `prediction` (the model on the row; where the model has no answer for a row with a gap, on the row with the mean in its place), `local_prediction`, `r2` (weighted fit quality: read it, a low value means a straight line does not describe the model near this row), `order` (columns by weight size), `row` and, for a model that learned from a table, `features`. `n_features=` keeps only that many columns. *(Added in v0.4.35)* |
| `partial_dependence` | `partial_dependence(model, X, feature, [grid=20], [output=])` | Average prediction as one column is moved over its range with the others left as they are. `feature` is the number of the column, or its name if the model learned from a table. For a category (of `gradient_boosting_model`) there is one value for each, `names` says which, and `grid=5` takes the five most frequent. Returns `grid`, `average`, `ice` (one curve per row, up to 300 rows), `feature` and, with names, `name`. *(Added in v0.4.35)* |
| `plot_shap` | `plot_shap(result, [names=], [top=10], [title=])` | Bar chart of the mean absolute SHAP value per feature, largest first. *(Added in v0.4.35)* |
| `plot_lime` | `plot_lime(explanation, [names=], [top=10], [title=])` | Bar chart of a LIME explanation's weights; the title gives the model's prediction and the local fit's. *(Added in v0.4.35)* |

## Reinforcement learning

A built-in gridworld, environments you write yourself, tabular methods and
neural-network agents. Actions are whole numbers (`0`, `1`, ...); continuous
actions are not supported.

| Function | Signature | Description |
|---|---|---|
| `gridworld_env` | `gridworld_env(n, [start=], [goal=], [step_reward=-1], [goal_reward=10])` | Builds an `n x n` grid environment (integer `n`), with `start`/`goal` (optional integer state indices, defaulting to opposite corners), `step_reward` (number, default -1, given on every non-terminal move) and `goal_reward` (number, default 10, given on reaching the goal). Actions are the integers 0 to 3: up, right, down, left; walking into an edge leaves the agent where it was. Returns a `kind="gridworld_env"` Model (an environment handle, not a fitted model) with `.reset()`/`.step(state, action)`. |
| `reset` | `reset(env)` or `env.reset()` | Returns the environment `env`'s starting state — a plain integer state index. The environment holds no live position of its own to reset; the returned index is the one to thread through your own loop. |
| `step` | `env.step(state, action)` | Applies one `action` (an integer 0-3) from the current integer `state` index in environment `env`. Returns a Record with `next_state` (integer), `reward` (a number, `step_reward` or `goal_reward`), and `done` (a boolean, true once the goal is reached). |
| `q_learning`, `sarsa` | `q_learning(env, episodes, [alpha=0.1], [gamma=0.9], [epsilon=0.1], [seed=])` | Tabular temporal-difference learning on a `gridworld_env` `env` for an integer number of `episodes`, with learning rate `alpha`, discount factor `gamma`, and epsilon-greedy exploration rate `epsilon` (all numbers), plus an optional integer `seed=`. `q_learning` is off-policy (bootstraps off the greedy next action); `sarsa` is on-policy (bootstraps off the action actually taken next). Both return a fitted model Record with `.q_table` (an `(n_states, n_actions)` matrix) and `.rewards` (a length-`episodes` vector, one total reward per episode — it should trend upward as training progresses), plus `.predict(state)` giving the greedy action (an integer) for a given state index. Returns that fitted `Model`. |

The example below trains both algorithms on the same 4x4 grid for 300
episodes, compares their reward trend from the first 20 episodes to the
last 20 (the real check that either one learned anything, since a
constant reward with no crash proves nothing), then runs the greedy
policy `q_learning` produced from the start state to the goal and counts
the steps it takes:

```qu
env = gridworld_env(4)
start = env.reset()
print("start state: {start}")

q = q_learning(env, 300, alpha = 0.3, gamma = 0.9, epsilon = 0.1, seed = 7)
s = sarsa(env, 300, alpha = 0.3, gamma = 0.9, epsilon = 0.1, seed = 7)
print("q_learning reward: early {round(mean(q.rewards[0:19]), 2)} -> late {round(mean(q.rewards[280:299]), 2)}")
print("sarsa reward:      early {round(mean(s.rewards[0:19]), 2)} -> late {round(mean(s.rewards[280:299]), 2)}")

state = env.reset()
steps = 0
done = false
while done == false and steps < 20
    action = q.predict(state)
    result = env.step(state, action)
    state = result.next_state
    steps = steps + 1
    done = result.done
end while
print("greedy policy reached the goal in {steps} steps")
```

### Your own environment, and neural-network agents

An environment is two functions: one returns a starting state, the other takes
a state and an action and returns `(next_state, reward, done)`. A state is a
number or a vector; pass `observe=` (a function from state to vector) for
anything else. `q_learning` and `sarsa` also accept such an environment when it
has `states=` (the number of whole-number states).

| Function | Signature | Description |
|---|---|---|
| `rl_env` | `rl_env(reset, step, actions=, [states=], [observe=])` | Builds an environment from your functions `reset()` and `step(state, action)`, with `actions` possible actions. `env.reset()` and `env.step(state, action)` work as on the gridworld. *(Added in v0.4.31)* |
| `dqn` | `dqn(env, [episodes=300], [net=], [gamma=0.99], [lr=0.001], [epsilon=1], [epsilon_end=0.05], [explore=0.5], [batch_size=64], [buffer=20000], [warmup=500], [train_every=1], [target_every=250], [double=true], [hidden=64], [max_steps=500], [optimizer=], [stop_at=], [keep_best=true], [verbose=false], [seed=])` | Deep Q-network: replayed past steps, a target network and double Q-learning. Exploration falls from `epsilon` to `epsilon_end` over the first `explore` share of the episodes. `net=` replaces the default two-hidden-layer network with your own `sequential` model that has one output per action. Returns an agent with `.net`, `.rewards`, `.lengths` and `.predict(state)`. *(Added in v0.4.31)* |
| `ppo` | `ppo(env, [episodes=500], [net=], [value_net=], [gamma=0.99], [lambda=0.95], [lr=0.003], [clip=0.2], [entropy=0.01], [passes=8], [horizon=1024], [batch_size=64], [hidden=64], [max_steps=500], [optimizer=], [stop_at=], [keep_best=true], [verbose=false], [seed=])` | Proximal policy optimisation: learns the action probabilities and a value network, in rounds of at least `horizon` steps. `stop_at=` ends training once the last 20 episodes average that reward. Same agent fields as `dqn`, plus `.value_net`. *(Added in v0.4.31)* |
| `reinforce` | `reinforce(env, [episodes=500], [net=], [value_net=], [gamma=0.99], [lambda=1], [lr=0.01], [entropy=0.01], [horizon=512], [hidden=64], [max_steps=500], [optimizer=], [stop_at=], [keep_best=true], [verbose=false], [seed=])` | The plain policy gradient with a value-network baseline: one update per round, no clipping. Simpler than `ppo` and usually slower to learn. *(Added in v0.4.31)* |
| `rl_evaluate` | `rl_evaluate(env, policy, [episodes=10], [max_steps=500], [seed=])` | Plays without exploring or learning. `policy` is a trained agent, a `q_learning`/`sarsa` result, or your own function of the state. Returns `mean`, `rewards` and `lengths`. *(Added in v0.4.31)* |

`optimizer=` takes `lion(...)`, `muon(...)` and the other optimizers above (their own
learning rate applies); the default is Adam at `lr=`. `keep_best` returns the weights from the best 20-episode stretch of training
rather than the last ones. Training is random: if an agent does not learn, try
another `seed=` or more episodes.

## Estimation: Kalman, EKF, UKF, particle filters

The whole family goes through three verbs — `predict`, `update`,
`estimate` — dispatching on the state's `.kind` and, within `"kalman"`, on
whether the second argument is a matrix (linear) or a function name
(nonlinear, `method="ekf"` by default or `"ukf"`). Each call returns a
**new** state; nothing is mutated.

| Function | Signature | Description |
|---|---|---|
| `kalman_init` | `kalman_init(x0, P0)` | Initial linear-Kalman state: `x0` a length-`D` initial state estimate vector, `P0` a `(D, D)` initial covariance matrix. Returns a `kind="kalman"` state Record with fields `x` (length-`D`) and `P` (`(D, D)`). No control input. |
| `particle_filter_init` | `particle_filter_init(x0, n, [spread=1.0], [seed=])` | Generic particle filter state: `x0` a length-`D` centre vector, `n` (integer) the particle count scattered around it with spread `spread` (a number, default 1.0), and an optional integer `seed=`. Returns a `kind="particle_filter"` state Record with `(n, D)` `particles` and a length-`n` uniform `weights` vector; you supply the transition and likelihood functions by name on `predict`/`update`. |
| `particle_filter` | `particle_filter(n_particles, initial_state, [process_noise=0.05], [obs_noise=1.0], [spread=1.0], [seed=])` | The specialized constant-velocity tracker: `n_particles` (integer), `initial_state` (a length-`D` position/velocity vector), `process_noise`/`obs_noise` (numbers, the built-in noise levels — no `Q`/`R` argument needed at `predict`/`update` time), `spread` (number, initial scatter), and an optional integer `seed=`. Returns a `kind="particle_tracker"` state Record whose predict step is a single matmul across all particles, so it can go to the GPU. |
| `predict` (linear) | `state.predict(F, Q)` | On a `kind="kalman"` state, `F` a `(D, D)` transition matrix and `Q` a `(D, D)` process-noise covariance. Computes `x' = F·x`, `P' = F·P·Fᵀ + Q`. Returns a new state Record. |
| `predict` (EKF/UKF) | `state.predict("process_fn", Q, [jac=], [method=])` | On a `kind="kalman"` state, `"process_fn"` a string naming an in-scope function `(x) -> x'`, `Q` a `(D, D)` process-noise covariance, `jac=` an optional string naming the process function's Jacobian `(x) -> (D, D)` matrix (EKF only), and `method=` `"ekf"` (default) or `"ukf"`. The function itself is evaluated exactly; only the covariance propagation linearizes for EKF. `"ukf"` pushes sigma points through instead and rejects `jac=` outright, since a UKF has no Jacobian to take. Returns a new state Record. |
| `predict` (particle) | `state.predict("process_fn")` | On a `kind="particle_filter"` state, `"process_fn"` a string naming an in-scope function `(particle) -> particle'` applied to every one of the `n` particles; the function is expected to inject its own noise — there is no `Q` argument here. Returns a new state Record with updated `particles`. |
| `predict`/`move` (tracker) | `state.predict(dt)` / `state.move(dt)` | On a `kind="particle_tracker"` state, `dt` a number (the timestep). Advances every particle by one constant-velocity step (one matmul across all of them) then adds process noise scaled by `dt`. `move` is an alias for the same call — it exists because for this state a "predict" really is a concrete motion update. Returns a new state Record. |
| `move` | `state.move(dt)` | Exactly `predict(dt)` on a `kind="particle_tracker"` state — the row above — under a verb that says what the step is: for this filter the predict step really is a concrete constant-velocity motion update, not the estimation family's generic `predict(transition, Q)`. `dt` is a number, the timestep. Calling it on any other kind of state errors rather than silently falling back to `predict`. Returns a new `kind="particle_tracker"` state Record; the original `state` is left untouched. |
| `update` (linear) | `state.update(H, z, R)` | On a `kind="kalman"` state, `H` a `(M, D)` observation matrix, `z` a length-`M` measurement vector, `R` an `(M, M)` measurement-noise covariance. Applies the standard Kalman gain, state, and covariance correction. Returns a new state Record. |
| `update` (EKF/UKF) | `state.update("obs_fn", z, R, [jac=], [method=])` | On a `kind="kalman"` state, `"obs_fn"` a string naming an in-scope observation function `(x) -> z`, `z` a length-`M` measurement vector, `R` an `(M, M)` measurement-noise covariance, `jac=`/`method=` the same EKF/UKF choice `predict` takes, applied here to the observation model instead. Returns a new state Record. |
| `update` (particle) | `state.update("likelihood_fn", z, [resample_threshold=0.5], [seed=])` | On a `kind="particle_filter"` state, `"likelihood_fn"` a string naming an in-scope function `(particle, z) -> weight`, `z` the measurement (shape matching what `likelihood_fn` expects), `resample_threshold` a number in `(0, 1]` (fraction of `n` below which resampling triggers, default 0.5), and an optional integer `seed=`. Reweights every particle, renormalizes, and resamples once the effective sample size falls below the threshold. Returns a new state Record with `neff` (a number) and `resampled` (a boolean) added. |
| `update` (tracker) | `state.update(observation, [resample_threshold=0.5], [seed=])` | On a `kind="particle_tracker"` state, `observation` a position-only measurement (velocity is unobserved), using the `obs_noise` stored on the state rather than a fresh `R` argument; `resample_threshold`/`seed=` as above. Returns a new state Record. |
| `estimate` | `state.estimate()` | Reads a point estimate off any estimation-family state with no arguments. Returns the particle weighted-mean vector (length-`D`) for a particle filter/tracker, or a Kalman/EKF/UKF state's `x` vector directly. |

Two things that cost time if you meet them the hard way. **`as matrix(r, c)`
fills column by column**, so `[1, 0, 1, 1] as matrix(2, 2)` is the matrix
whose first row is `1 1` — write the transition down and then read it back
before trusting it. And `jac=` with `method="ukf"` is a rejected error
rather than a silently ignored argument, because a UKF has no Jacobian to
take.

The example below is the linear case — the one every other variant in the
table above specializes: a constant-velocity `[position, velocity]` state
tracked from noisy position-only measurements. Each loop iteration calls
`predict` then `update` and keeps the new state, exactly the "returns a
new state, nothing is mutated" contract every estimation function in this
section follows; `rmse` at the end compares the raw noisy measurements
against the filtered estimate, so you can see the filter is actually doing
something rather than just running:

```qu
truth = zeros(60)
meas = zeros(60)
for t = 0 to 59
    truth[t] = 0.5 * t
    meas[t] = truth[t] + randn() * 2
end for

F = [1, 0, 1, 1] as matrix(2, 2)     # column-major: rows are [1, 1] and [0, 1]
Q = [0.01, 0, 0, 0.01] as matrix(2, 2)
H = [1, 0] as matrix(1, 2)
R = [4] as matrix(1, 1)

s = kalman_init([0, 0], [10, 0, 0, 10] as matrix(2, 2))
est = zeros(60)
for t = 0 to 59
    s = s.predict(F, Q)
    s = s.update(H, [meas[t]], R)
    est[t] = s.estimate()[0]
end for

print("measurement error: {round(rmse(truth, meas), 3)}")
print("filtered error:    {round(rmse(truth, est), 3)}")
scatter(0 to 59, meas, color = "#94a3b8", label = "measured")
plot(0 to 59, truth, color = "#0f172a", label = "truth")
plot(0 to 59, est, color = "#e11d48", width = 2, label = "Kalman")
legend()
title("constant-velocity Kalman filter")
```

## Markov chains and hidden Markov models

Their own verbs — `simulate`/`stationary`, `forward`/`viterbi` — because
neither model has an `X` to predict from.

| Function | Signature | Description |
|---|---|---|
| `markov_chain` | `markov_chain(P, [initial_state=0])` | Builds a discrete Markov chain from an `(S, S)` row-stochastic transition matrix `P` (every row must sum to 1 — rows that don't are rejected outright, never quietly renormalized) and an integer `initial_state` (default 0, a state index in `0..S-1`). Returns a `kind="markov_chain"` Record with field `transition` (the `(S, S)` matrix `P` itself) and methods `.simulate`/`.stationary`. |
| `simulate` | `chain.simulate(n_steps, [seed=])` | Draws one random trajectory from a `markov_chain` `chain`, starting at its `initial_state`, for an integer `n_steps` transitions (with an optional integer `seed=`). Returns a length-`n_steps + 1` vector of integer state indices. |
| `stationary` | `chain.stationary()` | Computes the long-run state distribution of a `markov_chain` `chain` by power iteration; converges for any irreducible, aperiodic chain. Returns a length-`S` probability vector. |
| *(n-step)* | `chain.transition ^ n` | The `n`-step transition matrix needs no dedicated builtin — `^` is already matrix power, so raising `chain.transition` (an `(S, S)` matrix) to an integer `n` gives the `(S, S)` matrix of `n`-step transition probabilities directly. |
| `hmm` | `hmm(transition, emission, initial)` | Builds a discrete hidden Markov model from an `(S, S)` row-stochastic hidden-state transition matrix `transition`, an `(S, O)` row-stochastic emission matrix `emission` (`O` the number of observable symbols), and a length-`S` initial-state distribution `initial`. Returns a `kind="hmm"` Record with methods `.forward`/`.viterbi`. Parameter fitting (Baum-Welch) is **not** implemented — the transition/emission matrices must already be known. |
| `forward` | `hmm.forward(obs)` | Runs the forward algorithm on an `hmm` model `hmm` for a length-`T` integer observation-symbol sequence `obs` (each entry a 0-based column index into `emission`). Returns a single number: the total probability of that observation sequence, summed over every possible hidden-state path. |
| `viterbi` | `hmm.viterbi(obs)` | Runs the Viterbi algorithm on an `hmm` model `hmm` for a length-`T` integer observation sequence `obs` (same encoding as `forward`). Returns a length-`T` vector of integer hidden-state indices: the single most likely path, not a distribution over paths. |

The example below covers both models. First, a two-state weather chain:
`stationary` gives the long-run fraction of time in each state, and
`chain.transition ^ 3` shows the 3-step transition probabilities computed
with plain matrix power, no dedicated builtin needed. Second, a classic
two-state HMM (healthy/sick, observing normal/cold/dizzy symptoms):
`forward` totals the probability of one specific three-day observation
sequence over every possible hidden-health-state path, and `viterbi`
picks out the single most likely path instead.

```qu
P = [0.9, 0.5, 0.1, 0.5] as matrix(2, 2)   # column-major: rows [0.9 0.1], [0.5 0.5]
chain = markov_chain(P, 0)
print("stationary: {round(chain.stationary(), 4)}")
print("3-step:     {round(chain.transition ^ 3, 4)}")

trans = [0.7, 0.4, 0.3, 0.6] as matrix(2, 2)
emit  = [0.5, 0.1, 0.4, 0.3, 0.1, 0.6] as matrix(2, 3)
h = hmm(trans, emit, [0.6, 0.4])
print("P(normal, cold, dizzy) = {round(h.forward([0, 1, 2]), 5)}")
print("most likely path       = {h.viterbi([0, 1, 2])}")
```

## Computational geometry

| Function | Signature | Description |
|---|---|---|
| `voronoi` | `voronoi(points)` | Computes the Voronoi diagram of an `(N, 2)` point matrix `points`, built on a real Delaunay triangulation. Returns a Record with fields `points` (the input `(N, 2)` matrix, unchanged), `cells` (a length-`N` list, one entry per input point, each a list of `(x, y)` vertex coordinates outlining that point's Voronoi cell), and `bounded` (a length-`N` vector of 0/1 flags, one per point). |

A cell that reaches infinity has no finite vertex list to give you, so
`cells` is empty or partial there and `bounded` is `0`. On a small point
set that is most of them. The example below computes the Voronoi diagram
of a perfect square's four corners — every corner cell is unbounded,
because with only four points there is nothing to close any of them off —
and prints the one interior vertex that does show up: the square's centre,
shared by all four unbounded cells.

```qu
pts = [0, 2, 0, 2, 0, 0, 2, 2] as matrix(4, 2)   # the corners of a square
v = voronoi(pts)
print("bounded: {v.bounded}")      # every corner cell is unbounded
print("cell 0:  {v.cells[0]}")     # the one finite vertex: the centre
```

## Feature scaling

`fit_scaler` with `.transform`/`.inverse_transform` is the fit-once path —
fit on training data, apply unchanged to a test set. The four one-shot
verbs fit and apply in the same call, with nothing kept. All of them work
column-wise on a matrix, whole on a vector, and per numeric column on a
table.

| Function | Signature | Description |
|---|---|---|
| `normalize` | `normalize(X)` | Min-max scaling of `X` (a vector, an `N`-row/`D`-column matrix scaled column-wise, or a table scaled per numeric column) to `[0, 1]`: `(x - min) / (max - min)`. Returns a value the same shape as `X`. |
| `standardize` | `standardize(X)` | z-score scaling of `X` (vector, matrix column-wise, or table per numeric column): `(x - mean) / std`. Returns a value the same shape as `X`, mean 0 and unit variance per column/vector. |
| `robust_scale` | `robust_scale(X)` | Outlier-resistant scaling of `X` (vector, matrix column-wise, or table per numeric column): `(x - median) / IQR`. Neither the median nor the interquartile range moves much when one extreme value arrives, unlike `standardize`'s mean/std. Returns a value the same shape as `X`. |
| `quantile_normalize` | `quantile_normalize(X)` | Rank-based scaling of `X` (vector, matrix column-wise, or table per numeric column): each value is replaced by its rank against its own column, rescaled uniform onto `[0, 1]`. Returns a value the same shape as `X`; tied input values land on the same output rank. |
| `fit_scaler` | `fit_scaler(X, [method=])` | Fits and stores scaling parameters from an `N`-row, `D`-column matrix (or vector, or table) `X`, for reuse on new data — the fit-once path, as opposed to the four one-shot verbs above. `method` is a string, one of `"standard"`, `"minmax"`, `"robust"`, `"quantile"` (default `"standard"`). Returns a fitted scaler Record carrying the per-column parameters (e.g. `mean`/`std` for `"standard"`) plus `.transform`/`.inverse_transform`. |
| `transform` | `scaler.transform(newX)` or `model.transform(Xnew)` | Applies a fitted scaler Record `scaler`'s stored parameters to a new matrix/vector/table `newX` with the same columns it was fitted on. Never refits, even if `newX`'s own statistics differ. Returns a value the same shape as `newX`. For an `lda`, `pls` or `ica` model, `model.transform(Xnew)` projects `Xnew` onto the model's discriminant axes, X-scores or independent sources instead. |
| `inverse_transform` | `scaler.inverse_transform(newX)` | Undoes a fitted scaler Record `scaler`'s transform on an already-scaled matrix/vector/table `newX`, returning it to the original units. Returns a value the same shape as `newX`; a table is read by the names of the columns that the scaler learned from, and a missing one is an error (*Changed in v0.4.53*); lossy for a `"quantile"`-method scaler when the originally-fitted data had ties. |

One outlier is enough to show why the choice matters. `normalize` and
`standardize` are the two everyday defaults — min-max to a fixed range, or
z-score to mean 0 and unit variance — but both let a single extreme value
dominate the whole scale, which is exactly what the example below shows by
comparing `standardize` against the outlier-resistant `robust_scale` on
the same eight numbers:

```qu
raw = [2, 4, 4, 4, 5, 5, 7, 900]
print("standardize:  {round(standardize(raw), 2)}")
print("robust_scale: {round(robust_scale(raw), 2)}")
```

`standardize` squeezes every real value into a band a hundredth of a unit
wide, because the outlier owns the standard deviation. `robust_scale`
leaves them spread out and lets the outlier be the outlier.

`quantile_normalize` throws away the values entirely and keeps only the
rank, so the outlier stops mattering at all:

```qu
print("quantile_normalize: {round(quantile_normalize(raw), 3)}")
```

The four tied `4`s and `5`s land on the same rank, which is why the
result has runs of equal values rather than eight evenly spaced ones.

#### Overloads: `standardize`

#### Case: vector

A plain `Vec` is standardized as a whole -- one mean, one std, across
every element.

```qu
sv = [2.0, 4.0, 6.0, 8.0]
print("standardize on a vector: {round(standardize(sv), 3)}")
```

#### Case: matrix

An `N`-row, `D`-column `Mat` is standardized column by column -- each
column gets its own mean and std, independent of the others.

```qu
sm = [1.0, 100.0; 2.0, 200.0; 3.0, 300.0]
print("standardize on a matrix, per column: {round(standardize(sm), 3)}")
```

#### Case: table

A table is standardized per numeric column, exactly like a matrix -- a
non-numeric column (a label, say) passes through untouched instead of
erroring.

```qu
st = table(a = [1.0, 2.0, 3.0], b = [10.0, 20.0, 30.0], label = ["x", "y", "z"])
print("standardize on a table, per numeric column (label untouched):")
print(standardize(st))
```

`normalize`, `robust_scale` and `quantile_normalize` all branch the same
three ways.

## Splitting and evaluation

| Function | Signature | Description |
|---|---|---|
| `train_test_split` | `train_test_split(X, y, [test_size=0.2], [seed=], [shuffle=true])` | Splits an `N`-row feature matrix `X` and a length-`N` target vector `y` into training and test sets, `X` and `y` permuted together by the same random order (unless `shuffle=false`). `test_size` is a number in `(0, 1)` giving the test fraction (default 0.2), and `seed=` an optional integer. Returns a Record with `X_train`, `X_test` (matrices), `y_train`, `y_test` (vectors). |
| `sequential_split` | `sequential_split(X, y, [test_size=0.2])` | The same shape as `train_test_split` on `X`/`y`/`test_size`, but never shuffles: the first rows become the training set, the last rows the test set, in their original order. Returns a Record with `X_train`, `X_test`, `y_train`, `y_test`. |
| `stratified_split` | `stratified_split(X, y, [test_size=0.2], [seed=])` | The same shape as `train_test_split` on `X`/`y`/`test_size`/`seed=`, but splits each class of `y` separately before combining, so a rare class keeps its proportion in both sets every time rather than only on average. Returns a Record with `X_train`, `X_test`, `y_train`, `y_test`. |
| `train_val_test_split` | `train_val_test_split(X, y, [val_size=0.2], [test_size=0.2], [seed=], [shuffle=true])` | Three-way split of `X`/`y` into training, validation, and test sets: `val_size`/`test_size` are numbers in `(0, 1)` (both default 0.2); `val_size` is rescaled against the remainder left after removing the test set, so the final validation share really is what you asked for rather than a share of a share. Returns a Record with `X_train`/`X_val`/`X_test` (matrices) and `y_train`/`y_val`/`y_test` (vectors). |
| `confusion_matrix` | `confusion_matrix(actual, predicted, [n_classes])` | Draws a confusion-matrix heatmap comparing a length-`N` vector of true labels `actual` against a length-`N` vector of predicted labels `predicted`, over an optional integer `n_classes` (inferred from the data if omitted). This is a plotting side effect, not a computed matrix handed back to the caller. Returns `Nothing`. |
| `kfold` | `kfold(n, [k=5], [seed=0], [group=])` | Splits the row positions 0 to `n - 1` into `k` random folds for cross validation and returns a list of records `{fold, train, test}` of positions. `n` is a count or a vector, whose length is used. Each row is in exactly one test set, and the same `seed` gives the same folds. `seed()` does not change the folds. With `group=` (one number per row) rows of one group stay in the same fold. Unlike `k_fold`, it returns positions, not copies of the data. |
| `split_time` | `split_time(n, horizon)` | A split that keeps the order, for time series: returns `{train, test}` with the last `horizon` positions as the test set and all earlier ones for training. `n` is a count or a vector; `horizon`, from 1 to `n - 1`, may be given as `horizon=` instead. |
| `r2` | `r2(actual, predicted)` | Coefficient of determination, `1 - sum of squared errors / sum of squared deviations of actual from its mean`. 1 is a perfect fit and it can be negative; it is not the squared correlation, which some programs call R². `r2([1,2,3], [3,2,1])` is -3. Constant `actual` or unequal lengths are errors. |
| `accuracy` | `accuracy(actual, predicted, [threshold=0.5])` | The fraction of predictions that are right. With true labels of only 0 and 1, a prediction other than 0 or 1 is a score and counts as 1 when it is at least `threshold`. With other labels the values are compared as they are and `threshold=` is an error. Labels are numbers or `bool`, not texts. A `NaN` is an error. |
| `roc_auc` | `roc_auc(actual, scores)` | Area under the ROC curve, from 0 to 1, computed from ranks: the chance that a positive case scores above a negative one, a tie counting one half. Labels must be 0 or 1 with both present. A `NaN` score is an error. |
| `brier` | `brier(actual, probabilities)` | Brier score of a two class forecast: the mean of `(probability of class 1 - label)^2`, 0 is best and 1 worst. The form that sums over both classes, used by some programs, is twice this. A label other than 0 and 1, and a probability outside 0 to 1, is an error. |
| `conformal` | `conformal(residuals, [level=0.95], [assume_exchangeable=false])` / `conformal(actual, predicted, ...)` | Half width `q` of a split conformal prediction interval `prediction ± q`, from errors on data that the model was not fitted on. `q` is the `k`-th smallest absolute residual with `k = ceil((n+1) * level)`, so 0.95 needs at least 19 residuals and too few is an error. Give `level` by name, since a second argument by place is read as the predictions. A `NaN` residual is an error. Residuals whose lag 1 autocorrelation is above 0.5 in size are refused unless `assume_exchangeable=true`. |
| `coverage` | `coverage(actual, lower, upper)` | The fraction of values with `lower <= actual <= upper`, both ends included, to check a stated interval. A `NaN` value counts as outside. The three are vectors of one length, and a lower bound above its upper bound is an error. |
| `residual_acf` | `residual_acf(residuals, [lag=1])` / `residual_acf(actual, predicted, [lag=])` | Autocorrelation of the residuals at `lag` samples: the sum of lagged products of the deviations from the mean over the sum of squared deviations. Constant residuals give 0. It needs at least `lag + 2` residuals. |
| `bootstrap_ci` | `bootstrap_ci(actual, predicted, [metric="r2"], [level=0.95], [n=2000], [seed=0])` | Percentile bootstrap interval of `"r2"`, `"rmse"` or `"mae"`, resampling the pairs `n` times (at least 100). Returns `{value, lo, hi, level, n}`: `value` is the metric on the data, and the returned `n` is the number of pairs, not of resamples. The same `seed` gives the same interval. |

`sequential_split` exists under its own name rather than as
`train_test_split(..., shuffle = false)` because shuffling time-ordered
rows before splitting leaks the future into training, and that bug is
invisible in the results — the model just looks good. The example below
runs all three split strategies plus the three-way split, printing the
row counts each one produces, then trains a quick classifier on the
stratified split and hands its predictions to `confusion_matrix` to draw:

```qu
seq = sequential_split(X, y, test_size = 0.2)
print("sequential_split train rows: {rows(seq.X_train)}")

strat = stratified_split(Xc, yc, test_size = 0.3, seed = 9)
print("stratified_split train rows: {rows(strat.X_train)}")

tvt = train_val_test_split(Xc, yc, val_size = 0.2, test_size = 0.2, seed = 9)
print("train/val/test rows: {rows(tvt.X_train)}, {rows(tvt.X_val)}, {rows(tvt.X_test)}")

m = knn_model(strat.X_train, strat.y_train, 5, kind = "classification")
confusion_matrix(strat.y_test, m.predict(strat.X_test), 2)
```

`confusion_matrix` draws its heatmap and returns nothing, which is why it
sits alone on its own line rather than feeding a `print`.

## Random distributions

The parameters come first and the size (`rows`, `cols`, both defaulting to
1) after. An explicit `seed=` gives a fresh reproducible stream; without
one, the shared stream advances.

| Function | Signature | Description |
|---|---|---|
| `rand` | `rand([rows], [cols], [seed=])` | Draws from the uniform distribution on `[0, 1)`. `rows`/`cols` are integers, both defaulting to 1, giving the output shape (a number if both are 1, otherwise a vector or `(rows, cols)` matrix); an optional integer `seed=` starts a fresh reproducible stream, otherwise the shared stream advances. Returns a scalar `Num` when `rows` and `cols` are both 1, a `Vec` when one of them is, and a `(rows, cols)` `Mat` otherwise. The shape may be a pair, `rand((2, 3))`, and a size of 0 gives an empty vector (*Changed in v0.4.52*; `rand(0)` was one number). The same goes for `uniform`, `normal`, `randi`, `poisson`, `exponential`, `binomial` and `chisquare`. |
| `randn` | `randn([rows], [cols], [seed=])` | Draws from the standard normal distribution (mean 0, std 1), same `rows`/`cols`/`seed=` shape as `rand`. Returns a number, vector, or `(rows, cols)` matrix. |
| `seed` | `seed(n)` | Reseeds the shared random stream with integer `n`, so subsequent calls to `rand`/`randn`/etc. without their own `seed=` become reproducible from this point on. Returns nothing. |
| `uniform` | `uniform(a, b, [rows], [cols], [seed=])` | Draws from the uniform distribution on `[a, b)`, two numbers `a < b`, with the same `rows`/`cols`/`seed=` shape as `rand`. Returns a number, vector, or `(rows, cols)` matrix. |
| `normal` | `normal(mu, sigma, [rows], [cols], [seed=])` | Draws from a Gaussian. `mu` (number) is the mean; `sigma` (number) is the standard deviation; `rows` and `cols` (numbers, optional) give the shape of the draw, one number for a vector and two for a matrix; `seed=` (number, optional) makes the draw repeatable. Returns a number, vector, or `(rows, cols)` matrix. |
| `randi` | `randi(lo, hi, [rows], [cols], [seed=])` | Draws random integers. `lo` (number) is the smallest value that can come out; `hi` (number) is the largest, **inclusive at both ends** (MATLAB's convention, not NumPy's half-open one, so `randi(1, 6)` really can return `6`); `rows` and `cols` (numbers, optional) give the shape of the draw, one number for a vector and two for a matrix; `seed=` (number, optional) makes the draw repeatable. Returns a number, vector, or `(rows, cols)` matrix. **v0.4.21:** a range with `lo > hi` is an error. `randi(10, 5)` used to return the number 10 (MATLAB users read it as five integers up to 10); it now stops and names the spelling: `randi(1, 10, 5)`. `randi(6)` (one argument) likewise points to `randi(1, 6)`. |
| `randperm` <br> *Added in v0.4.52* | `randperm(n, [k], [seed=])` | The numbers 0 to `n-1` in random order, or `k` of them. They are positions: `p = randperm(nrow(X))`, then `X[p, :]` and `y[p]` shuffle the rows of a data set together with its labels. |
| `shuffle` <br> *Added in v0.4.52* | `shuffle(x, [seed=])` | The elements of a vector or a list in random order, as a new one. |
| `choice` <br> *Added in v0.4.52* | `choice(x, [k], [replace=true], [p=], [seed=])` | One element of `x` by chance, or `k` of them. `replace=false` takes no element twice. `p=` gives each element a weight. `choice(n)` chooses from 0 to `n-1`. |
| `poisson` | `poisson(lambda, [rows], [cols], [seed=])` | Exact Poisson draws. `lambda` (a positive number) is the rate, which is also the mean and the variance of the result; `rows` and `cols` (numbers, optional) give the shape of the draw, one number for a vector and two for a matrix; `seed=` (number, optional) makes the draw repeatable. Slow, not wrong, for very large `lambda`. Returns a number, vector, or `(rows, cols)` matrix of non-negative integers. |
| `exponential` | `exponential(rate, [rows], [cols], [seed=])` | Exponential draws. `rate` (a positive number) is the **rate**, not the scale: the mean is `1/rate`, and NumPy instead takes `scale = 1/rate` directly, so a value copied from NumPy needs inverting; `rows` and `cols` (numbers, optional) give the shape of the draw, one number for a vector and two for a matrix; `seed=` (number, optional) makes the draw repeatable.  Returns a number, vector, or `(rows, cols)` matrix. |
| `binomial` | `binomial(n_trials, p, [rows], [cols], [seed=])` | Exact binomial draws. `n_trials` (a positive integer) is how many trials each draw counts successes over; `p` (a number in `[0, 1]`) is the success probability of one trial; `rows` and `cols` (numbers, optional) give the shape of the draw, one number for a vector and two for a matrix; `seed=` (number, optional) makes the draw repeatable. Returns a number, vector, or `(rows, cols)` matrix of non-negative integers. |
| `chisquare` | `chisquare(k, [rows], [cols], [seed=])` | Draws from the chi-square distribution with `k` degrees of freedom (a positive integer), same `rows`/`cols`/`seed=` shape as `rand`. Returns a number, vector, or `(rows, cols)` matrix. |
| `chi2pdf` | `chi2pdf(x, k)` | Chi-square probability density at `x` (a number or vector, elementwise) with `k` degrees of freedom (a positive number), computed in log space so it survives modest `k` without overflowing. Returns a number or vector the same shape as `x`. |
| `chi2cdf` | `chi2cdf(x, k)` | Chi-square cumulative distribution `P(X <= x)` at `x` (a number or vector, elementwise) with `k` degrees of freedom. Returns a number or vector in `[0, 1]`, the same shape as `x`. |
| `normpdf` | `normpdf(x, [mu=0], [sigma=1])` | Gaussian probability density at `x` (a number or vector, elementwise) with mean `mu` (default 0) and standard deviation `sigma` (default 1). Returns a number or vector the same shape as `x`. |
| `normcdf` | `normcdf(x, [mu=0], [sigma=1])` | Normal cumulative distribution `P(X <= x)` at `x` (a number, vector or matrix, elementwise), mean `mu`, standard deviation `sigma` (positive). Computed through `erfc`, so the far lower tail keeps its relative precision. Returns values in `[0, 1]`, the same shape as `x`. Added in v0.4.3. |
| `norminv` | `norminv(p, [mu=0], [sigma=1])` | Inverse of `normcdf`: the `x` with `normcdf(x) = p`, for probabilities `p` in `[0, 1]` (anything outside is an error, not NaN); `p = 0`/`1` give `-inf`/`inf`. `norminv(0.975)` is the familiar 1.96. Returns the same shape as `p`. Added in v0.4.3. |
| `tcdf` | `tcdf(t, nu)` | Student t cumulative distribution at `t` with `nu` (positive, need not be an integer) degrees of freedom. Returns values in `[0, 1]`, the same shape as `t`. Added in v0.4.3. |
| `tinv` | `tinv(p, nu)` | Inverse of `tcdf` -- the t critical value: `tinv(0.975, 10)` is 2.228. `p` in `[0, 1]`. Returns the same shape as `p`. Added in v0.4.3. |
| `tpdf` | `tpdf(t, nu)` | Student t probability density at `t` with `nu` degrees of freedom. Returns the same shape as `t`. Added in v0.4.3. |
| `chi2inv` | `chi2inv(p, k)` | Inverse of `chi2cdf`: the chi-square critical value with `k` degrees of freedom, `chi2inv(0.95, 1)` = 3.841. `p` in `[0, 1]`; `p = 1` gives `inf`. Returns the same shape as `p`. Added in v0.4.3. |
| `fcdf` | `fcdf(x, d1, d2)` | F cumulative distribution at `x` with `d1` (numerator) and `d2` (denominator) degrees of freedom. Returns values in `[0, 1]`, the same shape as `x`. Added in v0.4.3. |
| `finv` | `finv(p, d1, d2)` | Inverse of `fcdf` -- the F critical value: `finv(0.95, 5, 10)` = 3.326. Returns the same shape as `p`. Added in v0.4.3. |
| `fpdf` | `fpdf(x, d1, d2)` | F probability density. Returns the same shape as `x`. Added in v0.4.3. |
| `gamcdf` | `gamcdf(x, a, [b=1])` | Gamma cumulative distribution with shape `a` and **scale** `b` (mean `a*b`) -- MATLAB's parameterisation, not a rate. Returns the same shape as `x`. Added in v0.4.3. |
| `gaminv` | `gaminv(p, a, [b=1])` | Inverse of `gamcdf`, same shape/scale parameters. Returns the same shape as `p`. Added in v0.4.3. |
| `gampdf` | `gampdf(x, a, [b=1])` | Gamma probability density, shape `a`, scale `b`. Returns the same shape as `x`. Added in v0.4.3. |
| `betacdf` | `betacdf(x, a, b)` | Beta cumulative distribution on `[0, 1]` -- the regularized incomplete beta function `I_x(a, b)`. Returns the same shape as `x`. Added in v0.4.3. |
| `betainv` | `betainv(p, a, b)` | Inverse of `betacdf`. Returns the same shape as `p`, in `[0, 1]`. Added in v0.4.3. |
| `betapdf` | `betapdf(x, a, b)` | Beta probability density. Returns the same shape as `x`. Added in v0.4.3. |
| `expcdf` | `expcdf(x, [mu=1])` | Exponential cumulative distribution with **mean** `mu` (MATLAB's convention; note `exponential(rate)` draws take a rate). Returns the same shape as `x`. Added in v0.4.3. |
| `expinv` | `expinv(p, [mu=1])` | Inverse of `expcdf`, `-mu * log(1 - p)`. Returns the same shape as `p`. Added in v0.4.3. |
| `exppdf` | `exppdf(x, [mu=1])` | Exponential probability density with mean `mu`. Returns the same shape as `x`. Added in v0.4.3. |
| `mvnpdf` | `mvnpdf(x, mu, Sigma)` | Multivariate Gaussian density at a length-`D` point `x`, with a length-`D` mean vector `mu` and a `(D, D)` covariance matrix `Sigma`, evaluated through `Sigma`'s Cholesky factor rather than an explicit matrix inverse (faster, and numerically stabler for a near-singular covariance). Returns a single number. |
| `random_walk` | `random_walk(n_steps, [drift=0], [volatility=1], [seed=])` | Generates a discretized Wiener-process path: `n_steps` (a positive integer) increments, each drawn `~ Normal(drift, volatility)`, cumulatively summed, with an optional integer `seed=`. Returns a length-`n_steps + 1` vector starting at 0, where `Var(x[n]) = n * volatility^2`. |

The first example draws 4000 samples from a Gaussian with a known mean and
standard deviation, confirms the sample statistics land close to the
parameters that generated them, and plots the resulting histogram:

```qu
draws = normal(10, 2, 4000, seed = 77)
print("mean {round(mean(draws), 3)}, std {round(std(draws), 3)}")
hist(draws, bins = 40, color = "#4169e1")
title("normal(mu = 10, sigma = 2), 4000 draws")
xlabel("value")
```

`rand` and `seed` are the plain uniform stream and its reset — reseeding
with `seed(42)` fixes what every later unseeded call draws, while an
explicit `seed=` on a single call always wins over whatever the shared
stream is doing. `chi2pdf` and `normpdf` are densities rather than draws:
they take a point and return how likely it is, with no randomness
involved at all. `random_walk` is a cumulative path, not an independent
sample each step, so its last value is the sum of every increment before
it:

```qu
seed(42)                             # reseed the shared stream
u = rand(3, seed = 1)                # an explicit seed still wins
print("rand draws: {round(u, 3)}")
print("chi2pdf(2, 3):  {round(chi2pdf(2, 3), 4)}")
print("normpdf(0):     {round(normpdf(0), 4)}")

walk = random_walk(20, drift = 0.1, volatility = 1.0, seed = 3)
print("random walk, last value: {round(walk[19], 3)}")
```

## Distribution families

Every family on the usual distribution-relationships chart has the same
five operations under MATLAB's names: `<fam>pdf` (for a discrete family,
the probability mass), `<fam>cdf`, `<fam>inv`, `<fam>rnd` and `<fam>stat`,
plus `<fam>fit` for the maximum-likelihood fits. `pdf`/`cdf`/`inv`
broadcast over a vector or matrix first argument; the parameters are
numbers. A parameter outside its range, or a probability outside
`[0, 1]`, is an error that names it, not a NaN. (`normpdf`, `normcdf`,
`norminv`, `tcdf`/`tinv`/`tpdf`, `chi2pdf`/`chi2cdf`/`chi2inv`,
`fcdf`/`finv`/`fpdf`, `gam*`, `beta*` and `exp*` are listed under
*Random distributions* above.)

| Family | Prefix | Parameters | Support |
|---|---|---|---|
| Continuous uniform | `unif` | `a`, `b` (default 0, 1) | `[a, b]` |
| Discrete uniform | `unid` | `N` | `1..N` |
| Bernoulli | `bern` | `p` | `0, 1` |
| Binomial | `bino` | `n` trials, `p` | `0..n` |
| Geometric | `geo` | `p` | failures before the first success, `0, 1, ...` |
| Negative binomial | `nbin` | `r` successes, `p` | failures before the `r`-th success |
| Poisson | `poiss` | `lambda` | `0, 1, ...` |
| Hypergeometric | `hyge` | population `M`, successes in it `K`, draws `N` | `max(0, N+K-M)..min(K, N)` |
| Normal | `norm` | `mu`, `sigma` (default 0, 1) | all reals |
| Log-normal | `logn` | `mu`, `sigma` of `log(x)` (default 0, 1) | `x > 0` |
| Exponential | `exp` | mean `mu` (default 1) | `x >= 0` |
| Weibull | `wbl` | scale `a`, shape `b` (default 1, 1) | `x >= 0` |
| Gamma | `gam` | shape `a`, **scale** `b` (default 1) | `x >= 0` |
| Beta | `beta` | `a`, `b` | `[0, 1]` |
| Chi-square | `chi2` | `k` | `x >= 0` |
| Student t | `t` | `nu` | all reals |
| F | `f` | `d1`, `d2` | `x >= 0` |

Two spellings are MATLAB's own irregular ones: `poisstat` (not
`poissstat`) and `unifit` (not `uniffit`). The `*stat` and `*fit` results
use Qu's named-field protocol -- `normstat(1, 2).var`, `gamfit(x).a` --
rather than multiple return values.

**Accuracy.** The binomial, Poisson, negative binomial and hypergeometric
masses use Loader's saddle-point algorithm (as R and SciPy do), so they
keep full precision where a difference of `lgamma` values would lose a
dozen digits (`binopdf(10, 1000, 0.01)`, `poisspdf(519, 500)`); their CDFs
take the incomplete-beta/gamma prefactor from that same mass. Checked
against SciPy and 50-digit mpmath across tails and parameter ranges: the
worst relative error is a few units in the last place. The samplers
invert the CDF exactly for the discrete families (walking from the mode,
or a table built once per call for a wide distribution), and use
Marsaglia-Tsang for the gamma family; 200,000-draw checks of every
sampler's mean, variance and CDF agree with theory.

| Function | Signature | Description |
|---|---|---|
| `unifpdf` | `unifpdf(x, a, b)` | Probability density of the continuous uniform distribution at `x` (a number, vector or matrix, elementwise). Support: `[a, b]`. Returns the same shape as `x`. Added in v0.4.4. |
| `unifcdf` | `unifcdf(x, a, b)` | Cumulative continuous uniform distribution `P(X <= x)`. Returns values in `[0, 1]`, the same shape as `x`. Added in v0.4.4. |
| `unifinv` | `unifinv(p, a, b)` | Inverse of `unifcdf`: the `x` with `unifcdf(x) = p`, for `p` in `[0, 1]` (outside is an error). Returns the same shape as `p`. Added in v0.4.4. |
| `unidpdf` | `unidpdf(k, N)` | Probability mass of the discrete uniform distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k`. Support: `1, 2, ..., N`. Returns the same shape as `k`. Added in v0.4.4. |
| `unidcdf` | `unidcdf(k, N)` | Cumulative discrete uniform distribution `P(X <= k)`, a step function of `floor(k)`. Returns values in `[0, 1]`, the same shape as `k`. Added in v0.4.4. |
| `unidinv` | `unidinv(p, N)` | Inverse of `unidcdf`: the smallest support point whose CDF reaches `p` (so `unidinv(unidcdf(k, ...), ...)` is `k`), for `p` in `[0, 1]` (outside is an error). Returns the same shape as `p`. Added in v0.4.4. |
| `bernpdf` | `bernpdf(k, p)` | Probability mass of the Bernoulli distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k`. Support: `0, 1`. Returns the same shape as `k`. Added in v0.4.4. |
| `berncdf` | `berncdf(k, p)` | Cumulative Bernoulli distribution `P(X <= k)`, a step function of `floor(k)`. Returns values in `[0, 1]`, the same shape as `k`. Added in v0.4.4. |
| `berninv` | `berninv(q, p)` | Inverse of `berncdf`: the smallest support point whose CDF reaches `q` (so `berninv(berncdf(k, ...), ...)` is `k`), for `q` in `[0, 1]` (outside is an error). Returns the same shape as `q`. Added in v0.4.4. |
| `binopdf` | `binopdf(k, n, p)` | Probability mass of the binomial distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k`. Support: `0..n` successes in `n` trials. Returns the same shape as `k`. Added in v0.4.4. |
| `binocdf` | `binocdf(k, n, p)` | Cumulative binomial distribution `P(X <= k)`, a step function of `floor(k)`. Returns values in `[0, 1]`, the same shape as `k`. Added in v0.4.4. |
| `binoinv` | `binoinv(q, n, p)` | Inverse of `binocdf`: the smallest support point whose CDF reaches `q` (so `binoinv(binocdf(k, ...), ...)` is `k`), for `q` in `[0, 1]` (outside is an error). Returns the same shape as `q`. Added in v0.4.4. |
| `geopdf` | `geopdf(k, p)` | Probability mass of the geometric distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k`. Support: `0, 1, 2, ...` failures before the first success. Returns the same shape as `k`. Added in v0.4.4. |
| `geocdf` | `geocdf(k, p)` | Cumulative geometric distribution `P(X <= k)`, a step function of `floor(k)`. Returns values in `[0, 1]`, the same shape as `k`. Added in v0.4.4. |
| `geoinv` | `geoinv(q, p)` | Inverse of `geocdf`: the smallest support point whose CDF reaches `q` (so `geoinv(geocdf(k, ...), ...)` is `k`), for `q` in `[0, 1]` (outside is an error). Returns the same shape as `q`. Added in v0.4.4. |
| `nbinpdf` | `nbinpdf(k, r, p)` | Probability mass of the negative binomial distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k`. Support: `0, 1, 2, ...` failures before the `r`-th success (`r > 0` need not be whole). Returns the same shape as `k`. Added in v0.4.4. |
| `nbincdf` | `nbincdf(k, r, p)` | Cumulative negative binomial distribution `P(X <= k)`, a step function of `floor(k)`. Returns values in `[0, 1]`, the same shape as `k`. Added in v0.4.4. |
| `nbininv` | `nbininv(q, r, p)` | Inverse of `nbincdf`: the smallest support point whose CDF reaches `q` (so `nbininv(nbincdf(k, ...), ...)` is `k`), for `q` in `[0, 1]` (outside is an error). Returns the same shape as `q`. Added in v0.4.4. |
| `poisspdf` | `poisspdf(k, lambda)` | Probability mass of the Poisson distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k`. Support: `0, 1, 2, ...`. Returns the same shape as `k`. Added in v0.4.4. |
| `poisscdf` | `poisscdf(k, lambda)` | Cumulative Poisson distribution `P(X <= k)`, a step function of `floor(k)`. Returns values in `[0, 1]`, the same shape as `k`. Added in v0.4.4. |
| `poissinv` | `poissinv(p, lambda)` | Inverse of `poisscdf`: the smallest support point whose CDF reaches `p` (so `poissinv(poisscdf(k, ...), ...)` is `k`), for `p` in `[0, 1]` (outside is an error). Returns the same shape as `p`. Added in v0.4.4. |
| `hygepdf` | `hygepdf(k, M, K, N)` | Probability mass of the hypergeometric distribution at `k` (a number, vector or matrix, elementwise); zero at a non-integer or out-of-support `k`. Support: successes in `N` draws without replacement from `M` items, `K` of them successes. Returns the same shape as `k`. Added in v0.4.4. |
| `hygecdf` | `hygecdf(k, M, K, N)` | Cumulative hypergeometric distribution `P(X <= k)`, a step function of `floor(k)`. Returns values in `[0, 1]`, the same shape as `k`. Added in v0.4.4. |
| `hygeinv` | `hygeinv(p, M, K, N)` | Inverse of `hygecdf`: the smallest support point whose CDF reaches `p` (so `hygeinv(hygecdf(k, ...), ...)` is `k`), for `p` in `[0, 1]` (outside is an error). Returns the same shape as `p`. Added in v0.4.4. |
| `lognpdf` | `lognpdf(x, [mu=0], [sigma=1])` | Probability density of the log-normal distribution at `x` (a number, vector or matrix, elementwise). Support: `x > 0`; `mu`/`sigma` are the mean and deviation of `log(x)`. Returns the same shape as `x`. Added in v0.4.4. |
| `logncdf` | `logncdf(x, [mu=0], [sigma=1])` | Cumulative log-normal distribution `P(X <= x)`. Returns values in `[0, 1]`, the same shape as `x`. Added in v0.4.4. |
| `logninv` | `logninv(p, [mu=0], [sigma=1])` | Inverse of `logncdf`: the `x` with `logncdf(x) = p`, for `p` in `[0, 1]` (outside is an error). Returns the same shape as `p`. Added in v0.4.4. |
| `wblpdf` | `wblpdf(x, [a=1], [b=1])` | Probability density of the Weibull distribution at `x` (a number, vector or matrix, elementwise). Support: `x >= 0`; scale `a`, shape `b`. Returns the same shape as `x`. Added in v0.4.4. |
| `wblcdf` | `wblcdf(x, [a=1], [b=1])` | Cumulative Weibull distribution `P(X <= x)`. Returns values in `[0, 1]`, the same shape as `x`. Added in v0.4.4. |
| `wblinv` | `wblinv(p, [a=1], [b=1])` | Inverse of `wblcdf`: the `x` with `wblcdf(x) = p`, for `p` in `[0, 1]` (outside is an error). Returns the same shape as `p`. Added in v0.4.4. |
| `unifstat` | `unifstat([a=0], [b=1])` | Mean and variance of the continuous uniform distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `unidstat` | `unidstat(N)` | Mean and variance of the discrete uniform distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `bernstat` | `bernstat(p)` | Mean and variance of the Bernoulli distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `binostat` | `binostat(n, p)` | Mean and variance of the binomial distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `geostat` | `geostat(p)` | Mean and variance of the geometric distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `nbinstat` | `nbinstat(r, p)` | Mean and variance of the negative binomial distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `poisstat` | `poisstat(lambda)` | Mean and variance of the Poisson distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `hygestat` | `hygestat(M, K, N)` | Mean and variance of the hypergeometric distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `normstat` | `normstat([mu=0], [sigma=1])` | Mean and variance of the normal distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `lognstat` | `lognstat([mu=0], [sigma=1])` | Mean and variance of the log-normal distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `expstat` | `expstat([mu=1])` | Mean and variance of the exponential distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `wblstat` | `wblstat([a=1], [b=1])` | Mean and variance of the Weibull distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `gamstat` | `gamstat(a, [b=1])` | Mean and variance of the gamma distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `betastat` | `betastat(a, b)` | Mean and variance of the beta distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `chi2stat` | `chi2stat(k)` | Mean and variance of the chi-square distribution with these parameters, as a result with fields `.mean` and `.var`. Added in v0.4.4. |
| `tstat` | `tstat(nu)` | Mean and variance of the Student t distribution with these parameters, as a result with fields `.mean` and `.var`. `nan` where the moment does not exist (`tstat(1)`), `inf` where it diverges. Added in v0.4.4. |
| `fstat` | `fstat(d1, d2)` | Mean and variance of the F distribution with these parameters, as a result with fields `.mean` and `.var`. `nan` where the moment does not exist (`tstat(1)`), `inf` where it diverges. Added in v0.4.4. |
| `unifrnd` | `unifrnd(a, b, [rows], [cols], [seed=])` | Random draws from the continuous uniform distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `unidrnd` | `unidrnd(N, [rows], [cols], [seed=])` | Random draws from the discrete uniform distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `bernrnd` | `bernrnd(p, [rows], [cols], [seed=])` | Random draws from the Bernoulli distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `binornd` | `binornd(n, p, [rows], [cols], [seed=])` | Random draws from the binomial distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `geornd` | `geornd(p, [rows], [cols], [seed=])` | Random draws from the geometric distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `nbinrnd` | `nbinrnd(r, p, [rows], [cols], [seed=])` | Random draws from the negative binomial distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `poissrnd` | `poissrnd(lambda, [rows], [cols], [seed=])` | Random draws from the Poisson distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `hygernd` | `hygernd(M, K, N, [rows], [cols], [seed=])` | Random draws from the hypergeometric distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `normrnd` | `normrnd(mu, sigma, [rows], [cols], [seed=])` | Random draws from the normal distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `lognrnd` | `lognrnd(mu, sigma, [rows], [cols], [seed=])` | Random draws from the log-normal distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `exprnd` | `exprnd(mu, [rows], [cols], [seed=])` | Random draws from the exponential distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `wblrnd` | `wblrnd(a, b, [rows], [cols], [seed=])` | Random draws from the Weibull distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `gamrnd` | `gamrnd(a, b, [rows], [cols], [seed=])` | Random draws from the gamma distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `betarnd` | `betarnd(a, b, [rows], [cols], [seed=])` | Random draws from the beta distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `chi2rnd` | `chi2rnd(k, [rows], [cols], [seed=])` | Random draws from the chi-square distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `trnd` | `trnd(nu, [rows], [cols], [seed=])` | Random draws from the Student t distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `frnd` | `frnd(d1, d2, [rows], [cols], [seed=])` | Random draws from the F distribution. Every parameter is required here (the size follows them); `rows`/`cols` and `seed=` work as for `rand`, and `seed(n)` governs unseeded calls. Returns a number, vector or `(rows, cols)` matrix. Added in v0.4.4. |
| `normfit` | `normfit(x)` | Maximum-likelihood fit: a result with the named parameters `mu`, `sigma`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). `sigma` is the sample standard deviation (n - 1), as MATLAB's. NaN/inf data are an error. Added in v0.4.4. |
| `lognfit` | `lognfit(x)` | Maximum-likelihood fit: a result with the named parameters `mu`, `sigma`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). `normfit` of `log(x)`; data must be positive. NaN/inf data are an error. Added in v0.4.4. |
| `expfit` | `expfit(x)` | Maximum-likelihood fit: a result with the named parameters `mu`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). The sample mean; data must be non-negative. NaN/inf data are an error. Added in v0.4.4. |
| `gamfit` | `gamfit(x)` | Maximum-likelihood fit: a result with the named parameters `a`, `b`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). Shape by Newton on `log(a) - digamma(a) = log(mean) - mean(log x)`; positive data. NaN/inf data are an error. Added in v0.4.4. |
| `wblfit` | `wblfit(x)` | Maximum-likelihood fit: a result with the named parameters `a`, `b`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). Shape from its score equation (bracketed bisection, scale-free), then `a`; positive data. NaN/inf data are an error. Added in v0.4.4. |
| `betafit` | `betafit(x)` | Maximum-likelihood fit: a result with the named parameters `a`, `b`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). Two-dimensional Newton on the digamma equations from the method-of-moments start; data strictly in `(0, 1)`. NaN/inf data are an error. Added in v0.4.4. |
| `unifit` | `unifit(x)` | Maximum-likelihood fit: a result with the named parameters `a`, `b`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). The sample minimum and maximum. NaN/inf data are an error. Added in v0.4.4. |
| `poissfit` | `poissfit(x)` | Maximum-likelihood fit: a result with the named parameters `lambda`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). The sample mean; non-negative whole numbers. NaN/inf data are an error. Added in v0.4.4. |
| `binofit` | `binofit(x, n)` | Maximum-likelihood fit: a result with the named parameters `p`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). Pooled `sum(x) / (n * length(x))` for counts out of `n` trials each. NaN/inf data are an error. Added in v0.4.4. |
| `geofit` | `geofit(x)` | Maximum-likelihood fit: a result with the named parameters `p`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). `1 / (1 + mean)`; failure counts. NaN/inf data are an error. Added in v0.4.4. |
| `nbinfit` | `nbinfit(x)` | Maximum-likelihood fit: a result with the named parameters `r`, `p`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). `r` from the digamma likelihood equation; needs overdispersed data (variance above the mean) -- otherwise an error pointing to `poissfit`. NaN/inf data are an error. Added in v0.4.4. |
| `bernfit` | `bernfit(x)` | Maximum-likelihood fit: a result with the named parameters `p`, plus `.params` (the same as a vector), `.n` and `.loglik` (the log-likelihood at the estimate). The proportion of ones; data of 0s and 1s. NaN/inf data are an error. Added in v0.4.4. |

The chart's arrows are identities you can check -- a geometric is a
negative binomial with `r = 1`, a Bernoulli is a binomial with one trial, a
chi-square is a gamma with shape `k/2` and scale 2, an exponential is a
gamma with shape 1 -- and the Poisson is the binomial's limit for large `n`
and small `n p`:

```qu
print("geo = nbin(r=1): {geopdf(3, 0.2)} {nbinpdf(3, 1, 0.2)}")
print("bern = bino(n=1): {bernpdf(1, 0.3)} {binopdf(1, 1, 0.3)}")
print("chi2 = gam(k/2, 2): {chi2cdf(4.5, 3)} {gamcdf(4.5, 1.5, 2)}")
print("exp = gam(1, mu): {expcdf(2, 3)} {gamcdf(2, 1, 3)}")
print("bino -> poiss: {binocdf(3, 10000, 0.0004)} vs {poisscdf(3, 4)}")

s = hygestat(50, 10, 12)
print("hypergeometric mean {s.mean}, variance {round(s.var, 4)}")

x = gamrnd(2.5, 1.5, 5000, 1, seed = 7)
g = gamfit(x)
print("gamfit: a = {round(g.a, 2)}, b = {round(g.b, 2)}, loglik = {round(g.loglik, 1)}")
k = binoinv(0.95, 20, 0.3)
print("95% of Binomial(20, 0.3) draws are <= {k}: binocdf = {round(binocdf(k, 20, 0.3), 4)}")
```

## Statistical tests

Added in v0.4.53. One call answers "is this difference more than chance?":

```qu
old_tool = [5.1, 4.9, 5.6, 5.2, 5.4]
new_tool = [4.4, 4.9, 4.7, 4.1, 4.6]
r = ttest(old_tool, new_tool)
print("p = {round(r.p, 4)}, difference {round(r.difference, 2)} ({round(r.low, 2)} to {round(r.high, 2)})")
print(r.test)
```

Every test gives a record. `p` is the chance to see a result at least as
far from "no difference" if there is none, `significant` is `p < alpha`
(`alpha=0.05`), `test` names the test that was made, and the other fields
are its statistic, its degrees of freedom and the size of the effect. The
same options mean the same everywhere: `tail="both"` (default),
`"greater"` (the first is larger) or `"less"`; `alpha=`; `group=`.

| To compare | Values near a normal distribution | Any values (ranks) |
|---|---|---|
| one sample with a number | `ttest(x, mu=5)` | `signrank(x, mu=5)` |
| two samples | `ttest(x, y)` | `ranksum(x, y)` |
| pairs, such as before and after | `ttest(x, y, paired=true)` | `signrank(x, y)` |
| three groups or more | `anova(a, b, c)`, then `compare_groups(a, b, c)` | `kruskal(a, b, c)` |
| the spread of groups | `levene(a, b, c)` | |
| two quantities with each other | `corr_test(x, y)` | `corr_test(x, y, method="spearman")` |
| counts | `chi2test(M)`, `fisher_exact(M)` | |
| a sample with a distribution | `shapiro(x)` for the normal one | `kstest(x, y)` |

Groups are given as vectors, as the columns of a matrix or a table, or as one
vector with the name of the group for each value:

```qu
t = table(force = [10.1, 10.4, 9.9, 11.2, 11.0, 11.5, 10.2, 10.0, 10.3],
          machine = ["A", "A", "A", "B", "B", "B", "C", "C", "C"])
print(round(anova(t.force, group = t.machine).p, 4))
print(compare_groups(t.force, group = t.machine))
```

**Units stay.** With values in millivolts and volts the second is converted,
and the difference and its limits are in millivolts. Comparing volts with
amperes is an error. The table of `compare_groups` names the unit of its
numbers in the column `unit`. `bootstrap` hands the function values with their
unit, and so does `kstest` to a distribution function:
`v => normcdf(v, 5 mV, 1 mV)`. A difference of temperatures is in kelvin, also
for values in degrees Fahrenheit.

**Missing values** (`nan`) are an error that names the first one, because
leaving rows out changes the answer: `x[isfinite(x)]` takes the good ones.

**Small samples and ties.** The rank tests count all possible orders of up to
100 values (`ranksum`) or 200 pairs (`signrank`), also when values are
equal, and use the normal approximation above that. Checked against SciPy
1.17 on 1,230 random cases, and against counting every order by brute force
where values are equal; `compare_groups` on 1,828 pairs, with p-values down to
1e-280.

**Many tests at once** find something by chance: with 20 tests at 0.05, one
on average. `compare_groups` allows for that by itself; `adjust_p` does it for
p-values of your own.

| Function | Signature | Description |
|---|---|---|
| `ttest` <br> *Added in v0.4.53* | `ttest(x, [y], [mu=0], [paired=false], [equal_var=false], [tail="both"], [alpha=0.05])` | Compares the mean of `x` with the number `mu`, or the means of `x` and `y`. Two samples may differ in spread (Welch); `equal_var=true` is Student's test with one spread for both. `paired=true` tests the differences of pairs. Fields: `p`, `significant`, `t`, `df`, `difference` (or `mean`), its confidence limits `low` and `high`, `means`, `effect` (Cohen's d) and `n`. |
| `anova` <br> *Added in v0.4.53* | `anova(a, b, ..., [group=], [equal_var=true], [alpha=0.05])` | One-way analysis of variance: can all groups have the same mean? The groups are vectors, the columns of a matrix or table, or one vector with `group=`. `equal_var=false` is Welch's test for groups that differ in spread. Fields: `p`, `significant`, `f`, `df`, `effect` (the share of the variance between the groups), `means`, `groups`, `n`. |
| `compare_groups` <br> *Added in v0.4.53* | `compare_groups(a, b, ..., [group=], [method="tukey"], [equal_var=true], [alpha=0.05])` | Which groups differ: a table with a row for each pair, with the difference of the means, its confidence limits and a `p` that allows for the number of pairs. `method` is `"tukey"` (Tukey-Kramer; with `equal_var=false` Games-Howell), `"holm"`, `"bonferroni"` or `"none"`. |
| `ranksum` <br> *Added in v0.4.53* | `ranksum(x, y, [tail="both"], [method="auto"], [alpha=0.05])` | Mann-Whitney test, also called Wilcoxon rank sum test: does one of two samples tend to larger values? It only uses the order, so outliers and any shape are fine. `method` is `"exact"` (up to 100 values) or `"normal"`. Fields: `p`, `significant`, `u`, `difference` (the median of all differences), `medians`, `effect` (the chance that a value of `x` is above one of `y`; 0.5 is no difference), `n`. |
| `signrank` <br> *Added in v0.4.53* | `signrank(x, [y], [mu=0], [tail="both"], [method="auto"], [alpha=0.05])` | Wilcoxon signed rank test for pairs, or for one sample and the number `mu`. Pairs without a difference are left out and counted in `zeros`. Fields: `p`, `significant`, `w` (the sum of the ranks above), `difference` (or `median`), `effect` (from -1 to 1), `n`, `zeros`. |
| `kruskal` <br> *Added in v0.4.53* | `kruskal(a, b, ..., [group=], [alpha=0.05])` | Kruskal-Wallis test: `anova` with ranks, for any shape of the values. Groups as in `anova`. The p-value comes from the chi-square distribution, which is rough for groups under 5 values. Fields: `p`, `significant`, `h`, `df`, `effect`, `medians`, `groups`, `n`. |
| `levene` <br> *Added in v0.4.53* | `levene(a, b, ..., [group=], [center="median"], [alpha=0.05])` | Do groups have the same spread? Taken from the distances to the median (Brown-Forsythe), which is safe for values that are not normal; `center="mean"` is Levene's first form. Fields: `p`, `significant`, `f`, `df`, `spreads` (standard deviations), `groups`, `n`. |
| `shapiro` <br> *Added in v0.4.53* | `shapiro(x, [alpha=0.05])` | Shapiro-Wilk test for 3 to 5000 values: a small `p` says that `x` does not come from a normal distribution. A large one does not prove that it does. Fields: `p`, `significant`, `w`, `n`. |
| `kstest` <br> *Added in v0.4.53* | `kstest(x, y, [tail="both"], [alpha=0.05])` | Kolmogorov-Smirnov test: do two samples have the same distribution? `y` may also be a distribution function, `v => normcdf(v, 5, 2)`, with parameters that are known beforehand; with parameters taken from `x` itself the p-value is too large (use `shapiro` for the normal one). `d` is the largest distance between the two curves. `tail="greater"`: the curve of `x` lies above, so `x` tends to be smaller. |
| `qqplot` <br> *Added in v0.4.53* | `qqplot(x, [y], [color=], [label=])` | Is `x` normal? Draws its values against those that a normal distribution would give: points on the grey line say yes, ends that bend away say how it differs. With `y` the two samples are compared with each other. The line goes through the quartiles. `shapiro(x)` gives the number for it. Returns nothing. |
| `chi2test` <br> *Added in v0.4.53* | `chi2test(counts, [expected], [ddof=0], [correction=true], [alpha=0.05])` | Chi-square test of counts. A matrix or table: do its rows and columns depend on each other? A vector: does it fit `expected` (counts, or shares that sum to 1; without it all the same)? `ddof` is the number of parameters that were estimated from the counts, `correction` the one of Yates for two rows and two columns. A note says when a cell expects fewer than 5. Fields: `p`, `significant`, `chi2`, `df`, `effect` (Cramer's V), `expected`, `n`. |
| `fisher_exact` <br> *Added in v0.4.53* | `fisher_exact(M, [tail="both"], [alpha=0.05])` | Fisher's exact test for a table with two rows and two columns of counts, however small. Fields: `p`, `significant`, `odds_ratio`, `n`. |
| `corr_test` <br> *Added in v0.4.53* | `corr_test(x, y, [method="pearson"], [tail="both"], [alpha=0.05])` | Is there a correlation at all? `method` is `"pearson"` (a straight line; also gives the limits `low` and `high`), `"spearman"` or `"kendall"` (any rising or falling curve). The correlation is `r`. |
| `adjust_p` <br> *Added in v0.4.53* | `adjust_p(p, [method="holm"])` | The p-values of many tests, corrected so that each may be compared with `alpha`. `"holm"` and `"bonferroni"` limit the chance of a single false find, `"fdr"` the share of false ones among the finds (Benjamini-Hochberg). |
| `bootstrap` <br> *Added in v0.4.53* | `bootstrap(x, f, [n=5000], [alpha=0.05], [method="bca"], [paired=true], [seed=])` | How sure is a number computed from data? Draws `n` samples of the rows of `x`, calls `f` for each, and gives `value`, the limits `low` and `high`, the standard `error` and the `bias`. `f` is any function that gives a number: `bootstrap(x, median)`. `x` may be a matrix (its rows are drawn) or several samples, `bootstrap((x, y), corr)`; with `paired=false` they are drawn apart and may differ in length. `method` is `"bca"` (Efron 1987, corrects for a skewed distribution) or `"percentile"`. |

```qu
seed(1)
x = exprnd(2, 60, 1)
b = bootstrap(x, median, seed = 1)
print("median {round(b.value, 2)}, 95 % between {round(b.low, 2)} and {round(b.high, 2)}")
```

## Choosing k, reading learning curves, and preparing data

Added in v0.4.15. Each block below was run as written.

**Pick the number of clusters by silhouette.** `silhouette_score` is the
mean silhouette over all points; the `k` with the largest value fits best.
Three blobs, so `k = 3` should win, and it does:

```qu
G = vstack(randn(40, 2, seed = 31) + 4,
           randn(40, 2, seed = 32) - 4,
           randn(40, 2, seed = 33))
for k = 2:5
    s = silhouette_score(G, kmeans(G, k, seed = 5))
    print("k = {k}: silhouette = {round(s, 3)}")
end for
```

```text
k = 2: silhouette = 0.558
k = 3: silhouette = 0.692
k = 4: silhouette = 0.559
k = 5: silhouette = 0.539
```

**A learning curve is two lines.** `learning_curve` takes what `cross_val`
takes. A 1-nearest-neighbour model memorises its training rows (training
R2 is exactly 1) but interpolates a straight line more crudely the fewer
points it has, so only the validation curve moves:

```qu
xl = linspace(0, 10, 60)
yl = 3 * xl + 1
r = learning_curve(knn_model, xl, yl, 1, seed = 11)
print("rows:       {r.sizes}")
print("train R2:   {round(r.train_mean, 4)}")
print("validation: {round(r.val_mean, 4)}")
```

```text
rows:       [10, 19, 29, 38, 48]
train R2:   [1, 1, 1, 1, 1]
validation: [0.9394, 0.9832, 0.9917, 0.9936, 0.9949]
```

To draw it: `plot(r.sizes, r.train_mean)` and `plot(r.sizes, r.val_mean)`.

**Encode string labels.** `label_encode` and `one_hot` sort the classes,
and `label_decode` turns integer codes (for instance a model's
predictions) back into the original strings:

```qu
colors = ("red", "green", "blue", "green", "red", "blue", "green", "red")
e = label_encode(colors)
print("classes: {e.classes}")
print("codes:   {e.codes}")
print("back:    {label_decode(e.codes, e.classes)}")
oh = one_hot(colors)
print("one_hot is {rows(oh.matrix)} x {cols(oh.matrix)}, columns = {oh.classes}")
```

```text
classes: ("blue", "green", "red")
codes:   [2, 1, 0, 1, 2, 0, 1, 2]
back:    ("red", "green", "blue", "green", "red", "blue", "green", "red")
one_hot is 8 x 3, columns = ("blue", "green", "red")
```

**Impute, then fit.** `impute` fills each column from its own observed
values (here the column medians 4 and 14); `fillna` fills with a value you
choose:

```qu
Xna = [1, 10; nan, 12; 3, nan; 5, 14; 7, 16; nan, 18]
yna = [0, 0, 0, 1, 1, 1]
Xf = impute(Xna, "median")
print(Xf)
m = logistic_model(Xf, yna)
print("train accuracy: {round(m.score(Xf, yna), 3)}")
print(fillna([1, nan, 3], 0))
```

```text
[1, 10; 4, 12; 3, 14; 5, 14; 7, 16; 4, 18]
train accuracy: 1
[1, 0, 3]
```

**Sort by index, stably.** `sortperm` returns the indices; unlike
`argsort(x, true)`, the descending order keeps equal elements in their
original order:

```qu
xs = [3, 1, 2, 1, 3, 1]
print(sortperm(xs))
print(sortperm(xs, true))
print(argsort(xs, true))
print(xs[sortperm(xs)])
print(sortperm(("pear", "fig", "apple")))
```

```text
[1, 3, 5, 2, 0, 4]
[0, 4, 2, 1, 3, 5]
[4, 0, 2, 5, 3, 1]
[1, 1, 1, 2, 3, 3]
[2, 1, 0]
```

## Sparse regression, more clustering and classification reports

Added in v0.4.15.

| Function | Signature | Description |
|---|---|---|
| `lasso_model` <br> *Added in v0.4.15* | `lasso_model(X, y, alpha, [max_iter=10000], [tol=1e-8])` | Linear regression with an L1 penalty, which sets weak coefficients to exactly zero: minimises `1/(2N)*‖y - b - X w‖² + alpha*‖w‖₁` (scikit-learn's `Lasso`) by coordinate descent. The intercept `b` is not penalised and the columns are NOT rescaled, so scale them first if their units differ. Returns a model with `.predict`, `.score` (R²) and `save`/`load` support like `ridge_model`, and fields `coef`, `intercept`, `fitted`, `residuals`, `r2`, `alpha`, `l1_ratio`, `n_iter`, `converged`. It stops when the optimality violation is at most `tol` relative to the largest gradient at zero; running out of sweeps leaves `converged = false` and prints a note. Errors: negative `alpha`, `NaN`/`Inf`, a row-count mismatch. |
| `elastic_net_model` <br> *Added in v0.4.15* | `elastic_net_model(X, y, alpha, [l1_ratio=0.5], [max_iter=10000], [tol=1e-8])` | Lasso and ridge combined: minimises `1/(2N)*‖y - b - X w‖² + alpha*l1_ratio*‖w‖₁ + alpha*(1 - l1_ratio)/2*‖w‖²` (scikit-learn's `ElasticNet`). `l1_ratio = 1` is the lasso; `l1_ratio = 0` is `ridge_model(X, y, alpha*N)`. Same intercept, scaling, result fields and errors as `lasso_model`; `l1_ratio` must lie in `[0, 1]`. |
| `polynomial_features` <br> *Added in v0.4.15* | `polynomial_features(X, [degree=2], [bias=false])` | Expands the columns of `X` (a vector is one column) into every product of total degree 1 to `degree`, degree by degree and by column index within a degree: for columns `a, b` at degree 2, `a, b, a², ab, b²`. Returns an `N`-row matrix. `bias=true` puts a column of ones first (scikit-learn adds it by default; Qu does not, because `ols_model` and the other models fit their own intercept). Errors: an output above 20 million elements, `NaN`/`Inf`. |
| `linkage` <br> *Added in v0.4.53* | `linkage(X, [method="ward"])` | The tree behind `agglomerative`: which clusters merge, and at which distance. `method` is `"ward"`, `"average"`, `"complete"` or `"single"`. A record with one entry for each merge in `left`, `right` (rows count from 0, the cluster of merge `i` has the number `N + i`), `height` (the distance) and `size` (how many rows are in it), and `order`, the rows as a picture of the tree has them. |
| `dendrogram` <br> *Added in v0.4.53* | `dendrogram(X, [method="ward"], [labels=], [cut=], [color=])` | Draws that tree; `dendrogram(linkage(X))` draws one made before. `labels` is one name for each row. Clusters that merge below `cut` (by default 0.7 of the largest distance) have a colour of their own, and `agglomerative(X, height=cut)` gives those clusters. Without `labels` the numbers of the rows stand below for up to 30 rows. Returns nothing. |
| `agglomerative` <br> *Added in v0.4.15, changed in v0.4.53* | `agglomerative(X, k, [linkage="ward"], [height=])` | Bottom-up hierarchical clustering of the rows of `X`, cut at `k` clusters, or with `height=` instead of `k` at a distance: what merges above it stays apart (*Added in v0.4.53*). `linkage` (third argument or `linkage=`) says how far apart two clusters are: `"single"` (closest pair), `"complete"` (farthest pair), `"average"` (mean pair distance) or `"ward"` (growth in within-cluster sum of squares), all with Euclidean distance. Returns a length-`N` vector of labels `0 .. k-1`, numbered in order of first appearance. `O(N²)` time and memory, limited to 10000 rows. |
| `mean_shift` <br> *Added in v0.4.15* | `mean_shift(X, bandwidth, [max_iter=300])` | Clustering that finds the number of clusters itself: from every row, repeatedly moves to the mean of the rows within `bandwidth` (flat kernel, Euclidean) until it stops, then merges end points closer than one `bandwidth`, keeping the one with the most rows around it. Returns a record `{labels, centers}`; centers are ordered by how many rows they have within the bandwidth, and each row is labelled by its nearest center. The bandwidth is required and is in `X`'s own units. A start still moving after `max_iter` steps is used where it stopped, and a note says how many. Cost grows with `N²` per iteration. |
| `log_loss` <br> *Added in v0.4.15* | `log_loss(y_true, p, [eps=1e-15])` | Cross-entropy of predicted probabilities, the mean of `-ln(probability given to the true class)`; smaller is better. `p` is either a length-`N` vector of probabilities of class 1 (labels 0 and 1) or an `(N, K)` matrix whose rows sum to 1 (labels `0 .. K-1`). Probabilities are clipped to `[eps, 1 - eps]` so a confident miss is large but finite. |
| `balanced_accuracy` <br> *Added in v0.4.15* | `balanced_accuracy(y_true, y_pred)` | The mean recall over the classes that occur in `y_true`, so a rare class counts as much as a common one: predicting the majority class everywhere scores `1/K`. Labels are whole numbers or strings; scores and probabilities are refused. |
| `classification_report` <br> *Added in v0.4.15* | `classification_report(y_true, y_pred)` | A table with one row per class (every class in either vector, sorted) and columns `class`, `precision`, `recall`, `f1`, `support` (rows of `y_true` in that class). A ratio with nothing to divide by is 0. The unweighted means of the `precision`, `recall` and `f1` columns are the builtins of those names. Labels are whole numbers or strings. |
| `evaluate` <br> *Added in v0.4.15* | `evaluate(y_true, y_pred, [kind=])` | The whole metric record for a set of predictions, as a classification or a regression. `kind="classification"` or `"regression"` decides; without it, strings are classes, and numbers are classes only when `y_true` passes the test `knn_model` and the tree models use (at least 4 values, whole numbers running consecutively from 0 or 1, 2 to 10 distinct, with repeats), otherwise it is a regression. The inferred kind is printed and returned as `kind`; class labels with fractional predictions are an error asking for `kind=`. Classification fields: `kind`, `n`, `accuracy`, `balanced_accuracy`, `precision`, `recall`, `f1` (the three macro-averaged), `classes`, `confusion` (a matrix, rows true and columns predicted, in `classes` order; nothing is plotted) and `report` (`classification_report`). Regression fields: `kind`, `n`, `r2` (`NaN` for a constant `y_true`), `mse`, `rmse`, `mae`, `max_error` and `mean_error` (mean of predicted minus true). |

**Lasso picks the features that matter.** Only the first two columns drive
`y`; the penalty removes the third:

```qu
sp_a = randn(200, seed = 1)
sp_b = randn(200, seed = 2)
sp_c = randn(200, seed = 3)
sp_X = vstack(sp_a, sp_b, sp_c)'
sp_y = 4 + 2*sp_a - sp_b + 0.1*randn(200, seed = 4)

sp_m = lasso_model(sp_X, sp_y, 0.1)
print("coefficients: {round(sp_m.coef, 2)}, intercept {round(sp_m.intercept, 2)}")
print("R2: {round(sp_m.score(sp_X, sp_y), 3)}")
```

```text
coefficients: [1.91, -0.91, 0], intercept 3.99
R2: 0.994
```

**Clustering and a per-class report:**

```qu
blobs = vstack(randn(30, 2, seed = 31) * 0.5 + 4, randn(30, 2, seed = 32) * 0.5 - 4)
blob_truth = vstack(zeros(30, 1), ones(30, 1))
blob_labels = agglomerative(blobs, 2)
blob_shift = mean_shift(blobs, 2.0)
print("agglomerative balanced accuracy: {balanced_accuracy(blob_truth, blob_labels)}")
print("mean shift found {shape(blob_shift.centers)[0]} clusters")
print(classification_report(blob_truth, blob_labels))
```

```text
agglomerative balanced accuracy: 1
mean shift found 2 clusters
class  precision  recall  f1  support
-----  ---------  ------  --  -------
    0          1       1   1       30
    1          1       1   1       30
```

**Everything about a set of predictions in one call.** `evaluate` returns a
record, and says which kind of problem it took the data to be:

```qu
ev = evaluate([0, 0, 1, 1, 1, 0], [0, 1, 1, 1, 0, 0])
print("{ev.kind}: accuracy {round(ev.accuracy, 3)}, f1 {round(ev.f1, 3)}")
print(ev.confusion)

ev = evaluate([1.5, 2.0, 3.5, 5.0], [1.0, 2.0, 4.0, 5.25], kind = "regression")
print("{ev.kind}: rmse {round(ev.rmse, 3)}, R2 {round(ev.r2, 3)}")
```

```text
  note: evaluate inferred kind="classification" from y_true -- pass kind="regression" if that is wrong
classification: accuracy 0.667, f1 0.667
[2, 1; 1, 2]
regression: rmse 0.375, R2 0.925
```

## Putting it together

Everything above shows one call at a time. Two things only make sense as a
sequence: reusing a scaler that was fitted somewhere else, and composing a
transform with an estimator.

**Fit the scaling on the training set, apply it unchanged to the test
set.** This is the whole reason `fit_scaler` exists as a separate step —
scaling the test set on its own statistics leaks it into the model.

```qu
split = train_test_split(X, y, test_size = 0.25, seed = 1)
scaler = fit_scaler(split.X_train, method = "standard")
print("training column means: {round(scaler.mean, 3)}")

Xtr = scaler.transform(split.X_train)
Xte = scaler.transform(split.X_test)
print("train columns after scaling: {round(mean(Xtr, axis = 0), 3)}")
print("test columns after scaling:  {round(mean(Xte, axis = 0), 3)}")
```

The training columns come out at zero because that is what they were
centred on. The test columns do not, and that is correct: they were scaled
by numbers the model was allowed to know.

**A pipeline does the same thing without you carrying the transform
around.** Every stage but the last is `(X) -> X`; the last is
`(X, y) -> Model`. Stages are named by string, the same convention `pmap`
uses.

```qu
standardize_cols(M) := (M - mean(M)) ./ std(M)
final(A, b) := ridge_model(A, b, 0.1)

pipe = pipeline("standardize_cols", "final")
fitted = pipe.fit(split.X_train, split.y_train)
print("held-out R2: {round(fitted.score(split.X_test, split.y_test), 4)}")
```

`.predict` and `.score` on the fitted pipeline replay `standardize_cols`
before delegating, so the test set goes through exactly the transform the
training set did.

## More functions

| Function | Signature | Description |
|---|---|---|
| `corrcoef` | `corrcoef(M)` | Called on an `N`-row, `D`-column matrix or table `M`, returns the full `(D, D)` matrix of pairwise Pearson correlations between its columns. For two length-`N` vectors `x`/`y`, use `corr(x, y)` instead, which returns their correlation as a single number. `corr_heatmap` draws the same `corrcoef` numbers as a plot. Returns a `(D, D)` `Mat`, symmetric with ones down the diagonal. |
| `mae`, `mse`, `rmse` | `mae(actual, predicted)` / `mse(actual, predicted)` / `rmse(actual, predicted)` | The regression-error trio, each taking a length-`N` vector of true values `actual` and a length-`N` vector of predictions `predicted`, and returning a single number: `mae` the mean absolute error, `mse` the mean squared error, `rmse` its square root. `.score(X, y)` on a model already gives R-squared; these three give the plain error numbers instead, in the target's own units for `mae` and `rmse` (`mse` is in squared units). Returns a scalar `Num`. |
| `precision`, `recall`, `f1` | `f1(actual, predicted)` | Classification metrics on a length-`N` vector of true labels `actual` and a length-`N` vector of predicted labels `predicted`, each returning a single number macro-averaged over every class present (the per-class score averaged with equal weight, regardless of how many examples that class has), so the same call works on binary and multi-class labels alike. Returns a scalar `Num` in `[0, 1]`. |
| `k_fold` | `k_fold(X, y, folds, [shuffle=true], [seed=])` | Splits an `N`-row feature matrix `X` and a length-`N` target vector `y` into an integer number of `folds` cross-validation folds. Returns a length-`folds` list, each entry a Record with `X_train`/`X_test`/`y_train`/`y_test` for that fold; the loop over them (fitting a model per fold and averaging the score) is yours to write. |
| `cv_stability` | `cv_stability(X, y, [n_repeats=10], [kind=], [cv_folds=5], [max_depth=3], [seed=0])` | Repeats cross-validation `n_repeats` times (integer, default 10) with `cv_folds` folds each (integer, default 5) on an `N`-row `X` and length-`N` `y`, reshuffling between repeats. Returns a length-`n_repeats` vector of the raw per-repeat scores (not just their average): `mean` and `std` of the result give the usual score-plus-variability summary, and a wide spread means the single number you were about to quote was luck. |
| `cross_val` <br> *Added in v0.4.14* | `cross_val(fit, X, y, [extra...], [folds=5], [shuffle=true], [seed=], [metric="auto"])` | k-fold cross-validation of anything that fits a model. `fit` is a function you wrote, `fit(X, y, extra...)`, returning a model; or a model builder passed by name, such as `knn_model`, with its extra arguments after `y` (`cross_val(knn_model, X, y, 3)`). Each fold fits on the other folds and scores on the held-out one: by the model's own `score` for `metric="auto"`, else by the named metric, one of `accuracy`, `f1`, `precision`, `recall`, `r2`, `rmse`, `mae`, `mse`, `roc_auc`, `brier`, on `(actual, predict(X))`; since v0.4.53 `roc_auc` and `brier` use the probabilities of a classifier with two classes, the larger label being the one asked about (`roc_auc` of an SVM: the distance to the boundary; `brier` needs a model with probabilities). Returns `{scores, mean, std, folds, metric}`; `std` is the population standard deviation. `seed=` fixes the folds. |
| `grid_search` <br> *Added in v0.4.14* | `grid_search(fit, X, y, grid, [folds=5], [shuffle=true], [seed=], [metric="auto"])` | Cross-validates `fit(X, y, params)` over every combination of `grid`, a record of lists such as `{k = [1, 3, 5], tag = [10, 20]}` (a single value counts as a one-point list; the last name varies fastest; at most 10000 combinations). `params` is the record of one combination. Every combination is scored on the SAME folds, and error metrics (`rmse`, `mae`, `mse`, `brier`) are minimized while the others are maximized. Returns `{best_params, best_score, best_index, scores, results, folds, metric}`, where `results` is a list of `{params, mean, std}`. |
| `silhouette` <br> *Added in v0.4.15* | `silhouette(X, labels)` | Per-sample silhouette values of a clustering, as a `Vec` with one value in `[-1, 1]` per row of `X`: `(b - a) / max(a, b)`, where `a` is the point's mean Euclidean distance to the other points of its own cluster and `b` the smallest mean distance to the points of any other cluster. Near `1` the point sits well inside its cluster, near `0` on a border, negative closer to another cluster than its own. `X` is an `N`-row matrix (a plain `Vec` is one feature); `labels` is a length-`N` numeric vector or list of strings, any values (the cluster ids from `kmeans` work as they are). A singleton cluster scores `0` (the scikit-learn convention), as does a point whose `a` and `b` are both `0`. The cost is `O(N^2)` distances. Errors: fewer than 2 clusters, as many clusters as points, a length mismatch, `NaN` in `X` or `labels`, complex input. |
| `silhouette_score` <br> *Added in v0.4.15* | `silhouette_score(X, labels)` | The mean of `silhouette(X, labels)`, a number in `[-1, 1]`; the usual single figure for choosing the number of clusters `k` (largest wins). Same arguments and errors as `silhouette`. |
| `learning_curve` <br> *Added in v0.4.15* | `learning_curve(fit, X, y, [extra...], [sizes=], [folds=5], [shuffle=true], [seed=], [metric="auto"])` | How a model's score changes with the amount of training data. Takes the same `fit`, `X`, `y`, `extra...`, `folds=`, `shuffle=`, `seed=` and `metric=` as `cross_val`, and deals the rows into folds the same way (same `seed=`, same folds). For each fold the model is fitted on the first `s` rows of the other folds, for each `s` in `sizes=` (the rows come in the shuffled order, so each training set contains the smaller ones), and scored on those `s` rows (training score) and on the held-out fold (validation score). `sizes=` is a vector: entries all at most `1` are fractions of the smallest training fold (`n - ceil(n / folds)` rows), the default being `[0.2, 0.4, 0.6, 0.8, 1.0]`; otherwise they are whole row counts no larger than that, the same for every fold (a fraction rounds to the nearest whole row, at least 1). Returns `{sizes, train_mean, train_std, val_mean, val_std, train_scores, val_scores, folds, metric}`: `sizes` the row counts actually used, the `*_mean` and `*_std` vectors one entry per size (population standard deviation over the folds), and `train_scores` / `val_scores` the `sizes x folds` matrices behind them, so `plot(r.sizes, r.train_mean)` and `plot(r.sizes, r.val_mean)` draw the curve. A large gap between the two that closes as `sizes` grows says more data would help; two low curves that meet say the model is too simple. Errors: `folds` outside `2..n`, a `sizes` entry that is not positive or larger than the smallest training fold, fractions mixed with row counts, an unknown `metric`. |
| `one_hot` <br> *Added in v0.4.15* | `one_hot(labels)` | One-hot encoding of a length-`N` label vector (numbers or a list of strings) with one column per distinct label in sorted order (numbers ascending, strings in byte order). Returns a **record** `{matrix, classes}`, the shape the other multi-output builtins use: `matrix` is `N x K` of `0` and `1` (row `i` has its `1` in the column of `labels[i]`'s class) and `classes` the `K` labels in column order, a `Vec` for numbers and a list for strings. Errors: an empty vector, `NaN`, strings mixed with other values. |
| `label_encode` <br> *Added in v0.4.15* | `label_encode(labels)` | Replaces each label by the 0-based index of its class in sorted class order. Returns a record `{codes, classes}`: `codes` a `Vec` of whole numbers and `classes` the sorted distinct labels (a `Vec` for numbers, a list for strings). `label_decode(codes, classes)` is its inverse. Errors: as `one_hot`. |
| `label_decode` <br> *Added in v0.4.15* | `label_decode(codes, classes)` | The inverse of `label_encode`: the `classes` entry at each 0-based code, a `Vec` when `classes` is numeric and a list when it holds strings. Use it to turn a model's integer predictions back into the original labels. Errors: a code that is not a whole number or lies outside `0 .. K-1`. |
| `fillna` <br> *Added in v0.4.15* | `fillna(x, value)` | Replaces every `NaN` (the missing-value marker) in a vector or matrix, or every missing cell of a table (*since v0.4.53*, `value` then may be a record with one for each column), by `value`, leaving every other entry, `inf` included, untouched. For a matrix `value` is a single number or a vector with one number per column. A `Signal` keeps its `Fs`. For time series use `fill_missing`, which interpolates instead. Errors: a vector `x` with a vector `value`, a per-column `value` of the wrong length, complex input. |
| `impute` <br> *Added in v0.4.15* | `impute(x, strategy)` | Replaces each `NaN` by a statistic of the observed (non-`NaN`) values of its own column (a vector is one column): `strategy` is `"mean"`, `"median"` (the mean of the two middle values for an even count), `"most_frequent"` (ties go to the smallest value) or `"zero"`. Columns with nothing missing are left as they are. The statistic comes from `x` itself: to impute a test set with training statistics, compute them on the training set and use `fillna`. Errors: an unknown strategy, and a column that is all `NaN` under `"mean"`, `"median"` or `"most_frequent"`, which has no statistic to use (`"zero"` still works). |
| `roc_curve` <br> *Added in v0.4.14* | `roc_curve(actual, score)` | ROC curve of any real-valued `score` against 0/1 labels `actual`. Returns `{fpr, tpr, thresholds, auc}`: one point per distinct threshold (equal scores move together), starting at rate (0, 0) with threshold `inf`; `auc` is the trapezoid area and equals `roc_auc(actual, score)`. Errors if a label is not 0 or 1, a score is NaN, or only one class is present. |
| `pr_curve` <br> *Added in v0.4.14* | `pr_curve(actual, score)` | Precision-recall curve of `score` against 0/1 labels `actual`. Returns `{precision, recall, thresholds, ap}`, one point per distinct threshold from high to low; `ap` is the average precision `sum (R_n - R_(n-1)) P_n`. Same errors as `roc_curve`. |
| `ablation_study` | `ablation_study(X, y, [kind=], [cv_folds=3], [max_depth=3], [seed=0])` | Computes one importance score per feature column of an `N`-row, `D`-column `X` and length-`N` `y`, using `cv_folds` folds (integer, default 3): the full model's cross-validated score minus the score of the same model refit without that column. Returns a length-`D` vector of importance scores — a report on each feature's contribution, not a selection of which to keep. |
| `rfe` | `rfe(X, y, n_features, [kind=], [cv_folds=3], [max_depth=3], [seed=0])` | Recursive feature elimination on an `N`-row, `D`-column `X` and length-`N` `y`, down to an integer target `n_features`: repeatedly drops the weakest-scoring remaining column and refits. Returns a vector of the kept column indices, zero-based, length `n_features`. |
| `mutual_info_classif` | `mutual_info_classif(X, y, [k=3])` | k-nearest-neighbour mutual information between each column of an `N`-row, `D`-column `X` and a length-`N` discrete label vector `y`, using `k` neighbours (integer, default 3). Returns a length-`D` vector of non-negative scores, one per feature; catches a relationship that is real but not linear, which `corr`/`corrcoef` misses. |
| `astar_mrmr` | `astar_mrmr(X, y, n_features, [kind=], [beam_width=15], [redundancy_weight=1], [cv_folds=3], [max_depth=3], [mi_k=3], [seed=0])` | A guided (A*) search on an `N`-row, `D`-column `X` and length-`N` `y` for a feature subset of size `n_features` (integer) that is relevant to the target and not redundant with itself (minimum-redundancy-maximum-relevance). Returns a vector of the selected column indices, zero-based, length `n_features`, the same convention as `rfe`. `kind="regression"` takes a continuous target. *(Changed in v0.4.35)* |
| `mrmr` | `mrmr(X, y, n_features, [kind=], [redundancy_weight=1], [mi_k=3])` | Plain greedy minimum-redundancy-maximum-relevance: picks the column with the most mutual information with `y` first, then repeatedly the column whose relevance, minus `redundancy_weight` times its mean absolute correlation with the columns already chosen, is largest. `kind="regression"` takes a continuous `y`. Returns zero-based column indices, like `astar_mrmr`, which is the same score with a search over subsets on top. Relevance is scaled so the best column is 1, so a weak true feature can lose to noise that is uncorrelated with the chosen ones. *(Added in v0.4.35)* |
| `mutual_info_regression` | `mutual_info_regression(X, y, [k=3])` | Nearest-neighbour (Kraskov) mutual information between each column of `X` and a continuous `y`. One non-negative score per column; catches non-linear relationships that `corr` misses. Needs about n squared steps per column, so thousands of rows are fine and hundreds of thousands are not. *(Added in v0.4.35)* |
| `permutation_importance` | `permutation_importance(model, X, y, [n_repeats=10], [seed=0])` | Shuffles one column of an `N`-row, `D`-column `X` at a time and re-scores an already-fitted model Record `model` against the matching length-`N` target `y`, over `n_repeats` shuffles per column (integer). Returns a length-`D` vector of importance scores (drop in score caused by shuffling that column), in the order of `model.feature_names` if the model learned from a table; works on any fitted model because it perturbs the input rather than reaching inside the model itself. |

The error and classification metrics, plus the model-selection helpers
above them, all line up against the regression and classification data
from earlier in this chapter:

```qu
print("corrcoef matrix:\n{round(corrcoef(X), 3)}")

m = ols_model(X, y)
yhat = m.predict(X)
print("mae: {round(mae(y, yhat), 4)}, mse: {round(mse(y, yhat), 4)}")

cm = knn_model(Xc, yc, 5, kind = "classification")
predc = cm.predict(Xc)
print("precision: {round(precision(yc, predc), 3)}")
print("recall:    {round(recall(yc, predc), 3)}")
print("f1:        {round(f1(yc, predc), 3)}")

folds = k_fold(X, y, 4)
print("k_fold: {len(folds)} folds, first fold trains on {rows(folds[0].X_train)} rows")

stab = cv_stability(Xc, yc, n_repeats = 5, cv_folds = 3)
print("cv_stability: {round(mean(stab), 3)} +/- {round(std(stab), 3)}")

ab = ablation_study(Xc, yc, cv_folds = 3)
print("ablation_study scores: {round(ab, 4)}")
print("rfe keeps:             {rfe(Xc, yc, 1)}")
print("mutual_info_classif:   {round(mutual_info_classif(Xc, yc, k = 3), 4)}")
print("astar_mrmr keeps:      {astar_mrmr(Xc, yc, 1)}")
print("permutation_importance: {round(permutation_importance(m, X, y, n_repeats = 5), 4)}")
```

`ablation_study`, `cv_stability`, `rfe`, `mrmr` and `astar_mrmr` work for
classes and for a continuous target. Without `kind=` the target decides: with
fractions in it, or with more different values than half its length, it is
continuous, and otherwise its whole numbers are classes. `kind="regression"`
or `kind="classification"` settles it for counts and other whole-number
targets. *(Changed in v0.4.52: without `kind=` every target was taken as
classes, and a continuous one scored zero.)*

Classes are scored by accuracy, a continuous target by R²:

```qu
Xs = randn(60, 3, seed = 94)
ys = Xs * [2.0, -1.0, 0.5] + 0.05 * randn(60, seed = 95)
side = zeros(60)
side[find(ys > 0)] = 1

print("which side of 0:  {round(ablation_study(Xs, side), 3)}")
print("the value itself: {round(ablation_study(Xs, ys), 3)}")
print("accuracy in 3 repeats: {round(cv_stability(Xs, side, n_repeats = 3), 3)}")
print("R² in 3 repeats:       {round(cv_stability(Xs, ys, n_repeats = 3), 3)}")
```

### Saving a fitted model

`save_model`/`load_model` need the engine built with `--features
h5-models` (off by default, see the dependency note in `qu-interp`'s
`Cargo.toml`) and are not demonstrated by a runnable example in this
chapter for that reason — this build was compiled without the feature, and
calling either one on such a build fails with a message naming the missing
flag, the same pattern `llm_load`/`generate` use for `--features llm`
above. They are documented here so the signatures and behaviour are
accurate even without a runnable example.

| Function | Signature | Description |
|---|---|---|
| `save_model` | `save_model(m, path)` | Writes a fitted `kind="sequential"` model Record `m` (from `sequential`/`compile`/`quick_mlp`/`mlp_classifier`/etc.) to an HDF5 file at the string `path`, weights and all, in a Keras-compatible layout. Returns nothing. Only sequential models are supported — calling it on an `ols_model`/`kmeans_model`/etc. is rejected with a clear error. |
| `load_model` | `load_model(path)` | Reads a model previously written by `save_model` back from the HDF5 file at the string `path`. Returns a fitted `kind="sequential"` model Record with `.predict` ready to use immediately, so a fit does not have to be repeated. |
