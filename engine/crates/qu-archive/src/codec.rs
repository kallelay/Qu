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
        } else if h.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) || h.len() >= 4 && h[0] & 0xF0 == 0x50 && h[1..4] == [0x2A, 0x4D, 0x18] {
            // the second is a frame to skip, which pzstd begins with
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

type ZstdFrame = ruzstd::decoding::StreamingDecoder<Ahead, ruzstd::decoding::FrameDecoder>;

/// A reader that gives back the four bytes that were looked at.
struct Ahead {
    bytes: io::Cursor<Vec<u8>>,
    rest: Box<dyn Read>,
}

impl Read for Ahead {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.bytes.read(buf)? {
            0 => self.rest.read(buf),
            n => Ok(n),
        }
    }
}

/// A zstd file is one frame or several behind each other (`cat a.zst b.zst`,
/// `pzstd`), and `StreamingDecoder` ends after the first.
struct ZstdFrames {
    frame: Option<ZstdFrame>,
}

impl ZstdFrames {
    fn new(rest: Box<dyn Read>) -> io::Result<Self> {
        let frame = Self::next(Ahead { bytes: io::Cursor::default(), rest }, ruzstd::decoding::FrameDecoder::new())?;
        if frame.is_none() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "unexpected end: there is no zstd data"));
        }
        Ok(ZstdFrames { frame })
    }

    /// The frame that begins here, `None` at the end of the data.
    fn next(mut src: Ahead, decoder: ruzstd::decoding::FrameDecoder) -> io::Result<Option<ZstdFrame>> {
        let bad = |what: String| io::Error::new(io::ErrorKind::InvalidData, what);
        loop {
            let mut magic = Vec::with_capacity(4);
            (&mut src).take(4).read_to_end(&mut magic)?;
            if magic.is_empty() {
                return Ok(None);
            }
            // a frame with notes of a program, to be passed over
            if magic.len() == 4 && magic[0] & 0xF0 == 0x50 && magic[1..] == [0x2A, 0x4D, 0x18] {
                let mut length = [0; 4];
                src.read_exact(&mut length)?;
                let length = u64::from(u32::from_le_bytes(length));
                if io::copy(&mut (&mut src).take(length), &mut io::sink())? < length {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                continue;
            }
            if magic != [0x28, 0xB5, 0x2F, 0xFD] {
                return Err(bad("there is something that is not zstd where a frame should begin".into()));
            }
            src.bytes = io::Cursor::new(magic);
            return ZstdFrame::new_with_decoder(src, decoder).map(Some).map_err(|e| bad(e.to_string()));
        }
    }
}

impl Read for ZstdFrames {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while let Some(frame) = &mut self.frame {
            let n = frame.read(buf)?;
            if n > 0 || buf.is_empty() {
                return Ok(n);
            }
            let (kept, made) = (frame.decoder.get_checksum_from_data(), frame.decoder.get_calculated_checksum());
            if kept.is_some() && made.is_some() && kept != made {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "checksum mismatch in the zstd data"));
            }
            if let Some(done) = self.frame.take() {
                let (src, decoder) = done.into_parts();
                self.frame = Self::next(src, decoder)?;
            }
        }
        Ok(0)
    }
}

/// Wrap `r` so reading yields the DEcompressed bytes.
pub fn decoder(c: Codec, r: Box<dyn Read>) -> io::Result<Box<dyn Read>> {
    Ok(match c {
        Codec::Gzip => Box::new(flate2::read::MultiGzDecoder::new(r)),
        Codec::Bzip2 => Box::new(bzip2::read::MultiBzDecoder::new(r)),
        Codec::Xz => Box::new(lzma_rust2::XzReader::new(r, true)),
        Codec::Zstd => Box::new(ZstdFrames::new(r)?),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn unpack(data: &[u8]) -> Res<Vec<u8>> {
        decompress_bytes(Codec::Zstd, data, 1 << 30)
    }

    #[test]
    fn a_zstd_file_of_several_frames_is_read_to_its_end() {
        let first = vec![b'a'; 300_000];
        let (a, b) = (compress_bytes(Codec::Zstd, &first, None).unwrap(), compress_bytes(Codec::Zstd, b"the second", None).unwrap());
        let whole = [&first[..], b"the second"].concat();
        assert_eq!(unpack(&a).unwrap(), first);
        assert_eq!(unpack(&[&a[..], &b].concat()).unwrap(), whole);
        // a frame of a program's own notes, before, between and behind
        let note = [&[0x5A, 0x2A, 0x4D, 0x18, 3, 0, 0, 0][..], b"abc"].concat();
        assert_eq!(unpack(&[&note[..], &a, &note, &b, &note].concat()).unwrap(), whole);
        // and one that starts with such a frame is known for what it is
        for first in 0x50..=0x5F {
            assert_eq!(Codec::from_magic(&[first, 0x2A, 0x4D, 0x18, 3, 0]), Some(Codec::Zstd));
        }
        assert_eq!(Codec::from_magic(&[0x50, 0x2A, 0x4D]), None);
        // an empty frame is not the end
        let empty = compress_bytes(Codec::Zstd, b"", None).unwrap();
        assert_eq!(unpack(&[&a[..], &empty, &b].concat()).unwrap(), whole);
    }

    #[test]
    fn what_is_not_zstd_behind_a_frame_is_an_error() {
        let a = compress_bytes(Codec::Zstd, b"some text", None).unwrap();
        for tail in [&b"garbage"[..], b"x", &a[..a.len() / 2], &[0x50, 0x2A, 0x4D, 0x18, 9, 0, 0, 0, 1]] {
            assert!(unpack(&[&a[..], tail].concat()).is_err(), "{tail:?}");
        }
        assert!(unpack(b"").is_err());
    }
}
