//! Plot arguments that used to be refused or silently dropped.

use qu_interp::Interp;

fn svg(src: &str) -> Result<String, String> {
    let path = std::env::temp_dir().join(format!(
        "qu-plot-args-{}-{:?}.svg",
        std::process::id(),
        std::thread::current().id()
    ));
    let file = path.to_string_lossy().replace('\\', "/");
    let mut it = Interp::new();
    it.run(&format!("{src}\nsavefig(\"{file}\")")).map_err(|e| e.msg)?;
    let svg = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&path);
    Ok(svg)
}

fn count(svg: &str, what: &str) -> usize {
    svg.matches(what).count()
}

#[test]
fn bar_takes_names() {
    let s = svg("bar([\"ant\",\"bee\",\"cat\"], [1,3,2])").unwrap();
    for name in [">ant<", ">bee<", ">cat<"] {
        assert_eq!(count(&s, name), 1, "{name}");
    }
    let s = svg("T = table(who=(\"ant\",\"bee\"), n=[1,2])\ngroupbar(T.who, T.n)\ngroupbar(T.who, T.n)").unwrap();
    assert_eq!(count(&s, ">ant<"), 1);
    let err = svg("bar([\"a\",\"b\",\"c\"], [1,2])").unwrap_err();
    assert!(err.contains("bar: 3 names but 2 heights"), "{err}");
    let err = svg("bar([\"a\",\"b\"], [1,2])\nbar([\"b\",\"a\"], [1,2])").unwrap_err();
    assert!(err.contains("already have bars named"), "{err}");
}

#[test]
fn stem_and_stair_refuse_a_marker_they_cannot_draw() {
    for call in ["stair([1,2],[1,2],\"banana\")", "stem([1,2],[1,2],\"s\")", "bar([1,2],[1,2],\"r\")"] {
        let err = svg(call).unwrap_err();
        assert!(err.contains("takes no marker"), "{call}: {err}");
    }
    svg("stem([1,2],[1,2],\"o\")\nstair([1,2],[1,2],\"-\")").unwrap();
}

#[test]
fn stem_uses_ms() {
    assert!(!svg("stem([1,2],[1,2])").unwrap().contains("r=\"9"));
    assert!(svg("stem([1,2],[1,2], ms=9)").unwrap().contains("r=\"9"));
}

#[test]
fn errorbar_marker_replaces_the_dot() {
    let marks = |m: &str| count(&svg(&format!("errorbar([1,2,3],[2,1,4],[0.1,0.1,0.1]{m})")).unwrap(), "<circle");
    assert_eq!(marks(""), 3);
    assert_eq!(marks(", marker=\"o\""), 3);
    assert_eq!(marks(", marker=\"s\""), 0);
    assert_eq!(marks(", marker=\"none\""), 0);
}

#[test]
fn interp1_takes_method_by_name() {
    let mut it = Interp::new();
    it.run("print(interp1([0,1,2], [0,1,4], [1.5], method=\"spline\"))").unwrap();
    assert_eq!(it.out, "[2.3125]\n");
    let err = it.run("interp1([0,1,2], [0,1,4], 1.5, \"spline\", method=\"linear\")").unwrap_err();
    assert!(err.msg.contains("given twice"), "{}", err.msg);
}

#[test]
fn a_single_name_is_not_called_a_marker() {
    let err = svg("bar(\"a\", 3)").unwrap_err();
    assert!(!err.contains("marker") && err.contains("found string"), "{err}");
}

/// The numbers in the cells can be asked for, or left out.
#[test]
fn a_heatmap_can_have_its_numbers_or_not() {
    let with = |options: &str| count(&svg(&format!("heatmap([10.25, 20.5; 30.75, 41.125]{options})")).unwrap(), ">41.125</text>");
    assert_eq!((with(""), with(", numbers=true"), with(", numbers=false")), (1, 1, 0));
}
