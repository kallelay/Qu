//! Archives and compressed files for Qu: zip, tar (plain, gzip, bzip2, xz,
//! zstd, brotli), 7z, and the five single-stream codecs, all in pure Rust.
//!
//! This crate knows nothing about the interpreter. `qu-interp`'s
//! `archive_ops.rs` turns script values into the plain Rust types here and
//! the results back into tables. Every path handed in is already translated
//! by `qfs::path`, which is how `/c/...` paths work.
//!
//! SAFETY IS THE POINT. Everything that can write to disk goes through
//! [`safe::safe_rel`] (zip-slip), the cumulative byte budget (bombs), the
//! duplicate-name check and the "never overwrite silently" rule, and every
//! failure names the member, the numbers and the remedy.

pub mod codec;
pub mod extract;
pub mod read;
pub mod safe;
pub mod write;

pub use codec::Codec;
pub use extract::{extract, Cb, ExtractOpts, Row};
pub use read::{Archive, Entry, EntryKind, ReadOpts};
pub use write::{append, create, verify, Source, SourceKind, SourceSpec, WriteOpts};

use std::io::Read;
use std::path::Path;

pub type Res<T> = Result<T, String>;

/// What a file is, once format detection has run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Zip,
    SevenZ,
    /// A tar stream, optionally wrapped in one compression codec.
    Tar(Option<Codec>),
    /// One file compressed with one codec (`notes.csv.gz`).
    Single(Codec),
}

impl Kind {
    pub fn label(&self) -> String {
        match self {
            Kind::Zip => "zip".into(),
            Kind::SevenZ => "7z".into(),
            Kind::Tar(None) => "tar".into(),
            Kind::Tar(Some(c)) => format!("tar.{}", c.ext()),
            Kind::Single(c) => c.name().into(),
        }
    }
}

/// The formats accepted by `format=`, for error messages.
pub const FORMAT_NAMES: &str = "zip, 7z, tar, tar.gz (tgz), tar.bz2 (tbz2), tar.xz (txz), tar.zst (tzst), \
tar.br, gzip (gz), bzip2 (bz2), xz, zstd (zst), brotli (br)";

/// `format=` spelling to a [`Kind`].
pub fn parse_format(name: &str) -> Res<Kind> {
    let n = name.trim().to_ascii_lowercase();
    let n = n.trim_start_matches('.');
    Ok(match n {
        "zip" => Kind::Zip,
        "7z" | "7zip" | "sevenz" => Kind::SevenZ,
        "tar" => Kind::Tar(None),
        "tar.gz" | "tgz" | "targz" => Kind::Tar(Some(Codec::Gzip)),
        "tar.bz2" | "tbz2" | "tbz" | "tarbz2" => Kind::Tar(Some(Codec::Bzip2)),
        "tar.xz" | "txz" | "tarxz" => Kind::Tar(Some(Codec::Xz)),
        "tar.zst" | "tzst" | "tarzst" | "tar.zstd" => Kind::Tar(Some(Codec::Zstd)),
        "tar.br" | "tarbr" => Kind::Tar(Some(Codec::Brotli)),
        other => match Codec::from_name(other) {
            Some(c) => Kind::Single(c),
            None => {
                return Err(format!(
                    "format=\"{name}\" is not one I know -- use one of: {FORMAT_NAMES}"
                ))
            }
        },
    })
}

/// What a file name's ending says it is (lower-cased compare).
pub fn kind_from_ext(path: &Path) -> Option<Kind> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    let ends = |s: &str| name.ends_with(s);
    Some(if ends(".zip") {
        Kind::Zip
    } else if ends(".7z") {
        Kind::SevenZ
    } else if ends(".tar.gz") || ends(".tgz") {
        Kind::Tar(Some(Codec::Gzip))
    } else if ends(".tar.bz2") || ends(".tbz2") || ends(".tbz") {
        Kind::Tar(Some(Codec::Bzip2))
    } else if ends(".tar.xz") || ends(".txz") {
        Kind::Tar(Some(Codec::Xz))
    } else if ends(".tar.zst") || ends(".tzst") {
        Kind::Tar(Some(Codec::Zstd))
    } else if ends(".tar.br") {
        Kind::Tar(Some(Codec::Brotli))
    } else if ends(".tar") {
        Kind::Tar(None)
    } else if let Some(c) = codec_of_ext(&name) {
        Kind::Single(c)
    } else {
        return None;
    })
}

/// The codec named by the LAST suffix of a file name (`.gz`, `.zst`, ...).
pub fn codec_of_ext(name_lower: &str) -> Option<Codec> {
    let ext = name_lower.rsplit_once('.')?.1;
    Codec::from_name(ext)
}

/// `a.csv.gz` -> (`a.csv`, Gzip); exactly ONE suffix is removed.
pub fn strip_one_suffix(name: &str) -> Option<(String, Codec)> {
    let lower = name.to_ascii_lowercase();
    let c = codec_of_ext(&lower)?;
    let cut = name.rfind('.')?;
    if cut == 0 {
        return None;
    }
    Some((name[..cut].to_string(), c))
}

fn magic_kind(head: &[u8]) -> Option<Kind> {
    if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") || head.starts_with(b"PK\x07\x08") {
        return Some(Kind::Zip);
    }
    if head.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        return Some(Kind::SevenZ);
    }
    if let Some(c) = Codec::from_magic(head) {
        return Some(Kind::Single(c));
    }
    if head.len() >= 262 && &head[257..262] == b"ustar" {
        return Some(Kind::Tar(None));
    }
    None
}

/// Decide what `path` is: `format=` first when given, else the magic bytes,
/// else the extension. The strings returned are warnings (a lying extension).
pub fn detect(path: &Path, format: Option<&str>) -> Res<(Kind, Vec<String>)> {
    let shown = path.display().to_string();
    if let Some(f) = format {
        return Ok((parse_format(f)?, Vec::new()));
    }
    let mut head = vec![0u8; 512];
    let n = {
        let mut f = std::fs::File::open(path).map_err(|e| format!("could not open `{shown}`: {e}"))?;
        let mut got = 0;
        while got < head.len() {
            match f.read(&mut head[got..]) {
                Ok(0) => break,
                Ok(k) => got += k,
                Err(e) => return Err(format!("could not read `{shown}`: {e}")),
            }
        }
        got
    };
    head.truncate(n);
    let by_ext = kind_from_ext(path);
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let mut warnings = Vec::new();
    if n == 0 {
        return Err(format!(
            "`{shown}` is empty (0 bytes), so it is not an archive; it was probably cut short while being written or downloaded"
        ));
    }
    match magic_kind(&head) {
        Some(Kind::Single(c)) => {
            // Compressed stream: a tar inside, or one file?
            let kind = if matches!(by_ext, Some(Kind::Tar(_))) {
                Kind::Tar(Some(c))
            } else if matches!(by_ext, Some(Kind::Single(_))) {
                Kind::Single(c)
            } else if sniff_tar_inside(path, c) {
                Kind::Tar(Some(c))
            } else {
                Kind::Single(c)
            };
            match by_ext {
                Some(Kind::Single(ec) | Kind::Tar(Some(ec))) if ec != c => warnings.push(format!(
                    "{fname} contains a {} stream, read as {}",
                    c.long_name(),
                    c.name()
                )),
                Some(Kind::Zip | Kind::SevenZ | Kind::Tar(None)) => warnings.push(format!(
                    "{fname} contains a {} stream, read as {}",
                    c.long_name(),
                    c.name()
                )),
                _ => {}
            }
            Ok((kind, warnings))
        }
        Some(k) => {
            if let Some(e) = by_ext {
                if e != k && !(matches!(e, Kind::Tar(_)) && matches!(k, Kind::Tar(_))) {
                    warnings.push(format!(
                        "{fname} is named like {} but its bytes are {}; read as {}",
                        e.label(),
                        k.label(),
                        k.label()
                    ));
                }
            }
            Ok((k, warnings))
        }
        None => match by_ext {
            Some(Kind::Single(Codec::Brotli)) => Ok((Kind::Single(Codec::Brotli), warnings)),
            Some(Kind::Tar(None)) => Ok((Kind::Tar(None), warnings)),
            Some(Kind::Tar(Some(Codec::Brotli))) => Ok((Kind::Tar(Some(Codec::Brotli)), warnings)),
            Some(e) => Err(format!(
                "`{shown}` is named like {} but its first bytes ({}) are not; it is damaged, cut short, or a different \
                 file type. If you know the format pass format=\"...\" (one of: {FORMAT_NAMES})",
                e.label(),
                hex_head(&head)
            )),
            None => Err(format!(
                "cannot tell what `{shown}` is: its first bytes ({}) match no known archive and its name has no \
                 recognised ending. Pass format=\"...\" (one of: {FORMAT_NAMES})",
                hex_head(&head)
            )),
        },
    }
}

fn hex_head(b: &[u8]) -> String {
    let n = b.len().min(8);
    let mut s = String::new();
    for (i, x) in b[..n].iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(&format!("{x:02x}"));
    }
    s
}

fn sniff_tar_inside(path: &Path, c: Codec) -> bool {
    let Ok(f) = std::fs::File::open(path) else { return false };
    let Ok(mut d) = codec::decoder(c, Box::new(std::io::BufReader::new(f))) else { return false };
    let mut head = vec![0u8; 512];
    let mut got = 0;
    while got < head.len() {
        match d.read(&mut head[got..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => got += k,
        }
    }
    got >= 262 && &head[257..262] == b"ustar"
}

/// Shell-style name pattern: `*` any run of characters except `/`, `**` any
/// run including `/`, `?` one character except `/`. A pattern with no `/`
/// is matched against the last path component, so `*.csv` finds `a/b/c.csv`.
pub fn glob_match(pattern: &str, name: &str) -> bool {
    let name = name.replace('\\', "/");
    let name = name.trim_end_matches('/');
    let target: &str = if pattern.contains('/') { name } else { name.rsplit('/').next().unwrap_or(name) };
    glob_rec(pattern.as_bytes(), target.as_bytes())
}

fn glob_rec(p: &[u8], s: &[u8]) -> bool {
    if p.is_empty() {
        return s.is_empty();
    }
    if p[0] == b'*' {
        let deep = p.len() > 1 && p[1] == b'*';
        let rest = if deep { &p[2..] } else { &p[1..] };
        for i in 0..=s.len() {
            if glob_rec(rest, &s[i..]) {
                return true;
            }
            if i < s.len() && s[i] == b'/' && !deep {
                break;
            }
        }
        return false;
    }
    if s.is_empty() {
        return false;
    }
    if p[0] == b'?' {
        return s[0] != b'/' && glob_rec(&p[1..], &s[1..]);
    }
    p[0] == s[0] && glob_rec(&p[1..], &s[1..])
}

/// `1073741824` -> `1,073,741,824`.
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Unix seconds from a civil date (UTC), for zip/tar timestamps.
pub fn unix_from_civil(y: i64, m: u32, d: u32, hh: u32, mm: u32, ss: u32) -> f64 {
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
    let yoe = y2 - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    (days * 86400 + hh as i64 * 3600 + mm as i64 * 60 + ss as i64) as f64
}

/// Civil date (UTC) from unix seconds.
pub fn civil_from_unix(t: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = t.div_euclid(86400);
    let rem = t.rem_euclid(86400);
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d, (rem / 3600) as u32, ((rem % 3600) / 60) as u32, (rem % 60) as u32)
}
