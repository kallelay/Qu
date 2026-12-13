//! v0.4.42: `scpi`, `decimate=`, `update_plot`, live HTML and paced virtual
//! ports. Timing assertions are lower bounds only (a busy machine makes
//! things slower, never faster), except where a long latency stands in for
//! "has not arrived yet".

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

/// A port whose device answers every command with `reply` (Qu source).
fn device(reply: &str) -> String {
    format!("function dev(cmd)\n    return {reply}\nend function\np = serial_mock(dev, timeout_ms=60)\n")
}

#[test]
fn scpi_reads_text_and_typed_replies() {
    let src = r#"
function dev(cmd)
    if cmd == "*IDN?"
        return "TUC,EIS,1"
    end if
    if cmd == "V?"
        return "+4.987E+00"
    end if
    if cmd == "ALL?"
        return "1.5, -2,3e2"
    end if
    if cmd == "N?"
        return "42"
    end if
    return "ON"
end function
function volts(text)
    return "got " + text
end function
p = serial_mock(dev, timeout_ms=200)
idn = scpi(p, "*IDN?")
v = scpi(p, "V?", reply="number")
all = scpi(p, "ALL?", reply="numbers")
n = scpi(p, "N?", reply="int")
on = scpi(p, "OUT?", reply="bool")
mine = scpi(p, "N?", reply=volts)
"#;
    let it = run_ok(src);
    assert_eq!(show(&it, "idn"), "TUC,EIS,1");
    assert_eq!(show(&it, "v"), "4.987");
    assert_eq!(show(&it, "all"), "[1.5, -2, 300]");
    assert_eq!(show(&it, "n"), "42");
    assert_eq!(show(&it, "on"), "true");
    assert_eq!(show(&it, "mine"), "got 42");
}

#[test]
fn scpi_never_returns_a_value_for_a_bad_reply() {
    let number = "x = scpi(p, \"V?\", reply=\"number\")\n";
    for (reply, expect) in [
        ("none", "no reply"),
        ("\"ERR\"", "is not a number"),
        ("\"\"", "is not a number"),
        ("\"1.5 V\"", "is not a number"),
        ("\"9.9E37\"", "overrange"),
        ("\"-9.9E+37\"", "overrange"),
        ("\"9.91E37\"", "overrange"),
        ("\"1e999\"", "too large"),
        ("\"#15hello\"", "binary block"),
        // "12" of "12.75": no terminator ever comes.
        ("[49, 50]", "cut short"),
        ("[255, 10]", "not text"),
    ] {
        let msg = err_of(&(device(reply) + number));
        assert!(msg.contains(expect), "{reply}: {msg}");
    }
    let msg = err_of(&(device("\"1,,3\"") + "x = scpi(p, \"V?\", reply=\"numbers\")\n"));
    assert!(msg.contains("field 1"), "{msg}");
    let msg = err_of(&(device("\"1.5\"") + "x = scpi(p, \"V?\", reply=\"int\")\n"));
    assert!(msg.contains("whole number"), "{msg}");
    let msg = err_of(&(device("\"2\"") + "x = scpi(p, \"V?\", reply=\"bool\")\n"));
    assert!(msg.contains("ON or OFF"), "{msg}");
    let msg = err_of(&(device("\"123456789\"") + "x = scpi(p, \"V?\", max_len=4)\n"));
    assert!(msg.contains("max_len"), "{msg}");
}

#[test]
fn scpi_options_are_checked() {
    for (call, expect) in [
        ("scpi(p, \"V?\", retry=2)", "unknown keyword"),
        ("scpi(p, \"V?\", retries=-1)", "whole number"),
        ("scpi(p, \"V?\", timeout=-1)", "timeout"),
        ("scpi(p, \"V?\", reply=\"float\")", "reply= is"),
        ("scpi(p, \"V?\", terminator=\"\")", "non-empty"),
    ] {
        let msg = err_of(&(device("\"1\"") + "x = " + call + "\n"));
        assert!(msg.contains(expect), "{call}: {msg}");
    }
    assert!(err_of("x = scpi(byte_stream([1]), \"V?\")\n").contains("expected a serial port"));
}

#[test]
fn scpi_terminators() {
    let src = device("[65, 13]") + "a = scpi(p, \"V?\", reply_terminator=\"\\r\")\n"
        + "b = scpi(p, \"V?\", terminator=\"\\r\\n\", reply_terminator=\"\\r\")\n";
    let it = run_ok(&src);
    assert_eq!(show(&it, "a"), "A");
    assert_eq!(show(&it, "b"), "A");
}

#[test]
fn scpi_retries_and_says_so() {
    let src = r#"
tries = 0
function dev(cmd)
    global tries
    tries = tries + 1
    if tries < 3
        return none
    end if
    return "ok"
end function
p = serial_mock(dev, timeout_ms=20)
r = scpi(p, "*IDN?", retries=2)
"#;
    let it = run_ok(src);
    assert_eq!(show(&it, "r"), "ok");
    assert_eq!(show(&it, "tries"), "3");
    assert_eq!(it.out.matches("asking again").count(), 2, "{}", it.out);
}

#[test]
fn scpi_discards_unread_input_and_reports_it() {
    let src = device("\"new\"") + "write_line(p, \"A?\")\nr = scpi(p, \"B?\")\n";
    let it = run_ok(&src);
    assert_eq!(show(&it, "r"), "new");
    assert!(it.out.contains("discarded 4 stale byte(s)"), "{}", it.out);
}

#[test]
fn scpi_does_not_take_a_late_reply_for_the_next_one() {
    let src = r#"
n = 0
function dev(cmd)
    global n
    n = n + 1
    return "answer {n}"
end function
p = serial_mock(dev, latency=0.5)
try
    a = scpi(p, "A?", timeout=0.05)
catch err
    first = err.message
end try
b = scpi(p, "B?", timeout=1.5)
"#;
    let it = run_ok(src);
    assert!(show(&it, "first").contains("no reply"));
    assert_eq!(show(&it, "b"), "answer 2");
    assert!(it.out.contains("answer 1"), "the dropped reply is named: {}", it.out);
}

#[test]
fn scpi_over_tcp() {
    use std::io::{BufRead as _, Write as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
        let mut stream = stream;
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            match line.trim() {
                "V?" => stream.write_all(b"3.25\n").unwrap(),
                "HALF?" => stream.write_all(b"12").unwrap(),
                _ => {}
            }
            line.clear();
        }
    });
    let src = format!(
        r#"
c = tcp_connect("127.0.0.1", {port})
v = scpi(c, "V?", reply="number", timeout=5)
try
    h = scpi(c, "HALF?", reply="number", timeout=0.2)
catch err
    why = err.message
end try
tcp_close(c)
"#
    );
    let it = run_ok(&src);
    assert_eq!(show(&it, "v"), "3.25");
    assert!(show(&it, "why").contains("cut short"), "{}", show(&it, "why"));
    server.join().unwrap();
}

#[test]
fn decimate_keeps_one_sample_spikes() {
    let it = run_ok("y = zeros(100000)\ny[54321] = 5\ny[777] = -3\nplot(y, decimate=200)\n");
    let s = &it.figure.current_panel().series[0];
    assert!(s.y.len() <= 200 && s.y.len() >= 3, "{}", s.y.len());
    let at = |v: f64| s.y.iter().position(|&y| y == v).map(|i| s.x[i]);
    assert_eq!(at(5.0), Some(54321.0));
    assert_eq!(at(-3.0), Some(777.0));
    assert_eq!((s.x[0], *s.x.last().unwrap()), (0.0, 99999.0));
    assert!(s.x.windows(2).all(|w| w[0] < w[1]));
    assert!(it.out.contains("drawn as"), "{}", it.out);
}

#[test]
fn decimate_is_off_by_default_and_refuses_what_it_cannot_thin() {
    let it = run_ok("plot(zeros(5000))\n");
    assert_eq!(it.figure.current_panel().series[0].y.len(), 5000);
    let it = run_ok("plot(zeros(50), decimate=100)\n");
    assert_eq!(it.figure.current_panel().series[0].y.len(), 50);
    assert!(err_of("x = [zeros(10), ones(10)]\nx[0] = 9\nplot(x, zeros(20), decimate=8)\n")
        .contains("increasing order"));
    assert!(err_of("plot(zeros(5000), decimate=2)\n").contains(">= 4"));
    assert!(err_of("scatter(zeros(5000), decimate=100)\n").contains("decimate"));
}

#[test]
fn update_plot_replaces_data_and_keeps_the_rest() {
    let it = run_ok("plot([1, 2, 3], label=\"v\", color=\"red\")\ntitle(\"T\")\nupdate_plot([4, 5, 6, 7])\n");
    let panel = it.figure.current_panel();
    assert_eq!(panel.series.len(), 1);
    assert_eq!(panel.series[0].y, vec![4.0, 5.0, 6.0, 7.0]);
    assert_eq!(panel.series[0].x, vec![0.0, 1.0, 2.0, 3.0]);
    assert_eq!(panel.series[0].label.as_deref(), Some("v"));
    assert_eq!(panel.series[0].color.as_deref(), Some("#ff0000"));

    // The first call draws; a decimated, renumbered line can grow again.
    let it = run_ok("update_plot(zeros(5000), decimate=50)\nupdate_plot(ones(9000), decimate=50)\n");
    let s = &it.figure.current_panel().series[0];
    assert!(s.y.len() <= 50 && *s.x.last().unwrap() == 8999.0);
    assert_eq!(it.figure.current_panel().series.len(), 1);

    let it = run_ok("plot([10, 20], [1, 2])\nupdate_plot([3, 4])\n");
    assert_eq!(it.figure.current_panel().series[0].x, vec![10.0, 20.0]);
}

#[test]
fn update_plot_will_not_guess_an_x_axis() {
    assert!(err_of("plot([10, 20], [1, 2])\nupdate_plot([3, 4, 5])\n").contains("pass both"));
    assert!(err_of("t = 0 to 99\nupdate_plot(t * 2, zeros(100), decimate=10)\nupdate_plot(zeros(100))\n")
        .contains("pass both"));
    assert!(err_of("update_plot([1, 2], [1, 2, 3])\n").contains("x has 2"));
    assert!(err_of("plot([1, 2])\nupdate_plot([1, 2], series=3)\n").contains("no series 3"));
}

#[test]
fn live_html_reloads_until_the_last_save() {
    let dir = std::env::temp_dir().join(format!("qu_live_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("live.html");
    let lit = path.to_string_lossy().replace('\\', "/");
    let it = run_ok(&format!(
        "update_plot([1, 2, 3])\nsavefig(\"{lit}\", refresh=0.5)\nupdate_plot([3, 2, 1])\nsavefig(\"{lit}\", refresh=0.5)\n"
    ));
    let page = std::fs::read_to_string(&path).unwrap();
    assert!(page.contains("location.reload") && page.contains("r=500") && page.contains("<svg"));
    assert!(page.trim_end().ends_with("</html>"));
    assert_eq!(it.out.matches("savefig").count(), 1, "{}", it.out);
    run_ok(&format!("plot([1, 2])\nsavefig(\"{lit}\")\n"));
    assert!(!std::fs::read_to_string(&path).unwrap().contains("location.reload"));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temporary file left");
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&dir).unwrap();
    assert!(err_of("plot([1])\nsavefig(\"x.svg\", refresh=1)\n").contains(".html"));
    assert!(err_of("plot([1])\nsavefig(\"x.html\", refresh=0.01)\n").contains("0.1"));
}

#[test]
fn paced_pair_delivers_at_the_stated_rate() {
    // 100 bytes at 10 bytes/s take 10 s: they cannot all be there at once.
    let it = run_ok("e = serial_pair(rate=10)\nwrite(e[0], zeros(100))\nn = available(e[1])\n");
    assert!(show(&it, "n").parse::<usize>().unwrap() < 100);
    // 100 bytes at 500 bytes/s, waited for: not sooner than 0.2 s.
    let started = std::time::Instant::now();
    let it = run_ok("e = serial_pair(baud=5000)\nwrite(e[0], zeros(100))\nn = len(read_bytes(e[1], 100))\n");
    assert_eq!(show(&it, "n"), "100");
    assert!(started.elapsed() >= std::time::Duration::from_millis(195), "{:?}", started.elapsed());
    let it = run_ok("e = serial_pair(latency=30)\nwrite(e[0], [1])\nn = available(e[1])\nd = serial_flush(e[1])\n");
    assert_eq!((show(&it, "n"), show(&it, "d")), ("0".to_string(), "0".to_string()));
    // A reader gives up on the port's timeout while bytes are still to come.
    let it = run_ok("e = serial_pair(latency=30, timeout_ms=10)\nwrite(e[0], [1])\nr = read_byte(e[1])\n");
    assert_eq!(show(&it, "r"), "none");
}

#[test]
fn pacing_options_are_checked() {
    assert!(err_of("e = serial_pair(rate=0)\n").contains("rate="));
    assert!(err_of("e = serial_pair(baud=9600, rate=960)\n").contains("not both"));
    assert!(err_of("e = serial_pair(latency=-1)\n").contains("latency="));
}
