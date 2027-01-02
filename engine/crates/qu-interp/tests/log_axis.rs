//! What a log axis does with zero and negative values, and which side
//! `semilogy` changes.

use qu_interp::Interp;

fn run(src: &str) -> Result<(String, String), String> {
    let path = std::env::temp_dir().join(format!(
        "qu-log-axis-{}-{:?}.svg",
        std::process::id(),
        std::thread::current().id()
    ));
    let file = path.to_string_lossy().replace('\\', "/");
    let mut it = Interp::new();
    it.run(&format!("{src}\nsavefig(\"{file}\")")).map_err(|e| e.msg)?;
    let svg = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&path);
    Ok((svg, it.out.clone()))
}

/// The text of every `<text>` element.
fn texts(svg: &str) -> Vec<String> {
    svg.split("<text")
        .skip(1)
        .filter_map(|s| s.split_once('>').map(|(_, t)| t.split("</text>").next().unwrap_or("").to_string()))
        .collect()
}

fn assert_no_huge_range(svg: &str) {
    assert!(!svg.contains("NaN"), "NaN reached the SVG");
    for t in texts(svg) {
        assert!(!t.contains("-2") && !t.contains("-30") && !t.contains("−2"), "stretched axis: {:?}", texts(svg));
    }
}

#[test]
fn log_plots_without_x_count_from_one() {
    for call in ["semilogx([1,2,3])", "loglog([1,2,3])"] {
        let (svg, out) = run(call).unwrap();
        assert_no_huge_range(&svg);
        assert!(!out.contains("log axis"), "{call}: {out}");
    }
}

#[test]
fn zero_and_negative_points_are_left_out_with_a_note() {
    let (svg, out) = run("loglog([0,1,10,100], [0,1,2,3])").unwrap();
    assert_no_huge_range(&svg);
    assert!(out.contains("loglog: 1 point at x <= 0 was not on a log axis and left out"), "{out}");
    let (svg, out) = run("semilogy([1,2,3], [-1,0,10])").unwrap();
    assert_no_huge_range(&svg);
    assert!(out.contains("semilogy: 2 points at y <= 0 were not on a log axis and left out"), "{out}");
    let (svg, out) = run("plot([0,1,2], [1,2,3], \"o\")\nxscale(\"log\")").unwrap();
    assert_no_huge_range(&svg);
    assert!(out.contains("xscale: 1 point at x <= 0"), "{out}");
    let (svg, out) = run("semilogy([1,2,3], [1,10,100])\nylim(0, 1000)").unwrap();
    assert_no_huge_range(&svg);
    assert!(out.contains("ylim: a limit at or below 0"), "{out}");
}

#[test]
fn bode_refuses_typed_frequencies_at_or_below_zero() {
    let err = run("bode([1+0i, 1+0i], [0, 10])").unwrap_err();
    assert!(err.contains("bode: frequencies must be positive, got 0 at position 0"), "{err}");
    let (svg, out) = run("x = randn(512)\nH = transfer_function(x, x, 100)\nbode(H)").unwrap();
    assert_no_huge_range(&svg);
    assert!(out.contains("left out"), "{out}");
}

#[test]
fn semilogy_on_the_right_leaves_the_left_axis_linear() {
    let plain = run("plot([1,2,3], [1,2,3])\nyyaxis right\nplot([1,2,3], [1,10,100])\nyscale(\"log\")").unwrap().0;
    let log = run("plot([1,2,3], [1,2,3])\nyyaxis right\nsemilogy([1,2,3], [1,10,100])").unwrap().0;
    assert_eq!(texts(&plain), texts(&log));
}

/// The number of drawn elements whose attributes `x`/`cx`, `y`/`cy` lie inside
/// the canvas, for one tag.
fn inside(svg: &str, tag: &str, x: &str, y: &str) -> usize {
    let attr = |el: &str, name: &str| -> f64 {
        el.split(&format!(" {name}=\"")).nth(1).and_then(|t| t.split('"').next()).and_then(|t| t.parse().ok()).unwrap_or(f64::NAN)
    };
    svg.split(&format!("<{tag}"))
        .skip(1)
        .map(|s| s.split('>').next().unwrap_or(""))
        .filter(|el| (0.0..=900.0).contains(&attr(el, x)) && (0.0..=600.0).contains(&attr(el, y)))
        .count()
}

#[test]
fn an_error_bar_reaching_zero_keeps_its_point_on_the_axis() {
    // 1 - 2 is below zero: the whisker is cut off, the point at 1 is not.
    let (svg, _) = run("errorbar([1,2,3], [1,10,100], [2,5,50])\nyscale(\"log\")").unwrap();
    assert_no_huge_range(&svg);
    assert_eq!(inside(&svg, "circle", "cx", "cy"), 3);
    assert!(texts(&svg).contains(&"1".to_string()), "{:?}", texts(&svg));
    // An error of NaN has no whisker; the point still sets the axis.
    let (svg, _) = run("errorbar([1,2,3], [2,1,40], [0.1,0.1,nan])").unwrap();
    assert!(texts(&svg).contains(&"40".to_string()), "{:?}", texts(&svg));
}

#[test]
fn an_error_bar_at_or_below_zero_is_named_once() {
    let note = "1 point at y <= 0 was not on a log axis and left out";
    for more in ["", ", marker=\"s\"", ", label=\"a\""] {
        let (_, out) = run(&format!("errorbar([1,2], [0,10], [1,1]{more})\nyscale(\"log\")")).unwrap();
        assert_eq!(out.matches(note).count(), 1, "{more}: {out}");
        let (_, out) = run(&format!("yscale(\"log\")\nerrorbar([1,2], [0,10], [1,1]{more})")).unwrap();
        assert!(out.contains(&format!("errorbar: {note}")), "{more}: {out}");
    }
}

#[test]
fn a_box_whose_whisker_ends_at_zero_stays_on_the_axis() {
    let (svg, _) = run("boxplot([1,2,3,0,100])\nyscale(\"log\")").unwrap();
    assert_no_huge_range(&svg);
    // The first quartile is 1; the axis used to start at 3.
    assert!(texts(&svg).contains(&"1".to_string()), "{:?}", texts(&svg));
}

#[test]
fn a_limit_past_all_the_data_keeps_the_axis() {
    // The y labels come first; x runs from 1 to 3.
    // A limit at zero stands for where the data ends, or for a decade.
    for (lim, lo, hi) in [("ylim(0, 0.01)", 0.001, 0.01), ("ylim(1000, 0)", 10.0, 1000.0), ("ylim(0.1, 0)", 0.01, 0.1)] {
        let (svg, _) = run(&format!("semilogy([1,2,3], [1,10,100])\n{lim}")).unwrap();
        assert_no_huge_range(&svg);
        let y: Vec<f64> = texts(&svg).iter().map(|t| t.parse().unwrap()).filter(|v| !(1.0..=3.0).contains(v)).collect();
        assert!(y.contains(&lo) && y.contains(&hi), "{lim}: {y:?}");
        assert!(y.iter().all(|v| (lo..=hi).contains(v)), "{lim}: {y:?}");
    }
}

#[test]
fn semilogx_on_the_top_axis_labels_it_with_the_values() {
    let (svg, _) = run("plot([1,2,3], [1,2,3])\nxxaxis top\nsemilogx([1,10,100], [1,2,3])").unwrap();
    let t = texts(&svg);
    assert!(t.contains(&"100".to_string()) && !t.contains(&"0.2".to_string()), "{t:?}");
}

#[test]
fn an_inset_from_zero_on_a_log_axis_starts_where_the_axis_does() {
    let from_zero = run("loglog([1,10,100], [1,2,3], \"o\")\nzoom_inset(0, 20, 0, 2.5)").unwrap().0;
    // Two of the three points are in the inset, and they are not at one spot.
    let xs: std::collections::BTreeSet<String> = from_zero
        .split("<circle")
        .skip(1)
        .filter_map(|s| s.split("cx=\"").nth(1).and_then(|t| t.split('"').next()).map(str::to_string))
        .collect();
    assert_eq!(xs.len(), 5, "{xs:?}");
    let spread: Vec<f64> = xs.iter().filter_map(|x| x.parse().ok()).collect();
    assert_eq!(spread.len(), 5);
    let mut sorted = spread.clone();
    sorted.sort_by(f64::total_cmp);
    assert!(sorted.windows(2).all(|w| w[1] - w[0] > 5.0), "{sorted:?}");
}
