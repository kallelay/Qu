//! `qu compare old.qu new.qu`: are the results still the same, and which is faster?
//!
//! Both scripts run in turn, each time in a fresh interpreter: old, new, old,
//! new, ... What differs between two runs of the OLD script (a clock time, a
//! random number without a seed) says nothing about the new one, so it is left
//! out and named. A faster version is one whose slowest run beats the fastest
//! run of the old one: with less than that, the PC's own unrest may be the cause.

use qu_interp::compare::{self, Found, Watch};
use qu_interp::plotting::Figure;
use qu_interp::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const USAGE: &str = "qu compare <old.qu> <new.qu> [--runs <n>] [--rtol <x>] [--ignore <a,b>] [--folder <folder>] [--sandbox] [--dry-run] [--max-time <s>] [--max-memory <MB>] [--json]";

/// No further repetition starts after this time, once there are two runs of the old script and one of the new.
const ENOUGH: Duration = Duration::from_secs(20);

struct Options {
    runs: usize,
    rtol: f64,
    ignore: Vec<String>,
    folder: Option<String>,
    sandbox: bool,
    dry_run: bool,
}

struct Run {
    seconds: f64,
    out: String,
    vars: BTreeMap<String, Value>,
    figures: Vec<Figure>,
    /// The functions and their code.
    functions: BTreeMap<String, String>,
    /// What went into files.
    files: Vec<qu_interp::Write>,
    /// For each file the calls that touch it, one after the other.
    order: BTreeMap<String, Vec<String>>,
}

#[derive(Default, Debug)]
pub struct Report {
    /// What differs: a variable, a line of the output, a figure.
    pub different: Vec<(String, String)>,
    /// What could not be compared, and why.
    pub skipped: Vec<(String, String)>,
    pub variables: Vec<String>,
    pub lines: usize,
    pub figures: usize,
    pub files: usize,
    pub only_old: Vec<String>,
    pub only_new: Vec<String>,
}

fn run(path: &str, src: &str, o: &Options, watch: &Arc<Watch>) -> Result<Run, String> {
    let home = std::env::current_dir().ok();
    let mut it = qu_interp::Interp::new();
    it.set_script_path(&crate::script_place(path, o.folder.as_deref()));
    it.set_sandboxed(o.sandbox);
    it.set_dry_run(o.dry_run);
    let files = it.note_writes();
    it.watch(watch.clone());
    let start = Instant::now();
    let done = crate::run_traced(&mut it, src, path);
    let seconds = start.elapsed().as_secs_f64();
    // the script may have gone into another folder
    if let Some(d) = home {
        let _ = std::env::set_current_dir(d);
    }
    match it.exit_code {
        Some(0) => {}
        Some(code) => return Err(format!("it ends with exit({code})")),
        None => done?,
    }
    let mut figures = std::mem::take(&mut it.figure_history);
    if !it.figure.is_pristine() {
        figures.push(it.figure.clone());
    }
    let vars = it
        .global_bindings()
        .filter(|(n, v)| !crate::is_builtin_constant(n, &qu_interp::display_value(v)))
        .map(|(n, v)| (n.to_string(), v.clone()))
        .collect();
    let (files, order) = files.take();
    Ok(Run { seconds, out: std::mem::take(&mut it.out), vars, figures, functions: it.function_codes(), files, order })
}

const UNSTEADY: &str = "changes from run to run";

/// Compares one thing in the old and the new version. `again`: the same thing in
/// a second run of the old one, for what changes by itself.
fn thing(r: &mut Report, name: &str, old: &Value, again: Option<&Value>, new: &Value, rtol: f64) -> bool {
    let now = compare::values(old, new, rtol);
    let itself = match again {
        _ if now.different.is_empty() => Found::default(),
        Some(v) => compare::values(old, v, rtol),
        None => Found { different: vec![(String::new(), String::new())], unknown: vec![] },
    };
    let mut open: Vec<String> = now.unknown.iter().map(|(at, kind)| if at.is_empty() { format!("a {kind}") } else { format!("{at} is a {kind}") }).collect();
    let mut nothing = now.unknown.iter().any(|u| u.0.is_empty());
    let found = now.different.len();
    let left = now.without(&itself).different;
    if let Some((_, what)) = left.first() {
        r.different.push((name.to_string(), what.clone()));
        return false;
    }
    if found > 0 {
        let whole = itself.different.iter().any(|d| d.0.is_empty());
        nothing |= whole;
        open.push(if whole { format!("it {UNSTEADY}") } else { format!("{} {UNSTEADY}", itself.different.iter().map(|d| d.0.as_str()).collect::<Vec<_>>().join(", ")) });
    }
    if !open.is_empty() {
        r.skipped.push((name.to_string(), open.join("; ")));
    }
    !nothing
}

/// `again`: a second run of the old script.
fn judge(old: &Run, again: &Run, new: &Run, o: &Options) -> Report {
    let mut r = Report::default();
    let unsteady = format!("it {UNSTEADY}");
    for (name, v) in &old.vars {
        if o.ignore.contains(name) {
            continue;
        }
        match new.vars.get(name) {
            None => r.only_old.push(name.clone()),
            Some(w) => {
                if thing(&mut r, name, v, again.vars.get(name), w, o.rtol) {
                    r.variables.push(name.clone());
                }
            }
        }
    }
    r.only_new = new.vars.keys().filter(|n| !old.vars.contains_key(*n) && !o.ignore.contains(n)).cloned().collect();
    for (name, code) in &old.functions {
        match new.functions.get(name) {
            None => r.only_old.push(name.clone()),
            Some(c) if c != code => r.skipped.push((name.clone(), "its code is another; only what this script does with it was compared".into())),
            _ => {}
        }
    }
    r.only_new.extend(new.functions.keys().filter(|n| !old.functions.contains_key(*n)).cloned());

    let whole = old.out.lines().count();
    let found = compare::lines(&old.out, &new.out, o.rtol);
    r.lines = whole;
    if !found.is_empty() {
        let itself: BTreeSet<usize> = compare::lines(&old.out, &again.out, o.rtol).into_iter().map(|l| l.0).collect();
        let shifted = whole != again.out.lines().count();
        if let Some((_, m)) = found.into_iter().find(|l| !shifted && !itself.contains(&l.0)) {
            r.different.push(("output".into(), m));
        } else {
            r.lines = if shifted { 0 } else { whole - itself.len() };
            let what = if r.lines == 0 { unsteady.clone() } else { format!("{} of {whole} lines {}", itself.len(), if itself.len() == 1 { UNSTEADY.to_string() } else { UNSTEADY.replacen("changes", "change", 1) }) };
            r.skipped.push(("output".into(), what));
        }
    }
    if old.figures.len() != new.figures.len() {
        r.different.push(("figures".into(), format!("{}, was {}", new.figures.len(), old.figures.len())));
    } else {
        for (i, (a, b)) in old.figures.iter().zip(&new.figures).enumerate() {
            let name = format!("figure {}", i + 1);
            match compare::figures(a, b, o.rtol) {
                None => r.figures += 1,
                Some(_) if again.figures.get(i).is_none_or(|c| compare::figures(a, c, o.rtol).is_some()) => r.skipped.push((name, unsteady.clone())),
                Some(m) => r.different.push((name, m)),
            }
        }
    }
    let calls = |x: &Run| x.files.iter().map(|f| f.call.clone()).collect::<Vec<_>>();
    let (was, now) = (calls(old), calls(new));
    if was != now {
        if was != calls(again) {
            r.skipped.push(("files".into(), unsteady));
        } else {
            let less = |a: &[String], b: &[String]| a.iter().filter(|n| !b.contains(n)).cloned().collect::<Vec<_>>();
            let (more, gone) = (less(&now, &was), less(&was, &now));
            let mut m = vec![];
            if !more.is_empty() {
                m.push(format!("new is {}", some(&more)));
            }
            if !gone.is_empty() {
                m.push(format!("no longer there is {}", some(&gone)));
            }
            if m.is_empty() {
                m.push(format!("written {} times, was {}", now.len(), was.len()));
            }
            r.different.push(("files".into(), m.join("; ")));
        }
        return r;
    }
    // Copying a file and then writing it is not writing it and then copying it.
    if let Some((file, was)) = old.order.iter().find(|(f, calls)| new.order.get(*f) != Some(calls)) {
        if again.order.get(file) == Some(was) {
            let now = new.order.get(file).cloned().unwrap_or_default();
            r.different.push(("files".into(), format!("`{file}` is touched in another order: {}; was {}", some(&now), some(was))));
        } else {
            r.skipped.push((file.clone(), format!("the order in which it is written {UNSTEADY}")));
        }
    }
    for (i, (a, b)) in old.files.iter().zip(&new.files).enumerate() {
        let (Some(x), Some(y)) = (&a.data, &b.data) else {
            r.skipped.push((a.call.clone(), "it is written piece by piece".into()));
            continue;
        };
        if thing(&mut r, &a.call, x, again.files.get(i).and_then(|f| f.data.as_ref()), y, o.rtol) {
            r.files += 1;
        }
    }
    r
}

fn least(t: &[f64]) -> f64 {
    t.iter().copied().fold(f64::INFINITY, f64::min)
}
fn most(t: &[f64]) -> f64 {
    t.iter().copied().fold(0.0, f64::max)
}

/// How many times faster the new script is; below 1: slower. `None` when the
/// times of the two overlap.
fn faster(old: &[f64], new: &[f64]) -> Option<f64> {
    (most(new) < least(old) || least(new) > most(old)).then(|| least(old) / least(new).max(1e-9))
}

fn time(s: f64) -> String {
    match s {
        s if s >= 100.0 => format!("{s:.0} s"),
        s if s >= 1.0 => format!("{s:.2} s"),
        s if s >= 0.001 => format!("{:.1} ms", s * 1000.0),
        s => format!("{:.3} ms", s * 1000.0),
    }
}

fn times(n: f64) -> String {
    if n >= 10.0 { format!("{n:.0}") } else { format!("{n:.1}") }
}

fn some(names: &[String]) -> String {
    let more = names.len().saturating_sub(8);
    format!("{}{}", names[..names.len() - more].join(", "), if more > 0 { format!(" and {more} more") } else { String::new() })
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn in_words(r: &Report, files: [&str; 2], old: &[f64], new: &[f64]) -> String {
    let mut out = String::new();
    let mut say = |s: String| { out += &s; out.push('\n') };
    if r.different.is_empty() {
        let mut same = vec![count(r.variables.len(), "variable"), format!("{} of output", count(r.lines, "line")), count(r.figures, "figure")];
        if r.files > 0 {
            same.push(count(r.files, "file"));
        }
        say(format!("same results: {}", same.join(", ")));
    } else {
        say("different results".into());
        r.different.iter().for_each(|(n, m)| say(format!("  {n}: {m}")));
    }
    r.skipped.iter().for_each(|(n, why)| say(format!("  not compared: {n} ({why})")));
    for (names, file) in [(&r.only_old, files[0]), (&r.only_new, files[1])] {
        if !names.is_empty() {
            say(format!("  only in {file}: {}", some(names)));
        }
    }
    let width = files[0].chars().count().max(files[1].chars().count());
    say(format!("{:width$}  {:>9}", files[0], time(least(old))));
    let how = match faster(old, new) {
        _ if !r.different.is_empty() => String::new(),
        Some(f) if f >= 1.0 => format!("{} times faster", times(f)),
        Some(f) => format!("{} times slower", times(1.0 / f)),
        None => "about as fast".into(),
    };
    say(format!("{:width$}  {:>9}   {how}", files[1], time(least(new))).trim_end().to_string());
    out
}

pub fn cmd_compare(args: &[String]) -> Result<(), String> {
    let mut o = Options { runs: 3, rtol: compare::RTOL, ignore: vec![], folder: None, sandbox: false, dry_run: false };
    let (mut files, mut json, mut max_time, mut max_memory) = (vec![], false, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |what: &str| it.next().cloned().ok_or(format!("{a} expects {what}"));
        let number = |s: String, what: &str| s.parse::<f64>().ok().filter(|x| *x >= 0.0).ok_or(format!("{a} expects {what}, got `{s}`"));
        match a.as_str() {
            "--runs" => o.runs = number(value("a number of runs")?, "a number of runs").and_then(|n| if n >= 1.0 { Ok(n as usize) } else { Err("--runs expects 1 or more".into()) })?,
            "--rtol" => o.rtol = number(value("a number")?, "a number of 0 or more")?,
            "--ignore" => o.ignore = value("names, for example a,b")?.split(',').map(|s| s.trim().to_string()).collect(),
            "--folder" => o.folder = Some(value("a folder")?),
            "--max-time" => max_time = Some(number(value("a number of seconds")?, "a number of seconds")?),
            "--max-memory" => max_memory = Some(number(value("a number of megabytes")?, "a number of megabytes")? as u64),
            "--sandbox" => o.sandbox = true,
            "--dry-run" => o.dry_run = true,
            "--json" => json = true,
            s if s.starts_with("--") => return Err(format!("qu compare has no option `{s}`\nusage: {USAGE}")),
            s => files.push(s.to_string()),
        }
    }
    let [a, b] = &files[..] else { return Err(format!("usage: {USAGE}")) };
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("cannot read `{p}`: {e}"));
    let (src_a, src_b) = (read(a)?, read(b)?);

    let monitor = crate::resource::ResourceMonitor::start(max_time, max_memory, false);
    let begun = Instant::now();
    let seen = Arc::new(Watch::default());
    let first = run(a, &src_a, &o, &seen).map_err(|e| format!("{a} does not run, so there is nothing to compare with: {e}"))?;
    // In the sandbox the new version is code that nobody has read yet: what it
    // reads could end up in a message, so it gets no file that the old one does not read.
    let limit = Arc::new(if o.sandbox { seen.no_more_than() } else { Watch::default() });
    let mut before = vec![first.seconds];
    let mut first = Some(first);
    let mut new: Vec<f64> = vec![];
    let mut report = None;
    let mut failed = None;
    for _ in 0..o.runs.max(1) {
        let r = match run(b, &src_b, &o, &limit) {
            Ok(r) => r,
            Err(e) => { failed = Some(e); break }
        };
        new.push(r.seconds);
        if before.len() < o.runs.max(2) {
            let again = run(a, &src_a, &o, &seen).map_err(|e| format!("{a} ran once, but not a second time: {e}"))?;
            before.push(again.seconds);
            // The results are needed once; after that they only fill the memory.
            if let Some(first) = first.take() {
                report = Some(judge(&first, &again, &r, &o));
            }
        }
        // a wrong result needs no better time
        if report.as_ref().is_some_and(|r| !r.different.is_empty()) || begun.elapsed() > ENOUGH {
            break;
        }
    }
    monitor.stop_and_join();
    let r = report.unwrap_or_default();
    let nothing = failed.is_none() && r.different.is_empty() && r.variables.is_empty() && r.lines == 0 && r.figures == 0 && r.files == 0;
    let same = failed.is_none() && r.different.is_empty() && !nothing;
    if json {
        let pairs = |v: &[(String, String)]| v.iter().map(|(n, m)| serde_json::json!({ "what": n, "why": m })).collect::<Vec<_>>();
        println!("{}", serde_json::json!({
            "same": same, "error": failed, "own_error": failed.as_ref().is_some_and(|e| limit.said(e)), "different": pairs(&r.different), "skipped": pairs(&r.skipped),
            "variables": r.variables, "lines": r.lines, "figures": r.figures, "files": r.files, "only_old": r.only_old, "only_new": r.only_new,
            "old_seconds": before, "new_seconds": new, "faster": if failed.is_none() { faster(&before, &new) } else { None },
        }));
    } else if let Some(e) = &failed {
        println!("{b} fails where {a} runs\n  {e}");
    } else if nothing {
        println!("nothing to compare: {a} and {b} share no variable, output or figure");
    } else {
        print!("{}", in_words(&r, [a, b], &before, &new));
    }
    if same { Ok(()) } else { std::process::exit(1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(old: &str, new: &str) -> Report {
        let o = Options { runs: 1, rtol: 1e-9, ignore: vec!["left_out".into()], folder: None, sandbox: true, dry_run: false };
        let go = |s: &str| run("x.qu", s, &o, &Arc::default()).unwrap();
        let first = go(old);
        // two short times can be the same to the last digit, and then nobody sees that they change
        let other = |s: &str| {
            let mut all = (0..1000).map(|_| go(s));
            if s.contains("toc()") { all.find(|r| r.out != first.out).unwrap() } else { go(s) }
        };
        judge(&first, &other(old), &other(new), &o)
    }

    #[test]
    fn a_faster_way_to_the_same_result_is_the_same() {
        let old = "x = 1:100\ns = 0\nfor k in 0 to 99\n    s = s + x[k]^2\nend\nprint(\"sum {s}\")\nleft_out = 1\nf = x => 2*x\nplot(x)";
        let r = report(old, "x = 1:100\ns = sum(x.^2)\nprint(\"sum {s}\")\nleft_out = 2\nf = x => x + x\nplot(x)\nn = 1");
        assert!(r.different.is_empty(), "{r:?}");
        assert_eq!((r.variables.join(","), r.lines, r.figures), ("s,x".into(), 2, 1));
        assert_eq!((r.only_old.join(","), r.only_new.join(",")), ("k".into(), "n".into()));
        assert_eq!(r.skipped, [("f".to_string(), "a function".to_string())]);
        // the same question with a wrong answer
        let r = report(old, "x = 1:100\ns = sum(x)^2\nprint(\"sum {s}\")\nplot(x + 1)");
        let what: Vec<&str> = r.different.iter().map(|d| d.0.as_str()).collect();
        assert_eq!(what, ["s", "output", "figure 1"]);
    }

    #[test]
    fn what_changes_by_itself_is_not_held_against_the_new_script() {
        let r = report("tic()\nt = toc()\nprint(t)\na = 1", "tic()\nt = toc()\nprint(t)\na = 2");
        assert_eq!(r.different, [("a".to_string(), "2, was 1".to_string())]);
        assert_eq!(r.skipped.len(), 2, "{r:?}");
        // the rest of the output and of a record is still compared
        let old = "tic()\nr = {t = toc(), rmse = 0.12, f = x => x}\nprint(\"start\")\nprint(r.t)\nprint(r.rmse)";
        let r = report(old, &old.replace("x => x", "x => x + 0"));
        assert!(r.different.is_empty(), "{r:?}");
        assert_eq!(r.skipped, [("r".to_string(), ".f is a function; .t changes from run to run".to_string()), ("output".to_string(), "1 of 3 lines changes from run to run".to_string())]);
        assert_eq!((r.variables.len(), r.lines), (1, 2));
        let r = report(old, &old.replace("0.12", "0.98"));
        assert_eq!(r.different, [("r".to_string(), ".rmse: 0.98, was 0.12".to_string()), ("output".to_string(), "line 3: \"0.98\", was \"0.12\"".to_string())]);
    }

    #[test]
    fn a_function_with_other_code_is_named() {
        let old = "function f(x)\n  return x^2\nend\nhalf(v) := v / 2\ng(v) := v\nprint(f(1))";
        let r = report(old, "# a word\ng(v) := v\n\nfunction f(x)\n  return x^3\nend\nh(v) := v\nprint(f(1))");
        assert!(r.different.is_empty(), "{r:?}");
        assert_eq!(r.skipped.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["f()"]);
        assert_eq!((r.only_old.join(","), r.only_new.join(",")), ("half()".into(), "h()".into()));
    }

    #[test]
    fn the_new_version_reads_only_what_the_old_one_reads() {
        let dir = std::env::temp_dir().join(format!("qu-compare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "1").unwrap();
        std::fs::write(dir.join("secret.txt"), "geheim").unwrap();
        let o = Options { runs: 1, rtol: 1e-9, ignore: vec![], folder: Some(dir.to_string_lossy().into_owned()), sandbox: true, dry_run: true };
        let at = |n: &str| dir.join(n).to_string_lossy().replace('\\', "/");
        let old = format!("a = read_all_text(\"{}\")", at("a.txt"));
        let seen = Arc::new(Watch::default());
        run("x.qu", &old, &o, &seen).unwrap();
        let limit = Arc::new(seen.no_more_than());
        let go = |s: &str| run("x.qu", &s.replace("FILE", &at("secret.txt")).replace("DIR", &at("")), &o, &limit).map(|_| ()).err().unwrap_or_default();
        assert_eq!(go(&old), "");
        for s in ["a = read_all_text(\"FILE\")", "import \"secret.txt\"", "a = read_csv(\"FILE\")", "a = pmap([1, 2], x => read_all_text(\"FILE\"))", "a = listdir(\"DIR\")", "f = fopen(\"FILE\", \"r\")"] {
            let e = go(s);
            assert!(e.contains("only the files that the old one reads"), "{s}: {e}");
        }
        // what a script says itself can be anything
        let e = go(&format!("{old}\nerror(\"x\" + a)"));
        assert!(limit.said(&e), "{e}");
        assert!(!limit.said(&go("x = [1, 2][5]")));
        let e = go(&format!("{old}\nassert false, a + a"));
        assert!(limit.said(&e), "{e}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_with_other_content_is_a_difference() {
        let o = Options { runs: 1, rtol: 1e-9, ignore: vec![], folder: None, sandbox: true, dry_run: true };
        let go = |s: &str| run("x.qu", s, &o, &Arc::default()).unwrap();
        let old = "x = 0:4\nwrite_text(\"n.txt\", \"a\")\nt = table(a=x)\nwrite_csv(t, \"a.csv\")\npmap(x, k => touch(\"p.txt\") == none)";
        let differs = |new: &str| judge(&go(old), &go(old), &go(new), &o);
        let r = differs(&old.replace("table(a=x)", "table(a=2*x/2)"));
        assert!(r.different.is_empty() && r.files == 7, "{r:?}");
        let r = differs(&old.replace("write_csv(t", "write_csv(table(a=x+1)"));
        assert_eq!(r.different, [("write_csv(\"a.csv\")".to_string(), "[\"a\"][0]: 1, was 0".to_string())]);
        // the same calls, but the copy has another content
        let (a, b) = ("copy_file(\"a.csv\", \"b.csv\")", "write_text(\"a.csv\", \"x\")");
        let r = judge(&go(&format!("{a}\n{b}")), &go(&format!("{a}\n{b}")), &go(&format!("{b}\n{a}")), &o);
        assert!(r.different[0].1.starts_with("`a.csv` is touched in another order: write_text(\"a.csv\"), copy_file(\"b.csv\"); was"), "{r:?}");
        let r = differs(&old.replace("n.txt", "m.txt"));
        assert_eq!(r.different[0].1, "new is write_text(\"m.txt\"); no longer there is write_text(\"n.txt\")");
        assert!(!std::path::Path::new("n.txt").exists() && !std::path::Path::new("p.txt").exists());
    }

    #[test]
    fn faster_only_when_the_times_do_not_overlap() {
        assert_eq!(faster(&[2.0, 3.0], &[1.0, 1.5]), Some(2.0));
        assert_eq!(faster(&[2.0, 3.0], &[1.0, 2.5]), None);
        assert_eq!(faster(&[1.0, 1.1], &[2.0, 2.5]), Some(0.5));
        assert_eq!((time(0.00123), time(12.3), time(1234.0)), ("1.2 ms".into(), "12.30 s".into(), "1234 s".into()));
    }
}
