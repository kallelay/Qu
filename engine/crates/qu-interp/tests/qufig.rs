//! `.qufig` round-trip fidelity.
//!
//! A `.qufig` that reloads into a figure which merely looks similar is
//! worse than none, so the test here is the strict one: draw a figure,
//! render it, save it as `.qufig`, load it in a FRESH interpreter, render
//! again, and require the two renderings to be identical byte for byte, in
//! every export format, and the two `Figure` values to be identical field
//! for field (which also covers state no renderer happens to read yet).
//!
//! Nothing here is non-deterministic: every figure is built from fixed data
//! (random data uses a fixed `seed`), and the renderers read nothing but the
//! `Figure`. If a format ever grows a timestamp, that format has to be
//! excluded here BY NAME and with the reason -- not loosened to "similar".

use qu_interp::Interp;
use std::path::{Path, PathBuf};

fn scratch(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("qufig_{}_{}_{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Forward slashes: a Windows path pasted into a Qu string literal would
/// otherwise have its backslashes read as escapes.
fn q(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

const FORMATS: &[&str] = &["svg", "html", "tikz", "pdf"];

/// Draw `script`, export it in every format, save `.qufig`; then load the
/// `.qufig` in a new interpreter and export again. Returns the directory.
fn roundtrip(tag: &str, script: &str) -> PathBuf {
    let dir = scratch(tag);
    let d = q(&dir);
    let mut a = Interp::new();
    let mut src = script.to_string();
    for f in FORMATS {
        src.push_str(&format!("\nsavefig(\"{d}/a.{f}\")"));
    }
    src.push_str(&format!("\nsavefig(\"{d}/fig.qufig\")\n"));
    a.run(&src).unwrap_or_else(|e| panic!("[{tag}] script failed: {e}\n{src}"));

    let mut b = Interp::new();
    let mut src_b = format!("load_figure(\"{d}/fig.qufig\")");
    for f in FORMATS {
        src_b.push_str(&format!("\nsavefig(\"{d}/b.{f}\")"));
    }
    src_b.push('\n');
    b.run(&src_b).unwrap_or_else(|e| panic!("[{tag}] load_figure failed: {e}"));

    for f in FORMATS {
        let x = std::fs::read(dir.join(format!("a.{f}"))).unwrap();
        let y = std::fs::read(dir.join(format!("b.{f}"))).unwrap();
        // Not vacuous: an empty or blank export would "match" itself.
        assert!(x.len() > 200, "[{tag}] the original .{f} is suspiciously small ({} bytes)", x.len());
        assert!(x == y, "[{tag}] .{f} differs after a .qufig round trip ({} vs {} bytes)", x.len(), y.len());
    }
    assert_eq!(
        format!("{:?}", a.figure),
        format!("{:?}", b.figure),
        "[{tag}] the Figure value changed in a round trip"
    );
    dir
}

const T: &str = "x = linspace(0, 6, 40)\n";

#[test]
fn line_plot_with_labels_and_legend() {
    roundtrip(
        "line",
        &format!(
            "{T}plot(x, sin(x), label=\"sin\", color=\"crimson\", width=2)\nplot(x, cos(x), label=\"cos\", marker=\"o\")\n\
             title(\"Waves\")\nxlabel(\"t\")\nylabel(\"amplitude\")\nlegend()\n"
        ),
    );
}

#[test]
fn scatter_with_marker_styles() {
    roundtrip(
        "scatter",
        &format!("{T}scatter(x, x .* x, label=\"quad\")\nplot(x, 2 .* x, \"x\", color=\"#336699\", alpha=0.5, ms=6, edge=\"black\")\nlegend()\n"),
    );
}

#[test]
fn histogram() {
    roundtrip("hist", "seed(7)\nhist(randn(500), 20)\ntitle(\"hist\")\nxlabel(\"v\")\n");
}

#[test]
fn bars_plain_grouped_stacked() {
    roundtrip("bar", "bar([1,2,3,4],[3,1,4,1], values=true)\ntitle(\"bar\")\n");
    roundtrip("hatch", "bar([1,2,3],[2,5,3], hatch=true, label=\"a\")\nlegend()\n");
    roundtrip("groupbar", "groupbar([1,2,3], [[1,2,3],[3,2,1]])\n");
    roundtrip("stackbar", "stackbar([1,2,3], [[1,2,3],[3,2,1]])\n");
}

#[test]
fn multi_panel_grid() {
    roundtrip(
        "subplot",
        &format!(
            "{T}panel(2, 2, 1)\nplot(x, sin(x))\ntitle(\"one\")\npanel(2, 2, 2)\nscatter(x, cos(x))\nxlabel(\"two\")\n\
             panel(2, 2, 3)\nbar([1,2,3],[3,2,1])\npanel(2, 2, 4)\nhist([1,2,2,3,3,3,4,4,5], 5)\nylabel(\"count\")\n"
        ),
    );
}

#[test]
fn twin_axes_left_and_right() {
    roundtrip(
        "twin",
        &format!(
            "{T}plot(x, sin(x), label=\"left\")\nylabel(\"left\")\nyyaxis right\nplot(x, 100 .* cos(x), label=\"right\")\n\
             ylabel(\"right\")\nxxaxis top\nplot(x, x)\nxlabel(\"top\")\nlegend()\n"
        ),
    );
}

#[test]
fn log_axes_and_explicit_limits_and_ticks() {
    roundtrip("semilogy", "semilogy([1,2,3,4,5],[1,10,100,1000,10000])\nxlim(0, 6)\n");
    roundtrip("loglog", "loglog([1,10,100],[2,20,200])\ngrid on\ngrid minor\n");
    roundtrip(
        "ticks",
        "plot([0,1,2],[0,1,0])\nxticks([0,1,2])\nxticklabels(\"a\",\"b\",\"c\")\nyticks([0,0.5,1])\nyticklabels(\"lo\",\"mid\",\"hi\")\nylim(-1, 2)\n",
    );
}

#[test]
fn annotations_shapes_and_insets() {
    roundtrip(
        "annot",
        &format!(
            "{T}plot(x, sin(x))\ntext(1, 0.5, \"peak\")\nannotate(4, -0.5, \"trough\")\narrow(1, 0.2, 2, 0.8)\narrowtext(3, 0.2, 4, 0.6, \"look\")\n\
             point(1.5, 0.99)\nvline(3, color=\"red\", dash=true)\nhline(0, dot=true)\nxspan(1, 2, color=\"blue\")\nyspan(-0.2, 0.2)\n\
             rectangle(4, -0.3, 5, 0.3, color=\"green\")\ncircle(3, 0, 0.5)\nellipse(5, 0.5, 0.4, 0.2)\npolygon([0,1,1],[0,0,1])\nzoom_inset(2.8, 3.2, -0.1, 0.1)\n"
        ),
    );
}

#[test]
fn other_chart_kinds() {
    roundtrip("errorbar", "errorbar([1,2,3],[2,3,2],[0.1,0.2,0.3])\nfill_between([1,2,3],[1,1,1],[2,3,2])\n");
    roundtrip("pie", "pie([3,2,1], \"a\", \"b\", \"c\")\n");
    roundtrip("donut", "donut([3,2,1], \"a\", \"b\", \"c\")\n");
    roundtrip("heatmap", "heatmap([[1,2],[3,4]], colormap=\"viridis\")\ncolorbar()\n");
    roundtrip("boxplot", "boxplot([1,2,3,4,9],[2,3,4,5,6])\n");
    roundtrip("bubble", "bubble([1,2,3],[1,2,3],[5,10,15])\n");
    roundtrip("spider", "spiderplot([1,2,3,2],[3,2,1,2])\n");
    roundtrip("raincloud", "seed(3)\nraincloud(randn(60))\n");
    roundtrip("contour", "xs = linspace(-1,1,12)\ng = meshgrid(xs, xs)\ncontourf(g.x, g.y, g.x .* g.x + g.y .* g.y)\n");
    roundtrip("hexbin", "seed(4)\nhexbin(randn(200), randn(200))\n");
}

#[test]
fn non_finite_data_survives() {
    // A NaN gap and an infinite value are the two things JSON cannot spell.
    let dir = roundtrip("nan", "plot([1,2,3,4,5],[1,nan,3,inf,5])\nylim(0, 10)\n");
    let q = std::fs::read_to_string(dir.join("fig.qufig")).unwrap();
    assert!(q.contains("\"NaN\"") && q.contains("\"inf\""), "non-finite values must be spelled out in the file");
}

#[test]
fn every_theme_and_the_publication_fonts() {
    for th in ["default", "grey", "bw", "minimal", "classic", "publication", "nature", "ieee", "dark"] {
        roundtrip(
            &format!("theme_{th}"),
            &format!("theme(\"{th}\")\n{T}plot(x, sin(x), label=\"a\")\nplot(x, cos(x), label=\"b\")\ntitle(\"{th}\")\nxlabel(\"t\")\nlegend()\n"),
        );
    }
}

#[test]
fn publication_figure_embeds_its_fonts_identically() {
    let dir = roundtrip(
        "pubfont",
        &format!("theme(\"publication\")\nfontfamily(\"print\")\n{T}plot(x, sin(x))\ntitle(\"\u{3bc}m scale\")\nxlabel(\"\u{3c9} (rad)\")\n"),
    );
    // The embedded face is what makes this meaningful: assert it is there.
    let svg = std::fs::read_to_string(dir.join("b.svg")).unwrap();
    assert!(svg.contains("@font-face"), "a publication figure must carry its embedded fonts");
}

#[test]
fn figure_style_settings() {
    roundtrip(
        "style",
        &format!(
            "{T}figure_size(640, 360)\nfigure_background(\"#f7f7f7\")\nfontfamily(\"sans\")\nfontsize(tick=9, label=11, title=15)\n\
             plot(x, sin(x))\ntitle(\"styled\", align=\"center\")\nblur_backdrop(0.1, 0.1, 0.5, 0.5)\naxis equal\nbox off\n"
        ),
    );
}

#[test]
fn an_image_panel() {
    roundtrip("image", "imshow(image_new(8, 6, r=200, g=40, b=90))\n");
}

// ---------------------------------------------------------- editing

#[test]
fn editing_after_load_changes_only_what_was_edited() {
    let dir = scratch("edit");
    let d = q(&dir);
    let mut a = Interp::new();
    a.run(&format!(
        "x = linspace(0, 6, 40)\nplot(x, sin(x), label=\"s\")\ntitle(\"old title\")\nxlabel(\"t\")\nlegend()\nsavefig(\"{d}/a.svg\")\nsavefig(\"{d}/fig.qufig\")\n"
    ))
    .unwrap();
    let mut b = Interp::new();
    b.run(&format!("load_figure(\"{d}/fig.qufig\")\ntitle(\"new title\")\nsavefig(\"{d}/b.svg\")\n")).unwrap();
    let sa = std::fs::read_to_string(dir.join("a.svg")).unwrap();
    let sb = std::fs::read_to_string(dir.join("b.svg")).unwrap();
    assert_ne!(sa, sb, "the edit had no effect");
    // Same figure with the title edited in the ORIGINAL script, for reference.
    let mut c = Interp::new();
    c.run(&format!(
        "x = linspace(0, 6, 40)\nplot(x, sin(x), label=\"s\")\ntitle(\"new title\")\nxlabel(\"t\")\nlegend()\nsavefig(\"{d}/c.svg\")\n"
    ))
    .unwrap();
    let sc = std::fs::read_to_string(dir.join("c.svg")).unwrap();
    assert_eq!(sb, sc, "an edited loaded figure must equal the figure built with that edit from scratch");
    // And the only differing text between A and B is the title.
    let la: Vec<&str> = sa.lines().collect();
    let lb: Vec<&str> = sb.lines().collect();
    let diff: Vec<(&&str, &&str)> = la.iter().zip(lb.iter()).filter(|(p, r)| p != r).collect();
    assert!(!diff.is_empty() && diff.iter().all(|(p, r)| p.contains("old title") && r.contains("new title")), "{diff:?}");
}

#[test]
fn a_loaded_figure_can_be_extended() {
    let dir = scratch("extend");
    let d = q(&dir);
    let mut a = Interp::new();
    a.run(&format!("plot([1,2,3],[1,4,9], label=\"a\")\nsavefig(\"{d}/fig.qufig\")\n")).unwrap();
    let mut b = Interp::new();
    b.run(&format!("load_figure(\"{d}/fig.qufig\")\nplot([1,2,3],[9,4,1], label=\"b\")\nlegend()\nsavefig(\"{d}/b.svg\")\n")).unwrap();
    assert_eq!(b.figure.panels[0].series.len(), 2);
}

#[test]
fn loading_keeps_what_was_already_drawn_in_history() {
    let dir = scratch("history");
    let d = q(&dir);
    let mut a = Interp::new();
    a.run(&format!("plot([1,2],[1,2])\nsavefig(\"{d}/fig.qufig\")\n")).unwrap();
    let mut b = Interp::new();
    b.run(&format!("plot([5,6],[7,8])\nload_figure(\"{d}/fig.qufig\")\n")).unwrap();
    assert_eq!(b.figure_history.len(), 1, "the figure on screen when loading must be finalized, not thrown away");
    assert_eq!(b.figure_history[0].panels[0].series[0].x, vec![5.0, 6.0]);
    assert_eq!(b.figure.panels[0].series[0].x, vec![1.0, 2.0]);
}

// ---------------------------------------------------------- errors

fn load_err(contents: &str) -> String {
    let dir = scratch("err");
    let p = dir.join("bad.qufig");
    std::fs::write(&p, contents).unwrap();
    let mut it = Interp::new();
    it.run(&format!("load_figure(\"{}\")", q(&p))).unwrap_err().to_string()
}

fn good_file() -> String {
    let dir = scratch("good");
    let mut it = Interp::new();
    it.run(&format!("plot([1,2,3],[1,4,9])\nsavefig(\"{}/g.qufig\")\n", q(&dir))).unwrap();
    std::fs::read_to_string(dir.join("g.qufig")).unwrap()
}

#[test]
fn a_newer_version_is_refused_not_guessed_at() {
    let g = good_file().replacen("{\"qufig\":1,", "{\"qufig\":2,", 1);
    let e = load_err(&g);
    assert!(e.contains("version 2") && e.contains("newer Qu"), "{e}");
    let e = load_err(&good_file().replacen("{\"qufig\":1,", "{\"qufig\":0,", 1));
    assert!(e.contains("version 0"), "{e}");
}

#[test]
fn a_file_without_a_version_is_not_a_qufig() {
    let e = load_err("{\"figure\":{}}");
    assert!(e.contains("not a .qufig file"), "{e}");
    let e = load_err("[1,2,3]");
    assert!(e.contains("not a .qufig file"), "{e}");
    let e = load_err("{\"qufig\":\"one\",\"figure\":{}}");
    assert!(e.contains("version"), "{e}");
}

#[test]
fn corrupt_files_say_so() {
    let e = load_err("{\"qufig\":1,\"figure\":{\"panels\":[");
    assert!(e.contains("damaged"), "{e}");
    let e = load_err("");
    assert!(e.contains("damaged"), "{e}");
    // Valid JSON, valid version, but not a figure.
    let e = load_err("{\"qufig\":1,\"figure\":{\"panels\":3}}");
    assert!(e.contains("damaged .qufig file"), "{e}");
    // A truncated real file.
    let g = good_file();
    let e = load_err(&g[..g.len() / 2]);
    assert!(e.contains("damaged"), "{e}");
}

#[test]
fn state_this_build_does_not_know_is_refused_not_dropped() {
    // An extra key means a writer knew something this reader does not.
    let g = good_file().replacen("\"holding\":", "\"mystery_field\":1,\"holding\":", 1);
    let e = load_err(&g);
    assert!(e.contains("mystery_field"), "{e}");
    let e = load_err(&good_file().replacen("{\"qufig\":1,", "{\"qufig\":1,\"extra\":true,", 1));
    assert!(e.contains("extra"), "{e}");
    // And a missing key is refused rather than defaulted.
    let g = good_file().replacen("\"holding\":true,", "", 1);
    assert!(g.len() < good_file().len());
    let e = load_err(&g);
    assert!(e.contains("holding"), "{e}");
}

#[test]
fn a_missing_file_names_the_path() {
    let dir = scratch("missing");
    let p = q(&dir.join("nope.qufig"));
    let mut it = Interp::new();
    let e = it.run(&format!("load_figure(\"{p}\")")).unwrap_err().to_string();
    assert!(e.contains("load_figure") && e.contains("nope.qufig") && e.contains("could not read"), "{e}");
}

#[test]
fn load_figure_needs_a_path() {
    let mut it = Interp::new();
    assert!(it.run("load_figure()").is_err());
}

#[test]
fn savefig_still_rejects_other_extensions_and_names_qufig() {
    let dir = scratch("ext");
    let mut it = Interp::new();
    let e = it.run(&format!("plot([1,2],[1,2])\nsavefig(\"{}/x.bogus\")", q(&dir))).unwrap_err().to_string();
    assert!(e.contains(".qufig"), "{e}");
}

// ---------------------------------------------------------- sandbox

#[test]
fn sandbox_denies_writing_a_qufig_but_allows_reading_one() {
    let dir = scratch("sandbox");
    let d = q(&dir);
    let mut it = Interp::new();
    it.run(&format!("plot([1,2],[1,2])\nsavefig(\"{d}/ok.qufig\")\n")).unwrap();

    let mut sb = Interp::new();
    sb.set_sandboxed(true);
    let e = sb.run(&format!("plot([1,2],[1,2])\nsavefig(\"{d}/denied.qufig\")\n")).unwrap_err().to_string();
    assert!(e.contains("sandbox") && e.contains("savefig"), "{e}");
    assert!(!dir.join("denied.qufig").exists(), "the sandbox must stop the write, not just complain");

    // Reading is allowed in a sandbox, like `read_csv`.
    let mut sb = Interp::new();
    sb.set_sandboxed(true);
    sb.run(&format!("load_figure(\"{d}/ok.qufig\")\n")).unwrap();
    assert_eq!(sb.figure.panels[0].series.len(), 1);
}
