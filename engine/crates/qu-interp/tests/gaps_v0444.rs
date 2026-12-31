//! v0.4.44 gaps from the SHIELD bridge session: list comprehensions,
//! `colnames` / `keys(table)`, `after` (and `every` / `at`) as variable
//! names, and the frequency axis on `welch`.

use qu_interp::Interp;

fn out(src: &str) -> String {
    let mut it = Interp::new();
    if let Err(err) = it.run(src) {
        panic!("{src}\n-> {}", err.msg);
    }
    it.out.trim_end().replace("\r\n", "\n")
}

#[track_caller]
fn fails(src: &str, part: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("should fail: {src}"),
        Err(err) => {
            assert!(err.msg.contains(part), "{src}\n-> {}", err.msg);
            format!("{}", err)
        }
    }
}

// ---------------------------------------------------- list comprehensions

#[test]
fn comprehension_maps_and_filters() {
    assert_eq!(out("xs = [1, -2, 3, 4]\nprint([x*2 for x in xs])"), "[2, -4, 6, 8]");
    assert_eq!(out("xs = [1, -2, 3, 4]\nprint([x*x for x in xs if x > 0])"), "[1, 9, 16]");
    assert_eq!(out("print([x for x in [1, 2] if x > 100])"), "[]");
}

#[test]
fn comprehension_walks_what_a_for_loop_walks() {
    assert_eq!(out("print([i for i in 1 to 5])"), "[1, 2, 3, 4, 5]");
    assert_eq!(out("print([i for i in 0 to 10 step 5])"), "[0, 5, 10]");
    assert_eq!(out("print([length(s) for s in (\"a\", \"bb\")])"), "[1, 2]");
    assert_eq!(out("t = table(a=[1,2], b=[3,4])\nprint([r.a + r.b for r in t])"), "[4, 6]");
    // a string is refused exactly as `for c in "abc"` refuses it
    fails("s = [c for c in \"abc\"]", "cannot iterate a string");
}

#[test]
fn comprehension_result_shape_follows_the_literal() {
    // numbers -> vector, booleans -> mask (usable as a selector)
    assert_eq!(out("xs = [5, 6, 7]\nm = [x > 5 for x in xs]\nprint(xs[m])"), "[6, 7]");
    // strings, vectors and records stay as they are in a list
    assert_eq!(out("print([\"a\" + str(i) for i in 1 to 2])"), "(\"a1\", \"a2\")");
    assert_eq!(out("print([[i, i*2] for i in 1 to 2])"), "([1, 2], [2, 4])");
}

#[test]
fn comprehension_variable_does_not_leak_or_clobber() {
    assert_eq!(out("x = 99\nys = [x+1 for x in [1, 2]]\nprint(x)"), "99");
    let e = fails("ys = [q for q in [1, 2]]\nprint(q)", "not defined");
    assert!(e.contains("q"), "{e}");
    // inside a function, and with the same name as the function's own local
    assert_eq!(
        out("function f(k)\n  i = 7\n  r = [i*k for i in 1 to 3]\n  return (r, i)\nend function\nprint(f(10))"),
        "([10, 20, 30], 7)"
    );
    // an error inside still restores the name
    assert_eq!(out("x = 5\ntry\n  y = [x + nope for x in [1]]\ncatch e\n  print(x)\nend try"), "5");
}

#[test]
fn comprehension_sees_enclosing_locals_and_errors_name_the_line() {
    assert_eq!(out("function g()\n  y = 5\n  return [y + j for j in 1 to 2]\nend function\nprint(g())"), "[6, 7]");
    // the failing line is the statement's own (`e.line`), not the start of the file
    assert_eq!(
        out("a = 1\nb = 2\ntry\n  c = [nope + x for x in [1, 2]]\ncatch e\n  print(e.line)\n  print(e.message)\nend try"),
        "4\n`nope` is not defined -- did you mean `none`?"
    );
    fails("xs = [1, 2]\nq = [x for x in xs if x]", "true or false");
}

#[test]
fn comprehension_can_span_lines() {
    assert_eq!(out("print([\n  x * 2\n  for x in [1, 2]\n  if x > 1\n])"), "[4]");
}

#[test]
fn comprehension_misuse_has_clear_errors() {
    fails("q = [1, 2 for x in [1]]", "exactly one expression");
    fails("q = [x for x in [1] for y in [2]]", "one `for` clause");
    fails("q = [x for x [1]]", "expected `in`");
}

// ------------------------------------------------- colnames / keys(table)

#[test]
fn colnames_and_keys_of_a_table() {
    let src = "t = table(a=[1,2], b=[3,4])\nprint(colnames(t))\nprint(keys(t))\nprint(length(colnames(t)))";
    assert_eq!(out(src), "(\"a\", \"b\")\n(\"a\", \"b\")\n2");
    fails("colnames([1, 2])", "expected a table");
    fails("colnames()", "exactly one argument");
    // dicts and records keep working
    assert_eq!(out("print(keys({x = 1, y = 2}))"), "(\"x\", \"y\")");
}

// ------------------------------------------- `after` and friends as names

#[test]
fn timer_words_are_still_usable_as_variables() {
    assert_eq!(out("after = [1, 2, 3]\nafter[1] = 9\nprint(after)"), "[1, 9, 3]");
    assert_eq!(out("after = [1, 2, 3]\nx = after[0] + 1\nprint(x)"), "2");
    assert_eq!(out("r = {after = 4}\nprint(r.after)"), "4");
    assert_eq!(out("every = [1, 2]\nevery[0] = 7\nprint(every)"), "[7, 2]");
    assert_eq!(out("at = {k = 3}\nprint(at.k)"), "3");
}

#[test]
fn timers_still_parse() {
    let src = "n = 0\nafter .5 do\n  n += 10\nend\nafter (0.25 + 0.25) do\n  n += 1\nend\nevery 0.2 do\n  n += 100\nend\nrun_for(1)\nprint(n)";
    // two one-shots (11) and five periodic firings (500)
    assert!(out(src).ends_with("511"), "{}", out(src));
}

// ----------------------------------------------------------- welch axis

#[test]
fn welch_result_carries_its_frequency_axis() {
    let src = "fs = 1000\nt = linspace(0, 1, 1001)\nx = sin(2*pi*50*t)\ns = welch(x, fs, nperseg=256)\nprint(length(s.freq) == s.bins)\nprint(s.freq[0])\nprint(s.freq[128])";
    assert_eq!(out(src), "true\n0\n500");
}
