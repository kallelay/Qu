//! Async tier (iii), v0.4.43: event sources for `on`, worker timers, `cancel`
//! and `wait until <condition>`.
//!
//! There is no event loop and no new scheduler. `run_for(d)` and
//! `wait until` were already the places where Qu lets time pass; they now
//! also *pump* the event sources (`on frame`, `on timeout`) and reap worker
//! timers while they wait. Outside those two calls nothing is read from a
//! port, exactly as before.
//!
//! What is counted, never silent:
//! - a damaged frame (bad check, impossible length, cut short) is counted by
//!   `read_frame` (`frame_stats`) and never reaches the handler; `run_for`
//!   prints how many it threw away;
//! - a worker firing skipped because the previous one is still running is
//!   counted (`handler_stats(h).skipped`, `run_for_stats().skipped_times`)
//!   and printed;
//! - a worker firing still running when `run_for` ends is cancelled and said
//!   so; one that will not stop is an error.

use super::*;
use crate::cancel::CancelToken;
use qu_syntax::{Arg, OnCount};

/// Frames one handler may take per pump before the others get a turn.
const FRAMES_PER_PUMP: usize = 64;

/// The default time a partly received frame may sit before it is abandoned.
const DEFAULT_ABANDON_S: f64 = 1.0;

/// How long, after a cancel request, a worker may take to stop before
/// `run_for` reports it as stuck.
const STOP_GRACE: Duration = Duration::from_secs(2);

use std::time::{Duration, Instant};

/// What a port has been doing, shared by every handler on it.
pub(crate) struct PortWatch {
    last_activity: Option<Instant>,
    last_avail: usize,
    last_mark: (u64, u64, u64),
    /// Counts bursts of activity: a quiet handler is armed again when this
    /// differs from what it saw when it last fired.
    arrivals: u64,
    cycle: u64,
}

pub(crate) enum SourceKind {
    Frame { port: Value, layout: String, style: Vec<(String, Value)>, abandon_s: f64, watch: Arc<StdMutex<PortWatch>> },
    Quiet { port: Value, quiet_s: f64, seen: u64, watch: Arc<StdMutex<PortWatch>> },
}

pub(crate) struct SourceHandler {
    label: Arc<str>,
    kind: SourceKind,
    param: Option<String>,
    body: Arc<Vec<Stmt>>,
    control: Arc<StdMutex<TimerState>>,
    busy: bool,
    named: bool,
    /// `read_frame` counters and firings when the current run began, for the
    /// summary of what this run delivered and what it threw away.
    base: (u64, u64, u64),
    fired0: u64,
}

/// One running firing of a worker timer.
pub(crate) struct WorkerRun {
    handle: WorkerHandle,
    token: Arc<CancelToken>,
}

/// What `run_core` needs to know.
pub(crate) struct RunSpec<'a> {
    pub label: &'static str,
    pub duration: f64,
    pub pace: Option<f64>,
    pub tolerance: f64,
    pub overrun: Option<String>,
    pub report: bool,
    /// The run follows the wall clock only because sources or workers need it.
    pub forced_real_time: bool,
    pub drain: f64,
    pub until: Option<&'a Expr>,
}

pub(crate) struct RunOutcome {
    pub fired: i64,
    pub satisfied: bool,
}

fn byte_source_check(label: &str, v: &Value) -> R<()> {
    acq_ops::counters(v).map(|_| ()).map_err(|_| EvalError {
        msg: format!(
            "`{label}`: the first argument must be a byte source (a serial port, TCP connection, stream, file or process), found {}",
            v.type_name()
        ),
    })
}

/// When each registered timer is due next while a server runs; `None` once it
/// is over.
pub(crate) struct ServeTimers {
    due: Vec<Option<Instant>>,
}

impl Interp {
    // ------------------------------------------------------------ registering

    /// `on frame(port, layout, ...)` / `on timeout(port, seconds)`.
    pub(crate) fn register_source(
        &mut self,
        call: &Expr,
        param: Option<&str>,
        name: Option<&str>,
        count: Option<&OnCount>,
        body: &[Stmt],
    ) -> R<()> {
        let Expr::Call { callee, args } = call else {
            return e("`on frame` / `on timeout` take their arguments in parentheses: `on frame(port, layout, ...)`");
        };
        let Expr::Name(word) = callee.as_ref() else {
            return e("`on frame` / `on timeout` take their arguments in parentheses");
        };
        let label = format!("on {}", diagram::expr_label(call));
        let mut pos: Vec<Value> = Vec::new();
        let mut style: Vec<(String, Value)> = Vec::new();
        for a in args {
            match a {
                Arg::Pos(x) => pos.push(self.eval(x)?),
                Arg::Named(k, x) => style.push((k.clone(), self.eval(x)?)),
            }
        }
        let port = pos.first().cloned().ok_or_else(|| EvalError {
            msg: format!("`{label}`: the first argument is the port or connection to listen to"),
        })?;
        byte_source_check(&label, &port)?;
        let left = self.handler_count(&label, count)?;
        let watch = self.watch_for(&port)?;
        let kind = match word.as_str() {
            "frame" => {
                if pos.len() != 2 {
                    return e(format!(
                        "`{label}`: `on frame(port, layout, sync=, crc=, ...)` takes the port and the layout of one frame, e.g. `on frame(rx, \"{{id: u8, v: f32}}\", sync=0xAA, crc=\"crc16-modbus\")`"
                    ));
                }
                let Value::Str(layout) = &pos[1] else {
                    return e(format!("`{label}`: the layout is text such as \"{{id: u8, v: f32}}\", found {}", pos[1].type_name()));
                };
                let mut abandon_s = DEFAULT_ABANDON_S;
                if let Some((_, v)) = style_entry(&style, "timeout") {
                    abandon_s = v.as_num().map_err(|_| EvalError {
                        msg: format!(
                            "`{label}`: timeout= is how many seconds a half-received frame may wait before it is thrown away and counted, found {}",
                            v.type_name()
                        ),
                    })?;
                    if !(abandon_s > 0.0 && abandon_s.is_finite()) {
                        return e(format!("`{label}`: timeout= must be a number of seconds above 0, found {abandon_s}"));
                    }
                }
                acq_ops::validate_frame_options(self, layout.as_str(), &style)?;
                SourceKind::Frame { port, layout: layout.as_str().to_string(), style, abandon_s, watch }
            }
            _ => {
                if pos.len() != 2 || !style.is_empty() {
                    return e(format!(
                        "`{label}`: `on timeout(port, seconds)` takes the port and how long it may stay quiet, e.g. `on timeout(rx, 0.5)`"
                    ));
                }
                let quiet_s = pos[1].as_num().map_err(|_| EvalError {
                    msg: format!("`{label}`: the quiet time is a number of seconds (or `0.5 s`), found {}", pos[1].type_name()),
                })?;
                if !(quiet_s > 0.0 && quiet_s.is_finite()) {
                    return e(format!("`{label}`: the quiet time must be above 0 seconds, found {quiet_s}"));
                }
                SourceKind::Quiet { port, quiet_s, seen: u64::MAX, watch }
            }
        };
        let control = TimerState::handler(&label, left);
        if let Some(h) = name {
            self.bind_handler(h, &control)?;
        }
        self.handler_log.push((label.clone(), control.clone()));
        self.sources.push(SourceHandler {
            label: label.into(),
            kind,
            param: param.map(str::to_string),
            body: Arc::new(body.to_vec()),
            control,
            busy: false,
            named: name.is_some(),
            base: (0, 0, 0),
            fired0: 0,
        });
        Ok(())
    }

    /// The watch shared by every handler on `port`.
    fn watch_for(&self, port: &Value) -> R<Arc<StdMutex<PortWatch>>> {
        let key = acq_ops::port_key(port);
        for s in &self.sources {
            let (p, w) = match &s.kind {
                SourceKind::Frame { port, watch, .. } | SourceKind::Quiet { port, watch, .. } => (port, watch),
            };
            if acq_ops::port_key(p) == key {
                return Ok(w.clone());
            }
        }
        Ok(Arc::new(StdMutex::new(PortWatch {
            last_activity: None,
            last_avail: 0,
            last_mark: acq_ops::counters(port)?,
            arrivals: 0,
            cycle: 0,
        })))
    }

    fn source_enabled(&self, i: usize) -> (bool, bool) {
        let st = self.sources[i].control.lock().unwrap();
        (st.removed, st.running && !st.used_up())
    }

    pub(crate) fn sources_active(&self) -> bool {
        self.sources.iter().any(|s| {
            let st = s.control.lock().unwrap();
            !st.removed
        })
    }

    // ---------------------------------------------------------------- pumping

    /// Look at every event source once and run the handlers whose event
    /// has happened.
    pub(crate) fn pump_sources(&mut self) -> R<()> {
        if self.sources.is_empty() {
            return Ok(());
        }
        self.sources_pumped += 1;
        if self.source_depth == 0 {
            self.sources.retain(|s| !s.control.lock().unwrap().removed);
        }
        self.pump_cycle += 1;
        let cycle = self.pump_cycle;
        let mut i = 0;
        while i < self.sources.len() {
            let (removed, enabled) = self.source_enabled(i);
            if removed {
                i += 1;
                continue;
            }
            let (port, watch) = match &self.sources[i].kind {
                SourceKind::Frame { port, watch, .. } | SourceKind::Quiet { port, watch, .. } => {
                    (port.clone(), watch.clone())
                }
            };
            Self::refresh_watch(&port, &watch, cycle)?;
            if enabled && !self.sources[i].busy {
                match &self.sources[i].kind {
                    SourceKind::Frame { .. } => self.pump_frames(i)?,
                    SourceKind::Quiet { .. } => self.pump_quiet(i)?,
                }
            }
            i += 1;
        }
        Ok(())
    }

    /// Note whether bytes arrived on `port` since the last look.
    fn refresh_watch(port: &Value, watch: &Arc<StdMutex<PortWatch>>, cycle: u64) -> R<()> {
        let mut w = watch.lock().unwrap();
        if w.cycle == cycle {
            return Ok(());
        }
        w.cycle = cycle;
        let avail = stream_ops::available_for("on frame", port)?;
        let mark = acq_ops::counters(port)?;
        let now = Instant::now();
        if w.last_activity.is_none() {
            w.last_activity = Some(now);
        }
        if avail > w.last_avail || mark != w.last_mark {
            w.last_activity = Some(now);
            w.arrivals += 1;
        }
        w.last_avail = avail;
        w.last_mark = mark;
        Ok(())
    }

    /// After a handler read from `port`: take its own reads as the new
    /// baseline, so reading is not mistaken for arriving.
    fn settle_watch(port: &Value, watch: &Arc<StdMutex<PortWatch>>, before: usize) -> R<()> {
        let avail = stream_ops::available_for("on frame", port)?;
        let mark = acq_ops::counters(port)?;
        let mut w = watch.lock().unwrap();
        if avail > before {
            // more arrived while the handler ran
            w.last_activity = Some(Instant::now());
            w.arrivals += 1;
        }
        w.last_avail = avail;
        w.last_mark = mark;
        Ok(())
    }

    fn pump_frames(&mut self, i: usize) -> R<()> {
        let SourceKind::Frame { port, layout, style, abandon_s, watch } = &self.sources[i].kind else {
            return Ok(());
        };
        let (port, layout, style, abandon_s, watch) =
            (port.clone(), layout.clone(), style.clone(), *abandon_s, watch.clone());
        let before = watch.lock().unwrap().last_avail;
        let mut taken = 0;
        while taken < FRAMES_PER_PUMP {
            let v = acq_ops::poll_frame(self, &port, &layout, &style)?;
            if matches!(v, Value::Nothing) {
                break;
            }
            taken += 1;
            self.fire_source(i, v)?;
            let (removed, enabled) = self.source_enabled(i);
            if removed || !enabled {
                break;
            }
        }
        // Bytes that stay unread and form no frame: a frame cut short.
        if taken < FRAMES_PER_PUMP {
            let stalled = {
                let w = watch.lock().unwrap();
                w.last_activity.is_some_and(|t| t.elapsed().as_secs_f64() >= abandon_s)
            };
            if stalled {
                acq_ops::abandon_partial(&port)?;
            }
        }
        Self::settle_watch(&port, &watch, before)
    }

    fn pump_quiet(&mut self, i: usize) -> R<()> {
        let SourceKind::Quiet { quiet_s, seen, watch, .. } = &self.sources[i].kind else {
            return Ok(());
        };
        let (quiet_s, seen, watch) = (*quiet_s, *seen, watch.clone());
        let (arrivals, quiet_for) = {
            let w = watch.lock().unwrap();
            (w.arrivals, w.last_activity.map_or(0.0, |t| t.elapsed().as_secs_f64()))
        };
        if arrivals != seen && quiet_for >= quiet_s {
            if let SourceKind::Quiet { seen, .. } = &mut self.sources[i].kind {
                *seen = arrivals;
            }
            self.fire_source(i, Value::Num(quiet_for))?;
        }
        Ok(())
    }

    /// Run handler `i`'s body: module scope plus its parameter.
    fn fire_source(&mut self, i: usize, value: Value) -> R<()> {
        if self.on_depth >= 32 {
            return e(format!("`{}`: more than 32 handlers triggered one another", self.sources[i].label));
        }
        let body = self.sources[i].body.clone();
        let param = self.sources[i].param.clone();
        self.push_call_frame(1)?;
        {
            let mut st = self.sources[i].control.lock().unwrap();
            st.count_firing();
        }
        self.handler_frames.push(self.frames.len() - 1);
        if let Some(p) = param {
            self.frames.last_mut().expect("just pushed").insert(p, value);
        }
        self.sources[i].busy = true;
        self.source_depth += 1;
        self.on_depth += 1;
        let line = self.current_line;
        let ret = self.ret.take();
        let signal = self.loop_signal.take();
        let depth = std::mem::replace(&mut self.loop_depth, 0);
        let r = self.exec_block(&body);
        self.ret = ret;
        self.loop_signal = signal;
        self.loop_depth = depth;
        self.on_depth -= 1;
        self.source_depth -= 1;
        self.sources[i].busy = false;
        self.handler_frames.pop();
        self.pop_call_frame();
        {
            let h = &self.sources[i];
            let mut st = h.control.lock().unwrap();
            if !h.named && st.used_up() {
                st.removed = true;
            }
        }
        if r.is_ok() {
            self.current_line = line;
        }
        r
    }

    /// For a host that has just finished a whole script: `on frame` /
    /// `on timeout` handlers that exist but that `run_for` / `wait until`
    /// never pumped.
    pub(crate) fn unrun_source_warning(&self) -> Option<String> {
        if self.sources_pumped > 0 {
            return None;
        }
        let idle: Vec<String> = self
            .sources
            .iter()
            .filter(|s| !s.control.lock().unwrap().removed)
            .map(|s| format!("`{}`", s.label))
            .collect();
        if idle.is_empty() {
            return None;
        }
        Some(format!(
            "warning: {} event handler(s) never ran because `run_for` / `wait until` was never called: {}. A source is only read while one of them waits.",
            idle.len(),
            idle.join(", ")
        ))
    }

    // ----------------------------------------------------------------- workers

    /// Start one firing of a worker timer on its own thread.
    fn start_worker_run(&mut self, body: &[Stmt], what: &str) -> R<WorkerRun> {
        self.check_no_ref_alias_crosses_worker_boundary(what)?;
        let env_snapshot = self.visible_env_snapshot();
        let methods_snapshot = self.methods.clone();
        let lambdas_snapshot = self.lambdas.clone();
        let seed = self.rng.next_u64();
        let typed_any = self.typed_any;
        let types_snapshot = self.visible_types();
        let body = body.to_vec();
        let token = CancelToken::new();
        let t2 = token.clone();
        let limits = self.limits();
        let handle = WorkerHandle::spawn_cancellable(token.clone(), move || {
            let _scope = cancel::enter(t2.clone());
            let mut worker = limits.worker();
            worker.env = env_snapshot;
            worker.typed_any = typed_any;
            worker.global_types = types_snapshot;
            worker.methods = methods_snapshot;
            worker.lambdas = lambdas_snapshot;
            worker.rng = Rng::new(seed);
            worker.interrupt = Some(t2.flag.clone());
            worker.cancel_token = Some(t2.clone());
            worker.exec_block(&body).map(|_| Value::Nothing)
        });
        Ok(WorkerRun { handle, token })
    }

    /// Collect the firings that have finished; the first error is returned.
    fn reap_workers(&mut self, inflight: &mut [Option<WorkerRun>], timers: &[TimerDef]) -> R<()> {
        for (idx, slot) in inflight.iter_mut().enumerate() {
            if slot.as_ref().is_some_and(|r| r.handle.is_done()) {
                let run = slot.take().expect("checked");
                if let Some(c) = &timers[idx].control {
                    c.lock().unwrap().inflight = None;
                }
                run.handle.join()?;
            }
        }
        Ok(())
    }

    /// The run is over (or failed): wait for firings still going, cancel what
    /// outlasts `drain`, and say so. Returns the cancelled count and a stuck
    /// worker's name, if one will not stop.
    fn drain_workers(
        &mut self,
        inflight: &mut [Option<WorkerRun>],
        timers: &[TimerDef],
        drain: f64,
        fail_fast: bool,
    ) -> (Vec<usize>, Option<String>, Option<EvalError>) {
        let mut cancelled = Vec::new();
        let mut stuck = None;
        let mut failure: Option<EvalError> = None;
        let wait_until = Instant::now() + if fail_fast { Duration::ZERO } else { Duration::from_secs_f64(drain.min(1e6)) };
        loop {
            let busy = inflight.iter().flatten().any(|r| !r.handle.is_done());
            if !busy || Instant::now() >= wait_until {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        for (idx, slot) in inflight.iter().enumerate() {
            if let Some(run) = slot {
                if !run.handle.is_done() {
                    run.token.request();
                    cancelled.push(idx);
                }
            }
        }
        let stop_by = Instant::now() + STOP_GRACE;
        loop {
            let busy = inflight.iter().flatten().any(|r| !r.handle.is_done());
            if !busy || Instant::now() >= stop_by {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        for (idx, slot) in inflight.iter_mut().enumerate() {
            if let Some(run) = slot {
                if run.handle.is_done() {
                    if let Some(c) = &timers[idx].control {
                        c.lock().unwrap().inflight = None;
                    }
                    // A firing that was cancelled ends quietly (see
                    // `WorkerHandle`); any other error is the script's.
                    if let Some(Err(err)) = slot.take().map(|r| r.handle.join()) {
                        failure.get_or_insert(err);
                    }
                } else if stuck.is_none() {
                    stuck = Some(timers[idx].label().to_string());
                }
            }
        }
        (cancelled, stuck, failure)
    }

    // ------------------------------------------------------------------ waiting

    fn cond_true(&mut self, cond: &Expr) -> R<bool> {
        let v = self.eval(cond)?;
        condition(&v)
    }

    /// Wait (pumping sources, reaping workers, watching `until`) until `vt`
    /// is due on the pacer. `Ok(true)` when `until` became true.
    fn wait_pumping(
        &mut self,
        pacer: &pace::Pacer,
        vt: f64,
        until: Option<&Expr>,
        inflight: &mut [Option<WorkerRun>],
        timers: &[TimerDef],
    ) -> R<bool> {
        loop {
            if self.interrupt.as_ref().is_some_and(|f| f.load(AtomicOrdering::Relaxed)) {
                return e("interrupted");
            }
            self.reap_workers(inflight, timers)?;
            self.pump_sources()?;
            if let Some(c) = until {
                if self.cond_true(c)? {
                    return Ok(true);
                }
            }
            if pacer.is_due(vt) {
                return Ok(false);
            }
            if pacer.remaining(vt) > Duration::from_micros(1500) {
                std::thread::sleep(Duration::from_millis(1));
            } else {
                std::hint::spin_loop();
            }
        }
    }

    // ----------------------------------------------------------- while serving

    /// The timers registered so far, started now, for a server that runs them
    /// between two requests.
    pub(crate) fn serve_timers(&mut self, who: &str) -> R<ServeTimers> {
        if let Some(t) = self.timers.iter().find(|t| t.worker) {
            return e(format!(
                "{who}: the timer `{}` runs on a worker, which only run_for(...) serves -- drop worker=true, or start the long work with spawn(...)",
                t.label()
            ));
        }
        Ok(ServeTimers { due: Vec::new() })
    }

    /// Fire what is due and say how long until the next one. A firing missed
    /// while a handler ran is left out, not made up for.
    pub(crate) fn serve_due_timers(&mut self, st: &mut ServeTimers) -> R<Duration> {
        self.pump_sources()?;
        let mut next = Duration::from_secs(3600);
        let mut i = 0;
        // a timer's own body may register another one
        while i < self.timers.len() {
            let now = Instant::now();
            let every = Duration::from_secs_f64(self.timers[i].interval_s.clamp(0.0, 1e9));
            if st.due.len() == i {
                st.due.push(Some(now + every));
            }
            let Some(due) = st.due[i] else {
                i += 1;
                continue;
            };
            if due > now {
                next = next.min(due - now);
                i += 1;
                continue;
            }
            let (mut skip, mut over) = (false, self.timers[i].once);
            if let Some(h) = &self.timers[i].handle {
                let h = h.lock().unwrap();
                skip |= h.removed || !h.running;
                over |= h.removed;
            }
            if let Some(c) = &self.timers[i].control {
                let mut c = c.lock().unwrap();
                skip |= c.removed || !c.running || c.used_up();
                over |= c.removed || c.left == Some(1);
                if !skip {
                    c.count_firing();
                }
            }
            if !skip {
                let body = self.timers[i].body.clone();
                self.exec_block(&body)?;
            }
            st.due[i] = if over && !(skip && self.timers[i].once) {
                None
            } else {
                let step = every.max(Duration::from_micros(100));
                let late = Instant::now().saturating_duration_since(due).as_secs_f64();
                Some(due + step.mul_f64((late / step.as_secs_f64()).floor() + 1.0))
            };
            if let Some(due) = st.due[i] {
                next = next.min(due.saturating_duration_since(Instant::now()));
            }
            i += 1;
        }
        self.timers_covered = self.timers.len();
        Ok(next)
    }

    /// Does this run need the wall clock? Event sources and worker timers
    /// are real: they cannot be fast-forwarded.
    pub(crate) fn needs_real_time(&self) -> Option<&'static str> {
        if self.sources_active() {
            return Some("an `on frame` / `on timeout` handler is registered");
        }
        if self.timers.iter().any(|t| t.worker) {
            return Some("a worker timer is registered");
        }
        None
    }

    // ----------------------------------------------------------------- the run

    /// The body of `run_for` and `wait until`: drive the timers on a timeline,
    /// pumping sources and workers while waiting.
    pub(crate) fn run_core(&mut self, spec: RunSpec<'_>) -> R<RunOutcome> {
        let RunSpec { label, duration, pace, tolerance, overrun, report, forced_real_time, drain, until } = spec;
        let overrun_policy = overrun.clone().unwrap_or_else(|| "run".to_string());
        let wall_start = Instant::now();
        let mut pacer = pace.map(|p| pace::Pacer::new(p, tolerance));
        let timers = self.timers.clone();
        self.timers_covered = timers.len();
        for s in &mut self.sources {
            if let SourceKind::Frame { port, .. } = &s.kind {
                s.base = acq_ops::counters(port).unwrap_or((0, 0, 0));
            }
            s.fired0 = s.control.lock().unwrap().fired;
        }
        let mut inflight: Vec<Option<WorkerRun>> = timers.iter().map(|_| None).collect();
        let mut skipped = vec![0usize; timers.len()];
        let mut worker_skipped = vec![0usize; timers.len()];
        let mut skipped_times: Vec<f64> = Vec::new();
        let mut tick: Vec<u64> = vec![1; timers.len()];
        let mut next_fire: Vec<f64> = timers.iter().map(|t| t.interval_s).collect();
        let mut done: Vec<bool> = vec![false; timers.len()];
        let mut fired = 0i64;
        let mut satisfied = false;
        let limit = duration + duration.abs() * 1e-12 + 1e-12;
        let busy_wait = until.is_some() || self.sources_active() || timers.iter().any(|t| t.worker);

        let result: R<()> = (|| {
            if let Some(c) = until {
                // already true: nothing to wait for
                if self.cond_true(c)? {
                    satisfied = true;
                    return Ok(());
                }
            }
            loop {
                let next = next_fire
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !done[*i])
                    .min_by(|a, b| a.1.partial_cmp(b.1).unwrap());
                let target = match next {
                    Some((_, &t)) if t <= limit => t.min(duration),
                    _ => duration,
                };
                // Wait for the next timer, serving the sources meanwhile.
                if busy_wait {
                    if let Some(p) = pacer.as_ref() {
                        if self.wait_pumping(p, target, until, &mut inflight, &timers)? {
                            satisfied = true;
                            return Ok(());
                        }
                    }
                }
                let Some((idx, &t)) = next else { break };
                if t > limit {
                    break;
                }
                let mut skip = match &timers[idx].handle {
                    Some(h) => {
                        let st = h.lock().unwrap();
                        if st.removed {
                            done[idx] = true;
                            true
                        } else {
                            !st.running
                        }
                    }
                    None => false,
                };
                let mut one_shot = timers[idx].once;
                if let Some(c) = &timers[idx].control {
                    let st = c.lock().unwrap();
                    if st.removed {
                        done[idx] = true;
                    }
                    skip |= st.removed || !st.running || st.used_up();
                    one_shot |= st.left == Some(1);
                }
                let dropped = !skip
                    && overrun_policy == "skip"
                    && !one_shot
                    && pacer.as_ref().is_some_and(|p| p.is_due((tick[idx] + 1) as f64 * timers[idx].interval_s));
                if dropped {
                    skipped[idx] += 1;
                    skipped_times.push(t);
                }
                if !skip && !dropped {
                    if let Some(p) = pacer.as_mut() {
                        let late = p.step(t.min(duration));
                        if overrun_policy == "error" && late > tolerance {
                            self.last_run_stats = Some(p.stats().with_skips(&overrun_policy, skipped.clone(), skipped_times.clone()));
                            return e(format!(
                                "{label}: `{}` missed its deadline at t = {} s by {:.3} ms (tolerance {:.3} ms) and overrun=\"error\"",
                                timers[idx].label(),
                                fmt_num(t),
                                late * 1e3,
                                tolerance * 1e3
                            ));
                        }
                    }
                    if timers[idx].worker {
                        self.reap_workers(&mut inflight, &timers)?;
                        if inflight[idx].is_some() {
                            // Still running: skip this firing, count it.
                            skipped[idx] += 1;
                            worker_skipped[idx] += 1;
                            skipped_times.push(t);
                            if let Some(c) = &timers[idx].control {
                                c.lock().unwrap().skipped += 1;
                            }
                        } else {
                            if let Some(c) = &timers[idx].control {
                                c.lock().unwrap().count_firing();
                            }
                            let run = self.start_worker_run(&timers[idx].body, "every ..., worker=true")?;
                            if let Some(c) = &timers[idx].control {
                                c.lock().unwrap().inflight = Some(run.token.clone());
                            }
                            inflight[idx] = Some(run);
                            fired += 1;
                        }
                    } else {
                        if let Some(c) = &timers[idx].control {
                            c.lock().unwrap().count_firing();
                        }
                        self.exec_block(&timers[idx].body)?;
                        fired += 1;
                    }
                    if timers[idx].once {
                        done[idx] = true;
                    }
                }
                if !done[idx] {
                    tick[idx] += 1;
                    next_fire[idx] = tick[idx] as f64 * timers[idx].interval_s;
                }
            }
            // The rest of the run: nothing more to fire, but sources and
            // workers still need serving until the end.
            Ok(())
        })();

        // The remainder of a timed run (and the wait for `until`).
        let result = match result {
            Ok(()) if !satisfied && busy_wait => match pacer.as_ref() {
                Some(p) => {
                    self.wait_pumping(p, duration, until, &mut inflight, &timers).map(|s| {
                        satisfied = s;
                    })
                }
                None => Ok(()),
            },
            other => other,
        };
        let failed = result.is_err();
        let (cancelled, stuck, worker_failure) = self.drain_workers(&mut inflight, &timers, drain, failed);
        // A failure while workers ran is returned after they were stopped.
        if let Err(err) = result {
            return Err(err);
        }
        if let Some(err) = worker_failure {
            return Err(err);
        }
        if let Some(name) = stuck {
            return e(format!(
                "{label}: the worker for `{name}` did not stop {} s after it was cancelled (it is blocked inside a call that cannot be interrupted); it was left running",
                STOP_GRACE.as_secs()
            ));
        }
        for c in timers.iter().filter_map(|t| t.control.as_ref()) {
            c.lock().unwrap().rearmed = false;
        }
        let timed_out = until.is_some() && !satisfied;
        if label == "run_for" {
            let note = if forced_real_time { " (ran in real time)" } else { "" };
            let _ = writeln!(
                self.out,
                "· run_for({duration}s): {fired} timer firing(s) across {} registered timer(s){note}",
                timers.len()
            );
        }
        // Visible accounting.
        for s in &self.sources {
            if let SourceKind::Frame { port, .. } = &s.kind {
                let now = acq_ops::counters(port).unwrap_or((0, 0, 0));
                let delivered = s.control.lock().unwrap().fired - s.fired0;
                let bad = now.1.saturating_sub(s.base.1);
                let bytes = now.2.saturating_sub(s.base.2);
                let line = if delivered == 0 && bad == 0 && bytes == 0 {
                    format!("· {}: no frame arrived", s.label)
                } else {
                    format!(
                        "· {}: {delivered} frame(s) delivered, {bad} damaged frame(s) counted and not delivered, {bytes} byte(s) thrown away (frame_stats)",
                        s.label
                    )
                };
                let _ = writeln!(self.out, "{line}");
            }
        }
        for (idx, n) in worker_skipped.iter().enumerate() {
            if *n > 0 {
                let _ = writeln!(
                    self.out,
                    "·   skipped {n} firing(s) of `{}`: the previous one was still running (worker=true never queues)",
                    timers[idx].label()
                );
            }
        }
        for idx in cancelled {
            let _ = writeln!(
                self.out,
                "·   a firing of `{}` was still running {} and was cancelled",
                timers[idx].label(),
                if drain > 0.0 { format!("{} s after the run ended", fmt_num(drain)) } else { "when the run ended".to_string() }
            );
        }
        let stats = match pacer {
            Some(p) => {
                if satisfied { p.stats() } else { p.finish(duration) }
            }
            None => pace::RunStats::unpaced(fired as usize, wall_start.elapsed()),
        }
        .with_skips(&overrun_policy, skipped.clone(), skipped_times.clone());
        if report && label == "run_for" {
            let _ = writeln!(
                self.out,
                "· real time (soft): start lateness mean {:.3} ms, max {:.3} ms; {} of {} firing(s) late by more than {:.3} ms; {} skipped (overrun=\"{}\")",
                stats.mean_lateness_ms,
                stats.max_lateness_ms,
                stats.overruns,
                stats.steps,
                tolerance * 1e3,
                stats.skipped_times.len(),
                stats.overrun_policy
            );
            for (t, n) in timers.iter().zip(&stats.skipped_per_timer) {
                if *n > 0 {
                    let _ = writeln!(self.out, "·   skipped {n} firing(s) of `{}`", t.label());
                }
            }
        }
        self.last_run_stats = Some(stats);
        if timed_out {
            return Ok(RunOutcome { fired, satisfied: false });
        }
        Ok(RunOutcome { fired, satisfied })
    }

    // ------------------------------------------------------------- wait until

    /// `wait until <condition> [timeout=seconds]`.
    pub(crate) fn exec_wait_until(&mut self, cond: &Expr, timeout: Option<&Expr>) -> R<()> {
        let limit = match timeout {
            None => None,
            Some(x) => {
                let v = self.eval(x)?;
                let t = match &v {
                    Value::Nothing => None,
                    other => Some(other.as_num().map_err(|_| EvalError {
                        msg: format!("wait until: timeout= is a number of seconds (or `2 s`), found {}", other.type_name()),
                    })?),
                };
                if let Some(t) = t {
                    if !(t >= 0.0 && t.is_finite()) {
                        return e(format!("wait until: timeout= must be zero or more seconds, found {t}"));
                    }
                }
                t
            }
        };
        if self.cond_true(cond)? {
            return Ok(());
        }
        let duration = limit.unwrap_or(1.0e9);
        let outcome = self.run_core(RunSpec {
            label: "wait until",
            duration,
            pace: Some(1.0),
            tolerance: 0.001,
            overrun: None,
            report: false,
            forced_real_time: false,
            drain: 5.0,
            until: Some(cond),
        })?;
        if outcome.satisfied {
            return Ok(());
        }
        e(format!(
            "wait until: timed out after {} s with the condition still false (`{}`)",
            fmt_num(duration),
            diagram::expr_label(cond)
        ))
    }

    // ---------------------------------------------------------------- builtins

    /// `cancel(h)`, `cancelled(h)`, `handler_stats(h)`.
    pub(crate) fn async3_builtin(&mut self, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
        if let Some((k, _)) = style.iter().find(|(k, _)| k != "seed") {
            return e(format!("{f}: takes no keyword arguments, found `{k}=`"));
        }
        let [h] = args else {
            return e(format!("{f}(h) takes one argument: a worker from spawn(...) or the handle of a handler (`as h`)"));
        };
        match (f, h) {
            ("cancel", Value::Worker(id)) => {
                let w = self.workers.get(id).ok_or_else(|| EvalError {
                    msg: "cancel: unknown or already-joined worker".into(),
                })?;
                let token = w.cancel_token().ok_or_else(|| EvalError {
                    msg: "cancel: this worker cannot be cancelled".into(),
                })?;
                if w.is_done() {
                    return Ok(Value::Bool(false));
                }
                Ok(Value::Bool(token.request()))
            }
            ("cancelled", Value::Worker(id)) => {
                let w = self.workers.get(id).ok_or_else(|| EvalError {
                    msg: "cancelled: unknown or already-joined worker".into(),
                })?;
                Ok(Value::Bool(w.cancel_token().is_some_and(|t| t.is_requested())))
            }
            ("cancel" | "cancelled" | "handler_stats", Value::Timer(t)) => {
                let mut st = t.lock().unwrap();
                let Some(label) = st.handler.clone() else {
                    return e(format!(
                        "{f}: h is a stopwatch from timer(); {} applies to a worker from spawn(...) or the handle of a handler (`every ... as h`, `on ... as h`)",
                        if f == "cancel" { "to stop it use `stop(h)`; `cancel`" } else { f }
                    ));
                };
                match f {
                    "cancel" => {
                        let was_active = !st.removed;
                        st.removed = true;
                        st.running = false;
                        if let Some(tok) = &st.inflight {
                            tok.request();
                        }
                        Ok(Value::Bool(was_active))
                    }
                    "cancelled" => Ok(Value::Bool(st.removed)),
                    _ => Ok(Value::Record(Arc::new(vec![
                        ("handler".to_string(), Value::Str(label.into())),
                        ("fired".to_string(), Value::Num(st.fired as f64)),
                        ("skipped".to_string(), Value::Num(st.skipped as f64)),
                        ("running".to_string(), Value::Bool(st.inflight.as_ref().is_some_and(|t| !t.is_requested()))),
                        ("removed".to_string(), Value::Bool(st.removed)),
                    ]))),
                }
            }
            (_, other) => e(format!(
                "{f}: expected a worker from spawn(...) or the handle of a handler, found {}",
                other.type_name()
            )),
        }
    }
}
