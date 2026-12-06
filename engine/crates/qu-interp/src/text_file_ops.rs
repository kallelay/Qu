//! Plain-text files with an explicit encoding (v0.4.24): the `encoding=` and
//! `errors=` options of `read_all_text` / `write_text` / `append_text` /
//! `append_all`, plus `write_atomic` and `splitlines`.
//!
//! WHY. Before this, `read_all_text` decoded every file as UTF-8 with
//! invalid bytes replaced by U+FFFD and said nothing: a Latin-1 file came
//! back with replacement characters, a UTF-8 BOM stayed in the text as
//! U+FEFF (breaking CSV header matching and `starts_with`), and a UTF-16
//! file came back as garbage. Silent corruption is the worst way to fail,
//! so the default is now: detect a BOM, decode strictly, and on bad bytes
//! stop with an error that names the byte and says what to try.
//!
//! The common case stays one line (`read_all_text(path)`); the hard cases
//! are named options on the same functions, with the value as a plain
//! string: `encoding="latin-1"`, `errors="replace"`.
//!
//! Encodings: `utf-8`, `utf-8-sig`, `utf-16le`, `utf-16be`, `utf-16`
//! (BOM decides on read, little-endian with a BOM on write), `latin-1`.
//! Spelling is case-insensitive and `_` equals `-` (`utf8`, `latin1`,
//! `iso-8859-1` are accepted).

use crate::{e, str_arg, style_entry, EvalError, Value, R};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoding {
    Utf8,
    Utf8Sig,
    Utf16,
    Utf16Le,
    Utf16Be,
    Latin1,
}

pub const ENCODING_NAMES: &str = "utf-8, utf-8-sig, utf-16le, utf-16be, utf-16, latin-1";

/// Spelling of an encoding name; `Err` carries the message, without a
/// function-name prefix.
pub fn parse_encoding(name: &str) -> Result<Encoding, String> {
    let n = name.trim().to_ascii_lowercase().replace('_', "-");
    Ok(match n.as_str() {
        "utf-8" | "utf8" => Encoding::Utf8,
        "utf-8-sig" | "utf8-sig" => Encoding::Utf8Sig,
        "utf-16" | "utf16" => Encoding::Utf16,
        "utf-16le" | "utf16le" | "utf-16-le" => Encoding::Utf16Le,
        "utf-16be" | "utf16be" | "utf-16-be" => Encoding::Utf16Be,
        "latin-1" | "latin1" | "iso-8859-1" | "iso8859-1" => Encoding::Latin1,
        _ => {
            return Err(format!(
                "encoding=\"{name}\" is not one I know -- use one of: {ENCODING_NAMES}"
            ))
        }
    })
}

/// The BOM bytes an encoding writes at the start of a NEW file.
fn bom_of(enc: Encoding) -> &'static [u8] {
    match enc {
        Encoding::Utf8Sig => &[0xEF, 0xBB, 0xBF],
        Encoding::Utf16 => &[0xFF, 0xFE],
        _ => &[],
    }
}

/// Decode `bytes`. `enc = None` is the default: a UTF-8 or UTF-16 BOM is
/// honoured and removed, otherwise UTF-8. `replace` substitutes U+FFFD (or
/// `?`-free: U+FFFD) for undecodable input instead of failing.
pub fn decode(bytes: &[u8], enc: Option<Encoding>, replace: bool) -> Result<String, String> {
    let (enc, skip) = match enc {
        None => {
            if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                (Encoding::Utf8, 3)
            } else if bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) {
                return Err("the file starts with a UTF-32 byte-order mark, which is not supported -- convert it to UTF-8 first".into());
            } else if bytes.starts_with(&[0xFF, 0xFE]) {
                (Encoding::Utf16Le, 2)
            } else if bytes.starts_with(&[0xFE, 0xFF]) {
                (Encoding::Utf16Be, 2)
            } else {
                (Encoding::Utf8, 0)
            }
        }
        Some(Encoding::Utf8Sig) => {
            (Encoding::Utf8, if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 })
        }
        Some(Encoding::Utf16) => {
            if bytes.starts_with(&[0xFF, 0xFE]) {
                (Encoding::Utf16Le, 2)
            } else if bytes.starts_with(&[0xFE, 0xFF]) {
                (Encoding::Utf16Be, 2)
            } else {
                return Err("encoding=\"utf-16\" needs a byte-order mark at the start of the file and this file has none -- say which byte order it uses: encoding=\"utf-16le\" or \"utf-16be\"".into());
            }
        }
        Some(other) => (other, 0),
    };
    let body = &bytes[skip..];
    match enc {
        Encoding::Utf8 | Encoding::Utf8Sig => match std::str::from_utf8(body) {
            Ok(s) => Ok(s.to_string()),
            Err(_) if replace => Ok(String::from_utf8_lossy(body).into_owned()),
            Err(err) => {
                let at = skip + err.valid_up_to();
                Err(format!(
                    "the file is not valid UTF-8 (byte 0x{:02X} at offset {at}). If it is Latin-1 / Windows text read it with encoding=\"latin-1\"; \
                     to substitute U+FFFD for bad bytes and carry on, pass errors=\"replace\"",
                    bytes[at]
                ))
            }
        },
        Encoding::Latin1 => Ok(body.iter().map(|&b| b as char).collect()),
        Encoding::Utf16 | Encoding::Utf16Le | Encoding::Utf16Be => {
            let be = enc == Encoding::Utf16Be;
            let mut units: Vec<u16> = body
                .chunks_exact(2)
                .map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })
                .collect();
            let odd = body.len() % 2 == 1;
            if odd && !replace {
                return Err(format!(
                    "the file has an odd number of bytes ({}) so it is not UTF-16 text -- check the encoding, or pass errors=\"replace\" to drop the stray byte",
                    bytes.len()
                ));
            }
            let mut out = String::with_capacity(units.len());
            for (i, r) in char::decode_utf16(units.drain(..)).enumerate() {
                match r {
                    Ok(c) => out.push(c),
                    Err(_) if replace => out.push('\u{FFFD}'),
                    Err(_) => {
                        return Err(format!(
                            "the file has an unpaired UTF-16 surrogate near code unit {i} -- check the encoding, or pass errors=\"replace\""
                        ))
                    }
                }
            }
            Ok(out)
        }
    }
}

/// Encode `s` (no BOM; see [`bom_of`]).
pub fn encode_payload(s: &str, enc: Encoding, replace: bool) -> Result<Vec<u8>, String> {
    match enc {
        Encoding::Utf8 | Encoding::Utf8Sig => Ok(s.as_bytes().to_vec()),
        Encoding::Utf16 | Encoding::Utf16Le => Ok(s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()),
        Encoding::Utf16Be => Ok(s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()),
        Encoding::Latin1 => {
            let mut out = Vec::with_capacity(s.len());
            for (i, c) in s.chars().enumerate() {
                let n = c as u32;
                if n <= 0xFF {
                    out.push(n as u8);
                } else if replace {
                    out.push(b'?');
                } else {
                    return Err(format!(
                        "character U+{n:04X} ({c}) at position {i} cannot be written as latin-1 -- use encoding=\"utf-8\", or errors=\"replace\" to write `?` instead"
                    ));
                }
            }
            Ok(out)
        }
    }
}

/// `encoding=` / `errors=` of one call. `encoding` is `None` when the call
/// gave none.
pub struct TextOpts {
    pub encoding: Option<Encoding>,
    pub replace: bool,
}

pub fn text_opts(f: &str, style: &[(String, Value)]) -> R<TextOpts> {
    let encoding = match style_entry(style, "encoding") {
        None => None,
        Some((_, Value::Str(s))) => Some(parse_encoding(s).map_err(|m| EvalError { msg: format!("{f}: {m}") })?),
        Some((_, other)) => {
            return e(format!(
                "{f}: encoding= must be a string such as \"utf-8\" or \"latin-1\", found {}",
                other.type_name()
            ))
        }
    };
    let replace = match style_entry(style, "errors") {
        None => false,
        Some((_, Value::Str(s))) => match s.as_str() {
            "strict" => false,
            "replace" => true,
            other => return e(format!("{f}: errors=\"{other}\" is not one I know -- use \"strict\" (the default) or \"replace\"")),
        },
        Some((_, other)) => {
            return e(format!(
                "{f}: errors= must be the string \"strict\" or \"replace\", found {}",
                other.type_name()
            ))
        }
    };
    Ok(TextOpts { encoding, replace })
}

/// `read_all_text(path, [encoding=], [errors=])`.
pub fn read_text(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let path = str_arg(args, 0)?;
    let o = text_opts("read_all_text", style)?;
    let bytes = crate::qfs::read_auto(path.as_str()).map_err(|err| EvalError {
        msg: format!("read_all_text: could not read `{path}`: {err}"),
    })?;
    decode(&bytes, o.encoding, o.replace)
        .map(|s| Value::Str(s.into()))
        .map_err(|m| EvalError { msg: format!("read_all_text: `{path}`: {m}") })
}

/// The bytes `write_text`/`append_*`/`write_atomic` put on disk. `new_file`
/// says whether a BOM-carrying encoding should start with its BOM (a file
/// being created or replaced) or not (continuing an existing file).
fn payload(f: &str, body: &str, o: &TextOpts, new_file: bool) -> R<Vec<u8>> {
    let enc = o.encoding.unwrap_or(Encoding::Utf8);
    let mut out = Vec::new();
    if new_file {
        out.extend_from_slice(bom_of(enc));
    }
    out.extend(encode_payload(body, enc, o.replace).map_err(|m| EvalError { msg: format!("{f}: {m}") })?);
    Ok(out)
}

/// `write_text` / `append_text` / `append_all`: returns the number of bytes
/// written (BOM and encoding included). The sandbox check is the caller's.
pub fn write_or_append(f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let path = str_arg(args, 0)?;
    let body = str_arg(args, 1)?;
    let o = text_opts(f, style)?;
    let appending = f != "write_text";
    let new_file = if appending {
        crate::qfs::metadata(path.as_str()).map(|m| m.len() == 0).unwrap_or(true)
    } else {
        true
    };
    let bytes = payload(f, &body, &o, new_file)?;
    let res = if !appending {
        crate::qfs::write(path.as_str(), &bytes)
    } else {
        use std::io::Write as _;
        crate::qfs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path.as_str())
            .and_then(|mut h| h.write_all(&bytes))
    };
    match res {
        Ok(()) => Ok(Value::Num(bytes.len() as f64)),
        Err(err) => e(format!("{f}: could not write `{path}`: {err}")),
    }
}

/// `write_atomic(path, text, [encoding=], [errors=])`: the file is either
/// the old content or the new content, never a half-written mix. The text
/// goes to a temporary file in the SAME folder (so the final rename stays on
/// one filesystem) which then replaces `path`; if anything fails the
/// temporary file is removed and `path` is untouched.
pub fn write_atomic(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let f = "write_atomic";
    let path = str_arg(args, 0)?;
    let body = str_arg(args, 1)?;
    let o = text_opts(f, style)?;
    let bytes = payload(f, &body, &o, true)?;
    let target = crate::qfs::path(path.as_str());
    if target.is_dir() {
        return e(format!("{f}: `{path}` is a folder, not a file"));
    }
    let dir = match target.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => std::path::PathBuf::from("."),
    };
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| EvalError { msg: format!("{f}: `{path}` has no file name") })?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = dir.join(format!(".{name}.{}.{nanos}.tmp", std::process::id()));
    let result = (|| -> std::io::Result<()> {
        use std::io::Write as _;
        let mut h = crate::qfs::file_create(&tmp)?;
        h.write_all(&bytes)?;
        h.sync_all()?;
        drop(h);
        crate::qfs::rename(&tmp, &target)
    })();
    match result {
        Ok(()) => Ok(Value::Num(bytes.len() as f64)),
        Err(err) => {
            let _ = crate::qfs::remove_file(&tmp);
            e(format!("{f}: could not write `{path}`: {err} -- the existing file, if any, was left as it was"))
        }
    }
}

/// `splitlines(s, [keepends=false])`: lines of `s` split on `\n`, `\r\n` and
/// `\r`. A final line terminator does not make an extra empty line; `""`
/// has no lines.
pub fn splitlines_str(s: &str, keepends: bool) -> Vec<&str> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        let end_len = match b[i] {
            b'\n' => 1,
            b'\r' if i + 1 < b.len() && b[i + 1] == b'\n' => 2,
            b'\r' => 1,
            _ => 0,
        };
        if end_len == 0 {
            i += 1;
            continue;
        }
        out.push(if keepends { &s[start..i + end_len] } else { &s[start..i] });
        i += end_len;
        start = i;
    }
    if start < b.len() {
        out.push(&s[start..]);
    }
    out
}

pub fn splitlines(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let s = str_arg(args, 0)?;
    let keepends = match style_entry(style, "keepends") {
        None => false,
        Some((_, Value::Bool(b))) => *b,
        Some((_, other)) => {
            return e(format!("splitlines: keepends= must be true or false, found {}", other.type_name()))
        }
    };
    Ok(Value::List(Arc::new(
        splitlines_str(&s, keepends).into_iter().map(|l| Value::Str(l.to_string().into())).collect(),
    )))
}
