//! "Make faster": Qu measures a script, a model rewrites what costs the time,
//! and Qu decides. Only a version that gave the same results in less time is
//! offered. Every run for this happens in the sandbox and as a dry run: the old
//! script must not send or write its things several more times, and the new one
//! is code that nobody has read yet.

use super::typing::{Language, Ran};
use super::wire::Stop;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Below this a script cannot get noticeably faster: starting it takes as long.
const WORTH: f64 = 0.1;
/// Seconds. Each version runs up to three times after this.
const LONGEST: f64 = 120.0;
/// Less than a tenth of the time is not worth a changed script.
const GAIN: f64 = 1.0 / 0.9;
/// MB that a new version may need in any case; otherwise four times what the
/// original needs. The results of up to three runs are there at the same time.
const ROOM: u64 = 2048;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Measured {
    pub seconds: f64,
    /// MB, 0: not known.
    pub memory: u64,
    /// Whether there is something to gain.
    pub worth: bool,
    /// The time of each line and function, as the model gets it.
    pub times: String,
}

/// A version that may be offered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Faster {
    pub text: String,
    /// Seconds, the shortest run of each.
    pub old: f64,
    pub new: f64,
    /// `4 variables, 1 line of output`
    pub same: String,
    /// What could not be compared, and why.
    pub open: Vec<String>,
    /// Variables and functions that the new version does not have any more.
    pub gone: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Offer(Faster),
    /// For the user, and what the model is told so that it tries again. The
    /// model hears which results differ but not their values: these are data.
    Not(String, Option<String>),
}

/// A folder for the versions, gone at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Scratch, String> {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("qu-studio-faster-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).map_err(|e| format!("There is no place for the versions to compare: {e}"))?;
        Ok(Scratch(dir))
    }
    fn file(&self, name: &str, text: &str) -> Result<String, String> {
        let p = self.0.join(name);
        std::fs::write(&p, text).map_err(|e| format!("There is no place for the versions to compare: {e}"))?;
        Ok(p.to_string_lossy().into_owned())
    }
    /// A message of Qu without the place of this folder in it.
    fn clean(&self, text: &str) -> String {
        let dir = self.0.to_string_lossy();
        text.replace(&format!("{dir}{}", std::path::MAIN_SEPARATOR), "").trim().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(qu: &dyn Language, mut args: Vec<String>, path: Option<&str>, stop: &Stop) -> Result<Ran, String> {
    args.extend(["--sandbox", "--dry-run"].map(String::from));
    // Imports and data are looked for beside the user's file, as in a normal run.
    let folder = path.and_then(|p| Path::new(p).parent()).filter(|d| d.is_dir());
    if let Some(d) = folder {
        args.extend(["--folder".to_string(), d.to_string_lossy().into_owned()]);
    }
    qu.run(&args, folder, stop)
}

const ALONE: &str = "For this it runs by itself: without the variables of earlier runs, without network and other programs, and without writing files.";

/// Why the script cannot be run for this, in the user's words.
fn why_not(error: &str) -> String {
    if error.contains("--max-time") {
        return format!("The script runs longer than {LONGEST} s, too long to compare versions of it. Make it shorter for this, for example with less data.");
    }
    if let Some(f) = error.split("sandbox: '").nth(1).and_then(|r| r.split('\'').next()) {
        return format!("The script uses `{}`, so its time cannot be measured. {ALONE} Put the calculation into a script of its own to make that faster.", f.replace("::", "."));
    }
    let error = error.trim().trim_start_matches("qu: ");
    format!("The script does not run to its end, so its time cannot be measured. {ALONE}\n\n{error}")
}

pub fn measure(qu: &dyn Language, file: &str, path: Option<&str>, stop: &Stop) -> Result<Measured, String> {
    let place = Scratch::new()?;
    let name = path.and_then(|p| Path::new(p).file_name()).map_or("script.qu".into(), |n| n.to_string_lossy().into_owned());
    let script = place.file(&name, file)?;
    let times = place.0.join("times.json");
    let args = ["run", &script, "--profile", "--profile-output", &times.to_string_lossy(), "--max-time", &LONGEST.to_string()];
    let ran = run(qu, args.map(String::from).to_vec(), path, stop)?;
    if !ran.ok {
        return Err(why_not(&place.clean(&ran.errors)));
    }
    let read = || serde_json::from_str::<Value>(&std::fs::read_to_string(&times).ok()?).ok();
    let v = read().ok_or("Qu has not said how long the script took.")?;
    let seconds = v["seconds"].as_f64().unwrap_or(0.0);
    Ok(Measured { seconds, memory: v["peak_memory"].as_u64().unwrap_or(0) >> 20, worth: seconds >= WORTH, times: in_lines(&v, seconds) })
}

/// The lines and functions that take more than a hundredth of the time.
fn in_lines(v: &Value, whole: f64) -> String {
    let much = |x: &&Value| x["seconds"].as_f64().unwrap_or(0.0) >= whole / 100.0;
    let all = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let share = |x: &Value| {
        let s = x["seconds"].as_f64().unwrap_or(0.0);
        format!("{s:.3} s, {:.0} %", 100.0 * s / whole.max(1e-9))
    };
    let mut out = format!("whole script: {whole:.3} s\n");
    out.extend(all("lines").iter().filter(much).take(12).map(|l| format!("line {}: {}, runs {} times\n", l["line"], share(l), l["times"])));
    out.extend(all("functions").iter().filter(much).take(8).map(|f| format!("function {}: {}, {} calls\n", f["name"].as_str().unwrap_or(""), share(f), f["calls"])));
    out
}

fn time(s: f64) -> String {
    match s {
        s if s >= 10.0 => format!("{s:.0} s"),
        s if s >= 1.0 => format!("{s:.1} s"),
        s if s >= 0.01 => format!("{:.0} ms", s * 1000.0),
        s if s >= 0.001 => format!("{:.1} ms", s * 1000.0),
        _ => "less than 1 ms".into(),
    }
}

fn count(n: usize, what: &str) -> Option<String> {
    (n > 0).then(|| format!("{n} {what}{}", if n == 1 { "" } else { "s" }))
}

/// Runs both versions in turn and says what is to be done with the new one.
pub fn compare(qu: &dyn Language, old: &str, new: &str, (seconds, memory): (f64, u64), path: Option<&str>, stop: &Stop) -> Result<Outcome, String> {
    let place = Scratch::new()?;
    let (a, b) = (place.file("old.qu", old)?, place.file("new.qu", new)?);
    // Three runs of each; a new version that hangs is stopped.
    let most = (seconds * 8.0 + 30.0).round();
    let room = (memory * 4).max(ROOM);
    let args = ["compare", &a, &b, "--json", "--max-time", &most.to_string(), "--max-memory", &room.to_string()];
    let ran = run(qu, args.map(String::from).to_vec(), path, stop)?;
    let Some(v) = ran.out.lines().rev().find(|l| l.starts_with('{')).and_then(|l| serde_json::from_str::<Value>(l).ok()) else {
        let error = place.clean(&ran.errors);
        if error.contains("--max-time") {
            return Ok(Outcome::Not("The model's version is not faster, so it is not offered.".into(),
                Some("Your version takes longer than the original. Find another way.".into())));
        }
        if error.contains("--max-memory") {
            return Ok(Outcome::Not(format!("The model's version needs more than {room} MB of memory, so it is not offered."),
                Some(format!("Your version needs more than {room} MB of memory, the original far less. Find a way without such large arrays."))));
        }
        if error.starts_with("qu:") {
            return Err(format!("The two versions could not be compared. {error}"));
        }
        // Qu itself has ended: the original ran before, so it is the new one.
        return Ok(Outcome::Not("The model's version ends Qu before there is a result, so it is not offered.".into(),
            Some("Your version ends the whole program, for example because an array is too large or a function calls itself without end. Find another way.".into())));
    };
    Ok(outcome(qu, &v, new, &place))
}

/// An error of the new version, for the model: a quoted piece that is neither
/// in the script nor a name of Qu is data, for example from a file.
fn without_data(error: &str, script: &str, qu: &dyn Language) -> String {
    let functions = qu.functions();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let known = |piece: &str| {
        piece.split(|c| !word(c)).filter(|w| !w.is_empty()).all(|w| {
            let whole = |t: &str| t.split(|c| !word(c)).any(|x| x == w);
            whole(script) || functions.iter().any(|f| whole(&f.name) || whole(&f.signature))
        })
    };
    let (mut out, mut rest) = (String::new(), error);
    while let Some(i) = rest.find(['"', '`', '\'']) {
        let quote = &rest[i..i + 1];
        out += &rest[..=i];
        rest = &rest[i + 1..];
        if quote == "'" && out[..out.len() - 1].ends_with(word) {
            continue; // doesn't
        }
        // Without an end it goes on to the end of the text.
        let (piece, after) = rest.split_once(quote).unwrap_or((rest, ""));
        out += if known(piece) { piece } else { "..." };
        out += quote;
        rest = after;
    }
    out + rest
}

fn outcome(qu: &dyn Language, v: &Value, new: &str, place: &Scratch) -> Outcome {
    let pairs = |k: &str| -> Vec<(String, String)> {
        let text = |x: &Value| place.clean(x.as_str().unwrap_or(""));
        v[k].as_array().map_or(vec![], |l| l.iter().map(|p| (text(&p["what"]), text(&p["why"]))).collect())
    };
    let names = |k: &str| -> Vec<String> { v[k].as_array().map_or(vec![], |l| l.iter().filter_map(|s| s.as_str().map(String::from)).collect()) };
    if let Some(e) = v["error"].as_str() {
        let e = place.clean(e);
        let told = if v["own_error"] == true {
            // Its text can be anything that the script has read.
            "Your version stops with an error that it raises itself, with `error` or `assert`; the original does not.".to_string()
        } else {
            format!("Your version stops with this error, the original does not:\n{}", without_data(&e, new, qu))
        };
        return Outcome::Not(format!("The model's version stops with an error, so it is not offered: {e}"), Some(told));
    }
    let different = pairs("different");
    if !different.is_empty() {
        let more = different.len().saturating_sub(4);
        let shown: Vec<String> = different.iter().take(4).map(|(n, m)| format!("{n}: {m}")).collect();
        let which: Vec<&str> = different.iter().map(|d| d.0.as_str()).collect();
        return Outcome::Not(
            format!("The model's version gives other results, so it is not offered. {}{}.", shown.join("; "), if more > 0 { format!("; and {more} more") } else { String::new() }),
            Some(format!("Your version gives other results than the original. Different: {}. The results must stay exactly the same.", which.join(", "))),
        );
    }
    if v["same"] != true {
        let open: Vec<String> = pairs("skipped").into_iter().take(4).map(|(n, why)| format!("{n}: {why}")).collect();
        let why = if open.is_empty() { "The script prints nothing and leaves no variables".to_string() } else { format!("Nothing in the results can be compared ({})", open.join("; ")) };
        return Outcome::Not(format!("{why}, so nobody can tell whether another version does the same."), None);
    }
    let least = |k: &str| v[k].as_array().map_or(0.0, |l| l.iter().filter_map(Value::as_f64).fold(f64::INFINITY, f64::min));
    let (was, now) = (least("old_seconds"), least("new_seconds"));
    if v["faster"].as_f64().is_none_or(|f| f < GAIN) {
        return Outcome::Not(format!("The model's version gives the same results but is not clearly faster ({}, was {}), so it is not offered.", time(now), time(was)),
            Some(format!("The results are the same, but your version takes {now:.3} s and the original {was:.3} s. Find another way to save time.")));
    }
    let n = |k: &str| v[k].as_u64().unwrap_or(0) as usize;
    let same = [count(names("variables").len(), "variable"), count(n("lines"), "line").map(|l| l + " of output"), count(n("figures"), "figure"), count(n("files"), "file")];
    Outcome::Offer(Faster {
        text: new.to_string(), old: was, new: now, same: same.into_iter().flatten().collect::<Vec<_>>().join(", "),
        open: pairs("skipped").into_iter().map(|(n, why)| format!("{n} ({why})")).collect(), gone: names("only_old"),
    })
}

/// How the model is asked. Every tip was measured (`private/ai_tasks/faster`).
pub const RULES: &str = "Make the user's script faster. The results must stay exactly the same: what it prints, its figures, the files it writes and the variables it leaves. \
Qu runs both versions and compares them; one with other results is thrown away. <times> says where the time goes. Make the smallest change that saves most of it, and leave everything else as it is, also comments.

- A variable of the script must have the same value at the end. A helper of yours gets a new name of its own.
- The functions of the file stay, with their names and arguments: other files may use them.

What makes a Qu script fast:
- Whole arrays instead of one element after the other: `y = f(x)` instead of a loop that calls your own function `f` for each element, `sum(A.^2, axis=1)` instead of two loops over `A[i, j]`.
- A loop with plain arithmetic and functions of Qu, without calls of own functions, is compiled and already fast.
- Before the loop: everything that is the same in each step.
- `A \\ b` instead of `inv(A) * b`; for many `b` with the same `A`, `Ai = inv(A)` once before the loop.
- All pairs: `D = x.T - x.T.T` is the matrix of all `x[i] - x[j]` (`x - x'` is not), and `min(D, axis=1)` the least of each row.
- A better way to calculate it: running sums instead of adding up a window again in every step, sorting once instead of searching each time.
- `pmap(xs, x => f(x))` for independent steps that take a millisecond or more each.";

pub const NOTHING: &str = "<nothing/>";

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::typing::{Function, Problem};
    use std::sync::{Arc, Mutex};

    /// Answers as `qu` would, and remembers what it was asked.
    struct Fake(Ran, &'static str, Mutex<Vec<Vec<String>>>);
    impl Language for Fake {
        fn check(&self, _: &str, _: Option<&str>) -> Option<Vec<Problem>> { None }
        fn functions(&self) -> Arc<Vec<Function>> { Arc::default() }
        fn run(&self, args: &[String], _: Option<&Path>, _: &Stop) -> Result<Ran, String> {
            if let Some(i) = args.iter().position(|a| a == "--profile-output") {
                std::fs::write(&args[i + 1], self.1).unwrap();
            }
            self.2.lock().unwrap().push(args.to_vec());
            Ok(self.0.clone())
        }
    }
    #[test]
    fn a_version_that_takes_all_the_memory_is_stopped() {
        let q = fake(false, "", "qu: killed: exceeded --max-memory 4000MB (used ~4100MB)", "{}");
        let Outcome::Not(user, Some(model)) = compare(&q, "a = 1", "a = 1", (1.0, 1000), None, &Stop::default()).unwrap() else { panic!() };
        assert!(user.contains("4000 MB") && model.contains("4000 MB"));
        let asked = q.2.lock().unwrap()[0].join(" ");
        assert!(asked.contains("--max-memory 4000"), "{asked}");
        // the system ends the program: no word of Qu, and the model may try again
        let crash = compare(&fake(false, "", "memory allocation of 500000000000 bytes failed", "{}"), "a", "b", (1.0, 0), None, &Stop::default()).unwrap();
        assert!(matches!(crash, Outcome::Not(_, Some(_))));
        assert!(compare(&fake(false, "", "qu: old.qu does not run, so there is nothing to compare with: x", "{}"), "a", "b", (1.0, 0), None, &Stop::default()).is_err());
    }

    #[test]
    fn an_error_tells_the_model_nothing_out_of_a_file() {
        let new = "a = read_all_text(\"a.txt\")\nx = to_float(a)";
        let told = |e: &str| without_data(e, new, &fake(true, "", "", "{}"));
        assert_eq!(told("to_float: \"geheim 4711\" is not a valid number"), "to_float: \"...\" is not a valid number");
        assert_eq!(told("this doesn't work: `a` is \"cut o"), "this doesn't work: `a` is \"...\"");
        assert_eq!(told("`x` has no `a.txt`"), "`x` has no `a.txt`");
        let own = |own: &str| judged(&format!(r#"{{"same":false,"error":"runtime error: geheim-4711","own_error":{own},"different":[],"skipped":[]}}"#));
        let Outcome::Not(user, Some(model)) = own("true") else { panic!() };
        assert!(user.contains("geheim") && !model.contains("geheim"), "{model}");
        assert!(matches!(own("false"), Outcome::Not(_, Some(m)) if m.contains("runtime error")));
    }

    fn fake(ok: bool, out: &str, errors: &str, times: &'static str) -> Fake {
        Fake(Ran { ok, out: out.into(), errors: errors.into() }, times, Mutex::default())
    }

    #[test]
    fn a_script_is_measured_in_the_sandbox_and_its_costly_lines_are_told() {
        let q = fake(true, "", "", r#"{"seconds":2.0,"lines":[{"line":3,"times":1,"seconds":1.9,"text":"for"},{"line":9,"times":1,"seconds":0.001,"text":"x"}],"functions":[{"name":"f","calls":500,"seconds":1.5}]}"#);
        let m = measure(&q, "x = 1", None, &Stop::default()).unwrap();
        assert!(m.worth);
        assert_eq!(m.times, "whole script: 2.000 s\nline 3: 1.900 s, 95 %, runs 1 times\nfunction f: 1.500 s, 75 %, 500 calls\n");
        let asked = q.2.lock().unwrap()[0].clone();
        assert!(asked.contains(&"--sandbox".into()) && asked.contains(&"--dry-run".into()) && !asked.contains(&"--folder".into()), "{asked:?}");
        assert!(!Path::new(&asked[1]).exists(), "the copy of the script is still there");
        assert!(!measure(&fake(true, "", "", r#"{"seconds":0.02}"#), "x = 1", None, &Stop::default()).unwrap().worth);
    }

    #[test]
    fn a_script_that_cannot_be_measured_says_why() {
        let why = |e: &str| measure(&fake(false, "", e, "{}"), "x = 1", None, &Stop::default()).unwrap_err();
        assert!(why("qu: runtime error: sandbox: 'http_get' is disabled in sandboxed execution").starts_with("The script uses `http_get`"));
        assert!(why("qu: killed: exceeded --max-time 120s (ran 120.0s)").contains("longer than 120 s"));
        assert!(why("qu: runtime error: `x` is not defined").ends_with("\n\nruntime error: `x` is not defined"));
    }

    fn judged(json: &str) -> Outcome {
        compare(&fake(true, &format!("{json}\n"), "", "{}"), "a = 1", "a = 2", (1.0, 0), None, &Stop::default()).unwrap()
    }

    #[test]
    fn only_the_same_results_in_less_time_are_offered() {
        let good = r#"{"same":true,"error":null,"different":[],"skipped":[{"what":"t","why":"it changes from run to run"}],"variables":["a","b"],"lines":1,"figures":0,"files":0,"only_old":["k","g()"],"only_new":[],"old_seconds":[2.0,2.1],"new_seconds":[0.1,0.2],"faster":20.0}"#;
        match judged(good) {
            Outcome::Offer(f) => assert_eq!((f.old, f.new, f.same.as_str(), f.open, f.gone), (2.0, 0.1, "2 variables, 1 line of output", vec!["t (it changes from run to run)".to_string()], vec!["k".to_string(), "g()".to_string()])),
            o => panic!("{o:?}"),
        }
        for (from, to) in [("\"faster\":20.0", "\"faster\":null"), ("\"faster\":20.0", "\"faster\":1.1"), ("\"faster\":20.0", "\"faster\":0.5"), ("\"same\":true", "\"same\":false"), ("\"error\":null", "\"error\":\"no\"")] {
            assert!(matches!(judged(&good.replace(from, to)), Outcome::Not(..)), "{to}");
        }
    }

    #[test]
    fn the_model_hears_what_differs_but_not_the_values() {
        let o = judged(r#"{"same":false,"error":null,"different":[{"what":"salary","why":"4711, was 4712"}],"skipped":[],"old_seconds":[1.0],"new_seconds":[0.1],"faster":10.0}"#);
        let Outcome::Not(user, Some(model)) = o else { panic!() };
        assert!(user.contains("salary: 4711, was 4712"));
        assert!(model.contains("salary") && !model.contains("471"));
    }
}
