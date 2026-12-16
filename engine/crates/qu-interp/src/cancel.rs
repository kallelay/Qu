//! Cooperative cancellation (v0.4.43): `cancel(worker)`, `cancel(h)`.
//!
//! A worker (a `spawn`ed function, or one firing of `every ..., worker=true`)
//! runs in an interpreter of its own whose `interrupt` flag is the token's
//! `flag`. `cancel` sets it; the worker notices at its next statement, and
//! inside the waits that know about it (`wait_any`, `channel_recv`,
//! `channel_send`, `pause(t)`), and unwinds with an error that no `catch`
//! stops but every `finally` sees. The first `finally` the unwinding passes
//! clears `flag`, so the cleanup itself is not interrupted; `requested` is
//! never cleared, so `cancelled(w)` keeps answering.
//!
//! What cannot be interrupted: a native call that is already blocked (a read
//! on a real serial port with a long `timeout_ms=`, a `join` of another
//! worker). The worker stops as soon as that call returns.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::{e, R};

#[derive(Debug)]
pub struct CancelToken {
    /// `cancel` was called. Never cleared.
    pub requested: AtomicBool,
    /// The worker's interrupt flag: set by `cancel`, cleared by the first
    /// `finally` the unwinding reaches.
    pub flag: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Arc<CancelToken> {
        Arc::new(CancelToken { requested: AtomicBool::new(false), flag: Arc::new(AtomicBool::new(false)) })
    }

    /// Ask the worker to stop. `true` if this call is the one that asked.
    pub fn request(&self) -> bool {
        let first = !self.requested.swap(true, Ordering::SeqCst);
        self.flag.store(true, Ordering::SeqCst);
        first
    }

    pub fn is_requested(&self) -> bool {
        self.requested.load(Ordering::SeqCst)
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Arc<CancelToken>>> = const { RefCell::new(None) };
}

/// Makes `token` the cancellation of the code that runs on this thread until
/// the guard drops (the previous one is restored).
pub struct Scope(Option<Arc<CancelToken>>);

impl Drop for Scope {
    fn drop(&mut self) {
        let prev = self.0.take();
        CURRENT.with(|c| *c.borrow_mut() = prev);
    }
}

pub fn enter(token: Arc<CancelToken>) -> Scope {
    Scope(CURRENT.with(|c| c.borrow_mut().replace(token)))
}

/// Is the worker running on this thread being cancelled right now (asked,
/// and not yet at a `finally`)?
pub fn pending() -> bool {
    CURRENT.with(|c| c.borrow().as_ref().is_some_and(|t| t.flag.load(Ordering::Relaxed)))
}

/// For the waits: stop waiting with the same error a statement would give.
pub fn check() -> R<()> {
    if pending() {
        return e("interrupted");
    }
    Ok(())
}
