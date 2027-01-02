//! What the last review of v0.4.54 found.

use qu_interp::{display_value, Interp, Value};

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("{e}\n{src}"));
    it
}

fn said(it: &Interp, name: &str) -> String {
    display_value(it.get(name).unwrap_or_else(|| panic!("{name} is not set")))
}

fn numbers(it: &Interp, name: &str) -> Vec<f64> {
    match it.get(name) {
        Some(Value::Vec(v)) => v.to_vec(),
        other => panic!("{name} is {other:?}"),
    }
}

/// A new folder for one test, with `/` in its name.
fn folder(name: &str) -> String {
    let p = std::env::temp_dir().join(format!("qu_review_{}_{name}", std::process::id()));
    std::fs::create_dir_all(&p).unwrap();
    p.display().to_string().replace('\\', "/")
}

/// The `x` of the first and the last point of the first curve, in the SVG.
fn curve_ends(svg: &str) -> ((f64, f64), (f64, f64)) {
    let at = svg.find("<polyline").expect("a curve");
    let points = svg[at..].split("points=\"").nth(1).unwrap().split('"').next().unwrap();
    let p: Vec<(f64, f64)> = points
        .split_whitespace()
        .map(|t| t.split_once(',').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())).unwrap())
        .collect();
    (p[0], *p.last().unwrap())
}

#[test]
fn glob_takes_a_folder_and_a_pattern() {
    let d = folder("glob");
    for f in ["a.txt", "b.csv", "c.csv"] {
        std::fs::write(format!("{d}/{f}"), "x").unwrap();
    }
    let it = run(&format!("n = length(glob(\"{d}\", \"*.csv\"))\nm = length(glob(\"{d}/*.csv\"))\nall = length(glob(\"{d}\"))"));
    assert_eq!((said(&it, "n"), said(&it, "m"), said(&it, "all")), ("2".into(), "2".into(), "3".into()));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn lime_explain_passes_over_missing_values() {
    let it = run("X = randn(300, 3, seed=1)\ny = X[:, 0] * 2 - X[:, 1]\nX[3, 2] = nan\nX[7, 0] = nan\n\
                  m = gradient_boosting_model(X, y)\na = lime_explain(m, X, 0, seed=1).weights\nb = lime_explain(m, X, 7, seed=1).weights");
    for name in ["a", "b"] {
        let w = numbers(&it, name);
        assert!(w[0] > 1.0 && w[1] < -0.5 && w[2].abs() < 0.3, "{name}: {w:?}");
    }
}

#[test]
fn limits_the_other_way_round_turn_the_axis() {
    let d = folder("turned");
    let draw = |limits: &str| {
        run(&format!("plot([1, 2, 3], [1, 2, 4])\n{limits}\nsavefig(\"{d}/a.svg\")"));
        std::fs::read_to_string(format!("{d}/a.svg")).unwrap()
    };
    let ((x0, y0), (x1, y1)) = curve_ends(&draw("xlim(0, 4)\nylim(0, 5)"));
    assert!(x0 < x1 && y0 > y1);
    let svg = draw("xlim(4, 0)\nylim(5, 0)");
    let ((a0, b0), (a1, b1)) = curve_ends(&svg);
    assert!(a0 > a1 && b0 < b1, "the curve runs the other way");
    // mirrored inside the same frame
    assert!(((x0 + a0) - (x1 + a1)).abs() < 0.1 && ((y0 + b0) - (y1 + b1)).abs() < 0.1);
    // with its ticks, the larger number on the left: those of the x axis
    // stand on one line, the lowest
    let texts: Vec<(f64, f64, f64)> = svg
        .split("<text ")
        .skip(1)
        .filter_map(|t| {
            let of = |key: &str| t.split(key).nth(1)?.split('"').next()?.parse::<f64>().ok();
            Some((of("x=\"")?, of("y=\"")?, t.split('>').nth(1)?.split('<').next()?.parse().ok()?))
        })
        .collect();
    let low = texts.iter().fold(0.0_f64, |m, t| m.max(t.1));
    let ticks: Vec<(f64, f64)> = texts.iter().filter(|t| t.1 == low).map(|t| (t.0, t.2)).collect();
    assert!(ticks.len() > 2, "{texts:?}");
    assert!(ticks.iter().all(|a| ticks.iter().all(|b| (a.0 < b.0) == (a.1 > b.1))), "{ticks:?}");
    // bars, a logarithmic axis and a break
    for more in ["bar([1, 2, 3], [3, 1, 2])\nxlim(4, 0)", "loglog([1, 10, 100], [1, 2, 3])\nxlim(100, 1)", "xbreak(1.4, 1.6)\nxlim(4, 0)", "axis equal\nxlim(4, 0)"] {
        let svg = draw(more);
        assert!(!svg.contains("width=\"-") && !svg.contains("NaN"), "{more}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn limits_that_are_no_range_are_told() {
    for call in ["xlim(3, 3)", "ylim(0, nan)", "xlim(0, inf)"] {
        let it = run(&format!("plot([1, 2, 3], [1, 2, 4])\n{call}"));
        assert!(it.out.contains("is not a range, so the axis follows the data"), "{call}: {}", it.out);
    }
}

#[test]
fn a_font_that_qu_does_not_carry_keeps_its_letters_in_a_pdf() {
    let d = folder("fonts");
    for (family, fonts) in [("times", ["/BaseFont /Helvetica ", "/F3 "]), ("inter", ["+Inter", "/F3 "])] {
        run(&format!("plot([1, 2], [1, 2])\nfontfamily(\"{family}\")\nxlabel(\"ω (rad/s)\")\nsavefig(\"{d}/a.pdf\")"));
        let pdf = std::fs::read(format!("{d}/a.pdf")).unwrap();
        let pdf = String::from_utf8_lossy(&pdf);
        let names = pdf.split("/Font <<").nth(1).unwrap().split(">>").next().unwrap();
        for slot in ["/F1 ", "/F2 ", "/F3 "] {
            assert_eq!(names.matches(slot).count(), 1, "{family}: {names}");
        }
        assert!(fonts.iter().all(|f| pdf.contains(f) || pdf.contains(&f.replace('+', "/BaseFont /"))), "{family}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_page_colour_that_lets_through_does_so_in_tikz() {
    let d = folder("page");
    run(&format!("plot([1, 2], [1, 2])\nfigure_background(\"#11223380\")\nsavefig(\"{d}/a.tikz\")"));
    let t = std::fs::read_to_string(format!("{d}/a.tikz")).unwrap();
    let first = t.lines().find(|l| l.contains("rectangle")).unwrap();
    assert!(first.contains("opacity=0.50"), "{first}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_import_in_a_sandbox_makes_no_folder() {
    let name = format!("qu_imports_{}", std::process::id());
    let mut it = Interp::new();
    it.set_sandboxed(true);
    it.set_script_path(std::path::Path::new(&format!("{name}.qu")));
    for folder in ["settings", "cache"] {
        assert!(it.run(&format!("import \"{folder}:/x.qu\"")).is_err());
        it.run(&format!("p = path_absolute(\"{folder}:/\")")).unwrap();
        let p = said(&it, "p");
        assert!(p.contains(&name) && !std::path::Path::new(&p).exists(), "{p}");
    }
}

#[test]
fn an_error_in_xml_says_what_is_wrong() {
    for (xml, what) in [("<a><b></a>", "expected `</b>`"), ("<a", "tag not closed"), ("<a x=1/>", "must be enclosed"), ("<a>&#xZZ;</a>", "invalid digit")] {
        let err = Interp::new().run(&format!("parse_xml({xml:?})")).unwrap_err().to_string();
        assert!(err.contains(what), "{xml}: {err}");
    }
}

/// What `src` says when it is an error.
fn refused(src: &str) -> String {
    match Interp::new().run(src) {
        Ok(_) => panic!("no error: {src}"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn a_name_no_variable_can_have_is_an_ordinary_error() {
    for call in ["setenv(\"A=B\", \"1\")", "setenv(\"\", \"1\")", "setenv(\"QU_T\", chr(0))", "unsetenv(\"\")", "unsetenv(\"A=B\")"] {
        assert!(refused(call).contains("setenv: "), "{call}");
    }
}

#[test]
fn texts_are_compared_and_changed_as_described() {
    let it = run(r#"
a = casefold("STRASSE") == casefold("straße") && casefold("ẞ") == "ss" && casefold("ΟΔΟΣ") == casefold("οδος") && casefold("ﬁn") == "fin"
b = similar("a", "b", metric="dice") + similar("", "a", metric="dice")
c = similar("a", "a", "dice")
d = indent("x", with=2) + "|" + indent("x", 2) + "|" + indent("x", with="> ")
h = indent("a\r\n\r\nb\n", 1) == " a\r\n\r\n b\n" && dedent("  a\r\n  b\r\n") == "a\r\nb\r\n"
g = strip_ansi("{chr(27)}(Bx{chr(27)}[31my{chr(27)}7z")
"#);
    assert_eq!(said(&it, "a"), "true");
    assert_eq!((said(&it, "b"), said(&it, "c")), ("0".into(), "1".into()));
    assert_eq!(said(&it, "d"), "  x|  x|> x");
    assert_eq!((said(&it, "g"), said(&it, "h")), ("xyz".into(), "true".into()));
    for pad in ["inf", "nan", "1.5", "true", "2, with=3"] {
        assert!(refused(&format!("indent(\"x\", {pad})")).contains("indent: the prefix"), "{pad}");
    }
}

#[test]
fn line_ends_of_windows_stay() {
    let it = run(r#"
w = "a\r\nb\r\nc"
out = [line_set(w, 1, "z"), line_insert(w, 4, "d"), line_insert(w, 1, "x\ny"), line_delete(w, 1), line_range(w, 1, 2), line_at(w, 1), line_set("a\r\nb\n", 1, "z")]
n = "a\nb\n"
same = line_set(n, 2, "c") + line_insert(n, 3, "c") + line_at(n, 2)
at = pos_of(w, 2, 1)
"#);
    let Some(Value::List(out)) = it.get("out") else { panic!("a list") };
    let out: Vec<String> = out.iter().map(display_value).collect();
    assert_eq!(out, ["z\r\nb\r\nc", "a\r\nb\r\nc\r\nd", "x\r\ny\r\na\r\nb\r\nc", "b\r\nc", "a\r\nb", "a", "z\r\nb\n"]);
    assert_eq!(said(&it, "same"), "a\nc\na\nb\nc\nb");
    assert_eq!(said(&it, "at"), "3");
}

#[test]
fn edits_that_only_delete_need_no_text() {
    let it = run("a = apply_edits(\"hello world\", [[0, 6]])\nb = apply_edits(\"hello world\", [[0, 1], [4, 2]])\nc = apply_edits(\"abc\", []) + apply_edits(\"hello world\", [0, 1; 4, 2])");
    assert_eq!((said(&it, "a"), said(&it, "b"), said(&it, "c")), ("world".into(), "ellworld".into(), "abcellworld".into()));
}

#[test]
fn json_keeps_its_order_and_its_gaps() {
    let it = run("a = json_delete(r\"\"\"{\"c\":1,\"a\":2,\"b\":3,\"d\":4}\"\"\", \"c\")\nb = json_set(\"{{}}\", \"m\", [1, nan, inf])");
    assert_eq!(said(&it, "a"), r#"{"a":2,"b":3,"d":4}"#);
    assert_eq!(said(&it, "b"), r#"{"m":[1.0,null,null]}"#);
}

#[test]
fn scores_refuse_missing_values() {
    for call in ["roc_auc([0, 1, 0, 1], [nan, 0.5, 0.2, 0.9])", "accuracy([0, 1], [nan, 0.7])", "conformal([nan, 1, 2], level=0.5)"] {
        assert!(refused(call).contains("missing value (nan) at 0"), "{call}");
    }
    assert!(refused("brier([0.5], [0.5])").contains("must be 0 or 1"));
    for call in ["circuit_impedance(\"R\", [nan], [3])", "circuit_impedance(\"C\", [inf], [1e-6])", "impedance(circuit(\"R\", [3]), [1, nan])"] {
        assert!(refused(call).contains("is not a positive number"), "{call}");
    }
    // nine points are enough for 0.9, as the rule k = ceil((n + 1) level) says
    assert!(refused("conformal([1, -2, -3, 4, 0.5, 2.5, 1.5, -3.5], level=0.9, assume_exchangeable=true)").contains("at least 9 "));
    run("q = conformal([1, -2, -3, 4, 0.5, 2.5, 1.5, -3.5, 2], level=0.9, assume_exchangeable=true)");
}

#[test]
fn an_option_given_by_place_counts_and_one_too_many_is_an_error() {
    let it = run(r#"
a = hexdump([1, 2, 3, 4], 2) == hexdump([1, 2, 3, 4], width=2)
b = pad_bytes([1], 3, 9, "left")
c = find_hex([1, 2, 1, 2], "01", 1)
d = accuracy([0, 1], [0.2, 0.7], 0.9)
g = residual_acf(1 to 10, 2) == residual_acf(1 to 10, lag=2)
h = bootstrap_ci(1 to 9, [1, 2, 3, 4, 5, 6, 7, 8, 10], "mae", 0.9).level
"#);
    assert_eq!(numbers(&it, "b"), [9.0, 9.0, 1.0]);
    let all: Vec<String> = ["a", "c", "d", "g", "h"].iter().map(|n| said(&it, n)).collect();
    assert_eq!(all, ["true", "2", "0.5", "true", "0.9"]);
    assert!(refused("pad_bytes([1, 2], 1, side=\"top\")").contains("is not a side"));
    assert!(refused("hexdump([1], 2, 3, 4)").contains("takes at most 3 arguments, found 4"));
    assert!(refused("get_bit([1], 2, 3)").contains("takes at most 2 arguments"));
    assert!(refused("hexdump([1], 2, width=3)").contains("given twice"));
    assert!(refused("residual_acf(1 to 10, 2, lag=3)").contains("given twice"));
}

#[test]
fn a_wrong_unit_or_none_is_told() {
    let told = refused("s = signal(1 to 10, 100)\nn = time_to_sample(s, 20 mV)");
    assert!(told.contains("needs a time, found a value in V"), "{told}");
    let it = run("s = signal(1 to 10, 100)\na = time_to_sample(s, 20 ms)\nb = time_to_sample(s, time=20 ms)\nc = time_to_sample(s, 0.02)");
    assert_eq!((said(&it, "a"), said(&it, "b"), said(&it, "c")), ("2".into(), "2".into(), "2".into()));
    let blob = "img = zeros(8, 8)\nimg[1 to 2, 1 to 2] = 1\nlab = label_blobs(threshold(image_from_matrix(img), 0.5))\n";
    assert!(refused(&format!("{blob}r = image_regions(lab, pixel_size=0.5)")).contains("unit="));
    let it = run(&format!("{blob}r = image_regions(lab, 0.5, \"um\").area_um2"));
    assert_eq!(said(&it, "r"), "[1]");
}

#[test]
fn exit_takes_its_code_by_name() {
    let mut it = Interp::new();
    assert!(it.run("exit(code=4)").is_err());
    assert_eq!(it.exit_code, Some(4));
}

#[cfg(windows)]
#[test]
fn a_linked_folder_is_known_as_one() {
    let d = folder("links");
    std::fs::create_dir_all(format!("{d}/real")).unwrap();
    let (link, real) = (format!("{d}/link").replace('/', "\\"), format!("{d}/real").replace('/', "\\"));
    let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J", &link, &real]).output().unwrap();
    assert!(made.status.success());
    let it = run(&format!("a = file_info(\"{d}/link\")\nb = file_info(\"{d}/real\")\nx = a.is_symlink && a.is_dir && not b.is_symlink"));
    assert_eq!(said(&it, "x"), "true");
    std::fs::remove_dir(&link).unwrap();
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_table_of_functions_has_every_name() {
    let it = run("t = builtins(docs=true).name\nn = 0\nfor b in builtins()\n  if not contains(t, b)\n    n += 1\n  end\nend");
    assert_eq!(said(&it, "n"), "0");
}

#[test]
fn glob_has_the_options_of_list_files() {
    let d = folder("glob_options");
    std::fs::create_dir_all(format!("{d}/sub")).unwrap();
    for (name, text) in [("a.txt", "needle"), ("b.txt", "hay"), ("sub/c.txt", "needle")] {
        std::fs::write(format!("{d}/{name}"), text).unwrap();
    }
    let it = run(&format!(
        "a = length(glob(\"{d}\", contains=\"needle\"))\nb = length(glob(\"{d}\", contains=\"needle\", recursive=true))\n\
         c = length(glob(\"{d}/*.txt\", size=\"<5\"))\nd = length(glob(\"{d}\", filter=\"b*\"))"
    ));
    for (name, n) in [("a", "1"), ("b", "2"), ("c", "1"), ("d", "1")] {
        assert_eq!(said(&it, name), n, "{name}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_inset_runs_the_way_its_panel_does() {
    let d = folder("inset");
    // the two points in the inset, which has the smaller circles
    let points = |limits: &str| -> Vec<(f64, f64)> {
        run(&format!("plot([1, 2, 3, 4], [1, 2, 3, 4], \"o\")\n{limits}\nzoom_inset(1.5, 3.2, 1.5, 3.2)\nsavefig(\"{d}/a.svg\")"));
        let svg = std::fs::read_to_string(format!("{d}/a.svg")).unwrap();
        let all: Vec<(f64, f64, f64)> = svg
            .split("<circle ")
            .skip(1)
            .map(|c| {
                let of = |key: &str| c.split(key).nth(1).unwrap().split('"').next().unwrap().parse::<f64>().unwrap();
                (of("cx=\""), of("cy=\""), of(" r=\""))
            })
            .collect();
        let least = all.iter().fold(f64::INFINITY, |m, c| m.min(c.2));
        all.iter().filter(|c| c.2 == least).map(|c| (c.0, c.1)).collect()
    };
    for (limits, right, up) in [("xlim(0, 5)\nylim(0, 5)", true, true), ("xlim(5, 0)\nylim(0, 5)", false, true), ("xlim(0, 5)\nylim(5, 0)", true, false)] {
        let p = points(limits);
        assert_eq!(p.len(), 2, "{limits}: {p:?}");
        assert_eq!((p[1].0 > p[0].0, p[1].1 < p[0].1), (right, up), "{limits}: {p:?}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn lime_explain_of_a_model_that_has_no_answer_for_a_gap() {
    let it = run("X = randn(200, 3, seed=1)\nm = ols_model(X, X[:, 0] * 2 - X[:, 1] + 1)\n\
                  a = lime_explain(m, X, [nan, 1.0, 0.5], seed=1)\np = a.prediction\nw = a.weights\n\
                  q = predict(m, [[mean(X[:, 0]), 1.0, 0.5]])[0]\nsame = abs(p - q) < 1e-9");
    assert_eq!(said(&it, "same"), "true", "{} {}", said(&it, "p"), said(&it, "q"));
    let w = numbers(&it, "w");
    assert!(w[0] > 1.0 && w[1] < -0.5, "{w:?}");
}

const BLOB: &str = "m = zeros(20, 20)\nm[2:9, 3:12] = 255\nb = bwlabel(image_from_matrix(m))\n";

#[test]
fn a_pixel_size_may_carry_its_unit() {
    let it = run(&format!(
        "{BLOB}plain = image_regions(b, pixel_size=0.5, unit=\"um\")\na = image_regions(b, pixel_size=0.5 um, unit=\"um\")\n\
         c = image_regions(b, pixel_size=500 nm, unit=\"um\")\narea = image_regions(b, pixel_size=0.5 um, unit=\"mm\").area_mm2[0]"
    ));
    for name in ["a", "c"] {
        assert_eq!(said(&it, name), said(&it, "plain"), "{name}");
    }
    assert!((said(&it, "area").parse::<f64>().unwrap() - 2e-5).abs() < 1e-12);
    for (call, what) in [
        ("image_regions(b, pixel_size=0.5 um)", "needs the unit to measure in"),
        ("image_regions(b, pixel_size=2 V, unit=\"um\")", "`pixel_size` is a length, found a value in V"),
        ("image_regions(b, pixel_size=2 um, unit=\"parsec\")", "not a unit of length"),
        ("image_regions(b, pixel_size=2 um, unit=\"px\")", "not a unit of length"),
    ] {
        let err = refused(&format!("{BLOB}{call}"));
        assert!(err.contains(what), "{call}: {err}");
    }
}

#[test]
fn a_scale_bar_takes_lengths_with_units() {
    let bar = |args: &str| -> Result<Vec<u8>, String> {
        let mut it = Interp::new();
        it.run(&format!("b = draw_scale_bar(image_new(200, 60), {args}, color=\"white\")")).map_err(|e| e.to_string())?;
        match it.get("b") {
            Some(Value::Image(i)) => Ok(i.pixels.clone()),
            other => panic!("{other:?}"),
        }
    };
    let plain = bar("10, pixel_size=0.25, unit=\"um\"").unwrap();
    assert!(plain.iter().filter(|v| **v > 0).count() > 40 * 4 * 3, "four pixels high, and a label");
    for same in ["10 um, pixel_size=0.25 um", "10 um, pixel_size=250 nm", "0.01 mm, pixel_size=0.25 um, unit=\"um\""] {
        assert!(bar(same).unwrap() == plain, "{same}");
    }
    // without its label a bar needs no unit
    assert!(bar("10, pixel_size=0.25, label=false").is_ok());
    for (args, what) in [
        ("10 um", "both need their unit"),
        ("10, pixel_size=1 um", "both need their unit"),
        ("10, pixel_size=0.25", "needs the unit that it is in"),
        ("10 V, pixel_size=1 um", "the length is a length, found a value in V"),
    ] {
        let err = bar(args).unwrap_err();
        assert!(err.contains(what), "{args}: {err}");
    }
}

#[test]
fn folds_and_splits_say_what_they_cannot_take() {
    let it = run("a = to_json(kfold(6, 2, 5, [1,1,2,2,3,3])) == to_json(kfold(6, k=2, group=[1,1,2,2,3,3], seed=5))\nb = length(kfold(10))");
    assert_eq!((said(&it, "a"), said(&it, "b")), ("true".into(), "5".into()));
    for (call, what) in [
        ("kfold(6, 2.5)", "must be a whole number"),
        ("kfold(6, \"a\")", "must be a whole number"),
        ("kfold(6, nan)", "must be a whole number"),
        ("kfold(6, 2, [1,1,2,2,3,3])", "`seed` must be a number"),
        ("kfold(4, 2, group=[1, 2, nan, 3])", "missing value"),
        ("split_time(10, 3, 4)", "at most 2 arguments"),
        ("to_json({a = 1}, 2)", "at most 1 argument"),
        ("indent(\"x\", 20000)", "at most 10000 spaces"),
        ("exit(cod=4)", "unknown keyword argument `cod=`"),
    ] {
        let err = refused(call);
        assert!(err.contains(what), "{call}: {err}");
    }
}

#[test]
fn letters_that_helvetica_lacks_are_in_the_pdf_and_can_be_read_back() {
    let d = folder("letters");
    run(&format!("plot([1, 2], [1, 2])\nfontfamily(\"times\")\nxlabel(\"łąka Ж ω\")\nsavefig(\"{d}/a.pdf\")"));
    let pdf = std::fs::read(format!("{d}/a.pdf")).unwrap();
    let pdf = String::from_utf8_lossy(&pdf);
    // the table of each symbol face names its characters
    assert!(pdf.contains("/ToUnicode ") && pdf.contains("beginbfchar"));
    for c in ['ł', 'ą', 'Ж', 'ω'] {
        assert!(pdf.contains(&format!("> <{:04X}>\n", c as u32)), "{c}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_unit_may_be_written_with_its_sign() {
    let it = run("a = 0.5 µm == 0.5 um && 20 μs == 20 us && 4.7 kΩ == 4.7 kOhm && 3 \u{2126} == 3 Ohm && 5µ == 5u\n\
                  b = 90° == 90 deg && 25 °C == 25 degC && 77°F == 77 degF\n\
                  c = 5 um in µm\nd = 25 °C in °F\ne = (2 µm) * 3\nunit µx = 3\nf = 2 µx\nunit kΩ = 7\ng = 2 kΩ");
    for (name, value) in [("a", "true"), ("b", "true"), ("c", "5 um"), ("d", "77 degF"), ("e", "6 um"), ("f", "6"), ("g", "14")] {
        assert_eq!(said(&it, name), value, "{name}");
    }
    let it = run(&format!("{BLOB}w = image_regions(b, pixel_size=0.5 µm, unit=\"µm\").area_µm2[0]"));
    assert_eq!(said(&it, "w"), "20");
    assert!(refused("x = 3\ny = x°").contains('°'));
}

#[test]
fn a_unit_of_the_program_keeps_its_name_everywhere() {
    // in a text, above its declaration, and in the next run
    let mut it = run("function f()\n  return 2 µm\nend\nunit µm = 5\na = \"{3 µm}\"\nb = f()\nc = 1 µm");
    assert_eq!((said(&it, "a"), said(&it, "b"), said(&it, "c")), ("15".into(), "10".into(), "5".into()));
    it.run("d = 4 µm").unwrap();
    assert_eq!(said(&it, "d"), "20");
}

#[test]
fn a_unit_with_its_sign_without_a_declaration() {
    let it = run("a = 3 kΩ\nb = 5 µm in nm\nc = 25 °C\nd = 2000 nm in µm");
    let all = ["a", "b", "c", "d"].map(|n| said(&it, n));
    assert_eq!(all, ["3 kOhm", "5000 nm", "25 degC", "2 um"]);
    let e = Interp::new().run("x = 3 µm^2").unwrap_err().msg;
    assert!(e.contains("µm"), "{e}");
}

#[test]
fn the_label_of_a_scale_bar_has_every_sign() {
    let bar = |rest: &str| format!("w = draw_scale_bar(image_new(200, 60), {rest}, color=\"white\", font_scale=2)");
    let d = folder("bar");
    let picture = |rest: &str| {
        run(&format!("{}\nsave_image(\"{d}/a.png\", w)", bar(rest)));
        std::fs::read(format!("{d}/a.png")).unwrap()
    };
    let um = picture("10, pixel_size=0.5, unit=\"um\"");
    assert_eq!(picture("10, pixel_size=0.5, unit=\"µm\""), um);
    assert_ne!(picture("10, pixel_size=0.5, unit=\"m\""), um);
    std::fs::remove_dir_all(d).unwrap();
    let e = Interp::new().run(&bar("10, pixel_size=0.5, unit=\"像素\"")).unwrap_err().msg;
    assert!(e.contains('像'), "{e}");
    run(&bar("10, pixel_size=0.5, unit=\"像素\", label=false"));
}

#[test]
fn the_seed_and_the_number_of_folds_are_given_once() {
    for (src, what) in [
        ("kfold(6, 2, 1, seed=2)", "`seed` is given twice"),
        ("kfold(6, 2, 1.5)", "whole number"),
        ("kfold(6, 2, -1)", "whole number"),
        ("kfold(6, 2, k=3)", "`k` is given twice"),
    ] {
        let e = Interp::new().run(src).unwrap_err().msg;
        assert!(e.contains(what), "{src}: {e}");
    }
    let it = run("a = jsonify(kfold(6, 2, 7))\nb = jsonify(kfold(6, k=2, seed=7))");
    assert_eq!(said(&it, "a"), said(&it, "b"));
}

#[test]
fn glob_speaks_of_itself() {
    let e = Interp::new().run("glob(\".\", \"*.qu\", filter=\"*.txt\")").unwrap_err().msg;
    assert!(e.starts_with("glob:"), "{e}");
}

#[test]
fn an_inset_beside_the_plot_is_not_cut_off() {
    let d = folder("inset_beside");
    run(&format!("x = linspace(0, 10, 100)\nplot(x, sin(x))\nzoom_inset(2, 3, 0, 1, outside=true)\nsavefig(\"{d}/a.svg\")"));
    let svg = std::fs::read_to_string(format!("{d}/a.svg")).unwrap();
    // the card of the inset stands after the end of the part that is cut off
    let card = svg.find("fill-opacity=\"0.72\"").or_else(|| svg.find("opacity=\"0.72\"")).expect("an inset");
    let (open, closed) = (svg[..card].matches("<g").count(), svg[..card].matches("</g>").count());
    assert_eq!(open, closed, "the inset is inside of a group");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn exit_in_the_model_of_lime_explain_ends_the_program() {
    let mut it = Interp::new();
    let src = "function g(M)\n  if rows(M) == 1\n    exit(3)\n  end\n  return M[:, 0] * 2\nend\n\
               X = randn(50, 2, seed=1)\na = lime_explain(g, X, [nan, 1.0], seed=1)\nafter = 1";
    let _ = it.run(src);
    assert_eq!(it.exit_code, Some(3));
    assert!(it.get("after").is_none());
}
