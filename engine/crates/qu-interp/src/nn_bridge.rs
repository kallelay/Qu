//! Interpreter side of [`crate::nn`]: layer-spec builtins, the model presets,
//! and converting `Value` specs/parameters to and from the native layers.

use crate::nn::{self, Act, Cell, Kind, Layer, Param, Params};
use crate::{
    arg_get, e, mat_value, style_entry, style_num, style_str, EvalError, Interp, ModelHandle, Rng, Value, R,
    SEQ_ACTIVATIONS,
};
use qu_core::matrix::Matrix;
use std::sync::Arc;

pub(crate) const NAMES: &[&str] = &[
    "avgpool_layer", "batchnorm_layer", "conv_layer", "embedding_layer", "global_avg_pool_layer", "gru_layer",
    "layernorm_layer", "lstm_layer", "maxpool_layer", "positional_layer", "qwen_layer", "residual_layer", "resnet",
    "rmsnorm_layer", "rnn_layer", "separable_conv_layer", "transformer_layer", "vgg_net", "xception_net",
];

fn record(kind: &str, fields: Vec<(&str, Value)>) -> Value {
    let mut r = vec![("kind".to_string(), Value::Str(kind.to_string().into()))];
    r.extend(fields.into_iter().map(|(k, v)| (k.to_string(), v)));
    Value::Record(Arc::new(r))
}

fn num(x: usize) -> Value {
    Value::Num(x as f64)
}

fn text(s: &str) -> Value {
    Value::Str(s.to_string().into())
}

fn count(v: f64, who: &str, what: &str) -> R<usize> {
    if v < 1.0 || v.fract() != 0.0 || v > 1e7 {
        return e(format!("{who}: {what} must be a positive integer, got {v}"));
    }
    Ok(v as usize)
}

/// Positional argument `i` or keyword `key`, as a positive integer.
fn int_opt(args: &[Value], style: &[(String, Value)], i: usize, key: &str, who: &str) -> R<Option<usize>> {
    let positional = arg_get(args, i).map(|v| v.as_num().map_err(|msg| EvalError { msg })).transpose()?;
    match positional.or_else(|| style_num(style, key)) {
        Some(v) => Ok(Some(count(v, who, key)?)),
        None => Ok(None),
    }
}

fn required(args: &[Value], style: &[(String, Value)], i: usize, key: &str, who: &str) -> R<usize> {
    int_opt(args, style, i, key, who)?.ok_or_else(|| EvalError { msg: format!("{who}: needs {key}") })
}

fn flag(style: &[(String, Value)], key: &str, default: bool, who: &str) -> R<bool> {
    match style_entry(style, key) {
        Some((_, Value::Bool(b))) => Ok(*b),
        Some(_) => e(format!("{who}: {key} must be true or false")),
        None => Ok(default),
    }
}

fn activation(style: &[(String, Value)], default: &str, who: &str) -> R<(Value, Value)> {
    let name = style_str(style, "activation").unwrap_or_else(|| default.to_string());
    if !SEQ_ACTIVATIONS.contains(&name.as_str()) {
        return e(format!("{who}: activation must be one of {}, got \"{name}\"", SEQ_ACTIVATIONS.join(", ")));
    }
    let alpha = style_num(style, "alpha");
    if alpha.is_some() && name != "leaky_relu" {
        return e(format!("{who}: alpha= is the slope of activation=\"leaky_relu\""));
    }
    Ok((text(&name), Value::Num(alpha.unwrap_or(0.01))))
}

fn conv_spec(kind: &str, filters: usize, kernel: usize, stride: usize, padding: usize, act: &str) -> Value {
    record(kind, vec![
        ("filters", num(filters)), ("kernel", num(kernel)), ("stride", num(stride)), ("padding", num(padding)),
        ("activation", text(act)), ("alpha", Value::Num(0.01)),
    ])
}

pub(crate) fn dense_spec(units: usize, act: &str) -> Value {
    record("dense", vec![("in_dim", num(0)), ("out_dim", num(units)), ("activation", text(act)), ("alpha", Value::Num(0.01))])
}

pub(crate) fn builtin(interp: &mut Interp, name: &str, args: &[Value], style: &[(String, Value)], seed: Option<u64>) -> R<Value> {
    match name {
        "conv_layer" | "separable_conv_layer" => {
            let filters = required(args, style, 0, "filters", name)?;
            let kernel = int_opt(args, style, 1, "kernel", name)?.unwrap_or(3);
            let stride = match style_num(style, "stride") { Some(v) => count(v, name, "stride")?, None => 1 };
            let padding = match style_entry(style, "padding") {
                None => kernel / 2,
                Some((_, Value::Str(s))) if s.as_str() == "same" => kernel / 2,
                Some((_, Value::Str(s))) if s.as_str() == "valid" => 0,
                Some((_, Value::Num(p))) if *p >= 0.0 && p.fract() == 0.0 => *p as usize,
                Some(_) => return e(format!("{name}: padding must be \"same\", \"valid\" or a whole number")),
            };
            let (act, alpha) = activation(style, "relu", name)?;
            let kind = if name == "conv_layer" { "conv" } else { "sepconv" };
            Ok(record(kind, vec![
                ("filters", num(filters)), ("kernel", num(kernel)), ("stride", num(stride)), ("padding", num(padding)),
                ("activation", act), ("alpha", alpha),
            ]))
        }
        "maxpool_layer" | "avgpool_layer" => {
            let size = int_opt(args, style, 0, "size", name)?.unwrap_or(2);
            let stride = match style_num(style, "stride") { Some(v) => count(v, name, "stride")?, None => size };
            let kind = if name == "maxpool_layer" { "maxpool" } else { "avgpool" };
            Ok(record(kind, vec![("size", num(size)), ("stride", num(stride))]))
        }
        "global_avg_pool_layer" => Ok(record("gap", vec![])),
        "batchnorm_layer" => Ok(record("batchnorm", vec![])),
        "layernorm_layer" => Ok(record("layernorm", vec![])),
        "rmsnorm_layer" => Ok(record("rmsnorm", vec![])),
        "qwen_layer" => {
            let heads = int_opt(args, style, 0, "heads", name)?.unwrap_or(2);
            let kv_heads = match style_num(style, "kv_heads") { Some(v) => count(v, name, "kv_heads")?, None => heads };
            let ff = match style_num(style, "ff") { Some(v) => count(v, name, "ff")?, None => 0 };
            let base = style_num(style, "rope_base").unwrap_or(10000.0);
            if !(base > 1.0 && base.is_finite()) {
                return e(format!("{name}: rope_base= must be a number above 1, got {base}"));
            }
            Ok(record("qwen", vec![("heads", num(heads)), ("kv_heads", num(kv_heads)), ("ff", num(ff)), ("rope_base", Value::Num(base))]))
        }
        "positional_layer" => Ok(record("positional", vec![])),
        "rnn_layer" | "gru_layer" | "lstm_layer" => {
            let hidden = required(args, style, 0, "hidden", name)?;
            let sequences = flag(style, "sequences", false, name)?;
            Ok(record(&name[..name.len() - "_layer".len()], vec![("hidden", num(hidden)), ("sequences", Value::Bool(sequences))]))
        }
        "embedding_layer" => {
            let vocab = required(args, style, 0, "vocab", name)?;
            let dim = required(args, style, 1, "dim", name)?;
            Ok(record("embedding", vec![("vocab", num(vocab)), ("dim", num(dim))]))
        }
        "transformer_layer" => {
            let heads = int_opt(args, style, 0, "heads", name)?.unwrap_or(2);
            let ff = match style_num(style, "ff") { Some(v) => count(v, name, "ff")?, None => 0 };
            let causal = flag(style, "causal", false, name)?;
            Ok(record("transformer", vec![("heads", num(heads)), ("ff", num(ff)), ("causal", Value::Bool(causal))]))
        }
        "residual_layer" => {
            let inner = match arg_get(args, 0) {
                Some(Value::List(l)) => l.clone(),
                Some(v @ Value::Record(_)) => Arc::new(vec![v.clone()]),
                _ => return e("residual_layer: needs the list of layers inside the block"),
            };
            let (act, alpha) = activation(style, "none", name)?;
            Ok(record("residual", vec![("layers", Value::List(inner)), ("activation", act), ("alpha", alpha)]))
        }
        "vgg_net" | "resnet" | "xception_net" => preset(interp, name, args, style, seed),
        other => e(format!("unknown layer builtin `{other}`")),
    }
}

/// Small (CIFAR-scale) versions of the classic image architectures, built from
/// the same layers a user would write; `width=` is the first stage's channel
/// count. No pretrained weights.
fn preset(interp: &mut Interp, name: &str, args: &[Value], style: &[(String, Value)], seed: Option<u64>) -> R<Value> {
    let input = shape_of(arg_get(args, 0).ok_or_else(|| EvalError { msg: format!("{name}(input, n_classes): needs the input shape (channels, height, width)") })?, name)?;
    if input.len() != 3 {
        return e(format!("{name}: input must be (channels, height, width)"));
    }
    let classes = required(args, style, 1, "n_classes", name)?;
    let width = match style_num(style, "width") { Some(v) => count(v, name, "width")?, None => 8 };
    let blocks = match style_num(style, "blocks") { Some(v) => count(v, name, "blocks")?, None => 2 };
    let small_side = input[1].min(input[2]);
    let list = |v: Vec<Value>| Value::List(Arc::new(v));
    let bn = || record("batchnorm", vec![]);
    let mut layers = Vec::new();
    match name {
        "vgg_net" => {
            let mut side = small_side;
            for stage in 0..blocks {
                let f = width << stage.min(6);
                layers.push(conv_spec("conv", f, 3, 1, 1, "relu"));
                layers.push(conv_spec("conv", f, 3, 1, 1, "relu"));
                if side >= 2 {
                    layers.push(record("maxpool", vec![("size", num(2)), ("stride", num(2))]));
                    side /= 2;
                }
            }
            layers.push(dense_spec(width * 8, "relu"));
        }
        "resnet" => {
            layers.push(conv_spec("conv", width, 3, 1, 1, "relu"));
            layers.push(bn());
            for stage in 0..3usize {
                let f = width << stage;
                for b in 0..blocks {
                    let stride = if stage > 0 && b == 0 { 2 } else { 1 };
                    let inner = vec![
                        conv_spec("conv", f, 3, stride, 1, "relu"), bn(),
                        conv_spec("conv", f, 3, 1, 1, "none"), bn(),
                    ];
                    layers.push(record("residual", vec![("layers", list(inner)), ("activation", text("relu"))]));
                }
            }
            layers.push(record("gap", vec![]));
        }
        _ => {
            layers.push(conv_spec("conv", width, 3, 1, 1, "relu"));
            layers.push(bn());
            // entry flow: separable convolutions with a projected skip
            for stage in 1..3usize {
                let f = width << stage;
                let inner = vec![
                    conv_spec("sepconv", f, 3, 1, 1, "relu"), bn(),
                    conv_spec("sepconv", f, 3, 2, 1, "none"), bn(),
                ];
                layers.push(record("residual", vec![("layers", list(inner)), ("activation", text("relu"))]));
            }
            // middle flow: same-shape residual blocks
            for _ in 0..blocks {
                let inner = vec![conv_spec("sepconv", width * 4, 3, 1, 1, "relu"), bn(), conv_spec("sepconv", width * 4, 3, 1, 1, "none"), bn()];
                layers.push(record("residual", vec![("layers", list(inner)), ("activation", text("relu"))]));
            }
            layers.push(record("gap", vec![]));
        }
    }
    layers.push(dense_spec(classes, "none"));
    model(interp, &layers, &input, seed)
}

pub(crate) fn shape_of(v: &Value, who: &str) -> R<Vec<usize>> {
    let xs: Vec<f64> = match v {
        Value::Num(n) => vec![*n],
        Value::Vec(xs) => xs.as_ref().clone(),
        Value::List(l) => l.iter().map(|x| x.as_num().map_err(|msg| EvalError { msg })).collect::<R<Vec<_>>>()?,
        other => return e(format!("{who}: input shape must be numbers, found {}", other.type_name())),
    };
    xs.into_iter().map(|x| count(x, who, "every input size")).collect()
}

fn field<'a>(r: &'a Value, key: &str) -> Option<&'a Value> {
    match r {
        Value::Record(f) => f.iter().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

fn kind_name(r: &Value) -> R<String> {
    match field(r, "kind") {
        Some(Value::Str(s)) => Ok(s.to_string()),
        _ => e("sequential: every entry of the list must be a layer spec such as dense_layer(...) or conv_layer(...)"),
    }
}

/// True when a layer list needs the native engine.
pub(crate) fn needs_native(layers: &[Value]) -> bool {
    layers.iter().any(|l| {
        let k = kind_name(l).unwrap_or_default();
        !matches!(k.as_str(), "dense" | "dropout") || matches!(field(l, "per_step"), Some(Value::Bool(true))) || field(l, "in_dim").and_then(|v| v.as_num().ok()) == Some(0.0)
    })
}

/// Residual blocks become `res_begin ... res_end` so parameters stay a flat list.
fn flatten(layers: &[Value], out: &mut Vec<Value>) -> R<()> {
    for l in layers {
        if kind_name(l)? == "residual" {
            let inner = match field(l, "layers") {
                Some(Value::List(i)) => i.clone(),
                _ => return e("sequential: malformed residual block"),
            };
            out.push(record("res_begin", vec![]));
            flatten(&inner, out)?;
            out.push(record("res_end", vec![
                ("activation", field(l, "activation").cloned().unwrap_or_else(|| text("none"))),
                ("alpha", field(l, "alpha").cloned().unwrap_or(Value::Num(0.01))),
            ]));
        } else {
            out.push(l.clone());
        }
    }
    Ok(())
}

fn parse_kind(r: &Value) -> R<Kind> {
    let name = kind_name(r)?;
    let int = |key: &str| -> R<usize> {
        field(r, key).and_then(|v| v.as_num().ok()).map(|v| v as usize)
            .ok_or_else(|| EvalError { msg: format!("sequential: `{name}` layer is missing `{key}`") })
    };
    let yes = |key: &str| matches!(field(r, key), Some(Value::Bool(true)));
    let act = || -> R<Act> {
        let a = match field(r, "activation") { Some(Value::Str(s)) => s.to_string(), _ => "none".into() };
        let alpha = field(r, "alpha").and_then(|v| v.as_num().ok()).unwrap_or(0.01);
        Act::parse(&a, alpha).ok_or_else(|| EvalError { msg: format!("sequential: unknown activation \"{a}\"") })
    };
    Ok(match name.as_str() {
        "dense" if yes("per_step") => Kind::StepDense { units: int("out_dim")?, act: act()? },
        "dense" => Kind::Dense { units: int("out_dim")?, act: act()? },
        "dropout" => Kind::Dropout { rate: field(r, "rate").and_then(|v| v.as_num().ok()).unwrap_or(0.5) },
        "conv" => Kind::Conv { filters: int("filters")?, k: int("kernel")?, stride: int("stride")?, pad: int("padding")?, act: act()? },
        "sepconv" => Kind::SepConv { filters: int("filters")?, k: int("kernel")?, stride: int("stride")?, pad: int("padding")?, act: act()? },
        "maxpool" => Kind::Pool { k: int("size")?, stride: int("stride")?, max: true },
        "avgpool" => Kind::Pool { k: int("size")?, stride: int("stride")?, max: false },
        "gap" => Kind::GlobalAvgPool,
        "batchnorm" => Kind::BatchNorm,
        "layernorm" => Kind::LayerNorm,
        "rmsnorm" => Kind::RmsNorm,
        "qwen" => Kind::Llm {
            heads: int("heads")?,
            kv_heads: int("kv_heads")?,
            ff: int("ff")?,
            rope_base: field(r, "rope_base").and_then(|v| v.as_num().ok()).unwrap_or(10000.0),
        },
        "res_begin" => Kind::ResBegin,
        "res_end" => Kind::ResEnd { act: act()? },
        "rnn" => Kind::Recurrent { cell: Cell::Rnn, hidden: int("hidden")?, sequences: yes("sequences") },
        "gru" => Kind::Recurrent { cell: Cell::Gru, hidden: int("hidden")?, sequences: yes("sequences") },
        "lstm" => Kind::Recurrent { cell: Cell::Lstm, hidden: int("hidden")?, sequences: yes("sequences") },
        "embedding" => Kind::Embedding { vocab: int("vocab")?, dim: int("dim")? },
        "positional" => Kind::Positional,
        "transformer" => Kind::Transformer { heads: int("heads")?, ff: int("ff")?, causal: yes("causal") },
        other => return e(format!("sequential: unsupported layer kind `{other}`")),
    })
}

/// Shape-checked native layers for a flat spec list.
pub(crate) fn layers_of(specs: &[Value], input: &[usize]) -> R<Vec<Layer>> {
    let kinds = specs.iter().map(parse_kind).collect::<R<Vec<_>>>()?;
    let layers = nn::build(&kinds, input).map_err(|msg| EvalError { msg: format!("sequential: {msg}") })?;
    for (i, (spec, l)) in specs.iter().zip(&layers).enumerate() {
        // dense_layer(in, out) still states its input size: check it.
        let stated = field(spec, "in_dim").and_then(|v| v.as_num().ok()).unwrap_or(0.0) as usize;
        if matches!(l.kind, Kind::Dense { .. }) && stated != 0 && stated != nn::size(&l.input) {
            return e(format!("sequential: layer {}: dense_layer expects {stated} inputs but receives {}", i + 1, nn::size(&l.input)));
        }
    }
    Ok(layers)
}

fn param_value(p: &Param) -> R<Value> {
    if p.rows == 1 {
        return Ok(Value::Vec(Arc::new(p.v.clone())));
    }
    let rows: Vec<Vec<f64>> = p.v.chunks(p.cols).map(|c| c.to_vec()).collect();
    Ok(mat_value(Matrix::from_rows(&rows).map_err(|se| EvalError { msg: se.to_string() })?))
}

/// Row-major `(rows, cols, data)` of a matrix, a one-row vector or a number.
pub(crate) fn row_major(v: &Value) -> R<(usize, usize, Vec<f64>)> {
    match v {
        Value::Mat(m) => {
            let (rows, cols) = m.shape();
            let mut out = Vec::with_capacity(rows * cols);
            for r in 0..rows {
                out.extend(m.row_vec(r).map_err(|se| EvalError { msg: se.to_string() })?);
            }
            Ok((rows, cols, out))
        }
        Value::Vec(xs) => Ok((1, xs.len(), xs.as_ref().clone())),
        Value::Num(n) => Ok((1, 1, vec![*n])),
        other => e(format!("expected a matrix, found {}", other.type_name())),
    }
}

/// A fresh `kind="sequential"` model with `input_shape`.
pub(crate) fn model(interp: &mut Interp, layers: &[Value], input: &[usize], seed: Option<u64>) -> R<Value> {
    let mut specs = Vec::new();
    flatten(layers, &mut specs)?;
    let built = layers_of(&specs, input)?;
    if let Some(s) = seed {
        interp.rng = Rng::new(s);
    }
    let mut params = Vec::with_capacity(built.len());
    for l in &built {
        let rng = &mut interp.rng;
        let init = nn::init(l, &mut || rng.normal_with(0.0, 1.0));
        let mut rec = Vec::with_capacity(init.len());
        for (k, p) in &init {
            rec.push((k.to_string(), param_value(p)?));
        }
        params.push(Value::Record(Arc::new(rec)));
    }
    Ok(Value::Model(Arc::new(ModelHandle::new(
        "sequential",
        vec![
            ("layers".to_string(), Value::List(Arc::new(specs))),
            ("params".to_string(), Value::List(Arc::new(params))),
            ("input_shape".to_string(), Value::Vec(Arc::new(input.iter().map(|&x| x as f64).collect()))),
        ],
    ))))
}

fn params_of(layers: &[Layer], values: &[Value]) -> R<Vec<Params>> {
    if values.len() != layers.len() {
        return e("sequential: layers/params length mismatch (corrupt model)");
    }
    let mut out = Vec::with_capacity(layers.len());
    for (l, v) in layers.iter().zip(values) {
        // The expected names and shapes come from a throwaway initialisation.
        let mut want = nn::init(l, &mut || 0.0);
        for (k, p) in want.iter_mut() {
            let value = field(v, k).ok_or_else(|| EvalError { msg: format!("sequential: missing parameter `{k}` (corrupt model)") })?;
            let (_, _, data) = row_major(value)?;
            if data.len() != p.v.len() {
                return e(format!("sequential: parameter `{k}` has {} values, expected {}", data.len(), p.v.len()));
            }
            p.v = data;
        }
        out.push(want);
    }
    Ok(out)
}

/// The native layers and weights of a `sequential` model fed `inputs` values.
pub(crate) fn native(m: &ModelHandle, inputs: usize) -> R<(Vec<Layer>, Vec<Params>)> {
    let (specs, params) = match (m.field("layers"), m.field("params")) {
        (Some(Value::List(l)), Some(Value::List(p))) => (l.clone(), p.clone()),
        _ => return e("sequential model is missing its layers or params"),
    };
    let shape = match m.field("input_shape") {
        Some(_) => shape_field(m)?,
        None => vec![inputs],
    };
    if nn::size(&shape) != inputs {
        return e(format!("the network takes {} values but a state has {inputs}", nn::size(&shape)));
    }
    let layers = layers_of(&specs, &shape)?;
    let params = params_of(&layers, &params)?;
    Ok((layers, params))
}

/// `m` with other weights, as a layer model over `inputs` values.
pub(crate) fn with_params(m: &ModelHandle, params: &[Params], inputs: usize) -> R<Value> {
    let mut records = Vec::with_capacity(params.len());
    for layer in params {
        let mut rec = Vec::with_capacity(layer.len());
        for (k, p) in layer {
            rec.push((k.to_string(), param_value(p)?));
        }
        records.push(Value::Record(Arc::new(rec)));
    }
    let mut fields: Vec<(String, Value)> = m
        .fields
        .iter()
        .map(|(k, v)| (k.clone(), if k == "params" { Value::List(Arc::new(records.clone())) } else { v.clone() }))
        .collect();
    if m.field("input_shape").is_none() {
        fields.push(("input_shape".to_string(), Value::Vec(Arc::new(vec![inputs as f64]))));
    }
    Ok(Value::Model(Arc::new(ModelHandle::new("sequential", fields))))
}

/// `X` as `n` flattened samples, checked against the input shape.
fn samples(layers: &[Layer], x: &Value) -> R<(usize, Vec<f64>)> {
    let per = nn::size(&layers[0].input);
    let (rows, cols, data) = row_major(x)?;
    if cols != per {
        return e(format!(
            "sequential: each row of X must hold {per} values (input shape {:?}), got {cols}",
            layers[0].input
        ));
    }
    if let Kind::Embedding { vocab, .. } = layers[0].kind {
        if let Some(bad) = data.iter().find(|v| v.fract() != 0.0 || **v < 0.0 || **v >= vocab as f64) {
            return e(format!("sequential: token ids must be whole numbers 0..{}, got {bad}", vocab - 1));
        }
    }
    Ok((rows, data))
}

fn shape_field(m: &ModelHandle) -> R<Vec<usize>> {
    match m.field("input_shape") {
        Some(v) => shape_of(v, "sequential"),
        None => e("sequential: model has no input_shape"),
    }
}

/// Number of output values per sample.
pub(crate) fn output_size(m: &ModelHandle) -> R<usize> {
    let specs = match m.field("layers") { Some(Value::List(l)) => l.clone(), _ => return e("sequential: missing layers") };
    let layers = layers_of(&specs, &shape_field(m)?)?;
    Ok(layers.last().map(|l| nn::size(&l.output)).unwrap_or(0))
}

fn output_value(out: &[f64], n: usize) -> R<Value> {
    let k = out.len() / n.max(1);
    let rows: Vec<Vec<f64>> = out.chunks(k).map(|c| c.to_vec()).collect();
    Ok(mat_value(Matrix::from_rows(&rows).map_err(|se| EvalError { msg: se.to_string() })?))
}

pub(crate) fn predict(m: &ModelHandle, x: &Value) -> R<Value> {
    let (specs, params) = match (m.field("layers"), m.field("params")) {
        (Some(Value::List(l)), Some(Value::List(p))) => (l.clone(), p.clone()),
        _ => return e("predict: sequential model is missing its layers or params"),
    };
    let layers = layers_of(&specs, &shape_field(m)?)?;
    let params = params_of(&layers, &params)?;
    let (n, data) = samples(&layers, x)?;
    let pass = nn::forward(&layers, &params, &data, n, false, &mut || 1.0);
    output_value(&pass.out, n)
}

/// One training step's worth of work: the loss, one gradient per trainable
/// parameter (in the `(layer, name)` order of `leaves`), and the batch-norm
/// running statistics to store.
pub(crate) struct Step {
    pub loss: f64,
    pub leaves: Vec<(usize, &'static str, Value)>,
    pub grads: Vec<Value>,
    pub stats: Vec<(usize, Value, Value)>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn step(interp: &mut Interp, layers: &[Layer], params: &[Value], x: &Value, y: &Value, loss: &str, delta: f64) -> R<Step> {
    let native = params_of(layers, params)?;
    let (n, data) = samples(layers, x)?;
    let k = layers.last().map(|l| nn::size(&l.output)).unwrap_or(0);
    let classes = layers.last().and_then(|l| l.output.last().copied()).unwrap_or(1);
    let ydata = targets(y, n, k, classes, loss)?;
    let rng = &mut interp.rng;
    let pass = nn::forward(layers, &native, &data, n, true, &mut || rng.uniform());
    let (value, dout) = nn::loss(loss, delta, &pass.out, &ydata, n, classes).map_err(|msg| EvalError { msg: format!("fit: {msg}") })?;
    let (grads, _) = nn::backward(layers, &native, &pass, &dout, n);
    let mut out = Step { loss: value, leaves: Vec::new(), grads: Vec::new(), stats: Vec::new() };
    for (i, g) in grads.into_iter().enumerate() {
        for (key, v) in g {
            let shape = &native[i][key];
            out.grads.push(param_value(&Param { rows: shape.rows, cols: shape.cols, v })?);
            out.leaves.push((i, key, Value::Nothing));
        }
    }
    for (i, mean, var) in pass.stats {
        out.stats.push((i, Value::Vec(Arc::new(mean)), Value::Vec(Arc::new(var))));
    }
    Ok(out)
}

/// Store batch-norm running statistics into the (already updated) parameters.
pub(crate) fn store_stats(params: &mut [Value], stats: Vec<(usize, Value, Value)>) {
    for (i, mean, var) in stats {
        if let Value::Record(rec) = &params[i] {
            let mut rec = rec.as_ref().clone();
            for (k, v) in rec.iter_mut() {
                if k == "running_mean" {
                    *v = mean.clone();
                } else if k == "running_var" {
                    *v = var.clone();
                }
            }
            params[i] = Value::Record(Arc::new(rec));
        }
    }
}

/// Names handled by [`io_builtin`].
pub(crate) const IO_NAMES: &[&str] = &["load_weights", "net_evaluate", "save_weights"];

const MAGIC: &[u8; 4] = b"QUW1";

fn sequential_arg<'a>(args: &'a [Value], who: &str) -> R<&'a Arc<ModelHandle>> {
    match arg_get(args, 0) {
        Some(Value::Model(m)) if m.kind == "sequential" => Ok(m),
        _ => e(format!("{who}: the first argument must be a sequential model")),
    }
}

fn param_records(m: &ModelHandle) -> R<Arc<Vec<Value>>> {
    match m.field("params") {
        Some(Value::List(l)) => Ok(l.clone()),
        _ => e("the model has no parameters"),
    }
}

/// `QUW1`, entry count, then per parameter: layer, name, value count, f64s.
fn encode_weights(m: &ModelHandle) -> R<Vec<u8>> {
    let mut body = Vec::new();
    let mut entries = 0u32;
    for (i, rec) in param_records(m)?.iter().enumerate() {
        if let Value::Record(fields) = rec {
            for (name, v) in fields.iter() {
                let (_, _, data) = row_major(v)?;
                body.extend((i as u32).to_le_bytes());
                body.extend((name.len() as u16).to_le_bytes());
                body.extend(name.as_bytes());
                body.extend((data.len() as u32).to_le_bytes());
                for x in data {
                    body.extend(x.to_le_bytes());
                }
                entries += 1;
            }
        }
    }
    let mut out = MAGIC.to_vec();
    out.extend(entries.to_le_bytes());
    out.extend(body);
    Ok(out)
}

/// The model with its parameters replaced by those in `bytes`.
fn decode_weights(m: &ModelHandle, bytes: &[u8], path: &str) -> R<Value> {
    let bad = || EvalError { msg: format!("load_weights: `{path}` is not a weights file written by save_weights") };
    let mut at = 0usize;
    let mut take = |n: usize| -> R<&[u8]> {
        let s = bytes.get(at..at.saturating_add(n)).ok_or_else(bad)?;
        at += n;
        Ok(s)
    };
    if take(4)? != MAGIC {
        return Err(bad());
    }
    let u32_of = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let entries = u32_of(take(4)?);
    let mut records: Vec<Value> = param_records(m)?.as_ref().clone();
    let expected: usize = records.iter().map(|r| match r { Value::Record(f) => f.len(), _ => 0 }).sum();
    let mismatch = |what: String| EvalError { msg: format!("load_weights: `{path}` was saved from a different architecture ({what})") };
    if entries != expected {
        return Err(mismatch(format!("{entries} parameters, this model has {expected}")));
    }
    for _ in 0..entries {
        let layer = u32_of(take(4)?);
        let b = take(2)?;
        let len = u16::from_le_bytes([b[0], b[1]]) as usize;
        let name = String::from_utf8(take(len)?.to_vec()).map_err(|_| bad())?;
        let count = u32_of(take(4)?);
        let data: Vec<f64> = take(count.checked_mul(8).ok_or_else(bad)?)?
            .chunks_exact(8)
            .map(|c| f64::from_le_bytes(c.try_into().expect("8 bytes")))
            .collect();
        let Some(Value::Record(rec)) = records.get(layer) else {
            return Err(mismatch(format!("no layer {}", layer + 1)));
        };
        let mut rec = rec.as_ref().clone();
        let slot = rec.iter_mut().find(|(k, _)| *k == name).ok_or_else(|| mismatch(format!("layer {} has no `{name}`", layer + 1)))?;
        let (rows, cols, old) = row_major(&slot.1)?;
        if old.len() != data.len() {
            return Err(mismatch(format!("`{name}` of layer {} has {} values, the file {}", layer + 1, old.len(), data.len())));
        }
        // Keep the value's own form (matrix or vector).
        slot.1 = match &slot.1 {
            Value::Mat(_) => param_value(&Param { rows, cols, v: data })?,
            Value::Num(_) => Value::Num(data[0]),
            _ => Value::Vec(Arc::new(data)),
        };
        records[layer] = Value::Record(Arc::new(rec));
    }
    let fields: Vec<(String, Value)> = m
        .fields
        .iter()
        .map(|(k, v)| (k.clone(), if k == "params" { Value::List(Arc::new(records.clone())) } else { v.clone() }))
        .collect();
    Ok(Value::Model(Arc::new(ModelHandle::new("sequential", fields))))
}

pub(crate) struct Score {
    pub loss: f64,
    pub accuracy: Option<f64>,
    pub count: usize,
}

/// Loss (and accuracy, for the classification losses) of `model` over a
/// dataset or an `(X, Y)` pair, a few hundred samples at a time.
pub(crate) fn score(interp: &mut Interp, model: &ModelHandle, data: &Value, y: Option<&Value>, loss: &str, delta: f64) -> R<Score> {
    let source = match data {
        Value::Model(m) if m.kind == "dataset" => Some(crate::nn_data::open(m)?),
        _ => None,
    };
    let (x, y) = match (&source, data, y) {
        (Some(_), _, _) => (Value::Nothing, Value::Nothing),
        (None, x, Some(y)) => (x.clone(), y.clone()),
        (None, Value::List(pair), None) if pair.len() == 2 => (pair[0].clone(), pair[1].clone()),
        _ => return e("expected a dataset, or X and Y. As one value write (X, Y) with round brackets, as in validation=(X, Y): [X, Y] is one matrix of both"),
    };
    let n = match &source {
        Some(s) => s.len(),
        None => row_major(&x)?.0,
    };
    // Width of one softmax: the last dimension of the network's output.
    let classes = match model.field("input_shape") {
        Some(_) => {
            let specs = match model.field("layers") { Some(Value::List(l)) => l.clone(), _ => return e("model has no layers") };
            let layers = layers_of(&specs, &shape_field(model)?)?;
            layers.last().and_then(|l| l.output.last().copied()).unwrap_or(1)
        }
        None => 0,
    };
    let (mut total, mut hits, mut rows) = (0.0, 0usize, 0usize);
    for start in (0..n).step_by(256) {
        let idx: Vec<usize> = (start..n.min(start + 256)).collect();
        let (xb, yb) = match &source {
            Some(s) => s.batch(&idx, None)?,
            None => (crate::seq_take_rows(&x, &idx)?, crate::seq_take_rows(&y, &idx)?),
        };
        let out = crate::sequential_predict(interp, model, &xb)?;
        let (_, width, out) = row_major(&out)?;
        let k = if classes == 0 { width } else { classes };
        let target = targets(&yb, idx.len(), width, k, loss)?;
        let (value, _) = nn::loss(loss, delta, &out, &target, idx.len(), k).map_err(|msg| EvalError { msg })?;
        total += value * idx.len() as f64;
        match loss {
            "cross_entropy" => {
                let best = |row: &[f64]| row.iter().enumerate().fold(0, |m, (i, v)| if *v > row[m] { i } else { m });
                for (a, b) in out.chunks(k).zip(target.chunks(k)) {
                    hits += (best(a) == best(b)) as usize;
                    rows += 1;
                }
            }
            "bce" => {
                for (a, b) in out.iter().zip(&target) {
                    hits += ((*a > 0.0) == (*b > 0.5)) as usize;
                    rows += 1;
                }
            }
            _ => {}
        }
    }
    Ok(Score { loss: total / n.max(1) as f64, accuracy: (rows > 0).then(|| hits as f64 / rows as f64), count: n })
}

/// `Y` as a flat `n x width` target. For cross-entropy a vector of class
/// indices (or `n x steps` indices for per-step outputs) becomes one-hot.
fn targets(y: &Value, n: usize, width: usize, classes: usize, loss: &str) -> R<Vec<f64>> {
    let (yr, yc, data) = row_major(y)?;
    if (yr == n && yc == width) || (width == 1 && yr == 1 && yc == n) {
        return Ok(data);
    }
    let positions = width / classes.max(1);
    let indices = loss == "cross_entropy" && classes >= 2 && data.len() == n * positions;
    if !indices {
        return e(format!("fit: Y must be {n} x {width} (one row per sample), got {yr} x {yc}"));
    }
    let mut out = vec![0.0; n * width];
    for (i, &c) in data.iter().enumerate() {
        if c.fract() != 0.0 || c < 0.0 || c >= classes as f64 {
            return e(format!("fit: class indices must be 0..{}, got {c}", classes - 1));
        }
        out[i * classes + c as usize] = 1.0;
    }
    Ok(out)
}

pub(crate) fn io_builtin(interp: &mut Interp, name: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let model = sequential_arg(args, name)?.clone();
    if name == "net_evaluate" {
        let data = arg_get(args, 1).ok_or_else(|| EvalError { msg: "net_evaluate(net, data, [y]): needs data".into() })?;
        let loss = style_str(style, "loss").unwrap_or_else(|| "cross_entropy".to_string());
        let delta = style_num(style, "delta").unwrap_or(1.0);
        let s = score(interp, &model, data, arg_get(args, 2), &loss, delta)?;
        let mut rec = vec![("loss".to_string(), Value::Num(s.loss))];
        if let Some(a) = s.accuracy {
            rec.push(("accuracy".to_string(), Value::Num(a)));
        }
        rec.push(("count".to_string(), Value::Num(s.count as f64)));
        return Ok(Value::Record(Arc::new(rec)));
    }
    let path = crate::text_arg(args, 1)?.to_string();
    let io = |err: std::io::Error| EvalError { msg: format!("{name}: `{path}`: {err}") };
    if name == "save_weights" {
        // Write beside the target and rename, so an interrupted checkpoint
        // never destroys the previous one.
        let target = crate::qfs::path(&path);
        let mut tmp = target.clone().into_os_string();
        tmp.push(".part");
        std::fs::write(&tmp, encode_weights(&model)?).map_err(io)?;
        std::fs::rename(&tmp, &target).map_err(io)?;
        Ok(Value::Nothing)
    } else {
        decode_weights(&model, &crate::qfs::read(&path).map_err(io)?, &path)
    }
}
