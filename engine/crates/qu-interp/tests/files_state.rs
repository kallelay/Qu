//! save / load, write_data / read_data, checkpoint / restore, pause (v0.4.30).

use qu_interp::{display_value, Interp};
use std::path::PathBuf;

/// A fresh folder per test; paths in scripts use forward slashes.
fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("qu_files_state_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn p(d: &std::path::Path, file: &str) -> String {
    d.join(file).display().to_string().replace('\\', "/")
}

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    if let Err(e) = it.run(src) {
        panic!("script failed: {}\n{src}", e.msg);
    }
    it
}

fn fails(it: &mut Interp, src: &str) -> String {
    match it.run(src) {
        Ok(_) => panic!("expected an error from: {src}"),
        Err(e) => e.msg,
    }
}

fn err(src: &str) -> String {
    fails(&mut Interp::new(), src)
}

fn show(it: &Interp, name: &str) -> String {
    display_value(it.get(name).unwrap_or_else(|| panic!("no `{name}`")))
}

/// Exact structural form, NaN and signal metadata included.
fn exact(it: &Interp, name: &str) -> String {
    format!("{:?}", it.get(name).unwrap_or_else(|| panic!("no `{name}`")))
}

const KINDS: &str = r#"
s = signal([1.5, -2.25, nan, inf], 1000)
s = signal_unit(s, "V")
s = calibrate(s, sensitivity=12.3)
s = set_start_time(s, 7.5)
s = set_metadata(s, "operator", "AK")
s = add_marker(s, 7.501, "impact")
t = table(x = [1, 2, nan], label = ("a", "b,c", "d\ne"))
ti = t.index("label")
M = [1, 2; 3, 4]
z = 1 + 2i
zn = complex(nan, -inf)
cv = [1+2i, 3-4i]
CM = [1+0i, 0+1i; 2+0i, 0+2i]
m = [1, 2, 3] > 1
q = [1 V, 2 V, 3 V]
one = 5 kOhm
temp = 21 degC
r = {a = 1, b = "x", c = (1, 2), d = {e = 5}}
d = dict()
d = set(d, "ключ", [1, 2])
l = (1, "two", [3], q)
u = "héllo wörld ∑ 漢字 🎉"
nums = [nan, inf, -inf, -0.0, 0.1, 1e-300, 1.7976931348623157e308]
e1 = []
yes = true
nothing = none
count% = 3.7
name$ = 42
ratio! = "2.5"
"#;

const NAMES: &[&str] = &[
    "s", "t", "ti", "M", "z", "zn", "cv", "CM", "m", "q", "one", "temp", "r", "d", "l", "u", "nums", "e1", "yes",
    "nothing", "count", "name", "ratio",
];

#[test]
fn whole_workspace_round_trips_every_kind() {
    let d = dir("all");
    let f = p(&d, "run.qu-data");
    let a = run(&format!("{KINDS}\nsave(\"{f}\")"));
    let b = run(&format!("load(\"{f}\")"));
    for n in NAMES {
        assert_eq!(exact(&a, n), exact(&b, n), "`{n}` changed in save/load");
    }
}

#[test]
fn suffix_types_survive_load() {
    let d = dir("suffix");
    let f = p(&d, "a.qu-data");
    run(&format!("count% = 3\nname$ = \"x\"\nsave(\"{f}\", count, name)"));
    let mut b = run(&format!("load(\"{f}\")"));
    assert!(fails(&mut b, "count = 2.5").contains("count%"));
    assert!(fails(&mut b, "name = 1").contains("name$"));
    // and a file whose type disagrees with the workspace changes nothing
    let mut c = run("count! = 1.5");
    assert!(fails(&mut c, &format!("load(\"{f}\")")).contains("count"));
    assert_eq!(show(&c, "count"), "1.5");
    assert!(c.get("name").is_none());
}

#[test]
fn save_argument_rule() {
    let d = dir("args");
    let f = p(&d, "a.qu-data");
    // old spelling: strings are names, literal or held in a variable
    let b = run(&format!(
        "x = 1\ny = 2\nwhich = \"y\"\nsave(\"{f}\", \"x\", which)\nx = 0\ny = 0\nload(\"{f}\")"
    ));
    assert_eq!((show(&b, "x"), show(&b, "y")), ("1".into(), "2".into()));
    assert!(!std::fs::read_to_string(&f).unwrap().contains("which"));
    // new spelling: a bare name is the variable, even one holding text next
    // to a non-text one
    let b = run(&format!("x = 1\nlabel = \"x\"\nsave(\"{f}\", x, label)\nx=0\nlabel=0\nload(\"{f}\")"));
    assert_eq!(show(&b, "label"), "x");
    assert_eq!(show(&b, "x"), "1");
    // a lone text variable naming nothing: an error that says what to write
    let m = err(&format!("title = \"My run\"\nsave(\"{f}\", title)"));
    assert!(m.contains("save(path, \"title\")"), "{m}");
    assert!(err(&format!("save(\"{f}\", nope)")).contains("nope"));
    assert!(err(&format!("x=1\nsave(\"{f}\", x*2)")).contains("not a variable"));
    assert!(err(&format!("g(a) := a\nsave(\"{f}\", g)")).contains("function"));
}

#[test]
fn save_sees_function_locals() {
    let d = dir("locals");
    let f = p(&d, "a.qu-data");
    let b = run(&format!(
        "function go()\n  inner = 41\n  save(\"{f}\", inner)\n  return 0\nend function\nz = go()\nload(\"{f}\")"
    ));
    assert_eq!(show(&b, "inner"), "41");
    let m = err(&format!(
        "k = 1\nfunction go()\n  k = 2\n  save(\"{f}\", \"k\")\n  return 0\nend function\nz = go()"
    ));
    assert!(m.contains("both a local and a module variable"), "{m}");
}

#[test]
fn whole_workspace_skips_and_says_what() {
    let d = dir("skip");
    let f = p(&d, "a.qu-data");
    let a = run(&format!("x = 1\nfn = (a) := a\nt = timer()\nsave(\"{f}\")"));
    assert!(a.out.contains("fn (function)") && a.out.contains("t (timer)"), "{}", a.out);
    let b = run(&format!("load(\"{f}\")"));
    assert_eq!(show(&b, "x"), "1");
    assert!(b.get("fn").is_none());
    // save_all too (it used to fail outright)
    let a = run(&format!("x = 1\nfn = (a) := a\nsave_all(\"{f}\")"));
    assert!(a.out.contains("fn (function)"), "{}", a.out);
    // naming something unstorable is an error, and nothing is written
    let before = std::fs::read(&f).unwrap();
    assert!(err(&format!("x=2\nfn = (a) := a\nsave(\"{f}\", x, fn)")).contains("fn"));
    assert_eq!(std::fs::read(&f).unwrap(), before);
    // an empty workspace does not overwrite a file with nothing
    assert!(err(&format!("save(\"{f}\")")).contains("nothing to save"));
    assert_eq!(std::fs::read(&f).unwrap(), before);
}

#[test]
fn save_append_adds_and_never_silently_replaces() {
    let d = dir("append");
    let f = p(&d, "a.qu-data");
    let mut it = run(&format!("a = 1\nsave(\"{f}\", a)\nb = 2\nsave(\"{f}\", b, append=true)"));
    it.run(&format!("save(\"{f}\", a, append=true)")).unwrap();
    let m = fails(&mut it, &format!("a = 9\nc = 3\nsave(\"{f}\", a, c, append=true)"));
    assert!(m.contains("replace=true"), "{m}");
    let b = run(&format!("load(\"{f}\")"));
    assert_eq!((show(&b, "a"), show(&b, "b")), ("1".into(), "2".into()));
    assert!(b.get("c").is_none());
    it.run(&format!("save(\"{f}\", a, append=true, replace=true)")).unwrap();
    assert_eq!(show(&run(&format!("load(\"{f}\")")), "a"), "9");
    std::fs::write(d.join("foreign.json"), "{\"name\": \"x\"}").unwrap();
    let g = p(&d, "foreign.json");
    assert!(fails(&mut it, &format!("save(\"{g}\", a, append=true)")).contains("isn't a saved-workspace"));
    assert_eq!(std::fs::read_to_string(&g).unwrap(), "{\"name\": \"x\"}");
    assert!(err(&format!("x=1\nsave(\"{}\", x)", p(&d, "r.csv"))).contains("write_data"));
}

#[test]
fn files_written_before_0_4_30_still_load() {
    let d = dir("old");
    let f = p(&d, "old.json");
    std::fs::write(
        &f,
        r#"{"n":{"type":"num","v":3.5},"s":{"type":"signal","v":[1.0,2.0],"fs":100.0,"meta":{"t0":2.0}}}"#,
    )
    .unwrap();
    let b = run(&format!("load(\"{f}\")\nt0 = start_time(s)"));
    assert_eq!((show(&b, "n"), show(&b, "t0").starts_with('2')), ("3.5".into(), true));
}

#[test]
fn bad_files_are_refused_clearly() {
    let d = dir("bad");
    let f = p(&d, "a.qu-data");
    run(&format!("x = 1:100\nsave(\"{f}\", x)"));
    let whole = std::fs::read(&f).unwrap();
    std::fs::write(&f, &whole[..whole.len() / 2]).unwrap();
    assert!(err(&format!("load(\"{f}\")")).contains("truncated"));
    for (text, want) in [
        ("hello", "truncated or damaged"),
        ("[1,2]", "not a JSON object"),
        ("{\"a\": 1}", "has no type"),
        ("{\"a\":{\"type\":\"mat\",\"rows\":3,\"cols\":3,\"v\":[1]}}", "does not fill"),
        ("{\"a\":{\"type\":\"cvec\",\"v\":[1]}}", "missing"),
        ("{\"a\":{\"type\":\"function\",\"body\":\"exit(1)\"}}", "unknown saved value type"),
    ] {
        std::fs::write(&f, text).unwrap();
        let m = err(&format!("load(\"{f}\")"));
        assert!(m.contains(want), "{text}: {m}");
    }
}

// ------------------------------------------------------------ write_data

#[test]
fn data_round_trips_by_ending() {
    let d = dir("data");
    let numeric = ["s", "M", "cv", "CM", "m", "q", "nums"];
    for ext in ["bin", "csv", "json"] {
        for n in numeric {
            let f = p(&d, &format!("{n}.{ext}"));
            let it = run(&format!("{KINDS}\nwrite_data(\"{f}\", {n})\nback = read_data(\"{f}\")"));
            assert_eq!(exact(&it, n), exact(&it, "back"), "{n}.{ext}");
        }
    }
    for n in ["t", "ti", "r", "d", "l", "u", "z", "count"] {
        let f = p(&d, &format!("{n}.json"));
        let it = run(&format!("{KINDS}\nwrite_data(\"{f}\", {n})\nback = read_data(\"{f}\")"));
        assert_eq!(exact(&it, n), exact(&it, "back"), "{n}.json");
    }
    let f = p(&d, "plain.csv");
    let it = run(&format!(
        "t = table(x = [1, nan, inf], who = (\"zoë\", \"b\", \"c\"))\nwrite_data(\"{f}\", t)\nback = read_data(\"{f}\")"
    ));
    assert_eq!(exact(&it, "t"), exact(&it, "back"));
    for n in ["M", "cv", "m", "nums"] {
        let f = p(&d, &format!("{n}.npy"));
        let it = run(&format!("{KINDS}\nwrite_data(\"{f}\", {n})\nback = read_data(\"{f}\")"));
        if n != "m" {
            assert_eq!(exact(&it, n), exact(&it, "back"), "{n}.npy");
        }
    }
    let f = p(&d, "x.npy");
    assert!(err(&format!("{KINDS}\nwrite_data(\"{f}\", s)")).contains("sample rate"));
    // A comma and a line break in a text are put in quotes.
    let f = p(&d, "quoted.csv");
    let it = run(&format!("{KINDS}\nwrite_data(\"{f}\", t)\nwrite_data(\"{f}\", t, append=true)\nback = read_data(\"{f}\")\ntwice = vstack(t, t)"));
    assert_eq!(exact(&it, "twice"), exact(&it, "back"));
    assert!(err(&format!("t = table(id = (\"007\",))\nwrite_data(\"{}\", t)", p(&d, "bad.csv"))).contains(".json"));
    assert!(err(&format!("t = table(id = (\"007\",))\nwrite_data(\"{}\", t)", p(&d, "bad.csv"))).contains("id"));
    assert!(err(&format!("write_data(\"{}\", [1])", p(&d, "x.mat"))).contains("not written"));
    assert!(err(&format!("write_data(\"{}\", [1])", p(&d, "x.dat"))).contains(".bin"));
}

#[test]
fn appending_samples_keeps_rate_and_start() {
    let d = dir("rec");
    for ext in ["bin", "csv", "json"] {
        let f = p(&d, &format!("rec.{ext}"));
        let it = run(&format!(
            "a = set_start_time(signal([1,2], 10), 5)\n\
             write_data(\"{f}\", a, append=true)\n\
             write_data(\"{f}\", set_start_time(signal([3,4], 10), 5.2), append=true)\n\
             write_data(\"{f}\", signal([5], 10), append=true)\n\
             s = read_data(\"{f}\")\nt0 = start_time(s)\nfs = s.Fs\nv = s + 0\nn = len(s)"
        ));
        assert_eq!(show(&it, "n"), "5", "{ext}");
        assert!(show(&it, "t0").starts_with('5') && show(&it, "fs").starts_with("10"), "{ext}");
    }
}

#[test]
fn mismatched_appends_are_errors_and_leave_the_file_alone() {
    let d = dir("mismatch");
    for ext in ["bin", "csv", "json"] {
        let f = p(&d, &format!("rec.{ext}"));
        let mut it = run(&format!("write_data(\"{f}\", signal([1,2], 10))"));
        let before = std::fs::read(&f).unwrap();
        for (bad, want) in [
            ("signal([3], 20)", "Hz"),
            ("[3, 4]", "plain vector"),
            ("[1, 2; 3, 4]", "matrix"),
            ("set_start_time(signal([3], 10), 9)", "starts at"),
            ("set_start_time(signal([3], 10), 0.1)", "starts at"),
            ("signal_unit(signal([3], 10), \"V\")", "unit"),
        ] {
            let m = fails(&mut it, &format!("write_data(\"{f}\", {bad}, append=true)"));
            assert!(m.contains(want), "{ext} {bad}: {m}");
            assert_eq!(std::fs::read(&f).unwrap(), before, "{ext} {bad} changed the file");
        }
        let m = fails(&mut it, &format!("write_data(\"{f}\", signal([3], 10), append=true, strict_time=true)"));
        assert!(m.contains("starts at"), "{m}");
    }
    let f = p(&d, "m.bin");
    let mut it = run(&format!("write_data(\"{f}\", [1,2;3,4])\nwrite_data(\"{f}\", [5,6;7,8], append=true)"));
    assert!(fails(&mut it, &format!("write_data(\"{f}\", [1,2,3;4,5,6], append=true)")).contains("column"));
    it.run(&format!("x = read_data(\"{f}\")\nr = nrow(x)")).unwrap();
    assert_eq!(show(&it, "r"), "4");
    let f = p(&d, "b.bin");
    let mut it = run(&format!("write_data(\"{f}\", [1,2]>1)"));
    assert!(fails(&mut it, &format!("write_data(\"{f}\", [1], append=true)")).contains("true/false"));
    let f = p(&d, "q.bin");
    let mut it = run(&format!("write_data(\"{f}\", [1 V])"));
    assert!(fails(&mut it, &format!("write_data(\"{f}\", [1 A], append=true)")).contains("file is in"));
    it.run(&format!("write_data(\"{f}\", 2 V, append=true)")).unwrap();
    let f = p(&d, "t.csv");
    let mut it = run(&format!("write_data(\"{f}\", table(a=[1], b=(\"x\",)))"));
    let before = std::fs::read(&f).unwrap();
    for bad in ["table(a=[2], c=(\"y\",))", "table(b=(\"y\",), a=[2])", "table(a=(\"z\",), b=(\"y\",))", "[1, 2]"] {
        fails(&mut it, &format!("write_data(\"{f}\", {bad}, append=true)"));
        assert_eq!(std::fs::read(&f).unwrap(), before, "{bad}");
    }
    it.run(&format!("write_data(\"{f}\", table(a=[2], b=(\"y\",)), append=true)\nn = nrow(read_data(\"{f}\"))")).unwrap();
    assert_eq!(show(&it, "n"), "2");
    // a file of another format under the right ending
    let f = p(&d, "fake.bin");
    std::fs::write(&f, "a,b\n1,2\n").unwrap();
    assert!(err(&format!("write_data(\"{f}\", [1], append=true)")).contains("not a Qu data file"));
    assert!(err(&format!("x = read_data(\"{f}\")")).contains("not a Qu data file"));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "a,b\n1,2\n");
}

#[test]
fn damaged_data_files_are_refused() {
    let d = dir("damaged");
    let f = p(&d, "r.bin");
    run(&format!("write_data(\"{f}\", [1,2,3])"));
    let whole = std::fs::read(&f).unwrap();
    for cut in [3, 20, whole.len() - 30, whole.len() - 1] {
        std::fs::write(&f, &whole[..cut]).unwrap();
        let m = err(&format!("x = read_data(\"{f}\")"));
        assert!(m.contains("truncated") || m.contains("damaged"), "cut {cut}: {m}");
        assert!(err(&format!("write_data(\"{f}\", [4], append=true)")).len() > 0);
        assert_eq!(std::fs::read(&f).unwrap(), &whole[..cut]);
    }
    let mut flipped = whole.clone();
    *flipped.last_mut().unwrap() ^= 1;
    std::fs::write(&f, &flipped).unwrap();
    assert!(err(&format!("x = read_data(\"{f}\")")).contains("checksum"));
    // an interrupted append: bytes past the committed end
    let mut torn = whole.clone();
    torn.extend_from_slice(&[7; 11]);
    std::fs::write(&f, &torn).unwrap();
    let it = run(&format!("x = read_data(\"{f}\")\nn = len(x)"));
    assert_eq!(show(&it, "n"), "3");
    assert!(it.out.contains("interrupted"), "{}", it.out);
    let it = run(&format!("write_data(\"{f}\", [4], append=true)\nx = read_data(\"{f}\")\nn = len(x)"));
    assert_eq!(show(&it, "n"), "4");
    assert!(!it.out.contains("interrupted"));
    // marked CSV: cut short inside the last number
    let f = p(&d, "r.csv");
    run(&format!("write_data(\"{f}\", [1.25, 2.5, 3.125])"));
    let text = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, &text[..text.len() - 3]).unwrap();
    assert!(err(&format!("x = read_data(\"{f}\")")).contains("truncated or edited"));
    // CRLF conversion is not damage
    std::fs::write(&f, text.replace('\n', "\r\n")).unwrap();
    run(&format!("x = read_data(\"{f}\")"));
}

#[test]
fn a_failed_write_leaves_the_old_file() {
    let d = dir("readonly");
    let f = p(&d, "a.qu-data");
    run(&format!("x = 1\nsave(\"{f}\", x)"));
    let before = std::fs::read(&f).unwrap();
    let mut perm = std::fs::metadata(&f).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&f, perm.clone()).unwrap();
    assert!(err(&format!("x = 2\nsave(\"{f}\", x)")).contains("left as it was"));
    assert_eq!(std::fs::read(&f).unwrap(), before);
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "a temporary file was left behind");
    #[allow(clippy::permissions_set_readonly_false)]
    perm.set_readonly(false);
    std::fs::set_permissions(&f, perm).unwrap();
}

// ------------------------------------------------------------ checkpoint

/// The same script run twice: `resume` decides whether it restores.
fn script(f: &str, tail: &str) -> String {
    format!(
        "level = 0\nhits = 0\nfired = 0\nfn = (a) := a\n\
         on level > 5 once\n  hits += 1\nend on\n\
         on change(level), repeat=3 as h\n  fired += 1\nend on\n\
         clock = timer(1)\n\
         on elapsed(clock) once as tick\n  hits += 100\nend on\n{tail}"
    )
    .replace("F", f)
}

#[test]
fn checkpoint_restores_variables_timers_and_handler_state() {
    let d = dir("ckpt");
    let f = p(&d, "state.qu-data");
    let a = run(&script(
        &f,
        "start(clock)\nlevel = 7\nlevel = 8\npause(clock)\nspent = elapsed(clock)\nx$ = \"k\"\ncheckpoint(\"F\")",
    ));
    assert_eq!((show(&a, "hits"), show(&a, "fired")), ("1".into(), "2".into()));
    assert!(a.out.contains("fn (function)"), "{}", a.out);

    // resume: the same registrations, then restore
    let mut b = run(&script(&f, "info = restore(\"F\")"));
    assert_eq!((show(&b, "level"), show(&b, "hits"), show(&b, "fired")), ("8".into(), "1".into(), "2".into()));
    assert!(b.out.contains("variable `fn` (function) was not stored"), "{}", b.out);
    // the spent `once` stays spent; `repeat=3` has one left
    b.run("level = 0\nlevel = 9").unwrap();
    assert_eq!((show(&b, "hits"), show(&b, "fired")), ("1".into(), "3".into()));
    // the timer is paused with the time it had, and `on elapsed` still has it
    b.run("now = elapsed(clock)\nstart(clock)\nz = run_for(5)").unwrap();
    assert_eq!(show(&b, "now"), show(&a, "spent"));
    assert_eq!(show(&b, "hits"), "101");
    assert!(fails(&mut b, "x = 3").contains("x$"));
}

#[test]
fn restore_says_what_it_could_not_do() {
    let d = dir("ckpt_missing");
    let f = p(&d, "state.qu-data");
    run(&script(&f, "level = 7\ncheckpoint(\"F\")"));
    let b = run(&format!("info = restore(\"{f}\")\nn = len(info.missing)"));
    assert!(b.out.contains("handler `on change(level)` is in the checkpoint but not registered"), "{}", b.out);
    assert_eq!(show(&b, "level"), "7");
    assert_ne!(show(&b, "n"), "0");
    let mut c = Interp::new();
    let m = fails(&mut c, &format!("restore(\"{f}\", strict=true)"));
    assert!(m.contains("nothing was changed"), "{m}");
    assert!(c.get("level").is_none());
    // a dropped (used up, unnamed) handler is remembered as used up
    assert!(err(&format!("load(\"{f}\")")).contains("use restore"));
    let g = p(&d, "plain.qu-data");
    run(&format!("x=1\nsave(\"{g}\", x)"));
    assert!(err(&format!("restore(\"{g}\")")).contains("load"));
    let whole = std::fs::read(&f).unwrap();
    std::fs::write(&f, &whole[..whole.len() - 9]).unwrap();
    assert!(err(&format!("restore(\"{f}\")")).contains("truncated"));
}

#[test]
fn restoring_values_fires_no_handler() {
    let d = dir("ckpt_quiet");
    let f = p(&d, "state.qu-data");
    run(&format!("a = 5\ncheckpoint(\"{f}\")"));
    let b = run(&format!(
        "a = 0\nn = 0\non change(a)\n  n += 1\nend on\non a > 1\n  n += 10\nend on\nrestore(\"{f}\")\nother = 1"
    ));
    assert_eq!((show(&b, "a"), show(&b, "n")), ("5".into(), "0".into()));
}

// ------------------------------------------------------------ pause

#[test]
fn pause_forms() {
    // a host hook stands in for the person pressing Enter
    use std::sync::{Arc, Mutex};
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    let mut it = Interp::new();
    it.on_input = Some(Box::new(move |prompt: &str| {
        seen.lock().unwrap().push(prompt.to_string());
        String::new()
    }));
    it.run("pause()\npause\nfor i = 1 to 2\n  pause\nend for\npause(prompt=\"next? \")").unwrap();
    assert_eq!(asked.lock().unwrap().len(), 5);
    assert_eq!(asked.lock().unwrap()[4], "next? ");
    let t = std::time::Instant::now();
    it.run("pause(60 ms)").unwrap();
    assert!(t.elapsed().as_millis() >= 55);
    assert!(fails(&mut it, "pause(2)").contains("unit"));
    assert!(fails(&mut it, "pause(-1 s)").contains("zero or more"));
    it.run("t = timer()\nstart(t)\npause(t)\na = elapsed(t)\nsleep(20)\nb = elapsed(t)").unwrap();
    assert_eq!(show(&it, "a"), show(&it, "b"));
    // a script's own `pause` is its own
    it.run("pause = 3\npause").unwrap();
    assert_eq!(asked.lock().unwrap().len(), 5);
}

#[test]
fn a_single_value_reads_back_as_a_single_value() {
    let d = dir("scalar");
    for ext in ["bin", "csv"] {
        let path = p(&d, &format!("x.{ext}"));
        let it = run(&format!(
            "write_data(\"{path}\", 3.5 V)\ny = read_data(\"{path}\")\nz = y + 1 V\n\
             write_data(\"{path}\", 4 V, append=true)\nw = read_data(\"{path}\")"
        ));
        assert_eq!(show(&it, "y"), "3.5 V", "{ext}");
        assert_eq!(show(&it, "z"), "4.5 V", "{ext}");
        // two values are a list again
        assert!(show(&it, "w").starts_with('['), "{ext}: {}", show(&it, "w"));
    }
}
