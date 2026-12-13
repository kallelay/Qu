//! `scpi` (v0.4.42): one query to an instrument on a serial port (real or
//! virtual) or a TCP connection, and its reply.
//!
//! The failure this is built against is a wrong number that looks right: a
//! reply cut short by a timeout, a late reply to an earlier query, a garbled
//! line, or an instrument's "overrange" code. Each is an error here.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use crate::stream_ops::{self, Src};
use crate::{arg0, e, serial_ops, style_entry, text_arg, EvalError, Interp, Value, R};

const WHO: &str = "scpi";

/// How long to wait on TCP when no `timeout=` is given. A serial port has its
/// own `timeout_ms`; a socket has none and would wait for ever.
const TCP_SILENCE: Duration = Duration::from_secs(1);

enum Reply {
    Text,
    Number,
    Int,
    Numbers,
    Bool,
    /// The name of the user's own function.
    Func(Value),
}

struct Opts {
    /// Bound on one attempt's whole reply; `None`: bound on silence only.
    timeout: Option<Duration>,
    send_end: String,
    reply_end: Vec<u8>,
    retries: usize,
    max_len: usize,
    reply: Reply,
}

/// Why an attempt failed.
enum Failure {
    /// Nothing, or not all of it: a reply may still be on the way.
    Late(String),
    /// A whole line arrived and it is not what was asked for.
    Bad(String),
}

fn shown(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut s: String = text.chars().take(60).collect();
    if s.len() < text.len() {
        s.push_str("...");
    }
    format!("\"{}\"", s.escape_debug())
}

fn options(it: &mut Interp, style: &[(String, Value)]) -> R<Opts> {
    const KEYS: &[&str] = &["reply", "timeout", "terminator", "reply_terminator", "retries", "max_len"];
    if let Some((k, _)) = style.iter().find(|(k, _)| !KEYS.contains(&k.as_str())) {
        return e(format!(
            "{WHO}: unknown keyword argument `{k}=` -- {WHO} reads {}",
            KEYS.iter().map(|a| format!("`{a}=`")).collect::<Vec<_>>().join(", ")
        ));
    }
    let number = |key: &str| -> R<Option<f64>> {
        match style_entry(style, key) {
            None | Some((_, Value::Nothing)) => Ok(None),
            Some((_, v)) => v.as_num().map(Some).map_err(|m| EvalError { msg: format!("{WHO}: {key} {m}") }),
        }
    };
    let timeout = match number("timeout")? {
        None => None,
        Some(t) if t.is_finite() && t >= 0.0 => Some(Duration::from_secs_f64(t.min(1.0e9))),
        Some(t) => return e(format!("{WHO}: timeout must be a finite number of seconds >= 0, found {t}")),
    };
    let whole = |key: &str, default: usize, least: usize| -> R<usize> {
        match number(key)? {
            None => Ok(default),
            Some(n) if n.fract() == 0.0 && n >= least as f64 && n <= 1.0e9 => Ok(n as usize),
            Some(n) => e(format!("{WHO}: {key} must be a whole number >= {least}, got {n}")),
        }
    };
    let text = |key: &str| -> R<Option<String>> {
        match style_entry(style, key) {
            None | Some((_, Value::Nothing)) => Ok(None),
            Some((_, Value::Str(s))) if !s.is_empty() => Ok(Some(s.to_string())),
            Some(_) => e(format!("{WHO}: {key}= is a non-empty text such as \"\\r\\n\"")),
        }
    };
    let send_end = text("terminator")?.unwrap_or_else(|| "\n".to_string());
    let reply_end = text("reply_terminator")?.unwrap_or_else(|| send_end.clone()).into_bytes();
    let reply = match style_entry(style, "reply") {
        None | Some((_, Value::Nothing)) => Reply::Text,
        Some((_, v)) => match v {
            Value::Str(s) if &**s == "text" => Reply::Text,
            Value::Str(s) if &**s == "number" => Reply::Number,
            Value::Str(s) if &**s == "int" => Reply::Int,
            Value::Str(s) if &**s == "numbers" => Reply::Numbers,
            Value::Str(s) if &**s == "bool" => Reply::Bool,
            Value::Func(_) => Reply::Func(v.clone()),
            Value::Str(s) if it.has_user_fn(s) => Reply::Func(v.clone()),
            _ => {
                return e(format!(
                    "{WHO}: reply= is \"text\", \"number\", \"int\", \"numbers\", \"bool\" or a \
                     function of the reply text, got {}",
                    crate::display_value(v)
                ))
            }
        },
    };
    Ok(Opts {
        timeout,
        send_end,
        reply_end,
        retries: whole("retries", 0, 0)?,
        max_len: whole("max_len", 65536, 1)?,
        reply,
    })
}

/// One byte of the reply, waiting until `deadline` (or, without one, for the
/// port's own silence limit). `None`: nothing came.
fn pull(port: &Value, deadline: Option<Instant>) -> R<Option<u8>> {
    let _guard = match (port, deadline) {
        (Value::Serial(_), Some(d)) => Some(serial_ops::call_deadline(d)),
        _ => None,
    };
    let mut s = Src::readable(WHO, port)?;
    if let Src::Tcp(st) = &mut s {
        if st.rx.is_empty() {
            let wait = match deadline {
                Some(d) => d.saturating_duration_since(Instant::now()),
                None => TCP_SILENCE,
            };
            // Zero would mean "no timeout" to the socket.
            st.stream
                .set_read_timeout(Some(wait.max(Duration::from_millis(1))))
                .map_err(|err| EvalError { msg: format!("{WHO}: {}: {err}", st.peer) })?;
        }
    }
    let got = s.upto(1);
    if let Src::Tcp(st) = &s {
        let _ = st.stream.set_read_timeout(None);
    }
    Ok(got?.first().copied())
}

fn reply_owed(port: &Value, set: Option<bool>) -> bool {
    let apply = |flag: &mut bool| {
        let was = *flag;
        if let Some(v) = set {
            *flag = v;
        }
        was
    };
    match port {
        Value::Serial(h) => apply(&mut h.lock().unwrap().reply_owed),
        Value::TcpConn(h) => apply(&mut h.lock().unwrap().reply_owed),
        _ => false,
    }
}

/// Throw away input that is not the answer to what is about to be asked, and
/// say so. After a timeout, also wait for the line to go quiet, so that a
/// late reply is not taken for the next one.
fn discard_stale(it: &mut Interp, port: &Value, o: &Opts) -> R<()> {
    let mut gone = Vec::new();
    let mut count = 0usize;
    let mut keep = |bytes: &[u8]| {
        count += bytes.len();
        let room = 60usize.saturating_sub(gone.len());
        gone.extend_from_slice(&bytes[..bytes.len().min(room)]);
    };
    let waiting = stream_ops::available_for(WHO, port)?;
    if waiting > 0 {
        let bytes = Src::readable(WHO, port)?.upto(waiting)?;
        keep(&bytes);
    }
    if reply_owed(port, None) {
        let started = Instant::now();
        while let Some(b) = pull(port, o.timeout.map(|t| Instant::now() + t))? {
            keep(&[b]);
            let limit = o.timeout.unwrap_or(TCP_SILENCE).saturating_mul(4).max(TCP_SILENCE);
            if started.elapsed() > limit {
                return e(format!(
                    "{WHO}: timeout: an earlier query timed out and the port has not gone quiet since \
                     ({count} bytes discarded) -- is the instrument streaming?"
                ));
            }
        }
        reply_owed(port, Some(false));
    }
    if count > 0 {
        let _ = writeln!(it.out, "  note: scpi: discarded {count} stale byte(s) before sending: {}", shown(&gone));
    }
    Ok(())
}

/// Read up to and including the terminator; the terminator is not returned.
fn read_reply(port: &Value, o: &Opts) -> R<Result<Vec<u8>, Failure>> {
    let deadline = o.timeout.map(|t| Instant::now() + t);
    let mut got = Vec::new();
    loop {
        let timed_out = deadline.is_some_and(|d| Instant::now() >= d);
        // Past the deadline, bytes that have arrived do not extend it.
        let byte = if timed_out && !got.is_empty() { None } else { pull(port, deadline)? };
        let Some(b) = byte else {
            return Ok(Err(Failure::Late(if got.is_empty() {
                "no reply".to_string()
            } else {
                format!(
                    "the reply was cut short: {} arrived, but not the terminator {}",
                    shown(&got),
                    shown(&o.reply_end)
                )
            })));
        };
        got.push(b);
        if got.ends_with(&o.reply_end) {
            got.truncate(got.len() - o.reply_end.len());
            return Ok(Ok(got));
        }
        if got.len() > o.max_len {
            return Ok(Err(Failure::Late(format!(
                "more than max_len={} bytes arrived without the terminator {}",
                o.max_len,
                shown(&o.reply_end)
            ))));
        }
    }
}

/// A decimal number, or why not. SCPI's codes for overrange and "not a
/// number" are numbers on the wire and must not pass as readings.
fn number(text: &str) -> Result<f64, String> {
    let t = text.trim();
    let v: f64 = t.parse().map_err(|_| format!("{} is not a number", shown(t.as_bytes())))?;
    if v.is_infinite() && !t.to_ascii_lowercase().contains("inf") {
        return Err(format!("{} is too large for a number", shown(t.as_bytes())));
    }
    if v.abs() == 9.9e37 || v == 9.91e37 {
        return Err(format!(
            "the instrument answered {t}, the SCPI code for overrange (9.9E37) or not-a-number \
             (9.91E37), not a reading"
        ));
    }
    Ok(v)
}

fn parse(it: &mut Interp, bytes: &[u8], o: &Opts) -> R<Result<Value, Failure>> {
    let bad = |m: String| Ok(Err(Failure::Bad(m)));
    let Ok(text) = std::str::from_utf8(bytes) else {
        return bad(format!("the reply is not text: {}", shown(bytes)));
    };
    let text = text.trim();
    if text.len() > 1 && text.starts_with('#') && text.as_bytes()[1].is_ascii_digit() {
        return e(format!(
            "{WHO}: bad reply: the reply is a binary block ({}), which scpi does not read -- use write_line \
             and read_bytes",
            shown(bytes)
        ));
    }
    Ok(Ok(match &o.reply {
        Reply::Text => Value::Str(text.to_string().into()),
        Reply::Number => match number(text) {
            Ok(v) => Value::Num(v),
            Err(m) => return bad(m),
        },
        Reply::Int => match number(text) {
            Ok(v) if v.fract() == 0.0 && v.abs() <= 9_007_199_254_740_992.0 => Value::Num(v),
            Ok(_) => return bad(format!("{} is not a whole number", shown(text.as_bytes()))),
            Err(m) => return bad(m),
        },
        Reply::Numbers => {
            let mut values = Vec::new();
            for (i, field) in text.split(',').enumerate() {
                match number(field) {
                    Ok(v) => values.push(v),
                    Err(m) => return bad(format!("field {i} of {}: {m}", shown(text.as_bytes()))),
                }
            }
            Value::Vec(std::sync::Arc::new(values))
        }
        Reply::Bool => match text.to_ascii_uppercase().as_str() {
            "1" | "ON" => Value::Bool(true),
            "0" | "OFF" => Value::Bool(false),
            _ => return bad(format!("{} is not 0, 1, ON or OFF", shown(text.as_bytes()))),
        },
        Reply::Func(f) => {
            let arg = vec![Value::Str(text.to_string().into())];
            match f {
                Value::Func(f) => it.call_func_value(f, arg)?,
                name => it.apply(&crate::display_value(name), arg, Vec::new())?,
            }
        }
    }))
}

/// `scpi(port, command, [reply="text", timeout=, terminator="\n",
/// reply_terminator=, retries=0, max_len=65536])`.
pub(crate) fn call(it: &mut Interp, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    let port = arg0(args).map_err(|_| EvalError {
        msg: "scpi(port, command) needs a serial port or TCP connection and a command".into(),
    })?;
    if !matches!(port, Value::Serial(_) | Value::TcpConn(_)) {
        return e(format!(
            "{WHO}: expected a serial port (serial_open, serial_pair, serial_mock) or a TCP \
             connection (tcp_connect), found {}",
            port.type_name()
        ));
    }
    let command = text_arg(args, 1)?;
    if args.len() > 2 {
        return e(format!("{WHO}(port, command) takes two positional arguments; the rest are named"));
    }
    let o = options(it, style)?;
    let line = if command.ends_with(&o.send_end) { command.clone() } else { format!("{command}{}", o.send_end) };
    let attempts = o.retries + 1;
    let mut last = String::new();
    let mut kind = "bad reply";
    for attempt in 1..=attempts {
        discard_stale(it, port, &o)?;
        stream_ops::send_bytes(it, WHO, port, line.as_bytes())?;
        let outcome = match read_reply(port, &o)? {
            Ok(bytes) => parse(it, &bytes, &o)?,
            Err(f) => Err(f),
        };
        match outcome {
            Ok(value) => return Ok(value),
            Err(Failure::Late(m)) => {
                reply_owed(port, Some(true));
                last = m;
                kind = "timeout";
            }
            Err(Failure::Bad(m)) => {
                last = m;
                kind = "bad reply";
            }
        }
        if attempt < attempts {
            let _ = writeln!(it.out, "  note: scpi: attempt {attempt} of {attempts} at {command:?} failed ({last}); asking again");
        }
    }
    let tried = if attempts > 1 { format!(" after {attempts} attempts") } else { String::new() };
    let hint = if last == "no reply" { " (a command that has no reply is sent with write_line)" } else { "" };
    e(format!("{WHO}: {kind}: {command:?} failed{tried}: {last}{hint}"))
}
