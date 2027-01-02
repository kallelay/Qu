//! Archives and compressed files (v0.4.25): `extract`, `archive`,
//! `list_archive`, `read_entry`, `append_entry`, `verify_archive`,
//! `gzip`/`gunzip`, `compress_bytes`/`decompress_bytes`, `archive_defaults`.
//!
//! The formats and every safety check live in the `qu-archive` crate, which
//! knows nothing about the interpreter. This module is the translation
//! layer: script values in, plain Rust types out, results back as tables.
//! Paths go through `qfs`, so `/c/...` works.
//!
//! The common case is one line (`extract("data.zip", "out/")`); the hard
//! case is a named option on the same call; and every default can be
//! changed once per script with `archive_defaults(...)`. A filter is a name
//! pattern, a list of them, or a function value.

use crate::table::{Column, Table};
use crate::{e, str_arg, style_entry, Interp, Value, R};
use qu_archive::{
    Archive, Cb, Codec, Entry, EntryKind, ExtractOpts, ReadOpts, Row, SourceSpec, WriteOpts,
};
use std::path::PathBuf;
use std::sync::Arc;

pub const NAMES: &[&str] = &[
    "extract",
    "archive",
    "list_archive",
    "read_entry",
    "append_entry",
    "verify_archive",
    "gzip",
    "gunzip",
    "compress_bytes",
    "decompress_bytes",
    "archive_defaults",
];

/// Per-script defaults set by `archive_defaults(...)`. Everything is
/// optional: unset means the documented built-in default.
#[derive(Clone, Debug, Default)]
pub struct Defaults {
    pub level: Option<i32>,
    pub max_bytes: Option<u64>,
    pub max_members: Option<usize>,
    pub max_ratio: Option<f64>,
    pub overwrite: Option<bool>,
    pub preserve_times: Option<bool>,
    pub preserve_perms: Option<bool>,
    pub allow_symlinks: Option<bool>,
    pub encoding: Option<String>,
}

fn pre(f: &str, m: String) -> crate::EvalError {
    let p = format!("{f}:");
    crate::EvalError { msg: if m.starts_with(&p) { m } else { format!("{f}: {m}") } }
}

// ------------------------------------------------------------ options

fn opt_str(style: &[(String, Value)], key: &str, f: &str) -> R<Option<String>> {
    match style_entry(style, key) {
        None => Ok(None),
        Some((_, Value::Str(s))) => Ok(Some(s.to_string())),
        Some((_, v)) => e(format!("{f}: {key}= expects a string, found {}", v.type_name())),
    }
}

fn opt_bool(style: &[(String, Value)], key: &str, f: &str) -> R<Option<bool>> {
    match style_entry(style, key) {
        None => Ok(None),
        Some((_, Value::Bool(b))) => Ok(Some(*b)),
        Some((_, v)) => e(format!("{f}: {key}= expects true or false, found {}", v.type_name())),
    }
}

fn opt_num(style: &[(String, Value)], key: &str, f: &str) -> R<Option<f64>> {
    match style_entry(style, key) {
        None => Ok(None),
        Some((_, Value::Num(n))) if n.is_finite() && *n >= 0.0 => Ok(Some(*n)),
        Some((_, Value::Num(n))) => e(format!("{f}: {key}= must be a finite number >= 0, found {n}")),
        Some((_, v)) => e(format!("{f}: {key}= expects a number, found {}", v.type_name())),
    }
}

fn opt_level(style: &[(String, Value)], f: &str, d: &Defaults) -> R<Option<i32>> {
    match style_entry(style, "level") {
        None => Ok(d.level),
        Some((_, Value::Num(n))) if n.is_finite() && n.fract() == 0.0 => Ok(Some(*n as i32)),
        Some((_, v)) => e(format!("{f}: level= expects a whole number, found {}", crate::display_value(v))),
    }
}

fn read_opts(it: &Interp, style: &[(String, Value)], f: &str) -> R<ReadOpts> {
    let d = &it.archive_defaults;
    let mut o = ReadOpts::default();
    o.format = opt_str(style, "format", f)?;
    o.password = opt_str(style, "password", f)?.map(|s| s.into_bytes());
    o.encoding = opt_str(style, "encoding", f)?.or_else(|| d.encoding.clone());
    o.max_bytes = opt_num(style, "max_uncompressed_bytes", f)?.map(|n| n as u64).or(d.max_bytes).unwrap_or(o.max_bytes);
    o.max_members = opt_num(style, "max_members", f)?.map(|n| n as usize).or(d.max_members).unwrap_or(o.max_members);
    Ok(o)
}

fn open_archive(it: &Interp, args: &[Value], style: &[(String, Value)], f: &str) -> R<Archive> {
    let p = str_arg(args, 0)?;
    let o = read_opts(it, style, f)?;
    let path = crate::qfs::path(p.as_str());
    Archive::open(&path, p.as_str(), o).map_err(|m| pre(f, m))
}

fn emit_warnings(it: &mut Interp, ws: &[String]) {
    for w in ws {
        let m = if w.contains(':') && w.split(':').next().map_or(false, |s| NAMES.contains(&s)) { w.clone() } else { format!("warning: {w}") };
        it.warn_once(&format!("archive:{m}"), &m);
    }
}

// ------------------------------------------------------------ tables

fn rows_table(rows: &[Row]) -> R<Value> {
    let t = Table::from_columns(vec![
        ("member".into(), Column::Str(rows.iter().map(|r| r.member.clone()).collect())),
        ("dest".into(), Column::Str(rows.iter().map(|r| r.dest.clone()).collect())),
        ("status".into(), Column::Str(rows.iter().map(|r| r.status.clone()).collect())),
        ("reason".into(), Column::Str(rows.iter().map(|r| r.reason.clone()).collect())),
        ("size".into(), Column::Num(rows.iter().map(|r| r.size.map_or(f64::NAN, |s| s as f64)).collect())),
    ])
    .map_err(|m| crate::EvalError { msg: m })?;
    Ok(Value::Table(Arc::new(t)))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn entries_table(es: &[Entry]) -> R<Value> {
    let num = |f: &dyn Fn(&Entry) -> Option<f64>| Column::Num(es.iter().map(|x| f(x).unwrap_or(f64::NAN)).collect());
    let t = Table::from_columns(vec![
        ("name".into(), Column::Str(es.iter().map(|x| x.name.clone()).collect())),
        ("kind".into(), Column::Str(es.iter().map(|x| x.kind.label().to_string()).collect())),
        ("size".into(), num(&|x| x.size.map(|s| s as f64))),
        ("csize".into(), num(&|x| x.csize.map(|s| s as f64))),
        ("mtime".into(), num(&|x| x.mtime)),
        ("crc".into(), Column::Str(es.iter().map(|x| x.crc.map_or(String::new(), |c| format!("{c:08x}"))).collect())),
        ("attrs".into(), Column::Str(es.iter().map(|x| x.mode.map_or(String::new(), |m| format!("{:04o}", m & 0o7777))).collect())),
        (
            "raw_name".into(),
            Column::Str(
                es.iter()
                    .map(|x| if x.raw_name == x.name.as_bytes() { String::new() } else { hex(&x.raw_name) })
                    .collect(),
            ),
        ),
        ("method".into(), Column::Str(es.iter().map(|x| x.method.clone()).collect())),
        ("encrypted".into(), Column::Num(es.iter().map(|x| if x.encrypted { 1.0 } else { 0.0 }).collect())),
    ])
    .map_err(|m| crate::EvalError { msg: m })?;
    Ok(Value::Table(Arc::new(t)))
}

// ------------------------------------------------------------ selection

enum Pick {
    Globs(Vec<String>),
    Func(Arc<crate::FuncValue>),
}

fn pick_of(v: &Value, key: &str, f: &str) -> R<Pick> {
    match v {
        Value::Str(s) => Ok(Pick::Globs(vec![s.to_string()])),
        Value::Func(fv) => Ok(Pick::Func(fv.clone())),
        Value::List(items) => {
            let mut g = Vec::new();
            for x in items.iter() {
                match x {
                    Value::Str(s) => g.push(s.to_string()),
                    other => return e(format!("{f}: {key}= list holds a {}, expected names or patterns (strings)", other.type_name())),
                }
            }
            Ok(Pick::Globs(g))
        }
        other => e(format!(
            "{f}: {key}= expects a name pattern like \"*.csv\", a list of them, or a function (name) -> true/false; found {}",
            other.type_name()
        )),
    }
}

fn picks(style: &[(String, Value)], f: &str) -> R<Vec<Pick>> {
    let mut out = Vec::new();
    for key in ["filter", "only"] {
        if let Some((_, v)) = style_entry(style, key) {
            out.push(pick_of(v, key, f)?);
        }
    }
    Ok(out)
}

fn run_pick(it: &mut Interp, p: &Pick, name: &str, f: &str) -> R<bool> {
    match p {
        Pick::Globs(gs) => {
            let n = name.trim_end_matches('/');
            Ok(gs.iter().any(|g| g == n || qu_archive::glob_match(g, n)))
        }
        Pick::Func(fv) => match it.call_func_value(fv, vec![Value::Str(name.to_string().into())])? {
            Value::Bool(b) => Ok(b),
            other => e(format!("{f}: the filter function must return true or false for \"{name}\", it returned a {}", other.type_name())),
        },
    }
}

// ------------------------------------------------------------ sources

fn as_paths(v: &Value, f: &str) -> R<Vec<String>> {
    match v {
        Value::Str(s) => Ok(vec![s.to_string()]),
        Value::List(items) => items
            .iter()
            .map(|x| match x {
                Value::Str(s) => Ok(s.to_string()),
                o => e(format!("{f}: the sources list holds a {}, expected file or folder paths (strings)", o.type_name())),
            })
            .collect(),
        o => e(format!("{f}: sources must be a path, or a list of paths (for example from glob(...)); found {}", o.type_name())),
    }
}

fn data_specs(style: &[(String, Value)], f: &str) -> R<Vec<SourceSpec>> {
    let mut out = Vec::new();
    let Some((_, v)) = style_entry(style, "data") else { return Ok(out) };
    let Some(pairs) = v.pair_slice() else {
        return e(format!("{f}: data= expects a dict or record of member name -> text or bytes, found {}", v.type_name()));
    };
    for (k, val) in pairs {
        let bytes = match val {
            Value::Str(s) => s.as_bytes().to_vec(),
            Value::Vec(_) => crate::bytes_arg(std::slice::from_ref(val), 0).map_err(|er| crate::EvalError { msg: format!("{f}: data member \"{k}\": {}", er.msg) })?,
            o => return e(format!("{f}: data member \"{k}\" is a {}; use text, or a byte vector (values 0..255)", o.type_name())),
        };
        out.push(SourceSpec::Data { name: k.clone(), bytes });
    }
    Ok(out)
}

fn source_specs(args: &[Value], style: &[(String, Value)], f: &str) -> R<Vec<SourceSpec>> {
    let mut specs = Vec::new();
    if let Some(v) = args.get(1) {
        crate::mark_arg_read(1);
        for p in as_paths(v, f)? {
            specs.push(SourceSpec::Path { path: crate::qfs::path(&p), shown: p });
        }
    }
    specs.extend(data_specs(style, f)?);
    if specs.is_empty() {
        return e(format!("{f}: nothing to store; give files or folders as the second argument, or data={{\"name.txt\": \"text\"}}"));
    }
    Ok(specs)
}

fn write_opts(it: &Interp, style: &[(String, Value)], f: &str) -> R<WriteOpts> {
    let d = &it.archive_defaults;
    Ok(WriteOpts {
        format: opt_str(style, "format", f)?,
        level: opt_level(style, f, d)?,
        overwrite: opt_bool(style, "overwrite", f)?.or(d.overwrite).unwrap_or(false),
        base: opt_str(style, "base", f)?.map(|b| crate::qfs::path(&b)),
    })
}

// ------------------------------------------------------------ entry point

pub fn call(it: &mut Interp, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    match f {
        "extract" => do_extract(it, args, style),
        "archive" => {
            let p = str_arg(args, 0)?;
            let wo = write_opts(it, style, f)?;
            let specs = source_specs(args, style, f)?;
            let dest = crate::qfs::path(p.as_str());
            let mut warns = Vec::new();
            let rows = qu_archive::create(&dest, p.as_str(), &specs, &wo, &mut warns).map_err(|m| pre(f, m))?;
            emit_warnings(it, &warns);
            rows_table(&rows)
        }
        "append_entry" => {
            let mut ar = open_archive(it, args, style, f)?;
            let wo = write_opts(it, style, f)?;
            let specs = source_specs(args, style, f)?;
            let mut warns = Vec::new();
            let rows = qu_archive::append(&mut ar, &specs, &wo, &mut warns).map_err(|m| pre(f, m))?;
            warns.extend(ar.warnings.clone());
            emit_warnings(it, &warns);
            rows_table(&rows)
        }
        "list_archive" => {
            let mut ar = open_archive(it, args, style, f)?;
            let es = ar.entries().map_err(|m| pre(f, ar.finish_err(m)))?;
            let ws = ar.warnings.clone();
            emit_warnings(it, &ws);
            entries_table(&es)
        }
        "verify_archive" => {
            let mut ar = open_archive(it, args, style, f)?;
            let res = qu_archive::verify(&mut ar).map_err(|m| pre(f, m))?;
            let ws = ar.warnings.clone();
            emit_warnings(it, &ws);
            let t = Table::from_columns(vec![
                ("member".into(), Column::Str(res.iter().map(|r| r.0.clone()).collect())),
                ("status".into(), Column::Str(res.iter().map(|r| r.1.clone()).collect())),
                ("detail".into(), Column::Str(res.iter().map(|r| r.2.clone()).collect())),
                ("size".into(), Column::Num(res.iter().map(|r| r.3.map_or(f64::NAN, |s| s as f64)).collect())),
            ])
            .map_err(|m| crate::EvalError { msg: m })?;
            Ok(Value::Table(Arc::new(t)))
        }
        "read_entry" => do_read_entry(it, args, style),
        "gzip" | "gunzip" | "compress_bytes" | "decompress_bytes" => do_bytes(it, f, args, style),
        "archive_defaults" => do_defaults(it, args, style),
        _ => e(format!("{f}: not an archive builtin")),
    }
}

fn do_extract(it: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "extract";
    let mut ar = open_archive(it, args, style, f)?;
    let dest_s = match args.get(1) {
        Some(Value::Str(s)) => {
            crate::mark_arg_read(1);
            s.to_string()
        }
        Some(o) => return e(format!("extract: the destination must be a folder path (string), found {}", o.type_name())),
        None => {
            return e("extract: say where to unpack: extract(\"data.zip\", \"out/\"). It never unpacks into the current folder by default, \
                 because an archive can hold thousands of files");
        }
    };
    let d = it.archive_defaults.clone();
    let eo = ExtractOpts {
        overwrite: opt_bool(style, "overwrite", f)?.or(d.overwrite).unwrap_or(false),
        dry_run: opt_bool(style, "dry_run", f)?.unwrap_or(false),
        preserve_times: opt_bool(style, "preserve_times", f)?.or(d.preserve_times).unwrap_or(false),
        preserve_perms: opt_bool(style, "preserve_perms", f)?.or(d.preserve_perms).unwrap_or(false),
        allow_symlinks: opt_bool(style, "allow_symlinks", f)?.or(d.allow_symlinks).unwrap_or(false),
        max_ratio: opt_num(style, "max_ratio", f)?.or(d.max_ratio).unwrap_or(0.0),
    };
    let _verify = opt_bool(style, "verify_checksum", f)?;
    if _verify == Some(false) {
        return e("extract: verify_checksum=false is not supported: checksums are always verified (a member that fails is an error naming it). \
             Remove the option; if an archive has a known-bad member, read the good ones with read_entry");
    }
    let progress = match style_entry(style, "progress") {
        None => None,
        Some((_, Value::Func(fv))) => Some(fv.clone()),
        Some((_, o)) => return e(format!("extract: progress= expects a function (done, total, member, status), found {}", o.type_name())),
    };
    let ps = picks(style, f)?;
    let dest = crate::qfs::path(&dest_s);
    let mut cb_err: Option<crate::EvalError> = None;
    let res = qu_archive::extract(&mut ar, &dest, &dest_s, &eo, &mut |c: Cb| -> Result<bool, String> {
        match c {
            Cb::Filter(en) => {
                for p in &ps {
                    match run_pick(it, p, &en.name, f) {
                        Ok(true) => {}
                        Ok(false) => return Ok(false),
                        Err(er) => {
                            cb_err = Some(er);
                            return Err("filter failed".into());
                        }
                    }
                }
                Ok(true)
            }
            Cb::Progress { done, total, member, status } => {
                if let Some(fv) = &progress {
                    let argv = vec![
                        Value::Num(done as f64),
                        Value::Num(total as f64),
                        Value::Str(member.to_string().into()),
                        Value::Str(status.to_string().into()),
                    ];
                    if let Err(er) = it.call_func_value(fv, argv) {
                        cb_err = Some(er);
                        return Err("progress failed".into());
                    }
                }
                Ok(true)
            }
        }
    });
    if let Some(er) = cb_err {
        return Err(er);
    }
    let ws = ar.warnings.clone();
    emit_warnings(it, &ws);
    let rows = res.map_err(|m| pre(f, m))?;
    rows_table(&rows)
}

fn do_read_entry(it: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "read_entry";
    let mut ar = open_archive(it, args, style, f)?;
    let member = match args.get(1) {
        Some(Value::Str(s)) => {
            crate::mark_arg_read(1);
            Some(s.to_string())
        }
        Some(o) => return e(format!("read_entry: the member name must be a string, found {}", o.type_name())),
        None => None,
    };
    let as_ = opt_str(style, "as", f)?.unwrap_or_else(|| "bytes".into());
    let text_enc = opt_str(style, "text_encoding", f)?;
    let (ent, bytes) = ar.read_member(member.as_deref()).map_err(|m| pre(f, m))?;
    let ws = ar.warnings.clone();
    emit_warnings(it, &ws);
    let lower = as_.to_ascii_lowercase();
    match lower.as_str() {
        "bytes" => Ok(Value::Vec(Arc::new(bytes.iter().map(|b| *b as f64).collect()))),
        "text" | "string" | "str" => {
            let enc = match text_enc {
                Some(n) => Some(crate::text_file_ops::parse_encoding(&n).map_err(|m| pre(f, m))?),
                None => None,
            };
            crate::text_file_ops::decode(&bytes, enc, crate::text_file_ops::replaces(f, style)?)
                .map(|s| Value::Str(s.into()))
                // here `encoding=` is that of the names in the archive
                .map_err(|m| pre(f, format!("member \"{}\": {}; or take as=\"bytes\"", ent.name, m.replace("the file", "it").replace(" encoding=", " text_encoding="))))
        }
        other => {
            let (w, kind) = match other {
                "uint8" => (1usize, 'u'),
                "int8" => (1, 'i'),
                "uint16" => (2, 'u'),
                "int16" => (2, 'i'),
                "uint32" => (4, 'u'),
                "int32" => (4, 'i'),
                "float32" | "single" => (4, 'f'),
                "float64" | "double" => (8, 'f'),
                _ => {
                    return e(format!(
                        "read_entry: as=\"{as_}\" is not one I know -- use \"bytes\", \"text\", or a little-endian array type: \
                         uint8, int8, uint16, int16, uint32, int32, float32, float64 (raw numbers with no header)"
                    ))
                }
            };
            if bytes.len() % w != 0 {
                return e(format!(
                    "read_entry: member \"{}\" holds {} bytes, which is not a whole number of {as_} values ({w} bytes each); \
                     it is not a plain {as_} array, or has a header -- read it as bytes and slice",
                    ent.name,
                    bytes.len()
                ));
            }
            let v: Vec<f64> = bytes
                .chunks(w)
                .map(|c| match (kind, w) {
                    ('u', 1) => c[0] as f64,
                    ('i', 1) => c[0] as i8 as f64,
                    ('u', 2) => u16::from_le_bytes([c[0], c[1]]) as f64,
                    ('i', 2) => i16::from_le_bytes([c[0], c[1]]) as f64,
                    ('u', 4) => u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
                    ('i', 4) => i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
                    ('f', 4) => f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
                    _ => f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]),
                })
                .collect();
            Ok(Value::Vec(Arc::new(v)))
        }
    }
}

// ------------------------------------------------------------ bytes

fn codec_of(name: &str, f: &str) -> R<Codec> {
    Codec::from_name(name).ok_or_else(|| crate::EvalError {
        msg: format!("{f}: \"{name}\" is not a compression format I know -- use one of: {}", qu_archive::codec::CODEC_NAMES),
    })
}

fn do_bytes(it: &mut Interp, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let d = it.archive_defaults.clone();
    let file = opt_str(style, "file", f)?;
    let out = opt_str(style, "out", f)?;
    let overwrite = opt_bool(style, "overwrite", f)?.or(d.overwrite).unwrap_or(false);
    let max = opt_num(style, "max_uncompressed_bytes", f)?.map(|n| n as u64).or(d.max_bytes).unwrap_or(1 << 30);
    let as_ = opt_str(style, "as", f)?;
    let level = opt_level(style, f, &d)?;
    let compressing = matches!(f, "gzip" | "compress_bytes");
    // The format: fixed by the name, or the second argument / format=.
    let fmt_pos = match args.get(1) {
        Some(Value::Str(s)) => {
            crate::mark_arg_read(1);
            Some(s.to_string())
        }
        Some(o) => return e(format!("{f}: the format must be a string like \"zstd\", found {}", o.type_name())),
        None => None,
    };
    let fmt_kw = opt_str(style, "format", f)?;
    if matches!(f, "gzip" | "gunzip") && (fmt_pos.is_some() || fmt_kw.is_some()) {
        return e(format!("{f}: {f} is always gzip; for another format use compress_bytes / decompress_bytes (format is their second argument)"));
    }
    if fmt_pos.is_some() && fmt_kw.is_some() {
        return e(format!("{f}: give the format once, either as the second argument or as format="));
    }
    let format = match f {
        "gzip" | "gunzip" => Some("gzip".to_string()),
        "compress_bytes" => match fmt_pos.or(fmt_kw) {
            Some(s) => Some(s),
            None => {
                return e(format!(
                    "compress_bytes: say which format: compress_bytes(x, \"zstd\") -- one of: {}",
                    qu_archive::codec::CODEC_NAMES
                ))
            }
        },
        _ => fmt_pos.or(fmt_kw),
    };
    // The input.
    let (input, in_path): (Vec<u8>, Option<String>) = match &file {
        Some(p) => {
            if args.first().is_some() {
                return e(format!("{f}: give either the data as the first argument or file=\"path\", not both"));
            }
            let b = crate::qfs::read(p).map_err(|er| crate::EvalError { msg: format!("{f}: could not read `{p}`: {er}") })?;
            (b, Some(p.clone()))
        }
        None => {
            if args.is_empty() {
                return e(format!("{f}: give the data (text or a byte vector) as the first argument, or file=\"path\""));
            }
            (crate::bytes_arg(args, 0).map_err(|er| crate::EvalError { msg: format!("{f}: {}", er.msg) })?, None)
        }
    };
    let result: Vec<u8>;
    let used: Codec;
    if compressing {
        used = codec_of(&format.clone().unwrap_or_default(), f)?;
        result = qu_archive::codec::compress_bytes(used, &input, level).map_err(|m| pre(f, m))?;
    } else {
        let sniff = Codec::from_magic(&input);
        used = match (&format, sniff) {
            (Some(n), Some(s)) => {
                let want = codec_of(n, f)?;
                if want != s {
                    return e(format!("{f}: the data is a {} stream, not {}; use the matching function or format", s.long_name(), want.name()));
                }
                want
            }
            (Some(n), None) => {
                let want = codec_of(n, f)?;
                if want != Codec::Brotli {
                    let head: Vec<String> = input.iter().take(4).map(|b| format!("{b:02x}")).collect();
                    return e(format!(
                        "{f}: the data does not start like a {} stream (first bytes {}); it is plain, damaged, or another format",
                        want.name(),
                        head.join(" ")
                    ));
                }
                want
            }
            (None, Some(s)) => s,
            (None, None) => {
                return e(format!(
                    "{f}: cannot tell the format from the data (gzip, bzip2, xz and zstd are recognised by their first bytes; brotli is not). \
                     Name it: decompress_bytes(x, \"brotli\")"
                ))
            }
        };
        result = qu_archive::codec::decompress_bytes(used, &input, max).map_err(|m| pre(f, m))?;
    }
    // Output: bytes/text value, or a file.
    if file.is_some() || out.is_some() {
        let dest = match (&out, &in_path) {
            (Some(o), _) => o.clone(),
            (None, Some(p)) => {
                if compressing {
                    format!("{p}.{}", used.ext())
                } else {
                    match qu_archive::strip_one_suffix(p) {
                        Some((n, _)) => n,
                        None => format!("{p}.out"),
                    }
                }
            }
            (None, None) => unreachable!(),
        };
        if it.sandboxed {
            return e(format!("sandbox: '{f}' writing `{dest}` is disabled in sandboxed execution"));
        }
        if it.dry_run {
            eprintln!("dry-run: skipped {f}(... out=\"{dest}\")");
            return Ok(Value::Nothing);
        }
        if crate::qfs::exists(&dest) && !overwrite {
            return e(format!("{f}: `{dest}` already exists and nothing is overwritten silently; pass overwrite=true or choose another out="));
        }
        crate::qfs::write(&dest, &result).map_err(|er| crate::EvalError { msg: format!("{f}: could not write `{dest}`: {er}") })?;
        return Ok(Value::Str(dest.into()));
    }
    match as_.as_deref() {
        None | Some("bytes") => Ok(Value::Vec(Arc::new(result.iter().map(|b| *b as f64).collect()))),
        Some("text") if !compressing => crate::text_file_ops::decode(&result, None, false)
            .map(|s| Value::Str(s.into()))
            .map_err(|m| pre(f, format!("the decompressed data is not UTF-8 text ({m}); use as=\"bytes\""))),
        Some(o) => e(format!("{f}: as=\"{o}\" is not valid here -- use \"bytes\"{}", if compressing { "" } else { " or \"text\"" })),
    }
}

// ------------------------------------------------------------ defaults

fn do_defaults(it: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "archive_defaults";
    if !args.is_empty() {
        crate::mark_arg_read(0);
        return e("archive_defaults: takes named options only, for example archive_defaults(level=9, max_uncompressed_bytes=4e9); archive_defaults() shows the current ones; archive_defaults(reset=true) clears them");
    }
    if opt_bool(style, "reset", f)? == Some(true) {
        it.archive_defaults = Defaults::default();
    }
    let mut d = it.archive_defaults.clone();
    if let Some((_, v)) = style_entry(style, "level") {
        d.level = match v {
            Value::Num(n) if n.fract() == 0.0 => Some(*n as i32),
            _ => return e("archive_defaults: level= expects a whole number"),
        };
    }
    if let Some(n) = opt_num(style, "max_uncompressed_bytes", f)? {
        d.max_bytes = Some(n as u64);
    }
    if let Some(n) = opt_num(style, "max_members", f)? {
        d.max_members = Some(n as usize);
    }
    if let Some(n) = opt_num(style, "max_ratio", f)? {
        d.max_ratio = Some(n);
    }
    if let Some(b) = opt_bool(style, "overwrite", f)? {
        d.overwrite = Some(b);
    }
    if let Some(b) = opt_bool(style, "preserve_times", f)? {
        d.preserve_times = Some(b);
    }
    if let Some(b) = opt_bool(style, "preserve_perms", f)? {
        d.preserve_perms = Some(b);
    }
    if let Some(b) = opt_bool(style, "allow_symlinks", f)? {
        d.allow_symlinks = Some(b);
    }
    if let Some(s) = opt_str(style, "encoding", f)? {
        d.encoding = Some(s);
    }
    it.archive_defaults = d.clone();
    let num = |o: Option<f64>| o.map_or(Value::Nothing, Value::Num);
    let bl = |o: Option<bool>| o.map_or(Value::Nothing, Value::Bool);
    Ok(Value::Record(Arc::new(vec![
        ("level".into(), num(d.level.map(|x| x as f64))),
        ("max_uncompressed_bytes".into(), num(Some(d.max_bytes.unwrap_or(1 << 30) as f64))),
        ("max_members".into(), num(Some(d.max_members.unwrap_or(10_000) as f64))),
        ("max_ratio".into(), num(d.max_ratio)),
        ("overwrite".into(), bl(d.overwrite)),
        ("preserve_times".into(), bl(d.preserve_times)),
        ("preserve_perms".into(), bl(d.preserve_perms)),
        ("allow_symlinks".into(), bl(d.allow_symlinks)),
        ("encoding".into(), d.encoding.clone().map_or(Value::Nothing, |s| Value::Str(s.into()))),
    ])))
}

#[allow(dead_code)]
fn _kinds(_: EntryKind, _: PathBuf) {}
