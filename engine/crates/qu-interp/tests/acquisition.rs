//! v0.4.37 acquisition builtins: per-call read `timeout=`, `serial_flush`,
//! `wait_any`, bounded channels, `read_frame` / `frame_stats` / `crc_value`
//! and `ring`. Everything runs on virtual ports (`serial_pair`,
//! `serial_mock`); none of it was run against real hardware.

use qu_interp::{Interp, Value};

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn fails(src: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("expected an error from:\n{src}"),
        Err(e) => e.msg.to_string(),
    }
}

fn num(it: &Interp, name: &str) -> f64 {
    match it.get(name) {
        Some(Value::Num(n)) => *n,
        other => panic!("`{name}` is {other:?}, expected a number"),
    }
}

fn nums(it: &Interp, name: &str) -> Vec<f64> {
    match it.get(name) {
        Some(Value::Vec(v)) => v.to_vec(),
        other => panic!("`{name}` is {other:?}, expected a vector"),
    }
}

fn text(it: &Interp, name: &str) -> String {
    match it.get(name) {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("`{name}` is {other:?}, expected text"),
    }
}

fn is_none(it: &Interp, name: &str) -> bool {
    matches!(it.get(name), Some(Value::Nothing))
}

fn truth(it: &Interp, name: &str) -> bool {
    match it.get(name) {
        Some(Value::Bool(b)) => *b,
        other => panic!("`{name}` is {other:?}, expected true/false"),
    }
}

// -------------------------------------------------- per-call read timeout

#[test]
fn read_line_timeout_is_per_call_and_beats_a_long_port_timeout() {
    let start = std::time::Instant::now();
    let it = run(r#"
p = serial_pair(timeout_ms=5000)
r = read_line(p[1], timeout=0.05)
"#);
    assert!(is_none(&it, "r"));
    assert!(start.elapsed() < std::time::Duration::from_millis(2500), "{:?}", start.elapsed());
}

#[test]
fn a_timeout_longer_than_the_port_timeout_is_honoured() {
    let it = run(r#"
function late(tx)
    sleep(120)
    write_line(tx, "late reply")
    return 0
end function
p = serial_pair(timeout_ms=10)
w = spawn("late", p[0])
short = read_line(p[1])
long = read_line(p[1], timeout=2)
join(w)
"#);
    assert!(is_none(&it, "short"));
    assert_eq!(text(&it, "long"), "late reply");
}

#[test]
fn a_line_cut_short_by_the_timeout_is_not_returned_as_a_line() {
    let it = run(r#"
p = serial_pair(timeout_ms=500)
write(p[0], "abc")
part = read_line(p[1], timeout=0.05)
write(p[0], "def\n")
whole = read_line(p[1], timeout=0.5)
write(p[0], "xy;")
cut = read_until(p[1], ";;", timeout=0.05)
write(p[0], ";z;;")
full = read_until(p[1], ";;", timeout=0.5)
"#);
    assert!(is_none(&it, "part"));
    assert_eq!(text(&it, "whole"), "abcdef");
    assert!(is_none(&it, "cut"));
    assert_eq!(text(&it, "full"), "xy");
}

#[test]
fn timeout_zero_takes_what_has_arrived_and_never_waits() {
    let it = run(r#"
p = serial_pair(timeout_ms=5000)
a = read_bytes(p[1], 4, timeout=0)
write(p[0], [1, 2])
b = read_bytes(p[1], 4, timeout=0)
c = read_uint16(p[1], timeout=0)
"#);
    assert!(is_none(&it, "a"));
    assert_eq!(nums(&it, "b"), vec![1.0, 2.0]);
    assert!(is_none(&it, "c"));
}

#[test]
fn a_typed_read_that_times_out_consumes_nothing() {
    let it = run(r#"
p = serial_pair(timeout_ms=500)
write(p[0], [1, 0, 0])
r = read_uint32(p[1], timeout=0.05)
left = available(p[1])
write(p[0], [0])
r2 = read_uint32(p[1], timeout=0.5)
"#);
    assert!(is_none(&it, "r"));
    assert_eq!(num(&it, "left"), 3.0);
    assert_eq!(num(&it, "r2"), 1.0);
}

#[test]
fn bad_read_timeouts_are_errors() {
    assert!(fails("p = serial_pair()\nread_line(p[1], timeout=\"soon\")").contains("number of seconds"));
    assert!(fails("p = serial_pair()\nread_line(p[1], timeout=-1)").contains(">= 0"));
    assert!(fails("p = serial_pair()\nread_line(p[1], timeout=inf)").contains("finite"));
    // a source that never waits has no use for one: an error, not a quiet no-op
    let msg = fails("s = byte_stream(\"abc\\n\")\nread_line(s, timeout=1)");
    assert!(msg.contains("serial port") && msg.contains("never waits"), "{msg}");
    // writers have no timeout; the old pointer still applies
    let msg = fails("p = serial_pair()\nwrite_line(p[0], \"x\", timeout=1)");
    assert!(msg.contains("timeout"), "{msg}");
}

// ------------------------------------------------------------ serial_flush

#[test]
fn serial_flush_discards_late_input_and_counts_it() {
    let it = run(r#"
p = serial_pair(timeout_ms=30)
write(p[0], "stale reply\n")
write(p[0], [1, 2, 3])
n = serial_flush(p[1])
after = read_line(p[1])
left = available(p[1])
write_line(p[0], "fresh")
fresh = read_line(p[1])
none_to_drop = serial_flush(p[1])
"#);
    assert_eq!(num(&it, "n"), 15.0);
    assert!(is_none(&it, "after"));
    assert_eq!(num(&it, "left"), 0.0);
    assert_eq!(text(&it, "fresh"), "fresh");
    assert_eq!(num(&it, "none_to_drop"), 0.0);
}

#[test]
fn serial_flush_also_drops_bytes_already_buffered_by_a_partial_read() {
    let it = run(r#"
p = serial_pair(timeout_ms=30)
write(p[0], [1, 2, 3])
x = read_uint16(p[1])
n = serial_flush(p[1])
"#);
    // the 2 bytes were consumed; the third is flushed
    assert_eq!(num(&it, "n"), 1.0);
}

#[test]
fn serial_flush_rejects_anything_but_a_serial_port() {
    assert!(fails("serial_flush(5)").contains("serial port"));
    assert!(fails("serial_flush(byte_stream(\"x\"))").contains("serial port"));
    assert!(fails("serial_flush()").len() > 0);
    assert!(fails("p = serial_pair()\nserial_flush(p[0], timeout=1)").contains("timeout"));
    assert!(fails("p = serial_pair()\nclose(p[0])\nserial_flush(p[0])").contains("closed"));
}

// ---------------------------------------------------------------- wait_any

#[test]
fn wait_any_times_out_with_a_record_that_cannot_pass_for_data() {
    let start = std::time::Instant::now();
    let it = run(r#"
p = serial_pair(timeout_ms=5000)
ch = channel()
r = wait_any([p[1], ch], timeout=0.08)
t = r.timed_out
ok = r.ready
idx = r.index
v = r.value
"#);
    assert!(start.elapsed() < std::time::Duration::from_millis(2000));
    assert!(truth(&it, "t"));
    assert!(!truth(&it, "ok"));
    assert!(is_none(&it, "idx"));
    assert!(is_none(&it, "v"));
}

#[test]
fn wait_any_takes_a_channel_message_and_names_the_source() {
    let it = run(r#"
p = serial_pair(timeout_ms=50)
ch = channel()
channel_send(ch, 42)
r = wait_any([p[1], ch], timeout=1)
idx = r.index
v = r.value
t = r.timed_out
left = channel_len(ch)
"#);
    assert_eq!(num(&it, "idx"), 1.0);
    assert_eq!(num(&it, "v"), 42.0);
    assert!(!truth(&it, "t"));
    assert_eq!(num(&it, "left"), 0.0);
}

#[test]
fn a_channel_message_that_is_none_is_still_ready() {
    let it = run(r#"
ch = channel()
channel_send(ch, none)
r = wait_any([ch], timeout=1)
ok = r.ready
t = r.timed_out
v = r.value
"#);
    assert!(truth(&it, "ok"));
    assert!(!truth(&it, "t"));
    assert!(is_none(&it, "v"));
}

#[test]
fn wait_any_reports_a_ready_byte_source_without_reading_it() {
    let it = run(r#"
a = serial_pair(timeout_ms=50)
b = serial_pair(timeout_ms=50)
write_line(b[0], "hello")
r = wait_any([a[1], b[1]], timeout=1)
idx = r.index
v = r.value
still = available(b[1])
line = read_line(b[1])
"#);
    assert_eq!(num(&it, "idx"), 1.0);
    assert!(is_none(&it, "v"));
    assert_eq!(num(&it, "still"), 6.0);
    assert_eq!(text(&it, "line"), "hello");
}

#[test]
fn the_lowest_ready_index_wins() {
    let it = run(r#"
a = serial_pair(timeout_ms=50)
b = serial_pair(timeout_ms=50)
write_line(a[0], "x")
write_line(b[0], "y")
r = wait_any([b[1], a[1]], timeout=1)
idx = r.index
"#);
    assert_eq!(num(&it, "idx"), 0.0);
}

#[test]
fn wait_any_wakes_when_a_worker_writes_later() {
    let it = run(r#"
function late_writer(tx, delay_ms)
    sleep(delay_ms)
    write_line(tx, "hello")
    return 0
end function
p1 = serial_pair(timeout_ms=50)
p2 = serial_pair(timeout_ms=50)
w = spawn("late_writer", p2[0], 100)
tic()
r = wait_any([p1[1], p2[1]], timeout=3)
waited = toc()
idx = r.index
join(w)
"#);
    assert_eq!(num(&it, "idx"), 1.0);
    let waited = num(&it, "waited");
    assert!((0.05..2.0).contains(&waited), "waited {waited}");
}

#[test]
fn wait_any_accepts_one_source_and_no_timeout_when_data_is_there() {
    let it = run(r#"
ch = channel()
channel_send(ch, "go")
r = wait_any(ch)
v = r.value
"#);
    assert_eq!(text(&it, "v"), "go");
}

#[test]
fn a_drained_stream_never_becomes_ready() {
    let it = run(r#"
s = byte_stream([1, 2])
read_bytes(s, 2)
r = wait_any([s], timeout=0.05)
t = r.timed_out
"#);
    assert!(truth(&it, "t"));
}

#[test]
fn wait_any_rejects_bad_arguments() {
    assert!(fails("wait_any([], timeout=1)").contains("empty"));
    assert!(fails("wait_any([1, 2], timeout=1)").contains("source 0 is number"));
    assert!(fails("ch = channel()\nwait_any([ch, \"x\"], timeout=1)").contains("source 1"));
    assert!(fails("wait_any()").contains("needs a list"));
    assert!(fails("ch = channel()\nwait_any([ch], tmeout=1)").contains("unknown keyword"));
    assert!(fails("ch = channel()\nwait_any([ch], timeout=-2)").contains(">= 0"));
    assert!(fails("ch = channel()\nwait_any([ch], timeout=\"1\")").contains("number of seconds"));
    assert!(fails("p = serial_pair()\nclose(p[1])\nwait_any([p[1]], timeout=0.1)").contains("closed"));
}

// -------------------------------------------------------- bounded channels

#[test]
fn a_plain_channel_is_still_unbounded() {
    let it = run(r#"
c = channel()
for i in 1 to 500
    channel_send(c, i)
end for
n = channel_len(c)
d = channel_dropped(c)
first = channel_recv(c)
label = str(c)
"#);
    assert_eq!(num(&it, "n"), 500.0);
    assert_eq!(num(&it, "d"), 0.0);
    assert_eq!(num(&it, "first"), 1.0);
    assert_eq!(text(&it, "label"), "channel(499 queued)");
}

#[test]
fn drop_oldest_keeps_the_newest_and_counts_the_loss() {
    let it = run(r#"
c = channel(cap=3, on_full="drop_oldest")
for i in 1 to 7
    channel_send(c, i)
end for
a = channel_recv(c)
b = channel_recv(c)
d = channel_recv(c)
e = channel_try_recv(c)
lost = channel_dropped(c)
"#);
    assert_eq!((num(&it, "a"), num(&it, "b"), num(&it, "d")), (5.0, 6.0, 7.0));
    assert!(is_none(&it, "e"));
    assert_eq!(num(&it, "lost"), 4.0);
}

#[test]
fn drop_newest_keeps_the_oldest_and_counts_the_loss() {
    let it = run(r#"
c = channel(cap=2, on_full="drop_newest")
for i in 1 to 5
    channel_send(c, i)
end for
a = channel_recv(c)
b = channel_recv(c)
lost = channel_dropped(c)
"#);
    assert_eq!((num(&it, "a"), num(&it, "b")), (1.0, 2.0));
    assert_eq!(num(&it, "lost"), 3.0);
}

#[test]
fn on_full_error_raises_and_keeps_what_was_queued() {
    let msg = fails(r#"
c = channel(cap=1, on_full="error")
channel_send(c, 1)
channel_send(c, 2)
"#);
    assert!(msg.contains("full") && msg.contains("on_full"), "{msg}");
    let it = run(r#"
function try_send(c)
    try
        channel_send(c, 2)
        return "sent"
    catch err
        return "refused"
    end try
end function
c = channel(cap=1, on_full="error")
channel_send(c, 1)
r = try_send(c)
kept = channel_recv(c)
"#);
    assert_eq!(text(&it, "r"), "refused");
    assert_eq!(num(&it, "kept"), 1.0);
}

#[test]
fn block_waits_for_room_and_never_loses_a_message() {
    let it = run(r#"
function slow_reader(c, n)
    sleep(100)
    total = 0
    for i in 1 to n
        total = total + channel_recv(c)
    end for
    return total
end function
c = channel(cap=2)
w = spawn("slow_reader", c, 6)
tic()
for i in 1 to 6
    channel_send(c, i)
end for
sent_in = toc()
total = join(w)
lost = channel_dropped(c)
"#);
    assert_eq!(num(&it, "total"), 21.0);
    assert_eq!(num(&it, "lost"), 0.0);
    assert!(num(&it, "sent_in") >= 0.05, "the sender did not wait: {}", num(&it, "sent_in"));
}

#[test]
fn a_blocked_send_with_a_timeout_is_an_error_not_a_lost_message() {
    let start = std::time::Instant::now();
    let msg = fails(r#"
c = channel(cap=1)
channel_send(c, 1)
channel_send(c, 2, timeout=0.1)
"#);
    assert!(msg.contains("NOT sent") && msg.contains("full"), "{msg}");
    assert!(start.elapsed() < std::time::Duration::from_secs(3));
    // room appears: a timeout that is long enough is not an error
    let it = run(r#"
c = channel(cap=1)
channel_send(c, 1)
x = channel_recv(c)
channel_send(c, 2, timeout=0.1)
y = channel_recv(c)
"#);
    assert_eq!(num(&it, "y"), 2.0);
}

#[test]
fn bounded_channel_arguments_are_checked() {
    assert!(fails("channel(cap=0)").contains("cap must be a whole number >= 1"));
    assert!(fails("channel(cap=2.5)").contains("cap must be a whole number >= 1"));
    assert!(fails("channel(cap=\"big\")").contains("cap must be a whole number"));
    assert!(fails("channel(on_full=\"drop_oldest\")").contains("needs cap="));
    assert!(fails("channel(cap=4, on_full=\"overwrite\")").contains("on_full must be"));
    assert!(fails("channel(cap=4, on_full=3)").contains("on_full must be text"));
    assert!(fails("channel(capacity=4)").contains("capacity"));
    assert!(fails("c = channel()\nchannel_send(c, 1, timeout=-1)").contains(">= 0"));
    assert!(fails("channel_dropped(5)").contains("channel"));
}

#[test]
fn a_bounded_channel_shows_its_fill() {
    let it = run("c = channel(cap=4)\nchannel_send(c, 1)\nlabel = str(c)");
    assert_eq!(text(&it, "label"), "channel(1/4 queued)");
}

// ------------------------------------------------------------- crc_value

#[test]
fn crc_value_matches_the_published_check_values() {
    let it = run(r#"
c8 = crc_value("123456789", "crc8")
ccitt = crc_value("123456789", "crc16-ccitt")
xmodem = crc_value("123456789", "crc16-xmodem")
modbus = crc_value("123456789", "crc16-modbus")
c32 = crc_value("123456789", "crc32")
same = crc_value([49, 50, 51], "crc32") == crc32([49, 50, 51])
"#);
    assert_eq!(num(&it, "c8"), 0xF4 as f64);
    assert_eq!(num(&it, "ccitt"), 0x29B1 as f64);
    assert_eq!(num(&it, "xmodem"), 0x31C3 as f64);
    assert_eq!(num(&it, "modbus"), 0x4B37 as f64);
    assert_eq!(num(&it, "c32"), 0xCBF43926u32 as f64);
    assert!(truth(&it, "same"));
}

#[test]
fn crc_value_rejects_what_it_cannot_check() {
    assert!(fails("crc_value(\"abc\", \"crc99\")").contains("not a check kind"));
    assert!(fails("crc_value(\"abc\")").contains("needs a kind"));
    assert!(fails("crc_value([1, 300], \"crc8\")").contains("not a byte"));
    assert!(fails("crc_value(5, \"crc8\")").contains("byte vector"));
    assert!(fails("crc_value(\"abc\", 8)").contains("must be text"));
}

// ------------------------------------------------------------- read_frame

const FRAMES: &str = r#"
function make_frame(samples, kind)
    n = length(samples)
    body = [170, pack([n], "u16"), pack(samples, "{n}i16")]
    return [body, pack([crc_value(body, kind)], "u16")]
end function
function isn(x)
    if x == none
        return 1
    end if
    return 0
end function
"#;

#[test]
fn read_frame_returns_good_frames_in_order_and_none_when_quiet() {
    let it = run(&format!(
        r#"{FRAMES}
p = serial_pair(timeout_ms=40)
write(p[0], make_frame([1, -2, 3], "crc16-ccitt"))
write(p[0], make_frame([9], "crc16-ccitt"))
a = read_frame(p[1], "i16", sync=0xAA, count="u16", crc="crc16-ccitt")
b = read_frame(p[1], "i16", sync=0xAA, count="u16", crc="crc16-ccitt")
c = read_frame(p[1], "i16", sync=0xAA, count="u16", crc="crc16-ccitt")
st = frame_stats(p[1])
"#
    ));
    assert_eq!(nums(&it, "a"), vec![1.0, -2.0, 3.0]);
    assert_eq!(nums(&it, "b"), vec![9.0]);
    assert!(is_none(&it, "c"), "a timeout must be none, not data");
    let Some(Value::Record(st)) = it.get("st") else { panic!("stats") };
    let get = |k: &str| st.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap();
    assert!(matches!(get("frames"), Value::Num(n) if n == 2.0));
    assert!(matches!(get("bad_crc"), Value::Num(n) if n == 0.0));
    assert!(matches!(get("resyncs"), Value::Num(n) if n == 0.0));
}

#[test]
fn every_check_kind_accepts_its_own_frames_and_rejects_the_others() {
    let kinds = [("crc8", "u8"), ("crc16-ccitt", "u16"), ("crc16-xmodem", "u16"), ("crc16-modbus", "u16"), ("crc32", "u32")];
    for (sent, width) in kinds {
        for (expect, _) in kinds {
            let it = run(&format!(
                r#"
body = [0xAA, 0x01, 0x02, 0x03, 0x04]
frame = [body, pack([crc_value(body, "{sent}")], "{width}")]
s = byte_stream(frame)
r = read_frame(s, "u8 u8 u8 u8", sync=0xAA, crc="{expect}")
ok = 0
if r != none
    ok = 1
end if
"#
            ));
            // a frame sent with `sent` is read back only by a reader expecting `sent`
            let want = if sent == expect { 1.0 } else { 0.0 };
            assert_eq!(num(&it, "ok"), want, "sent {sent}, expected {expect}");
        }
    }
}

#[test]
fn a_bad_check_is_never_returned_and_the_next_good_frame_is_found() {
    let it = run(&format!(
        r#"{FRAMES}
p = serial_pair(timeout_ms=40)
write(p[0], make_frame([1, 2, 3, 4], "crc16-modbus"))
bad = make_frame([10, 20, 30, 40], "crc16-modbus")
bad[6] = bad[6] + 1
write(p[0], bad)
write(p[0], make_frame([7, 8], "crc16-modbus"))
got = []
for k in 1 to 4
    f = read_frame(p[1], "i16", sync=0xAA, count="u16", crc="crc16-modbus", timeout=0.1)
    got = [got, [isn(f)]]
end for
a = got
st = frame_stats(p[1])
bc = st.bad_crc
fr = st.frames
rs = st.resyncs
sk = st.skipped_bytes
"#
    ));
    assert_eq!(nums(&it, "a"), vec![0.0, 0.0, 1.0, 1.0]);
    assert_eq!(num(&it, "fr"), 2.0);
    assert_eq!(num(&it, "bc"), 1.0);
    assert_eq!(num(&it, "rs"), 1.0);
    assert!(num(&it, "sk") >= 1.0);
}

#[test]
fn garbage_and_a_stray_sync_byte_before_a_frame_are_skipped() {
    let it = run(&format!(
        r#"{FRAMES}
p = serial_pair(timeout_ms=40)
write(p[0], [9, 9, 170, 9, 9])
write(p[0], make_frame([5, 6], "crc16-ccitt"))
f = read_frame(p[1], "i16", sync=0xAA, count="u16", crc="crc16-ccitt", timeout=0.2)
st = frame_stats(p[1])
rs = st.resyncs
sk = st.skipped_bytes
left = available(p[1])
"#
    ));
    assert_eq!(nums(&it, "f"), vec![5.0, 6.0]);
    assert_eq!(num(&it, "rs"), 1.0);
    assert!(num(&it, "sk") >= 3.0);
    assert_eq!(num(&it, "left"), 0.0);
}

#[test]
fn a_corrupt_length_does_not_swallow_the_frame_behind_it() {
    let it = run(&format!(
        r#"{FRAMES}
p = serial_pair(timeout_ms=40)
bad = make_frame([1, 2, 3, 4], "crc16-ccitt")
bad[2] = 250
write(p[0], bad)
write(p[0], make_frame([7, 8], "crc16-ccitt"))
f = read_frame(p[1], "i16", sync=0xAA, count="u16", crc="crc16-ccitt", max_len=64, timeout=0.2)
st = frame_stats(p[1])
bl = st.bad_length
"#
    ));
    assert_eq!(nums(&it, "f"), vec![7.0, 8.0]);
    assert_eq!(num(&it, "bl"), 1.0);
}

#[test]
fn a_truncated_frame_waits_for_its_tail_and_returns_none_meanwhile() {
    let it = run(&format!(
        r#"{FRAMES}
p = serial_pair(timeout_ms=30)
fr = make_frame([5, 5, 5, 5, 5], "crc16-ccitt")
write(p[0], fr[0:6])
early = read_frame(p[1], "i16", sync=0xAA, count="u16", crc="crc16-ccitt")
held = available(p[1])
write(p[0], fr[7:])
done = read_frame(p[1], "i16", sync=0xAA, count="u16", crc="crc16-ccitt")
"#
    ));
    assert!(is_none(&it, "early"));
    assert_eq!(num(&it, "held"), 7.0);
    assert_eq!(nums(&it, "done"), vec![5.0; 5]);
}

#[test]
fn read_frame_on_a_fixed_named_layout_gives_a_record() {
    let it = run(r#"
body = [0x7E, pack({id = 3, volts = 1.5}, "{id: u8, volts: f32}")]
frame = [body, pack([crc_value(body, "crc8")], "u8")]
s = byte_stream(frame)
r = read_frame(s, "{id: u8, volts: f32}", sync=0x7E, crc="crc8")
id = r.id
v = r.volts
again = read_frame(s, "{id: u8, volts: f32}", sync=0x7E, crc="crc8")
"#);
    assert_eq!(num(&it, "id"), 3.0);
    assert_eq!(num(&it, "v"), 1.5);
    assert!(is_none(&it, "again"));
}

#[test]
fn a_named_element_with_a_count_gives_a_table() {
    let it = run(r#"
n = 2
payload = pack([{t = 1, v = 100}, {t = 2, v = 200}], "2{t: u8, v: u16}")
body = [0xAA, pack([n], "u8"), payload]
frame = [body, pack([crc_value(body, "crc16-modbus")], "u16")]
s = byte_stream(frame)
t = read_frame(s, "{t: u8, v: u16}", sync=0xAA, count="u8", crc="crc16-modbus")
vs = t.v
rows = length(vs)
"#);
    assert_eq!(nums(&it, "vs"), vec![100.0, 200.0]);
}

#[test]
fn an_empty_frame_is_an_empty_vector_not_none() {
    let it = run(r#"
body = [0xAA, pack([0], "u16")]
frame = [body, pack([crc_value(body, "crc8")], "u8")]
s = byte_stream(frame)
f = read_frame(s, "i16", sync=0xAA, count="u16", crc="crc8")
n = length(f)
isnone = f == none
"#);
    assert_eq!(num(&it, "n"), 0.0);
    assert!(!truth(&it, "isnone"));
}

#[test]
fn crc_over_body_endian_and_a_two_byte_sync() {
    let it = run(r#"
inner = [pack([258], "u16", endian="big")]
frame = [0xAA, 0x55, inner, pack([crc_value(inner, "crc16-modbus")], "u16", endian="big")]
s = byte_stream(frame)
r = read_frame(s, "u16", sync=[0xAA, 0x55], crc="crc16-modbus", crc_over="body", endian="big")
"#);
    assert_eq!(nums(&it, "r"), vec![258.0]);
}

#[test]
fn a_user_function_can_be_the_check() {
    let it = run(r#"
function xor_ok(frame)
    x = 0
    for i in 0 to (length(frame) - 2)
        x = bitxor(x, frame[i])
    end for
    return x == frame[length(frame) - 1]
end function
good = [0xAA, 1, 2, 3, bitxor(bitxor(bitxor(0xAA, 1), 2), 3)]
bad = [0xAA, 1, 2, 3, 0]
s = byte_stream([bad, good])
r = read_frame(s, "u8 u8 u8", sync=0xAA, crc="xor_ok", crc_len=1)
st = frame_stats(s)
bc = st.bad_crc
"#);
    assert_eq!(nums(&it, "r"), vec![1.0, 2.0, 3.0]);
    assert_eq!(num(&it, "bc"), 1.0);
    let msg = fails(r#"
function wrong(frame)
    return 1
end function
s = byte_stream([0xAA, 1, 2])
read_frame(s, "u8", sync=0xAA, crc="wrong", crc_len=1)
"#);
    assert!(msg.contains("must return true"), "{msg}");
}

#[test]
fn a_bit_flipped_on_the_wire_is_caught() {
    // `corrupt=` flips one received bit; bit 26 is inside the first sample
    let it = run(&format!(
        r#"{FRAMES}
p = serial_pair(timeout_ms=40, corrupt=26)
write(p[0], make_frame([100, 200], "crc16-ccitt"))
f = read_frame(p[1], "i16", sync=0xAA, count="u16", crc="crc16-ccitt", timeout=0.1)
bc = frame_stats(p[1]).bad_crc
"#
    ));
    assert!(is_none(&it, "f"), "a corrupted frame must not be delivered");
    assert_eq!(num(&it, "bc"), 1.0);
}

#[test]
fn on_bad_error_raises_and_leaves_the_stream_usable() {
    let it = run(&format!(
        r#"{FRAMES}
p = serial_pair(timeout_ms=40)
bad = make_frame([1], "crc16-ccitt")
bad[3] = bad[3] + 1
write(p[0], bad)
write(p[0], make_frame([2], "crc16-ccitt"))
function strict(port)
    try
        read_frame(port, "i16", sync=0xAA, count="u16", crc="crc16-ccitt", on_bad="error")
        return "no error"
    catch err
        return err.message
    end try
end function
msg = strict(p[1])
next = read_frame(p[1], "i16", sync=0xAA, count="u16", crc="crc16-ccitt")
"#
    ));
    assert!(text(&it, "msg").contains("failed its check"));
    assert_eq!(nums(&it, "next"), vec![2.0]);
}

#[test]
fn frame_stats_are_per_source_and_can_be_reset() {
    let it = run(&format!(
        r#"{FRAMES}
a = serial_pair(timeout_ms=30)
b = serial_pair(timeout_ms=30)
write(a[0], make_frame([1], "crc8"))
read_frame(a[1], "i16", sync=0xAA, count="u16", crc="crc8")
fa = frame_stats(a[1]).frames
fb = frame_stats(b[1]).frames
old = frame_stats(a[1], reset=true).frames
now = frame_stats(a[1]).frames
"#
    ));
    assert_eq!(num(&it, "fa"), 1.0);
    assert_eq!(num(&it, "fb"), 0.0);
    assert_eq!(num(&it, "old"), 1.0);
    assert_eq!(num(&it, "now"), 0.0);
}

#[test]
fn read_frame_arguments_are_checked_before_any_byte_is_read() {
    let probe = |tail: &str| {
        let src = format!("s = byte_stream([0xAA, 1, 2, 3])\nr = {tail}");
        let msg = fails(&src);
        msg
    };
    assert!(probe("read_frame(s)").contains("needs a layout"));
    assert!(probe("read_frame(5, \"u8\")").contains("byte source"));
    assert!(probe("read_frame(s, \"u8\", sycn=0xAA)").contains("unknown keyword"));
    assert!(probe("read_frame(s, \"u8\", crc=\"crc99\")").contains("check kind"));
    assert!(probe("read_frame(s, \"u8\", crc=\"nofunc\", crc_len=1)").contains("nofunc"));
    assert!(probe("read_frame(s, \"u8\", sync=300)").contains("0-255"));
    assert!(probe("read_frame(s, \"u8\", count=\"u24\")").contains("u8"));
    assert!(probe("read_frame(s, \"u8 u8\", count=\"u8\")").contains("one element"));
    assert!(probe("read_frame(s, \"u8\", max_len=4)").contains("needs count="));
    assert!(probe("read_frame(s, \"u8\", on_bad=\"ignore\")").contains("on_bad"));
    assert!(probe("read_frame(s, \"u8\", crc_over=\"all\")").contains("crc_over"));
    assert!(probe("read_frame(s, \"u8\", endian=\"mixed\")").contains("endian"));
    assert!(probe("read_frame(s, \"q16\")").contains("not a field type"));
    assert!(probe("read_frame(s, \"u8\", timeout=1)").contains("serial port"));
    assert!(probe("read_frame(s, \"u8\", crc=\"crc8\", crc_len=2)").contains("fixed width"));
    // nothing above consumed the stream
    let it = run("s = byte_stream([0xAA, 1])\nn = available(s)");
    assert_eq!(num(&it, "n"), 2.0);
}

#[test]
fn a_misspelt_option_does_not_eat_the_stream() {
    let it = run(r#"
p = serial_pair(timeout_ms=30)
write(p[0], [1, 2, 3, 4])
function try_it(port)
    try
        read_frame(port, "u8", sycn=1)
        return "read"
    catch err
        return "refused"
    end try
end function
r = try_it(p[1])
left = available(p[1])
"#);
    assert_eq!(text(&it, "r"), "refused");
    assert_eq!(num(&it, "left"), 4.0);
}

#[test]
fn frame_stats_rejects_what_is_not_a_source() {
    assert!(fails("frame_stats(7)").contains("byte source"));
    assert!(fails("s = byte_stream([1])\nframe_stats(s, rest=true)").contains("unknown keyword"));
}

// -------------------------------------------------------------------- ring

#[test]
fn a_ring_keeps_the_newest_and_counts_what_it_overwrote() {
    let it = run(r#"
r = ring(4)
push_all(r, [1, 2, 3])
push(r, 4)
push(r, 5)
push_all(r, [6, 7])
n = length(r)
lost = ring_overflow(r)
all = read(r)
after = length(r)
again = read(r)
"#);
    assert_eq!(num(&it, "n"), 4.0);
    assert_eq!(num(&it, "lost"), 3.0);
    assert_eq!(nums(&it, "all"), vec![4.0, 5.0, 6.0, 7.0]);
    assert_eq!(num(&it, "after"), 0.0);
    assert_eq!(nums(&it, "again"), Vec::<f64>::new());
}

#[test]
fn a_push_all_longer_than_the_ring_keeps_the_last_n() {
    let it = run("r = ring(3)\npush_all(r, [1, 2, 3, 4, 5, 6])\nall = read(r)\nlost = ring_overflow(r)");
    assert_eq!(nums(&it, "all"), vec![4.0, 5.0, 6.0]);
    assert_eq!(num(&it, "lost"), 3.0);
}

#[test]
fn read_with_a_count_takes_the_oldest_and_leaves_the_rest() {
    let it = run("r = ring(5)\npush_all(r, [1, 2, 3, 4])\nfirst = read(r, 2)\nrest = read(r, 10)\nnone_left = read(r, 0)");
    assert_eq!(nums(&it, "first"), vec![1.0, 2.0]);
    assert_eq!(nums(&it, "rest"), vec![3.0, 4.0]);
    assert_eq!(nums(&it, "none_left"), Vec::<f64>::new());
}

#[test]
fn on_full_error_refuses_to_overwrite() {
    let it = run(r#"
r = ring(3, on_full="error")
push_all(r, [1, 2])
function attempt(r, vals)
    try
        push_all(r, vals)
        return "ok"
    catch err
        return err.message
    end try
end function
m = attempt(r, [3, 4])
len_after = length(r)
push(r, 3)
m2 = ""
try
    push(r, 4)
catch err
    m2 = err.message
end try
lost = ring_overflow(r)
all = read(r)
"#);
    assert!(text(&it, "m").contains("nothing was pushed"));
    assert_eq!(num(&it, "len_after"), 2.0);
    assert!(text(&it, "m2").contains("full"));
    assert_eq!(num(&it, "lost"), 0.0);
    assert_eq!(nums(&it, "all"), vec![1.0, 2.0, 3.0]);
}

#[test]
fn a_ring_holds_any_values_and_reads_them_back_as_a_list() {
    let it = run("r = ring(3)\npush(r, \"a\")\npush(r, 2)\nx = read(r)\nn = length(x)\nfirst = x[0]");
    assert_eq!(num(&it, "n"), 2.0);
    assert_eq!(text(&it, "first"), "a");
}

#[test]
fn ring_arguments_are_checked() {
    assert!(fails("ring()").contains("needs the number"));
    assert!(fails("ring(0)").contains(">= 1"));
    assert!(fails("ring(2.5)").contains("whole number"));
    assert!(fails("ring(\"big\")").contains("whole number"));
    assert!(fails("ring(3, on_full=\"block\")").contains("on_full must be"));
    assert!(fails("ring(3, on_full=1)").contains("on_full must be text"));
    assert!(fails("r = ring(3)\npush_all(r, 5)").contains("vector or list"));
    assert!(fails("r = ring(3)\npush_all(r)").contains("values to push"));
    assert!(fails("r = ring(3)\nread(r, -1)").contains(">= 0"));
    assert!(fails("read(5)").len() > 0);
    assert!(fails("ring_overflow(5)").contains("fifo"));
}

#[test]
fn a_fifo_counts_overflow_too() {
    let it = run("f = fifo(2)\npush(f, 1)\npush(f, 2)\npush(f, 3)\nlost = ring_overflow(f)");
    assert_eq!(num(&it, "lost"), 1.0);
}

#[test]
fn read_still_means_double_buffer_read() {
    let it = run("d = double_buffer(7)\nv = read(d)");
    assert_eq!(num(&it, "v"), 7.0);
}

#[test]
fn frames_without_a_sync_follow_each_other_and_a_fixed_count_gives_a_table() {
    let it = run(r#"
a = [pack([1, 2], "u8 u8")]
fa = [a, pack([crc_value(a, "crc8")], "u8")]
b = [pack([3, 4], "u8 u8")]
fb = [b, pack([crc_value(b, "crc8")], "u8")]
s = byte_stream([fa, fb])
x = read_frame(s, "u8 u8", crc="crc8")
y = read_frame(s, "u8 u8", crc="crc8")
z = read_frame(s, "u8 u8", crc="crc8")
rows = [{t = 1, v = 100}, {t = 2, v = 200}]
pl = pack(rows, "2{t: u8, v: u16}")
t = read_frame(byte_stream([0x7E, pl]), "2{t: u8, v: u16}", sync=0x7E)
vs = t.v
"#);
    assert_eq!(nums(&it, "x"), vec![1.0, 2.0]);
    assert_eq!(nums(&it, "y"), vec![3.0, 4.0]);
    assert!(is_none(&it, "z"));
    assert_eq!(nums(&it, "vs"), vec![100.0, 200.0]);
}

#[test]
fn read_frame_without_a_check_says_so_in_the_docs_and_still_returns_frames() {
    // no crc= means no verification: the frame comes back as received
    let it = run("s = byte_stream([0xAA, 7, 8])\nr = read_frame(s, \"u8 u8\", sync=0xAA)");
    assert_eq!(nums(&it, "r"), vec![7.0, 8.0]);
}
