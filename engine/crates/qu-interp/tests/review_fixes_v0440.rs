//! v0.4.40: fixes from the 0.4.38 design review. Each test is written in the
//! form that was broken.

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

// ---- F-02: `not` is looser than the comparisons ----

#[test]
fn not_negates_the_whole_comparison() {
    assert_eq!(out("x = 3\nif not x == 5\n  print(\"not 5\")\nelse\n  print(\"5\")\nend"), "not 5");
    assert_eq!(out("print(not 1 > 2)\nprint(not 2 == 2)"), "true\nfalse");
    // still tighter than `and` / `or`
    assert_eq!(out("print(not false and false)\nprint(not true or true)"), "false\ntrue");
    assert_eq!(out("x = 1\nwhile not x >= 3\n  x += 1\nend\nprint(x)"), "3");
}

#[test]
fn not_where_only_an_operand_fits_still_parses() {
    assert_eq!(out("a = false\nb = true\nprint(b == not a)"), "true");
}

// ---- F-03: a boolean is not an index ----

#[test]
fn a_boolean_scalar_index_is_an_error() {
    fails("s = [10, 20, 30]\nprint(s[true])", "mask");
    fails("s = [10, 20, 30]\nprint(s[false])", "not a position");
    fails("s = [10, 20, 30]\nx = 1\nprint(s[x > 0])", "not a position");
    fails("s = [10, 20, 30]\ns[true] = 5", "not a position");
    fails("s = [10, 20, 30]\nprint(s[true:2])", "not a position");
    fails("l = (1, 2, 3)\nprint(l[true])", "not a position");
    assert_eq!(out("s = [10, 20, 30]\nprint(s[[true, false, true]])"), "[10, 30]");
    assert_eq!(out("s = [10, 20, 30]\nprint(s[s > 15])"), "[20, 30]");
}

// ---- F-04: `const` is read-only ----

#[test]
fn a_constant_cannot_be_assigned() {
    fails("const Fs = 5000\nFs = 1000", "constant");
    fails("const Fs = 5000\nFs += 1", "line 1");
    fails("const v = [1, 2]\nv[0] = 9", "constant");
    fails("const Fs = 5\nfor Fs = 0 to 3\nend", "constant");
    fails("const Fs = 5\nref y = Fs", "constant");
    fails("const Fs = 5\nconst Fs = 6", "constant");
    // the fast loop paths refuse too
    fails("const k = 0\nfor i = 0 to 9\n  k += 1\nend", "constant");
    fails("const k = 0\nj = 0\nwhile j < 3\n  j += 1\n  k = j\nend", "constant");
    fails("const Fs = 5\nfunction f()\n  global Fs\n  Fs = 1\nend function\nf()", "constant");
}

#[test]
fn a_constant_leaves_other_scopes_and_loops_alone() {
    // a function's local of the same name is its own variable
    let src = "const n = 5\nfunction f()\n  n = 1\n  return n\nend function\nprint(f() + n)";
    assert_eq!(out(src), "6");
    // the same declaration running again is not an assignment
    assert_eq!(out("for i = 0 to 2\n  const k = i\nend\nprint(k)"), "2");
    // a constant declared in a call ends with the call
    let src = "function f()\n  const c = 1\n  return c\nend function\nfunction g()\n  c = 2\n  c = 3\n  return c\nend function\nprint(f() + g())";
    assert_eq!(out(src), "4");
}

#[test]
fn a_contract_on_a_constant_is_checked_not_ignored() {
    fails("const N as integer = 2.5", "integer");
    fails("const v as vector(3) = [1, 2]", "vector(3)");
    assert_eq!(out("const v as vector(2) = [1, 2]\nprint(v)"), "[1, 2]");
}

// ---- F-08: sort direction and other optional arguments ----

#[test]
fn sort_takes_the_direction_in_words() {
    for call in ["\"desc\"", "\"descending\"", "true", "descending = true", "descending = \"desc\""] {
        assert_eq!(out(&format!("print(sort([3, 1, 2], {call}))")), "[3, 2, 1]", "{call}");
    }
    for call in ["\"asc\"", "\"ascending\"", "false", "descending = false"] {
        assert_eq!(out(&format!("print(sort([3, 1, 2], {call}))")), "[1, 2, 3]", "{call}");
    }
    assert_eq!(out("print(argsort([3, 1, 2], \"desc\"))"), "[0, 2, 1]");
    assert_eq!(out("print(sort((\"a\", \"b\"), \"desc\"))"), "(\"b\", \"a\")");
}

#[test]
fn a_direction_that_means_nothing_is_an_error() {
    fails("sort([3, 1, 2], 1)", "direction");
    fails("sort([3, 1, 2], \"down\")", "down");
    fails("argsort([3, 1, 2], \"zzz\")", "zzz");
    fails("sort([3, 1, 2], true, descending = false)", "disagree");
}

#[test]
fn junk_second_arguments_are_refused() {
    let v = "v = [3, 1, 2, 5, 4, 9]\n";
    for call in [
        "head(v, \"zzz\")",
        "tail(v, \"zzz\")",
        "head(v, -1)",
        "fft(v, \"zzz\")",
        "ifft(v, \"zzz\")",
        "fft(v, 8, 9)",
        "flip(v, \"zzz\")",
        "range(v, \"zzz\")",
        "first(v, \"3\")",
        "last(v, 2)",
    ] {
        let mut it = Interp::new();
        assert!(it.run(&format!("{v}{call}")).is_err(), "should fail: {call}");
    }
    assert_eq!(out(&format!("{v}print(head(v, 2))\nprint(len(fft(v, 8)))\nprint(first(v))")), "[3, 1]\n8\n3");
}

// ---- F-09: a Hz or s index needs an axis (already so in 0.4.39) ----

#[test]
fn a_frequency_index_on_a_plain_spectrum_is_an_error() {
    fails("x = sin(2 * pi * (0 to 499) / 20)\nX = fft(x)\nprint(X[50 Hz])", "unit in an index");
    fails("x = [1, 2, 3]\nprint(x[1 s])", "unit in an index");
}

// ---- F-11: NaN propagates by default ----

#[test]
fn nan_propagates_through_the_order_statistics() {
    for f in ["max", "min", "median"] {
        assert_eq!(out(&format!("print({f}([1, nan, 3]))")), "NaN", "{f}");
        assert_eq!(out(&format!("print({f}([nan, 1, 3], on_invalid = \"propagate\"))")), "NaN", "{f}");
    }
    assert_eq!(out("print(quantile([1, nan, 3], 0.5))"), "NaN");
    assert_eq!(out("print(percentile([1, nan, 3], 50))"), "NaN");
    assert_eq!(out("print(argmax([1, nan, 3]))\nprint(argmin([1, nan, 3]))"), "1\n1");
    assert_eq!(out("print(median([1, nan, 3], on_invalid = \"ignore\"))"), "2");
    assert_eq!(out("print(max([1, nan, 3], on_invalid = \"ignore\"))"), "3");
    assert_eq!(out("print(max([1, nan; 3, 4], axis = 0))"), "[3, NaN]");
    assert_eq!(out("print(median([1, nan; 3, 4], axis = 0))"), "[2, NaN]");
    assert_eq!(out("print(argmax([1, 3; nan, 4], axis = 0))"), "[1, 1]");
    // two arguments are elementwise, and the number still wins there
    assert_eq!(out("print(max(1, nan))"), "1");
}

// ---- F-13: a variable named `timer` is that variable ----

#[test]
fn a_timer_variable_called_timer_runs() {
    let src = "timer = timer()\ntimer.start()\nsleep(30)\nprint(elapsed(timer) > 0.01)\nprint(timer.elapsed() > 0.01)";
    assert_eq!(out(src), "true\ntrue");
}

#[test]
fn the_namespace_aliases_work_without_such_a_variable() {
    assert_eq!(out("timer.start()\nsleep(20)\nprint(timer.elapsed() > 0.01)"), "true");
    assert_eq!(out("print(len(signals.square(10, 100, 20)))"), "20");
}

// ---- F-14: a vector of numbers is not a condition ----

#[test]
fn a_numeric_vector_condition_is_an_error() {
    fails("if [0, 0]\n  print(1)\nend", "any(");
    fails("x = [1, 0]\nwhile x\n  x = [0, 0]\nend", "all(");
    fails("x = [1, 2]\nprint(x ? 1 : 2)", "any(");
    fails("x = [1, 2]\ndo\nloop until x", "any(");
    // masks, single values and emptiness tests keep their meaning
    assert_eq!(out("if [false, true]\n  print(1)\nend"), "1");
    assert_eq!(out("x = []\nif x\n  print(1)\nelse\n  print(0)\nend"), "0");
    assert_eq!(out("if [5]\n  print(1)\nend"), "1");
}
