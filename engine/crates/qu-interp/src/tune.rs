//! Hyperparameter search: `search_space`, `float_range`, `int_range`,
//! `one_of` and `tune`, in the spirit of Optuna's define-and-run API with a
//! tree-structured Parzen estimator (TPE) sampler.
//!
//! `tune(objective, space, trials=)` calls your function with a record of
//! parameter values, remembers what it returned, and proposes the next
//! values from what worked best so far.

use super::*;

pub(crate) const NAMES: &[&str] = &["float_range", "int_range", "one_of", "search_space", "tune"];

// ------------------------------------------------------------------ spaces

#[derive(Clone, Debug)]
enum Dim {
    Float { lo: f64, hi: f64, log: bool },
    Int { lo: i64, hi: i64, log: bool },
    Choice(Vec<Value>),
}

impl Dim {
    /// The range a sampler works in: logs for log scales, half a step of
    /// slack around integers so that each is equally likely, and the index
    /// range for choices.
    fn bounds(&self) -> (f64, f64) {
        match self {
            Dim::Float { lo, hi, log } => if *log { (lo.ln(), hi.ln()) } else { (*lo, *hi) },
            Dim::Int { lo, hi, log } => if *log { ((*lo as f64 - 0.5).max(0.5).ln(), (*hi as f64 + 0.5).ln()) } else { (*lo as f64 - 0.5, *hi as f64 + 0.5) },
            Dim::Choice(c) => (0.0, c.len() as f64),
        }
    }

    /// The parameter value for a sampler coordinate.
    fn value(&self, x: f64) -> Value {
        match self {
            Dim::Float { lo, hi, log } => Value::Num(if *log { x.exp() } else { x }.clamp(*lo, *hi)),
            Dim::Int { lo, hi, log } => Value::Num(((if *log { x.exp() } else { x }).round() as i64).clamp(*lo, *hi) as f64),
            Dim::Choice(c) => c[(x as usize).min(c.len() - 1)].clone(),
        }
    }

    /// The coordinate of a stored parameter value.
    fn coordinate(&self, v: &Value, index: usize) -> f64 {
        match self {
            Dim::Float { log, .. } | Dim::Int { log, .. } => {
                let x = v.as_num().unwrap_or(0.0);
                if *log { x.max(1e-300).ln() } else { x }
            }
            Dim::Choice(_) => index as f64,
        }
    }

    fn categorical(&self) -> bool {
        matches!(self, Dim::Choice(_))
    }
}

fn spec_record(kind: &str, fields: Vec<(&str, Value)>) -> Value {
    Value::Model(Arc::new(ModelHandle::new(kind, fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())))
}

fn dim_of(v: &Value, name: &str) -> R<Dim> {
    let Value::Model(m) = v else {
        return e(format!("tune: `{name}` must be float_range(...), int_range(...) or one_of(...), found {}", v.type_name()));
    };
    let num = |k: &str| m.field(k).and_then(|v| v.as_num().ok()).unwrap_or(0.0);
    let log = matches!(m.field("log"), Some(Value::Bool(true)));
    match m.kind.as_str() {
        "float_range" => Ok(Dim::Float { lo: num("lo"), hi: num("hi"), log }),
        "int_range" => Ok(Dim::Int { lo: num("lo") as i64, hi: num("hi") as i64, log }),
        "one_of" => match m.field("choices") {
            Some(Value::List(l)) => Ok(Dim::Choice(l.as_ref().clone())),
            _ => e(format!("tune: `{name}` has no choices")),
        },
        other => e(format!("tune: `{name}` must be a search range, found a `{other}` model")),
    }
}

fn is_range(v: &Value) -> bool {
    matches!(v, Value::Model(m) if matches!(m.kind.as_str(), "float_range" | "int_range" | "one_of"))
}

fn range(name: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let get = |i: usize, what: &str| -> R<f64> {
        arg_get(args, i)
            .ok_or_else(|| EvalError { msg: format!("{name}(low, high) needs a {what} bound") })?
            .as_num()
            .map_err(|msg| EvalError { msg })
    };
    let (lo, hi) = (get(0, "lower")?, get(1, "upper")?);
    if !(lo.is_finite() && hi.is_finite() && lo < hi) {
        return e(format!("{name}: the lower bound ({lo}) must be below the upper bound ({hi})"));
    }
    let log = match style_entry(style, "log") {
        Some((_, Value::Bool(b))) => *b,
        Some(_) => return e(format!("{name}: log must be true or false")),
        None => false,
    };
    if log && lo <= 0.0 {
        return e(format!("{name}: a log range needs a lower bound above zero, got {lo}"));
    }
    if name == "int_range" && (lo.fract() != 0.0 || hi.fract() != 0.0) {
        return e("int_range: the bounds must be whole numbers");
    }
    Ok(spec_record(name, vec![("lo", Value::Num(lo)), ("hi", Value::Num(hi)), ("log", Value::Bool(log))]))
}

fn one_of(args: &[Value]) -> R<Value> {
    let items: Vec<Value> = match args {
        [Value::List(l)] => l.as_ref().clone(),
        [Value::Vec(v)] => v.iter().map(|x| Value::Num(*x)).collect(),
        _ => args.to_vec(),
    };
    if items.len() < 2 {
        return e("one_of: needs at least two choices, such as one_of(\"relu\", \"tanh\")");
    }
    Ok(spec_record("one_of", vec![("choices", Value::List(Arc::new(items)))]))
}

fn space_of(args: &[Value], style: &[(String, Value)]) -> R<Vec<(String, Dim)>> {
    let mut named: Vec<(String, Value)> = Vec::new();
    if let Some(Value::Record(r)) = arg_get(args, 1) {
        named.extend(r.iter().cloned());
    }
    // `tune(f, lr=float_range(...), ...)`: any option holding a range is a parameter.
    for (k, v) in style {
        if is_range(v) {
            // Looked up through `style_entry` so that it counts as read.
            if let Some((key, v)) = style_entry(style, k) {
                named.push((key.clone(), v.clone()));
            }
        }
    }
    if named.is_empty() {
        return e("tune: needs a search space, e.g. tune(objective, search_space(lr=float_range(1e-4, 1e-1, log=true)))");
    }
    named.into_iter().map(|(k, v)| { let d = dim_of(&v, &k)?; Ok((k, d)) }).collect()
}

// ---------------------------------------------------------------- samplers

fn uniform_in(rng: &mut Rng, lo: f64, hi: f64) -> f64 {
    lo + (hi - lo) * rng.uniform()
}

fn random_point(rng: &mut Rng, dims: &[(String, Dim)]) -> Vec<f64> {
    dims.iter()
        .map(|(_, d)| {
            let (lo, hi) = d.bounds();
            let x = uniform_in(rng, lo, hi);
            if d.categorical() { x.floor().min(hi - 1.0) } else { x }
        })
        .collect()
}

/// Gaussian mixture over `points` plus a broad prior, as in Bergstra et al.
struct Parzen {
    mu: Vec<f64>,
    sigma: Vec<f64>,
}

impl Parzen {
    fn new(points: &[f64], lo: f64, hi: f64) -> Parzen {
        let width = hi - lo;
        let mut mu: Vec<f64> = points.to_vec();
        mu.push(lo + width / 2.0);
        let mut order: Vec<usize> = (0..mu.len()).collect();
        order.sort_by(|&a, &b| mu[a].partial_cmp(&mu[b]).unwrap_or(std::cmp::Ordering::Equal));
        let sorted: Vec<f64> = order.iter().map(|&i| mu[i]).collect();
        let floor = width / (1 + mu.len()).min(100) as f64;
        let mut sigma = vec![0.0; mu.len()];
        for (rank, &i) in order.iter().enumerate() {
            let left = if rank == 0 { sorted[0] - lo } else { sorted[rank] - sorted[rank - 1] };
            let right = if rank + 1 == sorted.len() { hi - sorted[rank] } else { sorted[rank + 1] - sorted[rank] };
            sigma[i] = left.max(right).clamp(floor, width);
        }
        // The prior component is the widest.
        *sigma.last_mut().unwrap() = width;
        Parzen { mu, sigma }
    }

    fn sample(&self, rng: &mut Rng, lo: f64, hi: f64) -> f64 {
        let k = ((rng.uniform() * self.mu.len() as f64) as usize).min(self.mu.len() - 1);
        for _ in 0..50 {
            let x = self.mu[k] + self.sigma[k] * rng.normal();
            if (lo..=hi).contains(&x) {
                return x;
            }
        }
        uniform_in(rng, lo, hi)
    }

    fn log_density(&self, x: f64) -> f64 {
        let n = self.mu.len() as f64;
        let terms: Vec<f64> = self
            .mu
            .iter()
            .zip(&self.sigma)
            .map(|(m, s)| -0.5 * ((x - m) / s).powi(2) - s.ln() - 0.918_938_533_204_672_7)
            .collect();
        let top = terms.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        top + terms.iter().map(|t| (t - top).exp()).sum::<f64>().ln() - n.ln()
    }
}

struct Observed {
    point: Vec<f64>,
    /// Smaller is better; failures are infinite.
    cost: f64,
}

/// The next point from a tree-structured Parzen estimator, one parameter at
/// a time: draw candidates from the density of the best trials and keep the
/// one most likelier there than among the rest.
fn tpe_point(rng: &mut Rng, dims: &[(String, Dim)], seen: &[Observed], candidates: usize) -> Vec<f64> {
    let mut order: Vec<usize> = (0..seen.len()).collect();
    order.sort_by(|&a, &b| seen[a].cost.partial_cmp(&seen[b].cost).unwrap_or(std::cmp::Ordering::Equal));
    let n_below = ((0.1 * seen.len() as f64).ceil() as usize).clamp(1, 25).min(seen.len() - 1).max(1);
    let (below, above) = order.split_at(n_below);
    dims.iter()
        .enumerate()
        .map(|(d, (_, dim))| {
            let (lo, hi) = dim.bounds();
            let col = |ids: &[usize]| ids.iter().map(|&i| seen[i].point[d]).collect::<Vec<_>>();
            let (good, bad) = (col(below), col(above));
            if let Dim::Choice(c) = dim {
                let k = c.len();
                let dist = |xs: &[f64]| {
                    let mut p = vec![1.0 / k as f64; k];
                    for x in xs {
                        p[(*x as usize).min(k - 1)] += 1.0;
                    }
                    let total: f64 = p.iter().sum();
                    p.iter().map(|v| v / total).collect::<Vec<_>>()
                };
                let (pg, pb) = (dist(&good), dist(&bad));
                let mut best = (0, f64::NEG_INFINITY);
                for _ in 0..candidates {
                    let mut left = rng.uniform();
                    let mut pick = k - 1;
                    for (i, p) in pg.iter().enumerate() {
                        left -= p;
                        if left <= 0.0 {
                            pick = i;
                            break;
                        }
                    }
                    let score = pg[pick].ln() - pb[pick].ln();
                    if score > best.1 {
                        best = (pick, score);
                    }
                }
                return best.0 as f64;
            }
            let (l, g) = (Parzen::new(&good, lo, hi), Parzen::new(&bad, lo, hi));
            let mut best = (lo, f64::NEG_INFINITY);
            for _ in 0..candidates {
                let x = l.sample(rng, lo, hi);
                let score = l.log_density(x) - g.log_density(x);
                if score > best.1 {
                    best = (x, score);
                }
            }
            best.0
        })
        .collect()
}

// -------------------------------------------------------------- importance

fn ranks(v: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_by(|&a, &b| v[a].partial_cmp(&v[b]).unwrap_or(std::cmp::Ordering::Equal));
    let mut r = vec![0.0; v.len()];
    for (rank, &i) in order.iter().enumerate() {
        r[i] = rank as f64;
    }
    r
}

/// How strongly each parameter goes with the objective: the share of the
/// objective's rank variance that lies between groups of trials with similar
/// values of the parameter (five equal-sized groups for numbers, one per
/// choice for choices). That also catches a U-shaped effect, which a
/// correlation would miss. Scaled to sum to one. A rough guide, not a causal
/// measure.
fn importance(dims: &[(String, Dim)], points: &[Vec<f64>], costs: &[f64]) -> Vec<f64> {
    let n = points.len();
    let rc = ranks(costs);
    let mean_r = rc.iter().sum::<f64>() / n as f64;
    let var_r: f64 = rc.iter().map(|r| (r - mean_r).powi(2)).sum();
    let raw: Vec<f64> = dims
        .iter()
        .enumerate()
        .map(|(d, (_, dim))| {
            if var_r == 0.0 {
                return 0.0;
            }
            let (group, groups): (Vec<usize>, usize) = match dim {
                Dim::Choice(c) => (points.iter().map(|p| p[d] as usize).collect(), c.len()),
                _ => {
                    let groups = 5.min(n / 3).max(1);
                    let rx = ranks(&points.iter().map(|p| p[d]).collect::<Vec<_>>());
                    (rx.iter().map(|r| ((*r as usize) * groups / n).min(groups - 1)).collect(), groups)
                }
            };
            let (mut sum, mut count) = (vec![0.0; groups], vec![0.0; groups]);
            for (i, g) in group.iter().enumerate() {
                sum[*g] += rc[i];
                count[*g] += 1.0;
            }
            let between: f64 = (0..groups).filter(|&k| count[k] > 0.0).map(|k| count[k] * (sum[k] / count[k] - mean_r).powi(2)).sum();
            between / var_r
        })
        .collect();
    let total: f64 = raw.iter().sum();
    raw.iter().map(|v| if total > 0.0 { v / total } else { 1.0 / raw.len() as f64 }).collect()
}

// -------------------------------------------------------------------- tune

fn flag(style: &[(String, Value)], key: &str, default: bool) -> R<bool> {
    match style_entry(style, key) {
        Some((_, Value::Bool(b))) => Ok(*b),
        Some(_) => e(format!("tune: {key} must be true or false")),
        None => Ok(default),
    }
}

fn count(args: &[Value], style: &[(String, Value)], pos: usize, key: &str, default: usize) -> R<usize> {
    let given = match arg_get(args, pos) {
        Some(v) => Some(v.as_num().map_err(|msg| EvalError { msg })?),
        None => style_num(style, key),
    };
    match given {
        Some(x) if x >= 1.0 && x.fract() == 0.0 => Ok(x as usize),
        Some(x) => e(format!("tune: {key} must be a positive whole number, got {x}")),
        None => Ok(default),
    }
}

fn tune(interp: &mut Interp, args: &[Value], style: &[(String, Value)], seed: Option<u64>) -> R<Value> {
    let objective = match arg_get(args, 0) {
        Some(f @ (Value::Func(_) | Value::Str(_))) => f.clone(),
        _ => return e("tune(objective, space): the objective must be a function of one parameter record"),
    };
    let dims = space_of(args, style)?;
    let trials = count(args, style, 2, "trials", 50)?;
    let startup = count(&[], style, 99, "startup", 10)?;
    let candidates = count(&[], style, 99, "candidates", 24)?;
    let patience = match style_num(style, "patience") {
        Some(p) if p >= 1.0 => Some(p as usize),
        Some(p) => return e(format!("tune: patience must be at least 1, got {p}")),
        None => None,
    };
    let timeout = style_num(style, "timeout");
    let stop_at = style_num(style, "stop_at");
    let verbose = flag(style, "verbose", false)?;
    let maximize = match style_str(style, "direction").as_deref() {
        None | Some("minimize") => false,
        Some("maximize") => true,
        Some(other) => return e(format!("tune: direction must be \"minimize\" or \"maximize\", got \"{other}\"")),
    };
    let tpe = match style_str(style, "sampler").as_deref() {
        None | Some("tpe") => true,
        Some("random") => false,
        Some(other) => return e(format!("tune: sampler must be \"tpe\" or \"random\", got \"{other}\"")),
    };
    let mut rng = Rng::new(seed.unwrap_or(0));
    let started = std::time::Instant::now();
    let mut seen: Vec<Observed> = Vec::new();
    let mut values: Vec<f64> = Vec::new();
    let mut records: Vec<Value> = Vec::new();
    let mut best: Option<(usize, f64)> = None;

    for trial in 0..trials {
        let point = if tpe && seen.len() >= startup.max(2) { tpe_point(&mut rng, &dims, &seen, candidates) } else { random_point(&mut rng, &dims) };
        let params: Vec<(String, Value)> = dims.iter().zip(&point).map(|((k, d), x)| (k.clone(), d.value(*x))).collect();
        // Store what the objective actually saw, so rounding is not lost.
        let point: Vec<f64> = dims.iter().zip(&params).zip(&point).map(|(((_, d), (_, v)), x)| match d {
            Dim::Choice(_) => *x,
            _ => d.coordinate(v, 0),
        }).collect();
        let record = Value::Record(Arc::new(params));
        let out = interp.call_fn_args(&objective, vec![record.clone()])?;
        let value = match out.as_num() {
            Ok(v) => v,
            Err(_) => return e(format!("tune: the objective must return a number, found {} in trial {}", out.type_name(), trial + 1)),
        };
        let cost = if !value.is_finite() { f64::INFINITY } else if maximize { -value } else { value };
        if cost.is_finite() && best.is_none_or(|(_, c)| cost < c) {
            best = Some((trial, cost));
        }
        seen.push(Observed { point, cost });
        values.push(value);
        records.push(Value::Record(Arc::new(vec![("number".to_string(), Value::Num(trial as f64 + 1.0)), ("value".to_string(), Value::Num(value)), ("params".to_string(), record)])));
        if verbose {
            let line = format!(
                "trial {}/{trials}: value {value:.6}  best {:.6}\n",
                trial + 1,
                best.map(|(_, c)| if maximize { -c } else { c }).unwrap_or(f64::NAN)
            );
            interp.out.push_str(&line);
            if let Some(cb) = interp.on_print.as_mut() {
                cb(&line);
            }
        }
        if let (Some(goal), Some((_, c))) = (stop_at, best) {
            if (if maximize { -c >= goal } else { c <= goal }) {
                break;
            }
        }
        if let (Some(p), Some((b, _))) = (patience, best) {
            if trial - b >= p {
                break;
            }
        }
        if timeout.is_some_and(|t| started.elapsed().as_secs_f64() >= t) {
            break;
        }
    }
    let Some((bi, bc)) = best else { return e("tune: every trial returned NaN or infinity, so there is nothing to choose from") };
    let best_params = match &records[bi] {
        Value::Record(r) => r.iter().find(|(k, _)| k == "params").map(|(_, v)| v.clone()).unwrap_or(Value::Nothing),
        _ => Value::Nothing,
    };
    let imp = importance(&dims, &seen.iter().map(|o| o.point.clone()).collect::<Vec<_>>(), &seen.iter().map(|o| if o.cost.is_finite() { o.cost } else { f64::MAX }).collect::<Vec<_>>());
    Ok(Value::Record(Arc::new(vec![
        ("best".to_string(), best_params),
        ("best_value".to_string(), Value::Num(if maximize { -bc } else { bc })),
        ("best_trial".to_string(), Value::Num(bi as f64 + 1.0)),
        ("values".to_string(), Value::Vec(Arc::new(values))),
        ("trials".to_string(), Value::List(Arc::new(records))),
        ("importance".to_string(), Value::Record(Arc::new(dims.iter().zip(imp).map(|((k, _), v)| (k.clone(), Value::Num(v))).collect()))),
    ])))
}

pub(crate) fn builtin(interp: &mut Interp, name: &str, args: &[Value], style: &[(String, Value)], seed: Option<u64>) -> R<Value> {
    match name {
        "float_range" | "int_range" => range(name, args, style),
        "one_of" => one_of(args),
        "search_space" => {
            let mut fields = Vec::new();
            for (k, _) in style {
                let (key, v) = style_entry(style, k).expect("listed key");
                dim_of(v, key)?;
                fields.push((key.clone(), v.clone()));
            }
            if fields.is_empty() {
                return e("search_space: name each parameter, e.g. search_space(lr=float_range(1e-4, 1e-1, log=true), width=int_range(8, 128))");
            }
            Ok(Value::Record(Arc::new(fields)))
        }
        _ => tune(interp, args, style, seed),
    }
}
