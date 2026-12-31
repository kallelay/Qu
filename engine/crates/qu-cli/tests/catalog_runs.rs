//! Every catalog demo must run from a folder that is not the repository: Qu
//! Studio runs a demo in the user's own folder, so a demo that writes to
//! `catalog/...` or reads a file from the source tree fails there.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Demos that need something a test machine does not have, and why.
const NEEDS_HARDWARE: &[&str] = &[
    "qu_serial_realtime.qu", // opens whichever serial device is plugged in
];

#[test]
fn every_catalog_demo_runs_from_an_empty_folder() {
    let catalog = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../catalog");
    let mut demos: Vec<PathBuf> = std::fs::read_dir(&catalog)
        .expect("catalog folder")
        .map(|e| e.expect("catalog entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "qu"))
        .filter(|p| !NEEDS_HARDWARE.iter().any(|n| p.ends_with(n)))
        .collect();
    demos.sort();
    assert!(demos.len() > 50, "catalog looks empty: {}", demos.len());

    let base = std::env::temp_dir().join(format!("qu_catalog_runs_{}", std::process::id()));
    let mut failures = Vec::new();
    for demo in &demos {
        let name = demo.file_name().unwrap().to_string_lossy().into_owned();
        let work = base.join(&name);
        std::fs::create_dir_all(&work).unwrap();
        // Files, not pipes: a demo can print more than a pipe holds.
        let log = work.with_extension("log");
        let out = std::fs::File::create(&log).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_qu"))
            .arg("run")
            .arg(std::fs::canonicalize(demo).unwrap())
            .current_dir(&work)
            .stdin(Stdio::null())
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .expect("start qu");
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().expect("wait for qu") {
                break Some(status);
            }
            if start.elapsed() > Duration::from_secs(300) {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        if !status.is_some_and(|s| s.success()) {
            let text = std::fs::read_to_string(&log).unwrap_or_default();
            let tail: Vec<&str> = text.lines().rev().take(3).collect();
            failures.push(format!("{name}: {status:?} {tail:?}"));
        }
    }
    let _ = std::fs::remove_dir_all(&base);
    assert!(failures.is_empty(), "catalog demos failed:\n{}", failures.join("\n"));
}
