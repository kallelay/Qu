//! Plots and score cards for machine-learning results: confusion matrix,
//! ROC and precision-recall curves, predicted against true values, residuals,
//! true and predicted over time, training history, reinforcement-learning
//! returns and hyperparameter searches.
//!
//! Every `plot_*` draws into the current figure with the ordinary plotting
//! builtins, so `title(...)`, `savefig(...)`, `subplot(...)` and themes work
//! on its result as they do on anything else.

use super::*;

pub(crate) const NAMES: &[&str] = &[
    "plot_compare",
    "plot_confusion",
    "plot_history",
    "plot_pr",
    "plot_pred_vs_true",
    "plot_residuals",
    "plot_rewards",
    "plot_roc",
    "plot_tune",
    "score_classifier",
    "score_regressor",
];

fn text(v: &str) -> Value {
    Value::Str(v.into())
}

fn nums(v: Vec<f64>) -> Value {
    Value::Vec(Arc::new(v))
}

fn draw(interp: &mut Interp, f: &str, args: Vec<Value>, style: &[(&str, Value)]) -> R<()> {
    interp.call_builtin(f, args, None, style.iter().map(|(k, v)| (k.to_string(), v.clone())).collect())?;
    Ok(())
}

fn label(interp: &mut Interp, x: &str, y: &str, title: Option<&str>) -> R<()> {
    draw(interp, "xlabel", vec![text(x)], &[])?;
    draw(interp, "ylabel", vec![text(y)], &[])?;
    if let Some(t) = title {
        draw(interp, "title", vec![text(t)], &[])?;
    }
    Ok(())
}

fn legend(interp: &mut Interp, names: &[&str]) -> R<()> {
    draw(interp, "legend", names.iter().map(|n| text(n)).collect(), &[])
}

/// `title=` replaces the default title; `title=""` leaves the plot untitled.
fn title_or(style: &[(String, Value)], default: String) -> String {
    style_str(style, "title").unwrap_or(default)
}

fn pair(who: &str, args: &[Value], what: (&str, &str)) -> R<(Vec<f64>, Vec<f64>)> {
    let a = to_vec(arg_get(args, 0).ok_or_else(|| EvalError { msg: format!("{who}({}, {}) needs two arguments", what.0, what.1) })?)?;
    let b = to_vec(arg_get(args, 1).ok_or_else(|| EvalError { msg: format!("{who}({}, {}) needs two arguments", what.0, what.1) })?)?;
    if a.len() != b.len() {
        return e(format!("{who}: {} has {} values but {} has {}", what.0, a.len(), what.1, b.len()));
    }
    if a.is_empty() {
        return e(format!("{who}: there is nothing to plot"));
    }
    Ok((a, b))
}

fn field<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Record(r) => r.iter().find(|(k, _)| k == key).map(|(_, v)| v),
        Value::Model(m) => m.field(key),
        _ => None,
    }
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Sample standard deviation, like `std` in Qu.
fn std_dev(v: &[f64]) -> f64 {
    if v.len() < 2 {
        return 0.0;
    }
    let m = mean(v);
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt()
}

fn r_squared(y: &[f64], yh: &[f64]) -> f64 {
    let m = mean(y);
    let tot: f64 = y.iter().map(|v| (v - m).powi(2)).sum();
    let res: f64 = y.iter().zip(yh).map(|(a, b)| (a - b).powi(2)).sum();
    if tot > 0.0 { 1.0 - res / tot } else if res == 0.0 { 1.0 } else { f64::NAN }
}

fn range_of(a: &[f64], b: &[f64]) -> (f64, f64) {
    let all = a.iter().chain(b);
    (all.clone().cloned().fold(f64::INFINITY, f64::min), all.cloned().fold(f64::NEG_INFINITY, f64::max))
}

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Record(Arc::new(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

// ------------------------------------------------------------- score cards

fn score_classifier(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let (y, yh) = pair("score_classifier", args, ("actual", "predicted"))?;
    let average = style_str(style, "average").unwrap_or_else(|| "macro".to_string());
    let pos_label = style_num(style, "pos_label").unwrap_or(1.0);
    let (p, r, f1) = classification_prf(&y, &yh, &average, pos_label).map_err(|m| EvalError { msg: format!("score_classifier: {m}") })?;
    let right = y.iter().zip(&yh).filter(|(a, b)| a.round() == b.round()).count();
    let mut out = vec![
        ("accuracy", Value::Num(right as f64 / y.len() as f64)),
        ("precision", Value::Num(p)),
        ("recall", Value::Num(r)),
        ("f1", Value::Num(f1)),
    ];
    if let Some((_, s)) = style_entry(style, "scores") {
        let s = to_vec(s)?;
        if s.len() != y.len() {
            return e(format!("score_classifier: scores has {} values but actual has {}", s.len(), y.len()));
        }
        let (_, _, _, auc) = ml_eval::roc_curve(&y, &s).map_err(|m| EvalError { msg: format!("score_classifier: {m}") })?;
        out.push(("roc_auc", Value::Num(auc)));
    }
    out.push(("n", Value::Num(y.len() as f64)));
    out.push(("average", text(&average)));
    Ok(record(out))
}

fn score_regressor(args: &[Value]) -> R<Value> {
    let (y, yh) = pair("score_regressor", args, ("actual", "predicted"))?;
    let err: Vec<f64> = yh.iter().zip(&y).map(|(p, a)| p - a).collect();
    Ok(record(vec![
        ("r2", Value::Num(r_squared(&y, &yh))),
        ("rmse", Value::Num((err.iter().map(|d| d * d).sum::<f64>() / err.len() as f64).sqrt())),
        ("mae", Value::Num(err.iter().map(|d| d.abs()).sum::<f64>() / err.len() as f64)),
        ("mean_error", Value::Num(mean(&err))),
        ("std_error", Value::Num(std_dev(&err))),
        ("max_error", Value::Num(err.iter().map(|d| d.abs()).fold(0.0, f64::max))),
        ("mean_actual", Value::Num(mean(&y))),
        ("std_actual", Value::Num(std_dev(&y))),
        ("n", Value::Num(y.len() as f64)),
    ]))
}

// ------------------------------------------------------------------- plots

fn plot_confusion(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let (y, yh) = pair("plot_confusion", args, ("actual", "predicted"))?;
    let normalize = match style_entry(style, "normalize") {
        Some((_, Value::Bool(b))) => *b,
        Some(_) => return e("plot_confusion: normalize must be true or false"),
        None => false,
    };
    let names: Option<Vec<String>> = match style_entry(style, "labels") {
        Some((_, Value::List(l))) => Some(l.iter().map(display_value).collect()),
        Some(_) => return e("plot_confusion: labels must be a list of class names, e.g. labels=(\"cat\", \"dog\")"),
        None => None,
    };
    let n = names.as_ref().map(|l| l.len()).unwrap_or_else(|| y.iter().chain(&yh).fold(0.0_f64, |m, &v| m.max(v)) as usize + 1);
    if y.iter().chain(&yh).any(|v| *v < 0.0 || v.round() as usize >= n) {
        return e(format!("plot_confusion: classes must be whole numbers from 0 to {}", n - 1));
    }
    let mut counts = vec![0.0; n * n];
    for (a, p) in y.iter().zip(&yh) {
        counts[a.round() as usize * n + p.round() as usize] += 1.0;
    }
    let accuracy = (0..n).map(|i| counts[i * n + i]).sum::<f64>() / y.len() as f64;
    if normalize {
        for row in counts.chunks_mut(n) {
            let total: f64 = row.iter().sum();
            if total > 0.0 {
                row.iter_mut().for_each(|v| *v = (*v / total * 1000.0).round() / 1000.0);
            }
        }
    }
    let labels = names.unwrap_or_else(|| (0..n).map(|i| i.to_string()).collect());
    let colormap = style_str(style, "colormap").unwrap_or_else(|| "blues".to_string());
    let panel = interp.figure.panel_for_new_series();
    panel.heatmap = Some(plotting::Heatmap { values: counts, rows: n, cols: n, colormap, row_labels: labels.clone(), col_labels: labels, dense: false, numbers: None, square: true });
    interp.figures += 1;
    // A heatmap panel draws no axis labels, so the title says which way round it is.
    label(interp, "Predicted", "Actual", Some(&title_or(style, format!("Confusion matrix: rows actual, columns predicted (accuracy {accuracy:.3})"))))
}

fn plot_roc(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let (y, s) = pair("plot_roc", args, ("actual", "scores"))?;
    let (fpr, tpr, _, auc) = ml_eval::roc_curve(&y, &s).map_err(|m| EvalError { msg: format!("plot_roc: {m}") })?;
    draw(interp, "plot", vec![nums(fpr), nums(tpr)], &[])?;
    draw(interp, "plot", vec![nums(vec![0.0, 1.0]), nums(vec![0.0, 1.0])], &[("color", text("gray"))])?;
    legend(interp, &[&format!("ROC (AUC = {auc:.3})"), "chance"])?;
    label(interp, "False positive rate", "True positive rate", Some(&title_or(style, "ROC curve".into())))
}

fn plot_pr(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let (y, s) = pair("plot_pr", args, ("actual", "scores"))?;
    let (precision, recall, _, ap) = ml_eval::pr_curve(&y, &s).map_err(|m| EvalError { msg: format!("plot_pr: {m}") })?;
    let base = y.iter().filter(|v| **v > 0.5).count() as f64 / y.len() as f64;
    draw(interp, "plot", vec![nums(recall), nums(precision)], &[])?;
    draw(interp, "plot", vec![nums(vec![0.0, 1.0]), nums(vec![base, base])], &[("color", text("gray"))])?;
    legend(interp, &[&format!("precision-recall (AP = {ap:.3})"), "no skill"])?;
    label(interp, "Recall", "Precision", Some(&title_or(style, "Precision-recall curve".into())))
}

fn plot_pred_vs_true(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let (y, yh) = pair("plot_pred_vs_true", args, ("actual", "predicted"))?;
    let (lo, hi) = range_of(&y, &yh);
    let rmse = (y.iter().zip(&yh).map(|(a, b)| (a - b).powi(2)).sum::<f64>() / y.len() as f64).sqrt();
    draw(interp, "scatter", vec![nums(y.clone()), nums(yh.clone())], &[])?;
    draw(interp, "plot", vec![nums(vec![lo, hi]), nums(vec![lo, hi])], &[("color", text("gray"))])?;
    label(interp, "True", "Predicted", Some(&title_or(style, format!("R2 = {:.3}   RMSE = {rmse:.4}", r_squared(&y, &yh)))))
}

fn plot_residuals(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let (y, yh) = pair("plot_residuals", args, ("actual", "predicted"))?;
    let res: Vec<f64> = y.iter().zip(&yh).map(|(a, b)| a - b).collect();
    let bins = style_num(style, "bins").unwrap_or(20.0);
    draw(interp, "panel", vec![Value::Num(1.0), Value::Num(2.0), Value::Num(1.0)], &[])?;
    draw(interp, "scatter", vec![nums(yh), nums(res.clone())], &[])?;
    draw(interp, "hline", vec![Value::Num(0.0)], &[])?;
    label(interp, "Predicted", "Residual (true - predicted)", Some(&title_or(style, format!("mean {:.4}, std {:.4}", mean(&res), std_dev(&res)))))?;
    draw(interp, "panel", vec![Value::Num(1.0), Value::Num(2.0), Value::Num(2.0)], &[])?;
    draw(interp, "hist", vec![nums(res)], &[("bins", Value::Num(bins))])?;
    label(interp, "Residual", "Count", Some("Residuals"))
}

fn plot_compare(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let (y, yh) = pair("plot_compare", args, ("actual", "predicted"))?;
    let x = match style_entry(style, "x") {
        Some((_, v)) => {
            let x = to_vec(v)?;
            if x.len() != y.len() {
                return e(format!("plot_compare: x has {} values but actual has {}", x.len(), y.len()));
            }
            x
        }
        None => (0..y.len()).map(|i| i as f64).collect(),
    };
    let band = match style_entry(style, "band") {
        Some((_, Value::Bool(b))) => *b,
        Some(_) => return e("plot_compare: band must be true or false"),
        None => true,
    };
    let err: Vec<f64> = yh.iter().zip(&y).map(|(p, a)| p - a).collect();
    let sd = std_dev(&err);
    if band {
        let lo: Vec<f64> = yh.iter().map(|v| v - sd).collect();
        let hi: Vec<f64> = yh.iter().map(|v| v + sd).collect();
        draw(interp, "fill_between", vec![nums(x.clone()), nums(lo), nums(hi)], &[])?;
    }
    draw(interp, "plot", vec![nums(x.clone()), nums(y.clone())], &[])?;
    draw(interp, "plot", vec![nums(x), nums(yh.clone())], &[])?;
    legend(interp, &["true", "predicted"])?;
    let xl = style_str(style, "xlabel").unwrap_or_else(|| "Sample".to_string());
    label(interp, &xl, "Value", Some(&title_or(style, format!("True and predicted (R2 {:.3}, error {:.4} +/- {sd:.4})", r_squared(&y, &yh), mean(&err)))))
}

fn series(v: &Value, key: &str) -> Option<Vec<f64>> {
    field(v, key).and_then(|x| to_vec(x).ok()).filter(|x| !x.is_empty())
}

fn plot_history(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let m = arg_get(args, 0).ok_or_else(|| EvalError { msg: "plot_history(model) needs a model returned by fit".into() })?;
    let Some(loss) = series(m, "loss_history") else {
        return e("plot_history: the model has no loss_history; pass the result of .fit(...)");
    };
    let val = series(m, "val_loss_history");
    let acc = series(m, "val_accuracy_history");
    let epochs: Vec<f64> = (1..=loss.len()).map(|i| i as f64).collect();
    let two = acc.is_some();
    if two {
        draw(interp, "panel", vec![Value::Num(1.0), Value::Num(2.0), Value::Num(1.0)], &[])?;
    }
    draw(interp, "plot", vec![nums(epochs.clone()), nums(loss.clone())], &[])?;
    let mut names = vec!["train"];
    let mut best = None;
    if let Some(v) = &val {
        draw(interp, "plot", vec![nums((1..=v.len()).map(|i| i as f64).collect()), nums(v.clone())], &[])?;
        names.push("validation");
        let at = v.iter().cloned().enumerate().fold((0, f64::INFINITY), |b, (i, x)| if x < b.1 { (i, x) } else { b }).0;
        best = Some(at + 1);
    }
    legend(interp, &names)?;
    if let Some(b) = best {
        draw(interp, "vline", vec![Value::Num(b as f64)], &[])?;
    }
    let default = match best {
        Some(b) => format!("Loss (best validation epoch {b})"),
        None => "Training loss".to_string(),
    };
    label(interp, "Epoch", "Loss", Some(&title_or(style, default)))?;
    if let Some(a) = acc {
        draw(interp, "panel", vec![Value::Num(1.0), Value::Num(2.0), Value::Num(2.0)], &[])?;
        draw(interp, "plot", vec![nums((1..=a.len()).map(|i| i as f64).collect()), nums(a)], &[])?;
        label(interp, "Epoch", "Validation accuracy", Some("Accuracy"))?;
    }
    Ok(())
}

fn plot_rewards(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let a = arg_get(args, 0).ok_or_else(|| EvalError { msg: "plot_rewards(agent) needs an agent from dqn, ppo or reinforce".into() })?;
    let r = match a {
        Value::Vec(_) => to_vec(a)?,
        _ => series(a, "rewards").ok_or_else(|| EvalError { msg: "plot_rewards: the agent has no recorded rewards".to_string() })?,
    };
    let window = match style_num(style, "window") {
        Some(w) if w >= 1.0 && w.fract() == 0.0 => w as usize,
        Some(w) => return e(format!("plot_rewards: window must be a positive whole number, got {w}")),
        None => (r.len() / 20).max(1),
    }
    .min(r.len());
    let x: Vec<f64> = (1..=r.len()).map(|i| i as f64).collect();
    let (mut avg, mut lo, mut hi) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..r.len() {
        let w = &r[(i + 1).saturating_sub(window)..=i];
        let (m, s) = (mean(w), std_dev(w));
        avg.push(m);
        lo.push(m - s);
        hi.push(m + s);
    }
    draw(interp, "fill_between", vec![nums(x.clone()), nums(lo), nums(hi)], &[])?;
    draw(interp, "plot", vec![nums(x.clone()), nums(r.clone())], &[])?;
    draw(interp, "plot", vec![nums(x), nums(avg.clone())], &[])?;
    legend(interp, &["episode return", &format!("average of {window}")])?;
    let last = *avg.last().unwrap_or(&f64::NAN);
    label(interp, "Episode", "Return", Some(&title_or(style, format!("Learning curve (latest average {last:.2}, best {:.2})", r.iter().cloned().fold(f64::NEG_INFINITY, f64::max)))))
}

fn plot_tune(interp: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<()> {
    let s = arg_get(args, 0).ok_or_else(|| EvalError { msg: "plot_tune(study) needs the result of tune(...)".into() })?;
    let Some(values) = series(s, "values") else {
        return e("plot_tune: the study has no values; pass the result of tune(...)");
    };
    let maximize = matches!(field(s, "best_value"), Some(Value::Num(b)) if values.iter().cloned().fold(f64::NEG_INFINITY, f64::max) == *b && values.iter().cloned().fold(f64::INFINITY, f64::min) != *b);
    let finite: Vec<f64> = values.iter().cloned().filter(|v| v.is_finite()).collect();
    let mut running = Vec::new();
    let mut best = if maximize { f64::NEG_INFINITY } else { f64::INFINITY };
    for v in &values {
        if v.is_finite() && (if maximize { *v > best } else { *v < best }) {
            best = *v;
        }
        running.push(best);
    }
    let _ = finite;
    let x: Vec<f64> = (1..=values.len()).map(|i| i as f64).collect();
    let imp = match field(s, "importance") {
        Some(Value::Record(r)) if !r.is_empty() => Some(r.clone()),
        _ => None,
    };
    if imp.is_some() {
        draw(interp, "panel", vec![Value::Num(1.0), Value::Num(2.0), Value::Num(1.0)], &[])?;
    }
    draw(interp, "scatter", vec![nums(x.clone()), nums(values)], &[])?;
    draw(interp, "plot", vec![nums(x), nums(running)], &[])?;
    legend(interp, &["trial", "best so far"])?;
    let default = match field(s, "best_value") {
        Some(Value::Num(b)) => format!("Search history (best {b:.5})"),
        _ => "Search history".to_string(),
    };
    label(interp, "Trial", "Objective", Some(&title_or(style, default)))?;
    if let Some(imp) = imp {
        draw(interp, "panel", vec![Value::Num(1.0), Value::Num(2.0), Value::Num(2.0)], &[])?;
        let at: Vec<f64> = (1..=imp.len()).map(|i| i as f64).collect();
        let shares: Vec<f64> = imp.iter().map(|(_, v)| v.as_num().unwrap_or(0.0)).collect();
        draw(interp, "bar", vec![nums(at.clone()), nums(shares)], &[])?;
        draw(interp, "xticks", vec![nums(at)], &[])?;
        draw(interp, "xticklabels", imp.iter().map(|(k, _)| text(k)).collect(), &[])?;
        label(interp, "Parameter", "Share of the variation", Some("Importance"))?;
    }
    Ok(())
}

pub(crate) fn builtin(interp: &mut Interp, name: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    match name {
        "score_classifier" => return score_classifier(args, style),
        "score_regressor" => return score_regressor(args),
        "plot_compare" => plot_compare(interp, args, style)?,
        "plot_confusion" => plot_confusion(interp, args, style)?,
        "plot_history" => plot_history(interp, args, style)?,
        "plot_pr" => plot_pr(interp, args, style)?,
        "plot_pred_vs_true" => plot_pred_vs_true(interp, args, style)?,
        "plot_residuals" => plot_residuals(interp, args, style)?,
        "plot_rewards" => plot_rewards(interp, args, style)?,
        "plot_roc" => plot_roc(interp, args, style)?,
        _ => plot_tune(interp, args, style)?,
    }
    Ok(Value::Nothing)
}
