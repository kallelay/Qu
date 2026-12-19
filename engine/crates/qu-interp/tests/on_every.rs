//! `on every <condition>` and `on every(x)` (v0.4.45): handlers that run on
//! every write, not only on a flip or a different value.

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
fn a_condition_fires_on_every_write_while_true() {
    let src = "x = 5\non every x < 3 do\n print(\"fire\", x)\nend\nx = 2\nx = 1\nx = 0\nprint(\"end\")";
    assert_eq!(lines(src), ["fire 2", "fire 1", "fire 0", "end"]);
}

#[test]
fn same_value_writes_count_and_a_false_condition_does_not_fire() {
    let src = "x = 1\non every x < 3 do print(\"f\", x) end\nx = 1\nx = 1\nx += 0\nx = 9\nx = 9\nx = 2";
    assert_eq!(lines(src), ["f 1", "f 1", "f 1", "f 2"]);
}

#[test]
fn nothing_fires_at_registration_unless_now() {
    assert_eq!(lines("x = 1\non every x < 3 do print(\"f\") end\nprint(\"after\")"), ["after"]);
    assert_eq!(lines("x = 1\non every x < 3, now=true do print(\"f\") end\nprint(\"after\")"), ["f", "after"]);
    // now= with a false condition fires nothing
    assert_eq!(lines("x = 9\non every x < 3, now=true do print(\"f\") end\nprint(\"after\")"), ["after"]);
    assert_eq!(lines("x = 1\non every(x), now=true do v\n print(\"f\", v)\nend\nprint(\"after\")"), ["f 1", "after"]);
}

#[test]
fn every_write_to_a_variable_binds_the_value() {
    let src = "x = 1\non every(x) do v\n print(\"w\", v)\nend\nx = 1\nx = 2\nx += 0\nx = x";
    assert_eq!(lines(src), ["w 1", "w 2", "w 2", "w 2"]);
    // do and the parameter are optional
    assert_eq!(lines("x = 1\non every(x)\n print(\"a\")\nend\nx = 3"), ["a"]);
}

#[test]
fn element_and_handle_field_targets() {
    let src = "v = [1, 2, 3]\non every(v[1]) do e\n print(e)\nend\nv[0] = 9\nv[1] = 2\nv[2] = 3\nv[1] = 5\nv = [0, 0, 0]";
    assert_eq!(lines(src), ["2", "5", "0"]);
    let src = "h = text(0, 0, \"t\")\non every(h.color) do c\n print(c)\nend\nh.color = \"red\"\nh.color = \"red\"\nh.size = 3";
    assert_eq!(lines(src), ["red", "red"]);
    // a record is replaced as a whole: that is a write to its field
    let src = "r = {a = 1, b = 2}\non every(r.a) do a\n print(a)\nend\nr = {a = 1, b = 5}\nr = {a = 4, b = 5}";
    assert_eq!(lines(src), ["1", "4"]);
    let src = "m = [1, 2; 3, 4]\non every(m[0, 1]) do q\n print(q)\nend\nm[0, 1] = 2\nm[1, 0] = 5";
    assert_eq!(lines(src), ["2"]);
}

#[test]
fn compound_in_place_loop_and_global_writes_are_seen() {
    let src = "x = 0\nn = 0\nfunction bump()\n global x\n x = x + 1\nend\nfunction mine()\n x = 99\nend\non every x < 100 do n += 1 end\nbump()\nmine()\nx += 1\nfor x = 1 to 3\nend\nprint(n)";
    assert_eq!(lines(src), ["5"]);
    let src = "a = [3, 1, 2]\non every(a) do print(\"w\") end\n@a.sort()\na = sort(a)";
    assert_eq!(lines(src), ["w", "w"]);
}

#[test]
fn once_repeat_and_rearm_count_firings() {
    assert_eq!(lines("n = 0\non every n >= 0 once do print(\"f\", n) end\nn = 1\nn = 2"), ["f 1"]);
    assert_eq!(lines("n = 0\non every n >= 0, repeat=2 do print(\"f\", n) end\nn = 1\nn = 2\nn = 3"), ["f 1", "f 2"]);
    assert_eq!(lines("x = 0\non every(x) once as h do print(\"f\", x) end\nx = 1\nx = 1\nrearm(h)\nx = 2\nx = 3"), ["f 1", "f 2"]);
    assert_eq!(
        lines("x = 0\non every x >= 0, repeat=1 as h do print(\"f\", x) end\nx = 1\nx = 2\nrearm(h)\nx = 3"),
        ["f 1", "f 3"]
    );
}

#[test]
fn pause_start_remove_and_the_handle() {
    let src = "x = 0\non every x >= 0 as h do\n print(x)\nend\nprint(h)\nx = 1\npause(h)\nx = 2\nstart(h)\nx = 3\nremove(h)\nx = 4\nprint(h)";
    assert_eq!(lines(src), ["handler(on every x >= 0, enabled)", "1", "3", "handler(on every x >= 0, removed)"]);
    let src = "x = 0\non every(x), name=h do\n print(x)\nend\nprint(h)\nx = 1\nx = 1";
    assert_eq!(lines(src), ["handler(on every(x), enabled)", "1", "1"]);
}

#[test]
fn handler_stats_counts_firings() {
    let src = "x = 0\non every x >= 0 as h do end\nx = 1\nx = 1\ns = handler_stats(h)\nprint(s.fired, s.handler)";
    assert_eq!(lines(src), ["2 on every x >= 0"]);
}

#[test]
fn reentry_is_an_error_unless_ignored() {
    assert!(fails("x = 0\non every x < 5 do x = x + 1 end\nx = 1").contains("reentry"));
    assert!(fails("x = 0\non every(x) do x = x + 1 end\nx = 1").contains("reentry"));
    let src = "x = 10\non every x > 0, reentry=\"ignore\" do\n x = x - 1\n print(\"in\", x)\nend\nx = 3\nprint(\"after\", x)";
    assert_eq!(lines(src), ["in 2", "after 2"]);
    let src = "x = 10\non every(x), reentry=\"ignore\" do v\n x = v - 1\n print(\"in\", x)\nend\nx = 3\nprint(\"after\", x)";
    assert_eq!(lines(src), ["in 2", "after 2"]);
    // writing something else is fine, and a write that makes the condition false is not an error
    assert_eq!(lines("x = 1\nn = 0\non every x < 3 do n += 1\n x = 10\nend\nx = 2\nx = 2\nprint(n, x)"), ["2 10"]);
}

#[test]
fn an_error_in_the_handler_stops_the_script() {
    let err = fails("x = 1\non every x > 0 do\n error(\"boom\")\nend\nx = 2\nprint(\"not reached\")");
    assert!(err.contains("boom"), "{err}");
    let err = fails("x = 1\non every(x) do\n error(\"boom\")\nend\nx = 2");
    assert!(err.contains("boom"), "{err}");
}

#[test]
fn what_cannot_be_watched_is_an_error() {
    assert!(fails("function f()\n q = 1\n on every q < 3 do end\nend\nf()").contains("local"));
    assert!(fails("function f(a)\n return a > 1\nend\nx = 1\non every f(x) do end").contains("cannot be told"));
    assert!(fails("on every y < 3 do end").contains("not defined"));
    assert!(fails("x = 1\non every x do end").contains("true or false"));
    assert!(fails("x = 1\non every x < 3, name=x do end").contains("overwrite"));
    assert!(fails("x = 1\non every x < 3, reentry=\"loop\" do end").contains("reentry"));
    assert!(fails("q = queue(4)\non every size(q) < 3 do end").len() > 0);
}

#[test]
fn the_parser_keeps_every_as_a_name_and_a_timer() {
    // a variable called `every` in a bare condition is still a condition
    assert_eq!(lines("every = 2\non every == 1 do print(\"hit\") end\nevery = 1\nevery = 2\nevery = 1"), ["hit", "hit"]);
    assert_eq!(lines("every = false\non every do print(\"hit\") end\nevery = true"), ["hit"]);
    assert_eq!(lines("every = false\non every once do print(\"hit\") end\nevery = true\nevery = false\nevery = true"), ["hit"]);
    assert_eq!(lines("every = false\non every as h do print(\"hit\") end\nevery = true\nprint(h)"), ["hit", "handler(on every, enabled)"]);
    // the timer form and assignment to `every` are untouched
    assert_eq!(lines("every = 5\nprint(every)"), ["5"]);
    assert_eq!(lines("n = 0\nevery 0.1 do\n n += 1\nend\nrun_for(0.35)\nprint(n >= 2)"), ["true"]);
}

#[test]
fn the_repl_waits_for_end() {
    assert!(!input_looks_complete("on every x < 3\n"));
    assert!(!input_looks_complete("on every(x) do v\n"));
    assert!(input_looks_complete("on every x < 3\n print(x)\nend"));
    assert!(input_looks_complete("on every(x) do v\n print(v)\nend"));
    let mut it = Interp::new();
    it.run_repl_line("x = 5").unwrap();
    it.run_repl_line("on every x < 3 do\n print(\"f\", x)\nend").unwrap();
    it.run_repl_line("x = 1").unwrap();
    it.run_repl_line("x = 1").unwrap();
    assert_eq!(it.out.lines().filter(|l| l.starts_with("f ")).count(), 2);
}

#[test]
fn the_older_forms_are_unchanged() {
    let src = "x = 5\non x < 3 do print(\"edge\", x) end\nx = 2\nx = 1\nx = 9\nx = 0";
    assert_eq!(lines(src), ["edge 2", "edge 0"]);
    let src = "x = 1\non change(x) do v\n print(v)\nend\nx = 1\nx = 2\nx = 2";
    assert_eq!(lines(src), ["2"]);
}
