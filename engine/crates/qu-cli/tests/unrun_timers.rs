//! The end-of-script warning for timers no `run_for` drove (v0.4.27).

use std::io::Write;
use std::process::{Command, Stdio};

fn qu(args: &[&str], stdin: &str) -> (String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_qu"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn qu");
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = child.wait_with_output().expect("wait");
    (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

const SCRIPT: &str = "every 1 do\n print(\"tick\")\nend\n";

#[test]
fn a_script_that_never_calls_run_for_is_told() {
    let (_, err) = qu(&["eval", SCRIPT], "");
    assert!(err.contains("never ran because `run_for` was never called"), "{err}");
    let path = std::env::temp_dir().join(format!("qu_unrun_{}.qu", std::process::id()));
    std::fs::write(&path, SCRIPT).unwrap();
    let (_, err) = qu(&["run", path.to_str().unwrap()], "");
    let _ = std::fs::remove_file(&path);
    assert!(err.contains("never ran"), "{err}");
}

#[test]
fn run_for_or_a_repl_session_is_not_warned() {
    let (_, err) = qu(&["eval", &format!("{SCRIPT}run_for(1)")], "");
    assert!(!err.contains("never ran"), "{err}");
    let (out, err) = qu(&["repl"], &format!("{SCRIPT}:quit\n"));
    assert!(!err.contains("never ran") && !out.contains("never ran"), "{out}{err}");
}
