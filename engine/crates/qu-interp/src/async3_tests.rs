//! v0.4.43: `on frame`, `on timeout`, worker timers, `cancel`, `wait until`.
//!
//! Everything here runs on virtual ports (`serial_pair`) and a local TCP
//! socket; none of it has met a real serial line. Timing assertions are lower
//! bounds or counts that a slow machine cannot change: a busy machine makes
//! things later, never earlier, and the quiet times used are far from the
//! run lengths.

use super::*;

fn run_ok(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\n--- script ---\n{src}"));
    it
}

fn err_of(src: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("expected an error from:\n{src}"),
        Err(e) => e.msg,
    }
}

fn show(it: &Interp, name: &str) -> String {
    display_value(it.get(name).unwrap_or_else(|| panic!("{name} is not set")))
}

/// A frame: 0xAA | u16 count | n x i16 | crc16-ccitt over all of it.
const MAKE_FRAME: &str = r#"
function make_frame(samples)
    n = length(samples)
    body = [170, pack([n], "u16"), pack(samples, "{n}i16")]
    return [body, pack([crc_value(body, "crc16-ccitt")], "u16")]
end function
"#;

const FRAME_OPTS: &str = r#""i16", sync=0xAA, count="u16", crc="crc16-ccitt""#;

#[test]
fn on_frame_delivers_good_frames_and_counts_the_damaged_ones() {
    let src = format!(
        r#"{MAKE_FRAME}
ends = serial_pair(timeout_ms=50)
tx = ends[0]
rx = ends[1]
got = 0
total = 0
on frame(rx, {FRAME_OPTS}) do f
    got = got + 1
    total = total + sum(f)
end on
write(tx, make_frame([1, 2, 3, 4]))
write(tx, [9, 9, 170, 9])
bad = make_frame([10, 20, 30, 40])
bad[6] = bad[6] + 1
write(tx, bad)
write(tx, make_frame([-5, 6]))
run_for(0.2)
st = frame_stats(rx)
nframes = st.frames
"#
    );
    let it = run_ok(&src);
    assert_eq!(show(&it, "got"), "2");
    assert_eq!(show(&it, "total"), "11", "the damaged frame's samples must never be delivered");
    assert_eq!(show(&it, "nframes"), "2");
    let bad = it.get("st").map(display_value).unwrap();
    assert!(!bad.contains("bad_crc = 0"), "the damaged frame is counted: {bad}");
    assert!(it.out.contains("on frame(rx"), "the run says what it delivered and dropped: {}", it.out);
    assert!(it.out.contains("2 frame(s) delivered"), "{}", it.out);
}

#[test]
fn on_frame_with_no_data_says_nothing_arrived() {
    let it = run_ok(&format!(
        "ends = serial_pair()\nrx = ends[1]\non frame(rx, {FRAME_OPTS})\n    print(\"never\")\nend on\nrun_for(0.05)\n"
    ));
    assert!(it.out.contains("no frame arrived"), "{}", it.out);
    assert!(!it.out.contains("never"));
}

#[test]
fn a_frame_cut_short_is_abandoned_after_the_timeout_and_counted() {
    let src = format!(
        r#"{MAKE_FRAME}
ends = serial_pair(timeout_ms=50)
tx = ends[0]
rx = ends[1]
good = make_frame([7, 8])
got = []
on frame(rx, {FRAME_OPTS}, timeout=0.1) do f
    got = append(got, sum(f))
end on
half = [170, 5, 0, 1, 0]
write(tx, half)
after 0.4 do
    write(tx, good)
end
run_for(0.7)
st = frame_stats(rx)
left = available(rx)
"#
    );
    let it = run_ok(&src);
    assert_eq!(show(&it, "got"), "[15]", "the half frame must not swallow the next good one");
    assert_eq!(show(&it, "left"), "0");
    let st = show(&it, "st");
    assert!(st.contains("truncated = 1"), "the abandoned frame is counted: {st}");
}

#[test]
fn on_timeout_fires_once_per_silence_and_again_only_after_new_data() {
    let it = run_ok(
        r#"
ends = serial_pair(timeout_ms=50)
tx = ends[0]
rx = ends[1]
fired = 0
last = 0
on timeout(rx, 0.1) do q
    fired = fired + 1
    last = q
end on
after 0.3 do
    write(tx, [1])
end
run_for(0.8)
"#,
    );
    // quiet from the start (once), then data at 0.3, then quiet again (once)
    assert_eq!(show(&it, "fired"), "2");
    let last: f64 = show(&it, "last").parse().unwrap();
    assert!(last >= 0.1, "the handler is told how long it was quiet: {last}");
}

#[test]
fn on_timeout_never_fires_while_data_keeps_arriving() {
    let it = run_ok(
        r#"
ends = serial_pair(timeout_ms=50)
tx = ends[0]
rx = ends[1]
fired = 0
on timeout(rx, 0.3) do q
    fired = fired + 1
end on
every 0.05 do
    write(tx, [1])
end
run_for(0.25)
"#,
    );
    assert_eq!(show(&it, "fired"), "0");
}

#[test]
fn a_slow_worker_timer_does_not_delay_the_others_and_skips_are_counted() {
    let it = run_ok(
        r#"
ch = channel()
every 0.05, worker=true as slow do
    sleep(300)
    channel_send(ch, 1)
end
n = 0
every 0.05 do
    n = n + 1
end
r = run_for(0.5)
st = handler_stats(slow)
done = channel_len(ch)
"#,
    );
    assert_eq!(show(&it, "n"), "10", "the fast timer ran every tick");
    let st = it.get("st").unwrap().clone();
    let get = |k: &str| match &st {
        Value::Record(f) => f.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_num().unwrap()).unwrap(),
        _ => panic!("not a record"),
    };
    assert_eq!(get("fired") + get("skipped"), 10.0, "every tick is either run or counted");
    assert!(get("skipped") >= 3.0, "a 300 ms body at a 50 ms tick must skip: {}", get("skipped"));
    assert_eq!(show(&it, "done"), format!("{}", get("fired")), "every started firing finished (drain)");
    assert!(it.out.contains("skipped"), "{}", it.out);
}

#[test]
fn a_worker_timers_error_reaches_try_catch() {
    let it = run_ok(
        r#"
every 0.05, worker=true do
    error("boom in the worker")
end
try
    run_for(0.3)
catch e
    msg = e.message
end try
"#,
    );
    assert!(show(&it, "msg").contains("boom in the worker"), "{}", show(&it, "msg"));
}

#[test]
fn a_worker_timers_error_reaches_on_error() {
    let mut it = Interp::new();
    let r = it.run(
        r#"
seen = 0
on error e
    print("handler saw: {e.message}")
end on
every 0.05, worker=true do
    error("boom two")
end
run_for(0.3)
"#,
    );
    assert!(r.is_err());
    assert!(it.out.contains("handler saw: boom two"), "{}", it.out);
}

#[test]
fn cancel_stops_a_spawned_worker_and_its_finally_runs() {
    let it = run_ok(
        r#"
function loopy(out)
    try
        while true
            sleep(10)
        end while
    finally
        channel_send(out, "cleaned up")
    end
end function
out = channel()
w = spawn("loopy", out)
sleep(60)
asked = cancel(w)
flag = cancelled(w)
v = join(w)
msg = channel_recv(out, timeout=5)
"#,
    );
    assert_eq!(show(&it, "asked"), "true");
    assert_eq!(show(&it, "flag"), "true");
    assert_eq!(show(&it, "v"), "none");
    assert_eq!(show(&it, "msg"), "cleaned up");
}

#[test]
fn cancellation_is_not_caught_and_finally_is_not_cancelled_again() {
    let it = run_ok(
        r#"
function loopy(out)
    try
        try
            while true
                sleep(10)
            end while
        catch e
            channel_send(out, "caught")
        end try
    finally
        channel_send(out, "one")
        sleep(30)
        channel_send(out, "two")
    end
end function
out = channel()
w = spawn("loopy", out)
sleep(60)
cancel(w)
join(w)
a = channel_recv(out, timeout=5)
b = channel_recv(out, timeout=5)
c = channel_recv(out, timeout=0.05)
"#,
    );
    assert_eq!(show(&it, "a"), "one");
    assert_eq!(show(&it, "b"), "two", "the cleanup ran to its end");
    assert_eq!(show(&it, "c"), "none", "nothing was caught");
}

#[test]
fn cancel_interrupts_a_worker_blocked_on_a_channel() {
    let it = run_ok(
        r#"
function waiter(inbox, out)
    try
        v = channel_recv(inbox)
    finally
        channel_send(out, "stopped")
    end
end function
inbox = channel()
out = channel()
w = spawn("waiter", inbox, out)
sleep(50)
cancel(w)
join(w)
msg = channel_recv(out, timeout=5)
"#,
    );
    assert_eq!(show(&it, "msg"), "stopped");
}

#[test]
fn cancel_on_a_finished_worker_says_false_and_joins_normally() {
    let it = run_ok(
        "function quick()\n    return 41 + 1\nend function\nw = spawn(\"quick\")\nsleep(100)\nasked = cancel(w)\nv = join(w)\n",
    );
    assert_eq!(show(&it, "asked"), "false");
    assert_eq!(show(&it, "v"), "42");
}

#[test]
fn cancel_removes_a_handler_and_a_worker_timer() {
    let it = run_ok(&format!(
        r#"{MAKE_FRAME}
ends = serial_pair(timeout_ms=50)
tx = ends[0]
rx = ends[1]
got = 0
on frame(rx, {FRAME_OPTS}) as h do f
    got = got + 1
    cancel(h)
end on
write(tx, make_frame([1]))
write(tx, make_frame([2]))
run_for(0.15)
s = handler_stats(h)
"#
    ));
    assert_eq!(show(&it, "got"), "1", "a cancelled handler is not called again");
    assert!(show(&it, "s").contains("removed = true"), "{}", show(&it, "s"));
}

#[test]
fn cancel_of_a_worker_timer_asks_its_running_firing_to_stop() {
    let it = run_ok(
        r#"
out = channel()
every 0.05, worker=true as w do
    try
        sleep(5000)
    finally
        channel_send(out, "released")
    end
end
after 0.2 do
    cancel(w)
end
r = run_for(0.4)
msg = channel_recv(out, timeout=5)
"#,
    );
    assert_eq!(show(&it, "msg"), "released");
}

#[test]
fn wait_until_serves_timers_and_returns_when_the_condition_holds() {
    let it = run_ok(
        r#"
n = 0
every 0.05 do
    n = n + 1
end
wait until n >= 3, timeout=5
after_wait = n
"#,
    );
    assert!(it.get("after_wait").unwrap().as_num().unwrap() >= 3.0);
}

#[test]
fn wait_until_with_an_event_handler() {
    let src = format!(
        r#"{MAKE_FRAME}
ends = serial_pair(timeout_ms=50)
tx = ends[0]
rx = ends[1]
seen = 0
on frame(rx, {FRAME_OPTS}) do f
    seen = seen + 1
end on
after 0.1 do
    write(tx, make_frame([1, 2]))
end
wait until seen == 1, timeout=5
"#
    );
    let it = run_ok(&src);
    assert_eq!(show(&it, "seen"), "1");
}

#[test]
fn wait_until_that_times_out_raises_a_timeout_error() {
    let it = run_ok(
        r#"
ready = false
try
    wait until ready, timeout=0.1
    kind = "no error"
catch e
    kind = e.type
    msg = e.message
end try
"#,
    );
    assert_eq!(show(&it, "kind"), "TimeoutError");
    assert!(show(&it, "msg").contains("timed out after 0.1"), "{}", show(&it, "msg"));
    let m = err_of("ok = false\nwait until ok, timeout=0\n");
    assert!(m.contains("timed out"), "{m}");
}

#[test]
fn wait_until_a_true_condition_does_not_wait() {
    let t = std::time::Instant::now();
    run_ok("x = 5\nwait until x == 5, timeout=10\n");
    assert!(t.elapsed().as_secs_f64() < 5.0);
}

#[test]
fn the_polling_form_of_wait_until_still_works() {
    let it = run_ok("n = 0\nwait until n >= 3\n    n = n + 1\nend until\nm = 0\nwait until m >= 2 do\n    m = m + 1\nend\n");
    assert_eq!(show(&it, "n"), "3");
    assert_eq!(show(&it, "m"), "2");
    // a bodiless wait inside a function does not swallow the function's `end`
    let it = run_ok(
        "function f(limit)\n    t = 0\n    wait until limit > 0, timeout=1\n    return limit\nend function\nr = f(4)\n",
    );
    assert_eq!(show(&it, "r"), "4");
}

#[test]
fn an_error_in_an_on_frame_handler_reaches_try_catch() {
    let src = format!(
        r#"{MAKE_FRAME}
ends = serial_pair(timeout_ms=50)
tx = ends[0]
rx = ends[1]
on frame(rx, {FRAME_OPTS}) do f
    error("handler failed")
end on
write(tx, make_frame([1]))
try
    run_for(0.2)
catch e
    msg = e.message
end try
"#
    );
    let it = run_ok(&src);
    assert!(show(&it, "msg").contains("handler failed"));
}

#[test]
fn damaged_frames_with_on_bad_error_raise_a_frame_error() {
    let src = format!(
        r#"{MAKE_FRAME}
ends = serial_pair(timeout_ms=50)
tx = ends[0]
rx = ends[1]
on frame(rx, {FRAME_OPTS}, on_bad="error") do f
    print("delivered")
end on
bad = make_frame([10, 20])
bad[6] = bad[6] + 1
write(tx, bad)
try
    run_for(0.2)
catch e
    kind = e.type
end try
"#
    );
    let it = run_ok(&src);
    assert_eq!(show(&it, "kind"), "FrameError");
    assert!(!it.out.contains("delivered"));
}

#[test]
fn on_frame_over_tcp() {
    use std::io::Write as _;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        // a whole frame, then half of one, then the rest later
        let mut frame = vec![0xAAu8, 2, 0, 1, 0, 2, 0];
        let crc = {
            let mut c: u16 = 0xFFFF;
            for &b in &frame {
                c ^= (b as u16) << 8;
                for _ in 0..8 {
                    c = if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 };
                }
            }
            c
        };
        frame.extend_from_slice(&crc.to_le_bytes());
        stream.write_all(&frame[..4]).unwrap();
        stream.flush().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(80));
        stream.write_all(&frame[4..]).unwrap();
        stream.flush().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(400));
    });
    let src = format!(
        r#"
c = tcp_connect("127.0.0.1", {port})
got = []
on frame(c, {FRAME_OPTS}) do f
    got = append(got, sum(f))
end on
wait until length(got) == 1, timeout=5
tcp_close(c)
"#
    );
    let it = run_ok(&src);
    assert_eq!(show(&it, "got"), "[3]");
    server.join().unwrap();
}

#[test]
fn registered_handlers_that_never_ran_are_warned_about() {
    let it = run_ok(&format!("ends = serial_pair()\nrx = ends[1]\non frame(rx, {FRAME_OPTS})\n    print(1)\nend on\n"));
    let w = it.unrun_timer_warning().expect("a warning");
    assert!(w.contains("on frame(rx") && w.contains("never ran"), "{w}");
    let it = run_ok(&format!("ends = serial_pair()\nrx = ends[1]\non frame(rx, {FRAME_OPTS})\n    print(1)\nend on\nrun_for(0.02)\n"));
    assert!(it.unrun_timer_warning().is_none());
}

#[test]
fn registration_mistakes_are_reported_where_they_are_made() {
    let m = err_of(&format!("on frame(5, {FRAME_OPTS})\n    print(1)\nend on\n"));
    assert!(m.contains("byte source"), "{m}");
    let m = err_of("ends = serial_pair()\nrx = ends[1]\non frame(rx)\n    print(1)\nend on\n");
    assert!(m.contains("layout"), "{m}");
    let m = err_of("ends = serial_pair()\nrx = ends[1]\non frame(rx, \"i16\", crc=\"nope\")\n    print(1)\nend on\n");
    assert!(m.contains("crc"), "{m}");
    let m = err_of("ends = serial_pair()\nrx = ends[1]\non timeout(rx, -1)\n    print(1)\nend on\n");
    assert!(m.contains("above 0"), "{m}");
    let m = err_of("t = timer()\ncancel(t)\n");
    assert!(m.contains("stopwatch"), "{m}");
    let m = err_of("every 1, speed=2\n    print(1)\nend\n");
    assert!(m.contains("worker="), "{m}");
}

#[test]
fn worker_timers_force_a_real_time_run() {
    let t = std::time::Instant::now();
    run_ok("every 0.05, worker=true\n    x = 1\nend\nr = run_for(0.2)\n");
    assert!(t.elapsed().as_secs_f64() >= 0.19, "a worker timer cannot be fast-forwarded");
}
