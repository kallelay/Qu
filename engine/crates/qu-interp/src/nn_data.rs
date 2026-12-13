//! File-backed datasets for `.fit`: a dataset is a small description (which
//! files, which classes, how to scale), and samples are decoded only when a
//! batch asks for them, so training data does not have to fit in memory as
//! numbers. Uncompressed files are memory-mapped.
//!
//! Sources: IDX files (MNIST), fixed-size binary records (the CIFAR batch
//! files) and folders of images with one sub-folder per class.

use crate::{
    arg_get, e, image, mat_value, nn_bridge, style_entry, style_num, text_arg, EvalError, ModelHandle, Rng, Value, R,
};
use qu_core::matrix::Matrix;
use rayon::prelude::*;
use std::sync::Arc;

pub(crate) const NAMES: &[&str] = &["binary_dataset", "dataset_batch", "idx_dataset", "image_folder_dataset"];

enum Bytes {
    Mapped(memmap2::Mmap),
    Owned(Vec<u8>),
}

impl std::ops::Deref for Bytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Bytes::Mapped(m) => m,
            Bytes::Owned(v) => v,
        }
    }
}

/// Largest size a `.gz` file may unpack to.
const GZIP_CAP: usize = 2 << 30;

fn open_bytes(path: &str) -> R<Bytes> {
    let fail = |err: std::io::Error| EvalError { msg: format!("dataset: could not read `{path}`: {err}") };
    if path.ends_with(".gz") {
        let raw = crate::qfs::read(path).map_err(fail)?;
        return Ok(Bytes::Owned(gunzip(&raw).map_err(|m| EvalError { msg: format!("dataset: `{path}`: {m}") })?));
    }
    let file = std::fs::File::open(crate::qfs::path(path)).map_err(fail)?;
    // SAFETY: read-only mapping of a data file the script named.
    Ok(Bytes::Mapped(unsafe { memmap2::Mmap::map(&file) }.map_err(fail)?))
}

fn gunzip(raw: &[u8]) -> Result<Vec<u8>, String> {
    if raw.len() < 18 || raw[0] != 0x1f || raw[1] != 0x8b || raw[2] != 8 {
        return Err("not a gzip file".into());
    }
    let flags = raw[3];
    let mut at = 10;
    if flags & 4 != 0 {
        at += 2 + u16::from_le_bytes([raw[at], raw[at + 1]]) as usize;
    }
    for bit in [8u8, 16] {
        if flags & bit != 0 {
            while at < raw.len() && raw[at] != 0 {
                at += 1;
            }
            at += 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    if at + 8 > raw.len() {
        return Err("truncated gzip file".into());
    }
    crate::inflate::inflate_capped(&raw[at..raw.len() - 8], GZIP_CAP)
}

enum Sample {
    /// `(file, offset of the first pixel byte)`
    Bytes(usize, usize),
    Image(std::path::PathBuf),
}

/// An opened dataset.
pub(crate) struct Source {
    files: Vec<Bytes>,
    samples: Vec<(Sample, usize)>,
    pub shape: Vec<usize>,
    pub class_names: Vec<String>,
    scale: f64,
    mean: f64,
    flip: bool,
    shift: usize,
}

impl Source {
    pub(crate) fn len(&self) -> usize {
        self.samples.len()
    }

    /// Rows `idx` as an `n x values` matrix plus their class labels.
    /// `augment` (training only) applies the dataset's random flip/shift.
    pub(crate) fn batch(&self, idx: &[usize], augment: Option<&mut Rng>) -> R<(Value, Value)> {
        let d: usize = self.shape.iter().product();
        // Draw the random choices first so decoding can run in parallel.
        let mut moves = vec![(false, 0isize, 0isize); idx.len()];
        if let Some(rng) = augment {
            for m in moves.iter_mut() {
                if self.flip {
                    m.0 = rng.uniform() < 0.5;
                }
                if self.shift > 0 {
                    let span = (2 * self.shift + 1) as f64;
                    m.1 = (rng.uniform() * span) as isize - self.shift as isize;
                    m.2 = (rng.uniform() * span) as isize - self.shift as isize;
                }
            }
        }
        let rows: Vec<Vec<f64>> = idx
            .par_iter()
            .zip(moves.par_iter())
            .map(|(&i, &(flip, dy, dx))| -> R<Vec<f64>> {
                let (sample, _) = &self.samples[i];
                let mut px: Vec<f64> = match sample {
                    Sample::Bytes(f, at) => self.files[*f][*at..*at + d].iter().map(|&b| b as f64 * self.scale - self.mean).collect(),
                    Sample::Image(path) => self.decode(path)?,
                };
                if (flip || dy != 0 || dx != 0) && self.shape.len() == 3 {
                    let (c, h, w) = (self.shape[0], self.shape[1], self.shape[2]);
                    let src = px.clone();
                    for k in 0..c {
                        for y in 0..h {
                            for x in 0..w {
                                let sy = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                                let sx = if flip { w - 1 - x } else { x };
                                let sx = (sx as isize + dx).clamp(0, w as isize - 1) as usize;
                                px[(k * h + y) * w + x] = src[(k * h + sy) * w + sx];
                            }
                        }
                    }
                }
                Ok(px)
            })
            .collect::<R<Vec<_>>>()?;
        let labels: Vec<f64> = idx.iter().map(|&i| self.samples[i].1 as f64).collect();
        let m = Matrix::from_rows(&rows).map_err(|se| EvalError { msg: se.to_string() })?;
        Ok((mat_value(m), Value::Vec(Arc::new(labels))))
    }

    /// Decode, resize (area average) and lay out channel first.
    fn decode(&self, path: &std::path::Path) -> R<Vec<f64>> {
        let shown = path.display();
        let raw = std::fs::read(path).map_err(|err| EvalError { msg: format!("dataset: could not read `{shown}`: {err}") })?;
        let img = image::decode(&raw).map_err(|m| EvalError { msg: format!("dataset: `{shown}`: {m}") })?;
        let (c, h, w) = (self.shape[0], self.shape[1], self.shape[2]);
        let mut out = vec![0.0; c * h * w];
        for y in 0..h {
            let y0 = y * img.height / h;
            let y1 = ((y + 1) * img.height / h).max(y0 + 1).min(img.height);
            for x in 0..w {
                let x0 = x * img.width / w;
                let x1 = ((x + 1) * img.width / w).max(x0 + 1).min(img.width);
                let mut sum = [0.0; 3];
                for iy in y0..y1 {
                    for ix in x0..x1 {
                        let p = &img.pixels[(iy * img.width + ix) * 3..][..3];
                        for k in 0..3 {
                            sum[k] += p[k] as f64;
                        }
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as f64;
                for k in 0..c {
                    out[(k * h + y) * w + x] = sum[k] / n * self.scale - self.mean;
                }
            }
        }
        Ok(out)
    }
}

fn field<'a>(m: &'a ModelHandle, key: &str) -> R<&'a Value> {
    m.field(key).ok_or_else(|| EvalError { msg: format!("dataset: missing `{key}`") })
}

fn strings(v: &Value) -> R<Vec<String>> {
    match v {
        Value::Str(s) => Ok(vec![s.to_string()]),
        Value::List(l) => l
            .iter()
            .map(|x| match x {
                Value::Str(s) => Ok(s.to_string()),
                other => e(format!("dataset: expected a file name, found {}", other.type_name())),
            })
            .collect(),
        other => e(format!("dataset: expected a file name or a list of them, found {}", other.type_name())),
    }
}

fn numbers(v: &Value) -> R<Vec<f64>> {
    match v {
        Value::Num(n) => Ok(vec![*n]),
        Value::Vec(x) => Ok(x.as_ref().clone()),
        Value::List(l) => l.iter().map(|x| x.as_num().map_err(|msg| EvalError { msg })).collect(),
        other => e(format!("dataset: expected numbers, found {}", other.type_name())),
    }
}

/// Keep `limit` samples: each class gets its share, spread evenly through
/// that class's samples. (A plain every-k-th pick keeps only one class when
/// the labels repeat with a period that divides k.)
fn spread(samples: &mut Vec<(Sample, usize)>, limit: usize) {
    let n = samples.len();
    if limit == 0 || limit >= n {
        return;
    }
    let classes = samples.iter().map(|s| s.1).max().map_or(0, |m| m + 1);
    let mut total = vec![0usize; classes];
    for s in samples.iter() {
        total[s.1] += 1;
    }
    // Largest-remainder shares that add up to exactly `limit`.
    let mut quota: Vec<usize> = total.iter().map(|&t| t * limit / n).collect();
    let mut order: Vec<usize> = (0..classes).collect();
    order.sort_by_key(|&c| std::cmp::Reverse(total[c] * limit % n));
    let short = limit - quota.iter().sum::<usize>();
    for &c in order.iter().take(short) {
        quota[c] += 1;
    }
    let mut seen = vec![0usize; classes];
    let mut kept = vec![0usize; classes];
    samples.retain(|s| {
        let c = s.1;
        let take = kept[c] < quota[c] && seen[c] * quota[c] / total[c] >= kept[c];
        if take {
            kept[c] += 1;
        }
        seen[c] += 1;
        take
    });
}

/// Opens the files a dataset describes.
pub(crate) fn open(m: &ModelHandle) -> R<Source> {
    let source = match field(m, "source")? {
        Value::Str(s) => s.to_string(),
        _ => return e("dataset: bad `source`"),
    };
    let num = |key: &str, default: f64| m.field(key).and_then(|v| v.as_num().ok()).unwrap_or(default);
    let wanted = match m.field("classes") {
        Some(v) => Some(v.clone()),
        None => None,
    };
    let mut files = Vec::new();
    let mut samples = Vec::new();
    let mut class_names = Vec::new();
    let shape: Vec<usize>;
    // Byte sources: raw label -> class index (None: dropped).
    let keep: Option<Vec<usize>> = match (&wanted, source.as_str()) {
        (Some(v), "idx" | "records") => Some(numbers(v)?.into_iter().map(|x| x as usize).collect()),
        _ => None,
    };
    let class_of = |raw: usize| match &keep {
        Some(k) => k.iter().position(|&x| x == raw),
        None => Some(raw),
    };
    let mut top = 0;
    match source.as_str() {
        "idx" => {
            let names = strings(field(m, "files")?)?;
            let images = open_bytes(&names[0])?;
            let labels = open_bytes(&names[1])?;
            let be = |b: &[u8], at: usize| u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
            if images.len() < 16 || be(&images, 0) != 0x803 || labels.len() < 8 || be(&labels, 0) != 0x801 {
                return e("idx_dataset: expected an IDX image file (magic 2051) and an IDX label file (magic 2049)");
            }
            let (n, h, w) = (be(&images, 4), be(&images, 8), be(&images, 12));
            if be(&labels, 4) != n || images.len() < 16 + n * h * w || labels.len() < 8 + n {
                return e("idx_dataset: the image and label files do not match");
            }
            for i in 0..n {
                if let Some(c) = class_of(labels[8 + i] as usize) {
                    top = top.max(c);
                    samples.push((Sample::Bytes(0, 16 + i * h * w), c));
                }
            }
            shape = vec![1, h, w];
            files.push(images);
        }
        "records" => {
            shape = numbers(field(m, "shape")?)?.into_iter().map(|x| x as usize).collect();
            let d: usize = shape.iter().product();
            let header = num("header", 0.0) as usize;
            let label_bytes = num("label_bytes", 1.0) as usize;
            let record = label_bytes + d;
            for (f, name) in strings(field(m, "files")?)?.iter().enumerate() {
                let bytes = open_bytes(name)?;
                let body = bytes.len().saturating_sub(header);
                if d == 0 || label_bytes == 0 || body == 0 || body % record != 0 {
                    return e(format!("binary_dataset: `{name}` is not a whole number of {record}-byte records"));
                }
                for i in 0..body / record {
                    let at = header + i * record;
                    // With several label bytes the last one is the finest label.
                    if let Some(c) = class_of(bytes[at + label_bytes - 1] as usize) {
                        top = top.max(c);
                        samples.push((Sample::Bytes(f, at + label_bytes), c));
                    }
                }
                files.push(bytes);
            }
        }
        "folder" => {
            let dir = strings(field(m, "files")?)?.remove(0);
            let root = crate::qfs::path(&dir);
            let size = numbers(field(m, "shape")?)?;
            shape = vec![3, size[0] as usize, size[1] as usize];
            let list = |p: &std::path::Path| -> R<Vec<std::path::PathBuf>> {
                let mut out: Vec<_> = std::fs::read_dir(p)
                    .map_err(|err| EvalError { msg: format!("image_folder_dataset: could not read `{}`: {err}", p.display()) })?
                    .filter_map(|x| x.ok().map(|x| x.path()))
                    .collect();
                out.sort();
                Ok(out)
            };
            class_names = match &wanted {
                Some(v) => strings(v)?,
                None => list(std::path::Path::new(&root))?
                    .iter()
                    .filter(|p| p.is_dir())
                    .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .collect(),
            };
            for (c, name) in class_names.iter().enumerate() {
                for p in list(&std::path::Path::new(&root).join(name))? {
                    let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "tif" | "tiff") {
                        samples.push((Sample::Image(p), c));
                    }
                }
                top = c;
            }
        }
        other => return e(format!("dataset: unknown source `{other}`")),
    }
    spread(&mut samples, num("limit", 0.0) as usize);
    if samples.is_empty() {
        return e("dataset: no samples found");
    }
    if class_names.is_empty() {
        let n = keep.as_ref().map(|k| k.len()).unwrap_or(top + 1);
        class_names = (0..n).map(|i| keep.as_ref().map(|k| k[i]).unwrap_or(i).to_string()).collect();
    }
    let flip = matches!(m.field("flip"), Some(Value::Bool(true)));
    Ok(Source {
        files,
        samples,
        shape,
        class_names,
        scale: num("scale", 1.0 / 255.0),
        mean: num("mean", 0.0),
        flip,
        shift: num("shift", 0.0) as usize,
    })
}

pub(crate) fn builtin(name: &str, args: &[Value], style: &[(String, Value)], rng: &mut Rng) -> R<Value> {
    if name == "dataset_batch" {
        let m = match arg_get(args, 0) {
            Some(Value::Model(m)) if m.kind == "dataset" => m.clone(),
            _ => return e("dataset_batch: the first argument must be a dataset"),
        };
        let src = open(&m)?;
        let opt = |i: usize, key: &str, d: f64| arg_get(args, i).and_then(|v| v.as_num().ok()).or_else(|| style_num(style, key)).unwrap_or(d);
        let start = opt(1, "start", 0.0).max(0.0) as usize;
        let count = opt(2, "count", 32.0).max(1.0) as usize;
        if start >= src.len() {
            return e(format!("dataset_batch: start {start} is past the end ({} samples)", src.len()));
        }
        let idx: Vec<usize> = (start..src.len().min(start + count)).collect();
        let (x, y) = src.batch(&idx, None)?;
        let _ = rng;
        return Ok(Value::Record(Arc::new(vec![("X".to_string(), x), ("y".to_string(), y)])));
    }
    let mut fields: Vec<(String, Value)> = Vec::new();
    let mut put = |k: &str, v: Value| fields.push((k.to_string(), v));
    let path = |i: usize| -> R<Value> { Ok(Value::Str(text_arg(args, i)?.into())) };
    match name {
        "idx_dataset" => {
            put("source", Value::Str("idx".to_string().into()));
            put("files", Value::List(Arc::new(vec![path(0)?, path(1)?])));
        }
        "binary_dataset" => {
            put("source", Value::Str("records".to_string().into()));
            let files = arg_get(args, 0).ok_or_else(|| EvalError { msg: "binary_dataset(files, shape): needs the files".into() })?;
            put("files", Value::List(Arc::new(strings(files)?.into_iter().map(|s| Value::Str(s.into())).collect())));
            let shape = arg_get(args, 1).ok_or_else(|| EvalError { msg: "binary_dataset(files, shape): needs the shape of one sample".into() })?;
            let shape = nn_bridge::shape_of(shape, name)?;
            put("shape", Value::Vec(Arc::new(shape.iter().map(|&x| x as f64).collect())));
            for key in ["header", "label_bytes"] {
                if let Some(v) = style_num(style, key) {
                    put(key, Value::Num(v));
                }
            }
        }
        _ => {
            put("source", Value::Str("folder".to_string().into()));
            put("files", Value::List(Arc::new(vec![path(0)?])));
            let size = match style_entry(style, "size") {
                Some((_, v)) => nn_bridge::shape_of(v, name)?,
                None => vec![64, 64],
            };
            if size.len() != 2 {
                return e("image_folder_dataset: size must be (height, width)");
            }
            put("shape", Value::Vec(Arc::new(size.iter().map(|&x| x as f64).collect())));
        }
    }
    if let Some((_, v)) = style_entry(style, "classes") {
        put("classes", v.clone());
    }
    for key in ["limit", "scale", "mean", "shift"] {
        if let Some(v) = style_num(style, key) {
            put(key, Value::Num(v));
        }
    }
    match style_entry(style, "flip") {
        Some((_, Value::Bool(b))) => put("flip", Value::Bool(*b)),
        Some(_) => return e(format!("{name}: flip must be true or false")),
        None => {}
    }
    // Open once now: bad paths and formats fail here, not at the first batch.
    let src = open(&ModelHandle::new("dataset", fields.clone()))?;
    fields.push(("length".to_string(), Value::Num(src.len() as f64)));
    fields.push(("sample_shape".to_string(), Value::Vec(Arc::new(src.shape.iter().map(|&x| x as f64).collect()))));
    fields.push(("class_names".to_string(), Value::List(Arc::new(src.class_names.iter().map(|s| Value::Str(s.clone().into())).collect()))));
    Ok(Value::Model(Arc::new(ModelHandle::new("dataset", fields))))
}
