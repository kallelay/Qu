//! What a host (Qu Studio) relies on between two runs of `qu kernel`: figures
//! and imports of an earlier run, the prompt's echo, export of the figures
//! held now, and the reports a run wrote.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdout, Command, Stdio};

struct Kernel {
    child: Child,
    out: BufReader<ChildStdout>,
    dir: std::path::PathBuf,
}

impl Kernel {
    fn start(name: &str) -> Kernel {
        let dir = std::env::temp_dir().join(format!("qu_kernel_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_qu"))
            .arg("kernel")
            .current_dir(&dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn qu kernel");
        let out = BufReader::new(child.stdout.take().unwrap());
        Kernel { child, out, dir }
    }

    fn ask(&mut self, req: serde_json::Value) -> serde_json::Value {
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{req}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        assert!(self.out.read_line(&mut line).unwrap() > 0, "kernel closed early");
        serde_json::from_str(&line).unwrap()
    }

    fn run(&mut self, code: &str, more: serde_json::Value) -> serde_json::Value {
        let mut req = serde_json::json!({"op": "run", "code": code});
        for (k, v) in more.as_object().unwrap() {
            req[k] = v.clone();
        }
        self.ask(req)
    }

    /// A run of a whole script file, as Studio's Run button sends it.
    fn file(&mut self, code: &str) -> serde_json::Value {
        self.run(code, serde_json::json!({"figures": "clear", "fresh_imports": true}))
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn plots(v: &serde_json::Value) -> Vec<String> {
    v["plots"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
}

fn ok(v: &serde_json::Value) -> &str {
    assert_eq!(v["success"], true, "{v}");
    v["output"].as_str().unwrap()
}

const PLOT: &str = "x = linspace(0, 1, 5)\nplot(x, x)\ntitle(\"alpha\")";

#[test]
fn a_file_run_starts_with_no_figures_and_keeps_variables() {
    let mut k = Kernel::start("fresh");
    let first = k.file(PLOT);
    let again = k.file(PLOT);
    assert_eq!(plots(&again), plots(&first), "the second run drew over the first");
    let print_only = k.file("print(numel(x))");
    assert_eq!(ok(&print_only).trim(), "5");
    assert!(plots(&print_only).is_empty());
    // Without the field a run adds to what is there, as before.
    k.file(PLOT);
    let cell = k.run("figure()\nplot(x, x)", serde_json::json!({}));
    assert_eq!(plots(&cell).len(), 2);
    assert!(ok(&cell).contains("figure 2"), "{cell}");
}

#[test]
fn new_keeps_the_figures_and_draws_into_another() {
    let mut k = Kernel::start("keep");
    k.file(PLOT);
    let kept = k.run(PLOT, serde_json::json!({"figures": "new"}));
    assert_eq!(plots(&kept).len(), 2);
    assert_eq!(plots(&kept)[0], plots(&kept)[1], "the kept figure changed");
    assert!(ok(&kept).contains("figure 2"), "{kept}");
}

#[test]
fn the_printed_number_is_the_figures_position_not_the_count_of_plot_calls() {
    let mut k = Kernel::start("number");
    let r = k.file("plot([1, 2])\nhold on\nplot([2, 1])\nfigure()\nplot([1, 1])");
    let out = ok(&r);
    assert_eq!(out.matches("figure 1").count(), 2, "{out}");
    assert_eq!(out.matches("figure 2").count(), 1, "{out}");
    // an error half way keeps what was drawn; so does `figure(2)`, which the
    // engine refuses (figure takes no number)
    for code in ["plot([1, 2])\ny = nothing_here + 1", "plot([1, 2])\nfigure(2)\nplot([2, 1])"] {
        let r = k.file(code);
        assert_eq!(r["success"], false, "{r}");
        assert_eq!(plots(&r).len(), 1, "{r}");
    }
}

#[test]
fn a_file_run_forgets_imports_a_prompt_line_and_a_bad_file_do_not() {
    let mut k = Kernel::start("imports");
    ok(&k.file("import sparse"));
    let use_diag = "print(numel(diag([1, 2])))";
    let at_prompt = k.run(use_diag, serde_json::json!({}));
    assert!(at_prompt["error"].as_str().unwrap().contains("ambiguous"), "{at_prompt}");
    // a file that does not parse changes nothing
    assert_eq!(k.file("if 1 == 1")["success"], false);
    assert_eq!(k.run(use_diag, serde_json::json!({}))["success"], false);
    ok(&k.file(use_diag));
}

#[test]
fn a_typing_error_costs_neither_figures_nor_reports() {
    let mut k = Kernel::start("typo");
    let first = k.file("plot([1, 2])\nwrite_report(\"r.html\")");
    for figures in ["clear", "new"] {
        let r = k.run("plot([1, 2]\nif", serde_json::json!({"figures": figures, "fresh_imports": true}));
        assert_eq!(r["success"], false);
        assert_eq!(plots(&r), plots(&first), "{figures}");
        assert_eq!(r["reports"], first["reports"], "{figures}");
    }
}

#[test]
fn a_module_file_edited_between_two_file_runs_is_read_again() {
    let mut k = Kernel::start("edited");
    let module = k.dir.join("helper.qu");
    let aliased = "import \"helper.qu\" as h\nprint(h.factor2(1))";
    std::fs::write(&module, "function factor2(x)\n  return 10 * x\nend").unwrap();
    assert_eq!(ok(&k.file(aliased)), "10\n");
    std::fs::write(&module, "function factor2(x)\n  return 20 * x\nend").unwrap();
    assert_eq!(ok(&k.file(aliased)), "20\n", "the alias still calls the old function");
    // a cell or a prompt line reads a module once per session, as before
    std::fs::write(&module, "function factor2(x)\n  return 30 * x\nend").unwrap();
    assert_eq!(ok(&k.run(aliased, serde_json::json!({}))), "20\n");
    assert_eq!(ok(&k.file("import \"helper.qu\"\nprint(factor2(1))")), "30\n");
    // an import that failed is tried again, also at the prompt
    let late = k.dir.join("late.qu");
    std::fs::write(&late, "oops = nothing_here").unwrap();
    assert_eq!(k.run("import \"late.qu\"", serde_json::json!({}))["success"], false);
    std::fs::write(&late, "function late(x)\n  return x\nend").unwrap();
    assert_eq!(ok(&k.run("import \"late.qu\"\nprint(late(4))", serde_json::json!({}))), "4\n");
}

#[test]
fn echo_shows_values_like_qu_repl_and_only_when_asked() {
    let mut k = Kernel::start("echo");
    let echo = serde_json::json!({"echo": true});
    assert_eq!(ok(&k.run("1 + 1", echo.clone())).trim(), "ans = 2");
    assert_eq!(ok(&k.run("zz = 4", echo.clone())).trim(), "zz = 4");
    assert_eq!(ok(&k.run("zz", echo.clone())).trim(), "ans = 4");
    assert_eq!(ok(&k.run("zz * 2;", echo.clone())), "");
    assert_eq!(ok(&k.run("print(zz)", echo)).trim(), "4");
    assert_eq!(ok(&k.run("zz", serde_json::json!({}))), "");
}

#[test]
fn a_trace_names_each_call_also_for_a_prompt_line() {
    let mut k = Kernel::start("trace");
    let code = "function inner(a)\n  return a + missing_name\nend\nfunction outer(a)\n  return inner(a)\nend\ny = outer(1)";
    let r = k.run(code, serde_json::json!({"file": "s.qu"}));
    let err = r["error"].as_str().unwrap();
    for want in ["at s.qu:2 in inner()", "called from s.qu:5 in outer()", "called from s.qu:7 (top level)"] {
        assert!(err.contains(want), "{want} is missing from: {err}");
    }
    // what s.qu defined is still in s.qu when another file or the prompt
    // calls it
    let r = k.run("\n\nouter(2)", serde_json::json!({"file": "other.qu"}));
    let err = r["error"].as_str().unwrap();
    for want in ["at s.qu:2 in inner()", "called from s.qu:5 in outer()", "called from other.qu:3 (top level)"] {
        assert!(err.contains(want), "{want} is missing from: {err}");
    }
    let r = k.run("outer(2)", serde_json::json!({"echo": true}));
    let err = r["error"].as_str().unwrap();
    assert!(err.contains("at s.qu:2 in inner()") && err.contains("called from line 1 (top level)"), "{err}");
    let r = k.run("x = (1", serde_json::json!({"file": "s.qu"}));
    assert!(r["error"].as_str().unwrap().contains("parse error at 1:7"), "{r}");
}

#[test]
fn export_writes_the_figures_held_now_without_running_again() {
    let mut k = Kernel::start("export");
    k.file("k = 3\nx = linspace(0, 1, 5)\nplot(x, k * x)\ntitle(\"from a variable\")\nfigure()\nplot(x, x)");
    ok(&k.run("k = 0\nx = \"changed\"", serde_json::json!({})));
    for format in ["pdf", "html", "tikz", "qufig", "svg"] {
        let path = k.dir.join(format!("out_{format}.{format}"));
        let r = k.ask(serde_json::json!({"op": "export", "format": format, "path": path.to_string_lossy(), "count": 2}));
        assert_eq!(r["success"], true, "{r}");
        assert_eq!(r["written"].as_array().unwrap().len(), 2, "{r}");
        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.is_empty(), "{format}");
        if format != "pdf" {
            assert!(String::from_utf8_lossy(&bytes).contains("from a variable"), "{format}");
        }
        assert!(k.dir.join(format!("out_{format}-02.{format}")).exists(), "{format}");
    }
    let r = k.ask(serde_json::json!({"op": "export", "format": "tikz", "path": k.dir.join("ä.tex").to_string_lossy()}));
    assert_eq!(r["success"], true, "{r}");
    assert!(k.dir.join("ä.tex").exists() && k.dir.join("ä-02.tex").exists(), "{r}");
    let r = k.ask(serde_json::json!({"op": "export", "format": "pdf", "path": k.dir.join("n.pdf").to_string_lossy(), "count": 3}));
    assert_eq!(r["success"], false, "{r}");
    k.file("print(1)");
    let r = k.ask(serde_json::json!({"op": "export", "format": "pdf", "path": k.dir.join("n.pdf").to_string_lossy()}));
    assert!(r["error"].as_str().unwrap().contains("no figure"), "{r}");
}

#[test]
fn a_run_lists_the_reports_it_wrote_and_the_next_lists_none() {
    let mut k = Kernel::start("report");
    let r = k.file("write_report(\"r.html\")");
    ok(&r);
    let reports = r["reports"].as_array().unwrap();
    assert_eq!(reports.len(), 1, "{r}");
    assert!(std::path::Path::new(reports[0].as_str().unwrap()).is_file(), "{r}");
    let r = k.file("rep = report()\nh1(rep, \"t\")\nflush(rep, \"b.html\")");
    ok(&r);
    assert_eq!(r["reports"].as_array().unwrap().len(), 1, "{r}");
    assert!(k.file("print(1)")["reports"].as_array().unwrap().is_empty());
}
