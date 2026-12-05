//! `Value::Str` holds a shared `Text`: reading a variable, copying it to
//! another name, or passing it through a call must not copy the characters.
//! Timing-free: the same allocation is observed through `Text::ptr_eq`.

use qu_interp::{Interp, Text, Value};

fn text_of(it: &Interp, name: &str) -> Text {
    match it.get(name) {
        Some(Value::Str(s)) => s.clone(),
        other => panic!("`{name}` is {other:?}"),
    }
}

#[test]
fn assignment_and_reads_share_one_allocation() {
    let mut it = Interp::new();
    it.run("big = repeat_str(\"hello world, \", 1000)\nz = big\nw = z").unwrap();
    let (a, b, c) = (text_of(&it, "big"), text_of(&it, "z"), text_of(&it, "w"));
    assert!(Text::ptr_eq(&a, &b), "z = big copied the text");
    assert!(Text::ptr_eq(&b, &c), "w = z copied the text");
    assert_eq!(a.len(), 13_000);
}

#[test]
fn a_function_argument_and_return_share_too() {
    let mut it = Interp::new();
    it.run("function same(x)\n  return x\nend function\nbig = repeat_str(\"ab\", 5000)\nr = same(big)").unwrap();
    assert!(Text::ptr_eq(&text_of(&it, "big"), &text_of(&it, "r")));
}

#[test]
fn new_text_is_independent_and_old_text_unchanged() {
    let mut it = Interp::new();
    it.run("s = \"ab\"\nt = s\ns = s + \"cd\"\nu = upper(t)").unwrap();
    assert_eq!(&*text_of(&it, "s"), "abcd");
    assert_eq!(&*text_of(&it, "t"), "ab");
    assert_eq!(&*text_of(&it, "u"), "AB");
}
