//! Whether closing the main window may go ahead, or the page is asked first
//! (it has unsaved tabs).
//!
//! The window must never become impossible to close, so asking has a way out:
//! the page answers every question at once with `close_guard_ack` ("I have it,
//! the dialog is up"). A page that hangs or crashed does not, and the next
//! close request after `ANSWER_TIME` closes the window. Its unsaved tabs are
//! then offered again at the next start (the recovery record).
//!
//! Windows shutdown and log-off do not come through here (they send no close
//! request), so this can not stall them.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// As long as Windows waits before it calls a window "not responding". Shorter,
/// and an impatient second click would close over a page that is only busy.
const ANSWER_TIME: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Guard {
    /// The page has registered its listener and reported at least once.
    ready: bool,
    dirty: bool,
    /// Since when a question is waiting for the page's acknowledgement.
    unanswered: Option<Instant>,
    confirmed: bool,
}

impl Guard {
    /// True: keep the window open and ask the page. False: let it close.
    fn must_ask(&mut self, now: Instant) -> bool {
        if self.confirmed || !self.ready || !self.dirty {
            return false;
        }
        // A second click does not restart the clock, and one made while the
        // dialog is up (question acknowledged) asks again rather than closing.
        let since = *self.unanswered.get_or_insert(now);
        now.duration_since(since) < ANSWER_TIME
    }
}

#[derive(Default)]
pub struct CloseGuard(Mutex<Guard>);

impl CloseGuard {
    fn lock(&self) -> std::sync::MutexGuard<'_, Guard> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Called for `WindowEvent::CloseRequested` on the main window.
pub fn on_close_requested(window: &tauri::Window, guard: &CloseGuard, api: &tauri::CloseRequestApi) {
    if guard.lock().must_ask(Instant::now()) {
        api.prevent_close();
        // If the event cannot be sent it is not acknowledged either, and the
        // next attempt closes.
        let _ = window.emit("qu-close-requested", ());
    }
}

#[tauri::command]
pub fn close_guard_report(dirty: bool, guard: tauri::State<'_, CloseGuard>) {
    let mut g = guard.lock();
    g.ready = true;
    g.dirty = dirty;
}

#[tauri::command]
pub fn close_guard_ack(guard: tauri::State<'_, CloseGuard>) {
    guard.lock().unanswered = None;
}

/// The user chose to close (saved or discarded).
#[tauri::command]
pub fn close_guard_confirm(window: tauri::Window, guard: tauri::State<'_, CloseGuard>) -> Result<(), String> {
    guard.lock().confirmed = true;
    window.close().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard(ready: bool, dirty: bool) -> Guard {
        Guard { ready, dirty, ..Guard::default() }
    }

    #[test]
    fn asks_only_when_the_page_is_ready_and_has_unsaved_work() {
        let now = Instant::now();
        assert!(guard(true, true).must_ask(now));
        assert!(!guard(true, false).must_ask(now));
        assert!(!guard(false, true).must_ask(now), "a page that has not loaded");
        assert!(!guard(false, false).must_ask(now));
    }

    #[test]
    fn a_confirmed_close_goes_through() {
        let mut g = guard(true, true);
        g.confirmed = true;
        assert!(!g.must_ask(Instant::now()));
    }

    #[test]
    fn a_hung_page_cannot_keep_the_window_open() {
        let start = Instant::now();
        let mut g = guard(true, true);
        assert!(g.must_ask(start));
        assert!(g.must_ask(start + Duration::from_secs(3)), "a second click while the page is busy");
        assert!(!g.must_ask(start + ANSWER_TIME), "nobody answered");
    }

    #[test]
    fn clicking_again_while_the_question_is_open_never_closes() {
        let start = Instant::now();
        let mut g = guard(true, true);
        for click in 0..4 {
            assert!(g.must_ask(start + Duration::from_secs(10 * click)));
            g.unanswered = None; // close_guard_ack
        }
    }
}
