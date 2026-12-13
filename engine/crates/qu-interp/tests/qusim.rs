//! `.qusim` and the `sim` module (v0.4.18).
//!
//! Same discipline as `tests/qufig.rs`: a save that reloads into something
//! merely similar is worse than none, so the round trips here compare BYTES
//! (the saved file, the exported page) and the error paths pin the message to
//! the cause. Nothing is random; every model is a fixed, tiny ODE.

use qu_interp::{Interp, Value};
use std::path::{Path, PathBuf};

fn scratch(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("qusim_{}_{}_{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn q(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn err(src: &str) -> String {
    let mut it = Interp::new();
    it.run(src).expect_err("expected an error").to_string()
}

fn num(it: &Interp, n: &str) -> f64 {
    match it.get(n) {
        Some(Value::Num(x)) => *x,
        Some(Value::Bool(b)) => *b as u8 as f64,
        other => panic!("`{n}` is {other:?}"),
    }
}

/// A decaying oscillator with every kind of control, two signals, a panel, a
/// scene of a circle and a poly. `dir` is where files go.
fn model(dir: &str) -> String {
    format!(
        "import sim
function rhs(t, y)
    return [y[1], -sim_u(\"k\") * y[0] - sim_u(\"damper\") * 0.4 * y[1] + sim_u(\"hit\")]
end function
function sigs(t, y)
    return [y[0], y[1], sim_u(\"hit\")]
end function
function scn(y)
    return ((\"circle\", 1, y[0], 0.0, 0.1), (\"poly\", 2, -1, 0, y[0], 0.5, y[0], 0))
end function
function start()
    return [sim_u(\"x0\"), 0]
end function
function build()
    s = sim_new(\"Test <&> oscillator\", rhs, [1, 0], 0.05, 4)
    s = sim_about(s, \"about \\\"text\\\" with a </script> and an apostrophe '\")
    s = sim_param(s, \"mass\", 1.5)
    s = sim_control(s, \"toggle\", \"damper\", \"Damper\", 1, 0, 1, 1)
    s = sim_control(s, \"slider\", \"k\", \"Stiffness\", 9, 1, 30, 1)
    s = sim_control(s, \"impulse\", \"hit\", \"Hit\", 5, 1, 20, 1)
    s = sim_control(s, \"start\", \"x0\", \"Start\", 1, -2, 2, 0.1)
    s = sim_bind(s, \"k\", (\"key:ArrowUp:+1\", \"key:ArrowDown:-1:spring\", \"pad:axis1:inv\", \"pointer:wheel\"))
    s = sim_bind(s, \"damper\", (\"key:d\", \"pad:button0\", \"pointer:tap\"))
    s = sim_bind(s, \"hit\", (\"key:h:+1\", \"key:g:-1\", \"pad:button1:+1\", \"pointer:tap-side\"))
    s = sim_signals(s, sigs, (\"x\", \"v\", \"hit\"), (\"x\", \"v\", \"hit\"))
    s = sim_panel(s, \"State\", (\"x\", \"v\"), ((2.0, \"limit\"),), 2)
    s = sim_panel(s, \"Hit\", (\"hit\",), (), 1)
    s = sim_scene(s, scn, [-1.5, 1.5, -0.5, 1.0], \"x\")
    s = sim_start(s, start)
    s = sim_record(s, \"damped\", (), 4)
    s = sim_record(s, \"undamped\", ((\"damper\", 0),), 4)
    return s
end function
DIR = \"{dir}\"
"
    )
}

fn read(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn assets_hold_no_double_quote() {
    // They are spliced into raw strings (r"..."), which cannot contain one.
    for (name, text) in [
        ("sim_player.js", include_str!("../stdlib/sim_player.js")),
        ("sim_player.css", include_str!("../stdlib/sim_player.css")),
        ("sim_page.html", include_str!("../stdlib/sim_page.html")),
    ] {
        assert!(!text.contains('"'), "{name} contains a double quote");
        assert!(!text.contains("\\u"), "{name} contains \\u, which a raw string still processes");
    }
}

#[test]
fn round_trip_is_byte_identical_and_reexports_the_same_page() {
    let dir = scratch("rt");
    let d = q(&dir);
    let it = run(&format!(
        "{}\ns = build()\nsim_save(s, DIR + \"/a.qusim\")\nsim_export_html(s, DIR + \"/a.html\")\n\
         s2 = sim_load(DIR + \"/a.qusim\")\nsim_save(s2, DIR + \"/b.qusim\")\nsim_export_html(s2, DIR + \"/b.html\")\n\
         s3 = sim_attach(s2, rhs, sigs, scn, start)\ns3 = sim_record(s3, \"damped\", (), 4)\ns3 = sim_record(s3, \"undamped\", ((\"damper\", 0),), 4)\n\
         sim_export_html(s3, DIR + \"/c.html\")\nsim_save(s3, DIR + \"/c.qusim\")\nok = true",
        model(&d)
    ));
    assert_eq!(num(&it, "ok"), 1.0);
    let a = read(&dir.join("a.qusim"));
    assert!(a.len() > 1000, "the file is suspiciously small: {} bytes", a.len());
    assert_eq!(a, read(&dir.join("b.qusim")), "save -> load -> save changed the file");
    assert_eq!(read(&dir.join("a.html")), read(&dir.join("b.html")), "a loaded simulation exports a different page");
    // Re-running from the same functions after a load reproduces the data exactly.
    assert_eq!(a, read(&dir.join("c.qusim")), "re-running an attached simulation changed the recorded numbers");
    assert_eq!(read(&dir.join("a.html")), read(&dir.join("c.html")));
    let html = String::from_utf8(read(&dir.join("a.html"))).unwrap();
    // Not vacuous: the page carries engine data, no model, and escapes its text.
    assert!(html.contains("\"server\":false"));
    assert!(html.contains("Test &lt;&amp;&gt; oscillator"));
    assert!(!html.contains("</script> and"), "an unescaped </script> in the about text would end the page's script");
    assert!(!html.contains("__DATA__") && !html.contains("__CSS__") && !html.contains("__JS__") && !html.contains("__TITLE__"));
    assert!(!html.contains("ode45") && !html.contains("rk4") && !html.to_lowercase().contains("runge"), "the page must not carry an integrator");
}

#[test]
fn export_is_deterministic_across_interpreters() {
    let dir = scratch("det");
    let d = q(&dir);
    for tag in ["x", "y"] {
        run(&format!("{}\ns = build()\nsim_export_html(s, DIR + \"/{tag}.html\")\nsim_save(s, DIR + \"/{tag}.qusim\")", model(&d)));
    }
    assert_eq!(read(&dir.join("x.html")), read(&dir.join("y.html")));
    assert_eq!(read(&dir.join("x.qusim")), read(&dir.join("y.qusim")));
}

#[test]
fn recorded_numbers_are_the_engines() {
    // x' = v, v' = -9 x - 0.4 v (+0): the undamped run keeps its energy, the damped run loses it.
    let it = run(&format!(
        "{}\ns = build()\nr = get(s, \"runs\")\nsd = get(r[0], \"signals\")\nsu = get(r[1], \"signals\")\n\
         e_d0 = 0.5 * sd[1][0]^2 + 0.5 * 9 * sd[0][0]^2\nn = len(sd[0])\ne_d1 = 0.5 * sd[1][n - 1]^2 + 0.5 * 9 * sd[0][n - 1]^2\n\
         e_u1 = 0.5 * su[1][n - 1]^2 + 0.5 * 9 * su[0][n - 1]^2\nx_end_u = su[0][n - 1]\nn_runs = len(r)",
        model("unused")
    ));
    assert_eq!(num(&it, "n_runs"), 2.0);
    assert_eq!(num(&it, "n"), 81.0);
    assert!((num(&it, "e_d0") - 4.5).abs() < 1e-12);
    assert!(num(&it, "e_d1") < 0.5 * num(&it, "e_d0"), "damped energy did not fall");
    assert!((num(&it, "e_u1") - 4.5).abs() < 1e-4, "undamped energy drifted: {}", num(&it, "e_u1"));
    // exact solution of the undamped run: x(4) = cos(3 * 4)
    assert!((num(&it, "x_end_u") - (12.0f64).cos()).abs() < 1e-5, "x(4) = {}", num(&it, "x_end_u"));
}

// ---- the file format: strictness ----------------------------------------------------

fn saved(dir: &Path) -> String {
    let d = q(dir);
    run(&format!("{}\nsim_save(build(), DIR + \"/f.qusim\")", model(&d)));
    String::from_utf8(read(&dir.join("f.qusim"))).unwrap()
}

fn load_err(dir: &Path, text: &str) -> String {
    std::fs::write(dir.join("g.qusim"), text).unwrap();
    err(&format!("d = load_sim(\"{}/g.qusim\")", q(dir)))
}

#[test]
fn rejects_unknown_fields_versions_and_damage() {
    let dir = scratch("strict");
    let text = saved(&dir);
    // The unmodified file loads.
    std::fs::write(dir.join("g.qusim"), &text).unwrap();
    run(&format!("d = load_sim(\"{}/g.qusim\")", q(&dir)));
    // An unknown key anywhere is an error, never silently dropped.
    let m = load_err(&dir, &text.replacen("\"about\"", "\"surprise\":1,\"about\"", 1));
    assert!(m.contains("unknown field `surprise`"), "{m}");
    let m = load_err(&dir, &text.replacen("\"step\"", "\"stepp\":1,\"step\"", 1));
    assert!(m.contains("unknown field `stepp`"), "{m}");
    let m = load_err(&dir, &text.replacen("{\"qusim\":1,", "{\"qusim\":1,\"extra\":0,", 1));
    assert!(m.contains("unexpected top-level key"), "{m}");
    // A missing field is an error too.
    let m = load_err(&dir, &text.replacen("\"title\":", "\"titel\":", 1));
    assert!(m.contains("unknown field `titel`") || m.contains("missing field"), "{m}");
    // Versions.
    let m = load_err(&dir, &text.replacen("\"qusim\":1", "\"qusim\":2", 1));
    assert!(m.contains("version 2") && m.contains("newer Qu"), "{m}");
    let m = load_err(&dir, &text.replacen("\"qusim\":1", "\"qusim\":\"one\"", 1));
    assert!(m.contains("not a whole number"), "{m}");
    let m = load_err(&dir, "{\"sim\":{}}");
    assert!(m.contains("no \"qusim\" version key"), "{m}");
    // Not JSON, not an object.
    assert!(load_err(&dir, "{\"qusim\":1,").contains("damaged"));
    assert!(load_err(&dir, "[1,2]").contains("not a .qusim file"));
    // A truncated sample array breaks the invariant the player relies on.
    let m = load_err(&dir, &text.replacen("\"n\":81", "\"n\":80", 1));
    assert!(m.contains("samples, expected 80"), "{m}");
    // A missing file names the path.
    let m = err(&format!("load_sim(\"{}/nope.qusim\")", q(&dir)));
    assert!(m.contains("could not read") && m.contains("nope.qusim"), "{m}");
}

#[test]
fn non_finite_numbers_survive() {
    // Built directly through save_sim: a NaN gap and an infinite limit.
    let dir = scratch("nf");
    let d = q(&dir);
    let src = format!(
        "function mk(v)
    d = dict()
    d = set(d, \"title\", \"t\")
    d = set(d, \"about\", \"\")
    d = set(d, \"dt\", 0.5)
    d = set(d, \"t_end\", 1.0)
    d = set(d, \"y0\", [1, 2])
    d = set(d, \"params\", set(dict(), \"p\", 1 / 0.0))
    cc = set(set(set(set(set(set(set(set(dict(), \"name\", \"c\"), \"kind\", \"slider\"), \"label\", \"c\"), \"value\", 0), \"min\", -5),\"max\", 5), \"step\", 1), \"bind\", (\"pad:axis0\",))
    d = set(d, \"controls\", (cc,))
    sg = set(set(dict(), \"name\", \"a\"), \"label\", \"a\")
    d = set(d, \"signals\", (sg,))
    lim = set(set(dict(), \"y\", -1 / 0.0), \"label\", \"floor\")
    pn = set(set(set(set(dict(), \"title\", \"p\"), \"signals\", (\"a\",)), \"limits\", (lim,)), \"dec\", 1)
    d = set(d, \"panels\", (pn,))
    sc = set(set(set(dict(), \"view\", [0, 1, 0, 1]), \"follow\", \"\"), \"shapes\", ())
    d = set(d, \"scene\", sc)
    rn = set(set(set(set(dict(), \"name\", \"r\"), \"n\", 3), \"signals\", (v,)), \"coords\", ())
    d = set(d, \"runs\", (rn,))
    d = set(d, \"source\", \"\")
    return d
end function
save_sim(\"{d}/n.qusim\", mk([1.5, nan, -1 / 0.0]))
back = load_sim(\"{d}/n.qusim\")
runs = get(back, \"runs\")
sig = get(runs[0], \"signals\")[0]
a0 = sig[0]
a1_nan = isnan(sig[1])
a2 = sig[2]
p = get(get(back, \"params\"), \"p\")
lim_y = get(get(get(back, \"panels\")[0], \"limits\")[0], \"y\")
save_sim(\"{d}/n2.qusim\", back)
"
    );
    let it = run(&src);
    assert_eq!(num(&it, "a0"), 1.5);
    assert_eq!(num(&it, "a1_nan"), 1.0);
    assert_eq!(num(&it, "a2"), f64::NEG_INFINITY);
    assert_eq!(num(&it, "p"), f64::INFINITY);
    assert_eq!(num(&it, "lim_y"), f64::NEG_INFINITY);
    let text = String::from_utf8(read(&dir.join("n.qusim"))).unwrap();
    assert!(text.contains("\"NaN\"") && text.contains("\"-inf\"") && text.contains("\"inf\""), "{text}");
    assert_eq!(read(&dir.join("n.qusim")), read(&dir.join("n2.qusim")), "NaN/inf round trip is not stable");
}

#[test]
fn save_refuses_inconsistent_simulations_and_writes_nothing() {
    let dir = scratch("bad");
    let d = q(&dir);
    let base = model(&d);
    let cases: &[(&str, &str)] = &[
        // a panel that names a signal nobody declared
        ("s = set(s, \"panels\", append(get(s, \"panels\"), set(set(set(set(dict(), \"title\", \"z\"), \"signals\", (\"ghost\",)), \"limits\", ()), \"dec\", 1)))", "names signal `ghost`"),
        // a control of an unknown kind
        ("s = set(s, \"controls\", append(get(s, \"controls\"), set(set(set(set(set(set(set(set(dict(), \"name\", \"z\"), \"kind\", \"knob\"), \"label\", \"z\"), \"value\", 0), \"min\", 0), \"max\", 1), \"step\", 1), \"bind\", ())))", "unknown kind `knob`"),
        // a slider whose value is outside its range
        ("c0 = get(s, \"controls\")\nc1 = set(c0[1], \"value\", 99)\ns = set(s, \"controls\", (c0[0], c1, c0[2], c0[3]))", "outside"),
        // a scene that follows a signal that does not exist
        ("s = set(s, \"scene\", set(get(s, \"scene\"), \"follow\", \"nope\"))", "follows signal `nope`"),
        // a non-positive step
        ("s = set(s, \"dt\", -1)", "dt must be a positive"),
        // two runs with one name
        ("r = get(s, \"runs\")\ns = set(s, \"runs\", (r[0], r[0]))", "two runs are called"),
        // a function in the saved data
        ("s = set(s, \"title\", rhs)", "cannot be saved"),
    ];
    for (i, (edit, want)) in cases.iter().enumerate() {
        let path = format!("{d}/bad{i}.qusim");
        let m = err(&format!("{base}\ns = build()\n{edit}\nsave_sim(\"{path}\", sim_data(s))"));
        assert!(m.contains(want), "case {i}: wanted `{want}` in: {m}");
        assert!(!Path::new(&path).exists(), "case {i}: a failed save left a file behind");
    }
    // Shape arity is checked when the shapes are declared by the scene function.
    let m = err(&format!("{base}\ns = build()\nd = sim_data(s)\nsc = get(d, \"scene\")\nsh = get(sc, \"shapes\")\nsh2 = (set(sh[0], \"coords\", 2), sh[1])\nd = set(d, \"scene\", set(sc, \"shapes\", sh2))\nsave_sim(\"{d}/arity.qusim\", d)"));
    assert!(m.contains("`circle` takes 3 coordinates"), "{m}");
}

#[test]
fn binding_grammar_accepts_and_rejects() {
    use qu_interp::qusim::check_binding as ok;
    let good: &[(&str, &str)] = &[
        ("toggle", "key:c"), ("toggle", "key:Space"), ("toggle", "pad:button0"), ("toggle", "pointer:tap"),
        ("impulse", "key:ArrowLeft:-1"), ("impulse", "key:ArrowRight:+1"), ("impulse", "pad:button14:-1"), ("impulse", "pointer:tap-side"),
        ("slider", "key:ArrowUp:+1"), ("slider", "key:ArrowDown:-1:spring"), ("slider", "pad:axis0"), ("slider", "pad:axis3:inv"),
        ("slider", "pointer:drag-x"), ("slider", "pointer:drag-y:inv:spring"), ("slider", "pointer:wheel"), ("slider", "pointer:wheel:inv"),
    ];
    for (k, b) in good {
        ok(k, b).unwrap_or_else(|e| panic!("`{b}` on a {k} should be accepted: {e}"));
    }
    let bad: &[(&str, &str, &str)] = &[
        ("start", "key:a:+1", "cannot be bound"),
        ("toggle", "key:c:+1", "takes no modifier"),
        ("impulse", "key:a", "exactly +1 or -1"),
        ("impulse", "key:a:+1:spring", "exactly +1 or -1"),
        ("slider", "key:a", "needs +1 or -1"),
        ("slider", "pad:axis", "expected axis<N>"),
        ("slider", "pad:axis0:spring", "takes only :inv"),
        ("toggle", "pad:axis0", "expected axis<N>"),
        ("impulse", "pad:button1", "wrong modifiers"),
        ("slider", "pointer:tap", "expected tap"),
        ("toggle", "pointer:drag-x", "expected tap"),
        ("slider", "pointer:wheel:spring", "expected tap"),
        ("slider", "mouse:left", "unknown device"),
        ("slider", "key:a:+2", "unknown modifier"),
        ("slider", "key", "not device:input"),
        ("slider", "key:a:+1:spring:x", "not device:input"),
    ];
    for (k, b, want) in bad {
        match ok(k, b) {
            Err(m) => assert!(m.contains(want), "`{b}` on a {k}: wanted `{want}` in `{m}`"),
            Ok(()) => panic!("`{b}` on a {k} was accepted"),
        }
    }
    // Through the file: an unbindable control fails the save and names the control.
    let dir = scratch("bind");
    let d = q(&dir);
    let m = err(&format!("{}\ns = build()\ns = sim_bind(s, \"x0\", (\"key:a:+1\",))\nsim_save(s, DIR + \"/b.qusim\")", model(&d)));
    assert!(m.contains("control `x0`") && m.contains("cannot be bound"), "{m}");
    let m = err(&format!("{}\ns = build()\ns = sim_bind(s, \"nope\", (\"key:a\",))", model(&d)));
    assert!(m.contains("no control called `nope`"), "{m}");
    // The bindings are in the page and survive the file.
    run(&format!("{}\ns = build()\nsim_export_html(s, DIR + \"/p.html\")\nsim_save(s, DIR + \"/p.qusim\")\ns2 = sim_load(DIR + \"/p.qusim\")\nsim_export_html(s2, DIR + \"/p2.html\")", model(&d)));
    let html = String::from_utf8(read(&dir.join("p.html"))).unwrap();
    assert!(html.contains("\"bind\":[\"key:ArrowUp:+1\",\"key:ArrowDown:-1:spring\",\"pad:axis1:inv\",\"pointer:wheel\"]"), "bindings missing from the page");
    assert_eq!(read(&dir.join("p.html")), read(&dir.join("p2.html")));
}

#[test]
fn module_errors_name_the_cause() {
    let base = "import sim\nfunction rhs(t, y)\n    return [y[1], -y[0]]\nend function\nfunction sg(t, y)\n    return [y[0], 1 / 0.0]\nend function\n";
    let m = err(&format!("{base}s = sim_new(\"t\", rhs, [1, 0], 0.1, 1)\ns = sim_control(s, \"knob\", \"a\", \"A\", 0, 0, 1, 1)"));
    assert!(m.contains("kind must be"), "{m}");
    let m = err(&format!("{base}s = sim_new(\"t\", rhs, [1, 0], 0.1, 1)\ns = sim_control(s, \"toggle\", \"a\", \"A\", 0, 0, 1, 1)\ns = sim_control(s, \"toggle\", \"a\", \"A\", 0, 0, 1, 1)"));
    assert!(m.contains("already a control called `a`"), "{m}");
    let m = err(&format!("{base}s = sim_new(\"t\", rhs, [1, 0], 0, 1)"));
    assert!(m.contains("dt must be positive"), "{m}");
    let m = err(&format!("{base}s = sim_new(\"t\", rhs, [1, 0], 0.1, 1)\ns = sim_record(s, \"r\", (), 1)"));
    assert!(m.contains("declare signals first"), "{m}");
    let m = err(&format!("{base}s = sim_new(\"t\", rhs, [1, 0], 0.1, 1)\ns = sim_signals(s, sg, (\"a\", \"b\"), (\"a\", \"b\"))\ns = sim_panel(s, \"p\", (\"a\",), (), 1)\ns = sim_record(s, \"r\", ((\"zzz\", 1),), 1)"));
    assert!(m.contains("no control called `zzz`"), "{m}");
    let m = err(&format!("{base}s = sim_new(\"t\", rhs, [1, 0], 0.1, 1)\ns = sim_signals(s, sg, (\"a\", \"b\"), (\"a\", \"b\"))\ns = sim_panel(s, \"p\", (\"a\",), (), 1)\nsim_export_html(s, \"never.html\")"));
    assert!(m.contains("no recorded run"), "{m}");
    // A signal that is infinite cannot be drawn: the export says which one.
    let m = err(&format!("{base}s = sim_new(\"t\", rhs, [1, 0], 0.1, 1)\ns = sim_signals(s, sg, (\"a\", \"b\"), (\"a\", \"b\"))\ns = sim_panel(s, \"p\", (\"a\",), (), 1)\ns = sim_record(s, \"r\", (), 1)\nsim_export_html(s, \"never.html\")"));
    assert!(m.contains("signal \"b\"") && m.contains("NaN or infinity"), "{m}");
    let m = err(&format!("{base}x = sim_u(\"nothing\")"));
    assert!(m.contains("no control called `nothing`"), "{m}");
    let m = err("import nosuchmodule");
    assert!(m.contains("nosuchmodule"), "{m}");
}

// ---- the live server: the page only draws what the engine sends -------------------------

fn http_get(port: u16, path: &str) -> String {
    use std::io::{Read, Write};
    let mut last = None;
    for _ in 0..100 {
        match std::net::TcpStream::connect(("127.0.0.1", port)) {
            Ok(mut s) => {
                s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes()).unwrap();
                let mut out = String::new();
                s.read_to_string(&mut out).unwrap();
                return out;
            }
            Err(e) => {
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    }
    panic!("could not connect to the sim server: {last:?}");
}

#[test]
fn live_server_steps_the_same_model_as_the_recorded_run() {
    let dir = scratch("live");
    let d = q(&dir);
    let port = 41000 + (std::process::id() % 2000) as u16;
    let src = format!("{}\ns = build()\nsim_serve(s, {port}, 4)\n", model(&d));
    let th = std::thread::spawn(move || {
        let mut it = Interp::new();
        it.run(&src).map(|_| ()).map_err(|e| e.to_string())
    });
    // Page: served, flagged as live, no model in it.
    let page = http_get(port, "/");
    assert!(page.starts_with("HTTP/1.1 200 OK"), "{}", &page[..60.min(page.len())]);
    assert!(page.contains("\"server\":true"));
    // Reset with the defaults (damper 1, k 9, hit 5, x0 1) and take 40 steps in two requests.
    let a = http_get(port, "/step?n=20&reset=1&c=1,9,5,1");
    let b = http_get(port, "/step?n=20&reset=0&c=1,9,5,1");
    // A hit: 0.05 s of +5 N.
    let h = http_get(port, "/step?n=4&reset=0&c=1,9,5,1&imp=2:5");
    th.join().unwrap().unwrap();
    let rows = |resp: &str| -> Vec<Vec<f64>> {
        let body = resp.split("\r\n\r\n").nth(1).expect("no body");
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_else(|e| panic!("bad JSON {e}: {body}"));
        v["s"].as_array().unwrap().iter().map(|r| r.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()).collect()
    };
    let (ra, rb, rh) = (rows(&a), rows(&b), rows(&h));
    assert_eq!((ra.len(), rb.len(), rh.len()), (20, 20, 4));
    // 3 signals + 7 scene coordinates (circle 3 + poly 6 = 9)
    assert_eq!(ra[0].len(), 3 + 9);
    // Same numbers as the recorded run (to the 6 digits the wire carries).
    let it = run(&format!("{}\ns = build()\nsd = get(get(s, \"runs\")[0], \"signals\")\nxs = sd[0]\nvs = sd[1]", model("unused")));
    let Some(Value::Vec(xs)) = it.get("xs") else { panic!("xs") };
    let all: Vec<&Vec<f64>> = ra.iter().chain(rb.iter()).collect();
    for (i, row) in all.iter().enumerate() {
        let want = xs[i + 1];
        assert!((row[0] - want).abs() < 2e-6 + 1e-5 * want.abs(), "sample {}: live x {} vs recorded {}", i + 1, row[0], want);
    }
    // The hit shows up in the hit signal for the first 0.05 s = one sample per 0.05, i.e. the first sample only.
    assert!((rh[0][2] - 5.0).abs() < 1e-9, "hit signal {:?}", rh[0]);
    assert!(rh[3][2].abs() < 1e-9, "hit should have ended: {:?}", rh[3]);
}
