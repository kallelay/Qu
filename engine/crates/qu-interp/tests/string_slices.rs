//! `substr`, `left` and `right` (v0.4.19 speed fix).
//!
//! They used to copy the whole string into a `Vec<char>` per call, which made a
//! per-character loop quadratic. The rewrite slices ASCII text by byte and
//! walks other text only as far as the slice. The answers must not change, so
//! these pin them on ASCII, multi-byte text and the edges.

use qu_interp::{Interp, Value};

fn text(src: &str, name: &str) -> String {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    match it.get(name) {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("`{name}` is {other:?}"),
    }
}

const T: &str = "t = \"h\u{e9}llo w\u{f6}rld \u{2713} ok\"\n"; // héllo wörld ✓ ok (16 characters)

#[test]
fn substr_counts_characters_not_bytes() {
    assert_eq!(text(&format!("{T}r = substr(t, 1, 4)"), "r"), "\u{e9}llo");
    assert_eq!(text(&format!("{T}r = substr(t, 12)"), "r"), "\u{2713} ok");
    assert_eq!(text(&format!("{T}r = substr(t, 11, 1)"), "r"), " ");
}

#[test]
fn substr_edges() {
    assert_eq!(text(&format!("{T}r = substr(t, 16)"), "r"), "");
    assert_eq!(text(&format!("{T}r = substr(t, 0, 0)"), "r"), "");
    assert_eq!(text("r = substr(\"abc\", 1, 99)", "r"), "bc");
    assert_eq!(text("r = substr(\"abc\", 3)", "r"), "");
}

#[test]
fn substr_start_past_the_end_is_still_an_error() {
    let mut it = Interp::new();
    let e = it.run("r = substr(\"hello\", 6)").expect_err("must fail").to_string();
    assert!(e.contains("start index 6 out of bounds (len 5)"), "{e}");
    let mut it = Interp::new();
    let e = it
        .run(&format!("{T}r = substr(t, 17)"))
        .expect_err("must fail")
        .to_string();
    assert!(e.contains("start index 17 out of bounds (len 16)"), "{e}");
}

#[test]
fn left_and_right_clamp_and_count_characters() {
    assert_eq!(text(&format!("{T}r = left(t, 5)"), "r"), "h\u{e9}llo");
    assert_eq!(text(&format!("{T}r = right(t, 4)"), "r"), "\u{2713} ok");
    assert_eq!(text(&format!("{T}r = left(t, 99)"), "r"), "h\u{e9}llo w\u{f6}rld \u{2713} ok");
    assert_eq!(text(&format!("{T}r = right(t, 99)"), "r"), "h\u{e9}llo w\u{f6}rld \u{2713} ok");
    assert_eq!(text("r = left(\"abc\", 0)", "r"), "");
    assert_eq!(text("r = right(\"abc\", 0)", "r"), "");
}
