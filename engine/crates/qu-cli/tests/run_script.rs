//! `run_script(...)`: a script run from a script, in a second Qu.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qu_run_script_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn qu(dir: &Path, src: &str) -> String {
    std::fs::write(dir.join("main.qu"), src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_qu")).arg(dir.join("main.qu")).current_dir(std::env::temp_dir()).output().unwrap();
    assert!(out.status.success(), "{}\n{src}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

#[test]
fn a_script_gives_its_output_and_its_curves() {
    let dir = folder("curves");
    std::fs::write(dir.join("plot.qu"), "print(argv())\nplot([1, 2, 3], [4, 5, 9], \"--\", color=\"crimson\", label=\"a\", lw=2)\nhold on\nplot([1, 2], [0, 1], \"o\")\ntitle(\"T\")\nfigure()\nsemilogx([1, 10], [2, 3])\nwrite_text(\"beside.txt\", \"x\")").unwrap();
    // found beside the program, and it runs in its own folder
    let out = qu(&dir, "r = run_script(\"plot.qu\", args=[\"a b\", 2])\nprint(r.ok, r.error, r.exit_code, r.timed_out, len(r.figures))\nprint(contains(r.output, \"a b\"))\nc = r.figures[0].curves[0]\nprint(c.x, c.y, c.color, c.width, len(c.dash) > 0, c.label, c.marker == \"\")\nd = r.figures[0].curves[1]\nprint(d.marker, d.width, d.marker_size > 0)\nprint(r.figures[0].panels[0].title, r.figures[1].panels[0].xlog, starts_with(r.figures[1].svg, \"<svg\"))");
    assert_eq!(out, "true none none false 2\ntrue\n[1, 2, 3] [4, 5, 9] #dc143c 2 true a true\no 0 true\nT true true\n");
    assert!(dir.join("beside.txt").is_file());
}

#[test]
fn nothing_of_one_script_is_left_for_the_next() {
    let out = qu(
        &folder("clean"),
        "a = run_script(code=\"x = 5\\nsetenv(\\\"QU_T_X\\\", \\\"1\\\")\\nplot([1, 2], [1, 2])\")\nb = run_script(code=\"print(getenv(\\\"QU_T_X\\\"))\\nprint(x)\")\nprint(a.ok, len(a.figures), b.ok, len(b.figures))\nprint(b.output)\nprint(b.error)",
    );
    assert!(out.starts_with("true 1 false 0\nnone\n"), "{out}");
    assert!(out.contains("`x`") && out.contains("line 2"), "{out}");
}

#[test]
fn a_unit_that_one_script_declares_is_unknown_to_the_next() {
    let out = qu(
        &folder("units"),
        "a = run_script(code=\"unit furlong = 201.168\\nprint(2 furlong)\")\nb = run_script(code=\"print(2 furlong)\")\nprint(trim(a.output), b.ok)",
    );
    assert_eq!(out, "402.336 false\n");
}

#[test]
fn a_script_that_fails_ends_or_hangs_is_an_answer_and_not_an_error() {
    let out = qu(
        &folder("fails"),
        "r = run_script(code=\"exit(3)\")\nprint(r.ok, r.error, r.exit_code)\nr = run_script(code=\"exit(0)\")\nprint(r.ok, r.exit_code)\nr = run_script(code=\"y = 1 +\")\nprint(r.ok, r.error)\nr = run_script(code=\"print(1)\\npause(60 s)\", timeout=1)\nprint(r.ok, trim(r.output), r.timed_out, r.seconds < 30)\nr = run_script(code=\"read_input()\", timeout=30)\nprint(r.timed_out, contains(r.error, \"no console\"))\nr = run_script(code=\"print(7)\")\nprint(r.output)",
    );
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "false exit(3) 3");
    assert_eq!(lines[1], "true 0");
    assert!(lines[2].starts_with("false parse error at 1:"), "{out}");
    assert_eq!(&lines[3..], ["false 1 true true", "false true", "7", ""], "{out}");
}

#[test]
fn several_scripts_run_side_by_side() {
    let start = Instant::now();
    let out = qu(
        &folder("many"),
        "function one(k)\n    r = run_script(code=\"pause(2 s)\\nprint(\" + str(k) + \")\")\n    return trim(r.output)\nend\nw = [spawn(one, k) for k in 1 to 4]\nfor h in w\n    print(join(h))\nend",
    );
    assert_eq!(out, "1\n2\n3\n4\n");
    assert!(start.elapsed().as_secs_f64() < 7.5, "one after the other: {:?}", start.elapsed());
}

#[test]
fn a_mistake_in_the_call_is_an_error() {
    let dir = folder("mistakes");
    for (line, want) in [
        ("run_script(\"nope.qu\")", "run_script: `nope.qu`:"),
        ("run_script()", "which script?"),
        ("run_script(\"a.qu\", code=\"b\")", "not both"),
        ("run_script(code=\"b\", cwd=\"no/such\")", "is not a folder"),
        ("run_script(code=\"b\", timeout=0)", "timeout="),
        ("run_script(code=\"b\", time=1)", "unknown option `time`"),
        ("figure_data()", "nothing is plotted yet"),
    ] {
        let out = qu(&dir, &format!("try\n    {line}\n    print(\"worked\")\ncatch err\n    print(err.message)\nend"));
        assert!(out.contains(want), "{line}: {out}");
    }
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_qu"));
    std::fs::write(dir.join("s.qu"), "run_script(code=\"print(1)\")").unwrap();
    let out = cmd.args(["run", "--sandbox"]).arg(dir.join("s.qu")).output().unwrap();
    assert!(!out.status.success(), "a sandbox must not start programs");
}

#[cfg(windows)]
#[test]
fn what_a_library_writes_without_a_line_break_does_not_lose_the_answer() {
    // `putchar` of the C library goes past the interpreter and stands before
    // the answer on its line: the caller waited for ever
    let out = qu(
        &folder("raw"),
        "r = run_script(code=\"lib = load_library(\\\"msvcrt.dll\\\")\\nnative_call(lib, \\\"putchar\\\", \\\"int32(int32)\\\", 65)\\nnative_call(lib, \\\"fflush\\\", \\\"int32(int64)\\\", 0)\", timeout=20)\nprint(r.ok, r.output)",
    );
    assert_eq!(out, "true A\n");
}

#[test]
fn a_built_program_runs_a_script_that_runs_a_script() {
    // where there is no `qu` beside it and none on the PATH
    let dir = folder("built");
    std::fs::write(dir.join("p.qu"), "r = run_script(code=\"r = run_script(code=\\\"print(1)\\\")\\nprint(r.output)\")\nprint(trim(r.output), r.error)").unwrap();
    let exe = dir.join(format!("p{}", std::env::consts::EXE_SUFFIX));
    let built = Command::new(env!("CARGO_BIN_EXE_qu")).args(["build"]).arg(dir.join("p.qu")).arg("-o").arg(&exe).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = Command::new(&exe).env("PATH", "").current_dir(&dir).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"), "1 none\n", "{}", String::from_utf8_lossy(&out.stderr));
}
