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

    // ---- folders of the user ----
    "expanduser" => ["path_absolute"] "a path may begin with `~/` as it is; `path_absolute(\"~/x\")` writes it out";
    "home" => ["user_folder"] "use `user_folder(\"home\")`, or begin a path with `~/`";
    "homedir" => ["user_folder"] "use `user_folder(\"home\")`, or begin a path with `~/`";
    "home_dir" => ["user_folder"] "use `user_folder(\"home\")`, or begin a path with `~/`";
    "userhome" => ["user_folder"] "use `user_folder(\"home\")`, or begin a path with `~/`";
    "user_home" => ["user_folder"] "use `user_folder(\"home\")`, or begin a path with `~/`";
    "home_folder" => ["user_folder"] "use `user_folder(\"home\")`, or begin a path with `~/`";
    "path_home" => ["user_folder"] "use `user_folder(\"home\")`, or begin a path with `~/`";
    "documents" => ["user_folder"] "use `user_folder(\"documents\")`, or begin a path with `documents:/`";
    "documents_dir" => ["user_folder"] "use `user_folder(\"documents\")`, or begin a path with `documents:/`";
    "documents_folder" => ["user_folder"] "use `user_folder(\"documents\")`, or begin a path with `documents:/`";
    "my_documents" => ["user_folder"] "use `user_folder(\"documents\")`, or begin a path with `documents:/`";
    "desktop_dir" => ["user_folder"] "use `user_folder(\"desktop\")`, or begin a path with `desktop:/`";
    "desktop_folder" => ["user_folder"] "use `user_folder(\"desktop\")`, or begin a path with `desktop:/`";
    "downloads_dir" => ["user_folder"] "use `user_folder(\"downloads\")`, or begin a path with `downloads:/`";
    "downloads_folder" => ["user_folder"] "use `user_folder(\"downloads\")`, or begin a path with `downloads:/`";
    "pictures_folder" => ["user_folder"] "use `user_folder(\"pictures\")`, or begin a path with `pictures:/`";
    "temp_dir" => ["user_folder"] "use `user_folder(\"temp\")`, or begin a path with `temp:/`";
    "tempdir" => ["user_folder"] "use `user_folder(\"temp\")`, or begin a path with `temp:/`";
    "tmpdir" => ["user_folder"] "use `user_folder(\"temp\")`, or begin a path with `temp:/`";
    "tmp_dir" => ["user_folder"] "use `user_folder(\"temp\")`, or begin a path with `temp:/`";
    "temp_folder" => ["user_folder"] "use `user_folder(\"temp\")`, or begin a path with `temp:/`";
    "gettempdir" => ["user_folder"] "use `user_folder(\"temp\")`, or begin a path with `temp:/`";
    "app_data" => ["user_folder"] "use `user_folder(\"settings\")`, or begin a path with `settings:/`";
    "appdata" => ["user_folder"] "use `user_folder(\"settings\")`, or begin a path with `settings:/`";
    "config_dir" => ["user_folder"] "use `user_folder(\"settings\")`, or begin a path with `settings:/`";
    "settings_folder" => ["user_folder"] "use `user_folder(\"settings\")`, or begin a path with `settings:/`";
    "cache_dir" => ["user_folder"] "use `user_folder(\"cache\")`, or begin a path with `cache:/`";
    "cache_folder" => ["user_folder"] "use `user_folder(\"cache\")`, or begin a path with `cache:/`";
    "make_dir" => ["mkdir"] "use `mkdir(path)`";
    "makedirs" => ["mkdir"] "use `mkdir(path)`";
    "create_dir" => ["mkdir"] "use `mkdir(path)`";
    "create_folder" => ["mkdir"] "use `mkdir(path)`";
    "make_folder" => ["mkdir"] "use `mkdir(path)`";
    "new_folder" => ["mkdir"] "use `mkdir(path)`";
    "special_folder" => ["user_folder"] "use `user_folder(\"documents\")`, or begin a path with `documents:/`";
    "known_folder" => ["user_folder"] "use `user_folder(\"documents\")`, or begin a path with `documents:/`";
    "get_folder_path" => ["user_folder"] "use `user_folder(\"documents\")`, or begin a path with `documents:/`";
    "tempname" => ["tmp_file"] "use `tmp_file()`, a new empty file, or a path that begins with `temp:/`";
    "tempfile" => ["tmp_file"] "use `tmp_file()`, a new empty file, or a path that begins with `temp:/`";
    "temp_file" => ["tmp_file"] "use `tmp_file()`, a new empty file, or a path that begins with `temp:/`";
    "mktemp" => ["tmp_file"] "use `tmp_file()`, a new empty file, or a path that begins with `temp:/`";
    "mkstemp" => ["tmp_file"] "use `tmp_file()`, a new empty file, or a path that begins with `temp:/`";
    // ---- models (scikit-learn style names) ----
    "linear_regression" => ["ols_model"] "use `ols_model(X, y)`, then `model.predict(Xnew)`";
    "LinearRegression" => ["ols_model"] "use `ols_model(X, y)`, then `model.predict(Xnew)`";
    "logistic_regression" => ["logistic_model"] "use `logistic_model(X, y)`, then `model.predict(Xnew)`; `proba=true` gives probabilities";
    "LogisticRegression" => ["logistic_model"] "use `logistic_model(X, y)`, then `model.predict(Xnew)`; `proba=true` gives probabilities";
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
    "svm" => ["svm_model"] "use `svm_model(X, y, kernel=\"rbf\", C=1.0)`";
    "svc" => ["svm_model"] "use `svm_model(X, y, kernel=\"rbf\", C=1.0)`";
    "SVC" => ["svm_model"] "use `svm_model(X, y, kernel=\"rbf\", C=1.0)`";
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
    "gradient_boosting" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y)`";
    "GradientBoostingRegressor" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"regression\")`";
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

    // ---- MATLAB ----
    "fprintf" => ["print", "printf"] "use `print(\"n = {n}\")`; `printf(\"%d\\n\", n)` works as well";
    "num2str" => ["str"] "use `str(x)`, or write the number into a text: `\"n = {n:.3f}\"`";
    "int2str" => ["str", "round"] "use `str(round(x))`";
    "fitcknn" => ["knn_model"] "use `knn_model(X, y, k, kind=\"classification\")`";
    "kNN" => ["knn_model"] "use `knn_model(X, y, k, kind=\"classification\")` (or `kind=\"regression\"`)";
    "linreg" => ["ols_model"] "use `ols_model(X, y)`, then `model.predict(Xnew)`";
    "table2array" => ["table"] "write `t as matrix`; a function that needs a matrix also takes a `table` of numbers as it is";
    "jsondecode" => ["parse_json"] "use `parse_json(s)`";
    "jsonencode" => ["to_json"] "use `to_json(x)`";
    "str2num" => ["to_float"] "use `to_float(s)`";
    "str2double" => ["to_float"] "use `to_float(s)`";
    "strsplit" => ["split"] "use `split(s, \",\")`";
    "strjoin" => ["join"] "use `join(list, \",\")`";
    "strcat" => ["join"] "put texts together with `a + b`, a whole list with `join(list, \"\")`";
    "strrep" => ["replace"] "use `replace(s, old, new)`";
    "strtrim" => ["trim"] "use `trim(s)`";
    "strcmpi" => ["lower"] "use `lower(a) == lower(b)`";
    "strfind" => ["contains", "regex_find_all"] "use `contains(s, \"text\")` for yes or no, `regex_find_all(s, pattern)` for every match";
    "regexprep" => ["regex_replace"] "use `regex_replace(s, pattern, new)`";
    "regexp" => ["regex_match", "regex_find_all"] "use `regex_match(s, pattern)` for yes or no, `regex_find_all(s, pattern)` for every match";
    "isempty" => ["length"] "use `length(x) == 0`";
    "ndims" => ["shape"] "use `shape(x)`, which gives rows and columns";
    "cellfun" => ["map"] "use `map(list, x => f(x))`";
    "arrayfun" => ["map"] "use `map(x, v => f(v))`, or give the whole array to the function";
    "struct" => ["has_key"] "write a record: `s = {a = 1, b = \"text\"}`, then `s.a`; `has_key(s, \"a\")` asks for a field";
    "containers" => ["dict"] "use `d = dict()`, then `d[\"key\"] = 1`";
    "cell" => ["append"] "use a list: `c = []`, then `c = append(c, x)`";
    "isfield" => ["has_key"] "use `has_key(s, \"name\")`";
    "fieldnames" => ["keys"] "use `keys(s)`";
    "horzcat" => ["hstack"] "use `[a, b]` or `hstack(a, b)`";
    "vertcat" => ["vstack"] "use `[a; b]` or `vstack(a, b)`";
    "mldivide" => ["solve"] "use `A \\ b` or `solve(A, b)`";
    "linsolve" => ["solve"] "use `A \\ b` or `solve(A, b)`";
    "fminsearch" => ["minimize"] "use `minimize(f, x0, method=\"nelder-mead\").params`";
    "fminunc" => ["minimize"] "use `minimize(f, x0).params`";
    "quadgk" => ["quad"] "use `quad(f, a, b)`";
    "ode15s" => ["ode_stiff"] "use `ode_stiff(f, [t0, t1], y0)`";
    "pwelch" => ["welch"] "use `welch(x, fs)`";
    "besself" => ["bessel"] "use `bessel(n, \"low\", cutoff, fs)`";
    "iirnotch" => ["notch"] "use `notch(f0, q, fs)`";
    "zplane" => ["pzplot"] "use `pzplot(filt)`";
    "saveas" => ["savefig"] "use `savefig(\"name.png\")`";
    "csvread" => ["read_csv"] "use `read_csv(path, headers=false) as matrix`";
    "readtable" => ["read_csv"] "use `read_csv(path)`";
    "readmatrix" => ["read_csv"] "use `read_csv(path, headers=false) as matrix`";
    "read_matrix" => ["read_csv"] "use `read_csv(path, headers=false) as matrix`";
    "csvwrite" => ["write_csv"] "use `write_csv(table, path)`";
    "writetable" => ["write_csv"] "use `write_csv(table, path)`";
    "fclose" => ["close"] "use `f.close()`";
    "warning" => ["warn"] "use `warn(\"text\")`";
    "throw" => ["error"] "use `error(\"text\")`";
    "raise" => ["error"] "use `error(\"text\")`";
    "rethrow" => ["error"] "use `error(e.message)`";

    // ---- Python ----
    "int" => ["to_int"] "use `to_int(x)`";
    "float" => ["to_float"] "use `to_float(x)`";
    "bool" => ["to_bool"] "use `to_bool(x)`";
    "number" => ["to_float"] "use `to_float(s)`";
    "to_number" => ["to_float"] "use `to_float(s)`";
    "parse_number" => ["to_float"] "use `to_float(s)`";
    "parse_float" => ["to_float"] "use `to_float(s)`";
    "parseFloat" => ["to_float"] "use `to_float(s)`";
    "parse_int" => ["to_int"] "use `to_int(s)`";
    "parseInt" => ["to_int"] "use `to_int(s)`";
    "json_loads" => ["parse_json"] "use `parse_json(s)`";
    "json_parse" => ["parse_json"] "use `parse_json(s)`";
    "json_dumps" => ["to_json"] "use `to_json(x)`";
    "to_matrix" => ["table"] "write `t as matrix`; a function that needs a matrix also takes a `table` of numbers as it is";
    "as_matrix" => ["table"] "write `t as matrix`; a function that needs a matrix also takes a `table` of numbers as it is";
    "to_numpy" => ["table"] "write `t as matrix`; a function that needs a matrix also takes a `table` of numbers as it is";
    "double" => ["to_float"] "every number is one already; from a text, `to_float(s)`";
    "sorted" => ["sort"] "use `sort(x)`";
    "reversed" => ["reverse"] "use `reverse(x)`";
    "enumerate" => ["length"] "write `for k in 0 to length(x)-1`, and in it `v = x[k]`";
    "isinstance" => ["type"] "use `type(x) == \"vector\"`";
    "startswith" => ["starts_with"] "use `starts_with(s, \"a\")`";
    "endswith" => ["ends_with"] "use `ends_with(s, \"a\")`";
    "strip" => ["trim"] "use `trim(s)`";
    "average" => ["mean"] "use `mean(x)`";
    "nanmean" => ["mean"] "use `mean(x, on_invalid=\"ignore\")`";
    "nanstd" => ["std"] "use `std(x, on_invalid=\"ignore\")`";
    "nanmax" => ["max"] "use `max(x, on_invalid=\"ignore\")`";
    "nanmin" => ["min"] "use `min(x, on_invalid=\"ignore\")`";
    "ptp" => ["max", "min"] "use `max(x) - min(x)`";
    "loadtxt" => ["read_csv"] "use `read_csv(path, headers=false) as matrix`";
    "genfromtxt" => ["read_csv"] "use `read_csv(path)`, which gives a table";
    "to_csv" => ["write_csv"] "use `write_csv(table, path)`";
    "groupby" => ["group_by_agg"] "use `group_by_agg(t, \"group\", \"value\", \"mean\")`";
    "group_by" => ["group_by_agg"] "use `group_by_agg(t, \"group\", \"value\", \"mean\")`";
    "groupsummary" => ["group_by_agg"] "use `group_by_agg(t, \"group\", \"value\", \"mean\")`";
    "summarise" => ["group_by_agg"] "use `group_by_agg(t, \"group\", {low = (\"v\", \"min\"), high = (\"v\", \"max\")})`";
    "summarize" => ["group_by_agg"] "use `group_by_agg(t, \"group\", {low = (\"v\", \"min\"), high = (\"v\", \"max\")})`";
    "splitapply" => ["group_by_agg"] "use `group_by_agg(t, \"group\", \"value\", f)` with a function `f` of the values of a group";
    "varfun" => ["group_by_agg"] "use `group_by_agg(t, \"group\", \"value\", f)` with a function `f` of the values of a group";
    "merge" => ["join"] "use `join(a, b, \"id\", how=\"left\")`";
    "innerjoin" => ["join"] "use `join(a, b, \"id\")`";
    "outerjoin" => ["join"] "use `join(a, b, \"id\", how=\"outer\")`";
    "inner_join" => ["join"] "use `join(a, b, \"id\")`";
    "left_join" => ["join"] "use `join(a, b, \"id\", how=\"left\")`";
    "right_join" => ["join"] "use `join(a, b, \"id\", how=\"right\")`";
    "full_join" => ["join"] "use `join(a, b, \"id\", how=\"outer\")`";
    "anti_join" => ["join"] "use `join(a, b, \"id\", how=\"anti\")`";
    "pivot_table" => ["pivot"] "use `pivot(t, \"rows\", \"columns\", \"values\", \"mean\")`";
    "pivot_wider" => ["pivot"] "use `pivot(t, \"rows\", \"columns\", \"values\")`";
    "pivot_longer" => ["melt"] "use `melt(t, \"id\")`, which makes a row of each cell and keeps `id`";
    "unpivot" => ["melt"] "use `melt(t, \"id\")`, which makes a row of each cell and keeps `id`";
    "sort_values" => ["sort_by"] "use `sort_by(t, \"v\", descending=true)`";
    "arrange" => ["sort_by"] "use `sort_by(t, \"v\", descending=true)`";
    "drop_duplicates" => ["distinct"] "use `distinct(t)`, or `distinct(t, \"id\")` to look at one column";
    "sortrows" => ["sort_by", "argsort"] "use `sort_by(t, \"v\")` for a table and `M[argsort(M[:, 0]), :]` for a matrix";
    "concat" => ["vstack", "hstack", "extend"] "use `extend(a, b)` for two lists, `vstack(a, b)` or `[a; b]` for rows below rows, `hstack(a, b)` for columns beside columns";
    "isna" => ["isnan"] "use `isnan(x)`; an empty cell of a text column is `x == \"\"`";
    "isnull" => ["isnan"] "use `isnan(x)`; an empty cell of a text column is `x == \"\"`";
    "bind_rows" => ["vstack"] "use `vstack(a, b)`";
    "mutate" => ["insert_column"] "write the column: `t.power = t.u * t.i` (`insert_column` puts it at a place)";
    "rename_column" => ["rename"] "use `rename(t, \"old\", \"new\")`";
    "renamevars" => ["rename"] "use `rename(t, \"old\", \"new\")`";
    "rmmissing" => ["dropna"] "use `dropna(x)`, for a vector, a list or a table";
    "drop_na" => ["dropna"] "use `dropna(t)`";
    "iloc" => ["at"] "write the places in brackets, `t[0:9]` or `t[2, \"v\"]` (`at(t, i)` is one row)";
    "loc" => ["filter"] "write the condition in brackets, `t[t.v > 1, \"v\"]` (`filter(t, t.v > 1)` is the same)";
    "solve_ivp" => ["ode45"] "use `ode45(f, [t0, t1], y0)`";
    "odeint" => ["ode45"] "use `ode45(f, [t0, t1], y0)`";
    "interp1d" => ["interp1"] "use `interp1(x, y, xq)`";
    "CubicSpline" => ["cubic_spline", "interp_eval"] "use `s = cubic_spline(x, y)`, then `interp_eval(s, xq)`";
    "UnivariateSpline" => ["cubic_spline", "interp_eval"] "use `s = cubic_spline(x, y)`, then `interp_eval(s, xq)`";
    "iirfilter" => ["butter", "cheby1", "cheby2", "ellip", "bessel"] "use `butter(n, \"low\", cutoff, fs)`; `cheby1`, `cheby2`, `ellip` and `bessel` are there as well";
    "wiener" => ["remove_noise"] "use `remove_noise(x, method=\"wiener\")`";
    "pdist" => ["distances"] "use `distances(X)`";
    "pdist2" => ["distances"] "use `distances(X, Y)`";
    "cdist" => ["distances"] "use `distances(X, Y)`";
    "squareform" => ["distances"] "`distances(X)` gives the square matrix already";
    "pairwise_distances" => ["distances"] "use `distances(X, Y)`";
    "euclidean_distances" => ["distances"] "use `distances(X, Y)`";
    "distance_matrix" => ["distances"] "use `distances(X, Y)`";
    "block_diag" => ["blkdiag"] "use `blkdiag(A, B)`";
    "unravel_index" => ["ind2sub"] "use `ind2sub(size(M), k)`: `.row` and `.col`";
    "ravel_multi_index" => ["sub2ind"] "use `sub2ind(size(M), r, c)`";
    "histc" => ["histcounts"] "use `histcounts(x, edges).counts`";
    "discretize" => ["searchsorted"] "use `searchsorted(edges, x, side=\"right\")`";
    "tplquad" => ["integral3"] "use `integral3(f, x0, x1, y0, y1, z0, z1)`";
    "triplequad" => ["integral3"] "use `integral3(f, x0, x1, y0, y1, z0, z1)`";
    "cophenet" => ["linkage"] "use `linkage(X)`: `.height` holds the distances of the merges";
    "fcluster" => ["agglomerative"] "use `agglomerative(X, k)` or `agglomerative(X, height=2.5)`";
    "cutree" => ["agglomerative"] "use `agglomerative(X, k)` or `agglomerative(X, height=2.5)`";
    "clusterdata" => ["agglomerative"] "use `agglomerative(X, k)`";
    "hclust" => ["linkage", "dendrogram"] "use `linkage(X)` and `dendrogram(X)`";
    "probplot" => ["qqplot"] "use `qqplot(x)`";
    "normplot" => ["qqplot"] "use `qqplot(x)`";
    "qqnorm" => ["qqplot"] "use `qqplot(x)`";
    "tapply" => ["accumarray", "group_by_agg"] "use `accumarray(index, values, f)`, or `group_by_agg` for a table";
    "nonzero" => ["find"] "use `find(M > 4)`";
    "argwhere" => ["find"] "use `find(M > 4)`";
    "count_nonzero" => ["nnz"] "use `nnz(x)`";
    "pearsonr" => ["corr", "corr_test"] "use `corr(x, y)`; `corr_test(x, y)` gives a p-value, too";
    "ttest2" => ["ttest"] "use `ttest(x, y)`; it allows for different spreads, `equal_var=true` is one spread for both";
    "ttest_ind" => ["ttest"] "use `ttest(x, y)`; it allows for different spreads, `equal_var=true` is one spread for both";
    "ttest_1samp" => ["ttest"] "use `ttest(x, mu=5)`";
    "ttest_rel" => ["ttest"] "use `ttest(x, y, paired=true)`";
    "t_test" => ["ttest"] "use `ttest(x, y)`";
    "anova1" => ["anova", "compare_groups"] "use `anova(a, b, c)` or `anova(values, group=names)`; `compare_groups` says which ones differ";
    "f_oneway" => ["anova"] "use `anova(a, b, c)`";
    "aov" => ["anova"] "use `anova(values, group=names)`";
    "multcompare" => ["compare_groups"] "use `compare_groups(a, b, c)`";
    "tukey_hsd" => ["compare_groups"] "use `compare_groups(a, b, c)`";
    "pairwise_tukeyhsd" => ["compare_groups"] "use `compare_groups(values, group=names)`";
    "mannwhitneyu" => ["ranksum"] "use `ranksum(x, y)`";
    "ranksums" => ["ranksum"] "use `ranksum(x, y)`";
    "wilcoxon" => ["signrank", "ranksum"] "use `signrank(x, y)` for pairs, `ranksum(x, y)` for two samples";
    "kruskalwallis" => ["kruskal"] "use `kruskal(a, b, c)`";
    "kstest2" => ["kstest"] "use `kstest(x, y)`";
    "ks_2samp" => ["kstest"] "use `kstest(x, y)`";
    "ks_1samp" => ["kstest"] "use `kstest(x, v => normcdf(v, 5, 2))`";
    "swtest" => ["shapiro"] "use `shapiro(x)`";
    "normaltest" => ["shapiro"] "use `shapiro(x)`";
    "lillietest" => ["shapiro"] "use `shapiro(x)`";
    "jbtest" => ["shapiro"] "use `shapiro(x)`";
    "adtest" => ["shapiro"] "use `shapiro(x)`";
    "vartestn" => ["levene"] "use `levene(a, b, c)`";
    "vartest2" => ["levene"] "use `levene(a, b)`";
    "bartlett" => ["levene"] "use `levene(a, b, c)`";
    "chi2_contingency" => ["chi2test"] "use `chi2test(M)`";
    "chi2gof" => ["chi2test"] "use `chi2test(counts, expected)`";
    "fishertest" => ["fisher_exact"] "use `fisher_exact(M)`";
    "spearmanr" => ["corr_test"] "use `corr_test(x, y, method=\"spearman\")`";
    "kendalltau" => ["corr_test"] "use `corr_test(x, y, method=\"kendall\")`";
    "multipletests" => ["adjust_p"] "use `adjust_p(p)`";
    "mafdr" => ["adjust_p"] "use `adjust_p(p, method=\"fdr\")`";
    "bootci" => ["bootstrap"] "use `bootstrap(x, median)`";
    "bootstrp" => ["bootstrap"] "use `bootstrap(x, median)`";
    "linregress" => ["polyfit"] "use `p = polyfit(x, y, 1)`: `p[0]` is the slope, `p[1]` the intercept";
    "zscore" => ["standardize"] "use `standardize(x)`";
    "GradientBoostingClassifier" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"classification\")`";
    "HistGradientBoostingClassifier" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"classification\")`";
    "XGBClassifier" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"classification\")`";
    "LGBMClassifier" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"classification\")`";
    "CatBoostClassifier" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"classification\")`";
    "fitcensemble" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"classification\")`";
    "HistGradientBoostingRegressor" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"regression\")`";
    "XGBRegressor" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"regression\")`";
    "LGBMRegressor" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"regression\")`";
    "CatBoostRegressor" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"regression\")`";
    "fitrensemble" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y, kind=\"regression\")`";
    "xgboost" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y)`";
    "lightgbm" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y)`";
    "catboost" => ["gradient_boosting_model"] "use `gradient_boosting_model(X, y)`";
    "perf_counter" => ["tic", "toc"] "use `tic()` before and `toc()` after";
    "axhline" => ["hline"] "use `hline(y)`";
    "axvline" => ["vline"] "use `vline(x)`";
    "violinplot" => ["violin"] "use `violin(data)`";
    "subplots" => ["subplot"] "use `subplot(rows, cols, k)` before each plot";
    "suptitle" => ["title"] "use `title(text)` in each panel";
    "open" => ["fopen", "read_all_text"] "use `read_all_text(path)` for the whole text, `fopen(path)` to go through it";

    // ---- both, second list ----
    "prctile" => ["percentile"] "use `percentile(x, 90)`";
    "nthroot" => ["sqrt"] "use `x^(1/n)`; `sqrt(x)` for the square root";
    "movmax" => ["rolling_max"] "use `rolling_max(x, [window=5])`";
    "movmin" => ["rolling_min"] "use `rolling_min(x, [window=5])`";
    "conv2" => ["conv2d"] "use `conv2d(A, K)`";
    "dblquad" => ["integral2"] "use `integral2((x, y) => ..., x0, x1, y0, y1)`";
    "lsqcurvefit" => ["curve_fit"] "use `curve_fit((x, a, b) => a*x + b, x, y, [1, 1]).params`";
    "lsqnonlin" => ["least_squares"] "use `least_squares(f, p0)`";
    "idivide" => ["floor"] "use `floor(a / b)`";
    "floor_div" => ["floor"] "use `floor(a / b)`";
    "divmod" => ["floor"] "use `floor(a / b)` and `a mod b`";
    "perms" => ["permutations"] "use `permutations(list)`";
    "peak2peak" => ["max", "min"] "use `max(x) - min(x)`";
    "peak2rms" => ["crest_factor"] "use `crest_factor(x)`";
    "rescale" => ["normalize"] "use `normalize(x)` for 0 to 1";
    "fillmissing" => ["fill_missing"] "use `fill_missing(x)`";
    "ravel" => ["flatten"] "use `flatten(A)`";
    "squeeze" => ["flatten"] "a matrix has two dimensions at most; `flatten(A)` makes a vector";
    "ndgrid" => ["meshgrid"] "use `g = meshgrid(x, y)`, then `g.x` and `g.y`";
    "gammaln" => ["lgamma"] "use `lgamma(x)`";
    "tukeywin" => ["window"] "use `window(\"tukey\", n)`";
    "flattopwin" => ["window"] "use `window(\"flattop\", n)`";
    "gausswin" => ["window"] "use `window(\"gaussian\", n, std=n/5)`";
    "grpdelay" => ["group_delay"] "use `group_delay(filt)`";
    "zfill" => ["pad_left"] "use `pad_left(s, 5, \"0\")`, or `\"{n:05d}\"` for a number";
    "digitize" => ["searchsorted"] "use `searchsorted(edges, x, side=\"right\")`";
    "randsample" => ["choice"] "use `choice(x, k, replace=false)`";
    "datasample" => ["choice"] "use `choice(x, k)`";
    "ismember" => ["isin"] "use `isin(x, values)`";
    "permutation" => ["randperm", "shuffle"] "use `randperm(n)` for positions, `shuffle(x)` for the elements";
    "randint" => ["randi"] "use `randi(lo, hi)`, both ends included";
    "exist" => ["exists"] "use `exists(\"x\")`";
    "isnumeric" => ["type"] "use `type(x) == \"number\"` or `\"vector\"`";
    "ischar" => ["type"] "use `type(x) == \"string\"`";
    "islogical" => ["type"] "use `type(x) == \"bool\"` or `\"mask\"`";
    "iscell" => ["type"] "use `type(x) == \"list\"`";
    "feval" => ["map"] "call the function value itself: `f(x)`; for every element `map(x, f)`";
    "str2func" => ["map"] "a function is a value: `f = x => x^2`, then `f(3)` or `map(x, f)`";
    "regress" => ["ols_model"] "use `ols_model(X, y)`";
    "fitlm" => ["ols_model"] "use `ols_model(X, y)`";
    "tf2ss" => ["lti_to_ss", "lti_tf"] "use `lti_to_ss(lti_tf(b, a))`";
    "ss2tf" => ["lti_to_tf", "lti_ss"] "use `lti_to_tf(lti_ss(A, B, C, D))`";
    "zp2tf" => ["lti_to_tf", "lti_zpk"] "use `lti_to_tf(lti_zpk(z, p, k))`";
    "tf2zp" => ["lti_to_zpk", "lti_tf"] "use `lti_to_zpk(lti_tf(b, a))`";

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

/// What to say about a word that stands for a value elsewhere.
pub fn word_hint(name: &str) -> Option<&'static str> {
    Some(match name {
        "None" | "nil" | "Null" | "NULL" | "undefined" | "missing" => "no value is `none`",
        "True" | "TRUE" => "in Qu this is `true`",
        "False" | "FALSE" => "in Qu this is `false`",
        "NaN" | "NAN" => "in Qu this is `nan`",
        "Inf" | "INF" | "Infinity" | "infinity" => "in Qu this is `inf`",
        "np" | "numpy" | "math" | "scipy" | "sp" | "plt" | "pd" | "pandas" | "torch" | "sklearn" | "xgb" | "lgb" | "matplotlib" | "pyplot" => {
            "Qu's functions are called without a prefix: `zeros(3)`, `sin(x)`, `plot(x, y)`"
        }
        "pass" => "an empty block needs no word for it: leave it empty",
        "self" | "this" => "a function gets everything it works on as an argument",
        _ => return None,
    })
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
