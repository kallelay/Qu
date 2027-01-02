//! `gradient_boosting_model`: what a script says, brought to `boost.rs` and
//! back. The trees are kept in the same fields as those of a forest, with one
//! more, `missing_left`; `category_sets` holds what a split of categories asks
//! for, and `threshold` then counts in that list.
use super::boost::{self, Boosted, Halt, Loss, Options, Tree};
use super::*;

/// Fewest rows in a leaf. Twenty, the default of LightGBM and scikit-learn,
/// leaves nothing to split in small data: with 30 rows the model is a
/// constant. On six kinds of data with 30 to 1000 rows an eighth of them came
/// close to the best choice for numbers. Classes need larger leaves, or the
/// model is too sure: on seven kinds with 20 to 160 rows a fifth had the most
/// right answers and a log loss a quarter lower than an eighth.
fn fewest_rows(n: usize, classes: bool) -> usize {
    (n / if classes { 5 } else { 8 }).clamp(1, 20)
}

/// The texts of each column, sorted; none for a column of numbers.
type Texts = Vec<Option<Vec<String>>>;

/// A table with columns of text as numbers: each text is its place in the
/// sorted list of that column. `known`: the lists of a fitted model; a text
/// that is not in them is missing.
fn numbers_of(v: &Value, known: Option<&[Option<Vec<String>>]>) -> R<(Matrix, Texts)> {
    let Value::Table(t) = v else {
        return Ok((v.to_matrix().map_err(|msg| EvalError { msg })?, Vec::new()));
    };
    let names = t.column_names();
    if let Some(known) = known.filter(|k| k.len() != names.len()) {
        return e(format!("predict: model was fit on {} column(s), the table has {}", known.len(), names.len()));
    }
    let (mut data, mut texts) = (Vec::with_capacity(t.nrows() * names.len()), Vec::new());
    for (c, name) in names.iter().enumerate() {
        match (t.col(name), known.map(|k| &k[c])) {
            (Some(table::Column::Str(v)), list) => {
                let list = match list {
                    // Empty cells are missing values in any column.
                    Some(None) => match v.iter().find(|s| !s.is_empty()) {
                        Some(word) => return e(format!("predict: column `{name}` holds text (such as \"{word}\"), but it had numbers when the model was fitted")),
                        None => Vec::new(),
                    },
                    Some(Some(l)) => l.clone(),
                    None => {
                        let mut l: Vec<String> = v.iter().filter(|s| !s.is_empty()).cloned().collect();
                        l.sort();
                        l.dedup();
                        l
                    }
                };
                data.extend(v.iter().map(|s| list.binary_search(s).map_or(f64::NAN, |i| i as f64)));
                texts.push(Some(list));
            }
            (_, list) => {
                let numbers = t.col_num(name).map_err(|msg| EvalError { msg })?;
                if list.is_some_and(|l| l.as_ref().is_some_and(|l| !l.is_empty())) && numbers.iter().any(|v| !v.is_nan()) {
                    return e(format!("predict: column `{name}` holds numbers, but it had text when the model was fitted"));
                }
                data.extend(numbers);
                texts.push(None);
            }
        }
    }
    if texts.iter().all(Option::is_none) {
        texts.clear();
    }
    Ok((Matrix::from_col_major(t.nrows(), names.len(), data), texts))
}

/// What was given instead: a number by its value, anything else by its kind.
fn given_as(v: &Value) -> String {
    if let Value::Num(n) = v { fmt_num(*n) } else { found(v) }
}

/// `categories=`: numbers of columns, names in a table, or true and false for
/// each column.
fn categories(style: &[(String, Value)], x: &Value, d: usize) -> R<Vec<usize>> {
    let Some((_, v)) = style_entry(style, "categories") else { return Ok(Vec::new()) };
    let names: Vec<String> = if let Value::Table(t) = x { t.column_names().iter().map(|s| s.to_string()).collect() } else { Vec::new() };
    let one = |v: &Value| -> R<usize> {
        if let Value::Str(s) = v {
            return names.iter().position(|n| n.as_str() == &**s).ok_or_else(|| EvalError {
                msg: if names.is_empty() {
                    format!("gradient_boosting_model: categories=\"{s}\" names a column, but X is a matrix -- give the number of the column, from 0 on (cross_val, grid_search and train_test_split make a matrix of a table that holds only numbers)")
                } else {
                    format!("gradient_boosting_model: categories= names a column `{s}` that the table does not have (it has: {})", names.join(", "))
                },
            });
        }
        let n = if let Value::Num(n) = v { whole_number(*n).filter(|n| *n < d) } else { None };
        n.ok_or_else(|| EvalError { msg: format!("gradient_boosting_model: categories= takes columns of X, 0 to {}, found {}", d - 1, given_as(v)) })
    };
    let mut out = match v {
        Value::Mask(m) if m.len() == d => (0..d).filter(|&c| m[c]).collect(),
        Value::Mask(m) => return e(format!("gradient_boosting_model: categories= has {} times true or false, but X has {d} columns", m.len())),
        Value::List(l) => l.iter().map(one).collect::<R<Vec<_>>>()?,
        Value::Vec(l) => l.iter().map(|n| one(&Value::Num(*n))).collect::<R<Vec<_>>>()?,
        other => vec![one(other)?],
    };
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// The rounds without a gain after which the training stops; 0: never.
fn patience(style: &[(String, Value)]) -> R<usize> {
    match style_entry(style, "early_stopping") {
        None => Ok(0),
        Some((_, Value::Num(n))) if *n >= 0.0 && whole_number(*n).is_some() => Ok(*n as usize),
        Some((_, v)) => match yes_or_no("gradient_boosting_model", "early_stopping", v) {
            Ok(yes) => Ok(if yes { 10 } else { 0 }),
            Err(_) => e(format!("gradient_boosting_model: early_stopping= is true, false or the number of rounds without a gain (10 for true), found {}", given_as(v))),
        },
    }
}

/// A number between two limits; the first is not allowed itself.
fn share(style: &[(String, Value)], v: Option<f64>, name: &str, default: f64, highest: f64) -> R<f64> {
    let _ = style;
    let v = v.unwrap_or(default);
    if v > 0.0 && v <= highest {
        return Ok(v);
    }
    let v_text = fmt_num(v);
    let range = if highest < f64::MAX { format!("larger than 0 and at most {}", fmt_num(highest)) } else { "a number larger than 0".to_string() };
    e(format!("gradient_boosting_model: {name}={v_text} must be {range}"))
}

pub(super) fn fit(interp: &mut Interp, args: &[Value], style: &[(String, Value)], seed: u64) -> R<Value> {
    let who = "gradient_boosting_model";
    if let Some(other) = style_str(style, "method").filter(|m| m != "hist") {
        return e(format!("{who}: method=\"{other}\" is not a method -- use \"hist\" (the default) or \"exact\""));
    }
    let given = arg0(args)?;
    let (x, texts) = numbers_of(given, None)?;
    let y = to_vec(arg_get(args, 1).ok_or_else(|| EvalError { msg: format!("{who}(X, y) needs 2 arguments") })?)?;
    let (n, d) = x.shape();
    if n == 0 || d == 0 {
        return e(format!("{who}: X is empty ({n} rows, {d} columns)"));
    }
    if y.len() != n {
        return e(format!("{who}: X has {n} rows but y has {} elements", y.len()));
    }
    // A gap in X says something; in y it says nothing.
    if let Some(i) = y.iter().position(|v| !v.is_finite()) {
        return e(format!("{who}: y has a value that is nan or infinite in row {i} -- leave such rows out first. (In X a missing value may stay.)"));
    }
    let quantile = style_num(style, "quantile");
    let loss = match (style_str(style, "loss").as_deref(), quantile) {
        (None, None) => None,
        (Some("squared"), None) => Some(Loss::Squared),
        (Some("absolute"), None) => Some(Loss::Absolute),
        (Some("poisson"), None) => Some(Loss::Poisson),
        (None | Some("quantile"), Some(q)) if q > 0.0 && q < 1.0 => Some(Loss::Quantile(q)),
        (None | Some("quantile"), Some(q)) => return e(format!("{who}: quantile={} must lie between 0 and 1", fmt_num(q))),
        (Some("quantile"), None) => return e(format!("{who}: loss=\"quantile\" needs the share of values below the curve, for example quantile=0.9")),
        (Some(other @ ("squared" | "absolute" | "poisson")), Some(_)) => return e(format!("{who}: quantile= belongs to loss=\"quantile\", not to \"{other}\"")),
        (Some(other), _) => return e(format!("{who}: loss=\"{other}\" is not known -- use \"squared\", \"absolute\", \"quantile\" or \"poisson\"")),
    };
    let classification = match &loss {
        // A loss for numbers has said what `y` is.
        Some(_) if style_str(style, "kind").as_deref() == Some("classification") => {
            return e(format!("{who}: loss= is for kind=\"regression\"; classes always use the probability of the right class"));
        }
        Some(_) => false,
        None => interp.resolve_model_kind(who, &y, style)?,
    };
    let classes = if classification { svm::classes_of(&y) } else { Vec::new() };
    if classification && classes.len() < 2 {
        return e(format!("{who}: y has only one value -- a classifier needs rows of two classes or more"));
    }
    if classes.len() > 20 && classes.len() * 2 > n {
        return e(format!("{who}: y has {} different values in {n} rows, so it looks like a measured quantity, not like classes -- pass kind=\"regression\"", classes.len()));
    }
    let loss = match classes.len() {
        0 => loss.unwrap_or(Loss::Squared),
        2 => Loss::Logistic,
        k => Loss::Softmax(k),
    };
    if loss == Loss::Poisson && (y.iter().any(|v| *v < 0.0) || y.iter().all(|v| *v == 0.0)) {
        return e(format!("{who}: loss=\"poisson\" is for counts and rates: y must be 0 or larger, and not 0 everywhere"));
    }
    if loss == Loss::Poisson && y.iter().any(|v| *v > 1e30) {
        return e(format!("{who}: loss=\"poisson\" takes values up to 1e30 -- divide y by its mean first"));
    }
    let patience = patience(style)?;
    let trees = match arg_get(args, 2) {
        None | Some(Value::Nothing) => if patience > 0 { 1000 } else { 100 },
        Some(v) => v.as_index().map_err(|msg| EvalError { msg: format!("{who}: n_trees: {msg}") })?,
    };
    if trees == 0 {
        return e(format!("{who}: n_trees must be at least 1"));
    }
    let mut cats = categories(style, given, d)?;
    cats.extend((0..texts.len()).filter(|c| texts[*c].is_some()));
    cats.sort_unstable();
    cats.dedup();
    let at_least = |name: &str, v: Option<usize>, least: usize, default: usize| match v {
        Some(v) if v < least => e(format!("{who}: {name}={v} must be at least {least}")),
        v => Ok(v.unwrap_or(default)),
    };
    let max_depth = at_least("max_depth", style_count(style, "max_depth"), 1, 0)?;
    let not_negative = |name: &str, v: Option<f64>| match v {
        Some(v) if !(v >= 0.0 && v.is_finite()) => e(format!("{who}: {name}={} must be 0 or larger", fmt_num(v))),
        v => Ok(v.unwrap_or(0.0)),
    };
    let bins = at_least("max_bins", style_count(style, "max_bins"), 2, 255)?;
    if bins > 255 {
        return e(format!("{who}: max_bins={bins} must be at most 255"));
    }
    let o = Options {
        trees,
        rate: share(style, style_num(style, "learning_rate"), "learning_rate", 0.1, f64::MAX)?,
        leaves: at_least("max_leaves", style_count(style, "max_leaves"), 2, 31)?,
        depth: max_depth,
        min_rows: at_least("min_samples_leaf", style_count(style, "min_samples_leaf"), 1, fewest_rows(n, classification))?,
        l1: not_negative("l1", style_num(style, "l1"))?,
        l2: not_negative("l2", style_num(style, "l2"))?,
        min_gain: not_negative("min_gain", style_num(style, "min_gain"))?,
        bins,
        row_share: share(style, style_num(style, "subsample"), "subsample", 1.0, 1.0)?,
        column_share: share(style, style_num(style, "colsample"), "colsample", 1.0, 1.0)?,
        patience,
        holdout: match style_num(style, "validation") {
            Some(_) if patience == 0 => return e(format!("{who}: validation= is the share of rows that early_stopping= watches; without early_stopping it does nothing")),
            Some(v) if !(v > 0.0 && v < 1.0) => return e(format!("{who}: validation={} must lie between 0 and 1", fmt_num(v))),
            v => v.unwrap_or(0.1),
        },
        categories: cats.clone(),
        longest: match style_num(style, "max_step") {
            Some(v) if !(v > 0.0) => return e(format!("{who}: max_step={} must be larger than 0", fmt_num(v))),
            v => v,
        },
        seed,
    };
    if patience > 0 && (n as f64 * o.holdout) < 2.0 {
        return e(format!("{who}: {n} rows are too few for early_stopping -- the share it watches (validation={}) is less than 2 rows", fmt_num(o.holdout)));
    }
    if patience > 0 && classes.len() == n {
        return e(format!("{who}: every class has one row, so early_stopping has none to watch"));
    }
    let target: Vec<f64> = if classification { y.iter().map(|v| svm::position(&classes, *v) as f64).collect() } else { y.clone() };
    let flag = interp.interrupt.clone();
    let stop = || flag.as_ref().is_some_and(|f| f.load(AtomicOrdering::Relaxed));
    let b = match boost::fit(x.as_slice(), &target, loss, &o, &stop) {
        Ok(b) => b,
        Err(Halt::Interrupted) => return e("interrupted"),
        Err(Halt::RanAway(round)) => {
            return e(format!("{who}: the training ran away: after {round} round{} the loss is no number any more -- learning_rate={} is too large, 0.1 is usual", if round == 1 { "" } else { "s" }, fmt_num(o.rate)))
        }
    };
    if b.importance.iter().all(|v| *v == 0.0) {
        let same = |v: &[f64]| v.windows(2).all(|w| w[0] == w[1] || w[0].is_nan() && w[1].is_nan());
        let why = if same(&target) {
            "every y is the same".to_string()
        } else if (0..d).all(|c| same(&x.as_slice()[c * n..(c + 1) * n])) {
            "every column of X holds one value only".to_string()
        } else if n < 2 * o.min_rows {
            format!("a split needs {} rows on each side (min_samples_leaf=), and there are {n}", o.min_rows)
        } else {
            format!("no question about one column lowers the loss with {} rows on each side (min_samples_leaf=)", o.min_rows)
        };
        interp.warn_once("boosting:nothing", &format!("note: {who} learned nothing from X, so its predictions are all the same or nearly so: {why}."));
    } else if b.train_loss.last().is_some_and(|last| *last > b.start_loss * 1.1 && *last > 0.0) && o.patience == 0 && o.row_share == 1.0 {
        interp.warn_once("boosting:away", &format!("note: {who} fits its own rows worse than a constant does -- learning_rate={} is too large, 0.1 is usual.", fmt_num(o.rate)));
    }
    let mut model = store(&b, &o, loss, &classes, &texts, given, d);
    if loss == Loss::Squared {
        // The name until v0.4.52.
        model.fields.push(("train_mse_history".to_string(), Value::Vec(Arc::new(b.train_loss.clone()))));
    }
    let predictions = labels(&model, &b.scores(x.as_slice(), n), n)?;
    let mut fields = model.fields;
    fields.push((if classification { "accuracy" } else { "r2" }.to_string(), Value::Num(training_diagnostic(&y, &predictions, classification))));
    Ok(Value::Model(Arc::new(ModelHandle::new(&model.kind, fields))))
}

struct Stored {
    kind: String,
    fields: Vec<(String, Value)>,
}

fn store(b: &Boosted, o: &Options, loss: Loss, classes: &[f64], texts: &[Option<Vec<String>>], given: &Value, d: usize) -> Stored {
    let vec = |v: Vec<f64>| Value::Vec(Arc::new(v));
    let text = |s: &str| Value::Str(s.into());
    let mut sets: Vec<Value> = Vec::new();
    let arrays: Vec<TreeArrays> = b
        .trees
        .iter()
        .map(|t| TreeArrays {
            feature: t.feature.iter().map(|f| *f as f64).collect(),
            threshold: t
                .threshold
                .iter()
                .zip(&t.sets)
                .map(|(cut, set)| match set {
                    None => *cut,
                    Some(set) => {
                        sets.push(vec(set.clone()));
                        (sets.len() - 1) as f64
                    }
                })
                .collect(),
            children_left: t.left.iter().map(|v| *v as f64).collect(),
            children_right: t.right.iter().map(|v| *v as f64).collect(),
            value: t.value.clone(),
        })
        .collect();
    let (f, t, l, r, v, counts) = pack_forest_arrays(&arrays);
    let mut missing = Matrix::zeros(f.rows(), f.cols());
    for (i, tree) in b.trees.iter().enumerate() {
        for (j, left) in tree.missing_left.iter().enumerate() {
            let _ = missing.set(i, j, f64::from(u8::from(*left)));
        }
    }
    let mut fields = forest_fields(f, t, l, r, v, counts);
    let mut add = |name: &str, v: Value| fields.push((name.to_string(), v));
    add("missing_left", Value::Mat(Arc::new(missing)));
    add("n_trees", Value::Num((b.trees.len() / b.outputs) as f64));
    add("n_outputs", Value::Num(b.outputs as f64));
    add("learning_rate", Value::Num(b.rate));
    add("baseline", if b.outputs == 1 { Value::Num(b.baseline[0]) } else { vec(b.baseline.clone()) });
    add("n_features", Value::Num(d as f64));
    add("max_leaves", Value::Num(o.leaves as f64));
    if o.depth > 0 {
        add("max_depth", Value::Num(o.depth as f64));
    }
    add("min_samples_leaf", Value::Num(o.min_rows as f64));
    add("importance", vec(b.importance.clone()));
    add("train_loss_history", vec(b.train_loss.clone()));
    if !b.holdout_loss.is_empty() {
        add("validation_loss_history", vec(b.holdout_loss.clone()));
    }
    if let Value::Table(t) = given {
        add("feature_names", Value::List(Arc::new(t.column_names().iter().map(|n| text(n)).collect())));
    }
    if !o.categories.is_empty() {
        add("categories", vec(o.categories.iter().map(|c| *c as f64).collect()));
        add("category_sets", Value::List(Arc::new(sets)));
        add("category_codes", Value::List(Arc::new(b.known.iter().map(|k| vec(k.clone())).collect())));
    }
    if !texts.is_empty() {
        let lists = texts.iter().map(|l| l.as_ref().map_or(Value::Nothing, |l| Value::List(Arc::new(l.iter().map(|s| text(s)).collect()))));
        add("category_names", Value::List(Arc::new(lists.collect())));
    }
    add("missing_in", vec(b.gaps.iter().map(|c| *c as f64).collect()));
    add("method", text("hist"));
    let kind = if classes.is_empty() {
        add("loss", text(match loss {
            Loss::Absolute => "absolute",
            Loss::Quantile(_) => "quantile",
            Loss::Poisson => "poisson",
            _ => "squared",
        }));
        if let Loss::Quantile(q) = loss {
            add("quantile", Value::Num(q));
        }
        "gradient_boosting_regression"
    } else {
        add("classes", vec(classes.to_vec()));
        if let [low, high] = classes {
            add("neg_label", Value::Num(*low));
            add("pos_label", Value::Num(*high));
        }
        "gradient_boosting_classification"
    };
    Stored { kind: kind.to_string(), fields }
}

/// Whether a model comes from here and not from `method="exact"`.
pub(super) fn is(m: &ModelHandle) -> bool {
    m.field("missing_left").is_some()
}

/// The input of a model as a matrix; with texts as the model knows them.
pub(super) fn input(m: &ModelHandle, x: &Value) -> R<Matrix> {
    let lists: Texts = match m.field("category_names") {
        Some(Value::List(l)) => l
            .iter()
            .map(|c| match c {
                Value::List(c) => Some(c.iter().filter_map(|s| if let Value::Str(s) = s { Some(s.to_string()) } else { None }).collect()),
                _ => None,
            })
            .collect(),
        // It learned from numbers alone.
        _ => vec![None; m.field("n_features").and_then(|v| v.as_num().ok()).unwrap_or(0.0) as usize],
    };
    let mut x = numbers_of(x, Some(&lists))?.0;
    // A category that the model has never seen says as little as a gap.
    if let (Some(columns), Some(Value::List(codes))) = (m.field("categories"), m.field("category_codes")) {
        for (c, known) in to_vec(columns)?.into_iter().map(|c| c as usize).zip(codes.iter()) {
            let known = to_vec(known)?;
            let rows = if c < x.cols() { x.rows() } else { 0 };
            for i in 0..rows {
                let v = x.get(i, c).unwrap_or(f64::NAN) + 0.0;
                if !v.is_nan() && known.binary_search_by(|k| k.total_cmp(&v)).is_err() {
                    let _ = x.set(i, c, f64::NAN);
                }
            }
        }
    }
    Ok(x)
}

/// For each column the categories that the model knows; none for numbers.
pub(super) fn categories_of(m: &ModelHandle, d: usize) -> Vec<Option<Vec<f64>>> {
    let mut out = vec![None; d];
    if let (Some(columns), Some(Value::List(codes))) = (m.field("categories"), m.field("category_codes")) {
        for (c, known) in to_vec(columns).unwrap_or_default().into_iter().zip(codes.iter()) {
            if let (Some(place), Ok(known)) = (out.get_mut(c as usize), to_vec(known)) {
                *place = Some(known);
            }
        }
    }
    out
}

/// A value that is missing where none was in the data to learn from: the model
/// cannot know what that means. It answers, and says so.
pub(super) fn note_gaps(interp: &mut Interp, m: &ModelHandle, x: &Matrix) {
    // One point as a plain vector comes as a column first and is refused.
    if m.field("n_features").and_then(|v| v.as_num().ok()) != Some(x.cols() as f64) {
        return;
    }
    let learned = m.field("missing_in").and_then(|v| to_vec(v).ok()).unwrap_or_default();
    let new = (0..x.cols()).find(|&c| !learned.contains(&(c as f64)) && (0..x.rows()).any(|i| x.get(i, c).map_or(true, f64::is_nan)));
    let Some(c) = new else { return };
    let name = match m.field("feature_names") {
        Some(Value::List(l)) => match l.get(c) {
            Some(Value::Str(n)) => format!(" (`{n}`)"),
            _ => String::new(),
        },
        _ => String::new(),
    };
    interp.warn_once(
        "boosting:gaps",
        &format!("note: column {c}{name} has values that are missing or new to the model, but it learned from data without a gap there. Such a row goes with the larger group at every split on this column."),
    );
}

fn load(m: &ModelHandle) -> R<Boosted> {
    let missing = |name: &str| EvalError { msg: format!("predict: the {} model is missing its {name} field", m.kind) };
    let number = |name: &str| m.field(name).and_then(|v| v.as_num().ok()).ok_or_else(|| missing(name));
    let Some(Value::Mat(left)) = m.field("missing_left") else { return Err(missing("missing_left")) };
    let categories = m.field("categories").map_or(Ok(Vec::new()), to_vec)?;
    let sets = match m.field("category_sets") {
        Some(Value::List(l)) => l.iter().map(to_vec).collect::<R<Vec<_>>>()?,
        _ => Vec::new(),
    };
    let outputs = number("n_outputs")? as usize;
    let trees = (0..number("n_trees")? as usize * outputs).map(|t| {
        let a = forest_tree_at(m, t)?;
        let nodes = a.feature.len();
        let set = |i: usize| (a.feature[i] >= 0.0 && categories.contains(&a.feature[i])).then(|| sets.get(a.threshold[i] as usize).cloned().unwrap_or_default());
        Ok(Tree {
            feature: a.feature.iter().map(|v| *v as i32).collect(),
            sets: (0..nodes).map(set).collect(),
            threshold: a.threshold,
            left: a.children_left.iter().map(|v| *v as u32).collect(),
            right: a.children_right.iter().map(|v| *v as u32).collect(),
            value: a.value,
            missing_left: (0..nodes).map(|i| left.get(t, i).unwrap_or(0.0) != 0.0).collect(),
            ..Tree::default()
        })
    });
    let trees = trees.collect::<R<Vec<_>>>()?;
    let baseline = to_vec(m.field("baseline").ok_or_else(|| missing("baseline"))?)?;
    Ok(Boosted { trees, outputs, baseline, rate: number("learning_rate")?, ..Boosted::default() })
}

fn scores(m: &ModelHandle, x: &Matrix) -> R<Vec<f64>> {
    let want = m.field("n_features").and_then(|v| v.as_num().ok()).unwrap_or(0.0) as usize;
    if x.cols() != want {
        return e(format!("predict: model was fit on {want} feature(s), input has {}", x.cols()));
    }
    Ok(load(m)?.scores(x.as_slice(), x.rows()))
}

fn labels(m: &Stored, f: &[f64], n: usize) -> R<Vec<f64>> {
    let field = |name: &str| m.fields.iter().find(|(k, _)| k == name).map(|(_, v)| v);
    answer(field("classes"), field("loss"), f, n)
}

/// From raw scores to what `predict` gives.
fn answer(classes: Option<&Value>, loss: Option<&Value>, f: &[f64], n: usize) -> R<Vec<f64>> {
    if let Some(classes) = classes {
        let classes = to_vec(classes)?;
        let of = |i: usize| {
            if classes.len() == 2 {
                return usize::from(f[i] >= 0.0);
            }
            (1..classes.len()).fold(0, |best, c| if f[c * n + i] > f[best * n + i] { c } else { best })
        };
        return Ok((0..n).map(|i| classes[of(i)]).collect());
    }
    let poisson = matches!(loss, Some(Value::Str(s)) if &**s == "poisson");
    Ok(f.iter().map(|v| if poisson { v.exp() } else { *v }).collect())
}

pub(super) fn predict(interp: &mut Interp, m: &ModelHandle, x: &Value) -> R<Value> {
    let x = input(m, x)?;
    note_gaps(interp, m, &x);
    Ok(Value::Vec(Arc::new(answer(m.field("classes"), m.field("loss"), &scores(m, &x)?, x.rows())?)))
}

/// The probabilities of each row: one number for two classes.
pub(super) fn probabilities(m: &ModelHandle, x: &Matrix) -> R<Vec<Vec<f64>>> {
    let (f, n) = (scores(m, x)?, x.rows());
    Ok((0..n)
        .map(|i| {
            let mut row: Vec<f64> = f.iter().skip(i).step_by(n).copied().collect();
            logistic::probabilities(&mut row);
            row
        })
        .collect())
}
