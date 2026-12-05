//! Hints for names a newcomer brings from SciPy, NumPy or scikit-learn.
//!
//! "Unknown function `savgol_filter`" reads as "Qu cannot do this", and a
//! reader who believes that stops looking: a capability report written that
//! way listed dozens of functions as missing that Qu has under another name.
//! When an unknown name is one of these, the error says what Qu calls it and
//! how to call it.
//!
//! Rules, each enforced by a test below:
//! - a key is never a real function (a real function must not be hinted);
//! - every entry in `targets` exists, as a builtin or a module function;
//! - the hint text names every one of its targets.
//!
//! A module function is keyed and targeted with a dot (`pdf.text`); the
//! interpreter's internal `pdf::text` spelling is normalised before lookup.

/// One foreign name and the Qu way of doing the same thing.
pub struct Hint {
    /// The name that does not exist in Qu.
    pub name: &'static str,
    /// What to write instead, with the real call form.
    pub text: &'static str,
    /// The Qu functions the text relies on.
    pub targets: &'static [&'static str],
}

macro_rules! hints {
    ($( $name:literal => [$($target:literal),+] $text:literal ;)+) => {
        &[ $( Hint { name: $name, text: $text, targets: &[$($target),+] } ),+ ]
    };
}

pub const HINTS: &[Hint] = hints! {
    // ---- signal processing (scipy.signal / numpy) ----
    "convolve" => ["conv"] "use `conv(x, h, [mode=\"full\"])`";
    "fftconvolve" => ["conv"] "use `conv(x, h, [mode=\"full\"])`";
    "correlate" => ["xcorr"] "use `xcorr(x, [y])`, which returns every lag (length N+M-1)";
    "resample" => ["resample_to", "resample_int", "signal"]
        "use `resample_to(signal(x, fs), new_fs)` for a new sample rate, or `resample_int(x, L, M)` for the rational factor L/M";
    "resample_poly" => ["resample_int"] "use `resample_int(x, up, down)`";
    "decimate" => ["downsample"] "use `downsample(x, M)`, which low-pass filters before dropping samples";
    "savgol_filter" => ["savgol"] "use `savgol(x, window, [order=2])`";
    "moving_avg" => ["rolling_mean"] "use `rolling_mean(x, [window=5])`";
    "moving_average" => ["rolling_mean"] "use `rolling_mean(x, [window=5])`";
    "movmean" => ["rolling_mean"] "use `rolling_mean(x, [window=5])`";
    "moving_std" => ["rolling_std"] "use `rolling_std(x, [window=5])`";
    "movstd" => ["rolling_std"] "use `rolling_std(x, [window=5])`";
    "moving_median" => ["medfilt"] "use `medfilt(x, [window=3])`";
    "movmedian" => ["medfilt"] "use `medfilt(x, [window=3])`";
    "arange" => ["range"]
        "use a range, `start:step:stop` or `range(start, stop, [step])`; unlike NumPy, both INCLUDE `stop`";
    "derivative" => ["gradient"] "use `gradient(v, [h])` with `h = 1/fs`";
    "integral" => ["trapz", "cumtrapz"] "use `trapz(x, y)` for the total or `cumtrapz(x, y)` for the running integral";
    "trapezoid" => ["trapz"] "use `trapz(y)` or `trapz(x, y)`";
    "cumulative_trapezoid" => ["cumtrapz"] "use `cumtrapz(y)` or `cumtrapz(x, y)`; the result starts at 0";
    "interp" => ["interp1"] "use `interp1(x, y, xq)` -- note the order: NumPy writes `interp(xq, x, y)`";
    "analytic" => ["hilbert"] "use `hilbert(x)`, which returns the analytic signal";
    "lowpass" => ["butter", "filtfilt"] "design and apply: `filtfilt(butter(4, \"low\", cutoff, fs), x)`";
    "highpass" => ["butter", "filtfilt"] "design and apply: `filtfilt(butter(4, \"high\", cutoff, fs), x)`";
    "bandpass" => ["butter", "filtfilt"] "design and apply: `filtfilt(butter(4, \"band\", [lo, hi], fs), x)`";
    "bandstop" => ["butter", "filtfilt"] "design and apply: `filtfilt(butter(4, \"stop\", [lo, hi], fs), x)`";
    "firwin" => ["fir1"] "use `fir1(n, cutoff, [kind=\"low\"], [fs=2])`; `n` is the order, one less than the tap count";
    "get_window" => ["window"] "use `window(name, n)`";
    "hanning" => ["hann"] "use `hann(n)`";
    "rfftfreq" => ["rfft"] "build the `rfft` bin frequencies as `(0:floor(n/2)) * fs / n`";
    "concatenate" => ["hstack", "vstack"] "use `hstack(a, b)` or `vstack(a, b)`";

    // ---- file paths (os.path / pathlib / MATLAB fileparts) ----
    "basename" => ["path_name"] "use `path_name(p)`; `path_stem(p)` drops the extension too";
    "dirname" => ["path_parent"] "use `path_parent(p)`";
    "splitext" => ["path_split_ext"] "use `path_split_ext(p)`, which returns `(root, ext)`; the extension has no leading dot";
    "isabs" => ["path_is_absolute"] "use `path_is_absolute(p)`";
    "is_absolute" => ["path_is_absolute"] "use `path_is_absolute(p)`";
    "abspath" => ["path_absolute"] "use `path_absolute(p)`";
    "normpath" => ["path_normalize"] "use `path_normalize(p)`";
    "normalize_path" => ["path_normalize"] "use `path_normalize(p)`";
    "relpath" => ["path_relative_to"] "use `path_relative_to(p, base)`";
    "fileparts" => ["path_parent", "path_stem", "path_extension"] "use `path_parent(p)`, `path_stem(p)` and `path_extension(p)`, or `path_split_ext(p)`";

    "analyze" => ["signal_summary"] "use `signal_summary(x, fs)` for a one-call description of a signal";
    "clean" => ["denoise"] "use `denoise(x, [method=\"savgol\"])` to remove noise";

    // ---- models (scikit-learn style names) ----
    "linear_regression" => ["ols_model"] "use `ols_model(X, y)`, then `model.predict(Xnew)`";
    "LinearRegression" => ["ols_model"] "use `ols_model(X, y)`, then `model.predict(Xnew)`";
    "logistic_regression" => ["logistic_model"] "use `logistic_model(X, y)` (0/1 labels), then `model.predict(Xnew)`";
    "LogisticRegression" => ["logistic_model"] "use `logistic_model(X, y)` (0/1 labels), then `model.predict(Xnew)`";
    "polynomial_regression" => ["polyfit", "polyval", "polynomial_features", "ols_model"]
        "for one input variable use `p = polyfit(x, y, degree)` and `polyval(p, xq)`; for several, `ols_model(polynomial_features(X, degree), y)`";
    "PolynomialFeatures" => ["polynomial_features"] "use `polynomial_features(X, [degree=2])`";
    "ridge_regression" => ["ridge_model"] "use `ridge_model(X, y, alpha)`";
    "Ridge" => ["ridge_model"] "use `ridge_model(X, y, alpha)`";
    "lasso" => ["lasso_model"] "use `lasso_model(X, y, alpha)`";
    "lasso_regression" => ["lasso_model"] "use `lasso_model(X, y, alpha)`";
    "Lasso" => ["lasso_model"] "use `lasso_model(X, y, alpha)`";
    "elastic_net" => ["elastic_net_model"] "use `elastic_net_model(X, y, alpha, l1_ratio=0.5)`";
    "ElasticNet" => ["elastic_net_model"] "use `elastic_net_model(X, y, alpha, l1_ratio=0.5)`";
    "AgglomerativeClustering" => ["agglomerative"] "use `agglomerative(X, k, [linkage=\"ward\"])`";
    "MeanShift" => ["mean_shift"] "use `mean_shift(X, bandwidth)`";
    "balanced_accuracy_score" => ["balanced_accuracy"] "use `balanced_accuracy(y_true, y_pred)`";
    "svm" => ["svm_model"] "use `svm_model(X, y, kernel=\"rbf\", C=1.0)` (two classes)";
    "svc" => ["svm_model"] "use `svm_model(X, y, kernel=\"rbf\", C=1.0)` (two classes)";
    "SVC" => ["svm_model"] "use `svm_model(X, y, kernel=\"rbf\", C=1.0)` (two classes)";
    "svr" => ["svr_model"] "use `svr_model(X, y)`";
    "SVR" => ["svr_model"] "use `svr_model(X, y)`";
    "knn" => ["knn_model"] "use `knn_model(X, y, k, kind=\"classification\")` (or `kind=\"regression\"`)";
    "knn_classifier" => ["knn_model"] "use `knn_model(X, y, k, kind=\"classification\")`";
    "knn_regressor" => ["knn_model"] "use `knn_model(X, y, k, kind=\"regression\")`";
    "KNeighborsClassifier" => ["knn_model"] "use `knn_model(X, y, k, kind=\"classification\")`";
    "KNeighborsRegressor" => ["knn_model"] "use `knn_model(X, y, k, kind=\"regression\")`";
    "decision_tree" => ["tree_model"] "use `tree_model(X, y, kind=\"classification\")` (or `kind=\"regression\"`)";
    "DecisionTreeClassifier" => ["tree_model"] "use `tree_model(X, y, kind=\"classification\")`";
    "DecisionTreeRegressor" => ["tree_model"] "use `tree_model(X, y, kind=\"regression\")`";
    "random_forest" => ["random_forest_model"] "use `random_forest_model(X, y, n_trees, kind=\"classification\")` (or `kind=\"regression\"`)";
    "RandomForestClassifier" => ["random_forest_model"] "use `random_forest_model(X, y, n_trees, kind=\"classification\")`";
    "RandomForestRegressor" => ["random_forest_model"] "use `random_forest_model(X, y, n_trees, kind=\"regression\")`";
    "gradient_boosting" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, n_trees)`";
    "GradientBoostingRegressor" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, n_trees)`";
    "naive_bayes" => ["naive_bayes_model"] "use `naive_bayes_model(X, y)`";
    "GaussianNB" => ["naive_bayes_model"] "use `naive_bayes_model(X, y)`";
    "perceptron" => ["logistic_model"] "Qu has no perceptron; the nearest linear classifier is `logistic_model(X, y)`";
    "neural_network" => ["quick_mlp", "mlp_classifier"]
        "use `quick_mlp(X, y)` for a one-call network, or `mlp_classifier(in_dim, hidden_dims, n_classes)` and train it";
    "mlp" => ["quick_mlp", "mlp_classifier"]
        "use `quick_mlp(X, y)` for a one-call network, or `mlp_classifier(in_dim, hidden_dims, n_classes)` and train it";
    "MLPClassifier" => ["quick_mlp", "mlp_classifier"]
        "use `quick_mlp(X, y)` for a one-call network, or `mlp_classifier(in_dim, hidden_dims, n_classes)` and train it";
    "cnn" => ["simple_cnn"] "see `help(\"simple_cnn\")`";
    "rnn" => ["simple_rnn_classifier"] "see `help(\"simple_rnn_classifier\")`";
    "lda" => ["lda_model"] "use `lda_model(X, y)`";
    "LinearDiscriminantAnalysis" => ["lda_model"] "use `lda_model(X, y)`";
    "qda" => ["qda_model"] "use `qda_model(X, y)`";
    "PLSRegression" => ["pls_model"] "use `pls_model(X, y, k)`";
    "PCA" => ["pca", "pca_model"] "use `pca(X, k)` for the projected data, or `pca_model(X, k)` for a reusable model";
    "t_sne" => ["tsne"] "use `tsne(X, [n_components=2], [perplexity=])`";
    "TSNE" => ["tsne"] "use `tsne(X, [n_components=2], [perplexity=])`";
    "umap" => ["tsne"] "Qu has no UMAP; the nonlinear embedding available is `tsne(X)`";
    "KMeans" => ["kmeans", "kmeans_model"] "use `kmeans(X, k)` for labels, or `kmeans_model(X, k)` for a reusable model";
    "DBSCAN" => ["dbscan"] "use `dbscan(X, eps, min_samples)`";
    "gmm" => ["gmm_model"] "use `gmm_model(X, k)`";
    "GaussianMixture" => ["gmm_model"] "use `gmm_model(X, k)`";

    // ---- metrics ----
    "accuracy_score" => ["accuracy"] "use `accuracy(y_true, y_pred)`";
    "precision_score" => ["precision"] "use `precision(y_true, y_pred)` (macro-averaged over the classes)";
    "recall_score" => ["recall"] "use `recall(y_true, y_pred)` (macro-averaged over the classes)";
    "f1_score" => ["f1"] "use `f1(y_true, y_pred)` (macro-averaged over the classes)";
    "roc_auc_score" => ["roc_auc"] "use `roc_auc(y_true, scores)`";
    "brier_score_loss" => ["brier"] "use `brier(y_true, probability)`";
    "mean_squared_error" => ["mse"] "use `mse(y_true, y_pred)`";
    "root_mean_squared_error" => ["rmse"] "use `rmse(y_true, y_pred)`";
    "mean_absolute_error" => ["mae"] "use `mae(y_true, y_pred)`";
    "r2_score" => ["r2"] "use `r2(y_true, y_pred)`";
    "silhouette_samples" => ["silhouette"] "use `silhouette(X, labels)`";

    // ---- preparation and model selection ----
    "standard_scaler" => ["standardize", "fit_scaler"]
        "use `standardize(X)`, or `fit_scaler(X, method=\"standard\")` to reuse the scaling on new data";
    "StandardScaler" => ["standardize", "fit_scaler"]
        "use `standardize(X)`, or `fit_scaler(X, method=\"standard\")` to reuse the scaling on new data";
    "min_max_scaler" => ["normalize", "fit_scaler"]
        "use `normalize(X)` (min-max), or `fit_scaler(X, method=\"minmax\")` to reuse the scaling on new data";
    "MinMaxScaler" => ["normalize", "fit_scaler"]
        "use `normalize(X)` (min-max), or `fit_scaler(X, method=\"minmax\")` to reuse the scaling on new data";
    "RobustScaler" => ["robust_scale"] "use `robust_scale(X)`";
    "one_hot_encode" => ["one_hot"] "use `one_hot(labels)`, which returns `{matrix, classes}`";
    "OneHotEncoder" => ["one_hot"] "use `one_hot(labels)`, which returns `{matrix, classes}`";
    "LabelEncoder" => ["label_encode"] "use `label_encode(labels)`, which returns `{codes, classes}`";
    "SimpleImputer" => ["impute"] "use `impute(X, \"mean\")`";
    "make_pipeline" => ["pipeline"] "use `pipeline(\"stage1\", ..., \"final_model\")`, then `.fit(X, y)`";
    "cross_val_score" => ["cross_val"] "use `cross_val(fit, X, y)`, whose `.scores` holds the per-fold values";
    "cross_validate" => ["cross_val"] "use `cross_val(fit, X, y)`";
    "GridSearchCV" => ["grid_search"] "use `grid_search(fit, X, y, grid)`";
    "KFold" => ["kfold"] "use `kfold(n, k)`";

    // ---- the pdf module ----
    "pdf.text" => ["pdf.extract_text"] "use `pdf.extract_text(src)`";
    "pdf.count_pages" => ["pdf.page_count"] "use `pdf.page_count(src)`";
    "pdf.metadata" => ["pdf.info", "pdf.set_metadata"] "use `pdf.info(src)` to read it (`pdf.set_metadata` writes it)";
    "pdf.to_images" => ["pdf.render"] "use `pdf.render(src, page=1, dpi=150)`, one page per call";
    "pdf.split" => ["pdf.split_every", "pdf.split_at"]
        "use `pdf.split_every(src, n)` for chunks of n pages, or `pdf.split_at(src, index)` for two documents";
    "pdf.extract_page" => ["pdf.extract_pages"] "use `pdf.extract_pages(src, pages)`, with a page number or a list of them";
    "pdf.get_images" => ["pdf.images", "pdf.extract_image"]
        "use `pdf.images(src)` to list them and `pdf.extract_image(src, page, index)` to decode one";
};

/// The hint for an unknown name, if there is one. Accepts both `pdf.text`
/// and the internal `pdf::text`.
pub fn hint_for(name: &str) -> Option<&'static Hint> {
    let dotted;
    let key = if name.contains("::") {
        dotted = name.replace("::", ".");
        dotted.as_str()
    } else {
        name
    };
    HINTS.iter().find(|h| h.name == key)
}

/// Libraries and conventional module names people try to `import` for
/// functions that are built into Qu.
pub const BUILT_IN_NOT_A_MODULE: &[&str] = &[
    "dsp", "linalg", "machine_learning", "math", "ml", "numpy", "scipy", "signal", "sklearn", "statistics", "stats",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BUILTIN_NAMES, MODULE_EXPORTS};

    fn exists(name: &str) -> bool {
        match name.split_once('.') {
            Some((module, function)) => MODULE_EXPORTS
                .iter()
                .any(|(m, fs)| *m == module && fs.contains(&function)),
            None => BUILTIN_NAMES.contains(&name),
        }
    }

    #[test]
    fn every_target_exists() {
        for h in HINTS {
            assert!(!h.targets.is_empty(), "{} names no target", h.name);
            for t in h.targets {
                assert!(exists(t), "hint for `{}` points at `{t}`, which does not exist", h.name);
            }
        }
    }

    #[test]
    fn no_real_function_is_hinted() {
        for h in HINTS {
            assert!(!exists(h.name), "`{}` is a real function and must not carry a hint", h.name);
        }
    }

    #[test]
    fn the_text_names_every_target() {
        for h in HINTS {
            for t in h.targets {
                assert!(h.text.contains(t), "hint for `{}` does not mention `{t}`: {}", h.name, h.text);
            }
        }
    }

    #[test]
    fn names_are_unique() {
        let mut names: Vec<&str> = HINTS.iter().map(|h| h.name).collect();
        names.sort_unstable();
        for pair in names.windows(2) {
            assert_ne!(pair[0], pair[1], "duplicate hint");
        }
    }

    #[test]
    fn the_existence_check_can_fail() {
        assert!(!exists("savgol_filter"));
        assert!(!exists("pdf.text"));
        assert!(exists("savgol"));
        assert!(exists("pdf.extract_text"));
    }
}
