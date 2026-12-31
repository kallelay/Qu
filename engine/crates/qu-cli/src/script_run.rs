//! The `script` request of `qu kernel`: one whole script, as `qu file.qu`
//! runs it, in an interpreter of its own. `run_script(...)` of a Qu program
//! asks for it (`qu-interp/src/script_ops.rs`), so that a program that runs
//! many scripts pays for the start of a process once.
//!
//! `{"op":"script","code":"..","file":"plot.qu","cwd":"..","args":[..]}`
//! -> `{"op":"out","text":".."}` for what it prints, while it runs, then
//!    `{"op":"script","success":bool,"error":string|null,"exit":number|null,
//!      "figures":["<.qufig>",..],"again":bool}`
//!
//! `again` is false when something of the script may still be running: this
//! process must not be used for another one then.

use serde_json::{json, Value};

/// The one that asked is gone: nobody will read the answer. On Windows the
/// asking program puts this one into a job that ends with it.
#[cfg(unix)]
pub fn end_with_parent() {
    let parent = std::os::unix::process::parent_id();
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        if std::os::unix::process::parent_id() != parent {
            // the group that `run_script` made for this one and what it starts
            let _ = std::process::Command::new("kill").args(["-9", "--", &format!("-{}", std::process::id())]).status();
            std::process::exit(1);
        }
    });
}
#[cfg(not(unix))]
pub fn end_with_parent() {}

/// Each script on a thread of its own: what a run keeps per thread, such as
/// the units it declares, is gone with the thread.
pub fn answer(req: &Value) -> Value {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            // the room that `main` gives the interpreter
            .stack_size(64 * 1024 * 1024)
            .spawn_scoped(scope, || run(req))
            .ok()
            .and_then(|script| script.join().ok())
    })
    .unwrap_or_else(|| json!({ "op": "script", "success": false, "error": "the script could not be run to its end; see the messages above", "exit": null, "figures": [], "again": false }))
}

fn run(req: &Value) -> Value {
    let text = |key: &str| req.get(key).and_then(Value::as_str).unwrap_or("");
    let (code, file) = (text("code"), text("file"));
    let folder = text("cwd");
    if !folder.is_empty() {
        if let Err(err) = std::env::set_current_dir(folder) {
            return json!({ "op": "script", "success": false, "error": format!("cwd= `{folder}`: {err}"), "exit": null, "figures": [], "again": true });
        }
    }
    let before: Vec<_> = std::env::vars_os().collect();
    let mut it = qu_interp::Interp::new();
    it.set_dry_run(req.get("dry_run") == Some(&json!(true)));
    if !file.is_empty() {
        it.set_script_path(std::path::Path::new(file));
    }
    if let Some(args) = req.get("args").and_then(Value::as_array) {
        it.script_args = args.iter().filter_map(Value::as_str).map(str::to_string).collect();
    }
    // What a script that is stopped has printed until then is not lost.
    it.out_sink = Some(Box::new(|text, _| {
        if !text.is_empty() {
            crate::write_kernel_response(&std::io::stdout(), &json!({ "op": "out", "text": text }));
        }
    }));
    let name = std::path::Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut result = crate::run_traced(&mut it, code, &name);
    if result.is_ok() {
        result = it.show_forms().map_err(|err| err.to_string());
    }
    if result.is_ok() {
        for note in [it.lost_worker_warning(), it.unrun_timer_warning()].into_iter().flatten() {
            it.out.push_str(&note);
            it.out.push('\n');
        }
    }
    it.drain_out(true);
    let exit = it.exit_code;
    // `exit(0)` is an end like any other, `exit(3)` a failure without a story
    let figures = it.figure_texts();
    let error = match (exit, result) {
        (Some(0), _) | (None, Ok(())) => figures.as_ref().err().cloned(),
        (Some(n), _) => Some(format!("exit({n})")),
        (None, Err(msg)) => Some(msg),
    };
    let answer = json!({
        "op": "script", "success": error.is_none(), "error": error,
        "exit": exit, "figures": figures.unwrap_or_default(), "again": !it.has_running_workers(),
    });
    drop(it);
    // What the script did to the environment is not for the next one.
    for (key, _) in std::env::vars_os() {
        if !before.iter().any(|(k, _)| *k == key) {
            std::env::remove_var(key);
        }
    }
    for (key, value) in before {
        if std::env::var_os(&key).as_ref() != Some(&value) {
            std::env::set_var(key, value);
        }
    }
    answer
}
