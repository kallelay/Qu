//! `on change(x)`, `on <condition>`, real-time `run_for` and the unrun-timer
//! warning (v0.4.27).

use qu_interp::{input_looks_complete, Interp};

fn out(src: &str) -> String {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("{e}\n--- script ---\n{src}"));
    it.out
}

fn lines(src: &str) -> Vec<String> {
    out(src).lines().filter(|l| !l.starts_with('·')).map(str::to_string).collect()
}

fn fails(src: &str) -> String {
    let mut it = Interp::new();
    it.run(src).expect_err(src).msg
}

#[test]
fn on_change_runs_without_run_for_and_only_when_the_value_differs() {
    let got = lines("x = 1\non change(x) do v\n print(v)\nend\nx = 1\nx = 2\nx += 3\nx += 0\nx = x\nx = 0/0\nx = 0/0\nprint(\"end\")");
    assert_eq!(got, ["2", "5", "NaN", "end"]);
}

#[test]
fn do_and_the_parameter_are_optional_and_a_body_word_is_not_the_parameter() {
    assert_eq!(lines("x = 1\non change(x)\n print(\"a\")\nend\non change(x) v\n print(v)\nend\nx = 2"), ["a", "2"]);
    // `do` swallows the line break: the first body line must stay a statement
    assert_eq!(lines("x = 1\non change(x) do\n print(x)\nend\nx = 2"), ["2"]);
    assert_eq!(lines("x = 1\non change(x) do print(x) end\nx = 3"), ["3"]);
}

#[test]
fn indexed_field_and_element_writes_are_seen() {
    let src = "v = [1, 2, 3]\non change(v) do print(\"v\") end\non change(v[1]) do e\n print(e)\nend\nv[0] = 9\nv[0] = 9\nv[1] = 7";
    assert_eq!(lines(src), ["v", "v", "7"]);
    let src = "r = {a = 1, b = 2}\non change(r.a) do a\n print(a)\nend\nr = {a = 1, b = 5}\nr = {a = 4, b = 5}";
    assert_eq!(lines(src), ["4"]);
    // field assignment exists for plot handles: watch the field
    let src = "h = text(0, 0, \"t\")\nh.color = \"blue\"\non change(h.color) do c\n print(c)\nend\nh.color = \"red\"";
    assert_eq!(lines(src), ["red"]);
    assert!(fails("h = text(0, 0, \"t\")\non change(h) do end").contains("handle"));
}

#[test]
fn a_local_of_the_same_name_does_not_fire_and_a_global_write_does_at_once() {
    let src = "x = 1\non change(x) do v\n print(\"changed\", v)\nend\nfunction f()\n x = 50\nend\nfunction g()\n global x\n x = 7\n print(\"after\")\nend\nf()\ng()";
    assert_eq!(lines(src), ["changed 7", "after"]);
    assert!(fails("function f()\n y = 1\n on change(y) do end\nend\nf()").contains("local"));
}

#[test]
fn the_handler_body_writes_module_variables_and_its_parameter_is_private() {
    let src = "x = 1\nn = 0\non change(x) do v\n n += 1\n made = v * 2\nend\nfunction g()\n global x\n x = 5\n n = 100\n print(n)\nend\ng()\nprint(n, made)";
    assert_eq!(lines(src), ["100", "1 10"]);
    assert!(fails("x = 1\non change(x) do v end\nx = 2\nprint(v)").contains("`v` is not defined"));
}

#[test]
fn loop_writes_fire_even_where_the_fast_numeric_path_would_run() {
    let src = "n = 0\non change(n) do print(n) end\nfor k = 1 to 3\n n += k\nend\ni = 0\nwhile i < 2\n i += 1\n n = n + 1\nend";
    assert_eq!(lines(src), ["1", "3", "6", "7", "8"]);
}

#[test]
fn recursion_is_an_error_unless_ignored() {
    assert!(fails("x = 0\non change(x) do x += 1 end\nx = 1").contains("reentry"));
    assert!(fails("a = 0\nb = 0\non change(a) do b += 1 end\non change(b) do a += 1 end\na = 1").contains("reentry"));
    let src = "y = 1\non change(y), reentry=\"ignore\" do\n if y > 10 then\n  y = 10\n end\nend\non change(y) do print(\"seen\", y) end\ny = 50\nprint(y)";
    assert_eq!(lines(src), ["seen 10", "10"]);
    assert!(fails("y = 1\non change(y), reentry=\"loop\" do end").contains("reentry"));
}

#[test]
fn a_condition_fires_on_the_false_to_true_edge_only() {
    let src = "x = 0\nlim = 5\non x > lim do print(\"over\", x) end\nx = 6\nx = 7\nx = 1\nx = 8\nlim = 10\nlim = 2";
    assert_eq!(lines(src), ["over 6", "over 8", "over 8"]);
    // already true at registration: silent, unless now=true
    assert_eq!(lines("w = 1\non w > 0 do print(\"edge\") end\non w > 0, now=true do print(\"now\") end\nw = 2"), ["now"]);
    assert_eq!(lines("done = false\non done do print(1) end\ndone = true"), ["1"]);
    assert_eq!(lines("x = 1\non (x > 1) do\n print(\"p\")\nend\non (x > 1) and x < 9 do print(\"q\") end\nx = 3"), ["p", "q"]);
}

#[test]
fn a_condition_that_is_not_one_true_or_false_is_an_error() {
    assert!(fails("v = [1, 9]\non v > 5 do end").contains("any("));
    assert!(fails("v = 1\non v > 5 do end\nv = [1, 9]").contains("single true or false"));
    assert!(fails("x = 3\non x do end").contains("single true or false"));
    assert_eq!(lines("v = [1, 2]\non any(v > 5) do print(\"any\") end\nv[1] = 9"), ["any"]);
}

#[test]
fn conditions_see_state_that_is_not_a_variable() {
    assert_eq!(lines("q = fifo(4)\non length(q) > 1 do print(\"two\") end\npush(q, 1)\npush(q, 2)"), ["two"]);
    assert_eq!(lines("x = 0\nfunction hot()\n return x > 2\nend\non hot() do print(\"hot\") end\nx = 3"), ["hot"]);
}

#[test]
fn handlers_are_paused_started_and_removed_like_timers() {
    let src = "x = 0\non change(x), name=h do\n print(x)\nend\nx = 1\npause(h)\nx = 2\nstart(h)\nx = 2\nx = 3\nstop(h)\nx = 4\nstart(h)\nx = 5\nremove(h)\nx = 6\nprint(h)";
    assert_eq!(lines(src), ["1", "3", "5", "handler(on change(x), removed)"]);
    assert!(fails("x = 0\non change(x), name=h do end\nremove(h)\nstart(h)").contains("removed"));
    // the same handle again replaces, rather than doubling
    assert_eq!(lines("x = 0\non change(x), name=h do print(\"old\") end\non change(x), name=h do print(\"new\") end\nx = 1"), ["new"]);
}

#[test]
fn on_stays_an_ordinary_name() {
    assert_eq!(lines("on = 5\non += 1\nprint(on)\non = [1, 2]\non[0] = 7\nprint(on)"), ["6", "[7, 2]"]);
    assert_eq!(lines("function on(x)\n print(x)\nend\non(3)"), ["3"]);
}

#[test]
fn unimplemented_on_forms_say_so() {
    for src in [
        "on signal(\"SIGINT\") do end",
        "on key \"space\" do end",
        "on connect(server) do client end",
        "on disagree(t) do end",
        "on overrun d\nend",
        "on fault e do\nend",
        "on watch(\"a\") do change\nend",
        "on step do\nend",
    ] {
        assert!(fails(src).contains("not implemented"), "{src}: {}", fails(src));
    }
}

#[test]
fn the_repl_waits_for_end_and_pool_options_are_not_blocks() {
    assert!(!input_looks_complete("on change(x) do v\n"));
    assert!(!input_looks_complete("on x > 5\n"));
    assert!(input_looks_complete("on x > 5\n print(x)\nend"));
    assert!(input_looks_complete("on(x)"));
    assert!(input_looks_complete("pool p with cpu = 2\n on full = queue\nend pool"));
    let mut it = Interp::new();
    it.run_repl_line("x = 1").unwrap();
    it.run_repl_line("on change(x), reentry=\"ignore\" do\n x = 10\nend").unwrap();
    let echo = it.run_repl_line("x = 99").unwrap().unwrap();
    assert_eq!(qu_interp::display_value(&echo.1), "10");
}

#[test]
fn timers_no_run_for_drove_are_reported() {
    let mut it = Interp::new();
    it.run("every 1 do\n a = 1\nend").unwrap();
    let w = it.unrun_timer_warning().unwrap();
    assert!(w.contains("every 1 s") && w.contains("never called"), "{w}");
    it.run("run_for(1)").unwrap();
    assert_eq!(it.unrun_timer_warning(), None);
    it.run("after 1 do\n a = 2\nend").unwrap();
    assert!(it.unrun_timer_warning().unwrap().contains("after the last"));
    let mut it = Interp::new();
    it.run("t = timer(1)\non elapsed(t) do\n a = 1\nend\nremove(t)").unwrap();
    assert_eq!(it.unrun_timer_warning(), None);
}

#[test]
fn realtime_follows_the_wall_clock_and_reports() {
    let t0 = std::time::Instant::now();
    let o = out("every 0.05 do\n a = 1\nend\nrun_for(0.2, realtime=true)\ns = run_for_stats()\nprint(s.paced, s.steps, s.skipped)");
    assert!(t0.elapsed().as_millis() >= 199);
    assert!(o.contains("start lateness mean") && o.contains("true 4 0"), "{o}");
    // simulated stays the default and prints no report
    assert!(!out("every 0.05 do\n a = 1\nend\nrun_for(0.2)").contains("real time"));
}

#[test]
fn overrun_policies() {
    // the body takes 120 ms of a 50 ms period: lower bounds only, so a busy
    // machine cannot fail this
    let slow = "n = 0\nevery 0.05 do\n n += 1\n sleep(120)\nend\n";
    let o = out(&format!("{slow}run_for(0.5, realtime=true)\ns = run_for_stats()\nprint(s.steps, s.skipped, s.overruns >= 8)"));
    assert!(o.contains("10 0 true"), "{o}");
    let o = out(&format!("{slow}run_for(0.5, realtime=true, overrun=\"skip\")\ns = run_for_stats()\nprint(s.skipped >= 4, s.steps + s.skipped, s.missed >= s.skipped, len(s.skipped_times) == s.skipped)"));
    assert!(o.contains("true 10 true true") && o.contains("skipped") && o.contains("every 0.05 s"), "{o}");
    assert!(fails(&format!("{slow}run_for(0.5, realtime=true, overrun=\"error\")")).contains("missed its deadline"));
    let t = "every 0.1 do\n a = 1\nend\n";
    assert!(fails(&format!("{t}run_for(1, overrun=\"skip\")")).contains("realtime=true"));
    assert!(fails(&format!("{t}run_for(1, realtime=true, pace=2)")).contains("pace=1"));
    assert!(fails(&format!("{t}run_for(1, realtime=true, overrun=\"drop\")")).contains("overrun"));
}
