//! v0.4.46: backtick names from the real binary, and `qu fmt` on them.

use std::io::Write;
use std::process::{Command, Stdio};

fn run_script(name: &str, src: &str) -> (i32, String) {
    let dir = std::env::temp_dir().join(format!("qu_assert_cli_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_qu")).arg("run").arg(&path).output().expect("spawn qu");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), text)
}

fn fmt(src: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_qu"))
        .args(["fmt", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn qu");
    let mut sin = child.stdin.take().unwrap();
    let data = src.as_bytes().to_vec();
    let h = std::thread::spawn(move || {
        let _ = sin.write_all(&data);
    });
    let out = child.wait_with_output().expect("wait");
    h.join().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn backtick_names_run_from_a_file() {
    let (code, text) = run_script("c.qu", "`end` = 3\n`after` = [1, 2]\n`after`[1] = 7\nprint(`end`, `after`)\n");
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("3") && text.contains("[1, 7]"), "{text}");
}

#[test]
fn fmt_keeps_backticks_and_is_idempotent() {
    let src = "`end` = 1\nif `end` > 0 then\n`after`[2] = `end` + 1\nend\nr = {`end` = 2}\nprint(r.`end`)\n";
    let once = fmt(src);
    assert!(once.contains("`end` = 1") && once.contains("`after`[2] = `end` + 1") && once.contains("r.`end`"), "{once}");
    assert!(once.contains("    `after`[2]") || once.contains("  `after`[2]"), "indented: {once}");
    assert_eq!(fmt(&once), once);
    // the formatted text lexes to the same tokens
    let a: Vec<String> = qu_lexer::lex(src).iter().map(|t| format!("{:?}", t.tok)).collect();
    let b: Vec<String> = qu_lexer::lex(&once).iter().map(|t| format!("{:?}", t.tok)).collect();
    assert_eq!(a, b);
}

