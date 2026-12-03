//! A theme is stated once and means every figure the script draws; switching
//! theme must undo what the previous one installed.

use qu_interp::plotting::{DEFAULT_FONT_FAMILY, TIKZ_FONT_FAMILY};
use qu_interp::Interp;

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("script failed: {e}\n{src}"));
    it
}

#[test]
fn theme_survives_figure() {
    let it = run("theme(\"publication\")\nplot(0:3,[1,2,3,4])\nfigure()\nplot(0:3,[4,3,2,1])\n");
    assert_eq!(it.figure.theme, "publication");
    assert!(it.figure.publication);
    assert_eq!(it.figure.font_family, TIKZ_FONT_FAMILY);
}

#[test]
fn figure_resets_content_not_look() {
    let it = run("theme(\"nature\")\nplot(0:3,[1,2,3,4])\ntitle(\"old\")\nfigure()\n");
    assert_eq!(it.figure.theme, "nature");
    assert!(it.figure.is_pristine(), "content must be cleared");
}

#[test]
fn switching_to_default_undoes_font() {
    let it = run("theme(\"publication\")\nfigure()\ntheme(\"default\")\n");
    assert_eq!(it.figure.font_family, DEFAULT_FONT_FAMILY);
    assert!(!it.figure.publication);
}

#[test]
fn switching_from_dark_undoes_canvas() {
    let it = run("theme(\"dark\")\ntheme(\"default\")\n");
    assert_eq!(it.figure.background, "#ffffff");
}

#[test]
fn explicit_font_and_background_survive_a_theme_switch() {
    let it = run("fontfamily(\"Georgia\")\nfigure_background(\"#fafafa\")\ntheme(\"grey\")\n");
    assert_eq!(it.figure.font_family, "Georgia");
    assert_eq!(it.figure.background, "#fafafa");
}
