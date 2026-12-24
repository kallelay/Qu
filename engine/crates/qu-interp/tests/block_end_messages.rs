//! v0.4.51: a missing or mismatched `end` names the block, and `range(3)`
//! says what to write. Only error text changes.

use qu_interp::Interp;
use std::path::{Path, PathBuf};

/// (line, column, message) of the parse error in `src`.
#[track_caller]
fn error(src: &str) -> (u32, u32, String) {
    match qu_syntax::parse(src) {
        Ok(_) => panic!("should not parse: {src}"),
        Err(err) => (err.span.line, err.span.col, err.msg),
    }
}

#[track_caller]
fn is_at(src: &str, line: u32, col: u32, msg: &str) {
    assert_eq!(error(src), (line, col, msg.to_string()), "{src}");
}

fn never(word: &str, tail: &str) -> String {
    format!("this `{word}` is never closed: expected `end` (or `end {tail}`) before the end of the file")
}

#[test]
fn a_missing_end_is_reported_at_the_opener() {
    for (src, word) in [
        ("for i in [1]\n  x = i\n", "for"),
        ("while true\n  break\n", "while"),
        ("if true\n  x = 1\n", "if"),
        ("function f(a)\n  return a\n", "function"),
        ("try\n  x = 1\ncatch e\n", "try"),
        ("select case 1\ncase 1\n  x = 1\n", "select"),
        ("with image\n  x = 1\n", "with"),
        ("enum S\n  a\n", "enum"),
        ("pool p with cpu = 1\n", "pool"),
        ("parallel for i in 0 to 3\n  x = i\n", "parallel for"),
    ] {
        let tail = if word == "parallel for" { "parallel" } else { word };
        is_at(src, 1, 1, &never(word, tail));
    }
    for word in ["every", "after"] {
        is_at(
            &format!("{word} 10\n  x = 1\n"),
            1,
            1,
            &format!("this `{word}` is never closed: expected `end` before the end of the file"),
        );
    }
    is_at(
        "x = 1\nwatch x\n  print(x)\n",
        2,
        1,
        "this `watch` is never closed: expected `end` before the end of the file",
    );
    is_at("x = 1\non x > 0 do\n  print(x)\n", 2, 1, &never("on", "on"));
    is_at("wait until true do\n  x = 1\n", 1, 1, &never("wait until", "until"));
    // The block form of a function, inside a call.
    is_at("y = map(function(x)\n  return x\n", 1, 9, &never("function", "function"));
}

#[test]
fn a_do_loop_without_its_last_line() {
    is_at(
        "do\n  x = 1\n",
        1,
        1,
        "this `do` is never closed: `do` needs a closing `loop while <condition>` or `loop until <condition>` before the end of the file",
    );
    is_at(
        "repeat\n  x = 1\n",
        1,
        1,
        "this `repeat` is never closed: `repeat` needs a closing `until <condition>` before the end of the file",
    );
}

#[test]
fn an_inner_closed_block_leaves_the_outer_one() {
    is_at("for i in [1]\n  if i > 0\n    x = 1\n  end\n", 1, 1, &never("for", "for"));
}

#[test]
fn the_innermost_open_block_first() {
    is_at(
        "for i in [1]\n  if i > 0\n    x = 1\n",
        2,
        3,
        &format!("{} (also open: `for` at line 1)", never("if", "if")),
    );
}

#[test]
fn a_mismatched_end_names_both_words() {
    is_at(
        "x = 1\nif x > 0\n  print(x)\nend for\n",
        4,
        1,
        "`end for` cannot close the `if` opened at line 2: expected `end if` first",
    );
    is_at(
        "for i in [1]\n  if i > 0\n    x = 1\n  end for\nend\n",
        4,
        3,
        "`end for` cannot close the `if` opened at line 2: expected `end if` first (also open: `for` at line 1)",
    );
    is_at(
        "function f(a)\n  if a > 0\n    return a\nend function\n",
        4,
        1,
        "`end function` cannot close the `if` opened at line 2: expected `end if` first (also open: `function` at line 1)",
    );
    is_at(
        "x = 0\nevery 10\n  x = 1\nend while\n",
        4,
        1,
        "`end while` cannot close the `every` opened at line 2: expected `end` first",
    );
    is_at(
        "do\n  x = 1\nend if\n",
        3,
        1,
        "`end if` cannot close the `do` opened at line 1: expected its `loop` or `until` line first",
    );
}

#[test]
fn a_backtracked_wait_is_not_an_open_block() {
    is_at("wait until true\nfor i in [1]\n  x = i\n", 2, 1, &never("for", "for"));
}

#[test]
fn what_parsed_before_still_parses() {
    for src in [
        "if true\n  x = 1\nend if\n",
        "if true\n  x = 1\nend\n",
        "y = [function(a) return a end for i in [1]]\n",
        "y = map(function(x) return x end, [1])\n",
        "do\n  x = 1\nloop until true\n",
        "wait until true\nx = 1\n",
    ] {
        assert!(qu_syntax::parse(src).is_ok(), "{src}");
    }
}

#[test]
fn an_unclosed_block_inside_an_interpolation_does_not_panic() {
    let mut it = Interp::new();
    let _ = it.run("s = \"{function(x)}\"");
    let _ = it.run("s = \"{function(x) return x}\"");
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "qu") {
            out.push(p);
        }
    }
}

#[test]
fn every_catalog_script_still_parses() {
    let mut files = Vec::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../catalog"), &mut files);
    assert!(files.len() > 5, "found only {} scripts", files.len());
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            for f in files {
                let src = std::fs::read_to_string(&f).expect("readable script");
                if let Err(err) = qu_syntax::parse(&src) {
                    panic!("{}: {err}", f.display());
                }
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[track_caller]
fn range_error(src: &str, want: &str) {
    let mut it = Interp::new();
    let err = it.run(src).expect_err(src);
    assert!(err.msg.ends_with(want), "{src}\n-> {}", err.msg);
}

#[test]
fn range_with_one_argument_says_what_to_write() {
    range_error(
        "y = range(3)",
        "range(3): range needs a start and a stop, and includes the stop -- write range(0, 2) for 0, 1, 2",
    );
    range_error("y = range(10)", "write range(0, 9) for 0, 1, ..., 9");
    range_error("y = range(1)", "write range(0, 0) for 0");
    range_error("for i in range(3)\nend", "write range(0, 2) for 0, 1, 2");
    range_error(
        "y = range(5, 1)",
        "range step points away from its stop value -- give a negative step: range(5, 1, -1)",
    );
    range_error("y = range(0, 2, -1)", "range step points away from its stop value");
    let mut it = Interp::new();
    it.run("a = range(0, 2)\nb = range(5, 1, -1)").unwrap();
    assert_eq!(qu_interp::display_value(it.get("a").unwrap()), "[0, 1, 2]");
    assert_eq!(qu_interp::display_value(it.get("b").unwrap()), "[5, 4, 3, 2, 1]");
}

#[test]
fn an_unclosed_block_in_an_imported_file_names_that_file() {
    let dir = std::env::temp_dir().join(format!("qu-broken-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("broken.qu");
    std::fs::write(&file, "function a()\n  if true\n    return 1\nend function\n").unwrap();
    let mut it = qu_interp::Interp::new();
    let err = it.run(&format!("x = 1\nimport \"{}\"", file.to_string_lossy().replace('\\', "/"))).unwrap_err().msg;
    let _ = std::fs::remove_dir_all(&dir);
    assert!(err.starts_with("parse error in ") && err.contains("broken.qu:4:1: `end function` cannot close the `if`"), "{err}");
}
