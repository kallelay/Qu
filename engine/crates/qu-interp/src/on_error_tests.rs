//! v0.4.42: `on error e`, and `try`/`catch`/`else`/`finally` around the
//! asynchronous and serial features.

use super::*;

/// Run a script that is expected to fail; the interpreter and the message.
fn run_err(src: &str) -> (Interp, String) {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(()) => panic!("expected an error from:\n{src}\noutput:\n{}", it.out),
        Err(e) => (it, e.msg),
    }
}

fn run_ok(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\n--- script ---\n{src}"));
    it
}

fn show(it: &Interp, name: &str) -> String {
    display_value(it.get(name).unwrap_or_else(|| panic!("{name} is not set\n{}", it.out)))
}

#[test]
fn on_error_runs_once_and_the_script_still_fails() {
    let (it, msg) = run_err(
        "n = 0\non error e\n    n = n + 1\n    kind = e.type\n    at = e.line\n    text = e.message\n    where = e.stack\nend on\nfunction f()\n    error(\"boom\")\nend function\nf()\nafter = 1\n",
    );
    assert_eq!(msg, "boom");
    assert_eq!(show(&it, "n"), "1");
    assert_eq!(show(&it, "text"), "boom");
    assert_eq!(show(&it, "kind"), "RuntimeError");
    assert_eq!(show(&it, "at"), "10");
    assert_eq!(show(&it, "where"), "f");
    assert!(it.get("after").is_none(), "no resuming after the failing statement");
    // The trace the host prints still points at the failure.
    assert!(it.error_trace(&msg, "s.qu").unwrap().contains("s.qu:10"));
}

#[test]
fn try_takes_precedence_over_on_error() {
    let it = run_ok("hits = 0\non error e\n    hits = hits + 1\nend\ntry\n    error(\"x\")\ncatch c\n    got = c.message\nend\n");
    assert_eq!((show(&it, "hits"), show(&it, "got")), ("0".into(), "x".into()));
}

#[test]
fn a_failing_handler_is_reported_with_the_original_and_does_not_recurse() {
    let (it, msg) = run_err("n = 0\non error e do\n    n = n + 1\n    error(\"cleanup broke\")\nend on\non error other\n    n = n + 10\nend on\nerror(\"first\")\n");
    assert!(msg.starts_with("first\nand the `on error` handler failed too: cleanup broke"), "{msg}");
    assert_eq!(show(&it, "n"), "11", "each handler ran once");
}

#[test]
fn on_error_catches_what_other_handlers_and_ports_raise() {
    let (it, _) = run_err("on error e\n    got = e.message\nend\nx = 0\non change(x)\n    error(\"in handler\")\nend on\nx = 1\n");
    assert_eq!(show(&it, "got"), "in handler");
    let (it, _) = run_err("on error e\n    got = e.message\nend\nevery 1 s\n    error(\"tick\")\nend\nrun_for(3)\n");
    assert_eq!(show(&it, "got"), "tick");
    let (it, _) = run_err(
        "p = serial_pair(timeout_ms=10)\non error e\n    kind = e.type\n    close(p[0])\n    closed = true\nend\nx = scpi(p[0], \"V?\")\n",
    );
    assert_eq!((show(&it, "kind"), show(&it, "closed")), ("TimeoutError".into(), "true".into()));
}

#[test]
fn exit_is_not_an_error_and_cannot_be_caught() {
    let (it, _) = run_err("on error e\n    handled = 1\nend\ntry\n    exit(3)\ncatch c\n    caught = 1\nfinally\n    cleaned = 1\nend\nafter = 1\n");
    assert_eq!(it.exit_code, Some(3));
    assert_eq!(show(&it, "cleaned"), "1");
    assert!(it.get("caught").is_none() && it.get("handled").is_none() && it.get("after").is_none());
    let (it, _) = run_err("unsafe\n    exit(2)\n    after = 1\nend\n");
    assert_eq!(it.exit_code, Some(2));
    assert!(it.get("after").is_none());
}

#[test]
fn on_error_cannot_turn_a_failure_into_success() {
    let (it, msg) = run_err("on error e\n    exit(0)\nend\nerror(\"bad\")\n");
    assert_eq!(it.exit_code, None);
    assert!(msg.contains("bad") && msg.contains("ignored"), "{msg}");
    let (it, _) = run_err("on error e\n    exit(7)\nend\nerror(\"bad\")\n");
    assert_eq!(it.exit_code, Some(7));
}

#[test]
fn a_variable_called_error_still_works_in_a_condition() {
    let it = run_ok("error = false\na = 0\nb = 0\non error do\n    a = a + 1\nend on\non error == false\n    b = b + 1\nend on\nerror = true\nerror = false\n");
    assert_eq!((show(&it, "a"), show(&it, "b")), ("1".into(), "1".into()));
    let it = run_ok("error = false\na = 0\non error once\n    a = 1\nend\nerror = true\n");
    assert_eq!(show(&it, "a"), "1");
}

#[test]
fn on_error_header_mistakes_are_explained() {
    assert!(run_err("on error\n    x = 1\nend\n").1.contains("on error e"));
    assert!(run_err("on error e once\n    x = 1\nend\n").1.contains("as h") );
    let (it, _) = run_err("on error e as h\n    ran = 1\nend\nh.remove()\nerror(\"x\")\n");
    assert!(it.get("ran").is_none());
}

#[test]
fn errors_from_workers_and_parallel_for_are_catchable() {
    let it = run_ok(
        "function w()\n    error(\"in worker\")\nend function\nh = spawn(\"w\")\ntry\n    join(h)\ncatch e\n    a = e.message\nend\ntry\n    parallel for i in 1 to 8\n        if i == 5\n            error(\"in parallel\")\n        end if\n    end parallel\ncatch e\n    b = e.message\nend\n",
    );
    assert_eq!((show(&it, "a"), show(&it, "b")), ("in worker".into(), "in parallel".into()));
    assert!(it.lost_worker_warning().is_none());
}

#[test]
fn a_failed_worker_nobody_joined_is_reported() {
    let it = run_ok("function w()\n    error(\"lost\")\nend function\nh = spawn(\"w\")\nwhile not worker_done(h)\n    sleep(1)\nend while\n");
    let w = it.lost_worker_warning().expect("a warning");
    assert!(w.contains("lost") && w.contains("join"), "{w}");
}

#[test]
fn error_types_say_what_kind_of_failure() {
    let src = r#"
function dev(cmd)
    if cmd == "X?"
        return "index out of range"
    end if
    return none
end function
p = serial_mock(dev, timeout_ms=10)
function kind(f)
    try
        f()
    catch e
        return e.type
    end
    return "no error"
end function
q() := scpi(p, "V?")
b() := scpi(p, "X?", reply="number")
a = kind(q)
c = kind(b)
ch = channel(cap=1)
channel_send(ch, 1)
s() := channel_send(ch, 2, timeout=0.01)
d = kind(s)
ends = serial_pair(timeout_ms=10)
write(ends[0], [1, 5, 0])
r() := read_frame(ends[1], "u8", sync=1, crc="crc8", on_bad="error", timeout=0.01)
g = kind(r)
quiet = read_line(ends[1], timeout=0.01)
"#;
    let it = run_ok(src);
    assert_eq!(show(&it, "a"), "TimeoutError");
    // Quoted reply text does not decide the type.
    assert_eq!(show(&it, "c"), "ReplyError");
    assert_eq!(show(&it, "d"), "TimeoutError");
    assert_eq!(show(&it, "g"), "FrameError");
    // A silent reader is not an error.
    assert_eq!(show(&it, "quiet"), "none");
}

#[test]
fn finally_runs_however_the_block_is_left() {
    let src = r#"
log = ""
function f()
    global log
    try
        return 1
    else
        log = log + "BAD"
    finally
        log = log + "r"
    end
end function
x = f()
for i in 1 to 3
    try
        if i == 1
            continue
        end if
        break
    else
        log = log + "BAD"
    finally
        log = log + "j"
    end
end for
try
    try
        error("e")
    finally
        log = log + "e"
    end
catch c
    log = log + "c"
end
y = f()
try
    return_value = 1
else
    log = log + "o"
finally
    log = log + "f"
end
"#;
    let it = run_ok(src);
    assert_eq!(show(&it, "log"), "rjjecrof");
    // Same on one line, where no line marker separates `else`.
    let it = run_ok("function g()\n    try; return 2; else; error(\"ran\"); end\nend function\nz = g()\n");
    assert_eq!(show(&it, "z"), "2");
}
