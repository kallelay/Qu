//! Native layers for `sequential(..., input=)` models: convolution, pooling,
//! normalisation, residual blocks, recurrent cells and transformer blocks.
//!
//! Each sample is one row of `X`, flattened in this order: images are
//! channel, height, width (as in PyTorch); sequences are time, then features.
//! Every layer has a hand-written forward and backward pass over plain `f64`
//! slices (row-major weights), so nothing here touches the interpreter's tape:
//! `sequential_fit` asks for `(loss, gradients)` and keeps using its own
//! optimizers, minibatching and clipping. Samples are processed in parallel;
//! only batch normalisation and dropout look across the batch.
//!
//! The finite-difference test at the bottom checks every backward pass,
//! parameters and inputs both.

use rayon::prelude::*;
use std::collections::BTreeMap;

/// Per-sample shape: `[features]`, `[channels, height, width]` or
/// `[time, features]`.
pub(crate) type Shape = Vec<usize>;

pub(crate) fn size(s: &[usize]) -> usize {
    s.iter().product()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Act {
    None,
    Relu,
    LeakyRelu(f64),
    Gelu,
    Silu,
    Tanh,
    Sigmoid,
}

impl Act {
    pub(crate) fn parse(name: &str, alpha: f64) -> Option<Act> {
        Some(match name {
            "none" => Act::None,
            "relu" => Act::Relu,
            "leaky_relu" => Act::LeakyRelu(alpha),
            "gelu" => Act::Gelu,
            "silu" => Act::Silu,
            "tanh" => Act::Tanh,
            "sigmoid" => Act::Sigmoid,
            _ => return None,
        })
    }

    fn relu_family(self) -> bool {
        matches!(self, Act::Relu | Act::LeakyRelu(_) | Act::Gelu | Act::Silu)
    }

    fn f(self, x: f64) -> f64 {
        match self {
            Act::None => x,
            // A missing value stays missing; `max` makes 0 of it.
            Act::Relu => if x > 0.0 || x.is_nan() { x } else { 0.0 },
            Act::LeakyRelu(a) => if x > 0.0 { x } else { a * x },
            Act::Gelu => {
                let c = (2.0 / std::f64::consts::PI).sqrt();
                0.5 * x * (1.0 + (c * (x + 0.044715 * x * x * x)).tanh())
            }
            Act::Silu => x * sigmoid(x),
            Act::Tanh => x.tanh(),
            Act::Sigmoid => sigmoid(x),
        }
    }

    fn df(self, x: f64) -> f64 {
        match self {
            Act::None => 1.0,
            Act::Relu => if x > 0.0 { 1.0 } else { 0.0 },
            Act::LeakyRelu(a) => if x > 0.0 { 1.0 } else { a },
            Act::Gelu => {
                let c = (2.0 / std::f64::consts::PI).sqrt();
                let t = (c * (x + 0.044715 * x * x * x)).tanh();
                0.5 * (1.0 + t) + 0.5 * x * (1.0 - t * t) * c * (1.0 + 3.0 * 0.044715 * x * x)
            }
            Act::Silu => {
                let s = sigmoid(x);
                s + x * s * (1.0 - s)
            }
            Act::Tanh => 1.0 - x.tanh().powi(2),
            Act::Sigmoid => {
                let s = sigmoid(x);
                s * (1.0 - s)
            }
        }
    }
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Cell {
    Rnn,
    Gru,
    Lstm,
}

impl Cell {
    fn gates(self) -> usize {
        match self {
            Cell::Rnn => 1,
            Cell::Gru => 3,
            Cell::Lstm => 4,
        }
    }
}

/// A layer as the user described it. Shapes are filled in by [`build`].
#[derive(Debug, Clone)]
pub(crate) enum Kind {
    Dense { units: usize, act: Act },
    /// The same dense layer applied to every time step of a sequence.
    StepDense { units: usize, act: Act },
    Dropout { rate: f64 },
    Conv { filters: usize, k: usize, stride: usize, pad: usize, act: Act },
    /// Depthwise `k x k` then pointwise `1 x 1` (the Xception building block).
    SepConv { filters: usize, k: usize, stride: usize, pad: usize, act: Act },
    Pool { k: usize, stride: usize, max: bool },
    /// Mean over the spatial dimensions of an image, or over time of a sequence.
    GlobalAvgPool,
    BatchNorm,
    LayerNorm,
    ResBegin,
    ResEnd { act: Act },
    Recurrent { cell: Cell, hidden: usize, sequences: bool },
    Embedding { vocab: usize, dim: usize },
    Positional,
    Transformer { heads: usize, ff: usize, causal: bool },
    /// Root-mean-square normalisation (no mean subtraction, no bias): the
    /// norm of Llama and Qwen.
    RmsNorm,
    /// A Qwen-style decoder block: RMSNorm, grouped-query causal attention
    /// with rotary position embeddings and query/key/value biases, then a
    /// SwiGLU feed-forward, both with residual connections.
    Llm { heads: usize, kv_heads: usize, ff: usize, rope_base: f64 },
}

#[derive(Debug, Clone)]
pub(crate) struct Param {
    pub rows: usize,
    pub cols: usize,
    pub v: Vec<f64>,
}

impl Param {
    fn zeros(rows: usize, cols: usize) -> Param {
        Param { rows, cols, v: vec![0.0; rows * cols] }
    }
    fn filled(rows: usize, cols: usize, x: f64) -> Param {
        Param { rows, cols, v: vec![x; rows * cols] }
    }
}

pub(crate) type Params = BTreeMap<&'static str, Param>;
pub(crate) type Grads = BTreeMap<&'static str, Vec<f64>>;

/// Names of every trainable parameter and of the batch-norm running statistics.
pub(crate) const TRAINABLE: &[&str] = &[
    "w", "b", "pw", "pb", "gamma", "beta", "wx", "wh", "wq", "wk", "wv", "wo", "w1", "b1", "w2", "b2", "g1", "e1",
    "g2", "e2", "wg", "wu", "wd", "bq", "bk", "bv", "r1", "r2",
];
pub(crate) const STATE: &[&str] = &["running_mean", "running_var"];

#[derive(Debug, Clone)]
pub(crate) struct Layer {
    pub kind: Kind,
    pub input: Shape,
    pub output: Shape,
    /// For `ResEnd`: the shape at the matching `ResBegin` (the skip branch).
    pub skip: Shape,
}

fn conv_out(n: usize, k: usize, stride: usize, pad: usize) -> Option<usize> {
    if n + 2 * pad < k {
        None
    } else {
        Some((n + 2 * pad - k) / stride + 1)
    }
}

fn image(s: &Shape, what: &str) -> Result<(usize, usize, usize), String> {
    match s.as_slice() {
        [c, h, w] => Ok((*c, *h, *w)),
        _ => Err(format!("{what} needs an image input (channels, height, width), got shape {s:?}")),
    }
}

fn sequence(s: &Shape, what: &str) -> Result<(usize, usize), String> {
    match s.as_slice() {
        [t, f] => Ok((*t, *f)),
        _ => Err(format!("{what} needs a sequence input (time, features), got shape {s:?}")),
    }
}

/// Shape inference over the flat layer list.
pub(crate) fn build(kinds: &[Kind], input: &[usize]) -> Result<Vec<Layer>, String> {
    if input.is_empty() || input.len() > 3 || input.contains(&0) {
        return Err(format!("input= must be 1 to 3 positive sizes, got {input:?}"));
    }
    let mut shape: Shape = input.to_vec();
    let mut stack: Vec<Shape> = Vec::new();
    let mut out = Vec::with_capacity(kinds.len());
    for (i, kind) in kinds.iter().enumerate() {
        let at = |m: String| format!("layer {}: {m}", i + 1);
        let before = shape.clone();
        let mut skip = Vec::new();
        shape = match *kind {
            Kind::Dense { units, .. } => vec![units],
            Kind::StepDense { units, .. } => {
                let (t, _) = sequence(&before, "dense_layer(per_step=true)").map_err(at)?;
                vec![t, units]
            }
            Kind::Dropout { .. } | Kind::LayerNorm | Kind::RmsNorm | Kind::BatchNorm => before.clone(),
            Kind::Conv { filters, k, stride, pad, .. } | Kind::SepConv { filters, k, stride, pad, .. } => {
                let (_, h, w) = image(&before, "a convolution").map_err(at)?;
                match (conv_out(h, k, stride, pad), conv_out(w, k, stride, pad)) {
                    (Some(h2), Some(w2)) => vec![filters, h2, w2],
                    _ => return Err(at(format!("kernel {k} does not fit a {h}x{w} image"))),
                }
            }
            Kind::Pool { k, stride, .. } => {
                let (c, h, w) = image(&before, "pooling").map_err(at)?;
                match (conv_out(h, k, stride, 0), conv_out(w, k, stride, 0)) {
                    (Some(h2), Some(w2)) => vec![c, h2, w2],
                    _ => return Err(at(format!("pool size {k} does not fit a {h}x{w} image"))),
                }
            }
            Kind::GlobalAvgPool => match before.as_slice() {
                [c, _, _] => vec![*c],
                [_, f] => vec![*f],
                _ => return Err(at(format!("global pooling needs an image or a sequence, got shape {before:?}"))),
            },
            Kind::ResBegin => {
                stack.push(before.clone());
                before.clone()
            }
            Kind::ResEnd { .. } => {
                skip = stack.pop().ok_or_else(|| at("unmatched end of residual block".into()))?;
                if skip != before {
                    let ok = matches!((skip.len(), before.len()), (1, 1) | (3, 3));
                    if !ok {
                        return Err(at(format!("residual branch changes shape {skip:?} to {before:?}, which has no projection")));
                    }
                }
                before.clone()
            }
            Kind::Recurrent { hidden, sequences, .. } => {
                let (t, _) = sequence(&before, "a recurrent layer").map_err(at)?;
                if sequences { vec![t, hidden] } else { vec![hidden] }
            }
            Kind::Embedding { dim, .. } => match before.as_slice() {
                [t] => vec![*t, dim],
                _ => return Err(at(format!("an embedding needs a row of token ids (input=[length]), got shape {before:?}"))),
            },
            Kind::Positional => {
                sequence(&before, "positional encoding").map_err(at)?;
                before.clone()
            }
            Kind::Transformer { heads, .. } => {
                let (_, d) = sequence(&before, "a transformer layer").map_err(at)?;
                if heads == 0 || d % heads != 0 {
                    return Err(at(format!("heads={heads} must divide the feature size {d}")));
                }
                before.clone()
            }
            Kind::Llm { heads, kv_heads, .. } => {
                let (_, d) = sequence(&before, "a qwen layer").map_err(at)?;
                if heads == 0 || d % heads != 0 {
                    return Err(at(format!("heads={heads} must divide the feature size {d}")));
                }
                if kv_heads == 0 || heads % kv_heads != 0 {
                    return Err(at(format!("kv_heads={kv_heads} must divide heads={heads}")));
                }
                if (d / heads) % 2 != 0 {
                    return Err(at(format!("rotary embeddings need an even head size, got {}", d / heads)));
                }
                before.clone()
            }
        };
        if size(&shape) == 0 {
            return Err(at("produces an empty output".into()));
        }
        // `ff=0` means "four times the feature size", the usual transformer ratio.
        let mut kind = kind.clone();
        if let Kind::Transformer { ff, .. } = &mut kind {
            if *ff == 0 {
                *ff = 4 * before[1];
            }
        }
        // For a qwen layer `ff=0` means the Llama ratio: 8/3 of the feature
        // size, rounded up to a multiple of 8.
        if let Kind::Llm { ff, .. } = &mut kind {
            if *ff == 0 {
                *ff = ((8 * before[1] + 2) / 3).div_ceil(8) * 8;
            }
        }
        out.push(Layer { kind, input: before, output: shape.clone(), skip });
    }
    if !stack.is_empty() {
        return Err("a residual block was opened and never closed".into());
    }
    Ok(out)
}

/// Initial parameters. `normal()` must return a standard normal draw.
pub(crate) fn init(layer: &Layer, normal: &mut dyn FnMut() -> f64) -> Params {
    let mut rand = |rows: usize, cols: usize, std: f64| Param { rows, cols, v: (0..rows * cols).map(|_| std * normal()).collect() };
    let he = |act: Act, fan_in: usize| ((if act.relu_family() { 2.0 } else { 1.0 }) / fan_in.max(1) as f64).sqrt();
    let mut p = Params::new();
    match layer.kind {
        Kind::Dense { units, act } => {
            let n = size(&layer.input);
            p.insert("w", rand(n, units, he(act, n)));
            p.insert("b", Param::zeros(1, units));
        }
        Kind::StepDense { units, act } => {
            let f = layer.input[1];
            p.insert("w", rand(f, units, he(act, f)));
            p.insert("b", Param::zeros(1, units));
        }
        Kind::Conv { filters, k, act, .. } => {
            let c = layer.input[0];
            p.insert("w", rand(filters, c * k * k, he(act, c * k * k)));
            p.insert("b", Param::zeros(1, filters));
        }
        Kind::SepConv { filters, k, act, .. } => {
            let c = layer.input[0];
            p.insert("w", rand(c, k * k, he(Act::None, k * k)));
            p.insert("pw", rand(filters, c, he(act, c)));
            p.insert("pb", Param::zeros(1, filters));
        }
        Kind::BatchNorm => {
            let c = layer.input[0];
            p.insert("gamma", Param::filled(1, c, 1.0));
            p.insert("beta", Param::zeros(1, c));
            p.insert("running_mean", Param::zeros(1, c));
            p.insert("running_var", Param::filled(1, c, 1.0));
        }
        Kind::LayerNorm => {
            let d = *layer.input.last().unwrap_or(&1);
            p.insert("gamma", Param::filled(1, d, 1.0));
            p.insert("beta", Param::zeros(1, d));
        }
        Kind::ResEnd { .. } => {
            // 1x1 projection of the skip branch when the block changes shape.
            if layer.skip != layer.input {
                let (a, b) = (layer.skip[0], layer.input[0]);
                p.insert("w", rand(b, a, he(Act::None, a)));
                p.insert("b", Param::zeros(1, b));
            }
        }
        Kind::Recurrent { cell, hidden, .. } => {
            let f = layer.input[1];
            let g = cell.gates();
            p.insert("wx", rand(g * hidden, f, he(Act::None, f)));
            p.insert("wh", rand(g * hidden, hidden, 0.9 * he(Act::None, hidden)));
            let mut b = Param::zeros(1, g * hidden);
            if cell == Cell::Lstm {
                // forget-gate bias 1: remember by default at the start.
                for v in &mut b.v[hidden..2 * hidden] {
                    *v = 1.0;
                }
            }
            p.insert("b", b);
        }
        Kind::Embedding { vocab, dim } => {
            p.insert("w", rand(vocab, dim, (1.0 / dim as f64).sqrt()));
        }
        Kind::RmsNorm => {
            let d = *layer.input.last().unwrap_or(&1);
            p.insert("gamma", Param::filled(1, d, 1.0));
        }
        Kind::Llm { heads, kv_heads, ff, .. } => {
            let d = layer.input[1];
            let kvd = kv_heads * (d / heads);
            let s = (1.0 / d as f64).sqrt();
            p.insert("wq", rand(d, d, s));
            p.insert("wk", rand(d, kvd, s));
            p.insert("wv", rand(d, kvd, s));
            p.insert("wo", rand(d, d, s));
            p.insert("bq", Param::zeros(1, d));
            p.insert("bk", Param::zeros(1, kvd));
            p.insert("bv", Param::zeros(1, kvd));
            p.insert("wg", rand(d, ff, s));
            p.insert("wu", rand(d, ff, s));
            p.insert("wd", rand(ff, d, (1.0 / ff as f64).sqrt()));
            p.insert("r1", Param::filled(1, d, 1.0));
            p.insert("r2", Param::filled(1, d, 1.0));
        }
        Kind::Transformer { ff, .. } => {
            let d = layer.input[1];
            let s = (1.0 / d as f64).sqrt();
            for k in ["wq", "wk", "wv", "wo"] {
                p.insert(k, rand(d, d, s));
            }
            p.insert("w1", rand(d, ff, (2.0 / d as f64).sqrt()));
            p.insert("b1", Param::zeros(1, ff));
            p.insert("w2", rand(ff, d, (1.0 / ff as f64).sqrt()));
            p.insert("b2", Param::zeros(1, d));
            for k in ["g1", "g2"] {
                p.insert(k, Param::filled(1, d, 1.0));
            }
            for k in ["e1", "e2"] {
                p.insert(k, Param::zeros(1, d));
            }
        }
        _ => {}
    }
    p
}

// ---------------------------------------------------------------- kernels

/// A strided matrix operand: `(data, row step, column step)`.
type View<'a> = (&'a [f64], usize, usize);

/// `c += a @ b` for `a` (m, k), `b` (k, n) and a row-major `c` (m, n), using
/// the SIMD kernel behind `*` on matrices. A transpose is a swap of steps.
fn gemm(m: usize, k: usize, n: usize, a: View, b: View, c: &mut [f64]) {
    if m == 0 || k == 0 || n == 0 {
        return;
    }
    let last = |rows: usize, cols: usize, v: &View| (rows - 1) * v.1 + (cols - 1) * v.2;
    assert!(last(m, k, &a) < a.0.len() && last(k, n, &b) < b.0.len() && m * n <= c.len(), "gemm: operand too short");
    // SAFETY: the assertion above bounds every element the kernel can touch,
    // and `c` is borrowed mutably so it cannot alias `a` or `b`.
    unsafe {
        matrixmultiply::dgemm(
            m, k, n, 1.0,
            a.0.as_ptr(), a.1 as isize, a.2 as isize,
            b.0.as_ptr(), b.1 as isize, b.2 as isize,
            1.0, c.as_mut_ptr(), n as isize, 1,
        );
    }
}

/// `y += x @ w` for `x` (rows, a), `w` (a, b).
fn mm(x: &[f64], w: &[f64], rows: usize, a: usize, b: usize, y: &mut [f64]) {
    // A few rows (a single dense sample) are faster in the plain loop.
    if rows >= 4 {
        return gemm(rows, a, b, (x, a, 1), (w, b, 1), y);
    }
    for r in 0..rows {
        let out = &mut y[r * b..(r + 1) * b];
        for i in 0..a {
            let v = x[r * a + i];
            if v != 0.0 {
                for (o, wv) in out.iter_mut().zip(&w[i * b..(i + 1) * b]) {
                    *o += v * wv;
                }
            }
        }
    }
}

/// Backward of [`mm`]: adds `dw += x' @ dy` and `dx += dy @ w'`.
fn mm_back(x: &[f64], w: &[f64], dy: &[f64], rows: usize, a: usize, b: usize, dw: &mut [f64], dx: &mut [f64]) {
    if rows >= 4 {
        gemm(a, rows, b, (x, 1, a), (dy, b, 1), dw);
        gemm(rows, b, a, (dy, b, 1), (w, 1, b), dx);
        return;
    }
    for r in 0..rows {
        let d = &dy[r * b..(r + 1) * b];
        for i in 0..a {
            let row = &w[i * b..(i + 1) * b];
            let v = x[r * a + i];
            let mut acc = 0.0;
            for j in 0..b {
                acc += d[j] * row[j];
                dw[i * b + j] += v * d[j];
            }
            dx[r * a + i] += acc;
        }
    }
}

thread_local! {
    /// Column image and its gradient, reused between samples: a fresh buffer
    /// of this size per sample costs more than the product it feeds.
    static COLUMNS: std::cell::RefCell<(Vec<f64>, Vec<f64>)> = Default::default();
}

struct ConvGeom {
    c: usize,
    h: usize,
    w: usize,
    h2: usize,
    w2: usize,
    k: usize,
    stride: usize,
    pad: usize,
}

impl ConvGeom {
    fn new(l: &Layer, k: usize, stride: usize, pad: usize) -> ConvGeom {
        ConvGeom { c: l.input[0], h: l.input[1], w: l.input[2], h2: l.output[1], w2: l.output[2], k, stride, pad }
    }

    /// Calls `f(out_start, kernel_index, in_start, count)` for every run of
    /// in-bounds taps along an output row: output `out_start + n` reads input
    /// `in_start + n * stride`. Whole runs keep the inner loops tight enough
    /// for the compiler to vectorise.
    fn runs(&self, mut f: impl FnMut(usize, usize, usize, usize)) {
        for oy in 0..self.h2 {
            for ky in 0..self.k {
                let iy = (oy * self.stride + ky) as isize - self.pad as isize;
                if iy < 0 || iy >= self.h as isize {
                    continue;
                }
                for kx in 0..self.k {
                    let first = self.pad.saturating_sub(kx).div_ceil(self.stride);
                    let Some(room) = (self.w + self.pad).checked_sub(kx + 1) else { continue };
                    let end = (room / self.stride + 1).min(self.w2);
                    if first >= end {
                        continue;
                    }
                    let ix = first * self.stride + kx - self.pad;
                    f(oy * self.w2 + first, ky * self.k + kx, iy as usize * self.w + ix, end - first);
                }
            }
        }
    }

    /// One column per output pixel holding the `c * k * k` inputs it sees (in
    /// the order the kernel weights are stored), zero where padding reaches.
    /// A convolution is then one matrix product with the weights.
    fn columns(&self, x: &[f64], cols: &mut Vec<f64>) {
        let (area, kk, plane, s) = (self.h2 * self.w2, self.k * self.k, self.h * self.w, self.stride);
        cols.clear();
        cols.resize(self.c * kk * area, 0.0);
        for c in 0..self.c {
            let src = &x[c * plane..][..plane];
            self.runs(|o, tap, i, n| {
                let out = &mut cols[(c * kk + tap) * area + o..][..n];
                if s == 1 {
                    out.copy_from_slice(&src[i..i + n]);
                } else {
                    for (a, b) in out.iter_mut().zip(src[i..].iter().step_by(s)) {
                        *a = *b;
                    }
                }
            });
        }
    }

    /// The transpose of [`columns`]: adds a column gradient back onto the image.
    fn uncolumns(&self, d: &[f64], dx: &mut [f64]) {
        let (area, kk, plane, s) = (self.h2 * self.w2, self.k * self.k, self.h * self.w, self.stride);
        for c in 0..self.c {
            let out = &mut dx[c * plane..][..plane];
            self.runs(|o, tap, i, n| {
                let g = &d[(c * kk + tap) * area + o..][..n];
                if s == 1 {
                    for (a, b) in out[i..i + n].iter_mut().zip(g) {
                        *a += b;
                    }
                } else {
                    for (k, b) in g.iter().enumerate() {
                        out[i + k * s] += b;
                    }
                }
            });
        }
    }

    /// `dst += kernel (*) src` for one input channel and one output channel.
    fn correlate(&self, kernel: &[f64], src: &[f64], dst: &mut [f64]) {
        let s = self.stride;
        self.runs(|o, kk, i, n| {
            let w = kernel[kk];
            let out = &mut dst[o..o + n];
            if s == 1 {
                for (a, b) in out.iter_mut().zip(&src[i..i + n]) {
                    *a += w * b;
                }
            } else {
                for (a, b) in out.iter_mut().zip(src[i..].iter().step_by(s)) {
                    *a += w * b;
                }
            }
        });
    }

    /// Backward of [`correlate`]: `d` is the gradient at the output.
    fn correlate_back(&self, kernel: &[f64], src: &[f64], d: &[f64], dk: &mut [f64], dsrc: &mut [f64]) {
        let s = self.stride;
        self.runs(|o, kk, i, n| {
            let w = kernel[kk];
            let d = &d[o..o + n];
            if s == 1 {
                dk[kk] += dot(d, &src[i..i + n]);
                for (a, b) in dsrc[i..i + n].iter_mut().zip(d) {
                    *a += w * b;
                }
            } else {
                for (k, b) in d.iter().enumerate() {
                    dk[kk] += b * src[i + k * s];
                    dsrc[i + k * s] += w * b;
                }
            }
        });
    }

    /// Every tap one at a time (pooling).
    fn taps(&self, mut f: impl FnMut(usize, usize)) {
        self.runs(|o, _, i, n| {
            for k in 0..n {
                f(o + k, i + k * self.stride);
            }
        });
    }
}

/// Dot product in four lanes (a plain float sum is not auto-vectorised).
fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut lanes = [0.0; 4];
    let (a4, b4) = (a.chunks_exact(4), b.chunks_exact(4));
    let tail: f64 = a4.remainder().iter().zip(b4.remainder()).map(|(x, y)| x * y).sum();
    for (x, y) in a4.zip(b4) {
        for k in 0..4 {
            lanes[k] += x[k] * y[k];
        }
    }
    lanes.iter().sum::<f64>() + tail
}

/// Sums `f(channel, value index)` per channel over a batch whose samples hold
/// `ni` values, `block` consecutive ones per channel.
fn channel_sums(len: usize, ni: usize, block: usize, f: impl Fn(usize, usize) -> f64 + Sync) -> Vec<f64> {
    // One partial sum per sample, added in order: the same result on any
    // number of threads.
    let one = |s: usize| {
        (0..ni / block)
            .map(|j| {
                let from = s * ni + j * block;
                (from..from + block).map(|i| f(j, i)).sum::<f64>()
            })
            .collect::<Vec<_>>()
    };
    let parts: Vec<Vec<f64>> = if len > GRAIN {
        (0..len / ni).into_par_iter().map(one).collect()
    } else {
        (0..len / ni).map(one).collect()
    };
    let mut sums = vec![0.0; ni / block];
    for part in parts {
        sums.iter_mut().zip(part).for_each(|(a, b)| *a += b);
    }
    sums
}

/// A new batch with value `i` of channel `j` given by `f(j, i)`.
fn per_channel(len: usize, ni: usize, block: usize, f: impl Fn(usize, usize) -> f64 + Sync) -> Vec<f64> {
    let mut out = vec![0.0; len];
    let fill = |(s, sample): (usize, &mut [f64])| {
        for (j, ch) in sample.chunks_mut(block).enumerate() {
            let from = s * ni + j * block;
            for (k, o) in ch.iter_mut().enumerate() {
                *o = f(j, from + k);
            }
        }
    };
    if len > GRAIN {
        out.par_chunks_mut(ni).enumerate().for_each(fill);
    } else {
        out.chunks_mut(ni).enumerate().for_each(fill);
    }
    out
}

fn layer_norm_fwd(x: &[f64], d: usize, g: &[f64], e: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let mut y = vec![0.0; x.len()];
    let mut cache = Vec::with_capacity(x.len() + x.len() / d); // xhat..., then 1/std per row
    let mut inv = Vec::with_capacity(x.len() / d);
    for (r, row) in x.chunks(d).enumerate() {
        let mean = row.iter().sum::<f64>() / d as f64;
        let var = row.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / d as f64;
        let is = 1.0 / (var + 1e-5).sqrt();
        inv.push(is);
        for j in 0..d {
            let h = (row[j] - mean) * is;
            cache.push(h);
            y[r * d + j] = g[j] * h + e[j];
        }
    }
    cache.extend(inv);
    (y, cache)
}

fn layer_norm_back(cache: &[f64], dy: &[f64], d: usize, g: &[f64], dg: &mut [f64], de: &mut [f64]) -> Vec<f64> {
    let rows = dy.len() / d;
    let mut dx = vec![0.0; dy.len()];
    for r in 0..rows {
        let h = &cache[r * d..(r + 1) * d];
        let is = cache[rows * d + r];
        let dh: Vec<f64> = (0..d).map(|j| dy[r * d + j] * g[j]).collect();
        let mean_dh = dh.iter().sum::<f64>() / d as f64;
        let mean_hdh = dh.iter().zip(h).map(|(a, b)| a * b).sum::<f64>() / d as f64;
        for j in 0..d {
            dg[j] += dy[r * d + j] * h[j];
            de[j] += dy[r * d + j];
            dx[r * d + j] = is * (dh[j] - mean_dh - h[j] * mean_hdh);
        }
    }
    dx
}

fn positional(t: usize, d: usize) -> Vec<f64> {
    let mut p = vec![0.0; t * d];
    for pos in 0..t {
        for i in 0..d {
            let angle = pos as f64 / 10000f64.powf((2 * (i / 2)) as f64 / d as f64);
            p[pos * d + i] = if i % 2 == 0 { angle.sin() } else { angle.cos() };
        }
    }
    p
}

// ------------------------------------------------------ per-sample passes

/// What a layer's forward pass keeps for its backward pass.
type Cache = Vec<Vec<f64>>;

fn forward_one(l: &Layer, p: &Params, x: &[f64], skip: Option<&[f64]>) -> (Vec<f64>, Cache) {
    let n_out = size(&l.output);
    match l.kind {
        Kind::Dense { units, act } => {
            let mut z = p["b"].v.clone();
            mm(x, &p["w"].v, 1, x.len(), units, &mut z);
            (z.iter().map(|&v| act.f(v)).collect(), vec![z])
        }
        Kind::StepDense { units, act } => {
            let (t, f) = (l.input[0], l.input[1]);
            let mut z: Vec<f64> = (0..t).flat_map(|_| p["b"].v.iter().cloned()).collect();
            mm(x, &p["w"].v, t, f, units, &mut z);
            (z.iter().map(|&v| act.f(v)).collect(), vec![z])
        }
        Kind::Conv { filters, k, stride, pad, act } => {
            let g = ConvGeom::new(l, k, stride, pad);
            let area = g.h2 * g.w2;
            let (w, b) = (&p["w"].v, &p["b"].v);
            let mut z: Vec<f64> = (0..n_out).map(|i| b[i / area]).collect();
            let depth = g.c * k * k;
            COLUMNS.with_borrow_mut(|(cols, _)| {
                g.columns(x, cols);
                gemm(filters, depth, area, (w, depth, 1), (cols, area, 1), &mut z);
            });
            (z.iter().map(|&v| act.f(v)).collect(), vec![z])
        }
        Kind::SepConv { filters, k, stride, pad, act } => {
            let g = ConvGeom::new(l, k, stride, pad);
            let area = g.h2 * g.w2;
            let w = &p["w"].v;
            let mut mid = vec![0.0; g.c * area];
            for c in 0..g.c {
                let kern = &w[c * k * k..][..k * k];
                let src = &x[c * g.h * g.w..][..g.h * g.w];
                g.correlate(kern, src, &mut mid[c * area..][..area]);
            }
            let (pw, pb) = (&p["pw"].v, &p["pb"].v);
            let mut z: Vec<f64> = (0..n_out).map(|i| pb[i / area]).collect();
            gemm(filters, g.c, area, (pw, g.c, 1), (&mid, area, 1), &mut z);
            (z.iter().map(|&v| act.f(v)).collect(), vec![z, mid])
        }
        Kind::Pool { k, stride, max } => {
            let g = ConvGeom::new(l, k, stride, 0);
            let area = g.h2 * g.w2;
            let mut y = vec![if max { f64::NEG_INFINITY } else { 0.0 }; n_out];
            let mut arg = vec![0.0; n_out];
            for c in 0..g.c {
                let base = c * g.h * g.w;
                let o0 = c * area;
                g.taps(|o, i| {
                    let v = x[base + i];
                    if !max {
                        y[o0 + o] += v / (k * k) as f64;
                    } else if v > y[o0 + o] {
                        y[o0 + o] = v;
                        arg[o0 + o] = (base + i) as f64;
                    }
                });
            }
            (y, vec![arg])
        }
        Kind::GlobalAvgPool => {
            let y = if l.input.len() == 3 {
                let area = l.input[1] * l.input[2];
                x.chunks(area).map(|c| c.iter().sum::<f64>() / area as f64).collect()
            } else {
                let (t, f) = (l.input[0], l.input[1]);
                (0..f).map(|j| (0..t).map(|i| x[i * f + j]).sum::<f64>() / t as f64).collect()
            };
            (y, vec![])
        }
        Kind::LayerNorm => {
            let d = *l.input.last().unwrap_or(&1);
            let (y, c) = layer_norm_fwd(x, d, &p["gamma"].v, &p["beta"].v);
            (y, vec![c])
        }
        Kind::ResBegin => (x.to_vec(), vec![]),
        Kind::ResEnd { act } => {
            let skip = skip.expect("residual end without its saved input");
            let mut z = x.to_vec();
            if l.skip == l.input {
                for (a, b) in z.iter_mut().zip(skip) {
                    *a += b;
                }
            } else {
                // 1x1 projection with nearest-neighbour downsampling.
                project(l, p, skip, &mut z);
            }
            (z.iter().map(|&v| act.f(v)).collect(), vec![z, skip.to_vec()])
        }
        Kind::Recurrent { cell, hidden, sequences } => recurrent_forward(l, p, x, cell, hidden, sequences),
        Kind::Embedding { vocab, dim } => {
            let w = &p["w"].v;
            let mut y = Vec::with_capacity(x.len() * dim);
            for &id in x {
                let id = (id as usize).min(vocab - 1);
                y.extend_from_slice(&w[id * dim..(id + 1) * dim]);
            }
            (y, vec![])
        }
        Kind::Positional => {
            let pe = positional(l.input[0], l.input[1]);
            (x.iter().zip(&pe).map(|(a, b)| a + b).collect(), vec![])
        }
        Kind::Transformer { heads, ff, causal } => transformer_forward(l, p, x, heads, ff, causal),
        Kind::RmsNorm => {
            let d = *l.input.last().unwrap_or(&1);
            let (y, c) = rms_norm_fwd(x, d, &p["gamma"].v);
            (y, vec![c])
        }
        Kind::Llm { heads, kv_heads, ff, rope_base } => llm_forward(l, p, x, heads, kv_heads, ff, rope_base),
        Kind::Dropout { .. } | Kind::BatchNorm => unreachable!("batch-level layers"),
    }
}

/// (skip spatial index) for each output spatial position of a projection.
fn proj_map(l: &Layer) -> (usize, usize, Vec<usize>) {
    if l.input.len() == 1 {
        return (1, 1, vec![0]);
    }
    let (h, w, h2, w2) = (l.skip[1], l.skip[2], l.input[1], l.input[2]);
    let mut m = Vec::with_capacity(h2 * w2);
    for y in 0..h2 {
        for x in 0..w2 {
            m.push((y * h / h2) * w + x * w / w2);
        }
    }
    (h * w, h2 * w2, m)
}

fn project(l: &Layer, p: &Params, skip: &[f64], z: &mut [f64]) {
    let (in_area, out_area, map) = proj_map(l);
    let (a, b) = (l.skip[0], l.input[0]);
    let (w, bias) = (&p["w"].v, &p["b"].v);
    for f in 0..b {
        for (o, &i) in map.iter().enumerate() {
            let mut v = bias[f];
            for c in 0..a {
                v += w[f * a + c] * skip[c * in_area + i];
            }
            z[f * out_area + o] += v;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn backward_one(l: &Layer, p: &Params, x: &[f64], cache: &Cache, dy: &[f64], g: &mut Grads, skip_grad: &mut Option<Vec<f64>>) -> Vec<f64> {
    match l.kind {
        Kind::Dense { units, act } => {
            let dz: Vec<f64> = dy.iter().zip(&cache[0]).map(|(d, &z)| d * act.df(z)).collect();
            let mut dx = vec![0.0; x.len()];
            for (a, b) in g.get_mut("b").unwrap().iter_mut().zip(&dz) {
                *a += b;
            }
            mm_back(x, &p["w"].v, &dz, 1, x.len(), units, g.get_mut("w").unwrap(), &mut dx);
            dx
        }
        Kind::StepDense { units, act } => {
            let (t, f) = (l.input[0], l.input[1]);
            let dz: Vec<f64> = dy.iter().zip(&cache[0]).map(|(d, &z)| d * act.df(z)).collect();
            for (i, d) in dz.iter().enumerate() {
                g.get_mut("b").unwrap()[i % units] += d;
            }
            let mut dx = vec![0.0; x.len()];
            mm_back(x, &p["w"].v, &dz, t, f, units, g.get_mut("w").unwrap(), &mut dx);
            dx
        }
        Kind::Conv { filters, k, stride, pad, act } => {
            let gm = ConvGeom::new(l, k, stride, pad);
            let area = gm.h2 * gm.w2;
            let dz: Vec<f64> = dy.iter().zip(&cache[0]).map(|(d, &z)| d * act.df(z)).collect();
            for (i, d) in dz.iter().enumerate() {
                g.get_mut("b").unwrap()[i / area] += d;
            }
            let w = &p["w"].v;
            let depth = gm.c * k * k;
            let dw = g.get_mut("w").unwrap();
            let mut dx = vec![0.0; x.len()];
            COLUMNS.with_borrow_mut(|(cols, dcols)| {
                gm.columns(x, cols);
                gemm(filters, area, depth, (&dz, area, 1), (cols, 1, area), dw);
                dcols.clear();
                dcols.resize(cols.len(), 0.0);
                gemm(depth, filters, area, (w, 1, depth), (&dz, area, 1), dcols);
                gm.uncolumns(dcols, &mut dx);
            });
            dx
        }
        Kind::SepConv { filters, k, stride, pad, act } => {
            let gm = ConvGeom::new(l, k, stride, pad);
            let area = gm.h2 * gm.w2;
            let (z, mid) = (&cache[0], &cache[1]);
            let dz: Vec<f64> = dy.iter().zip(z).map(|(d, &z)| d * act.df(z)).collect();
            for (i, d) in dz.iter().enumerate() {
                g.get_mut("pb").unwrap()[i / area] += d;
            }
            let pw = &p["pw"].v;
            let mut dmid = vec![0.0; mid.len()];
            gemm(filters, area, gm.c, (&dz, area, 1), (mid, 1, area), g.get_mut("pw").unwrap());
            gemm(gm.c, filters, area, (pw, 1, gm.c), (&dz, area, 1), &mut dmid);
            let w = &p["w"].v;
            let dw = g.get_mut("w").unwrap();
            let mut dx = vec![0.0; x.len()];
            for c in 0..gm.c {
                let off = c * k * k;
                let base = c * gm.h * gm.w;
                gm.correlate_back(
                    &w[off..off + k * k],
                    &x[base..base + gm.h * gm.w],
                    &dmid[c * area..(c + 1) * area],
                    &mut dw[off..off + k * k],
                    &mut dx[base..base + gm.h * gm.w],
                );
            }
            dx
        }
        Kind::Pool { k, stride, max } => {
            let gm = ConvGeom::new(l, k, stride, 0);
            let area = gm.h2 * gm.w2;
            let mut dx = vec![0.0; x.len()];
            if max {
                for (d, &i) in dy.iter().zip(&cache[0]) {
                    dx[i as usize] += d;
                }
            } else {
                for c in 0..gm.c {
                    let base = c * gm.h * gm.w;
                    gm.taps(|o, i| dx[base + i] += dy[c * area + o] / (k * k) as f64);
                }
            }
            dx
        }
        Kind::GlobalAvgPool => {
            if l.input.len() == 3 {
                let area = l.input[1] * l.input[2];
                (0..x.len()).map(|i| dy[i / area] / area as f64).collect()
            } else {
                let (t, f) = (l.input[0], l.input[1]);
                (0..x.len()).map(|i| dy[i % f] / t as f64).collect()
            }
        }
        Kind::LayerNorm => {
            let d = *l.input.last().unwrap_or(&1);
            let mut dg = std::mem::take(g.get_mut("gamma").unwrap());
            let dx = layer_norm_back(&cache[0], dy, d, &p["gamma"].v, &mut dg, g.get_mut("beta").unwrap());
            *g.get_mut("gamma").unwrap() = dg;
            dx
        }
        Kind::ResBegin => {
            let mut dx = dy.to_vec();
            if let Some(s) = skip_grad.take() {
                for (a, b) in dx.iter_mut().zip(s) {
                    *a += b;
                }
            }
            dx
        }
        Kind::ResEnd { act } => {
            let (z, skip) = (&cache[0], &cache[1]);
            let dz: Vec<f64> = dy.iter().zip(z).map(|(d, &z)| d * act.df(z)).collect();
            if l.skip == l.input {
                *skip_grad = Some(dz.clone());
            } else {
                let (in_area, out_area, map) = proj_map(l);
                let (a, b) = (l.skip[0], l.input[0]);
                let w = &p["w"].v;
                let mut ds = vec![0.0; skip.len()];
                for f in 0..b {
                    for (o, &i) in map.iter().enumerate() {
                        let d = dz[f * out_area + o];
                        g.get_mut("b").unwrap()[f] += d;
                        for c in 0..a {
                            g.get_mut("w").unwrap()[f * a + c] += d * skip[c * in_area + i];
                            ds[c * in_area + i] += d * w[f * a + c];
                        }
                    }
                }
                *skip_grad = Some(ds);
            }
            dz
        }
        Kind::Recurrent { cell, hidden, sequences } => recurrent_backward(l, p, x, cache, dy, g, cell, hidden, sequences),
        Kind::Embedding { vocab, dim } => {
            let dw = g.get_mut("w").unwrap();
            for (t, &id) in x.iter().enumerate() {
                let id = (id as usize).min(vocab - 1);
                for j in 0..dim {
                    dw[id * dim + j] += dy[t * dim + j];
                }
            }
            vec![0.0; x.len()]
        }
        Kind::Positional => dy.to_vec(),
        Kind::Transformer { heads, ff, causal } => transformer_backward(l, p, x, cache, dy, g, heads, ff, causal),
        Kind::RmsNorm => {
            let d = *l.input.last().unwrap_or(&1);
            let mut dg = std::mem::take(g.get_mut("gamma").unwrap());
            let dx = rms_norm_back(&cache[0], dy, d, &p["gamma"].v, &mut dg);
            *g.get_mut("gamma").unwrap() = dg;
            dx
        }
        Kind::Llm { heads, kv_heads, ff, rope_base } => llm_backward(l, p, cache, dy, g, heads, kv_heads, ff, rope_base),
        Kind::Dropout { .. } | Kind::BatchNorm => unreachable!("batch-level layers"),
    }
}

// ------------------------------------------------------------- recurrent
//
// RNN : h' = tanh(a)
// GRU : gates z, r = sigmoid; candidate c = tanh(Wx x + Wh (r*h) + b);
//       h' = (1-z)*h + z*c
// LSTM: gates i, f, o = sigmoid and candidate g = tanh (order i, f, g, o);
//       c' = f*c + i*g;  h' = o*tanh(c')
// where a = Wx x + Wh h + b, one block of `hidden` rows per gate.

fn affine(p: &Params, gate: usize, hidden: usize, x: &[f64], h: &[f64]) -> Vec<f64> {
    let f = x.len();
    let (wx, wh, b) = (&p["wx"].v, &p["wh"].v, &p["b"].v);
    (0..hidden)
        .map(|j| {
            let r = gate * hidden + j;
            let mut v = b[r];
            for (a, c) in wx[r * f..(r + 1) * f].iter().zip(x) {
                v += a * c;
            }
            for (a, c) in wh[r * hidden..(r + 1) * hidden].iter().zip(h) {
                v += a * c;
            }
            v
        })
        .collect()
}

/// Backward of [`affine`]: accumulate weight grads and add to `dx`, `dh`.
#[allow(clippy::too_many_arguments)]
fn affine_back(p: &Params, g: &mut Grads, gate: usize, hidden: usize, x: &[f64], h: &[f64], da: &[f64], dx: &mut [f64], dh: &mut [f64]) {
    let f = x.len();
    for j in 0..hidden {
        let r = gate * hidden + j;
        let d = da[j];
        g.get_mut("b").unwrap()[r] += d;
        let dwx = &mut g.get_mut("wx").unwrap()[r * f..(r + 1) * f];
        for i in 0..f {
            dwx[i] += d * x[i];
            dx[i] += d * p["wx"].v[r * f + i];
        }
        let dwh = &mut g.get_mut("wh").unwrap()[r * hidden..(r + 1) * hidden];
        for i in 0..hidden {
            dwh[i] += d * h[i];
            dh[i] += d * p["wh"].v[r * hidden + i];
        }
    }
}

/// Cache per step: `[h_prev, c_prev, gate values..., (GRU) r*h_prev, c_new]`.
fn recurrent_forward(l: &Layer, p: &Params, x: &[f64], cell: Cell, hidden: usize, sequences: bool) -> (Vec<f64>, Cache) {
    let (t, f) = (l.input[0], l.input[1]);
    let mut h = vec![0.0; hidden];
    let mut c = vec![0.0; hidden];
    let mut cache: Cache = Vec::with_capacity(t);
    let mut all = Vec::with_capacity(t * hidden);
    for s in 0..t {
        let xt = &x[s * f..(s + 1) * f];
        let mut step = Vec::with_capacity(8 * hidden);
        step.extend_from_slice(&h);
        step.extend_from_slice(&c);
        match cell {
            Cell::Rnn => {
                h = affine(p, 0, hidden, xt, &h).iter().map(|v| v.tanh()).collect();
                step.extend_from_slice(&h);
            }
            Cell::Gru => {
                let z: Vec<f64> = affine(p, 0, hidden, xt, &h).iter().map(|&v| sigmoid(v)).collect();
                let r: Vec<f64> = affine(p, 1, hidden, xt, &h).iter().map(|&v| sigmoid(v)).collect();
                let rh: Vec<f64> = r.iter().zip(&h).map(|(a, b)| a * b).collect();
                let cand: Vec<f64> = affine(p, 2, hidden, xt, &rh).iter().map(|v| v.tanh()).collect();
                h = (0..hidden).map(|j| (1.0 - z[j]) * h[j] + z[j] * cand[j]).collect();
                step.extend(z);
                step.extend(r);
                step.extend(cand);
                step.extend(rh);
            }
            Cell::Lstm => {
                let i: Vec<f64> = affine(p, 0, hidden, xt, &h).iter().map(|&v| sigmoid(v)).collect();
                let fg: Vec<f64> = affine(p, 1, hidden, xt, &h).iter().map(|&v| sigmoid(v)).collect();
                let gg: Vec<f64> = affine(p, 2, hidden, xt, &h).iter().map(|v| v.tanh()).collect();
                let o: Vec<f64> = affine(p, 3, hidden, xt, &h).iter().map(|&v| sigmoid(v)).collect();
                c = (0..hidden).map(|j| fg[j] * c[j] + i[j] * gg[j]).collect();
                h = (0..hidden).map(|j| o[j] * c[j].tanh()).collect();
                step.extend(i);
                step.extend(fg);
                step.extend(gg);
                step.extend(o);
                step.extend_from_slice(&c);
            }
        }
        all.extend_from_slice(&h);
        cache.push(step);
    }
    (if sequences { all } else { h }, cache)
}

#[allow(clippy::too_many_arguments)]
fn recurrent_backward(l: &Layer, p: &Params, x: &[f64], cache: &Cache, dy: &[f64], g: &mut Grads, cell: Cell, hidden: usize, sequences: bool) -> Vec<f64> {
    let (t, f) = (l.input[0], l.input[1]);
    let mut dx = vec![0.0; x.len()];
    let mut dh = vec![0.0; hidden];
    let mut dc = vec![0.0; hidden];
    for s in (0..t).rev() {
        if sequences {
            for j in 0..hidden {
                dh[j] += dy[s * hidden + j];
            }
        } else if s == t - 1 {
            dh.copy_from_slice(dy);
        }
        let xt = &x[s * f..(s + 1) * f];
        let step = &cache[s];
        let part = |k: usize| &step[k * hidden..(k + 1) * hidden];
        let (h_prev, c_prev) = (part(0), part(1));
        let mut dh_prev = vec![0.0; hidden];
        let mut dxt = vec![0.0; f];
        match cell {
            Cell::Rnn => {
                let h = part(2);
                let da: Vec<f64> = (0..hidden).map(|j| dh[j] * (1.0 - h[j] * h[j])).collect();
                affine_back(p, g, 0, hidden, xt, h_prev, &da, &mut dxt, &mut dh_prev);
            }
            Cell::Gru => {
                let (z, r, cand, rh) = (part(2), part(3), part(4), part(5));
                let da_c: Vec<f64> = (0..hidden).map(|j| dh[j] * z[j] * (1.0 - cand[j] * cand[j])).collect();
                let mut drh = vec![0.0; hidden];
                affine_back(p, g, 2, hidden, xt, rh, &da_c, &mut dxt, &mut drh);
                let da_z: Vec<f64> = (0..hidden).map(|j| dh[j] * (cand[j] - h_prev[j]) * z[j] * (1.0 - z[j])).collect();
                let da_r: Vec<f64> = (0..hidden).map(|j| drh[j] * h_prev[j] * r[j] * (1.0 - r[j])).collect();
                for j in 0..hidden {
                    dh_prev[j] += dh[j] * (1.0 - z[j]) + drh[j] * r[j];
                }
                affine_back(p, g, 0, hidden, xt, h_prev, &da_z, &mut dxt, &mut dh_prev);
                affine_back(p, g, 1, hidden, xt, h_prev, &da_r, &mut dxt, &mut dh_prev);
            }
            Cell::Lstm => {
                let (i, fg, gg, o, c) = (part(2), part(3), part(4), part(5), part(6));
                let mut dc_prev = vec![0.0; hidden];
                let mut das = vec![vec![0.0; hidden]; 4];
                for j in 0..hidden {
                    let th = c[j].tanh();
                    let dct = dc[j] + dh[j] * o[j] * (1.0 - th * th);
                    das[3][j] = dh[j] * th * o[j] * (1.0 - o[j]);
                    das[0][j] = dct * gg[j] * i[j] * (1.0 - i[j]);
                    das[1][j] = dct * c_prev[j] * fg[j] * (1.0 - fg[j]);
                    das[2][j] = dct * i[j] * (1.0 - gg[j] * gg[j]);
                    dc_prev[j] = dct * fg[j];
                }
                for (gate, da) in das.iter().enumerate() {
                    affine_back(p, g, gate, hidden, xt, h_prev, da, &mut dxt, &mut dh_prev);
                }
                dc = dc_prev;
            }
        }
        dx[s * f..(s + 1) * f].copy_from_slice(&dxt);
        dh = dh_prev;
    }
    dx
}

// ----------------------------------------------------------- transformer
//
// Pre-norm block:  y = x + MHA(LN1(x));  out = y + FF(LN2(y))
// FF(v) = gelu(v W1 + b1) W2 + b2

#[allow(clippy::too_many_arguments)]
fn transformer_forward(l: &Layer, p: &Params, x: &[f64], heads: usize, ff: usize, causal: bool) -> (Vec<f64>, Cache) {
    let (t, d) = (l.input[0], l.input[1]);
    let dk = d / heads;
    let (n1, c1) = layer_norm_fwd(x, d, &p["g1"].v, &p["e1"].v);
    let proj = |w: &str, v: &[f64]| {
        let mut out = vec![0.0; t * d];
        mm(v, &p[w].v, t, d, d, &mut out);
        out
    };
    let (q, k, v) = (proj("wq", &n1), proj("wk", &n1), proj("wv", &n1));
    let mut attn = vec![0.0; heads * t * t];
    let mut o = vec![0.0; t * d];
    let scale = 1.0 / (dk as f64).sqrt();
    for h in 0..heads {
        for i in 0..t {
            let last = if causal { i + 1 } else { t };
            let mut s: Vec<f64> = (0..last)
                .map(|j| (0..dk).map(|c| q[i * d + h * dk + c] * k[j * d + h * dk + c]).sum::<f64>() * scale)
                .collect();
            let m = s.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            s.iter_mut().for_each(|v| *v = (*v - m).exp());
            let z: f64 = s.iter().sum();
            for (j, a) in s.iter().enumerate() {
                let a = a / z;
                attn[h * t * t + i * t + j] = a;
                for c in 0..dk {
                    o[i * d + h * dk + c] += a * v[j * d + h * dk + c];
                }
            }
        }
    }
    let mha = proj("wo", &o);
    let y: Vec<f64> = x.iter().zip(&mha).map(|(a, b)| a + b).collect();
    let (n2, c2) = layer_norm_fwd(&y, d, &p["g2"].v, &p["e2"].v);
    let mut hidden: Vec<f64> = (0..t).flat_map(|_| p["b1"].v.iter().cloned()).collect();
    mm(&n2, &p["w1"].v, t, d, ff, &mut hidden);
    let act: Vec<f64> = hidden.iter().map(|&v| Act::Gelu.f(v)).collect();
    let mut f_out: Vec<f64> = (0..t).flat_map(|_| p["b2"].v.iter().cloned()).collect();
    mm(&act, &p["w2"].v, t, ff, d, &mut f_out);
    let out = y.iter().zip(&f_out).map(|(a, b)| a + b).collect();
    (out, vec![n1, c1, q, k, v, attn, o, n2, c2, hidden, act])
}

#[allow(clippy::too_many_arguments)]
fn transformer_backward(l: &Layer, p: &Params, x: &[f64], cache: &Cache, dy: &[f64], g: &mut Grads, heads: usize, ff: usize, causal: bool) -> Vec<f64> {
    let (t, d) = (l.input[0], l.input[1]);
    let dk = d / heads;
    let [n1, c1, q, k, v, attn, o, n2, c2, hidden, act] = <&[Vec<f64>; 11]>::try_from(cache.as_slice()).expect("transformer cache");
    // feed-forward branch
    let mut dact = vec![0.0; t * ff];
    for r in 0..t {
        for j in 0..d {
            g.get_mut("b2").unwrap()[j] += dy[r * d + j];
        }
    }
    mm_back(act, &p["w2"].v, dy, t, ff, d, g.get_mut("w2").unwrap(), &mut dact);
    let dhid: Vec<f64> = dact.iter().zip(hidden).map(|(a, &h)| a * Act::Gelu.df(h)).collect();
    for r in 0..t {
        for j in 0..ff {
            g.get_mut("b1").unwrap()[j] += dhid[r * ff + j];
        }
    }
    let mut dn2 = vec![0.0; t * d];
    mm_back(n2, &p["w1"].v, &dhid, t, d, ff, g.get_mut("w1").unwrap(), &mut dn2);
    let mut dg2 = std::mem::take(g.get_mut("g2").unwrap());
    let dy_ln = layer_norm_back(c2, &dn2, d, &p["g2"].v, &mut dg2, g.get_mut("e2").unwrap());
    *g.get_mut("g2").unwrap() = dg2;
    let dyy: Vec<f64> = dy.iter().zip(&dy_ln).map(|(a, b)| a + b).collect();
    // attention branch
    let mut do_ = vec![0.0; t * d];
    mm_back(o, &p["wo"].v, &dyy, t, d, d, g.get_mut("wo").unwrap(), &mut do_);
    let (mut dq, mut dkm, mut dv) = (vec![0.0; t * d], vec![0.0; t * d], vec![0.0; t * d]);
    let scale = 1.0 / (dk as f64).sqrt();
    for h in 0..heads {
        for i in 0..t {
            let last = if causal { i + 1 } else { t };
            let a = &attn[h * t * t + i * t..][..last];
            // d out / d a_j
            let da: Vec<f64> = (0..last)
                .map(|j| (0..dk).map(|c| do_[i * d + h * dk + c] * v[j * d + h * dk + c]).sum())
                .collect();
            let mean: f64 = a.iter().zip(&da).map(|(a, b)| a * b).sum();
            for j in 0..last {
                let ds = a[j] * (da[j] - mean) * scale;
                for c in 0..dk {
                    dv[j * d + h * dk + c] += a[j] * do_[i * d + h * dk + c];
                    dq[i * d + h * dk + c] += ds * k[j * d + h * dk + c];
                    dkm[j * d + h * dk + c] += ds * q[i * d + h * dk + c];
                }
            }
        }
    }
    let mut dn1 = vec![0.0; t * d];
    for (name, dm) in [("wq", &dq), ("wk", &dkm), ("wv", &dv)] {
        mm_back(n1, &p[name].v, dm, t, d, d, g.get_mut(name).unwrap(), &mut dn1);
    }
    let mut dg1 = std::mem::take(g.get_mut("g1").unwrap());
    let dx_ln = layer_norm_back(c1, &dn1, d, &p["g1"].v, &mut dg1, g.get_mut("e1").unwrap());
    *g.get_mut("g1").unwrap() = dg1;
    let _ = x;
    dyy.iter().zip(&dx_ln).map(|(a, b)| a + b).collect()
}

// ------------------------------------------------------------------ qwen
//
// Decoder block in the style of Llama and Qwen:
//   y   = x + Wo . GQA(RoPE(RMSNorm1(x) Wq + bq), RoPE(RMSNorm1(x) Wk + bk), RMSNorm1(x) Wv + bv)
//   out = y + Wd . (silu(RMSNorm2(y) Wg) * (RMSNorm2(y) Wu))
// Attention is causal. Query heads share key/value heads in groups
// (`kv_heads` divides `heads`); `kv_heads = heads` is ordinary multi-head
// attention and `kv_heads = 1` is multi-query attention.

const RMS_EPS: f64 = 1e-6;

fn rms_norm_fwd(x: &[f64], d: usize, g: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let mut y = vec![0.0; x.len()];
    let mut cache = Vec::with_capacity(x.len() + x.len() / d); // xhat..., then 1/rms per row
    let mut inv = Vec::with_capacity(x.len() / d);
    for (r, row) in x.chunks(d).enumerate() {
        let ms = row.iter().map(|v| v * v).sum::<f64>() / d as f64;
        let is = 1.0 / (ms + RMS_EPS).sqrt();
        inv.push(is);
        for j in 0..d {
            let h = row[j] * is;
            cache.push(h);
            y[r * d + j] = g[j] * h;
        }
    }
    cache.extend(inv);
    (y, cache)
}

fn rms_norm_back(cache: &[f64], dy: &[f64], d: usize, g: &[f64], dg: &mut [f64]) -> Vec<f64> {
    let rows = dy.len() / d;
    let mut dx = vec![0.0; dy.len()];
    for r in 0..rows {
        let h = &cache[r * d..(r + 1) * d];
        let is = cache[rows * d + r];
        let dh: Vec<f64> = (0..d).map(|j| dy[r * d + j] * g[j]).collect();
        let mean_hdh = dh.iter().zip(h).map(|(a, b)| a * b).sum::<f64>() / d as f64;
        for j in 0..d {
            dg[j] += dy[r * d + j] * h[j];
            dx[r * d + j] = is * (dh[j] - h[j] * mean_hdh);
        }
    }
    dx
}

/// Rotary position embedding, in place, on `[t, heads * dk]`. Dimension `p`
/// of a head is paired with `p + dk/2` and rotated by `pos * base^(-2p/dk)`
/// (the "rotate half" layout of Llama and Qwen). `inverse` rotates back,
/// which is also the transpose, so it is the backward pass.
fn rope(x: &mut [f64], t: usize, heads: usize, dk: usize, base: f64, inverse: bool) {
    let half = dk / 2;
    let width = heads * dk;
    for pos in 0..t {
        for p in 0..half {
            let theta = pos as f64 * base.powf(-2.0 * p as f64 / dk as f64);
            let (s, c) = theta.sin_cos();
            let s = if inverse { -s } else { s };
            for h in 0..heads {
                let i = pos * width + h * dk + p;
                let (a, b) = (x[i], x[i + half]);
                x[i] = a * c - b * s;
                x[i + half] = a * s + b * c;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn llm_forward(l: &Layer, p: &Params, x: &[f64], heads: usize, kv_heads: usize, ff: usize, base: f64) -> (Vec<f64>, Cache) {
    let (t, d) = (l.input[0], l.input[1]);
    let dk = d / heads;
    let kvd = kv_heads * dk;
    let group = heads / kv_heads;
    let (n1, c1) = rms_norm_fwd(x, d, &p["r1"].v);
    let proj = |w: &str, b: &str, cols: usize| {
        let mut out: Vec<f64> = (0..t).flat_map(|_| p[b].v.iter().cloned()).collect();
        mm(&n1, &p[w].v, t, d, cols, &mut out);
        out
    };
    let mut q = proj("wq", "bq", d);
    let mut k = proj("wk", "bk", kvd);
    let v = proj("wv", "bv", kvd);
    rope(&mut q, t, heads, dk, base, false);
    rope(&mut k, t, kv_heads, dk, base, false);
    let mut attn = vec![0.0; heads * t * t];
    let mut o = vec![0.0; t * d];
    let scale = 1.0 / (dk as f64).sqrt();
    for h in 0..heads {
        let g = h / group;
        for i in 0..t {
            let mut s: Vec<f64> = (0..=i)
                .map(|j| (0..dk).map(|c| q[i * d + h * dk + c] * k[j * kvd + g * dk + c]).sum::<f64>() * scale)
                .collect();
            let m = s.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            s.iter_mut().for_each(|v| *v = (*v - m).exp());
            let z: f64 = s.iter().sum();
            for (j, a) in s.iter().enumerate() {
                let a = a / z;
                attn[h * t * t + i * t + j] = a;
                for c in 0..dk {
                    o[i * d + h * dk + c] += a * v[j * kvd + g * dk + c];
                }
            }
        }
    }
    let mut mha = vec![0.0; t * d];
    mm(&o, &p["wo"].v, t, d, d, &mut mha);
    let y: Vec<f64> = x.iter().zip(&mha).map(|(a, b)| a + b).collect();
    let (n2, c2) = rms_norm_fwd(&y, d, &p["r2"].v);
    let (mut gate, mut up) = (vec![0.0; t * ff], vec![0.0; t * ff]);
    mm(&n2, &p["wg"].v, t, d, ff, &mut gate);
    mm(&n2, &p["wu"].v, t, d, ff, &mut up);
    let act: Vec<f64> = gate.iter().zip(&up).map(|(&g, &u)| Act::Silu.f(g) * u).collect();
    let mut f_out = vec![0.0; t * d];
    mm(&act, &p["wd"].v, t, ff, d, &mut f_out);
    let out = y.iter().zip(&f_out).map(|(a, b)| a + b).collect();
    (out, vec![n1, c1, q, k, v, attn, o, n2, c2, gate, up, act])
}

#[allow(clippy::too_many_arguments)]
fn llm_backward(l: &Layer, p: &Params, cache: &Cache, dy: &[f64], g: &mut Grads, heads: usize, kv_heads: usize, ff: usize, base: f64) -> Vec<f64> {
    let (t, d) = (l.input[0], l.input[1]);
    let dk = d / heads;
    let kvd = kv_heads * dk;
    let group = heads / kv_heads;
    let [n1, c1, q, k, v, attn, o, n2, c2, gate, up, act] = <&[Vec<f64>; 12]>::try_from(cache.as_slice()).expect("qwen cache");
    // feed-forward branch
    let mut dact = vec![0.0; t * ff];
    mm_back(act, &p["wd"].v, dy, t, ff, d, g.get_mut("wd").unwrap(), &mut dact);
    let dgate: Vec<f64> = (0..t * ff).map(|i| dact[i] * up[i] * Act::Silu.df(gate[i])).collect();
    let dup: Vec<f64> = (0..t * ff).map(|i| dact[i] * Act::Silu.f(gate[i])).collect();
    let mut dn2 = vec![0.0; t * d];
    mm_back(n2, &p["wg"].v, &dgate, t, d, ff, g.get_mut("wg").unwrap(), &mut dn2);
    mm_back(n2, &p["wu"].v, &dup, t, d, ff, g.get_mut("wu").unwrap(), &mut dn2);
    let mut dr2 = std::mem::take(g.get_mut("r2").unwrap());
    let dy_n = rms_norm_back(c2, &dn2, d, &p["r2"].v, &mut dr2);
    *g.get_mut("r2").unwrap() = dr2;
    let dyy: Vec<f64> = dy.iter().zip(&dy_n).map(|(a, b)| a + b).collect();
    // attention branch
    let mut do_ = vec![0.0; t * d];
    mm_back(o, &p["wo"].v, &dyy, t, d, d, g.get_mut("wo").unwrap(), &mut do_);
    let (mut dq, mut dkm, mut dv) = (vec![0.0; t * d], vec![0.0; t * kvd], vec![0.0; t * kvd]);
    let scale = 1.0 / (dk as f64).sqrt();
    for h in 0..heads {
        let gi = h / group;
        for i in 0..t {
            let a = &attn[h * t * t + i * t..][..=i];
            let da: Vec<f64> = (0..=i)
                .map(|j| (0..dk).map(|c| do_[i * d + h * dk + c] * v[j * kvd + gi * dk + c]).sum())
                .collect();
            let mean: f64 = a.iter().zip(&da).map(|(a, b)| a * b).sum();
            for j in 0..=i {
                let ds = a[j] * (da[j] - mean) * scale;
                for c in 0..dk {
                    dv[j * kvd + gi * dk + c] += a[j] * do_[i * d + h * dk + c];
                    dq[i * d + h * dk + c] += ds * k[j * kvd + gi * dk + c];
                    dkm[j * kvd + gi * dk + c] += ds * q[i * d + h * dk + c];
                }
            }
        }
    }
    rope(&mut dq, t, heads, dk, base, true);
    rope(&mut dkm, t, kv_heads, dk, base, true);
    let mut dn1 = vec![0.0; t * d];
    for (w, b, dm, cols) in [("wq", "bq", &dq, d), ("wk", "bk", &dkm, kvd), ("wv", "bv", &dv, kvd)] {
        for r in 0..t {
            for j in 0..cols {
                g.get_mut(b).unwrap()[j] += dm[r * cols + j];
            }
        }
        mm_back(n1, &p[w].v, dm, t, d, cols, g.get_mut(w).unwrap(), &mut dn1);
    }
    let mut dr1 = std::mem::take(g.get_mut("r1").unwrap());
    let dx_n = rms_norm_back(c1, &dn1, d, &p["r1"].v, &mut dr1);
    *g.get_mut("r1").unwrap() = dr1;
    dyy.iter().zip(&dx_n).map(|(a, b)| a + b).collect()
}

// ----------------------------------------------------------------- batch

/// Roughly the multiply-adds worth handing to another thread. Smaller tasks
/// cost more to schedule than to run (16 threads were slower than 1).
const GRAIN: usize = 200_000;

/// Samples per parallel task for a layer. Depends only on the layer, never on
/// the thread count, so gradient sums are reproducible on any machine.
fn chunk_len(l: &Layer) -> usize {
    let (ni, no) = (size(&l.input), size(&l.output));
    let work = match l.kind {
        Kind::Dense { units, .. } => ni * units,
        Kind::StepDense { units, .. } => ni * units,
        Kind::Conv { k, .. } => no * k * k * l.input[0],
        Kind::SepConv { k, .. } => size(&l.input) * k * k + no * l.input[0],
        Kind::Recurrent { cell, hidden, .. } => l.input[0] * cell.gates() * hidden * (hidden + l.input[1]),
        Kind::Transformer { ff, .. } => l.input[0] * l.input[1] * (4 * l.input[1] + 2 * ff + 2 * l.input[0]),
        Kind::Llm { ff, .. } => l.input[0] * l.input[1] * (4 * l.input[1] + 3 * ff + 2 * l.input[0]),
        _ => ni + no,
    };
    (GRAIN / work.max(1)).max(1)
}

pub(crate) fn zero_grads(p: &Params) -> Grads {
    p.iter().filter(|(k, _)| TRAINABLE.contains(*k)).map(|(k, v)| (*k, vec![0.0; v.v.len()])).collect()
}

enum BatchCache {
    PerSample { x: Vec<f64>, caches: Vec<Cache> },
    Mask(Vec<f64>),
    Norm { xhat: Vec<f64>, inv_std: Vec<f64>, train: bool },
}

/// Result of a forward pass over `n` samples.
pub(crate) struct Pass {
    pub out: Vec<f64>,
    caches: Vec<BatchCache>,
    /// `(layer, running_mean, running_var)` for batch-norm layers (training).
    pub stats: Vec<(usize, Vec<f64>, Vec<f64>)>,
}

/// `x` holds `n` samples back to back. `uniform()` drives dropout.
pub(crate) fn forward(layers: &[Layer], params: &[Params], x: &[f64], n: usize, training: bool, uniform: &mut dyn FnMut() -> f64) -> Pass {
    let mut h = x.to_vec();
    let mut caches = Vec::with_capacity(layers.len());
    let mut stats = Vec::new();
    // Inputs saved at each open residual block.
    let mut saved: Vec<Vec<f64>> = Vec::new();
    for (idx, (l, p)) in layers.iter().zip(params).enumerate() {
        let (ni, no) = (size(&l.input), size(&l.output));
        match l.kind {
            Kind::Dropout { rate } => {
                let mask: Vec<f64> = if training {
                    (0..h.len()).map(|_| if uniform() < rate { 0.0 } else { 1.0 / (1.0 - rate) }).collect()
                } else {
                    vec![1.0; h.len()]
                };
                h.iter_mut().zip(&mask).for_each(|(a, m)| *a *= m);
                caches.push(BatchCache::Mask(mask));
            }
            Kind::BatchNorm => {
                // Per channel (images) or per feature (everything else).
                let c = l.input[0];
                let block = ni / c;
                let count = (n * block) as f64;
                let (mean, var) = if training {
                    let mean: Vec<f64> = channel_sums(h.len(), ni, block, |_, i| h[i]).iter().map(|v| v / count).collect();
                    let var: Vec<f64> = channel_sums(h.len(), ni, block, |j, i| (h[i] - mean[j]) * (h[i] - mean[j])).iter().map(|v| v / count).collect();
                    let blend = |old: &[f64], new: &[f64]| old.iter().zip(new).map(|(o, n)| 0.9 * o + 0.1 * n).collect::<Vec<_>>();
                    stats.push((idx, blend(&p["running_mean"].v, &mean), blend(&p["running_var"].v, &var)));
                    (mean, var)
                } else {
                    (p["running_mean"].v.clone(), p["running_var"].v.clone())
                };
                let inv: Vec<f64> = var.iter().map(|v| 1.0 / (v + 1e-5).sqrt()).collect();
                let xhat = per_channel(h.len(), ni, block, |j, i| (h[i] - mean[j]) * inv[j]);
                let (gamma, beta) = (&p["gamma"].v, &p["beta"].v);
                h = per_channel(h.len(), ni, block, |j, i| gamma[j] * xhat[i] + beta[j]);
                caches.push(BatchCache::Norm { xhat, inv_std: inv, train: training });
            }
            _ => {
                if matches!(l.kind, Kind::ResBegin) {
                    saved.push(h.clone());
                }
                let skip = if matches!(l.kind, Kind::ResEnd { .. }) { saved.pop() } else { None };
                let nskip = size(&l.skip);
                let one = |s: usize| forward_one(l, p, &h[s * ni..(s + 1) * ni], skip.as_ref().map(|k| &k[s * nskip..(s + 1) * nskip]));
                let grain = chunk_len(l);
                let results: Vec<(Vec<f64>, Cache)> = if grain >= n {
                    (0..n).map(one).collect()
                } else {
                    (0..n).into_par_iter().with_min_len(grain).map(one).collect()
                };
                let mut out = Vec::with_capacity(n * no);
                let mut cs = Vec::with_capacity(n);
                for (o, c) in results {
                    out.extend(o);
                    cs.push(c);
                }
                caches.push(BatchCache::PerSample { x: std::mem::replace(&mut h, out), caches: cs });
            }
        }
    }
    Pass { out: h, caches, stats }
}

/// Gradients of every trainable parameter given `d loss / d out`; also
/// returns `d loss / d x` (used by the gradient check).
pub(crate) fn backward(layers: &[Layer], params: &[Params], pass: &Pass, dout: &[f64], n: usize) -> (Vec<Grads>, Vec<f64>) {
    let mut d = dout.to_vec();
    let mut grads: Vec<Grads> = params.iter().map(zero_grads).collect();
    // Gradient owed to each open residual block's input.
    let mut owed: Vec<Vec<Option<Vec<f64>>>> = Vec::new();
    for idx in (0..layers.len()).rev() {
        let (l, p) = (&layers[idx], &params[idx]);
        let ni = size(&l.input);
        match &pass.caches[idx] {
            BatchCache::Mask(m) => d.iter_mut().zip(m).for_each(|(a, m)| *a *= m),
            BatchCache::Norm { xhat, inv_std, train } => {
                let c = l.input[0];
                let block = ni / c;
                let count = (n * block) as f64;
                let add = |into: &mut Vec<f64>, v: Vec<f64>| into.iter_mut().zip(v).for_each(|(a, b)| *a += b);
                add(grads[idx].get_mut("gamma").unwrap(), channel_sums(d.len(), ni, block, |_, i| d[i] * xhat[i]));
                add(grads[idx].get_mut("beta").unwrap(), channel_sums(d.len(), ni, block, |_, i| d[i]));
                let gamma = &p["gamma"].v;
                let dh = per_channel(d.len(), ni, block, |j, i| d[i] * gamma[j]);
                let (mut m1, mut m2) = (vec![0.0; c], vec![0.0; c]);
                if *train {
                    m1 = channel_sums(d.len(), ni, block, |_, i| dh[i]).iter().map(|v| v / count).collect();
                    m2 = channel_sums(d.len(), ni, block, |_, i| dh[i] * xhat[i]).iter().map(|v| v / count).collect();
                }
                d = per_channel(d.len(), ni, block, |j, i| inv_std[j] * (dh[i] - m1[j] - xhat[i] * m2[j]));
            }
            BatchCache::PerSample { x, caches } => {
                let no = size(&l.output);
                let mut skips: Vec<Option<Vec<f64>>> =
                    if matches!(l.kind, Kind::ResBegin) { owed.pop().unwrap_or_else(|| vec![None; n]) } else { vec![None; n] };
                // Each task accumulates one gradient over its samples; tasks
                // are then summed in order.
                let grain = chunk_len(l);
                let one = |(c, chunk): (usize, &mut [Option<Vec<f64>>])| {
                    let mut g = zero_grads(p);
                    let mut dx = Vec::with_capacity(chunk.len() * ni);
                    for (k, skip) in chunk.iter_mut().enumerate() {
                        let s = c * grain + k;
                        dx.extend(backward_one(l, p, &x[s * ni..(s + 1) * ni], &caches[s], &d[s * no..(s + 1) * no], &mut g, skip));
                    }
                    (dx, g)
                };
                let results: Vec<(Vec<f64>, Grads)> = if grain >= n {
                    vec![one((0, &mut skips[..]))]
                } else {
                    skips.par_chunks_mut(grain).enumerate().map(one).collect()
                };
                let mut next = Vec::with_capacity(n * ni);
                for (dx, g) in results {
                    next.extend(dx);
                    for (k, v) in g {
                        grads[idx].get_mut(k).unwrap().iter_mut().zip(v).for_each(|(a, b)| *a += b);
                    }
                }
                // `backward_one` leaves in `skips` the gradient each residual
                // end owes to its block's input.
                let out_skips = skips;
                if matches!(l.kind, Kind::ResEnd { .. }) {
                    owed.push(out_skips);
                }
                d = next;
            }
        }
    }
    (grads, d)
}

/// Mean loss over the batch and `d loss / d out`.
/// `classes` is the width of one softmax (the output's last dimension), so a
/// per-step output is averaged over every step of every sample.
pub(crate) fn loss(kind: &str, delta: f64, out: &[f64], y: &[f64], n: usize, classes: usize) -> Result<(f64, Vec<f64>), String> {
    if out.len() != y.len() {
        return Err(format!(
            "Y has {} values per sample but the network outputs {}",
            y.len() / n.max(1),
            out.len() / n.max(1)
        ));
    }
    let total = out.len() as f64;
    let mut value = 0.0;
    let mut d = vec![0.0; out.len()];
    match kind {
        "mse" => {
            for i in 0..out.len() {
                let e = out[i] - y[i];
                value += e * e / total;
                d[i] = 2.0 * e / total;
            }
        }
        "huber" => {
            for i in 0..out.len() {
                let e = out[i] - y[i];
                value += if e.abs() <= delta { 0.5 * e * e } else { delta * (e.abs() - 0.5 * delta) } / total;
                d[i] = e.clamp(-delta, delta) / total;
            }
        }
        "bce" => {
            for i in 0..out.len() {
                let z = out[i];
                value += (z.max(0.0) + (-z.abs()).exp().ln_1p() - z * y[i]) / total;
                d[i] = (sigmoid(z) - y[i]) / total;
            }
        }
        "cross_entropy" => {
            let k = classes.max(1);
            let rows = out.len() / k;
            for s in 0..rows {
                let row = &out[s * k..(s + 1) * k];
                let m = row.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                let z: f64 = row.iter().map(|v| (v - m).exp()).sum();
                for j in 0..k {
                    let logp = row[j] - m - z.ln();
                    value -= y[s * k + j] * logp / rows as f64;
                    d[s * k + j] = (logp.exp() - y[s * k + j]) / rows as f64;
                }
            }
        }
        other => return Err(format!("unknown loss \"{other}\"")),
    }
    Ok((value, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng(seed: u64) -> impl FnMut() -> f64 {
        let mut s = seed;
        move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// Central-difference check of every parameter and input gradient of the
    /// network `kinds`, with `loss = sum(out * r)` for a fixed random `r`.
    fn check(name: &str, kinds: Vec<Kind>, input: &[usize], tokens: bool) {
        let layers = build(&kinds, input).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut u = rng(0x9E3779B97F4A7C15);
        let mut normal = {
            let mut u2 = rng(0x1234567);
            move || (0..12).map(|_| u2()).sum::<f64>() - 6.0
        };
        let mut params: Vec<Params> = layers.iter().map(|l| init(l, &mut normal)).collect();
        let n = 3;
        let mut x: Vec<f64> = (0..n * size(input)).map(|i| if tokens { (i % 5) as f64 } else { 2.0 * u() - 1.0 }).collect();
        let r: Vec<f64> = (0..n * size(&layers.last().unwrap().output)).map(|_| 2.0 * u() - 1.0).collect();
        let eval = |params: &[Params], x: &[f64]| -> f64 {
            let pass = forward(&layers, params, x, n, true, &mut || 0.9);
            pass.out.iter().zip(&r).map(|(a, b)| a * b).sum()
        };
        let pass = forward(&layers, &params, &x, n, true, &mut || 0.9);
        let (grads, dx) = backward(&layers, &params, &pass, &r, n);
        let h = 1e-6;
        let close = |a: f64, b: f64, what: String| {
            assert!((a - b).abs() < 1e-5 * (1.0 + a.abs().max(b.abs())), "{name} {what}: analytic {a} numeric {b}");
        };
        let mut checked = 0;
        let mut largest: f64 = 0.0;
        for li in 0..layers.len() {
            let keys: Vec<&'static str> = grads[li].keys().copied().collect();
            for key in keys {
                let len = params[li][key].v.len();
                for i in (0..len).step_by(1 + len / 17) {
                    let old = params[li][key].v[i];
                    params[li].get_mut(key).unwrap().v[i] = old + h;
                    let up = eval(&params, &x);
                    params[li].get_mut(key).unwrap().v[i] = old - h;
                    let down = eval(&params, &x);
                    params[li].get_mut(key).unwrap().v[i] = old;
                    close(grads[li][key][i], (up - down) / (2.0 * h), format!("layer {li} {key}[{i}]"));
                    largest = largest.max(grads[li][key][i].abs());
                    checked += 1;
                }
            }
        }
        if !tokens {
            for i in (0..x.len()).step_by(1 + x.len() / 23) {
                let old = x[i];
                x[i] = old + h;
                let up = eval(&params, &x);
                x[i] = old - h;
                let down = eval(&params, &x);
                x[i] = old;
                close(dx[i], (up - down) / (2.0 * h), format!("input[{i}]"));
                largest = largest.max(dx[i].abs());
                checked += 1;
            }
        }
        assert!(checked > 0 && largest > 1e-4, "{name}: degenerate check ({checked} values, largest {largest})");
    }

    #[test]
    fn gradients_of_dense_conv_and_pooling_layers() {
        for act in [Act::LeakyRelu(0.1), Act::Gelu, Act::Silu, Act::Tanh, Act::Sigmoid] {
            check("dense", vec![Kind::Dense { units: 4, act }, Kind::Dense { units: 2, act: Act::None }], &[3], false);
        }
        check(
            "cnn",
            vec![
                Kind::Conv { filters: 3, k: 3, stride: 1, pad: 1, act: Act::Tanh },
                Kind::Pool { k: 2, stride: 2, max: true },
                Kind::Conv { filters: 2, k: 3, stride: 2, pad: 1, act: Act::Gelu },
                Kind::Pool { k: 2, stride: 1, max: false },
                Kind::Dense { units: 3, act: Act::None },
            ],
            &[2, 6, 6],
            false,
        );
        check(
            "separable",
            vec![Kind::SepConv { filters: 4, k: 3, stride: 1, pad: 1, act: Act::Tanh }, Kind::GlobalAvgPool],
            &[3, 4, 5],
            false,
        );
    }

    #[test]
    fn gradients_of_normalisation_and_residual_blocks() {
        check("batchnorm image", vec![Kind::Conv { filters: 2, k: 3, stride: 1, pad: 1, act: Act::None }, Kind::BatchNorm, Kind::GlobalAvgPool], &[1, 4, 4], false);
        check("batchnorm vector", vec![Kind::Dense { units: 4, act: Act::None }, Kind::BatchNorm], &[3], false);
        check("layernorm", vec![Kind::LayerNorm, Kind::Dense { units: 3, act: Act::None }], &[3, 4], false);
        check(
            "residual same shape, nested",
            vec![
                Kind::ResBegin,
                Kind::Dense { units: 4, act: Act::Tanh },
                Kind::ResBegin,
                Kind::Dense { units: 4, act: Act::Tanh },
                Kind::ResEnd { act: Act::None },
                Kind::ResEnd { act: Act::Tanh },
            ],
            &[4],
            false,
        );
        check(
            "residual with projection",
            vec![
                Kind::ResBegin,
                Kind::Conv { filters: 4, k: 3, stride: 2, pad: 1, act: Act::Tanh },
                Kind::ResEnd { act: Act::Gelu },
                Kind::GlobalAvgPool,
            ],
            &[2, 4, 4],
            false,
        );
    }

    #[test]
    fn gradients_of_recurrent_layers() {
        for cell in [Cell::Rnn, Cell::Gru, Cell::Lstm] {
            for sequences in [false, true] {
                check(&format!("{cell:?} sequences={sequences}"), vec![Kind::Recurrent { cell, hidden: 3, sequences }], &[4, 2], false);
            }
        }
    }

    #[test]
    fn gradients_of_transformer_and_embedding() {
        for causal in [false, true] {
            check(
                "transformer",
                vec![Kind::Positional, Kind::Transformer { heads: 2, ff: 6, causal }, Kind::GlobalAvgPool],
                &[4, 4],
                false,
            );
        }
        check(
            "embedding",
            vec![Kind::Embedding { vocab: 5, dim: 4 }, Kind::Positional, Kind::Transformer { heads: 2, ff: 5, causal: true }],
            &[6],
            true,
        );
    }

    #[test]
    fn gradients_of_rmsnorm_and_the_qwen_block() {
        check("rmsnorm", vec![Kind::RmsNorm, Kind::Dense { units: 3, act: Act::None }], &[3, 4], false);
        // multi-head, grouped-query and multi-query attention
        for (heads, kv_heads) in [(2, 2), (4, 2), (4, 1)] {
            check(
                "qwen",
                vec![Kind::Llm { heads, kv_heads, ff: 5, rope_base: 10000.0 }, Kind::GlobalAvgPool],
                &[4, 8],
                false,
            );
        }
        check(
            "qwen tokens",
            vec![Kind::Embedding { vocab: 5, dim: 4 }, Kind::Llm { heads: 2, kv_heads: 1, ff: 0, rope_base: 50.0 }, Kind::Llm { heads: 1, kv_heads: 1, ff: 6, rope_base: 10000.0 }],
            &[6],
            true,
        );
    }

    #[test]
    fn rope_rotates_without_changing_length_and_scores_depend_on_the_offset_only() {
        let (t, dk) = (6, 8);
        let mut a: Vec<f64> = (0..t * dk).map(|i| ((i * 7 + 3) % 11) as f64 - 5.0).collect();
        let original = a.clone();
        rope(&mut a, t, 1, dk, 10000.0, false);
        for pos in 0..t {
            let n = |v: &[f64]| v[pos * dk..(pos + 1) * dk].iter().map(|x| x * x).sum::<f64>();
            assert!((n(&a) - n(&original)).abs() < 1e-9, "position {pos}");
        }
        rope(&mut a, t, 1, dk, 10000.0, true);
        assert!(a.iter().zip(&original).all(|(x, y)| (x - y).abs() < 1e-12), "inverse restores the input");
        // the same query and key vectors at every position: q_i . k_j must
        // depend on i - j alone
        let (q0, k0): (Vec<f64>, Vec<f64>) = ((0..dk).map(|c| c as f64 * 0.3 - 1.0).collect(), (0..dk).map(|c| 1.0 - (c as f64 * 0.17)).collect());
        let (mut q, mut k) = (q0.repeat(t), k0.repeat(t));
        rope(&mut q, t, 1, dk, 10000.0, false);
        rope(&mut k, t, 1, dk, 10000.0, false);
        let dot = |i: usize, j: usize| (0..dk).map(|c| q[i * dk + c] * k[j * dk + c]).sum::<f64>();
        for (i, j) in [(1, 0), (2, 1), (5, 4)] {
            assert!((dot(i, j) - dot(1, 0)).abs() < 1e-9, "offset 1 at ({i},{j})");
        }
        assert!((dot(3, 1) - dot(5, 3)).abs() < 1e-9, "offset 2");
        assert!((dot(1, 0) - dot(2, 0)).abs() > 1e-6, "different offsets must differ");
    }

    #[test]
    fn gradients_of_a_per_step_output_layer() {
        check("step dense", vec![Kind::StepDense { units: 3, act: Act::Tanh }, Kind::StepDense { units: 2, act: Act::None }], &[4, 3], false);
    }

    #[test]
    fn convolution_matches_the_textbook_definition() {
        let mut u = rng(5);
        for (k, stride, pad, h, w) in [(1, 1, 0, 3, 4), (3, 1, 1, 5, 7), (3, 2, 1, 6, 5), (5, 1, 2, 4, 3), (2, 3, 0, 8, 9), (3, 1, 3, 2, 2)] {
            let kind = Kind::Conv { filters: 2, k, stride, pad, act: Act::None };
            let layers = build(&[kind], &[2, h, w]).unwrap();
            let params: Vec<Params> = layers.iter().map(|l| init(l, &mut || u() - 0.5)).collect();
            let x: Vec<f64> = (0..2 * h * w).map(|_| u() - 0.5).collect();
            let got = forward(&layers, &params, &x, 1, false, &mut || 0.0).out;
            let (h2, w2) = (layers[0].output[1], layers[0].output[2]);
            for f in 0..2 {
                for oy in 0..h2 {
                    for ox in 0..w2 {
                        let mut want = 0.0;
                        for c in 0..2 {
                            for ky in 0..k {
                                for kx in 0..k {
                                    let iy = (oy * stride + ky) as isize - pad as isize;
                                    let ix = (ox * stride + kx) as isize - pad as isize;
                                    if iy >= 0 && iy < h as isize && ix >= 0 && ix < w as isize {
                                        want += params[0]["w"].v[f * 2 * k * k + c * k * k + ky * k + kx] * x[c * h * w + iy as usize * w + ix as usize];
                                    }
                                }
                            }
                        }
                        let v = got[f * h2 * w2 + oy * w2 + ox];
                        assert!((v - want).abs() < 1e-12, "k={k} stride={stride} pad={pad} {h}x{w} at ({f},{oy},{ox}): {v} vs {want}");
                    }
                }
            }
        }
    }

    #[test]
    fn causal_attention_does_not_see_the_future() {
        let layers = build(&[Kind::Transformer { heads: 2, ff: 4, causal: true }], &[4, 4]).unwrap();
        let mut u = rng(77);
        let params: Vec<Params> = layers.iter().map(|l| init(l, &mut || u() - 0.5)).collect();
        let x: Vec<f64> = (0..16).map(|i| (i as f64).sin()).collect();
        let mut x2 = x.clone();
        x2[12..16].iter_mut().for_each(|v| *v += 3.0); // change the last step only
        let a = forward(&layers, &params, &x, 1, false, &mut || 0.0).out;
        let b = forward(&layers, &params, &x2, 1, false, &mut || 0.0).out;
        assert_eq!(a[..12], b[..12], "earlier steps must not change");
        assert_ne!(a[12..], b[12..]);
    }
}
