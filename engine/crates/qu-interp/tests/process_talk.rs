//! `exec`, `shell` and the `process_*` functions with programs that write a
//! lot, read a lot, or answer line by line.

use qu_interp::Interp;

fn run(src: &str) -> String {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|err| panic!("{}\n{src}", err.msg));
    it.out
}

/// A program that is there on every system: `text` a thousand times and more.
fn many_lines() -> &'static str {
    if cfg!(windows) {
        r#"exec("cmd", ["/C", "for /L %i in (1,1,12000) do @echo 0123456789"], timeout=60)"#
    } else {
        r#"exec("sh", ["-c", "yes 0123456789 | head -n 12000"], timeout=60)"#
    }
}

#[test]
fn a_time_limit_does_not_stop_a_program_with_a_long_output() {
    // a pipe holds 64 KB: the program waited for a reader that waited for it
    let out = run(&format!("r = {}\nprint(r.success, r.timed_out, len(replace(r.stdout, \"\\r\", \"\")))", many_lines()));
    assert_eq!(out, "true false 132000\n");
}

#[test]
fn a_program_that_reads_and_writes_a_lot_is_served_both_ways() {
    let sort = if cfg!(windows) { "C:/Windows/System32/sort.exe" } else { "sort" };
    let out = run(&format!(
        "line = \"0123456789\\n\"\nall = join([line for i in 1 to 20000], \"\")\nr = exec(\"{sort}\", [], stdin=all, timeout=60)\nprint(r.success, len(replace(r.stdout, \"\\r\", \"\")))"
    ));
    assert_eq!(out, "true 220000\n");
}

#[test]
fn what_was_printed_before_the_time_was_over_is_kept() {
    let slow = if cfg!(windows) {
        r#"exec("cmd", ["/C", "echo first& ping -n 20 127.0.0.1 >nul"], timeout=1)"#
    } else {
        r#"exec("sh", ["-c", "echo first; sleep 20"], timeout=1)"#
    };
    assert_eq!(run(&format!("r = {slow}\nprint(trim(r.stdout), r.success, r.timed_out)")), "first false true\n");
}

#[test]
fn quotes_reach_the_command_shell() {
    let out = run("r = exec(\"echo \\\"a b\\\" c\", shell=true)\nprint(trim(r.stdout))");
    // cmd's echo keeps quotes, sh takes them away
    assert_eq!(out, if cfg!(windows) { "\"a b\" c\n" } else { "a b c\n" });
}

#[test]
fn a_program_is_talked_to_line_by_line() {
    // `more`/`cat` give back what they read; cat does so at once
    let (program, args) = if cfg!(windows) { ("cmd", r#"["/V:ON", "/Q", "/C", "for /L %i in (1,1,3) do (set /p x=& echo got !x!)"]"#) } else { ("cat", "[]") };
    let out = run(&format!(
        "p = process_spawn(\"{program}\", {args}, stdin=true)\nprocess_write(p, \"21\\n\")\na = process_read_line(p, timeout=20)\nprocess_write(p, \"4\\n\")\nb = process_read_line(p, timeout=20)\nprint(ends_with(trim(a), \"21\"), ends_with(trim(b), \"4\"))\nprint(process_read_line(p, timeout=0.1))\nprocess_write(p, none)\nprint(process_wait(p).timed_out)\ntry\n    process_write(p, \"x\")\ncatch err\n    print(contains(err.message, \"stdin=true\"))\nend"
    ));
    assert_eq!(out, "true true\nnone\nfalse\ntrue\n");
}

#[test]
fn a_program_left_behind_does_not_make_a_poll_wait() {
    // the program ends at once; the one it started holds its pipes open
    let (program, args) = if cfg!(windows) {
        ("cmd", r#"["/C", "start /b ping -n 9 127.0.0.1 >nul"]"#)
    } else {
        ("sh", r#"["-c", "sleep 8 &"]"#)
    };
    let out = run(&format!(
        "p = process_spawn(\"{program}\", {args})\ntic()\nr = process_wait(p, timeout=5)\nprint(r.success, process_is_running(p), toc() < 4)"
    ));
    assert_eq!(out, "true false true\n");
}

#[test]
fn a_program_can_be_stopped_while_a_read_waits_for_it() {
    let sort = if cfg!(windows) { "C:/Windows/System32/sort.exe" } else { "cat" };
    let out = run(&format!(
        "function stopper(p)\n    pause(1 s)\n    return process_kill(p)\nend\np = process_spawn(\"{sort}\", [], stdin=true)\nw = spawn(\"stopper\", p)\nprint(read_line(p))\nprint(join(w))"
    ));
    assert_eq!(out, "none\ntrue\n");
}

#[test]
fn a_program_can_be_stopped_while_a_write_waits_for_it() {
    // one that never reads: the pipe fills and the write waits
    let (program, args) = if cfg!(windows) { ("C:/Windows/System32/ping.exe", r#"["-n", "15", "127.0.0.1"]"#) } else { ("sleep", r#"["15"]"#) };
    let out = run(&format!(
        "function stopper(p)\n    pause(1 s)\n    return process_kill(p)\nend\np = process_spawn(\"{program}\", {args}, stdin=true)\nw = spawn(\"stopper\", p)\ntic()\ntry\n    process_write(p, repeat_str(\"x\", 2000000))\ncatch err\nend\nprint(toc() < 8, join(w))"
    ));
    assert_eq!(out, "true true\n");
}

#[test]
fn stdin_takes_text_and_none_is_no_input() {
    let sort = if cfg!(windows) { "C:/Windows/System32/sort.exe" } else { "sort" };
    assert_eq!(run(&format!("r = exec(\"{sort}\", [], stdin=none)\nprint(len(r.stdout))")), "0\n");
    let err = Interp::new().run(&format!("exec(\"{sort}\", [], stdin=[\"a\"])")).expect_err("a list").msg;
    assert!(err.contains("the text to send"), "{err}");
}

#[test]
fn what_would_be_left_out_without_a_word_is_an_error() {
    let err = |src: &str| Interp::new().run(src).expect_err(src).msg;
    assert!(err("exec(\"echo\", [\"a\"], shell=true)").contains("whole command line"));
    assert!(err("exec(\"cmd\", [], timeout=\"1\")").contains("number of seconds"));
    assert!(err("p = process_spawn(\"hostname\")\nprocess_wait(p, timeout=\"1\")").contains("number of seconds"));
}
