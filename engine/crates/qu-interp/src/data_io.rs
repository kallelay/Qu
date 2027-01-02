//! `write_data` / `read_data` (v0.4.30): measurement data in a file whose
//! format follows its ending (`.csv`, `.json`, `.bin`, `.npy`; `.mat` and
//! `.npz` are read-only), with checked appending.
//!
//! Two rules run through all of it:
//!
//! * **Nothing is silently mixed.** Appending checks kind, column count,
//!   sample rate, unit, calibration, metadata and start time against what
//!   the file already holds.
//! * **Existing data is never damaged.** Whole-file writes go to a temporary
//!   file that then replaces the target. `.bin` appends in place, but only
//!   past the committed end, and commits by writing one of two alternating
//!   record-count slots, so an interrupted append leaves the old data intact.
//!
//! # The `.bin` layout (all little-endian)
//!
//! ```text
//! 8   magic "QUBIN1\r\n"
//! 4   header length H (a multiple of 8)
//! 4   CRC-32 of the header
//! H   header: JSON {kind, cols, fs, meta, unit}, space padded
//! 24  slot A: generation u64, rows u64, CRC-32 of the data, CRC-32 of the slot
//! 24  slot B: same; the valid slot with the higher generation counts
//! ..  rows of f64 (complex: real, imaginary)
//! ```

use super::*;
use serde_json::{json, Value as J};
use std::io::{Seek as _, SeekFrom};

const BIN_MAGIC: &[u8; 8] = b"QUBIN1\r\n";
const SLOT: usize = 24;
const CSV_MARK: &str = "# qu:";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Vector,
    Matrix,
    Signal,
    CVector,
    CMatrix,
    Mask,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Vector => "vector",
            Kind::Matrix => "matrix",
            Kind::Signal => "signal",
            Kind::CVector => "cvector",
            Kind::CMatrix => "cmatrix",
            // not "mask": a builtin error naming it would be retried with
            // the mask turned into numbers
            Kind::Mask => "bools",
        }
    }
    fn from_name(s: &str) -> Option<Kind> {
        [Kind::Vector, Kind::Matrix, Kind::Signal, Kind::CVector, Kind::CMatrix, Kind::Mask]
            .into_iter()
            .find(|k| k.name() == s)
    }
    fn describe(self) -> &'static str {
        match self {
            Kind::Vector => "a plain vector",
            Kind::Matrix => "a matrix",
            Kind::Signal => "a signal",
            Kind::CVector => "a complex vector",
            Kind::CMatrix => "a complex matrix",
            Kind::Mask => "a true/false vector",
        }
    }
    fn complex(self) -> bool {
        matches!(self, Kind::CVector | Kind::CMatrix)
    }
}

/// Numeric data as it sits in a file: rows of `width()` numbers.
#[derive(Clone)]
struct Samples {
    kind: Kind,
    cols: usize,
    rows: usize,
    flat: Vec<f64>,
    fs: f64,
    meta: SigMeta,
    unit: Option<UnitTag>,
    /// One value on its own, not a list of one: it reads back as it was.
    scalar: bool,
}

impl Samples {
    fn new(kind: Kind, cols: usize, flat: Vec<f64>) -> Samples {
        let mut s = Samples { kind, cols, rows: 0, flat, fs: 0.0, meta: SigMeta::default(), unit: None, scalar: false };
        s.rows = s.flat.len() / s.width().max(1);
        s
    }
    fn width(&self) -> usize {
        self.cols * if self.kind.complex() { 2 } else { 1 }
    }
}

/// `None` for a value that is not numeric data.
fn samples_of(v: &Value) -> Option<Samples> {
    let by_rows = |r: usize, c: usize, at: &dyn Fn(usize, &mut Vec<f64>)| {
        let mut out = Vec::new();
        for i in 0..r {
            for j in 0..c {
                at(j * r + i, &mut out);
            }
        }
        out
    };
    let mut samples = match v {
        Value::Num(x) => Samples::new(Kind::Vector, 1, vec![*x]),
        Value::Vec(xs) => Samples::new(Kind::Vector, 1, xs.to_vec()),
        Value::Bool(b) => Samples::new(Kind::Mask, 1, vec![*b as u8 as f64]),
        Value::Mask(m) => Samples::new(Kind::Mask, 1, m.iter().map(|&b| b as u8 as f64).collect()),
        Value::Complex(z) => Samples::new(Kind::CVector, 1, vec![z.re, z.im]),
        Value::CVec(zs) => Samples::new(Kind::CVector, 1, zs.iter().flat_map(|z| [z.re, z.im]).collect()),
        Value::Mat(m) => {
            let (r, c) = m.shape();
            let s = m.as_slice();
            let mut out = Samples::new(Kind::Matrix, c, by_rows(r, c, &|k, o| o.push(s[k])));
            out.rows = r;
            out
        }
        Value::CMat(m) => {
            let (r, c) = m.shape();
            let s = m.as_slice();
            let flat = by_rows(r, c, &|k, o| o.extend([s[k].re, s[k].im]));
            let mut out = Samples::new(Kind::CMatrix, c, flat);
            out.rows = r;
            out
        }
        Value::Signal(xs, fs, meta) => {
            let mut out = Samples::new(Kind::Signal, 1, xs.to_vec());
            out.fs = *fs;
            out.meta = meta.as_ref().clone();
            out
        }
        Value::Unit(x, tag) => {
            let mut out = Samples::new(Kind::Vector, 1, vec![*x]);
            out.unit = Some(*tag);
            out
        }
        Value::Quantity(inner, tag) => {
            let mut out = samples_of(inner)?;
            out.unit = Some(*tag);
            out
        }
        _ => return None,
    };
    if matches!(v, Value::Num(_) | Value::Unit(..) | Value::Bool(_) | Value::Complex(_)) {
        samples.scalar = true;
    }
    Some(samples)
}

fn value_of(s: Samples) -> Value {
    let complex = |f: &[f64]| -> Vec<Complex64> { f.chunks_exact(2).map(|c| Complex64 { re: c[0], im: c[1] }).collect() };
    let (r, c) = (s.rows, s.cols);
    // appended to, it has more than one row and is a list like any other
    if s.scalar && r == 1 && s.flat.len() == s.width() {
        match (s.kind, s.unit) {
            (Kind::Vector, Some(tag)) => return Value::Unit(s.flat[0], tag),
            (Kind::Vector, None) => return Value::Num(s.flat[0]),
            (Kind::Mask, None) => return Value::Bool(s.flat[0] != 0.0),
            (Kind::CVector, None) => return Value::Complex(Complex64 { re: s.flat[0], im: s.flat[1] }),
            _ => {}
        }
    }
    fn by_cols<T: Copy>(row_major: &[T], r: usize, c: usize) -> Vec<T> {
        let mut out = Vec::with_capacity(r * c);
        for j in 0..c {
            for i in 0..r {
                out.push(row_major[i * c + j]);
            }
        }
        out
    }
    let v = match s.kind {
        Kind::Vector => Value::Vec(Arc::new(s.flat)),
        Kind::Mask => Value::Mask(s.flat.iter().map(|&x| x != 0.0).collect()),
        Kind::Signal => {
            let meta = if s.meta.is_empty() { SigMeta::none() } else { Arc::new(s.meta) };
            Value::Signal(Arc::new(s.flat), s.fs, meta)
        }
        Kind::CVector => Value::CVec(Arc::new(complex(&s.flat))),
        Kind::Matrix => Value::Mat(Arc::new(Matrix::from_col_major(r, c, by_cols(&s.flat, r, c)))),
        Kind::CMatrix => {
            Value::CMat(Arc::new(CMatrix::from_col_major(r, c, by_cols(&complex(&s.flat), r, c))))
        }
    };
    match s.unit {
        Some(tag) => Value::Quantity(Box::new(v), tag),
        None => v,
    }
}

fn header_of(s: &Samples) -> J {
    let mut h = json!({"kind": s.kind.name(), "cols": s.cols});
    if s.kind == Kind::Signal {
        h["fs"] = f64_to_json(s.fs);
        if !s.meta.is_empty() {
            h["meta"] = signal_meta_to_json(&s.meta);
        }
    }
    if s.scalar && s.rows == 1 {
        h["scalar"] = J::Bool(true);
    }
    if let Some(tag) = &s.unit {
        h["unit"] = unit_tag_to_json(tag);
    }
    h
}

/// The empty `Samples` a header describes.
fn from_header(h: &J) -> Result<Samples, String> {
    let bad = |what: &str| format!("the file's header is damaged ({what})");
    let kind = h.get("kind").and_then(J::as_str).and_then(Kind::from_name).ok_or_else(|| bad("kind"))?;
    let cols = h.get("cols").and_then(J::as_u64).filter(|&c| c >= 1 && c <= 1 << 24).ok_or_else(|| bad("cols"))? as usize;
    if cols != 1 && !matches!(kind, Kind::Matrix | Kind::CMatrix) {
        return Err(bad("cols"));
    }
    let mut s = Samples::new(kind, cols, Vec::new());
    s.scalar = h.get("scalar").and_then(J::as_bool).unwrap_or(false);
    if kind == Kind::Signal {
        s.fs = h.get("fs").and_then(J::as_f64).ok_or_else(|| bad("fs"))?;
        if let Some(m) = h.get("meta") {
            s.meta = signal_meta_from_json(m).map_err(|e| bad(&e.msg))?;
        }
    }
    if let Some(u) = h.get("unit") {
        s.unit = Some(unit_tag_from_json(u).map_err(|e| bad(&e.msg))?);
    }
    Ok(s)
}

/// May `new` be added after the `rows` rows `old` already holds?
fn check_append(old: &Samples, rows: usize, new: &Samples, strict_time: bool) -> Result<(), String> {
    if old.kind != new.kind {
        return Err(format!("the file holds {}, the new data is {}", old.kind.describe(), new.kind.describe()));
    }
    if old.cols != new.cols {
        return Err(format!("the file has {} column(s), the new data has {}", old.cols, new.cols));
    }
    match (&old.unit, &new.unit) {
        (None, None) => {}
        (Some(a), Some(b)) if a == b => {}
        (a, b) => {
            let n = |t: &Option<UnitTag>| t.as_ref().map(unit_tag_name).unwrap_or_else(|| "no unit".into());
            return Err(format!("the file is in {}, the new data has {}", n(a), n(b)));
        }
    }
    if old.kind != Kind::Signal {
        return Ok(());
    }
    if old.fs.to_bits() != new.fs.to_bits() {
        return Err(format!(
            "the file was sampled at {} Hz, the new data at {} Hz; resample it first",
            fmt_num(old.fs),
            fmt_num(new.fs)
        ));
    }
    let what = |m: &SigMeta| {
        let mut j = signal_meta_to_json(m);
        if let Some(o) = j.as_object_mut() {
            o.retain(|k, _| !matches!(k.as_str(), "t0" | "markers" | "regions"));
        }
        j
    };
    if what(&old.meta) != what(&new.meta) {
        return Err("the new signal's sample unit, calibration or metadata differ from the file's".into());
    }
    let (a, b) = (signal_meta_to_json(&old.meta), signal_meta_to_json(&new.meta));
    for key in ["markers", "regions"] {
        let have = a.get(key).and_then(J::as_array).cloned().unwrap_or_default();
        if b.get(key).and_then(J::as_array).is_some_and(|new| new.iter().any(|m| !have.contains(m))) {
            return Err(format!(
                "the new signal has {key} the file does not have, and appending cannot add them; \
                 read the file, join the signals and write it again"
            ));
        }
    }
    // A start time of exactly 0 is what a signal nobody dated has: it
    // continues the file. Any other start time has to be the next sample's.
    let t = new.meta.t0;
    if t != 0.0 || strict_time {
        let expect = old.meta.t0 + rows as f64 / old.fs;
        let tolerance = (1e-3 / old.fs).max(expect.abs() * 1e-12);
        if (t - expect).abs() > tolerance {
            return Err(format!(
                "the new data starts at {} s but the file ends just before {} s (a gap or an overlap)",
                fmt_num(t),
                fmt_num(expect)
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- .bin

fn crc32_update(crc: u32, data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, e) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *e = c;
        }
        t
    });
    let mut c = !crc;
    for &b in data {
        c = t[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

fn le_bytes(flat: &[f64]) -> Vec<u8> {
    flat.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn slot_bytes(generation: u64, rows: u64, data_crc: u32) -> [u8; SLOT] {
    let mut s = [0u8; SLOT];
    s[0..8].copy_from_slice(&generation.to_le_bytes());
    s[8..16].copy_from_slice(&rows.to_le_bytes());
    s[16..20].copy_from_slice(&data_crc.to_le_bytes());
    let own = crc32_update(0, &s[0..20]);
    s[20..24].copy_from_slice(&own.to_le_bytes());
    s
}

fn bin_new(s: &Samples) -> Vec<u8> {
    let mut header = header_of(s).to_string().into_bytes();
    while header.len() % 8 != 0 {
        header.push(b' ');
    }
    let data = le_bytes(&s.flat);
    let mut out = Vec::with_capacity(64 + header.len() + data.len());
    out.extend_from_slice(BIN_MAGIC);
    out.extend_from_slice(&(header.len() as u32).to_le_bytes());
    out.extend_from_slice(&crc32_update(0, &header).to_le_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(&slot_bytes(1, s.rows as u64, crc32_update(0, &data)));
    out.extend_from_slice(&[0u8; SLOT]);
    out.extend_from_slice(&data);
    out
}

struct Bin {
    head: Samples,
    slots_at: usize,
    data_at: usize,
    generation: u64,
    active: usize,
    rows: usize,
    data_crc: u32,
    /// One past the last committed byte.
    end: usize,
}

/// `prefix` holds at least the header and slots; `len` is the file's length.
fn bin_parse(prefix: &[u8], len: u64) -> Result<Bin, String> {
    if prefix.len() < 8 || &prefix[..8] != BIN_MAGIC {
        if prefix.len() < 8 && BIN_MAGIC.starts_with(prefix) {
            return Err("the file is truncated".into());
        }
        return Err("not a Qu data file (a .bin written by write_data starts with `QUBIN1`); for raw bytes use fopen and read_bin".into());
    }
    let short = || "the file is truncated inside its header".to_string();
    let word = |at: usize| prefix.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or_else(short);
    let hlen = word(8)? as usize;
    if hlen > 1 << 24 {
        return Err("the file's header is damaged (length)".into());
    }
    let header = prefix.get(16..16 + hlen).ok_or_else(short)?;
    if crc32_update(0, header) != word(12)? {
        return Err("the file's header is damaged (checksum)".into());
    }
    let j: J = serde_json::from_slice(header).map_err(|e| format!("the file's header is damaged ({e})"))?;
    let head = from_header(&j)?;
    let slots_at = 16 + hlen;
    let data_at = slots_at + 2 * SLOT;
    let slots = prefix.get(slots_at..data_at).ok_or_else(short)?;
    let read = |i: usize| {
        let s = &slots[i * SLOT..(i + 1) * SLOT];
        let ok = crc32_update(0, &s[0..20]) == u32::from_le_bytes(s[20..24].try_into().unwrap());
        ok.then(|| {
            (
                u64::from_le_bytes(s[0..8].try_into().unwrap()),
                u64::from_le_bytes(s[8..16].try_into().unwrap()),
                u32::from_le_bytes(s[16..20].try_into().unwrap()),
                i,
            )
        })
    };
    let (generation, rows, data_crc, active) = [read(0), read(1)]
        .into_iter()
        .flatten()
        .max_by_key(|s| s.0)
        .ok_or("the file is damaged: neither record count is readable")?;
    let end = rows
        .checked_mul(head.width() as u64 * 8)
        .and_then(|n| n.checked_add(data_at as u64))
        .ok_or("the file is damaged (record count)")?;
    if end > len {
        return Err(format!(
            "the file is truncated: it should hold {rows} row(s) ({end} bytes) but is only {len} bytes"
        ));
    }
    Ok(Bin { head, slots_at, data_at, generation, active, rows: rows as usize, data_crc, end: end as usize })
}

/// The data, and a note when bytes of an interrupted append follow it.
fn bin_read(bytes: &[u8]) -> Result<(Samples, Option<String>), String> {
    let b = bin_parse(bytes, bytes.len() as u64)?;
    let data = &bytes[b.data_at..b.end];
    if crc32_update(0, data) != b.data_crc {
        return Err("the file is damaged: the data does not match its checksum".into());
    }
    let mut s = b.head;
    s.flat = data.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect();
    s.rows = b.rows;
    let tail = bytes.len() - b.end;
    let note = (tail > 0).then(|| format!("{tail} byte(s) after the last complete write are ignored (an append was interrupted)"));
    Ok((s, note))
}

/// Add `new` to the file at `path`. Bytes already committed are not touched.
fn bin_append(path: &str, new: &Samples, strict_time: bool) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let mut f = crate::qfs::OpenOptions::new().read(true).write(true).open(path).map_err(io)?;
    let len = f.metadata().map_err(io)?.len();
    let mut prefix = vec![0u8; len.min(16) as usize];
    f.read_exact(&mut prefix).map_err(io)?;
    if prefix.len() == 16 && &prefix[..8] == BIN_MAGIC {
        let hlen = u32::from_le_bytes(prefix[8..12].try_into().unwrap()) as u64;
        let want = (16 + hlen.min(1 << 24) + 2 * SLOT as u64).min(len);
        prefix.resize(want as usize, 0);
        f.read_exact(&mut prefix[16..]).map_err(io)?;
    }
    let b = bin_parse(&prefix, len)?;
    check_append(&b.head, b.rows, new, strict_time)?;
    let data = le_bytes(&new.flat);
    let write = |f: &mut std::fs::File| -> std::io::Result<()> {
        // drop what an interrupted append left behind
        f.set_len(b.end as u64)?;
        f.seek(SeekFrom::Start(b.end as u64))?;
        f.write_all(&data)?;
        f.sync_data()?;
        let rows = (b.rows + new.rows) as u64;
        let slot = slot_bytes(b.generation + 1, rows, crc32_update(b.data_crc, &data));
        f.seek(SeekFrom::Start((b.slots_at + (1 - b.active) * SLOT) as u64))?;
        f.write_all(&slot)?;
        f.sync_data()
    };
    write(&mut f).map_err(|e| {
        let _ = f.set_len(b.end as u64);
        format!("the append failed ({e}); the data already in the file is unchanged")
    })
}

// ---------------------------------------------------------------- .csv

fn csv_column_names(s: &Samples) -> Vec<String> {
    let c = s.cols;
    match s.kind {
        Kind::Vector | Kind::Mask => vec!["value".into()],
        Kind::Signal => vec!["time".into(), "value".into()],
        Kind::CVector => vec!["re".into(), "im".into()],
        Kind::Matrix => (1..=c).map(|i| format!("c{i}")).collect(),
        Kind::CMatrix => (1..=c).flat_map(|i| [format!("c{i}_re"), format!("c{i}_im")]).collect(),
    }
}

fn csv_new(s: &Samples) -> String {
    let mut body = csv_column_names(s).join(",");
    body.push('\n');
    let w = s.width();
    for i in 0..s.rows {
        if s.kind == Kind::Signal {
            let _ = write!(body, "{:?},", s.meta.t0 + i as f64 / s.fs);
        }
        for (k, x) in s.flat[i * w..(i + 1) * w].iter().enumerate() {
            if k > 0 {
                body.push(',');
            }
            let _ = write!(body, "{x:?}");
        }
        body.push('\n');
    }
    let mut h = header_of(s);
    h["rows"] = json!(s.rows);
    h["crc"] = json!(crc32_update(0, body.as_bytes()));
    format!("{CSV_MARK}{h}\n{body}")
}

/// A CSV written by `write_data` from numeric data (it starts `# qu:`).
fn csv_read_marked(text: &str) -> Result<Samples, String> {
    let damaged = |why: String| {
        format!("{why}; the file was truncated or edited (to read it as a plain table anyway use read_csv(path, comment=\"#\"))")
    };
    let mut lines = text.lines();
    let mark = lines.next().and_then(|l| l.strip_prefix(CSV_MARK)).ok_or("not a marked CSV")?;
    let h: J = serde_json::from_str(mark.trim_end()).map_err(|e| damaged(format!("the first line is unreadable ({e})")))?;
    let mut s = from_header(&h)?;
    let rows = h.get("rows").and_then(J::as_u64).ok_or_else(|| damaged("no row count".into()))? as usize;
    let want = h.get("crc").and_then(J::as_u64).ok_or_else(|| damaged("no checksum".into()))? as u32;
    let body: Vec<&str> = lines.collect();
    let mut joined = body.join("\n");
    joined.push('\n');
    if body.len() != rows.saturating_add(1) {
        return Err(damaged(format!("{rows} row(s) expected, {} found", body.len().saturating_sub(1))));
    }
    if crc32_update(0, joined.as_bytes()) != want {
        return Err(damaged("the rows do not match their checksum".into()));
    }
    let skip = usize::from(s.kind == Kind::Signal);
    let w = s.width();
    for line in &body[1..] {
        let mut n = 0;
        for field in line.split(',').skip(skip) {
            s.flat.push(field.trim().parse().map_err(|_| damaged(format!("`{field}` is not a number")))?);
            n += 1;
        }
        if n != w {
            return Err(damaged("a row has the wrong number of fields".into()));
        }
    }
    s.rows = rows;
    Ok(s)
}

fn same_column(a: &Column, b: &Column) -> bool {
    match (a, b) {
        (Column::Num(x), Column::Num(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p.to_bits() == q.to_bits() || (p.is_nan() && q.is_nan()))
        }
        (Column::Str(x), Column::Str(y)) => x == y,
        _ => false,
    }
}

/// A table as plain CSV, refused when reading it back would not give the
/// same table (text that looks like a number, ...).
fn table_csv(t: &Table) -> Result<String, String> {
    let text = t.to_csv();
    if t.nrows() == 0 {
        return Ok(text);
    }
    let back = Table::from_csv(&text).map_err(|_| ())
        .and_then(|b| (b.column_names() == t.column_names() && b.nrows() == t.nrows()).then_some(b).ok_or(()));
    let Ok(back) = back else {
        return Err("this table cannot be written as CSV and read back unchanged; write it to a .json file instead".into());
    };
    for name in t.column_names() {
        if !same_column(t.col(name).unwrap(), back.col(name).unwrap()) {
            return Err(format!(
                "column `{name}` cannot be written as CSV and read back unchanged (a text that looks like a number, or a column with nothing in it); write the table to a .json file instead"
            ));
        }
    }
    Ok(text)
}

/// The existing CSV text with `t`'s rows added at the end.
fn table_csv_append(old_text: &str, t: &Table) -> Result<String, String> {
    let plain = old_text.strip_prefix('\u{feff}').unwrap_or(old_text);
    if plain.starts_with(CSV_MARK) {
        return Err("the file holds numeric data, not a table".into());
    }
    let old = Table::from_csv(plain).map_err(|e| format!("the existing file is not a readable CSV: {e}"))?;
    if old.column_names() != t.column_names() {
        return Err(format!(
            "the file's columns are ({}), the new table's are ({})",
            old.column_names().join(", "),
            t.column_names().join(", ")
        ));
    }
    if old.nrows() > 0 && t.nrows() > 0 {
        for name in t.column_names() {
            let text = |c: &Column| matches!(c, Column::Str(_));
            if text(old.col(name).unwrap()) != text(t.col(name).unwrap()) {
                return Err(format!(
                    "column `{name}` holds {} in the file but {} in the new table",
                    if text(old.col(name).unwrap()) { "text" } else { "numbers" },
                    if text(t.col(name).unwrap()) { "text" } else { "numbers" }
                ));
            }
        }
    }
    let new = table_csv(t)?;
    let eol = if old_text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = old_text.to_string();
    if !out.ends_with('\n') {
        out.push_str(eol);
    }
    // Without its head, which may have a line break in a quoted name.
    let head = Table::from_columns(t.column_names().iter().map(|n| (n.to_string(), Column::Str(Vec::new()))).collect())?.to_csv();
    let rows = new.strip_prefix(&head).unwrap_or_default();
    if eol == "\n" {
        out.push_str(rows);
    } else {
        // Only the ends of rows; a line break inside a text stays.
        let mut inside = false;
        for c in rows.chars() {
            inside ^= c == '"';
            if c == '\n' && !inside {
                out.push('\r');
            }
            out.push(c);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- joining values

fn join_tables(a: &Table, b: &Table) -> Result<Table, String> {
    if a.column_names() != b.column_names() {
        return Err(format!(
            "the file's columns are ({}), the new table's are ({})",
            a.column_names().join(", "),
            b.column_names().join(", ")
        ));
    }
    if a.index_col_name() != b.index_col_name() {
        return Err("the two tables are indexed by different columns".into());
    }
    let mut cols = Vec::new();
    for name in a.column_names() {
        let col = match (a.col(name).unwrap(), b.col(name).unwrap()) {
            (Column::Num(x), Column::Num(y)) => {
                Column::Num(x.iter().chain(y).copied().collect::<crate::table::Nums>().as_logical(x.is_logical() && y.is_logical()))
            }
            (Column::Str(x), Column::Str(y)) => Column::Str(x.iter().chain(y).cloned().collect()),
            _ => return Err(format!("column `{name}` holds text in one and numbers in the other")),
        };
        cols.push((name.to_string(), col));
    }
    let t = Table::from_columns(cols)?;
    match a.index_col_name() {
        Some(i) => t.index_by(i),
        None => Ok(t),
    }
}

fn join_values(old: &Value, new: &Value, strict_time: bool) -> Result<Value, String> {
    match (old, new) {
        (Value::Table(a), Value::Table(b)) => Ok(Value::Table(Arc::new(join_tables(a, b)?))),
        (Value::List(a), Value::List(b)) => Ok(Value::List(Arc::new(a.iter().chain(b.iter()).cloned().collect()))),
        _ => match (samples_of(old), samples_of(new)) {
            (Some(mut a), Some(b)) => {
                check_append(&a, a.rows, &b, strict_time)?;
                a.flat.extend_from_slice(&b.flat);
                a.rows += b.rows;
                Ok(value_of(a))
            }
            _ => Err(format!("the file holds a {}, which a {} cannot be added to", old.type_name(), new.type_name())),
        },
    }
}

// ---------------------------------------------------------------- .npy

fn npy_bytes(v: &Value, append_to: Option<&[u8]>, appending: bool) -> Result<Vec<u8>, String> {
    use npy::NpyData as D;
    let mut new = match v {
        Value::Signal(..) | Value::Unit(..) | Value::Quantity(..) => {
            return Err("a .npy file has nowhere to keep a sample rate or a unit; use .bin, .csv or .json".into())
        }
        Value::Mask(m) => npy::NpyArray { shape: vec![m.len()], data: D::Bool(m.clone()) },
        _ => interop_ops::from_value(v, "write_data")?,
    };
    // a single value being appended is a one-element array
    if appending && new.shape.is_empty() {
        new.shape = vec![1];
    }
    let Some(bytes) = append_to else { return Ok(npy::write_npy(&new)) };
    let mut old = npy::read_npy(bytes)?;
    if old.shape.is_empty() || old.shape.len() != new.shape.len() || old.shape[1..] != new.shape[1..] {
        return Err(format!("the file's array has shape {:?}, the new data {:?}", old.shape, new.shape));
    }
    match (&mut old.data, new.data) {
        (D::Real(a), D::Real(b)) => a.extend(b),
        (D::Bool(a), D::Bool(b)) => a.extend(b),
        (D::Complex(a), D::Complex(b)) => a.extend(b),
        (D::Text(a), D::Text(b)) => a.extend(b),
        _ => return Err("the file's array and the new data are of different types".into()),
    }
    old.shape[0] += new.shape[0];
    Ok(npy::write_npy(&old))
}

// ---------------------------------------------------------------- entry points

/// The data format a path's ending names, and whether a compression
/// suffix follows it.
fn format_of(path: &str) -> (String, bool) {
    let mut lower = path.to_ascii_lowercase();
    let mut compressed = false;
    if let Some(codec) = qu_archive::codec_of_ext(&lower) {
        compressed = true;
        let cut = lower.len() - codec.ext().len() - 1;
        lower.truncate(cut);
    }
    let name = lower.rsplit(['/', '\\']).next().unwrap_or("");
    (name.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default(), compressed)
}

pub(crate) fn write_data(path: &str, v: &Value, append: bool, strict_time: bool) -> Result<(), String> {
    let (format, compressed) = format_of(path);
    if compressed {
        return Err("writing a compressed data file is not supported; write it plain, then gzip it".into());
    }
    if !matches!(format.as_str(), "csv" | "json" | "bin" | "npy") {
        return Err(format!(
            "the format comes from the file's ending, which must be .csv, .json, .bin or .npy{}",
            match format.as_str() {
                "mat" => " (.mat can be read but not written)",
                "npz" => " (for .npz use write_npz)",
                "qu-data" => " (.qu-data files are written by save)",
                _ => "",
            }
        ));
    }
    // an empty file is what a new one looks like: nothing to append to
    let appending = append && crate::qfs::metadata(path).map(|m| m.len() > 0).unwrap_or(false);
    let existing = || crate::qfs::read(path).map_err(|e| format!("could not read it: {e}"));
    let text = |b: Vec<u8>| String::from_utf8(b).map_err(|_| "the existing file is not text".to_string());
    let bytes = match format.as_str() {
        "bin" => {
            let s = samples_of(v).ok_or_else(|| {
                format!("a .bin file holds numbers (signal, vector, matrix, complex, true/false), not a {}; use .json or .csv", v.type_name())
            })?;
            if s.cols == 0 {
                return Err("a matrix with no columns cannot be written".into());
            }
            if appending {
                return bin_append(path, &s, strict_time);
            }
            bin_new(&s)
        }
        "csv" => match v {
            Value::Table(t) => {
                if appending {
                    table_csv_append(&text(existing()?)?, t)?.into_bytes()
                } else {
                    table_csv(t)?.into_bytes()
                }
            }
            _ => {
                let mut s = samples_of(v).ok_or_else(|| {
                    format!("a .csv file holds a table or numbers, not a {}; use .json", v.type_name())
                })?;
                if s.cols == 0 {
                    return Err("a matrix with no columns cannot be written".into());
                }
                if appending {
                    let old = text(existing()?)?;
                    if !old.starts_with(CSV_MARK) {
                        return Err("the file is a plain CSV (a table, or written by another program); only a table can be appended to it".into());
                    }
                    let mut a = csv_read_marked(&old)?;
                    check_append(&a, a.rows, &s, strict_time)?;
                    a.flat.append(&mut s.flat);
                    a.rows += s.rows;
                    s = a;
                }
                csv_new(&s).into_bytes()
            }
        },
        "json" => {
            let joined = if appending {
                let j: J = serde_json::from_slice(&existing()?)
                    .map_err(|e| format!("the existing file is not valid JSON, or is truncated: {e}"))?;
                if !j.get("type").is_some_and(J::is_string) {
                    return Err("the existing file is JSON that write_data did not write; it is left unchanged".into());
                }
                let old = json_to_value(&j).map_err(|e| e.msg)?;
                Some(join_values(&old, v, strict_time)?)
            } else {
                None
            };
            let j = value_to_json(joined.as_ref().unwrap_or(v)).map_err(|e| e.msg.replacen("save: ", "", 1))?;
            store_ops::check_depth(&j)?;
            j.to_string().into_bytes()
        }
        _ => {
            let old = if appending { Some(existing()?) } else { None };
            npy_bytes(v, old.as_deref(), append)?
        }
    };
    crate::qfs::write_replacing(path, &bytes)
        .map_err(|e| format!("could not write it: {e}; an existing file is left as it was"))
}

/// The value in a data file, and an optional note for the user.
pub(crate) fn read_data(path: &str) -> Result<(Value, Option<String>), String> {
    let (format, _) = format_of(path);
    if !matches!(format.as_str(), "csv" | "json" | "bin" | "npy" | "npz" | "mat") {
        return Err(if format == "qu-data" {
            "that is a saved workspace: use load(path)".into()
        } else {
            "the format comes from the file's ending, which must be .csv, .json, .bin, .npy, .npz or .mat".into()
        });
    }
    let bytes = crate::qfs::read_auto(path).map_err(|e| format!("could not read it: {e}"))?;
    let text = |b: Vec<u8>| String::from_utf8(b).map_err(|_| "not a text file (or damaged)".to_string());
    let value = match format.as_str() {
        "bin" => {
            let (s, note) = bin_read(&bytes)?;
            return Ok((value_of(s), note));
        }
        "csv" => {
            let t = text(bytes)?;
            let t = t.strip_prefix('\u{feff}').unwrap_or(&t);
            if t.starts_with(CSV_MARK) {
                value_of(csv_read_marked(t)?)
            } else {
                let (table, lost) = Table::from_csv_with(t, &Default::default())?;
                return Ok((Value::Table(Arc::new(table)), crate::table_ops::lost_digits("read_csv", &lost)));
            }
        }
        "json" => do_parse_json(&text(bytes)?).map_err(|e| e.msg.replacen("parse_json: ", "", 1))?,
        "npy" => interop_ops::to_value(npy::read_npy(&bytes)?)?,
        "npz" => {
            let mut fields = Vec::new();
            for (k, a) in npy::read_npz(&bytes)? {
                fields.push((k, interop_ops::to_value(a)?));
            }
            Value::Record(Arc::new(fields))
        }
        _ => {
            let vars = if hdf5::is_mat_v73(&bytes) { hdf5::read_mat_v73(&bytes) } else { matfile::read_mat(&bytes) }?;
            Value::Record(Arc::new(vars.into_iter().map(|(k, v)| (k, mat_to_value(&v))).collect()))
        }
    };
    Ok((value, None))
}
