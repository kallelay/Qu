//! A runtime error must say WHERE it happened: file:line, the function,
//! and the call chain up to the top level (feedback item 9 -- "it cost many
//! bisect runs"). Spawns the real binary because the claim is about what
//! the user sees on stderr.

use std::process::Command;

fn run_script(name: &str, src: &str) -> (i32, String) {
    let dir = std::env::temp_dir().join(format!("qu_errloc_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_qu"))
        .arg("run")
        .arg(&path)
        .output()
        .expect("spawn qu");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), text)
}

#[test]
fn an_error_inside_nested_functions_names_line_function_and_callers() {
    let src = "function inner(x)\n  z = sqrt(\"abc\")\n  return z\nend\n\
               function outer(x)\n  return inner(x) + 1\nend\nb = outer(1)\n";
    let (code, text) = run_script("nested.qu", src);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("nested.qu:2 in inner()"), "{text}");
    assert!(text.contains("called from") && text.contains("nested.qu:6 in outer()"), "{text}");
    assert!(text.contains("nested.qu:8 (top level)"), "{text}");
}

#[test]
fn a_top_level_error_gets_its_line() {
    let (code, text) = run_script("top.qu", "x = 1\ny = 5 + undefined_thing_xyz\n");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("top.qu:2"), "{text}");
}

#[test]
fn a_caught_error_does_not_leave_a_stale_location_on_a_later_one() {
    let src = "function f()\n  return sqrt(\"abc\")\nend\n\
               try\n  f()\ncatch e\n  print(\"caught\")\nend\nq = 5 + undefined_thing_xyz\n";
    let (code, text) = run_script("stale.qu", src);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("stale.qu:9"), "{text}");
    assert!(!text.contains("in f()"), "stale frame leaked: {text}");
}

#[test]
fn a_caught_error_carries_file_and_trace() {
    let src = "function f()\n  return sqrt(\"abc\")\nend\n\
               try\n  f()\ncatch e\n  print(e.file)\n  print(e.trace)\nend\n";
    let (code, text) = run_script("caught.qu", src);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("caught.qu"), "{text}");
    assert!(text.contains("in f()"), "{text}");
}

fn run_two(tag: &str, main_src: &str, helper_src: &str) -> (i32, String) {
    let dir = std::env::temp_dir().join(format!("qu_errloc_imp_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("helpers.qu"), helper_src).unwrap();
    let path = dir.join("main.qu");
    std::fs::write(&path, main_src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_qu")).arg("run").arg(&path).output().expect("spawn qu");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), text)
}

#[test]
fn an_error_inside_an_imported_file_names_that_file() {
    let helpers = "x = 1\ny = 2\nz = 3\nw = 4\nfunction wrap()\n  return sqrt(\"abc\")\nend\n";
    let main = "import \"helpers.qu\"\nq = 0\nr = wrap()\n";
    let (code, text) = run_two("a", main, helpers);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("helpers.qu:6 in wrap()"), "{text}");
    assert!(!text.contains("main.qu:6"), "{text}");
    assert!(text.contains("main.qu:3 (top level)"), "{text}");
}

#[test]
fn caught_error_in_imported_file_reports_that_file_and_line() {
    let helpers = "function wrap()\n  return sqrt(\"abc\")\nend\n";
    let main = "import \"helpers.qu\"\ntry\n  wrap()\ncatch e\n  print(e.file)\n  print(e.line)\n  print(e.trace)\nend\n";
    let (code, text) = run_two("b", main, helpers);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("helpers.qu:2 in wrap()"), "{text}");
    assert!(text.contains("main.qu:3 (top level)"), "{text}");
}

#[test]
fn an_unterminated_raw_string_is_a_clear_error_at_its_opening() {
    let (code, text) = run_script("unterminated.qu", "x = 1\ny = r\"\"\"abc\nprint(x)\n");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("unterminated raw string starting at line 2:5"), "{text}");
}

#[test]
fn dry_run_skips_file_writes_and_says_so() {
    let dir = std::env::temp_dir().join(format!("qu_dryrun_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("out.txt").to_string_lossy().replace('\\', "/");
    let script = dir.join("w.qu");
    std::fs::write(&script, format!("write_text(\"{target}\", \"hello\")\nprint(\"done\")\n")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_qu"))
        .args(["run", "--dry-run"])
        .arg(&script)
        .output()
        .expect("spawn qu");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("dry-run: skipped write_text"), "{text}");
    assert!(text.contains("done"), "{text}");
    assert!(!std::path::Path::new(&target).exists(), "the file was written despite --dry-run");
}

/// `qu kernel` is what Qu Studio's terminal and the Jupyter kernel talk to:
/// its `error` string used to be the bare message (feedback item 19).
#[test]
fn the_kernel_run_op_reports_the_error_with_its_location() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_qu"))
        .arg("kernel")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn qu kernel");
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let code = "function f()\n  return sqrt(\"abc\")\nend\nx = f()\n";
    let req = serde_json::json!({"op": "run", "code": code, "file": "cell.qu"});
    writeln!(stdin, "{req}").unwrap();
    stdin.flush().unwrap();
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    drop(stdin);
    let _ = child.wait();
    let resp: serde_json::Value = serde_json::from_str(line.trim()).expect(&line);
    assert_eq!(resp["success"], false, "{line}");
    let err = resp["error"].as_str().unwrap_or("");
    assert!(err.contains("cell.qu:2 in f()"), "{err}");
    assert!(err.contains("cell.qu:4 (top level)"), "{err}");
}

#[test]
fn a_syntax_error_is_labelled_a_parse_error_and_names_the_file() {
    let (code, text) = run_script("bad.qu", "x = 1\ny = (2 +\n");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("parse error at") && text.contains("bad.qu:"), "{text}");
    assert!(!text.contains("runtime error: parse error"), "{text}");
}

#[test]
fn a_syntax_error_in_an_imported_file_names_that_file_and_the_import() {
    run_script("rv_broken_mod.qu", "function a()\n  if true\n    return 1\nend function\n");
    let (code, text) = run_script("rv_importer.qu", "x = 1\nimport \"rv_broken_mod.qu\"\n");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("qu: parse error at rv_broken_mod.qu:4:1: `end function` cannot close"), "{text}");
    assert!(text.contains("rv_importer.qu:2"), "{text}");
}
