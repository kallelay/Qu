//! The five single-stream codecs: gzip, bzip2, xz, zstd, brotli.

use crate::Res;
use std::io::{self, Read, Write};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Codec {
    Gzip,
    Bzip2,
    Xz,
    Zstd,
    Brotli,
}

pub const CODEC_NAMES: &str = "gzip (gz), bzip2 (bz2), xz, zstd (zst), brotli (br)";

impl Codec {
    pub fn name(&self) -> &'static str {
        match self {
            Codec::Gzip => "gzip",
            Codec::Bzip2 => "bzip2",
            Codec::Xz => "xz",
            Codec::Zstd => "zstd",
            Codec::Brotli => "brotli",
        }
    }
    pub fn long_name(&self) -> &'static str {
        match self {
            Codec::Gzip => "gzip",
            Codec::Bzip2 => "bzip2",
            Codec::Xz => "xz",
            Codec::Zstd => "Zstandard",
            Codec::Brotli => "Brotli",
        }
    }
    /// The file-name suffix (without the dot).
    pub fn ext(&self) -> &'static str {
        match self {
            Codec::Gzip => "gz",
            Codec::Bzip2 => "bz2",
            Codec::Xz => "xz",
            Codec::Zstd => "zst",
            Codec::Brotli => "br",
        }
    }
    pub fn from_name(s: &str) -> Option<Codec> {
        Some(match s.trim().to_ascii_lowercase().trim_start_matches('.') {
            "gzip" | "gz" => Codec::Gzip,
            "bzip2" | "bz2" => Codec::Bzip2,
            "xz" => Codec::Xz,
            "zstd" | "zst" | "zstandard" => Codec::Zstd,
            "brotli" | "br" => Codec::Brotli,
            _ => return None,
        })
    }
    pub fn from_magic(h: &[u8]) -> Option<Codec> {
        if h.starts_with(&[0x1F, 0x8B]) {
            Some(Codec::Gzip)
        } else if h.starts_with(b"BZh") && h.len() >= 4 && (b'1'..=b'9').contains(&h[3]) {
            Some(Codec::Bzip2)
        } else if h.starts_with(&[0xFD, b'7', b'z', b'X', b'Z', 0x00]) {
            Some(Codec::Xz)
        } else if h.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
            Some(Codec::Zstd)
        } else {
            None
        }
    }
    /// Inclusive level range and default, as `(lo, hi, default)`.
    pub fn level_range(&self) -> (i32, i32, i32) {
        match self {
            Codec::Gzip => (0, 9, 6),
            Codec::Bzip2 => (1, 9, 6),
            Codec::Xz => (0, 9, 6),
            Codec::Zstd => (0, 1, 1),
            Codec::Brotli => (0, 11, 5),
        }
    }
}

/// Check a `level=` against a codec; `None` gives the default.
pub fn check_level(c: Codec, level: Option<i32>) -> Res<i32> {
    let (lo, hi, def) = c.level_range();
    match level {
        None => Ok(def),
        Some(l) if l >= lo && l <= hi => Ok(l),
        Some(l) => Err(if c == Codec::Zstd {
            format!(
                "level={l} is not available for zstd: this build writes zstd at one speed (about `zstd -1`), so level must be 0 (store) or 1, or omitted"
            )
        } else {
            format!("level={l} is outside {}'s range {lo}..{hi} (default {def})", c.name())
        }),
    }
}

/// Wrap `r` so reading yields the DEcompressed bytes.
pub fn decoder(c: Codec, r: Box<dyn Read>) -> io::Result<Box<dyn Read>> {
    Ok(match c {
        Codec::Gzip => Box::new(flate2::read::MultiGzDecoder::new(r)),
        Codec::Bzip2 => Box::new(bzip2::read::MultiBzDecoder::new(r)),
        Codec::Xz => Box::new(lzma_rust2::XzReader::new(r, true)),
        Codec::Zstd => Box::new(
            ruzstd::decoding::StreamingDecoder::new(r)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?,
        ),
        Codec::Brotli => Box::new(brotli::Decompressor::new(r, 65536)),
    })
}

/// Compress everything `src` yields into `dst`.
pub fn compress_stream(c: Codec, src: &mut dyn Read, dst: &mut dyn Write, level: Option<i32>) -> Res<()> {
    let lvl = check_level(c, level)?;
    let io_err = |e: io::Error| format!("{} compression failed: {e}", c.name());
    match c {
        Codec::Gzip => {
            let mut w = flate2::write::GzEncoder::new(dst, flate2::Compression::new(lvl as u32));
            io::copy(src, &mut w).map_err(io_err)?;
            w.finish().map_err(io_err)?;
        }
        Codec::Bzip2 => {
            let mut w = bzip2::write::BzEncoder::new(dst, bzip2::Compression::new(lvl as u32));
            io::copy(src, &mut w).map_err(io_err)?;
            w.finish().map_err(io_err)?;
        }
        Codec::Xz => {
            let mut w = lzma_rust2::XzWriter::new(dst, lzma_rust2::XzOptions::with_preset(lvl as u32))
                .map_err(io_err)?;
            io::copy(src, &mut w).map_err(io_err)?;
            w.finish().map_err(io_err)?;
        }
        Codec::Zstd => {
            let level = if lvl == 0 {
                ruzstd::encoding::CompressionLevel::Uncompressed
            } else {
                ruzstd::encoding::CompressionLevel::Fastest
            };
            ruzstd::encoding::compress(src, dst, level);
        }
        Codec::Brotli => {
            let mut w = brotli::CompressorWriter::new(dst, 65536, lvl as u32, 22);
            io::copy(src, &mut w).map_err(io_err)?;
            w.flush().map_err(io_err)?;
        }
    }
    Ok(())
}

/// Compress a byte slice.
pub fn compress_bytes(c: Codec, data: &[u8], level: Option<i32>) -> Res<Vec<u8>> {
    let mut out = Vec::new();
    let mut src = data;
    compress_stream(c, &mut src, &mut out, level)?;
    Ok(out)
}

/// Decompress a byte slice, refusing to produce more than `max` bytes.
pub fn decompress_bytes(c: Codec, data: &[u8], max: u64) -> Res<Vec<u8>> {
    let mut d = decoder(c, Box::new(io::Cursor::new(data.to_vec())))
        .map_err(|e| format!("not a valid {} stream: {e}", c.name()))?;
    let mut out = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = d.read(&mut buf).map_err(|e| {
            format!(
                "the {} data is damaged or cut short ({e}); {} bytes were read before it failed",
                c.name(),
                out.len()
            )
        })?;
        if n == 0 {
            break;
        }
        if out.len() as u64 + n as u64 > max {
            return Err(format!(
                "decompressing the {} data produced more than max_uncompressed_bytes = {} bytes and was stopped \
                 mid-stream; if the data is trusted, raise it (max_uncompressed_bytes=...)",
                c.name(),
                crate::thousands(max)
            ));
        }
        out.extend_from_slice(&buf[..n]);
    }
    Ok(out)
}
