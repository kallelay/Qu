//! `m.predict(X, proba=true)`: how sure a classifier is, for every row.
//!
//! Two classes give one number per row, the probability of the larger label,
//! which is what `roc_curve` and `brier` take. More give a matrix with a
//! column for each entry of `m.classes`. A `gmm_model` gives the share of each
//! group.
use super::*;

/// From log scores (known up to a common term) to probabilities.
fn from_logs(scores: &mut [f64]) {
    let top = scores.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    scores.iter_mut().for_each(|s| *s = (*s - top).exp());
    let sum: f64 = scores.iter().sum();
    scores.iter_mut().for_each(|s| *s /= sum);
}

fn matrix(m: &ModelHandle, name: &str) -> R<Matrix> {
    match m.field(name) {
        Some(Value::Mat(v)) => Ok((**v).clone()),
        _ => e(format!("predict: the {} model is missing its {name} field", m.kind)),
    }
}

fn numbers(m: &ModelHandle, name: &str) -> R<Vec<f64>> {
    match m.field(name) {
        Some(v) => to_vec(v),
        None => e(format!("predict: the {} model is missing its {name} field", m.kind)),
    }
}

fn same_columns(m: &ModelHandle, want: usize, x: &Matrix) -> R<()> {
    if x.cols() != want {
        return e(format!("predict: model was fit on {want} feature(s), input has {}", x.cols()));
    }
    let _ = m;
    Ok(())
}

pub(super) fn labels_in(y: &[f64]) -> Vec<f64> {
    let mut classes = y.to_vec();
    classes.sort_by(f64::total_cmp);
    classes.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    classes
}

fn share(classes: &[f64], votes: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut out = vec![0.0; classes.len()];
    let mut n = 0.0;
    for v in votes {
        n += 1.0;
        if let Some(c) = classes.iter().position(|c| (c - v).abs() < 1e-9) {
            out[c] += 1.0;
        }
    }
    out.iter_mut().for_each(|v| *v /= n);
    out
}

/// The leaf a row ends in.
pub(super) fn leaf(tree: &TreeArrays, row: &[f64]) -> usize {
    let mut node = 0;
    while tree.children_left[node] >= 0.0 {
        let left = row[tree.feature[node] as usize] <= tree.threshold[node];
        node = if left { tree.children_left[node] } else { tree.children_right[node] } as usize;
    }
    node
}

/// For each node of a tree the share of the classes among the training rows
/// that ended there: what a leaf knows beyond its majority.
pub(super) fn leaf_share(tree: &TreeArrays, x: &Matrix, y: &[f64], classes: &[f64]) -> Matrix {
    let mut out = Matrix::zeros(tree.feature.len(), classes.len());
    let mut n = vec![0.0; tree.feature.len()];
    for (r, v) in y.iter().enumerate() {
        let at = leaf(tree, &matrix_row(x, r));
        n[at] += 1.0;
        if let Some(c) = classes.iter().position(|c| (c - v).abs() < 1e-9) {
            let _ = out.set(at, c, out.get(at, c).unwrap_or(0.0) + 1.0);
        }
    }
    for (at, n) in n.iter().enumerate().filter(|(_, n)| **n > 0.0) {
        (0..classes.len()).for_each(|c| drop(out.set(at, c, out.get(at, c).unwrap_or(0.0) / n)));
    }
    out
}

/// The log of prior times density for every class: naive Bayes.
pub(super) fn bayes_scores(m: &ModelHandle, x: &Matrix) -> R<Vec<Vec<f64>>> {
    let (means, variances, priors) = (matrix(m, "means")?, matrix(m, "variances")?, numbers(m, "priors")?);
    same_columns(m, means.cols(), x)?;
    let score = |row: &[f64], c: usize| -> f64 {
        let mut s = priors[c].max(1e-300).ln();
        for (j, v) in row.iter().enumerate() {
            let var = variances.get(c, j).unwrap_or(0.0);
            let d = v - means.get(c, j).unwrap_or(0.0);
            s -= 0.5 * ((std::f64::consts::TAU * var).ln() + d * d / var);
        }
        s
    };
    Ok((0..x.rows())
        .map(|r| {
            let row = matrix_row(x, r);
            (0..priors.len()).map(|c| score(&row, c)).collect()
        })
        .collect())
}

/// The classes of a target with a label for each row, or `None` when it is a
/// number to predict. `wanted` is `n_classes=`.
pub(super) fn classes_for_network(f: &str, y: &[f64], wanted: Option<usize>, chooses: impl FnOnce(&[f64]) -> R<bool>) -> R<Option<Vec<f64>>> {
    match wanted {
        None if !chooses(y)? => return Ok(None),
        Some(1) => return Ok(None),
        _ => {}
    }
    let found = labels_in(y);
    let n = wanted.unwrap_or(found.len());
    if n == found.len() {
        return Ok(Some(found));
    }
    // A class that no row has: the labels must say which one it is.
    if found.iter().all(|v| v.fract() == 0.0 && *v >= 0.0 && *v < n as f64) {
        return Ok(Some((0..n).map(|c| c as f64).collect()));
    }
    e(format!("{f}: y has {} different labels, but n_classes={n}", found.len()))
}

/// A network with its classes: `predict` gives labels.
pub(super) fn labelled_network(net: Value, classes: Vec<f64>, n_features: usize) -> R<Value> {
    let losses = as_model(&net)?.field("loss_history").cloned().unwrap_or(Value::Nothing);
    let fields = vec![
        ("net".to_string(), net),
        ("classes".to_string(), Value::Vec(Arc::new(classes))),
        ("n_features".to_string(), Value::Num(n_features as f64)),
        ("loss_history".to_string(), losses),
    ];
    Ok(Value::Model(Arc::new(ModelHandle::new("mlp_classification", fields))))
}

/// `m.fit(X, y)` for such a network: it learns on, with the labels it knows.
pub(super) fn fit_labelled(interp: &mut Interp, m: &ModelHandle, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let (Some(x), Some(y)) = (arg_get(args, 1), arg_get(args, 2)) else { return e("fit(model, X, y) needs a model, X and y") };
    let classes = numbers(m, "classes")?;
    let index = |y: &Value| -> R<Value> {
        let mut index = Vec::new();
        for v in to_vec(y)? {
            let Some(at) = classes.iter().position(|c| (c - v).abs() < 1e-9) else {
                let known: Vec<String> = classes.iter().map(f64::to_string).collect();
                return e(format!("fit: this network has learnt the labels {}, and y has {v}. Its last layer has no place for a new one: train a new network on all the data", known.join(", ")));
            };
            index.push(at as f64);
        }
        Ok(Value::Vec(Arc::new(index)))
    };
    let index_y = index(y)?;
    // The labels to check against are labels as well.
    let mut style = style.to_vec();
    // The `fit` of the network inside reads the options, and refuses those it
    // does not know.
    style.iter().for_each(|(name, _)| mark_style_read(name));
    for (name, v) in style.iter_mut() {
        match v {
            Value::List(pair) if name == "validation" && pair.len() == 2 => *v = Value::List(Arc::new(vec![pair[0].clone(), index(&pair[1])?])),
            Value::Str(s) if name == "loss" && s.as_str() != "cross_entropy" => {
                return e(format!("fit: a network for labels learns with loss=\"cross_entropy\", not \"{s}\""));
            }
            _ => {}
        }
    }
    let width = numbers(m, "n_features")?[0] as usize;
    let rows = x.to_matrix().map_err(|msg| EvalError { msg })?;
    same_columns(m, width, &rows)?;
    let net = m.field("net").cloned().ok_or_else(|| EvalError { msg: "fit: the network is missing".into() })?;
    let net = interp.call_builtin("fit", vec![net, Value::Mat(Arc::new(rows)), index_y], None, style)?;
    labelled_network(net, classes, width)
}

/// The last layer of the network inside, before the softmax.
fn network_scores(m: &ModelHandle, x: &Matrix) -> R<Vec<Vec<f64>>> {
    same_columns(m, numbers(m, "n_features")?[0] as usize, x)?;
    let net = as_model(m.field("net").ok_or_else(|| EvalError { msg: "predict: the network is missing".into() })?)?;
    let Some(Value::List(params)) = net.field("params") else {
        return e("predict: the network has no params");
    };
    let mut rows: Vec<Vec<f64>> = (0..x.rows()).map(|r| matrix_row(x, r)).collect();
    for (i, layer) in params.iter().enumerate() {
        let w = seq_field(layer, "w")?.to_matrix().map_err(|msg| EvalError { msg })?;
        let b = to_vec(&seq_field(layer, "b")?)?;
        for row in rows.iter_mut() {
            let out = (0..w.cols()).map(|k| {
                let s = b[k] + row.iter().enumerate().map(|(j, v)| v * w.get(j, k).unwrap_or(0.0)).sum::<f64>();
                if i + 1 < params.len() && s <= 0.0 { 0.0 } else { s }
            });
            *row = out.collect();
        }
    }
    Ok(rows)
}

/// The label with the largest score, for every row.
pub(super) fn likeliest(m: &ModelHandle, x: &Matrix) -> R<Value> {
    let classes = numbers(m, "classes")?;
    let best = |s: &Vec<f64>| (0..s.len()).fold(0, |b, c| if s[c] > s[b] { c } else { b });
    Ok(Value::Vec(Arc::new(network_scores(m, x)?.iter().map(|s| classes[best(s)]).collect())))
}

/// One row of probabilities per row of `x`, in the order of the classes. A
/// single number per row is the one of the larger of two labels.
fn rows(m: &ModelHandle, x: &Matrix) -> R<Vec<Vec<f64>>> {
    let each = |f: &dyn Fn(&[f64]) -> Vec<f64>| (0..x.rows()).map(|r| f(&matrix_row(x, r))).collect::<Vec<_>>();
    let logs = |mut s: Vec<Vec<f64>>| {
        s.iter_mut().for_each(|s| from_logs(s));
        s
    };
    match m.kind.as_str() {
        "logistic" => logistic_probabilities(m, x),
        "naive_bayes" => Ok(logs(bayes_scores(m, x)?)),
        "lda" | "qda" => Ok(logs(multivariate::class_scores(m, x)?)),
        "gmm" => gmm_shares(x, &matrix(m, "means")?, &matrix(m, "covariances")?, &numbers(m, "weights")?),
        "mlp_classification" => Ok(logs(network_scores(m, x)?)),
        "knn" if matches!(m.field("kind"), Some(Value::Str(s)) if s == "classification") => {
            let (tx, ty) = (matrix(m, "x")?, numbers(m, "y")?);
            same_columns(m, tx.cols(), x)?;
            let k = numbers(m, "k")?[0] as usize;
            let manhattan = matches!(m.field("metric"), Some(Value::Str(s)) if s == "manhattan");
            let (classes, train) = (labels_in(&ty), (0..tx.rows()).map(|r| matrix_row(&tx, r)).collect::<Vec<_>>());
            Ok(each(&|row| share(&classes, knn_neighbours(row, &train, k, manhattan).into_iter().map(|i| ty[i]))))
        }
        "tree_classification" => {
            same_columns(m, numbers(m, "n_features")?[0] as usize, x)?;
            let tree = TreeArrays {
                feature: numbers(m, "feature")?,
                threshold: numbers(m, "threshold")?,
                children_left: numbers(m, "children_left")?,
                children_right: numbers(m, "children_right")?,
                value: numbers(m, "value")?,
            };
            let shares = matrix(m, "leaf_share")?;
            Ok(each(&|row| matrix_row(&shares, leaf(&tree, row))))
        }
        "random_forest_classification" => {
            same_columns(m, numbers(m, "n_features")?[0] as usize, x)?;
            let classes = numbers(m, "classes")?;
            let trees = (0..numbers(m, "n_trees")?[0] as usize).map(|t| forest_tree_at(m, t)).collect::<R<Vec<_>>>()?;
            Ok(each(&|row| share(&classes, trees.iter().map(|t| tree_predict_row(t, row)))))
        }
        "gradient_boosting_classification" if boosting::is(m) => boosting::probabilities(m, x),
        "gradient_boosting_classification" => {
            same_columns(m, numbers(m, "n_features")?[0] as usize, x)?;
            let (rate, start) = (numbers(m, "learning_rate")?[0], numbers(m, "baseline")?[0]);
            let trees = (0..numbers(m, "n_trees")?[0] as usize).map(|t| forest_tree_at(m, t)).collect::<R<Vec<_>>>()?;
            Ok(each(&|row| {
                let f = start + trees.iter().map(|t| rate * tree_predict_row(t, row)).sum::<f64>();
                vec![1.0 / (1.0 + (-f).exp())]
            }))
        }
        "svm" | "svm_multiclass" => e("predict: an SVM draws a boundary and knows no probabilities. Use logistic_model, random_forest_model or lda_model for `proba=true`; for a ROC curve of two classes take the distance to the boundary, m.predict(X, decision=true)"),
        "gaussian_process" => e("predict: a gaussian_process predicts numbers, not classes; `variance=true` says how sure it is"),
        other => e(format!("predict: `proba=true` is for models that choose between classes, not for `{other}`")),
    }
}

/// Whether a row has a missing value.
pub(super) fn gaps(x: &Matrix) -> Vec<bool> {
    let mut out = vec![false; x.rows()];
    let n = x.rows().max(1);
    x.as_slice().iter().enumerate().filter(|(_, v)| v.is_nan()).for_each(|(i, _)| out[i % n] = true);
    out
}

/// What `roc_auc` and `brier` measure for a classifier, and the label it is
/// about, the larger of two; nothing for a model that predicts numbers, whose
/// predictions are the score.
pub(super) fn score(interp: &mut Interp, m: &Arc<ModelHandle>, x: &Value, metric: &str) -> R<Option<(Value, f64)>> {
    let (m, x) = last_model(interp, m, x)?;
    let x = x.to_matrix().map_err(|msg| EvalError { msg })?;
    let classes = match (m.field("classes"), m.field("pos_label")) {
        (Some(c), _) => to_vec(c)?,
        (None, Some(high)) => vec![f64::NEG_INFINITY, high.as_num().unwrap_or(1.0)],
        (None, None) => return Ok(None),
    };
    let &[_, larger] = classes.as_slice() else {
        return e(format!("{metric}: this measure is for two classes and the model knows {} -- use metric=\"accuracy\" or metric=\"f1\"", classes.len()));
    };
    if m.kind == "svm" {
        if metric == "brier" {
            return e("brier: an SVM draws a boundary and knows no probabilities -- use metric=\"roc_auc\", or a model with `proba=true` such as logistic_model");
        }
        return Ok(Some((Value::Vec(Arc::new(svm::decide(&m, &x)?)), larger)));
    }
    Ok(Some((predict(&m, &x)?, larger)))
}

pub(super) fn predict(m: &ModelHandle, x: &Matrix) -> R<Value> {
    let mut p = rows(m, x)?;
    // Nothing is known about a row with a missing value.
    if !boosting::is(m) {
        p.iter_mut().zip(gaps(x)).filter(|(_, gap)| *gap).for_each(|(p, _)| p.fill(f64::NAN));
    }
    let k = p.first().map_or(0, Vec::len);
    // Groups of a mixture have no "larger label": always a matrix.
    if k <= 2 && m.kind != "gmm" {
        return Ok(Value::Vec(Arc::new(p.iter().map(|p| p.last().copied().unwrap_or(f64::NAN)).collect())));
    }
    Ok(Value::Mat(Arc::new(Matrix::from_rows(&p).map_err(|se| EvalError { msg: se.to_string() })?)))
}
