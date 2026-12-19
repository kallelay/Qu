//! v0.4.46: what the user sees from the real binary for `assert`.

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
fn an_uncaught_assert_ends_the_script_with_exit_code_1_and_its_line() {
    let (code, text) = run_script("a.qu", "x = 1\nprint(\"before\")\nassert x >= 3, \"x must be at least 3\"\nprint(\"after\")\n");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("before") && !text.contains("after"), "{text}");
    assert!(text.contains("assertion failed: x >= 3 -- x must be at least 3"), "{text}");
    assert!(text.contains("a.qu:3"), "{text}");
}

#[test]
fn a_passing_assert_exits_0() {
    let (code, text) = run_script("b.qu", "assert 1 + 1 == 2\nassert_close(0.1 + 0.2, 0.3)\nassert_equal(\"a\", \"a\")\nprint(\"done\")\n");
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("done"), "{text}");
}

#[test]
fn fmt_lays_out_assert_like_any_statement() {
    let once = fmt("if true then\nassert 1 < 2, \"ok\"\nend\n");
    assert!(once.contains("assert 1 < 2, \"ok\""), "{once}");
    assert_eq!(fmt(&once), once);
}
