//! The queue behind `channel()` (v0.4.37: optionally bounded).
//!
//! A plain `channel()` is unbounded, exactly as before. `channel(cap=N,
//! on_full=...)` holds at most `N` messages and says what a send does when
//! the queue is full:
//!
//! - `"block"` (the default once there is a `cap=`): the sender waits for a
//!   receiver to make room. Nothing is ever lost. `channel_send(ch, v,
//!   timeout=s)` gives up after `s` seconds with an error, so a sender can
//!   never hang forever on a receiver that is gone.
//! - `"drop_oldest"`: the oldest queued message is discarded to make room,
//!   so the queue always holds the most recent `N`. The usual choice for a
//!   live display.
//! - `"drop_newest"`: the new message is discarded.
//! - `"error"`: the send raises an error.
//!
//! Dropping is never silent: `channel_dropped(ch)` counts what was thrown away.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex as StdMutex};
use std::time::{Duration, Instant};

/// How long a blocked send or receive sleeps before it looks again at
/// whether its worker was cancelled.
const SLICE: Duration = Duration::from_millis(20);

use crate::{e, style_entry, EvalError, Value, R};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OnFull {
    Block,
    DropOldest,
    DropNewest,
    Error,
}

impl OnFull {
    pub fn name(self) -> &'static str {
        match self {
            OnFull::Block => "block",
            OnFull::DropOldest => "drop_oldest",
            OnFull::DropNewest => "drop_newest",
            OnFull::Error => "error",
        }
    }
}

pub struct Queue {
    pub items: VecDeque<Value>,
    pub cap: Option<usize>,
    pub on_full: OnFull,
    pub dropped: u64,
}

pub struct Channel {
    pub q: StdMutex<Queue>,
    /// Signalled when a message arrives.
    pub arrived: Condvar,
    /// Signalled when a message leaves (room for a blocked sender).
    pub room: Condvar,
}

impl std::fmt::Debug for Channel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let q = self.q.lock().unwrap();
        f.debug_struct("Channel").field("queued", &q.items.len()).field("cap", &q.cap).finish()
    }
}

impl Channel {
    pub fn unbounded() -> Channel {
        Channel::with(None, OnFull::Block)
    }

    fn with(cap: Option<usize>, on_full: OnFull) -> Channel {
        Channel {
            q: StdMutex::new(Queue { items: VecDeque::new(), cap, on_full, dropped: 0 }),
            arrived: Condvar::new(),
            room: Condvar::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.q.lock().unwrap().items.len()
    }

    /// Take the next message if there is one.
    pub fn try_recv(&self) -> Option<Value> {
        let v = self.q.lock().unwrap().items.pop_front();
        if v.is_some() {
            self.room.notify_one();
        }
        v
    }

    /// Wait for a message; `None` on timeout (`wait == None` waits for ever).
    pub fn recv(&self, wait: Option<Duration>) -> Option<Value> {
        let deadline = wait.map(|d| Instant::now() + d);
        let mut g = self.q.lock().unwrap();
        loop {
            if let Some(v) = g.items.pop_front() {
                drop(g);
                self.room.notify_one();
                return Some(v);
            }
            // A worker being cancelled stops waiting (the caller reports it).
            if crate::cancel::pending() {
                return None;
            }
            match deadline {
                None => g = self.arrived.wait_timeout(g, SLICE).unwrap().0,
                Some(d) => {
                    let now = Instant::now();
                    if now >= d {
                        return None;
                    }
                    g = self.arrived.wait_timeout(g, (d - now).min(SLICE)).unwrap().0;
                }
            }
        }
    }

    /// Queue a message, following the channel's `on_full` rule.
    pub fn send(&self, value: Value, wait: Option<Duration>) -> R<()> {
        let deadline = wait.map(|d| Instant::now() + d);
        let mut g = self.q.lock().unwrap();
        if let Some(cap) = g.cap {
            while g.items.len() >= cap {
                match g.on_full {
                    OnFull::DropOldest => {
                        g.items.pop_front();
                        g.dropped += 1;
                    }
                    OnFull::DropNewest => {
                        g.dropped += 1;
                        return Ok(());
                    }
                    OnFull::Error => {
                        return e(format!(
                            "channel_send: the channel is full ({cap} queued, on_full=\"error\") -- \
                             receive faster, raise cap=, or pick on_full=\"drop_oldest\" to keep the newest"
                        ));
                    }
                    OnFull::Block => {
                        crate::cancel::check()?;
                        match deadline {
                            None => g = self.room.wait_timeout(g, SLICE).unwrap().0,
                            Some(d) => {
                                let now = Instant::now();
                                if now >= d {
                                    return e(format!(
                                        "channel_send: the channel stayed full ({cap} queued) for the whole \
                                         timeout -- nobody is receiving; the message was NOT sent"
                                    ));
                                }
                                g = self.room.wait_timeout(g, (d - now).min(SLICE)).unwrap().0;
                            }
                        }
                    }
                }
            }
        }
        g.items.push_back(value);
        drop(g);
        self.arrived.notify_one();
        Ok(())
    }
}

/// `channel([cap=N], [on_full="block"])`.
pub fn make(style: &[(String, Value)]) -> R<Channel> {
    let cap = match style_entry(style, "cap") {
        None | Some((_, Value::Nothing)) => None,
        Some((_, v)) => {
            let n = v.as_num().map_err(|_| EvalError {
                msg: format!("channel: cap must be a whole number of messages, found {}", v.type_name()),
            })?;
            if !n.is_finite() || n < 1.0 || n.fract() != 0.0 {
                return e(format!("channel: cap must be a whole number >= 1, found {n}"));
            }
            Some(n as usize)
        }
    };
    let policy = style_entry(style, "on_full");
    let on_full = match policy {
        None => OnFull::Block,
        Some((_, Value::Str(s))) => match s.as_str() {
            "block" => OnFull::Block,
            "drop_oldest" => OnFull::DropOldest,
            "drop_newest" => OnFull::DropNewest,
            "error" => OnFull::Error,
            other => {
                return e(format!(
                    "channel: on_full must be \"block\", \"drop_oldest\", \"drop_newest\" or \"error\", found \"{other}\""
                ))
            }
        },
        Some((_, v)) => {
            return e(format!(
                "channel: on_full must be text (\"block\", \"drop_oldest\", \"drop_newest\" or \"error\"), found {}",
                v.type_name()
            ))
        }
    };
    if policy.is_some() && cap.is_none() {
        return e("channel: on_full= says what a full channel does, so it needs cap= -- channel(cap=256, on_full=\"drop_oldest\")");
    }
    Ok(Channel::with(cap, on_full))
}

/// The `timeout=` of `channel_send` / `channel_recv`, in seconds.
pub fn timeout_arg(who: &str, style: &[(String, Value)]) -> R<Option<Duration>> {
    match style_entry(style, "timeout") {
        None => Ok(None),
        Some((_, v)) => {
            let t = v.as_num().map_err(|_| EvalError {
                msg: format!("{who}: timeout must be a number of seconds, found {}", v.type_name()),
            })?;
            if !t.is_finite() || t < 0.0 {
                return e(format!("{who}: timeout must be a finite number of seconds >= 0, found {t}"));
            }
            Ok(Some(Duration::from_secs_f64(t.min(1.0e9))))
        }
    }
}
