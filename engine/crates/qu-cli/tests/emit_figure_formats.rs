//! `qu run x.qu --emit-figure <path>` picks the figure format from the
//! extension of `<path>` (Qu Studio's "Export as" relies on it). SVG stays
//! the default for any other extension, and several figures are numbered
//! `<name>_2.<ext>`, `<name>_3.<ext>`, ...

use std::process::Command;

fn emit(ext: &str, script: &str) -> (std::path::PathBuf, String) {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("qu_emit_fmt_{}_{}_{}", std::process::id(), n, ext));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("s.qu");
    std::fs::write(&src, script).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_qu"))
        .arg("run")
        .arg(&src)
        .arg("--emit-figure")
        .arg(dir.join(format!("fig.{ext}")))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{text}");
    (dir, text)
}

const ONE: &str = "plot([1,2,3],[1,4,9])\ntitle(\"t\")\n";
const TWO: &str = "plot([1,2,3],[1,4,9])\nshow plot\nplot([1,2,3],[3,2,1])\n";

#[test]
fn pdf_is_a_real_pdf() {
    let (dir, _) = emit("pdf", ONE);
    let b = std::fs::read(dir.join("fig.pdf")).unwrap();
    assert!(b.starts_with(b"%PDF-"), "{:?}", &b[..8.min(b.len())]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn html_is_a_self_contained_page() {
    let (dir, _) = emit("html", ONE);
    let s = std::fs::read_to_string(dir.join("fig.html")).unwrap();
    assert!(s.starts_with("<!doctype html>") && s.contains("<svg"), "{s:.100}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn tikz_is_tikz_source() {
    let (dir, _) = emit("tikz", ONE);
    let s = std::fs::read_to_string(dir.join("fig.tikz")).unwrap();
    assert!(s.contains(r"\begin{tikzpicture}"), "{s:.100}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn svg_stays_the_default_and_extra_figures_are_numbered() {
    let (dir, _) = emit("svg", TWO);
    assert!(std::fs::read_to_string(dir.join("fig.svg")).unwrap().starts_with("<svg"));
    assert!(std::fs::read_to_string(dir.join("fig_2.svg")).unwrap().starts_with("<svg"));
    let _ = std::fs::remove_dir_all(dir);
    let (dir, _) = emit("pdf", TWO);
    assert!(dir.join("fig.pdf").exists() && dir.join("fig_2.pdf").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn qufig_is_the_editable_figure_and_reloads_to_the_same_svg() {
    // `--emit-figure x.qufig` writes the whole figure state (Qu Studio's
    // "Save figure"); `load_figure` in a fresh process must re-render it
    // byte for byte.
    let script = "plot([1,2,3],[1,4,9], label=\"sq\")\ntitle(\"t\")\nlegend()\n";
    let (dir, _) = emit("qufig", script);
    let text = std::fs::read_to_string(dir.join("fig.qufig")).unwrap();
    assert!(text.starts_with("{\"qufig\":1,"), "{text:.80}");

    let (dir_svg, _) = emit("svg", script);
    let direct = std::fs::read(dir_svg.join("fig.svg")).unwrap();

    let d = dir.to_string_lossy().replace('\\', "/");
    let load = dir.join("load.qu");
    std::fs::write(&load, format!("load_figure(\"{d}/fig.qufig\")\n")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_qu"))
        .arg("run")
        .arg(&load)
        .arg("--emit-figure")
        .arg(dir.join("again.svg"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(direct == std::fs::read(dir.join("again.svg")).unwrap(), "re-emitted SVG differs from the direct one");
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir_svg);
}

#[test]
fn qufig_numbers_extra_figures_like_every_other_format() {
    let (dir, _) = emit("qufig", TWO);
    assert!(dir.join("fig.qufig").exists() && dir.join("fig_2.qufig").exists());
    let _ = std::fs::remove_dir_all(dir);
}
