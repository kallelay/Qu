//! v0.4.46: `` `name` `` makes a reserved word usable as a name.

use qu_interp::Interp;

fn out(src: &str) -> String {
    let mut it = Interp::new();
    if let Err(err) = it.run(src) {
        panic!("{src}\n-> {}", err.msg);
    }
    it.out.trim_end().replace("\r\n", "\n")
}

#[track_caller]
fn fails(src: &str, part: &str) {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("should fail: {src}"),
        Err(err) => assert!(err.msg.contains(part), "{src}\n-> {}", err.msg),
    }
}

#[test]
fn assignment_targets_and_reads() {
    assert_eq!(out("`end` = 4\nprint(`end`)"), "4");
    assert_eq!(out("`after` = 3\n`on` = 1\nprint(`after` + `on`)"), "4");
    assert_eq!(out("`for` = 2\n`for` += 5\nprint(`for`)"), "7");
    assert_eq!(out("`if` = 3\n`if` *= 4\nprint(`if`)"), "12");
}

#[test]
fn indexed_assignment() {
    assert_eq!(out("`after` = [1, 2, 3]\n`after`[2] = 5\nprint(`after`)"), "[1, 2, 5]");
    assert_eq!(out("`end` = [1, 2, 3]\n`end`[0] += 10\nprint(`end`)"), "[11, 2, 3]");
}

#[test]
fn function_names_and_parameters() {
    assert_eq!(out("function f(`end`)\n  return `end` * 2\nend\nprint(f(4))"), "8");
    assert_eq!(out("function `while`(x)\n  return x + 1\nend\nprint(`while`(1))"), "2");
    assert_eq!(out("`try`(x) := x * 3\nprint(`try`(2))"), "6");
}

#[test]
fn keyword_arguments() {
    assert_eq!(out("function f(`end`, `step`)\n  return `end` - `step`\nend\nprint(f(`end`=10, `step`=3))"), "7");
}

#[test]
fn for_loop_variable() {
    assert_eq!(out("t = 0\nfor `end` in 1 to 4\n  t += `end`\nend\nprint(t)"), "10");
}

#[test]
fn record_fields() {
    assert_eq!(out("r = {`end` = 7, `if` = 8}\nprint(r.`end` + r.`if`)"), "15");
}

#[test]
fn table_columns() {
    assert_eq!(out("t = table(`end` = [1, 2, 3])\nprint(t.`end`)"), "[1, 2, 3]");
}

#[test]
fn on_change_and_condition_forms() {
    let src = "`on` = 0\non change(`on`) do\n  print(\"changed\")\nend\n`on` = 1\n";
    assert_eq!(out(src), "changed");
    let src2 = "`after` = 0\non `after` > 2 do\n  print(\"big\")\nend\n`after` = 5\n";
    assert_eq!(out(src2), "big");
}

#[test]
fn escaped_non_keyword_is_the_same_variable() {
    assert_eq!(out("`x` = 5\nprint(x)\nx = 6\nprint(`x`)"), "5\n6");
}

#[test]
fn interpolation_reads_an_escaped_name() {
    assert_eq!(out("`end` = 3\nprint(\"v={`end`}\")"), "v=3");
}

#[test]
fn escaped_soft_word_does_not_open_a_block() {
    // bare `after 5` would be a timer; the escaped one is a plain name
    assert_eq!(out("`after` = 5\n`after`\nprint(`after`)"), "5");
}

#[test]
fn bad_escapes_are_clear_parse_errors() {
    fails("`a b` = 1", "`a b` is not a valid name");
    fails("`` = 1", "empty backtick name");
    fails("x = `abc", "unterminated backtick name");
    fails("`1a` = 2", "not a valid name");
    fails("`a-b` = 2", "not a valid name");
}

#[test]
fn a_bare_keyword_is_still_unusable_and_the_error_points_at_the_escape() {
    fails("end = 3", "`end` is a reserved word; write `` `end` `` to use it as a name");
    fails("x = for", "write `` `for` `` to use it as a name");
    fails("step = 2", "write `` `step` `` to use it as a name");
    fails("function f(end)\n  return 1\nend", "write `` `end` `` to use it as a name");
}

#[test]
fn timers_and_on_forms_still_parse() {
    let src = "after 0.05 do\n  print(\"timer\")\nend\nrun_for(0.2)\n";
    assert!(out(src).starts_with("timer"));
    let src2 = "x = 0\non every x < 3 do\n  print(\"hit\")\nend\nx = 1\n";
    assert!(out(src2).contains("hit"));
    // a soft word is still an ordinary name when it is bare
    assert_eq!(out("after = 3\nprint(after)"), "3");
}
