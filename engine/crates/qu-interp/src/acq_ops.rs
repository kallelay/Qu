//! Acquisition builtins (v0.4.37): `wait_any`, `read_frame`, `frame_stats`
//! and `crc_value`.
//!
//! They sit on the byte-source machinery of `stream_ops.rs`, so a file, an
//! in-memory stream, a serial port (real or virtual), a TCP connection and a
//! process all work the same way, and a script written against `serial_pair`
//! runs unchanged on a real port.
//!
//! A silent wrong answer is the failure these are built against: a timeout
//! is `none` (or a record that says `timed_out=true`), never data, and a
//! frame is handed over only after its check passed.

use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use crate::bytes_ops::{endian_big, FrameLayout};
use crate::stream_ops::{self, Src};
use crate::{arg0, arg_get, collections, e, style_entry, text_arg, EvalError, Interp, Value, R};

pub(crate) const NAMES: &[&str] = &["wait_any", "read_frame", "frame_stats", "crc_value"];

pub(crate) fn call(it: &mut Interp, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    match f {
        "wait_any" => wait_any(args, style),
        "read_frame" => read_frame(it, args, style),
        "frame_stats" => frame_stats(args, style),
        "crc_value" => crc_value(args, style),
        other => e(format!("acq_ops: internal dispatch error, unhandled `{other}`")),
    }
}

/// Reject a keyword the builtin does not read BEFORE it waits or consumes
/// anything: the generic check runs only after the call, by which time a
/// misspelt `sync=` would already have eaten the stream.
fn only_keys(who: &str, style: &[(String, Value)], allowed: &[&str]) -> R<()> {
    if let Some((k, _)) = style.iter().find(|(k, _)| !allowed.contains(&k.as_str()) && k != "seed") {
        return e(format!(
            "{who}: unknown keyword argument `{k}=` -- {who} reads {}",
            allowed.iter().map(|a| format!("`{a}=`")).collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(())
}

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Record(Arc::new(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

// ---------------------------------------------------------------- wait_any

/// `wait_any(sources, [timeout=seconds])` -- block until one of several
/// channels or byte sources has something, or the time is up.
///
/// A channel is ready when a message is queued, and `wait_any` takes it
/// (`value`). A byte source (serial port, TCP connection, stream, process)
/// is ready when `available(src) > 0`; nothing is read, so the caller reads
/// it. The lowest index wins when several are ready at once. A source that
/// has reached its end (a drained stream, a closed connection) never
/// becomes ready.
fn wait_any(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    only_keys("wait_any", style, &["timeout"])?;
    let first = arg0(args).map_err(|_| EvalError {
        msg: "wait_any(sources, timeout=) needs a list of channels and byte sources".into(),
    })?;
    let sources: Vec<Value> = match first {
        Value::List(items) => items.iter().cloned().collect(),
        Value::Vec(v) => v.iter().map(|&x| Value::Num(x)).collect(),
        single => vec![single.clone()],
    };
    if sources.is_empty() {
        return e("wait_any: the list of sources is empty, so nothing could ever be ready");
    }
    let deadline = match style_entry(style, "timeout") {
        None | Some((_, Value::Nothing)) => None,
        Some((_, v)) => {
            let t = v.as_num().map_err(|_| EvalError {
                msg: format!("wait_any: timeout must be a number of seconds, found {}", v.type_name()),
            })?;
            if !t.is_finite() || t < 0.0 {
                return e(format!("wait_any: timeout must be a finite number of seconds >= 0, found {t}"));
            }
            Some(Instant::now() + Duration::from_secs_f64(t.min(1.0e9)))
        }
    };
    for (i, s) in sources.iter().enumerate() {
        match s {
            Value::Channel(_) | Value::File(_) | Value::UrlStream(_) | Value::Serial(_) | Value::TcpConn(_)
            | Value::Process(_) => {}
            other => {
                return e(format!(
                    "wait_any: source {i} is {}, expected a channel or a byte source (serial port, \
                     TCP connection, stream, file or process)",
                    other.type_name()
                ))
            }
        }
    }
    let mut spins = 0u32;
    loop {
        for (i, s) in sources.iter().enumerate() {
            match s {
                Value::Channel(ch) => {
                    if let Some(v) = ch.try_recv() {
                        return Ok(record(vec![
                            ("index", Value::Num(i as f64)),
                            ("ready", Value::Bool(true)),
                            ("timed_out", Value::Bool(false)),
                            ("value", v),
                        ]));
                    }
                }
                byte_source => {
                    if stream_ops::available_for("wait_any", byte_source)? > 0 {
                        return Ok(record(vec![
                            ("index", Value::Num(i as f64)),
                            ("ready", Value::Bool(true)),
                            ("timed_out", Value::Bool(false)),
                            ("value", Value::Nothing),
                        ]));
                    }
                }
            }
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return Ok(record(vec![
                ("index", Value::Nothing),
                ("ready", Value::Bool(false)),
                ("timed_out", Value::Bool(true)),
                ("value", Value::Nothing),
            ]));
        }
        // Poll: quickly at first, then every millisecond.
        spins = spins.saturating_add(1);
        let nap = if spins < 50 { Duration::from_micros(100) } else { Duration::from_millis(1) };
        let nap = match deadline {
            Some(d) => nap.min(d.saturating_duration_since(Instant::now())),
            None => nap,
        };
        std::thread::sleep(nap);
    }
}

// ------------------------------------------------------------------- CRCs

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Crc {
    Crc8,
    Crc16Ccitt,
    Crc16Xmodem,
    Crc16Modbus,
    Crc32,
}

const KINDS: &str = "\"crc8\", \"crc16-ccitt\", \"crc16-xmodem\", \"crc16-modbus\", \"crc32\"";

impl Crc {
    fn parse(who: &str, name: &str) -> R<Crc> {
        Ok(match name.to_ascii_lowercase().replace('_', "-").as_str() {
            "crc8" | "crc-8" => Crc::Crc8,
            "crc16-ccitt" | "crc16-ccitt-false" | "crc-16-ccitt" => Crc::Crc16Ccitt,
            "crc16-xmodem" => Crc::Crc16Xmodem,
            "crc16-modbus" => Crc::Crc16Modbus,
            "crc32" | "crc-32" => Crc::Crc32,
            other => {
                return e(format!("{who}: `{other}` is not a check kind -- use one of {KINDS}"));
            }
        })
    }

    /// Bytes the check occupies on the wire.
    fn width(self) -> usize {
        match self {
            Crc::Crc8 => 1,
            Crc::Crc32 => 4,
            _ => 2,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Crc::Crc8 => "crc8",
            Crc::Crc16Ccitt => "crc16-ccitt",
            Crc::Crc16Xmodem => "crc16-xmodem",
            Crc::Crc16Modbus => "crc16-modbus",
            Crc::Crc32 => "crc32",
        }
    }

    fn compute(self, data: &[u8]) -> u32 {
        match self {
            // CRC-8 (poly 0x07, init 0, no reflection), "SMBus".
            Crc::Crc8 => {
                let mut crc = 0u8;
                for &b in data {
                    crc ^= b;
                    for _ in 0..8 {
                        crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
                    }
                }
                crc as u32
            }
            // CRC-16/CCITT-FALSE (poly 0x1021, init 0xFFFF) and XMODEM (init 0).
            Crc::Crc16Ccitt | Crc::Crc16Xmodem => {
                let mut crc: u16 = if self == Crc::Crc16Ccitt { 0xFFFF } else { 0 };
                for &b in data {
                    crc ^= (b as u16) << 8;
                    for _ in 0..8 {
                        crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 };
                    }
                }
                crc as u32
            }
            // CRC-16/MODBUS (poly 0xA001 reflected, init 0xFFFF).
            Crc::Crc16Modbus => {
                let mut crc: u16 = 0xFFFF;
                for &b in data {
                    crc ^= b as u16;
                    for _ in 0..8 {
                        crc = if crc & 1 != 0 { (crc >> 1) ^ 0xA001 } else { crc >> 1 };
                    }
                }
                crc as u32
            }
            // The same CRC-32 as the `crc32` builtin.
            Crc::Crc32 => {
                let mut crc: u32 = 0xffff_ffff;
                for &b in data {
                    crc ^= b as u32;
                    for _ in 0..8 {
                        let mask = (crc & 1).wrapping_neg();
                        crc = (crc >> 1) ^ (0xedb8_8320 & mask);
                    }
                }
                crc ^ 0xffff_ffff
            }
        }
    }
}

/// `crc_value(bytes, kind)` -- the check value `read_frame(..., crc=kind)`
/// expects, so a script can build frames (and tests) to send.
fn crc_value(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    only_keys("crc_value", style, &[])?;
    let data = match arg0(args)? {
        Value::Str(s) => s.as_bytes().to_vec(),
        v @ (Value::Vec(_) | Value::List(_)) => stream_ops::byte_list("crc_value", v)?,
        other => {
            return e(format!("crc_value: expected a byte vector (0-255) or text, found {}", other.type_name()))
        }
    };
    let kind = match arg_get(args, 1) {
        Some(Value::Str(s)) => Crc::parse("crc_value", s.as_str())?,
        Some(other) => {
            return e(format!("crc_value: the kind must be text, one of {KINDS}; found {}", other.type_name()))
        }
        None => return e(format!("crc_value(bytes, kind) needs a kind, one of {KINDS}")),
    };
    Ok(Value::Num(kind.compute(&data) as f64))
}

// ------------------------------------------------------------- frame stats

#[derive(Clone, Copy, Default)]
struct Stats {
    frames: u64,
    bad_crc: u64,
    bad_length: u64,
    truncated: u64,
    resyncs: u64,
    skipped_bytes: u64,
    /// Bytes were thrown away since the last good frame.
    lost_sync: bool,
}

type Alive = Box<dyn Fn() -> bool + Send>;

/// Counters per source handle. A `Weak` is kept for each entry so the
/// allocation cannot be reused by a different handle while its numbers are
/// still here, and entries whose handle is gone are dropped.
static REGISTRY: Mutex<Vec<(usize, Alive, Stats)>> = Mutex::new(Vec::new());

pub(crate) fn port_key(v: &Value) -> usize {
    handle_key("on frame", v).map_or(0, |(k, _)| k)
}

fn handle_key(who: &str, v: &Value) -> R<(usize, Alive)> {
    fn weak_of<T: Send + 'static>(a: &Arc<Mutex<T>>) -> (usize, Alive) {
        let w: Weak<Mutex<T>> = Arc::downgrade(a);
        (Arc::as_ptr(a) as *const u8 as usize, Box::new(move || w.strong_count() > 0))
    }
    Ok(match v {
        Value::File(a) => weak_of(a),
        Value::UrlStream(a) => weak_of(a),
        Value::Serial(a) => weak_of(a),
        Value::TcpConn(a) => weak_of(a),
        Value::Process(a) => weak_of(a),
        other => {
            return e(format!(
                "{who}: expected a byte source (a serial port, TCP connection, stream, file or process), found {}",
                other.type_name()
            ))
        }
    })
}

fn with_stats<T>(who: &str, h: &Value, f: impl FnOnce(&mut Stats) -> T) -> R<T> {
    let (key, alive) = handle_key(who, h)?;
    let mut reg = REGISTRY.lock().unwrap();
    reg.retain(|(_, a, _)| a());
    if let Some(entry) = reg.iter_mut().find(|(k, _, _)| *k == key) {
        return Ok(f(&mut entry.2));
    }
    reg.push((key, alive, Stats::default()));
    Ok(f(&mut reg.last_mut().unwrap().2))
}

/// `frame_stats(src, [reset=false])` -- what `read_frame` has seen on
/// `src`: `frames` delivered; `bad_crc`, `bad_length` and `truncated`
/// candidates thrown away; `resyncs` (times it had to hunt for the next
/// frame after losing sync); and `skipped_bytes`.
fn frame_stats(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    only_keys("frame_stats", style, &["reset"])?;
    let h = arg0(args)?;
    let reset = style_entry(style, "reset").is_some_and(|(_, v)| crate::truthy(v));
    let st = with_stats("frame_stats", h, |s| {
        let copy = *s;
        if reset {
            *s = Stats::default();
        }
        copy
    })?;
    Ok(record(vec![
        ("frames", Value::Num(st.frames as f64)),
        ("bad_crc", Value::Num(st.bad_crc as f64)),
        ("bad_length", Value::Num(st.bad_length as f64)),
        ("truncated", Value::Num(st.truncated as f64)),
        ("resyncs", Value::Num(st.resyncs as f64)),
        ("skipped_bytes", Value::Num(st.skipped_bytes as f64)),
    ]))
}

// -------------------------------------------------------------- read_frame

enum Check {
    None,
    Kind(Crc),
    /// A user function that gets the whole frame and says whether it is good.
    Func { name: String, len: usize },
}

struct Opts {
    sync: Vec<u8>,
    /// Width in bytes of the length prefix, when frames carry one.
    count_width: Option<usize>,
    max_len: usize,
    check: Check,
    /// The check covers the bytes after the sync only.
    over_body: bool,
    big: bool,
    error_on_bad: bool,
    layout: FrameLayout,
}

const READ_FRAME_KEYS: &[&str] =
    &["sync", "count", "crc", "crc_len", "crc_over", "max_len", "endian", "on_bad", "timeout"];

fn parse_opts(it: &Interp, spec: &str, style: &[(String, Value)]) -> R<Opts> {
    let who = "read_frame";
    only_keys(who, style, READ_FRAME_KEYS)?;
    let layout = FrameLayout::parse(spec, who)?;
    let sync = match style_entry(style, "sync") {
        None | Some((_, Value::Nothing)) => Vec::new(),
        Some((_, Value::Num(n))) => {
            if n.fract() != 0.0 || !(0.0..=255.0).contains(n) {
                return e(format!("{who}: sync= byte must be a whole number 0-255, found {n}"));
            }
            vec![*n as u8]
        }
        Some((_, Value::Str(s))) => s.as_bytes().to_vec(),
        Some((_, v @ (Value::Vec(_) | Value::List(_)))) => stream_ops::byte_list("read_frame sync=", v)?,
        Some((_, v)) => {
            return e(format!(
                "{who}: sync= is a byte (0xAA), a list of bytes ([0xAA, 0x55]) or text, found {}",
                v.type_name()
            ))
        }
    };
    if let Some((_, Value::Nothing)) = style_entry(style, "sync") {
        // sync=none: frames start right where the last one ended.
    }
    let count_width = match style_entry(style, "count") {
        None | Some((_, Value::Nothing)) => None,
        Some((_, Value::Str(s))) => Some(match s.as_str() {
            "u8" => 1,
            "u16" => 2,
            "u32" => 4,
            other => {
                return e(format!(
                    "{who}: count= is the type of the length prefix, \"u8\", \"u16\" or \"u32\", found \"{other}\""
                ))
            }
        }),
        Some((_, v)) => {
            return e(format!("{who}: count= is the type of the length prefix (\"u16\"), found {}", v.type_name()))
        }
    };
    if count_width.is_some() {
        if layout.fixed_count.is_some() {
            return e(format!(
                "{who}: with count= the layout describes ONE element -- drop the record count in `{spec}`"
            ));
        }
        if !layout.is_named() && layout.field_count() != 1 {
            return e(format!(
                "{who}: with count= the layout is one element: a single type (\"i16\") or a named \
                 record (\"{{t: u16, v: i16}}\"); `{spec}` has {} fields",
                layout.field_count()
            ));
        }
    }
    let max_len = match style_entry(style, "max_len") {
        None => match count_width {
            Some(4) => 1_000_000,
            Some(w) => (1usize << (8 * w)) - 1,
            None => 0,
        },
        Some((_, v)) => {
            let n = v.as_num().map_err(|_| EvalError {
                msg: format!("{who}: max_len must be a number of elements, found {}", v.type_name()),
            })?;
            if count_width.is_none() {
                return e(format!("{who}: max_len= limits the length prefix, so it needs count="));
            }
            if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
                return e(format!("{who}: max_len must be a whole number >= 0, found {n}"));
            }
            n as usize
        }
    };
    let crc_len = match style_entry(style, "crc_len") {
        None => None,
        Some((_, v)) => {
            let n = v.as_num().map_err(|_| EvalError {
                msg: format!("{who}: crc_len must be a number of bytes, found {}", v.type_name()),
            })?;
            if !n.is_finite() || !(1.0..=64.0).contains(&n) || n.fract() != 0.0 {
                return e(format!("{who}: crc_len must be a whole number of bytes 1-64, found {n}"));
            }
            Some(n as usize)
        }
    };
    let check = match style_entry(style, "crc") {
        None | Some((_, Value::Nothing)) => {
            if crc_len.is_some() {
                return e(format!("{who}: crc_len= goes with crc=<function>"));
            }
            Check::None
        }
        Some((_, Value::Str(s))) if Crc::parse(who, s.as_str()).is_ok() => {
            if crc_len.is_some() {
                return e(format!("{who}: crc_len= is for crc=<your function>; `{s}` has a fixed width"));
            }
            Check::Kind(Crc::parse(who, s.as_str())?)
        }
        Some((_, v @ (Value::Func(_) | Value::Str(_)))) => {
            let name = collections::callable_arg(it, std::slice::from_ref(v), 0, who, "called").map_err(|err| {
                EvalError {
                    msg: format!(
                        "{} -- crc= is a check kind ({KINDS}) or your function taking the whole frame and returning true or false",
                        err.msg
                    ),
                }
            })?;
            let len = crc_len.ok_or_else(|| EvalError {
                msg: format!("{who}: crc=<function> needs crc_len= (how many bytes at the end of a frame are the check)"),
            })?;
            Check::Func { name, len }
        }
        Some((_, v)) => {
            return e(format!("{who}: crc= is a check kind ({KINDS}) or a function, found {}", v.type_name()))
        }
    };
    let over_body = match style_entry(style, "crc_over") {
        None => false,
        Some((_, Value::Str(s))) => match s.as_str() {
            "frame" => false,
            "body" => true,
            other => return e(format!("{who}: crc_over must be \"frame\" (from the sync byte) or \"body\" (after it), found \"{other}\"")),
        },
        Some((_, v)) => return e(format!("{who}: crc_over must be text, found {}", v.type_name())),
    };
    let error_on_bad = match style_entry(style, "on_bad") {
        None => false,
        Some((_, Value::Str(s))) => match s.as_str() {
            "skip" => false,
            "error" => true,
            other => {
                return e(format!(
                    "{who}: on_bad must be \"skip\" (resynchronise, the default) or \"error\", found \"{other}\""
                ))
            }
        },
        Some((_, v)) => return e(format!("{who}: on_bad must be text, found {}", v.type_name())),
    };
    Ok(Opts {
        sync,
        count_width,
        max_len,
        check,
        over_body,
        big: endian_big(style, who)?,
        error_on_bad,
        layout,
    })
}

/// What one pass over the stream found.
enum Found {
    /// Nothing more for now (timeout, or the end of the data).
    Silence,
    /// A candidate failed before its check (impossible length): already
    /// put back, hunt again.
    Rejected,
    /// A whole frame, check not yet verified: `bytes` is sync through
    /// check, `n` the element count.
    Frame { bytes: Vec<u8>, n: usize },
}

fn hunt_and_read(s: &mut Src, o: &Opts, st: &mut Stats) -> R<Found> {
    // 1. Find the sync bytes, counting what is thrown away.
    let mut frame: Vec<u8> = Vec::new();
    if !o.sync.is_empty() {
        let mut window: std::collections::VecDeque<u8> = std::collections::VecDeque::new();
        loop {
            let b = s.upto(1)?;
            let Some(&b) = b.first() else {
                // Silence: the part of a sync pattern seen so far stays unread.
                let held: Vec<u8> = window.into_iter().collect();
                s.unread(&held)?;
                return Ok(Found::Silence);
            };
            window.push_back(b);
            if window.len() > o.sync.len() {
                window.pop_front();
                st.skipped_bytes += 1;
                st.lost_sync = true;
            }
            if window.iter().copied().eq(o.sync.iter().copied()) {
                frame.extend(window.iter());
                break;
            }
        }
    }
    // 2. The length prefix and the rest of the frame.
    let check_len = match &o.check {
        Check::None => 0,
        Check::Kind(k) => k.width(),
        Check::Func { len, .. } => *len,
    };
    let mut n = o.layout.fixed_count.unwrap_or(1);
    if let Some(w) = o.count_width {
        let got = s.upto(w)?;
        frame.extend(&got);
        if got.len() < w {
            return incomplete(s, o, st, frame);
        }
        n = decode_len(&got, o.big);
        if n > o.max_len {
            st.bad_length += 1;
            st.skipped_bytes += 1;
            st.lost_sync = true;
            s.unread(&frame[1..])?;
            return Ok(Found::Rejected);
        }
    }
    let need = n * o.layout.record_size() + check_len;
    let got = s.upto(need)?;
    frame.extend(&got);
    if got.len() < need {
        return incomplete(s, o, st, frame);
    }
    Ok(Found::Frame { bytes: frame, n })
}

/// A frame that stopped part-way (silence, or the end of the data). It is
/// put back whole, so it can still complete -- unless another sync pattern
/// lies inside the bytes held, in which case the stop was probably a stray
/// sync byte with a bogus length, and the genuine frame behind it must not
/// be stuck: skip to that sync and count the abandoned one as `truncated`.
fn incomplete(s: &mut Src, o: &Opts, st: &mut Stats, held: Vec<u8>) -> R<Found> {
    let l = o.sync.len();
    let next = if l == 0 || held.len() <= l {
        None
    } else {
        (1..=held.len() - l).find(|&p| held[p..p + l] == o.sync[..])
    };
    match next {
        Some(p) => {
            st.truncated += 1;
            st.skipped_bytes += p as u64;
            st.lost_sync = true;
            s.unread(&held[p..])?;
            Ok(Found::Rejected)
        }
        None => {
            s.unread(&held)?;
            Ok(Found::Silence)
        }
    }
}

fn decode_len(b: &[u8], big: bool) -> usize {
    let mut v = 0usize;
    if big {
        for &x in b {
            v = (v << 8) | x as usize;
        }
    } else {
        for &x in b.iter().rev() {
            v = (v << 8) | x as usize;
        }
    }
    v
}

fn verify(it: &mut Interp, o: &Opts, frame: &[u8]) -> R<bool> {
    match &o.check {
        Check::None => Ok(true),
        Check::Kind(k) => {
            let w = k.width();
            let body_from = if o.over_body { o.sync.len() } else { 0 };
            let covered = &frame[body_from..frame.len() - w];
            let sent = decode_len(&frame[frame.len() - w..], o.big) as u32;
            Ok(k.compute(covered) == sent)
        }
        Check::Func { name, .. } => {
            let bytes = Value::Vec(Arc::new(frame.iter().map(|&b| b as f64).collect()));
            match it.apply(name, vec![bytes], Vec::new())? {
                Value::Bool(b) => Ok(b),
                other => e(format!(
                    "read_frame: your crc function `{name}` returned {}; it must return true (frame is good) or false",
                    other.type_name()
                )),
            }
        }
    }
}

/// `read_frame(src, layout, [sync=, count=, crc=, crc_over=, max_len=,
/// endian=, on_bad=, timeout=])` -- the next good frame from a byte source,
/// or `none` when none arrives in time.
fn read_frame(it: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let who = "read_frame";
    let h = arg0(args).map_err(|_| EvalError {
        msg: "read_frame(src, layout, sync=, crc=) needs a byte source and a layout".into(),
    })?;
    let spec = match arg_get(args, 1) {
        Some(Value::Str(_)) => text_arg(args, 1)?,
        _ => {
            return e(
                "read_frame(src, layout, ...) needs a layout as text, e.g. \"{id: u8, value: f32}\" \
                 (the same syntax as unpack), plus sync=0xAA and crc=\"crc16-modbus\" as the line needs",
            )
        }
    };
    let o = parse_opts(it, &spec, style)?;
    let _ = handle_key(who, h)?; // not a source: say so before anything else
    let _deadline = stream_ops::call_timeout(who, h, style)?;
    loop {
        // The counters are not locked while this waits for bytes: another
        // source's reader must not stall behind it. Add what was seen after.
        let mut seen = Stats::default();
        let found = {
            let mut s = Src::readable(who, h)?;
            hunt_and_read(&mut s, &o, &mut seen)
        };
        with_stats(who, h, |st| {
            st.bad_length += seen.bad_length;
            st.truncated += seen.truncated;
            st.skipped_bytes += seen.skipped_bytes;
            st.lost_sync |= seen.lost_sync;
        })?;
        let found = found?;
        match found {
            Found::Silence => return Ok(Value::Nothing),
            Found::Rejected => {
                if o.error_on_bad {
                    return e(format!(
                        "{who}: a damaged frame (a length larger than max_len={}, or one cut short by the next sync); \
                         the stream was resynchronised",
                        o.max_len
                    ));
                }
            }
            Found::Frame { bytes, n } => {
                if verify(it, &o, &bytes)? {
                    let check_len = match &o.check {
                        Check::None => 0,
                        Check::Kind(k) => k.width(),
                        Check::Func { len, .. } => *len,
                    };
                    let from = o.sync.len() + o.count_width.unwrap_or(0);
                    let payload = &bytes[from..bytes.len() - check_len];
                    with_stats(who, h, |st| {
                        st.frames += 1;
                        if st.lost_sync {
                            st.resyncs += 1;
                            st.lost_sync = false;
                        }
                    })?;
                    return o.layout.decode(payload, o.big, n, o.count_width.is_none());
                }
                // Bad check: take the first byte as garbage and look again
                // from the next one, so a real frame hiding inside is found.
                let mut s = Src::readable(who, h)?;
                s.unread(&bytes[1..])?;
                with_stats(who, h, |st| {
                    st.bad_crc += 1;
                    st.skipped_bytes += 1;
                    st.lost_sync = true;
                })?;
                if o.error_on_bad {
                    let shown: Vec<String> = bytes.iter().take(16).map(|b| format!("{b:02X}")).collect();
                    return e(format!(
                        "{who}: a frame failed its check ({} bytes: {}{}); the stream was resynchronised",
                        bytes.len(),
                        shown.join(" "),
                        if bytes.len() > 16 { " ..." } else { "" }
                    ));
                }
            }
        }
    }
}

// ------------------------------------------------- hooks for `on frame` (v0.4.43)

/// Check the options of an `on frame(port, layout, ...)` header the way
/// `read_frame` will, so a mistake is reported where the handler is
/// registered and not on its first frame.
pub(crate) fn validate_frame_options(it: &Interp, spec: &str, style: &[(String, Value)]) -> R<()> {
    parse_opts(it, spec, style).map(|_| ())
}

/// The counters of `read_frame` on `h` as (frames delivered, damaged
/// candidates thrown away: bad check + bad length + truncated, bytes
/// skipped). Used to see whether a source has been active, and to report.
pub(crate) fn counters(h: &Value) -> R<(u64, u64, u64)> {
    with_stats("on frame", h, |s| (s.frames, s.bad_crc + s.bad_length + s.truncated, s.skipped_bytes))
}

/// Bytes sit unread in `h` and no frame has formed out of them for the
/// whole abandon time: a frame cut short (the sender stopped or the line
/// dropped bytes). Throw them away and count one `truncated` frame, so the
/// next frame is not read through a stale half. Returns how many bytes.
pub(crate) fn abandon_partial(h: &Value) -> R<usize> {
    let n = stream_ops::available_for("on frame", h)?;
    if n == 0 {
        return Ok(0);
    }
    let got = stream_ops::nonblocking(h, || {
        let _now = matches!(h, Value::Serial(_)).then(|| crate::serial_ops::call_deadline(Instant::now()));
        let mut s = Src::readable("on frame", h)?;
        s.upto(n)
    })?;
    with_stats("on frame", h, |st| {
        st.truncated += 1;
        st.skipped_bytes += got.len() as u64;
        st.lost_sync = true;
    })?;
    Ok(got.len())
}

/// One non-waiting `read_frame` for a handler: a frame, or `none`.
pub(crate) fn poll_frame(
    it: &mut Interp,
    port: &Value,
    spec: &str,
    style: &[(String, Value)],
) -> R<Value> {
    if stream_ops::available_for("on frame", port)? == 0 {
        return Ok(Value::Nothing);
    }
    let mut style: Vec<(String, Value)> = style.iter().filter(|(k, _)| k != "timeout").cloned().collect();
    if matches!(port, Value::Serial(_)) {
        style.push(("timeout".to_string(), Value::Num(0.0)));
    }
    let args = [port.clone(), Value::Str(spec.into())];
    stream_ops::nonblocking(port, || read_frame(it, &args, &style))
}
