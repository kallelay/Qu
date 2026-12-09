//! v0.4.30 as `qu run` sees it: `pause()` without a terminal, and the new
//! writers under `--sandbox` and `--dry-run`.

use std::io::Read as _;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("qu_cli_files_state_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Run `src` with stdin a pipe nobody writes to or closes, which is what
/// would hang a `pause()` that tried to read it.
fn run(d: &std::path::Path, src: &str, flags: &[&str]) -> (bool, String) {
    std::fs::write(d.join("s.qu"), src).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_qu"))
        .arg("run")
        .args(flags)
        .arg("s.qu")
        .current_dir(d)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let held = child.stdin.take();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(60) {
            child.kill().unwrap();
            panic!("qu run did not finish: {src}");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(held);
    let mut text = String::new();
    child.stdout.take().unwrap().read_to_string(&mut text).unwrap();
    child.stderr.take().unwrap().read_to_string(&mut text).unwrap();
    (child.wait().unwrap().success(), text)
}

#[test]
fn pause_does_not_hang_without_a_terminal() {
    let d = dir("pause");
    let (ok, out) = run(&d, "print(\"before\")\npause()\npause\npause(10 ms)\nprint(\"after\")", &[]);
    assert!(ok, "{out}");
    assert!(out.contains("before") && out.contains("after"), "{out}");
    assert_eq!(out.matches("not a terminal").count(), 1, "{out}");
}

#[test]
fn the_new_writers_respect_sandbox_and_dry_run() {
    let d = dir("sandbox");
    for call in ["write_data(\"o.bin\", [1])", "checkpoint(\"o.qu-data\")", "save(\"o.qu-data\", x)", "save(\"o.qu-data\")"] {
        let src = format!("x = 1\n{call}");
        let (ok, out) = run(&d, &src, &["--sandbox"]);
        assert!(!ok && out.contains("sandbox"), "{call}: {out}");
        let (ok, out) = run(&d, &src, &["--dry-run"]);
        assert!(ok && out.contains("dry-run: skipped"), "{call}: {out}");
        assert!(!d.join("o.bin").exists() && !d.join("o.qu-data").exists(), "{call} wrote a file");
    }
}
