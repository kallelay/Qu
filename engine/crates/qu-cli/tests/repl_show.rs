//! `show` in the interactive REPL writes the figures drawn since the last
//! `show` to a self-contained HTML page and prints its path. With
//! `QU_NO_BROWSER=1` no browser is launched. In `qu run` the command stays
//! the old bookkeeping no-op: no page is written.

use std::io::Write;
use std::process::{Command, Stdio};

fn qu_bin() -> &'static str {
    env!("CARGO_BIN_EXE_qu")
}

fn repl(input: &str) -> String {
    let mut child = Command::new(qu_bin())
        .arg("repl")
        .env("QU_NO_BROWSER", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn qu repl");
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "repl exited with {:?}", out.status);
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn page_path(out: &str) -> Option<String> {
    out.lines()
        .find_map(|l| l.trim().strip_prefix("show: wrote ").map(|p| p.trim().to_string()))
}

#[test]
fn repl_show_writes_an_html_page_and_prints_its_path() {
    let out = repl("x = 0 to 9;\nplot(x, x)\nshow plot\n:quit\n");
    let path = page_path(&out).unwrap_or_else(|| panic!("no `show: wrote <path>` line in:\n{out}"));
    assert!(out.contains("QU_NO_BROWSER is set"), "should say it did not open a browser:\n{out}");
    let html = std::fs::read_to_string(&path).expect("page exists");
    assert!(html.starts_with("<!doctype html>"), "{html:.80}");
    assert!(html.contains("<svg"), "page must embed the figure");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn repl_show_with_nothing_drawn_writes_no_page() {
    let out = repl("show plot\n:quit\n");
    assert!(page_path(&out).is_none(), "{out}");
    assert!(out.contains("nothing drawn"), "{out}");
}

#[test]
fn a_second_show_holds_only_the_figures_since_the_first() {
    let out = repl("plot([1,2,3],[1,4,9])\nshow plot\nplot([1,2,3],[3,2,1])\nplot([1,2,3],[5,5,5])\nshow plot\n:quit\n");
    let paths: Vec<String> = out
        .lines()
        .filter_map(|l| l.trim().strip_prefix("show: wrote ").map(|p| p.trim().to_string()))
        .collect();
    assert_eq!(paths.len(), 2, "{out}");
    assert_ne!(paths[0], paths[1]);
    for p in &paths {
        assert_eq!(std::fs::read_to_string(p).unwrap().matches("<svg").count(), 1, "one figure per page");
        let _ = std::fs::remove_file(p);
    }
}

#[test]
fn qu_run_show_stays_bookkeeping() {
    let dir = std::env::temp_dir().join(format!("qu_repl_show_run_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("s.qu");
    std::fs::write(&f, "plot([1,2],[1,2])\nshow plot\n").unwrap();
    let out = Command::new(qu_bin()).arg("run").arg(&f).env("QU_NO_BROWSER", "1").output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "{text}");
    assert!(page_path(&text).is_none(), "run must not write a show page:\n{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn read_input_in_the_repl_takes_the_next_line() {
    let out = repl("x = read_input()\nhello\nprint(\"got {x}\")\n");
    assert!(out.contains("got hello"), "{out}");
}
