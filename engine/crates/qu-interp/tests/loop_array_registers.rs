//! The register fast path for `for`/`while` loops: entering a loop must not
//! cost the length of the arrays it touches, and holding variables in
//! registers must not change what the script sees.

use qu_interp::{Interp, Value};
use std::time::Instant;

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn nums(it: &Interp, n: &str) -> Vec<f64> {
    match it.get(n) {
        Some(Value::Vec(v)) => v.to_vec(),
        Some(Value::Num(x)) => vec![*x],
        other => panic!("`{n}` is {other:?}"),
    }
}

/// An inner loop entered 2000 times over an array of two million elements.
/// Copying the array on each entry moves tens of gigabytes; not copying it
/// takes milliseconds, so the bound is far from both.
fn assert_entry_is_cheap(body: &str) {
    let src = format!(
        "function f(b)\n s = 0\n for j = 0 to 1999\n{body}\n end for\n return s + b[0] + b[7999]\nend function\n\
         a = zeros(2000000)\nr = f(a)\n"
    );
    let t = Instant::now();
    run(&src);
    let secs = t.elapsed().as_secs_f64();
    assert!(secs < 3.0, "{secs:.1} s for:\n{src}");
}

#[test]
fn inner_for_reading_an_array_does_not_copy_it() {
    assert_entry_is_cheap("for k = 4 * j to 4 * j + 3\n s = s + b[k]\n end for");
}

#[test]
fn inner_for_writing_an_array_copies_it_once_not_every_entry() {
    assert_entry_is_cheap("for k = 4 * j to 4 * j + 3\n b[k] = b[k] + 1\n end for");
}

#[test]
fn iterating_an_array_and_leaving_early_does_not_copy_it() {
    assert_entry_is_cheap("for x in b\n s = s + x\n break\n end for");
}

#[test]
fn writes_in_an_inner_loop_keep_value_semantics() {
    let it = run(
        "function bump(b)\n for j = 1 to 3\n  for k = 0 to 3\n   b[k] = b[k] + 1\n  end for\n end for\n return b\nend function\n\
         a = zeros(5)\nr = bump(a)\n\
         x = zeros(4)\ny = x\nfor j = 1 to 2\n for k = 0 to 3\n  x[k] = x[k] + y[k] + 1\n end for\nend for\n\
         g = zeros(4)\nfunction local_copy()\n for k = 0 to 3\n  g[k] = 7\n end for\n return g\nend function\nh = local_copy()\n",
    );
    assert_eq!(nums(&it, "r"), [3.0, 3.0, 3.0, 3.0, 0.0]);
    assert_eq!(nums(&it, "a"), [0.0; 5]);
    assert_eq!(nums(&it, "x"), [2.0; 4]);
    assert_eq!(nums(&it, "y"), [0.0; 4]);
    assert_eq!(nums(&it, "h"), [7.0; 4]);
    assert_eq!(nums(&it, "g"), [0.0; 4]);
}

#[test]
fn iterating_an_array_the_body_writes_walks_it_as_it_was() {
    let it = run("v = [1, 2, 3]\ns = 0\nfor x in v\n v[2] = 100\n s = s + x\nend for\n");
    assert_eq!(nums(&it, "s"), [6.0]);
    assert_eq!(nums(&it, "v"), [1.0, 2.0, 100.0]);
}

#[test]
fn a_loop_does_not_freeze_the_globals_it_only_reads() {
    let it = run(
        "h = zeros(4)\nn = 1\n\
         function bump()\n global h, n\n h = h + 1\n n = 100\n return 0\nend function\n\
         function reader()\n s = 0\n for k = 0 to 3\n  s = s + h[k] + n\n end for\n\
          i = 0\n while i < n\n  i = i + 1\n end while\n\
          z = bump()\n return [s, h[0], n]\nend function\nr = reader()\n",
    );
    assert_eq!(nums(&it, "r"), [4.0, 1.0, 100.0]);
}

#[test]
fn a_write_that_never_happens_leaves_the_global_visible() {
    let it = run(
        "n = 1\nfunction bump()\n global n\n n = 100\n return 0\nend function\n\
         function f()\n for k = 0 to 3\n  if k > 9 then\n   n = 5\n  end if\n end for\n z = bump()\n return n\nend function\nr = f()\n",
    );
    assert_eq!(nums(&it, "r"), [100.0]);
}

#[test]
fn an_empty_loop_assigns_nothing() {
    let mut it = run("i = 7\nt = 3\nfor i = 1 to 0\n w = i\n t = i\nend for\nfor i in []\n t = i\nend for\n");
    assert_eq!(nums(&it, "i"), [7.0]);
    assert_eq!(nums(&it, "t"), [3.0]);
    assert!(it.run("print(w)").is_err(), "`w` was never assigned");
}

#[test]
fn ref_shared_variables_stay_one_variable_inside_a_loop() {
    let it = run(
        "b = zeros(3)\nref c = b\nfor k = 0 to 2\n b[k] = 1\n c[k] = c[k] + 1\nend for\n\
         s = 0\nref t = s\nfor k = 0 to 2\n s = s + 1\n t = t + 1\nend for\n\
         u = 0\nref v = u\nwhile u < 6\n u = u + 1\n v = v + 1\nend while\n",
    );
    assert_eq!(nums(&it, "b"), [2.0; 3]);
    assert_eq!(nums(&it, "c"), [2.0; 3]);
    assert_eq!(nums(&it, "s"), [6.0]);
    assert_eq!(nums(&it, "t"), [6.0]);
    assert_eq!(nums(&it, "u"), [6.0]);
}

#[test]
fn a_fractional_index_is_refused_not_truncated() {
    for src in [
        "b = [1, 2, 3]\ns = 0\nfor i = 0 to 2 step 0.5\n s = s + b[i]\nend for\n",
        "b = [1, 2, 3]\ns = 0\nfor i in [0, 0.5, 2]\n s = s + b[i]\nend for\n",
        "b = [1, 2, 3]\ns = 0\nfor i = 0 to 2\n i = i + 5\n s = s + b[i]\nend for\n",
    ] {
        assert!(Interp::new().run(src).is_err(), "{src}");
    }
}

#[test]
fn a_keyword_used_as_a_name_is_named_in_the_error() {
    for (src, word) in [
        ("for step = 1 to 3\nend for\n", "step"),
        ("for to in [1, 2]\nend for\n", "to"),
        ("parallel for by in 1 to 3\nend parallel\n", "by"),
        ("function f(until)\nend function\n", "until"),
    ] {
        let msg = Interp::new().run(src).expect_err(src).to_string();
        assert!(msg.contains(&format!("`{word}` is a keyword")), "{src}: {msg}");
    }
}
