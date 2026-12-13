//! Serial ports: real ones (`serial_open`, `serial_ports`) and virtual ones
//! (`serial_pair`, `serial_mock`) so serial code runs with no hardware.
//!
//! Real ports use the `serialport` crate. Reading and writing a port is done
//! by `stream_ops.rs`, the same code that serves files and streams; this
//! module only moves bytes between the wire and the handle's receive buffer.
//!
//! A serial port has no end. Every read waits at most `timeout_ms` for the
//! next byte (a timed-out read from the crate is `ErrorKind::TimedOut` on
//! Windows and Unix, never `Ok(0)`) and then reports "nothing more for now".
//!
//! A virtual port is a queue with a condition variable, so one `spawn`ed
//! worker can wait for what another writes. `corrupt=k` flips bit `k` of
//! the bytes received (bit `k % 8` of byte `k / 8`, as in `toggle_bit`),
//! once.
//!
//! A virtual port is instant by default. With `rate=` (bytes per second) or
//! `baud=` (10 bits per byte) and/or `latency=` (seconds), written bytes
//! arrive on a schedule, as on a cable (v0.4.42). The write itself does not
//! block, and a virtual port never overflows: a real port can.

use std::cell::Cell;
use std::collections::VecDeque;
use std::io::{Read as _, Write as _};
use std::sync::{Arc, Condvar};
use std::sync::Mutex as StdMutex;
use std::time::{Duration, Instant};

use crate::stream_ops::{byte_list, Bits};
use crate::{arg0, display_value, e, style_entry, text_arg, EvalError, Interp, SerialState, Value, R};

thread_local! {
    /// The deadline of the read call in progress, set by `timeout=` on a
    /// reader (v0.4.37). `None` means the port's own `timeout_ms` applies.
    static CALL_DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Restores the previous per-call deadline when dropped, so a deadline
/// never outlives the read it was set for -- on an error path too.
pub(crate) struct DeadlineGuard(Option<Instant>);

impl Drop for DeadlineGuard {
    fn drop(&mut self) {
        CALL_DEADLINE.with(|d| d.set(self.0));
    }
}

/// Bound every wait of the read call that follows to `deadline`.
pub(crate) fn call_deadline(deadline: Instant) -> DeadlineGuard {
    DeadlineGuard(CALL_DEADLINE.with(|d| d.replace(Some(deadline))))
}

/// Has the per-call deadline (if any) passed?
pub(crate) fn deadline_passed() -> bool {
    CALL_DEADLINE.with(|d| d.get()).is_some_and(|d| Instant::now() >= d)
}

/// What a port handle is connected to.
pub(crate) enum Link {
    Real(Box<dyn serialport::SerialPort>),
    Virtual(Virtual),
}

pub(crate) struct Virtual {
    /// Bytes on their way to this port.
    inbox: Arc<Wire>,
    timeout: Duration,
    far: Far,
}

enum Far {
    /// The other end of a `serial_pair`: its inbox.
    Peer(Arc<Wire>),
    /// A `serial_mock` device.
    Device {
        function: Value,
        /// Hand the function whole lines (true) or each write as bytes.
        lines: bool,
        partial: Vec<u8>,
    },
}

#[derive(Default)]
struct Wire {
    queue: StdMutex<Queue>,
    arrived: Condvar,
    pace: Pace,
}

/// When written bytes arrive. Zero and zero is "at once".
#[derive(Clone, Copy, Default)]
struct Pace {
    per_byte: Duration,
    latency: Duration,
}

impl Pace {
    fn instant(self) -> bool {
        self.per_byte.is_zero() && self.latency.is_zero()
    }
}

#[derive(Default)]
struct Queue {
    data: VecDeque<u8>,
    /// Bytes written but not yet due (paced ports only), oldest first.
    flight: VecDeque<(Instant, u8)>,
    /// When the last byte written so far is due.
    last_due: Option<Instant>,
    /// Bytes delivered so far, for `corrupt=`.
    count: u64,
    corrupt: Option<u64>,
}

impl Wire {
    fn new(corrupt: Option<u64>, pace: Pace) -> Arc<Wire> {
        Arc::new(Wire {
            queue: StdMutex::new(Queue { corrupt, ..Queue::default() }),
            arrived: Condvar::new(),
            pace,
        })
    }

    fn deliver(&self, bytes: &[u8]) {
        let mut q = self.queue.lock().unwrap();
        let start = Instant::now() + self.pace.latency;
        let mut due = q.last_due.map_or(start, |d| d.max(start));
        for &b in bytes {
            let flip = match q.corrupt {
                Some(bit) if bit / 8 == q.count => 1u8 << (bit % 8),
                _ => 0,
            };
            if self.pace.instant() {
                q.data.push_back(b ^ flip);
            } else {
                due += self.pace.per_byte;
                q.flight.push_back((due, b ^ flip));
            }
            q.count += 1;
        }
        if !self.pace.instant() {
            q.last_due = Some(due);
        }
        self.arrived.notify_all();
    }
}

impl Queue {
    /// Move the bytes that are due by now to the readable side.
    fn promote(&mut self) {
        if self.flight.is_empty() {
            return;
        }
        let now = Instant::now();
        while self.flight.front().is_some_and(|&(due, _)| due <= now) {
            let (_, b) = self.flight.pop_front().unwrap();
            self.data.push_back(b);
        }
    }
}

/// Move what has arrived into the receive buffer, waiting up to the port's
/// timeout if nothing has. Leaves the buffer empty on a timeout.
pub(crate) fn receive(st: &mut SerialState) -> R<()> {
    let name = &st.port_name;
    match st.port.as_mut() {
        Some(Link::Real(port)) => {
            let waiting = port.bytes_to_read().unwrap_or(0) as usize;
            let mut buf = vec![0u8; waiting.clamp(1, 4096)];
            // A per-call `timeout=` bounds this wait instead of the port's
            // own; the port's setting is put back afterwards. Not tried on
            // hardware.
            let own = port.timeout();
            let left = CALL_DEADLINE.with(|d| d.get()).map(|d| {
                d.saturating_duration_since(Instant::now()).max(Duration::from_millis(1))
            });
            if let Some(left) = left {
                let _ = port.set_timeout(left);
            }
            let got = port.read(&mut buf);
            if left.is_some() {
                let _ = port.set_timeout(own);
            }
            match got {
                Ok(n) => st.rx.extend(&buf[..n]),
                Err(err) if err.kind() == std::io::ErrorKind::TimedOut => {}
                Err(err) => return e(format!("error reading from serial port `{name}`: {err}")),
            }
        }
        Some(Link::Virtual(v)) => {
            let deadline = CALL_DEADLINE.with(|d| d.get()).unwrap_or_else(|| Instant::now() + v.timeout);
            let mut q = v.inbox.queue.lock().unwrap();
            loop {
                q.promote();
                if !q.data.is_empty() {
                    break;
                }
                let now = Instant::now();
                let mut left = deadline.saturating_duration_since(now);
                if left.is_zero() {
                    break;
                }
                // Wake when the next paced byte is due.
                if let Some(&(due, _)) = q.flight.front() {
                    left = left.min(due.saturating_duration_since(now));
                }
                q = v.inbox.arrived.wait_timeout(q, left).unwrap().0;
            }
            st.rx.append(&mut q.data);
        }
        None => {}
    }
    Ok(())
}

/// Bytes waiting on the wire, not yet in the receive buffer.
pub(crate) fn pending(st: &SerialState) -> R<usize> {
    Ok(match st.port.as_ref() {
        Some(Link::Real(port)) => port.bytes_to_read().map_err(|err| EvalError {
            msg: format!("available: could not query serial port `{}`: {err}", st.port_name),
        })? as usize,
        Some(Link::Virtual(v)) => {
            let mut q = v.inbox.queue.lock().unwrap();
            q.promote();
            q.data.len()
        }
        None => 0,
    })
}

/// `serial_flush(port)` -- throw away input that has arrived and not been
/// read (a late reply to a request that timed out). Returns how many bytes
/// were discarded.
fn flush(args: &[Value]) -> R<Value> {
    let h = arg0(args)?;
    let Value::Serial(port) = h else {
        return e(format!(
            "serial_flush: expected a serial port (serial_open, serial_pair or serial_mock), found {}",
            h.type_name()
        ));
    };
    let mut st = port.lock().unwrap();
    crate::serial_check_open(&st)?;
    let mut dropped = st.rx.len();
    st.rx.clear();
    st.bits.discard_partial();
    match st.port.as_mut() {
        Some(Link::Real(p)) => {
            dropped += p.bytes_to_read().unwrap_or(0) as usize;
            p.clear(serialport::ClearBuffer::Input).map_err(|err| EvalError {
                msg: format!("serial_flush: could not clear serial port `{}`: {err}", st.port_name),
            })?;
        }
        Some(Link::Virtual(v)) => {
            let mut q = v.inbox.queue.lock().unwrap();
            // Like a real port: bytes still on their way are not flushed.
            q.promote();
            dropped += q.data.len();
            q.data.clear();
        }
        None => {}
    }
    Ok(Value::Num(dropped as f64))
}

/// Send bytes. For a scripted device, returns what its function must now be
/// called with.
pub(crate) fn send(st: &mut SerialState, who: &str, bytes: &[u8]) -> R<Vec<Value>> {
    let name = &st.port_name;
    let mut requests = Vec::new();
    match st.port.as_mut() {
        Some(Link::Real(port)) => {
            port.write_all(bytes).map_err(|err| EvalError {
                msg: format!("{who}: could not write to serial port `{name}`: {err}"),
            })?;
            // Best effort: a separate step on Windows, harmless elsewhere.
            let _ = port.flush();
        }
        Some(Link::Virtual(v)) => match &mut v.far {
            Far::Peer(wire) => wire.deliver(bytes),
            Far::Device { lines: false, .. } => {
                requests.push(Value::Vec(Arc::new(bytes.iter().map(|&b| b as f64).collect())));
            }
            Far::Device { partial, .. } => {
                partial.extend_from_slice(bytes);
                while let Some(end) = partial.iter().position(|&b| b == b'\n') {
                    let mut line: Vec<u8> = partial.drain(..=end).collect();
                    line.pop();
                    if line.last() == Some(&b'\r') {
                        line.pop();
                    }
                    requests.push(Value::Str(String::from_utf8_lossy(&line).into_owned().into()));
                }
            }
        },
        None => {}
    }
    Ok(requests)
}

/// Run a scripted device on each request and deliver its replies. The port
/// is not locked while the function runs.
pub(crate) fn answer(it: &mut Interp, handle: &Value, requests: Vec<Value>) -> R<()> {
    for request in requests {
        let Value::Serial(port) = handle else { return Ok(()) };
        let (function, inbox) = match port.lock().unwrap().port.as_ref() {
            Some(Link::Virtual(Virtual { inbox, far: Far::Device { function, .. }, .. })) => {
                (function.clone(), inbox.clone())
            }
            _ => return Ok(()),
        };
        let reply = match &function {
            Value::Func(f) => it.call_func_value(f, vec![request])?,
            name => it.apply(&display_value(name), vec![request], Vec::new())?,
        };
        match reply {
            Value::Nothing => {}
            // Text is a line from the device, so it gets its newline.
            Value::Str(s) => {
                inbox.deliver(s.as_bytes());
                if !s.ends_with('\n') {
                    inbox.deliver(b"\n");
                }
            }
            v @ (Value::Vec(_) | Value::List(_)) => inbox.deliver(&byte_list("serial_mock reply", &v)?),
            other => {
                return e(format!(
                    "serial_mock: the device function returned a {}; return text, bytes, or none",
                    other.type_name()
                ))
            }
        }
    }
    Ok(())
}

/// Release the port (a real one closes its OS handle).
pub(crate) fn shut(st: &mut SerialState) {
    st.closed = true;
    st.port = None;
    st.rx.clear();
}

/// `timeout_ms=`, default 1000.
fn timeout_option(who: &str, style: &[(String, Value)]) -> R<Duration> {
    let n = match style_entry(style, "timeout_ms") {
        Some((_, v)) => v.as_num().map_err(|m| EvalError { msg: format!("{who}: timeout_ms {m}") })?,
        None => 1000.0,
    };
    if !n.is_finite() || n < 0.0 {
        return e(format!("{who}: timeout_ms must be a non-negative number, got {n}"));
    }
    Ok(Duration::from_millis(n as u64))
}

/// `corrupt=k`: which received bit to flip.
fn corrupt_option(who: &str, style: &[(String, Value)]) -> R<Option<u64>> {
    match style_entry(style, "corrupt") {
        None | Some((_, Value::Nothing)) => Ok(None),
        Some((_, Value::Num(n))) if n.fract() == 0.0 && *n >= 0.0 => Ok(Some(*n as u64)),
        Some((_, v)) => e(format!(
            "{who}: corrupt= is the number of the bit to flip (0 is the lowest bit of the first \
             byte received), got {}",
            display_value(v)
        )),
    }
}

/// `rate=` (bytes/s) or `baud=` (bits/s, 10 per byte), and `latency=`
/// (seconds before the first byte). Without them a virtual port is instant.
fn pace_option(who: &str, style: &[(String, Value)]) -> R<Pace> {
    let number = |key: &str| -> R<Option<f64>> {
        match style_entry(style, key) {
            None | Some((_, Value::Nothing)) => Ok(None),
            Some((_, v)) => v.as_num().map(Some).map_err(|m| EvalError { msg: format!("{who}: {key} {m}") }),
        }
    };
    let (rate, baud, latency) = (number("rate")?, number("baud")?, number("latency")?);
    if rate.is_some() && baud.is_some() {
        return e(format!("{who}: give rate= (bytes per second) or baud= (bits per second), not both"));
    }
    let bytes_per_second = match (rate, baud) {
        (Some(r), _) if r.is_finite() && r >= 0.001 => Some(r),
        (Some(r), _) => return e(format!("{who}: rate= is bytes per second, at least 0.001, got {r}")),
        (_, Some(b)) if b.is_finite() && b >= 0.01 => Some(b / 10.0),
        (_, Some(b)) => return e(format!("{who}: baud= is bits per second, at least 0.01, got {b}")),
        _ => None,
    };
    let latency = latency.unwrap_or(0.0);
    if !(0.0..=3600.0).contains(&latency) {
        return e(format!("{who}: latency= is in seconds, 0 to 3600, got {latency}"));
    }
    Ok(Pace {
        per_byte: bytes_per_second.map_or(Duration::ZERO, |r| Duration::from_secs_f64(1.0 / r)),
        latency: Duration::from_secs_f64(latency),
    })
}

fn virtual_port(name: &str, link: Virtual) -> Value {
    Value::Serial(Arc::new(StdMutex::new(SerialState {
        port_name: name.to_string(),
        baud_rate: 0,
        port: Some(Link::Virtual(link)),
        closed: false,
        rx: VecDeque::new(),
        bits: Bits::default(),
        reply_owed: false,
    })))
}

/// `serial_pair([timeout_ms=], [corrupt=], [rate=|baud=], [latency=])` -- two
/// connected ports. `corrupt=` damages what the second one receives; the
/// pacing applies in both directions.
fn serial_pair(style: &[(String, Value)]) -> R<Value> {
    let timeout = timeout_option("serial_pair", style)?;
    let pace = pace_option("serial_pair", style)?;
    let a = Wire::new(None, pace);
    let b = Wire::new(corrupt_option("serial_pair", style)?, pace);
    let first = virtual_port("virtual A", Virtual { inbox: a.clone(), timeout, far: Far::Peer(b.clone()) });
    let second = virtual_port("virtual B", Virtual { inbox: b, timeout, far: Far::Peer(a) });
    Ok(Value::List(Arc::new(vec![first, second])))
}

/// `serial_mock(fn, [timeout_ms=], [corrupt=], [lines=true], [rate=|baud=],
/// [latency=])` -- a port with a scripted device on the other end. The pacing
/// applies to what the device sends back.
pub(crate) fn mock(function: Value, style: &[(String, Value)]) -> R<Value> {
    let timeout = timeout_option("serial_mock", style)?;
    let inbox = Wire::new(corrupt_option("serial_mock", style)?, pace_option("serial_mock", style)?);
    let lines = style_entry(style, "lines").map(|(_, v)| crate::truthy(v)).unwrap_or(true);
    let far = Far::Device { function, lines, partial: Vec::new() };
    Ok(virtual_port("virtual device", Virtual { inbox, timeout, far }))
}

pub fn call(f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    match f {
        "serial_open" => serial_open(args, style),
        "serial_ports" => serial_ports(),
        "serial_pair" => serial_pair(style),
        "serial_flush" => flush(args),
        other => e(format!("serial_ops: internal dispatch error, unhandled `{other}`")),
    }
}

/// `serial_open(port, baud_rate, [data_bits=8, stop_bits=1, parity="none",
/// timeout_ms=1000])` — opens a real OS serial port. `data_bits` accepts
/// 5/6/7/8, `stop_bits` accepts 1/2 (no 1.5 — the `serialport` crate's own
/// `StopBits` enum only has `One`/`Two`, so a script asking for 1.5 gets a
/// clear "must be 1 or 2" error rather than silently rounding), `parity`
/// accepts `"none"`/`"even"`/`"odd"` (case-insensitive). `timeout_ms` sets
/// the bound every blocking read below waits for new data before giving up
/// — a serial port has no end of file.
fn serial_open(args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let port_name = text_arg(args, 0)?;
    // `arg0` only for its "no args at all" error message, matching
    // `http_get`/`stream_url`'s own use of the same pairing.
    let _ = arg0(args)?;
    let baud_f = args
        .get(1)
        .ok_or_else(|| EvalError {
            msg: "serial_open: expected a baud rate as the second argument".to_string(),
        })?
        .as_num()
        .map_err(|m| EvalError {
            msg: format!("serial_open: baud rate {m}"),
        })?;
    if !baud_f.is_finite() || baud_f <= 0.0 || baud_f.fract() != 0.0 {
        return e(format!("serial_open: baud_rate must be a positive whole number, got {baud_f}"));
    }
    let baud = baud_f as u32;

    let data_bits = match crate::style_entry(style, "data_bits") {
        Some((_, v)) => {
            let n = v.as_num().map_err(|m| EvalError {
                msg: format!("serial_open: data_bits {m}"),
            })?;
            match n as i64 {
                5 => serialport::DataBits::Five,
                6 => serialport::DataBits::Six,
                7 => serialport::DataBits::Seven,
                8 => serialport::DataBits::Eight,
                other => return e(format!("serial_open: data_bits must be 5, 6, 7, or 8, got {other}")),
            }
        }
        None => serialport::DataBits::Eight,
    };

    let stop_bits = match crate::style_entry(style, "stop_bits") {
        Some((_, v)) => {
            let n = v.as_num().map_err(|m| EvalError {
                msg: format!("serial_open: stop_bits {m}"),
            })?;
            match n as i64 {
                1 => serialport::StopBits::One,
                2 => serialport::StopBits::Two,
                other => {
                    return e(format!(
                        "serial_open: stop_bits must be 1 or 2 (the underlying `serialport` crate has \
                         no 1.5-stop-bit option), got {other}"
                    ))
                }
            }
        }
        None => serialport::StopBits::One,
    };

    let parity = match crate::style_entry(style, "parity") {
        Some((_, v)) => {
            let s = display_value(v).to_lowercase();
            match s.as_str() {
                "none" => serialport::Parity::None,
                "even" => serialport::Parity::Even,
                "odd" => serialport::Parity::Odd,
                other => {
                    return e(format!(
                        "serial_open: parity must be \"none\", \"even\", or \"odd\", got \"{other}\""
                    ))
                }
            }
        }
        None => serialport::Parity::None,
    };

    let timeout = timeout_option("serial_open", style)?;

    let port = serialport::new(port_name.clone(), baud)
        .data_bits(data_bits)
        .stop_bits(stop_bits)
        .parity(parity)
        .timeout(timeout)
        .open()
        .map_err(|err| EvalError {
            msg: format!(
                "serial_open: could not open `{port_name}` at {baud} baud: {err} (check the port \
                 name is correct — `serial_ports()` lists what's currently available on this \
                 machine — and that no other program already has it open)"
            ),
        })?;

    Ok(Value::Serial(Arc::new(StdMutex::new(SerialState {
        port_name,
        baud_rate: baud,
        port: Some(Link::Real(port)),
        closed: false,
        rx: VecDeque::new(),
        bits: Bits::default(),
        reply_owed: false,
    }))))
}

/// `serial_ports()` — lists the short names of every serial device the OS
/// currently reports (e.g. `"COM3"` on Windows, `"/dev/ttyUSB0"` on Linux).
/// A machine with no serial hardware attached honestly returns an empty
/// list — this is a correct result, not treated as an error, per
/// `serialport::available_ports()`'s own documented contract ("not
/// guaranteed that these ports exist or are available even if returned").
fn serial_ports() -> R<Value> {
    match serialport::available_ports() {
        Ok(ports) => {
            let names: Vec<Value> = ports.into_iter().map(|p| Value::Str(p.port_name.into())).collect();
            Ok(Value::List(Arc::new(names)))
        }
        Err(err) => e(format!("serial_ports: could not enumerate serial ports on this machine: {err}")),
    }
}
