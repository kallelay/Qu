//! v0.4.32 — typed readers and writers on every byte source, the virtual
//! serial ports, and `unpack`'s `at=` and named layouts. No hardware needed.

use qu_interp::{Interp, Value};

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src)
        .unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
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

const DEVICE: &str = r#"
function device(cmd)
    if cmd == "*IDN?"
        return "TUC,EIS-Mini,0001,1.0"
    end if
    return none
end function
"#;

// ------------------------------------------------------------ virtual ports

#[test]
fn a_pair_carries_a_line_across_in_both_directions() {
    let it = run(r#"
p = serial_pair(timeout_ms=20)
a = p[0]
b = p[1]
write(a, "*IDN?\n")
got = read_line(b)
write_line(b, "ok")
back = read_line(a)
"#);
    assert_eq!(text(&it, "got"), "*IDN?");
    assert_eq!(text(&it, "back"), "ok");
}

#[test]
fn a_mock_answers_idn() {
    let it = run(&format!(
        "{DEVICE}\nd = serial_mock(device, timeout_ms=20)\nwrite_line(d, \"*IDN?\")\nr = read_line(d)"
    ));
    assert_eq!(text(&it, "r"), "TUC,EIS-Mini,0001,1.0");
}

#[test]
fn a_mock_sees_whole_lines_even_when_written_in_pieces() {
    let it = run(&format!(
        "{DEVICE}\nd = serial_mock(device, timeout_ms=20)\nwrite(d, \"*ID\")\nearly = available(d)\nwrite(d, \"N?\\r\\n\")\nr = d.read_line()"
    ));
    assert_eq!(num(&it, "early"), 0.0);
    assert_eq!(text(&it, "r"), "TUC,EIS-Mini,0001,1.0");
}

#[test]
fn a_silent_port_gives_none_after_the_timeout() {
    let start = std::time::Instant::now();
    let it = run(&format!(
        "{DEVICE}\nd = serial_mock(device, timeout_ms=60)\nwrite_line(d, \"nothing\")\nr = read_line(d)\nf = read_float(d)\nb = read_bytes(d, 4)"
    ));
    assert!(start.elapsed() >= std::time::Duration::from_millis(170), "{:?}", start.elapsed());
    for name in ["r", "f", "b"] {
        assert!(is_none(&it, name), "{name}");
    }
}

#[test]
fn a_nine_byte_frame_arrives_whole() {
    let it = run(r#"
p = serial_pair(timeout_ms=20)
write(p[0], [0xAA, 0x01, 0x02, 0x29, 0x09, 0xDE, 0xAD, 0xBE, 0xEF])
frame = read_bytes(p[1], 9)
"#);
    assert_eq!(nums(&it, "frame"), vec![170.0, 1.0, 2.0, 41.0, 9.0, 222.0, 173.0, 190.0, 239.0]);
}

#[test]
fn partial_bytes_give_none_and_stay_in_the_port() {
    let it = run(r#"
p = serial_pair(timeout_ms=20)
write(p[0], [0, 0, 192])
short = read_float(p[1])
waiting = available(p[1])
write(p[0], [63])
whole = read_float(p[1])
write(p[0], [1, 2])
few = read_bytes(p[1], 5)
"#);
    assert!(is_none(&it, "short"));
    assert_eq!(num(&it, "waiting"), 3.0);
    assert_eq!(num(&it, "whole"), 1.5);
    assert_eq!(nums(&it, "few"), vec![1.0, 2.0]);
}

#[test]
fn a_torn_record_is_not_consumed() {
    let it = run(r#"
p = serial_pair(timeout_ms=20)
write(p[0], [1, 0, 2])
r = read_struct(p[1], (("a", "u16"), ("b", "u16")))
left = available(p[1])
"#);
    assert!(is_none(&it, "r"));
    assert_eq!(num(&it, "left"), 3.0);
}

#[test]
fn every_typed_writer_and_reader_round_trips_over_a_port() {
    let it = run(r#"
p = serial_pair(timeout_ms=20)
a = p[0]
b = p[1]
write_int8(a, -3)
write_uint8(a, 200)
write_int16(a, -300)
write_uint16(a, 60000)
write_int32(a, -70000)
write_uint32(a, 4000000000)
write_int64(a, -5)
write_uint64(a, 7)
write_float(a, 2.5)
write_double(a, 0.1)
write_int(a, -2, bytes=2, endian="big")
write_byte(a, 65)
write_char(a, "µ")
write_bin(a, [9, 8])
got = [read_int8(b), read_uint8(b), read_int16(b), read_uint16(b), read_int32(b), read_uint32(b), read_int64(b), read_uint64(b), read_float(b), read_double(b), read_int(b, bytes=2, endian="big"), read_byte(b)]
c = read_char(b)
tail = read_bin(b, 2)
"#);
    assert_eq!(
        nums(&it, "got"),
        vec![-3.0, 200.0, -300.0, 60000.0, -70000.0, 4e9, -5.0, 7.0, 2.5, 0.1, -2.0, 65.0]
    );
    assert_eq!(text(&it, "c"), "µ");
    assert_eq!(nums(&it, "tail"), vec![9.0, 8.0]);
}

#[test]
fn half_a_utf8_character_waits_for_the_rest() {
    let it = run(r#"
p = serial_pair(timeout_ms=20)
write(p[0], [0xC2])
a = read_char(p[1])
write(p[0], [0xB5])
b = read_char(p[1])
"#);
    assert!(is_none(&it, "a"));
    assert_eq!(text(&it, "b"), "µ");
}

#[test]
fn peek_read_until_chars_and_bits_work_on_a_port() {
    let it = run(r#"
p = serial_pair(timeout_ms=20)
write(p[0], "abc;de\nf")
write_bit(p[0], 1)
close(p[0])
pk = peek_line(p[1])
u = read_until(p[1], ";")
ch = read_chars(p[1], 1)
pb = peek_byte(p[1])
ln = read_line(p[1])
f = read_char(p[1])
bit = read_bit(p[1])
"#);
    assert_eq!(text(&it, "pk"), "abc;de");
    assert_eq!(text(&it, "u"), "abc");
    assert_eq!(text(&it, "ch"), "d");
    assert_eq!(num(&it, "pb"), 101.0);
    assert_eq!(text(&it, "ln"), "e");
    assert_eq!(text(&it, "f"), "f");
    assert_eq!(num(&it, "bit"), 1.0);
}

#[test]
fn corrupt_flips_one_received_bit_once() {
    let it = run(r#"
p = serial_pair(corrupt=9, timeout_ms=20)
frame = [1, 2, 3]
write(p[0], frame)
first = read_bytes(p[1], 3)
write(p[0], frame)
second = read_bytes(p[1], 3)
bad = crc32(first) != crc32(frame)
function echo(b)
    return b
end function
d = serial_mock(echo, lines=false, corrupt=0, timeout_ms=20)
write(d, frame)
mocked = read_bytes(d, 3)
"#);
    assert_eq!(nums(&it, "first"), vec![1.0, 0.0, 3.0]);
    assert_eq!(nums(&it, "second"), vec![1.0, 2.0, 3.0]);
    assert!(matches!(it.get("bad"), Some(Value::Bool(true))));
    assert_eq!(nums(&it, "mocked"), vec![0.0, 2.0, 3.0]);
}

#[test]
fn closed_ports_and_bad_options_are_clear_errors() {
    assert!(fails("p = serial_pair()\nclose(p[0])\nclose(p[0])\nread_line(p[0])").contains("closed"));
    assert!(fails("p = serial_pair(corrupt=-1)").contains("corrupt="));
    assert!(fails("p = serial_pair(timeout_ms=-1)").contains("timeout_ms"));
    assert!(fails("p = serial_pair(lines=false)").contains("lines"));
    assert!(fails("d = serial_mock(3)").contains("serial_mock"));
    assert!(fails("d = serial_mock((x) := 5)\nwrite_line(d, \"a\")").contains("serial_mock"));
    assert!(fails("p = serial_pair()\nwrite(p[0], [256])").contains("byte"));
}

#[test]
fn what_a_port_cannot_do_names_what_works() {
    for (call, want) in [
        ("seek(p[0], 0)", "byte_stream"),
        ("tell(p[0])", "byte_stream"),
        ("rewind(p[0])", "byte_stream"),
        ("eof(p[0])", "available"),
        ("read_all(p[0])", "read_bytes"),
    ] {
        let msg = fails(&format!("p = serial_pair()\n{call}"));
        assert!(msg.contains(want), "{call}: {msg}");
    }
    assert!(fails("f = fifo(4)\nread_byte(f)").contains("pop"));
    assert!(fails("read_float([1, 2, 3, 4])").contains("byte_stream"));
}

// ------------------------------------------------------------- byte_stream

#[test]
fn byte_stream_reads_in_sequence_and_positions() {
    let it = run(r#"
s = byte_stream(pack([1.5, 2.5], "2f32"))
a = read_float(s)
b = read_float(s)
c = read_float(s)
done = eof(s)
rewind(s)
all = read_values(s, "f32", 9)
seek(s, -4, whence="end")
at = tell(s)
rest = read_all(s)
write_uint8(s, 7)
w = read_byte(s)
t = byte_stream("x=1\ny")
l1 = read_line(t)
l2 = read_line(t)
l3 = read_line(t)
"#);
    assert_eq!(num(&it, "a"), 1.5);
    assert_eq!(num(&it, "b"), 2.5);
    assert!(is_none(&it, "c"));
    assert!(matches!(it.get("done"), Some(Value::Bool(true))));
    assert_eq!(nums(&it, "all"), vec![1.5, 2.5]);
    assert_eq!(num(&it, "at"), 4.0);
    assert_eq!(nums(&it, "rest").len(), 4);
    assert_eq!(num(&it, "w"), 7.0);
    assert_eq!(text(&it, "l1"), "x=1");
    assert_eq!(text(&it, "l2"), "y");
    assert!(is_none(&it, "l3"));
}

#[test]
fn byte_stream_keeps_the_bytes_of_a_short_read() {
    let it = run("s = byte_stream([1, 2])\na = read_int32(s)\nb = read_uint16(s)");
    assert!(is_none(&it, "a"));
    assert_eq!(num(&it, "b"), 513.0);
}

#[test]
fn byte_stream_rejects_non_bytes() {
    assert!(fails("s = byte_stream([1, 300])").contains("byte"));
    assert!(fails("s = byte_stream(5)").contains("byte_stream"));
}

// ------------------------------------------------------------ files and TCP

#[test]
fn files_take_the_same_readers_and_writers() {
    let path = std::env::temp_dir().join(format!("qu_byte_sources_{}.bin", std::process::id()));
    let p = path.to_string_lossy().replace('\\', "/");
    let it = run(&format!(
        r#"
f = fopen("{p}", "wb")
write(f, [1, 2, 3])
write_uint8(f, 4)
close(f)
f = fopen("{p}", "rb")
n = available(f)
a = read_int64(f)
at = tell(f)
b = read_bytes(f, 10)
c = read_bytes(f, 1)
close(f)
"#
    ));
    let _ = std::fs::remove_file(&path);
    assert_eq!(num(&it, "n"), 4.0);
    assert!(is_none(&it, "a"));
    assert_eq!(num(&it, "at"), 0.0);
    assert_eq!(nums(&it, "b"), vec![1.0, 2.0, 3.0, 4.0]);
    assert!(is_none(&it, "c"));
}

#[test]
fn a_tcp_connection_takes_the_same_readers_and_writers() {
    use std::io::Write as _;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        s.write_all(&1.5f32.to_le_bytes()).unwrap();
        s.write_all(b"hello\nxyz").unwrap();
    });
    let it = run(&format!(
        r#"
c = tcp_connect("127.0.0.1", {port})
x = read_float(c)
l = read_line(c)
short = read_int32(c)
left = tcp_recv(c)
gone = read_byte(c)
close(c)
"#
    ));
    server.join().unwrap();
    assert_eq!(num(&it, "x"), 1.5);
    assert_eq!(text(&it, "l"), "hello");
    assert!(is_none(&it, "short"));
    assert_eq!(text(&it, "left"), "xyz");
    assert!(is_none(&it, "gone"));
}

#[test]
fn a_process_output_can_be_read_with_the_same_readers() {
    let spawn = if cfg!(windows) {
        r#"p = process_spawn("cmd", ("/C", "echo hi&& echo there"))"#
    } else {
        r#"p = process_spawn("sh", ("-c", "echo hi; echo there"))"#
    };
    let it = run(&format!("{spawn}\na = read_line(p)\nb = read_line(p)\nc = read_line(p)\ndone = eof(p)"));
    assert_eq!(text(&it, "a"), "hi");
    assert_eq!(text(&it, "b"), "there");
    assert!(is_none(&it, "c"));
    assert!(matches!(it.get("done"), Some(Value::Bool(true))));
}

// ------------------------------------------------------------------ unpack

#[test]
fn unpack_at_an_offset() {
    let it = run(r#"v = unpack([9, 9, 1, 0], "u16", at=2)"#);
    assert_eq!(nums(&it, "v"), vec![1.0]);
    assert!(fails(r#"unpack([1, 2], "u16", at=1)"#).contains("from offset 1"));
    assert!(fails(r#"unpack([1, 2], "u8", at=3)"#).contains("past the end"));
    assert!(fails(r#"unpack([1, 2], "u8", at=-1)"#).contains("at="));
}

#[test]
fn a_named_layout_gives_a_record_and_a_count_gives_a_table() {
    let it = run(r#"
buf = pack([10, 1, 2, 20, 3, 4], "6f32")
r = unpack(buf, "{f: f32, re: f32, im: f32}", at=12)
re = r.re
pts = unpack(buf, "2{f: f32, re: f32, im: f32}")
col = pts.re
row = pts[1].im
again = pack(pts, "2{f: f32, re: f32, im: f32}")
one = pack(r, "{f: f32, re: f32, im: f32}")
list = pack([r, r], "2{f: f32, re: f32, im: f32}")
n = len(list)
big = pack({a = 1}, "{a: u16}", endian="big")
plain = unpack(buf, "f32")
"#);
    assert_eq!(num(&it, "re"), 3.0);
    assert_eq!(nums(&it, "col"), vec![1.0, 3.0]);
    assert_eq!(num(&it, "row"), 4.0);
    assert_eq!(nums(&it, "again"), nums(&it, "buf"));
    // `one` is the second record alone, so two of them repeat it
    assert_eq!(nums(&it, "one"), nums(&it, "buf")[12..].to_vec());
    assert_eq!(nums(&it, "list")[..12], nums(&it, "one")[..]);
    assert_eq!(num(&it, "n"), 24.0);
    assert_eq!(nums(&it, "big"), vec![0.0, 1.0]);
    // an unnamed single field is still a one-element vector
    assert_eq!(nums(&it, "plain"), vec![10.0]);
}

#[test]
fn named_layout_mistakes_are_errors() {
    assert!(fails(r##"unpack([1], r"{a u8}")"##).contains("named layout"));
    assert!(fails(r#"unpack([1], "{a: u8, a: u8}")"#).contains("twice"));
    assert!(fails(r#"unpack([1, 2], "{a: 2u8}")"#).contains("one value"));
    assert!(fails(r#"unpack([1, 2], "3{a: u8}")"#).contains("needs 3 bytes"));
    assert!(fails(r#"pack({b = 1}, "{a: u8}")"#).contains("no field `a`"));
    assert!(fails(r#"pack({a = 1, b = 1}, "{a: u8}")"#).contains("not in the layout"));
    assert!(fails(r#"pack({a = 1}, "2{a: u8}")"#).contains("2 records"));
    assert!(fails(r#"pack({a = 300}, "{a: u8}")"#).contains("field `a`"));
}

#[test]
fn a_layout_in_a_string_is_not_interpolated() {
    let it = run(r#"
n = 2
a = "{f: f32, re: f32}"
b = "21{x: u8}"
c = "{n}{x: u8}"
d = "{n:.1f}"
"#);
    assert_eq!(text(&it, "a"), "{f: f32, re: f32}");
    assert_eq!(text(&it, "b"), "21{x: u8}");
    assert_eq!(text(&it, "c"), "2{x: u8}");
    assert_eq!(text(&it, "d"), "2.0");
}
