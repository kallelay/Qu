//! Readers and writers for every byte source (v0.4.32).
//!
//! A byte source is a file (`fopen`/`StreamFile`), a URL stream
//! (`StreamURL`), an in-memory stream (`byte_stream`), a serial port (real or
//! virtual), a TCP connection or a spawned process's output. Every reader is
//! written once, against [`Src::next`]/[`Src::unread`], so the rules cannot
//! differ between sources:
//!
//! - A fixed-width read (`read_float`, `read_int`, `read_struct`, ...) gives
//!   all of its bytes or `none`. On `none` nothing is consumed: bytes that had
//!   already arrived are put back and the next read sees them.
//! - A variable-length read (`read_line`, `read_until`, `read_bytes`,
//!   `read_chars`) gives what there is, and `none` when there is nothing.
//!
//! "Nothing more" means end of data for a file or stream, `timeout_ms` of
//! silence for a serial port, and a closed far side for TCP and processes.

use std::collections::VecDeque;
use std::io::{Read as _, Write as _};
use std::sync::{Arc, MutexGuard};

use crate::{
    arg0, arg_all, arg_get, binary_struct_fields, binary_type_width, collections, decode_binary_value,
    display_value, e, encode_binary_value, file_align_to_byte, file_check_readable,
    file_check_writable, file_endian, file_read_byte_raw, file_read_upto, file_remaining,
    file_seek_to, int_arg, proc_ops, serial_ops, style_entry, style_num, style_str, text_arg,
    to_vec, truthy, Column, EvalError, FileHandleState, Interp, SerialState, Table, TcpConnState,
    UrlStreamState, Value, R,
};

/// Every name this module answers to (`write` only when its first argument
/// is a handle).
pub(crate) const NAMES: &[&str] = &[
    "available", "close", "eof", "peek_byte", "peek_char", "peek_line", "read_all", "read_bin",
    "read_bit", "read_byte", "read_bytes", "read_char", "read_chars", "read_double", "read_float",
    "read_int", "read_int16", "read_int32", "read_int64", "read_int8", "read_line", "read_struct",
    "read_structs", "read_uint16", "read_uint32", "read_uint64", "read_uint8", "read_until",
    "read_values", "rewind", "seek", "tell", "write", "write_bin", "write_bit", "write_byte",
    "write_char", "write_double", "write_float", "write_int", "write_int16", "write_int32",
    "write_int64", "write_int8", "write_line", "write_uint16", "write_uint32", "write_uint64",
    "write_uint8",
];

/// Is this a value the `write(handle, data)` form writes to? (Anything else
/// keeps `write`'s console meaning.)
pub(crate) fn is_handle(v: &Value) -> bool {
    matches!(
        v,
        Value::File(_) | Value::UrlStream(_) | Value::Serial(_) | Value::TcpConn(_) | Value::Process(_)
    )
}

/// Bit-level cursor for the non-file sources (files keep their own).
#[derive(Default)]
pub(crate) struct Bits {
    /// The byte being read bit by bit, and how many of its bits are used.
    read: Option<(u8, u8)>,
    write: u8,
    written: u8,
}

impl Bits {
    /// Forget a byte that `read_bit` was part-way through.
    pub(crate) fn discard_partial(&mut self) {
        self.read = None;
    }
}

enum Pull {
    Byte(u8),
    /// Nothing now; more may arrive later (serial timeout).
    Quiet,
    /// Nothing will arrive any more.
    End,
}

pub(crate) enum Src<'a> {
    File(MutexGuard<'a, FileHandleState>),
    /// `StreamURL` and `byte_stream`.
    Mem(MutexGuard<'a, UrlStreamState>),
    Serial(MutexGuard<'a, SerialState>),
    Tcp(MutexGuard<'a, TcpConnState>),
    /// Locked for each look, not for the whole read: `process_kill` from
    /// another worker must get through while a read waits.
    Proc(&'a std::sync::Mutex<proc_ops::ProcessHandleState>),
}

fn not_a_source(who: &str, v: &Value) -> EvalError {
    let hint = match v {
        Value::Fifo(_) => " -- a fifo holds values, not bytes: take them with pop()",
        Value::Mmap(_) => " -- wrap its bytes first: byte_stream(mmap_read(m, 0, mmap_len(m)))",
        Value::TcpListener(_) => " -- call tcp_accept(listener) and read the connection",
        Value::Vec(_) | Value::List(_) | Value::Str(_) => " -- wrap the data first: byte_stream(b)",
        _ => "",
    };
    EvalError {
        msg: format!(
            "{who}: expected a byte source (a file handle, a stream, a serial port, a TCP \
             connection or a process), found {}{hint}",
            v.type_name()
        ),
    }
}

impl<'a> Src<'a> {
    fn lock(who: &str, v: &'a Value) -> R<Src<'a>> {
        Ok(match v {
            Value::File(h) => Src::File(h.lock().unwrap()),
            Value::UrlStream(h) => Src::Mem(h.lock().unwrap()),
            Value::Serial(h) => Src::Serial(h.lock().unwrap()),
            Value::TcpConn(h) => Src::Tcp(h.lock().unwrap()),
            Value::Process(h) => Src::Proc(h),
            other => return Err(not_a_source(who, other)),
        })
    }

    fn check_open(&self, who: &str) -> R<()> {
        match self {
            Src::File(_) | Src::Proc(_) => Ok(()),
            Src::Mem(st) if st.closed => e(format!("{who}: stream `{}` is closed", st.url)),
            Src::Serial(st) => crate::serial_check_open(st),
            Src::Tcp(st) if st.closed => e(format!("{who}: connection is closed")),
            _ => Ok(()),
        }
    }

    pub(crate) fn readable(who: &str, v: &'a Value) -> R<Src<'a>> {
        let s = Src::lock(who, v)?;
        s.check_open(who)?;
        if let Src::File(st) = &s {
            file_check_readable(st)?;
        }
        Ok(s)
    }

    fn writable(who: &str, v: &'a Value) -> R<Src<'a>> {
        let s = Src::lock(who, v)?;
        s.check_open(who)?;
        match &s {
            Src::File(st) => file_check_writable(st)?,
            Src::Mem(st) if !st.memory => {
                return e(format!("{who}: a StreamURL stream is read-only"))
            }
            Src::Proc(_) => {
                return e(format!(
                    "{who}: a process handle has no open input -- pass the input to \
                     process_spawn(..., stdin=)"
                ))
            }
            _ => {}
        }
        Ok(s)
    }

    /// Drop what is left of a byte that `read_bit` was part-way through.
    fn align(&mut self) {
        match self {
            Src::File(st) => file_align_to_byte(st),
            Src::Mem(st) => st.bits.read = None,
            Src::Serial(st) => st.bits.read = None,
            Src::Tcp(st) => st.bits.read = None,
            Src::Proc(_) => {}
        }
    }

    fn next(&mut self) -> R<Pull> {
        Ok(match self {
            Src::File(st) => file_read_byte_raw(st).map_or(Pull::End, Pull::Byte),
            Src::Mem(st) => match st.data.get(st.pos).copied() {
                Some(b) => {
                    st.pos += 1;
                    Pull::Byte(b)
                }
                None => Pull::End,
            },
            Src::Serial(st) => {
                if st.rx.is_empty() {
                    serial_ops::receive(st)?;
                }
                st.rx.pop_front().map_or(Pull::Quiet, Pull::Byte)
            }
            Src::Tcp(st) => {
                if st.rx.is_empty() {
                    let mut buf = [0u8; 4096];
                    match st.stream.read(&mut buf) {
                        Ok(0) => return Ok(Pull::End),
                        Ok(n) => st.rx.extend(&buf[..n]),
                        Err(err)
                            if matches!(
                                err.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                            ) =>
                        {
                            return Ok(Pull::Quiet)
                        }
                        Err(err) => return e(format!("read from {} failed: {err}", st.peer)),
                    }
                }
                st.rx.pop_front().map_or(Pull::Quiet, Pull::Byte)
            }
            Src::Proc(p) => loop {
                match p.lock().unwrap().try_stdout_byte() {
                    Ok(b) => break Pull::Byte(b),
                    Err(true) => break Pull::End,
                    Err(false) => {}
                }
                crate::cancel::check()?;
                std::thread::sleep(std::time::Duration::from_millis(2));
            },
        })
    }

    /// Put back bytes just taken with `next`, so they are read again.
    pub(crate) fn unread(&mut self, bytes: &[u8]) -> R<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        match self {
            Src::File(st) => {
                let pos = st.read_pos - bytes.len();
                file_seek_to(st, pos)?;
            }
            Src::Mem(st) => st.pos -= bytes.len(),
            Src::Serial(st) => push_front(&mut st.rx, bytes),
            Src::Tcp(st) => push_front(&mut st.rx, bytes),
            Src::Proc(p) => p.lock().unwrap().unread_stdout(bytes.len()),
        }
        Ok(())
    }

    /// Exactly `n` bytes, or `None` with nothing consumed.
    fn exact(&mut self, n: usize) -> R<Option<Vec<u8>>> {
        self.align();
        if let Src::File(st) = self {
            if file_remaining(st) < n {
                return Ok(None);
            }
            return Ok(Some(file_read_upto(st, n)));
        }
        let got = self.upto(n)?;
        if got.len() < n {
            self.unread(&got)?;
            return Ok(None);
        }
        Ok(Some(got))
    }

    /// Up to `n` bytes: fewer when the source has nothing more.
    pub(crate) fn upto(&mut self, n: usize) -> R<Vec<u8>> {
        self.align();
        if let Src::File(st) = self {
            let take = n.min(file_remaining(st));
            return Ok(file_read_upto(st, take));
        }
        let mut out = Vec::with_capacity(n.min(4096));
        while out.len() < n {
            match self.next()? {
                Pull::Byte(b) => out.push(b),
                _ => break,
            }
        }
        Ok(out)
    }

    /// Bytes up to and including `delim`, or all there is. Empty means
    /// there was nothing.
    fn through(&mut self, delim: &[u8]) -> R<Vec<u8>> {
        self.align();
        let mut out = Vec::new();
        while !out.ends_with(delim) {
            match self.next()? {
                Pull::Byte(b) => out.push(b),
                _ => break,
            }
        }
        Ok(out)
    }

    /// One UTF-8 character; the bytes it used are appended to `raw`.
    /// A character that is only partly there on a source that may still
    /// deliver the rest is left unread.
    fn character(&mut self, raw: &mut Vec<u8>) -> R<Option<char>> {
        self.align();
        let b0 = match self.next()? {
            Pull::Byte(b) => b,
            _ => return Ok(None),
        };
        let start = raw.len();
        raw.push(b0);
        let extra = match b0 {
            0x00..=0x7F => return Ok(Some(b0 as char)),
            b if b & 0xE0 == 0xC0 => 1,
            b if b & 0xF0 == 0xE0 => 2,
            b if b & 0xF8 == 0xF0 => 3,
            _ => return Ok(Some('\u{FFFD}')),
        };
        for _ in 0..extra {
            match self.next()? {
                Pull::Byte(b) if b & 0xC0 == 0x80 => raw.push(b),
                Pull::Byte(b) => {
                    self.unread(&[b])?;
                    break;
                }
                Pull::Quiet => {
                    let partial = raw.split_off(start);
                    self.unread(&partial)?;
                    return Ok(None);
                }
                Pull::End => break,
            }
        }
        Ok(Some(
            std::str::from_utf8(&raw[start..])
                .ok()
                .and_then(|s| s.chars().next())
                .unwrap_or('\u{FFFD}'),
        ))
    }

    /// Write bytes. A scripted device returns the requests its function
    /// now has to answer; the caller runs it once the port is unlocked.
    fn emit(&mut self, who: &str, bytes: &[u8]) -> R<Vec<Value>> {
        match self {
            Src::File(st) => {
                let path = st.path.clone();
                st.writer.as_mut().unwrap().write_all(bytes).map_err(|err| EvalError {
                    msg: format!("{who}: could not write `{path}`: {err}"),
                })?;
            }
            Src::Mem(st) => st.data.extend_from_slice(bytes),
            Src::Serial(st) => return serial_ops::send(st, who, bytes),
            Src::Tcp(st) => {
                let peer = st.peer.clone();
                st.stream.write_all(bytes).map_err(|err| EvalError {
                    msg: format!("{who}: write to {peer} failed: {err}"),
                })?;
            }
            Src::Proc(_) => unreachable!("rejected by Src::writable"),
        }
        Ok(Vec::new())
    }

    fn bits(&mut self) -> Option<&mut Bits> {
        match self {
            Src::Mem(st) => Some(&mut st.bits),
            Src::Serial(st) => Some(&mut st.bits),
            Src::Tcp(st) => Some(&mut st.bits),
            Src::File(_) | Src::Proc(_) => None,
        }
    }
}

fn push_front(q: &mut VecDeque<u8>, bytes: &[u8]) {
    for &b in bytes.iter().rev() {
        q.push_front(b);
    }
}

fn bytes_value(b: Vec<u8>) -> Value {
    Value::Vec(Arc::new(b.into_iter().map(|x| x as f64).collect()))
}

fn text_value(b: &[u8]) -> Value {
    Value::Str(String::from_utf8_lossy(b).into_owned().into())
}

/// A byte buffer argument: whole numbers 0..255.
pub(crate) fn byte_list(who: &str, v: &Value) -> R<Vec<u8>> {
    let nums = to_vec(v)?;
    nums.iter()
        .enumerate()
        .map(|(i, &x)| {
            if x.fract() != 0.0 || !(0.0..=255.0).contains(&x) {
                e(format!("{who}: element {i} ({x}) is not a byte (must be a whole number 0-255)"))
            } else {
                Ok(x as u8)
            }
        })
        .collect()
}

fn count_arg(who: &str, args: &[Value], idx: usize) -> R<usize> {
    let n = arg_get(args, idx)
        .ok_or_else(|| EvalError { msg: format!("{who}: expected a byte count as argument {}", idx + 1) })?
        .as_num()
        .map_err(|m| EvalError { msg: format!("{who}: byte count {m}") })?;
    if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
        return e(format!("{who}: byte count must be a non-negative whole number, got {n}"));
    }
    Ok(n as usize)
}

/// The type name behind `read_int16`, `write_float`, ...
fn fixed_type(f: &str) -> Option<&'static str> {
    let suffix = f.strip_prefix("read_").or_else(|| f.strip_prefix("write_"))?;
    Some(match suffix {
        "int8" => "i8",
        "uint8" => "u8",
        "int16" => "i16",
        "uint16" => "u16",
        "int32" => "i32",
        "uint32" => "u32",
        "int64" => "i64",
        "uint64" => "u64",
        "float" => "f32",
        "double" => "f64",
        _ => return None,
    })
}

/// `bytes=`, `signed=` and `endian=` of `read_int`/`write_int`. A file
/// handle supplies the defaults given to `fopen`; others are signed little.
fn int_options(who: &str, s: &Src, style: &[(String, Value)]) -> R<(usize, bool, bool)> {
    let bytes = style_num(style, "bytes").map(|n| n as i64).unwrap_or(4);
    if !matches!(bytes, 1 | 2 | 4 | 8) {
        return e(format!("{who}: bytes must be 1, 2, 4, or 8, got {bytes}"));
    }
    let (def_signed, def_little) = match s {
        Src::File(st) => (st.default_signed, st.default_little_endian),
        _ => (true, true),
    };
    let signed = style_entry(style, "signed").map(|(_, v)| truthy(v)).unwrap_or(def_signed);
    let little = if style_str(style, "endian").is_some() { file_endian(style)? } else { def_little };
    Ok((bytes as usize, signed, little))
}

fn int_type(bytes: usize, signed: bool) -> &'static str {
    match (bytes, signed) {
        (1, true) => "i8",
        (1, false) => "u8",
        (2, true) => "i16",
        (2, false) => "u16",
        (4, true) => "i32",
        (4, false) => "u32",
        (_, true) => "i64",
        (_, false) => "u64",
    }
}

fn int_range(bytes: usize, signed: bool) -> (f64, f64) {
    let bits = 8 * bytes as i32;
    if signed {
        (-(2f64.powi(bits - 1)), 2f64.powi(bits - 1) - 1.0)
    } else {
        (0.0, 2f64.powi(bits) - 1.0)
    }
}

pub(crate) fn call(it: &mut Interp, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let h = arg0(args)?;
    match f {
        "close" => close(it, h),
        "seek" | "tell" | "rewind" => position(f, arg_all(args), style),
        "eof" => eof(args),
        "available" => available(h),
        _ if f.starts_with("write") => write(it, f, args, style),
        _ => read(f, args, style),
    }
}

/// `timeout=seconds` on a read from a serial port (v0.4.37): the whole call
/// waits at most that long, whatever the port's own `timeout_ms` says.
/// `timeout=0` takes what has already arrived and never waits. Any other
/// source never waits, so asking it for a timeout is an error rather than a
/// keyword that is quietly ignored.
pub(crate) fn call_timeout(who: &str, h: &Value, style: &[(String, Value)]) -> R<Option<serial_ops::DeadlineGuard>> {
    let Some((_, v)) = style_entry(style, "timeout") else { return Ok(None) };
    let secs = v.as_num().map_err(|_| EvalError {
        msg: format!("{who}: timeout must be a number of seconds, found {}", v.type_name()),
    })?;
    if !secs.is_finite() || secs < 0.0 {
        return e(format!("{who}: timeout must be a finite number of seconds >= 0, found {secs}"));
    }
    if !matches!(h, Value::Serial(_)) {
        return e(format!(
            "{who}: `timeout=` is for reading a serial port; {} never waits for data \
             (to wait on a channel use channel_recv(ch, timeout=), on several sources wait_any)",
            h.type_name()
        ));
    }
    let left = std::time::Duration::from_secs_f64(secs.min(1.0e9));
    Ok(Some(serial_ops::call_deadline(std::time::Instant::now() + left)))
}

fn read(f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let h = arg0(args)?;
    let guard = call_timeout(f, h, style)?;
    // With a `timeout=` a line cut short by the deadline is not a line.
    let strict = guard.is_some();

    // Typed reads: all the bytes of the type, or `none`.
    if let Some(ty) = fixed_type(f) {
        let little = file_endian(style)?;
        let mut s = Src::readable(f, h)?;
        let width = binary_type_width(ty)?;
        return Ok(match s.exact(width)? {
            Some(b) => Value::Num(decode_binary_value(ty, &b, little)),
            None => Value::Nothing,
        });
    }

    match f {
        "read_int" => {
            let mut s = Src::readable(f, h)?;
            let (bytes, signed, little) = int_options(f, &s, style)?;
            Ok(match s.exact(bytes)? {
                Some(b) => Value::Num(decode_binary_value(int_type(bytes, signed), &b, little)),
                None => Value::Nothing,
            })
        }
        "read_byte" => Ok(match Src::readable(f, h)?.exact(1)? {
            Some(b) => Value::Num(b[0] as f64),
            None => Value::Nothing,
        }),
        "peek_byte" => {
            let mut s = Src::readable(f, h)?;
            Ok(match s.exact(1)? {
                Some(b) => {
                    s.unread(&b)?;
                    Value::Num(b[0] as f64)
                }
                None => Value::Nothing,
            })
        }
        "read_char" | "peek_char" => {
            let mut s = Src::readable(f, h)?;
            let mut raw = Vec::new();
            let c = s.character(&mut raw)?;
            if f == "peek_char" {
                s.unread(&raw)?;
            }
            Ok(c.map_or(Value::Nothing, |c| Value::Str(c.to_string().into())))
        }
        "read_chars" => {
            let n = int_arg(args, 1)?.max(0);
            let mut s = Src::readable(f, h)?;
            let mut raw = Vec::new();
            let mut out = String::new();
            for _ in 0..n {
                match s.character(&mut raw)? {
                    Some(c) => out.push(c),
                    None => break,
                }
            }
            Ok(if out.is_empty() && n > 0 { Value::Nothing } else { Value::Str(out.into()) })
        }
        "read_line" | "peek_line" => {
            let mut s = Src::readable(f, h)?;
            let mut line = s.through(b"\n")?;
            if line.is_empty() {
                return Ok(Value::Nothing);
            }
            if strict && !line.ends_with(b"\n") {
                s.unread(&line)?;
                return Ok(Value::Nothing);
            }
            if f == "peek_line" {
                s.unread(&line)?;
            }
            if line.last() == Some(&b'\n') {
                line.pop();
            }
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            Ok(text_value(&line))
        }
        "read_until" => {
            let delim = text_arg(args, 1)?;
            if delim.is_empty() {
                return e("read_until: delimiter must not be empty");
            }
            let mut s = Src::readable(f, h)?;
            let mut got = s.through(delim.as_bytes())?;
            if got.is_empty() {
                return Ok(Value::Nothing);
            }
            if strict && !got.ends_with(delim.as_bytes()) {
                s.unread(&got)?;
                return Ok(Value::Nothing);
            }
            if got.ends_with(delim.as_bytes()) {
                got.truncate(got.len() - delim.len());
            }
            Ok(text_value(&got))
        }
        "read_bytes" | "read_bin" => {
            let mut s = Src::readable(f, h)?;
            let n = count_arg(f, args, 1)?;
            let got = s.upto(n)?;
            Ok(if got.is_empty() && n > 0 { Value::Nothing } else { bytes_value(got) })
        }
        "read_all" => {
            let mut s = Src::readable(f, h)?;
            s.align();
            let as_bytes = match &s {
                Src::Serial(_) => {
                    return e("read_all: a serial port has no end -- use read_line(p), \
                              read_bytes(p, n), or read_bytes(p, available(p)) for what has arrived")
                }
                Src::File(st) => st.binary,
                Src::Mem(st) => st.memory,
                Src::Tcp(_) | Src::Proc(_) => false,
            };
            let got = s.upto(usize::MAX)?;
            Ok(if as_bytes { bytes_value(got) } else { text_value(&got) })
        }
        "read_bit" => read_bit(h),
        "read_values" => {
            let ty = arg_get(args, 1).map(display_value).unwrap_or_else(|| "f64".into());
            let count = crate::num_at(args, 2).unwrap_or(1.0);
            if count < 0.0 {
                return e(format!("read_values: count must be non-negative, got {count}"));
            }
            let little = file_endian(style)?;
            let width = binary_type_width(&ty)?;
            let mut s = Src::readable(f, h)?;
            let mut out = Vec::new();
            for _ in 0..count as usize {
                let Some(b) = s.exact(width)? else { break };
                out.push(decode_binary_value(&ty, &b, little));
            }
            Ok(Value::Vec(Arc::new(out)))
        }
        "read_struct" | "read_structs" => {
            let spec = arg_get(args, 1).ok_or_else(|| EvalError {
                msg: format!("{f}(source, fields) needs a list of (name, type) pairs"),
            })?;
            let fields = binary_struct_fields(spec)?;
            let count = if f == "read_structs" {
                crate::count_at(args, 2).unwrap_or(1)
            } else {
                1
            };
            let little = file_endian(style)?;
            let widths = fields.iter().map(|(_, t)| binary_type_width(t)).collect::<R<Vec<_>>>()?;
            let size: usize = widths.iter().sum();
            let mut s = Src::readable(f, h)?;
            let mut cols: Vec<Vec<f64>> = vec![Vec::new(); fields.len()];
            let mut got = 0usize;
            for _ in 0..count {
                // A record is all or nothing: half a record stays unread.
                let Some(rec) = s.exact(size)? else { break };
                let mut off = 0;
                for (i, (_, ty)) in fields.iter().enumerate() {
                    cols[i].push(decode_binary_value(ty, &rec[off..off + widths[i]], little));
                    off += widths[i];
                }
                got += 1;
            }
            if f == "read_struct" {
                if got == 0 {
                    return Ok(Value::Nothing);
                }
                return Ok(Value::Record(Arc::new(
                    fields.into_iter().zip(cols).map(|((n, _), c)| (n, Value::Num(c[0]))).collect(),
                )));
            }
            let columns = fields.into_iter().zip(cols).map(|((n, _), c)| (n, Column::Num(c.into()))).collect();
            Ok(Value::Table(Arc::new(
                Table::from_columns(columns).map_err(|msg| EvalError { msg })?,
            )))
        }
        other => e(format!("stream_ops: internal dispatch error, unhandled `{other}`")),
    }
}

/// `read_bit(h)` -- one bit, most significant first; `none` at the end.
fn read_bit(h: &Value) -> R<Value> {
    let mut s = Src::readable("read_bit", h)?;
    if let Src::File(st) = &mut s {
        if st.read_pos >= st.file_len {
            return Ok(Value::Nothing);
        }
        if st.pending_bit_byte.is_none() {
            let Some(b) = file_read_byte_raw(st) else {
                return Ok(Value::Nothing);
            };
            st.read_pos -= 1; // stay "on" this byte until fully consumed
            st.pending_bit_byte = Some(b);
        }
        let bit = (st.pending_bit_byte.unwrap() >> (7 - st.read_bit_pos)) & 1;
        if st.read_bit_pos == 7 {
            st.read_bit_pos = 0;
            st.read_pos += 1;
            st.pending_bit_byte = None;
        } else {
            st.read_bit_pos += 1;
        }
        return Ok(Value::Num(bit as f64));
    }
    if matches!(s, Src::Proc(_)) {
        return e("read_bit: not supported on a process -- use read_byte(p) and get_bit");
    }
    let pending = s.bits().and_then(|b| b.read);
    let (byte, used) = match pending {
        Some(p) => p,
        None => match s.next()? {
            Pull::Byte(b) => (b, 0),
            _ => return Ok(Value::Nothing),
        },
    };
    if let Some(bits) = s.bits() {
        bits.read = (used < 7).then_some((byte, used + 1));
    }
    Ok(Value::Num(((byte >> (7 - used)) & 1) as f64))
}

fn write(it: &mut Interp, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let h = arg0(args)?;
    let value = || {
        arg_get(args, 1).ok_or_else(|| EvalError { msg: format!("{f}(handle, value) needs a value") })
    };
    let number = || value()?.as_num().map_err(|msg| EvalError { msg });

    let requests = {
        let mut s = Src::writable(f, h)?;
        if f == "write_bit" {
            write_bit(&mut s, int_arg(args, 1)?)?
        } else {
            let bytes: Vec<u8> = if let Some(ty) = fixed_type(f) {
                let n = number()?;
                // The 8-bit writers are new, so they can refuse what the
                // older widths have always saturated.
                if matches!(ty, "i8" | "u8") {
                    let (lo, hi) = int_range(1, ty == "i8");
                    if n.fract() != 0.0 || n < lo || n > hi {
                        return e(format!("{f}: value must be a whole number {lo}..{hi}, got {n}"));
                    }
                }
                encode_binary_value(ty, n, file_endian(style)?)
            } else {
                match f {
                    "write_int" => {
                        let n = number()?;
                        if !n.is_finite() || n.fract() != 0.0 {
                            return e(format!("write_int: value must be a whole number, got {n}"));
                        }
                        let (width, signed, little) = int_options(f, &s, style)?;
                        let (lo, hi) = int_range(width, signed);
                        if n < lo || n > hi {
                            return e(format!(
                                "write_int: {n} does not fit in {width} byte(s) {} (valid range {lo}..={hi})",
                                if signed { "signed" } else { "unsigned" }
                            ));
                        }
                        encode_binary_value(int_type(width, signed), n, little)
                    }
                    "write_byte" => {
                        let b = int_arg(args, 1)?;
                        if !(0..=255).contains(&b) {
                            return e(format!("write_byte: value must be 0-255, got {b}"));
                        }
                        vec![b as u8]
                    }
                    "write_bin" => byte_list(f, value()?)?,
                    "write_line" => {
                        let mut b = text_arg(args, 1)?.into_bytes();
                        b.push(b'\n');
                        b
                    }
                    "write_char" => text_arg(args, 1)?.into_bytes(),
                    // `write(handle, data)`: text, or a vector of bytes. A
                    // text-mode file keeps writing a vector as its printed
                    // form, as it always has.
                    _ => match (value()?, &s) {
                        (Value::Str(_), _) => text_arg(args, 1)?.into_bytes(),
                        (_, Src::File(st)) if !st.binary => text_arg(args, 1)?.into_bytes(),
                        (v @ (Value::Vec(_) | Value::List(_)), _) => byte_list(f, v)?,
                        (_, Src::File(_)) => text_arg(args, 1)?.into_bytes(),
                        (other, _) => {
                            return e(format!(
                                "write: expected text or a vector of bytes (0-255), found {}",
                                other.type_name()
                            ))
                        }
                    },
                }
            };
            s.emit(f, &bytes)?
        }
    };
    serial_ops::answer(it, h, requests)?;
    Ok(Value::Nothing)
}

/// Write `bytes` to a port or connection, and let a scripted device answer.
pub(crate) fn send_bytes(it: &mut Interp, who: &str, h: &Value, bytes: &[u8]) -> R<()> {
    let requests = Src::writable(who, h)?.emit(who, bytes)?;
    serial_ops::answer(it, h, requests)
}

/// `write_bit(h, 0|1)` -- bits collect into a byte, most significant first;
/// the byte is sent after 8 bits, or zero-padded at `close`.
fn write_bit(s: &mut Src, b: i64) -> R<Vec<Value>> {
    if b != 0 && b != 1 {
        return e(format!("write_bit: value must be 0 or 1, got {b}"));
    }
    let (buf, count) = match s {
        Src::File(st) => {
            let st = &mut **st;
            (&mut st.write_bit_buf, &mut st.write_bit_count)
        }
        Src::Mem(st) => {
            let bits = &mut st.bits;
            (&mut bits.write, &mut bits.written)
        }
        Src::Serial(st) => {
            let bits = &mut st.bits;
            (&mut bits.write, &mut bits.written)
        }
        Src::Tcp(st) => {
            let bits = &mut st.bits;
            (&mut bits.write, &mut bits.written)
        }
        Src::Proc(_) => unreachable!("rejected by Src::writable"),
    };
    *buf |= (b as u8) << (7 - *count);
    *count += 1;
    if *count < 8 {
        return Ok(Vec::new());
    }
    let byte = std::mem::take(buf);
    *count = 0;
    s.emit("write_bit", &[byte])
}

/// `close(h)` -- closing twice is fine. A part-written `write_bit` byte is
/// sent first, zero-padded.
fn close(it: &mut Interp, h: &Value) -> R<Value> {
    if matches!(h, Value::Process(_)) {
        return e("close: use process_kill(p) or process_wait(p) to end a process");
    }
    let mut requests = Vec::new();
    {
        let mut s = Src::lock("close", h)?;
        match &mut s {
            Src::File(st) => {
                if st.closed {
                    return Ok(Value::Nothing);
                }
                if st.write_bit_count > 0 {
                    let byte = std::mem::take(&mut st.write_bit_buf);
                    st.write_bit_count = 0;
                    let path = st.path.clone();
                    if let Some(w) = st.writer.as_mut() {
                        w.write_all(&[byte]).map_err(|err| EvalError {
                            msg: format!("close: could not write `{path}`: {err}"),
                        })?;
                    }
                }
                let path = st.path.clone();
                if let Some(w) = st.writer.as_mut() {
                    w.flush().map_err(|err| EvalError {
                        msg: format!("close: could not flush `{path}`: {err}"),
                    })?;
                }
                st.writer = None;
                st.reader = None;
                st.closed = true;
            }
            _ => {
                if s.check_open("close").is_err() {
                    return Ok(Value::Nothing);
                }
                let pending = s.bits().and_then(|b| {
                    let n = std::mem::take(&mut b.written);
                    let byte = std::mem::take(&mut b.write);
                    (n > 0).then_some(byte)
                });
                if let Some(byte) = pending {
                    requests = s.emit("close", &[byte])?;
                }
            }
        }
    }
    serial_ops::answer(it, h, requests)?;
    match Src::lock("close", h)? {
        Src::Mem(mut st) => st.closed = true,
        Src::Serial(mut st) => serial_ops::shut(&mut st),
        Src::Tcp(mut st) => {
            let _ = st.stream.shutdown(std::net::Shutdown::Both);
            st.closed = true;
        }
        Src::File(_) | Src::Proc(_) => {}
    }
    Ok(Value::Nothing)
}

/// `available(h)` -- how many bytes can be read right now without waiting.
fn available(h: &Value) -> R<Value> {
    available_for("available", h).map(|n| Value::Num(n as f64))
}

/// Bytes that can be read from `h` right now, for `who`'s error messages.
pub(crate) fn available_for(who: &str, h: &Value) -> R<usize> {
    let mut s = Src::readable(who, h)?;
    let n = match &mut s {
        Src::File(st) => file_remaining(st),
        Src::Mem(st) => st.data.len() - st.pos,
        Src::Serial(st) => st.rx.len() + serial_ops::pending(st)?,
        Src::Tcp(st) => {
            let st = &mut **st;
            let io = |err: std::io::Error| EvalError { msg: format!("{who}: {}: {err}", st.peer) };
            st.stream.set_nonblocking(true).map_err(io)?;
            let mut buf = [0u8; 4096];
            while let Ok(n @ 1..) = st.stream.read(&mut buf) {
                st.rx.extend(&buf[..n]);
            }
            st.stream.set_nonblocking(false).map_err(io)?;
            st.rx.len()
        }
        Src::Proc(p) => p.lock().unwrap().stdout_pending(),
    };
    Ok(n)
}

fn position_error(f: &str, v: &Value) -> EvalError {
    let what = match v {
        Value::Serial(_) => "a serial port",
        Value::TcpConn(_) => "a TCP connection",
        Value::Process(_) => "a process",
        _ => return not_a_source(f, v),
    };
    EvalError {
        msg: format!(
            "{f}: {what} cannot be repositioned, its bytes arrive once -- use read_*/peek_*/\
             available, or collect them with read_bytes and read them again from byte_stream(b)"
        ),
    }
}

/// `seek`/`tell`/`rewind` -- files and in-memory streams.
fn position(f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let h = arg0(args)?;
    match h {
        Value::File(_) => crate::fs_ops::call(f, args, style),
        Value::UrlStream(m) => {
            let mut st = m.lock().unwrap();
            if st.closed {
                return e(format!("{f}: stream `{}` is closed", st.url));
            }
            match f {
                "tell" => return Ok(Value::Num(st.pos as f64)),
                "rewind" => st.pos = 0,
                _ => {
                    let offset = int_arg(args, 1)?;
                    let whence = style_str(style, "whence").unwrap_or_else(|| "start".into());
                    let base = match whence.as_str() {
                        "start" => 0,
                        "current" => st.pos as i64,
                        "end" => st.data.len() as i64,
                        other => {
                            return e(format!(
                                "seek: whence must be \"start\", \"current\", or \"end\", got \"{other}\""
                            ))
                        }
                    };
                    let target = base + offset;
                    if target < 0 || target > st.data.len() as i64 {
                        return e(format!(
                            "seek: position {target} is out of range 0..={}",
                            st.data.len()
                        ));
                    }
                    st.pos = target as usize;
                }
            }
            st.bits.read = None;
            Ok(Value::Nothing)
        }
        other => Err(position_error(f, other)),
    }
}

fn eof(args: &[Value]) -> R<Value> {
    let h = arg0(args)?;
    match h {
        Value::File(_) => crate::fs_ops::call("eof", args, &[]),
        Value::UrlStream(m) => {
            let st = m.lock().unwrap();
            if st.closed {
                return e(format!("eof: stream `{}` is closed", st.url));
            }
            Ok(Value::Bool(st.pos >= st.data.len()))
        }
        Value::Process(p) => Ok(Value::Bool(p.lock().unwrap().stdout_ended())),
        Value::Serial(_) | Value::TcpConn(_) => e(
            "eof: a serial port or connection has no known end -- a read gives none when nothing \
             more arrives, and available(h) says how much is waiting",
        ),
        other => Err(not_a_source("eof", other)),
    }
}

/// `byte_stream([data])` -- an in-memory stream over bytes (or text), read
/// like a file. `write` appends to the end.
pub(crate) fn byte_stream(args: &[Value]) -> R<Value> {
    let data = match arg_get(args, 0) {
        None => Vec::new(),
        Some(Value::Str(s)) => s.as_bytes().to_vec(),
        Some(v @ (Value::Vec(_) | Value::List(_))) => byte_list("byte_stream", v)?,
        Some(other) => {
            return e(format!(
                "byte_stream: expected a vector of bytes (0-255) or text, found {}",
                other.type_name()
            ))
        }
    };
    Ok(Value::UrlStream(Arc::new(std::sync::Mutex::new(UrlStreamState {
        url: "memory".to_string(),
        data,
        pos: 0,
        closed: false,
        memory: true,
        bits: Bits::default(),
    }))))
}

/// `serial_mock(fn, ...)` needs the interpreter to check `fn`.
pub(crate) fn serial_mock(it: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    arg0(args)?;
    collections::callable_arg(it, args, 0, "serial_mock", "called")?;
    serial_ops::mock(args[0].clone(), style)
}

/// Run `f` with a TCP connection in non-blocking mode, so that a read the
/// handler machinery makes cannot wait for bytes that are not there. Other
/// sources are unchanged.
pub(crate) fn nonblocking<T>(h: &Value, f: impl FnOnce() -> R<T>) -> R<T> {
    let Value::TcpConn(c) = h else { return f() };
    {
        let st = c.lock().unwrap();
        if !st.closed {
            st.stream
                .set_nonblocking(true)
                .map_err(|err| EvalError { msg: format!("on frame: {}: {err}", st.peer) })?;
        }
    }
    let r = f();
    let st = c.lock().unwrap();
    if !st.closed {
        let _ = st.stream.set_nonblocking(false);
    }
    r
}
