//! Text columns: a list of strings compared with one string gives a mask,
//! `value_counts` counts values, `unique` takes strings, `filter` takes a
//! list of true/false, and `describe` leaves NaN out.

use qu_interp::{Interp, Value};

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn fails(src: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("expected an error:\n{src}"),
        Err(e) => e.to_string(),
    }
}

/// Each `assert` in `src` must hold.
fn holds(src: &str) {
    run(src);
}

fn mask(it: &Interp, n: &str) -> Vec<bool> {
    match it.get(n) {
        Some(Value::Mask(m)) => m.to_vec(),
        other => panic!("`{n}` is {other:?}"),
    }
}

#[test]
fn a_list_of_strings_against_a_string_is_a_mask() {
    let it = run(
        "s = (\"a\", \"b\", \"a\")\neq = s == \"a\"\nne = s != \"a\"\nleft = \"a\" == s\n\
         lt = s < \"b\"\ngt = \"b\" > s\nge = s >= \"b\"\nle = s <= \"a\"\nnothing = () == \"a\"",
    );
    assert_eq!(mask(&it, "eq"), [true, false, true]);
    assert_eq!(mask(&it, "ne"), [false, true, false]);
    assert_eq!(mask(&it, "left"), [true, false, true]);
    assert_eq!(mask(&it, "lt"), [true, false, true]);
    assert_eq!(mask(&it, "gt"), [true, false, true]);
    assert_eq!(mask(&it, "ge"), [false, true, false]);
    assert_eq!(mask(&it, "le"), [true, false, true]);
    assert_eq!(mask(&it, "nothing"), Vec::<bool>::new());
}

#[test]
fn a_text_column_read_from_csv_picks_rows() {
    let path = std::env::temp_dir().join(format!("qu_text_columns_{}.csv", std::process::id()));
    std::fs::write(&path, "site,date,v\nA,2026-02-28,1\nB,2026-03-01,2\nA,2026-03-15,3\nA,2026-04-02,4\n").unwrap();
    let p = path.to_string_lossy().replace('\\', "/");
    holds(&format!(
        "T = read_csv(\"{p}\")\n\
         a = filter(T, T.site == \"A\")\nassert sum(a.v) == 8\n\
         since = filter(T, T.date >= \"2026-03-01\")\nassert sum(since.v) == 9\n\
         march = filter(T, \"2026-03-01\" <= T.date < \"2026-04-01\")\nassert sum(march.v) == 5"
    ));
    let _ = std::fs::remove_file(path);
}

#[test]
fn whole_value_comparisons_are_unchanged() {
    holds(
        "assert([\"a\"] == [\"a\"])\nassert(([\"a\", \"b\"] == [\"a\", \"c\"]) == false)\n\
         x = (\"a\", \"b\")\nassert(x == (\"a\", \"b\"))\nassert((x == none) == false)\nassert(x != none)",
    );
}

#[test]
fn a_mixed_list_names_the_position() {
    let e = fails("x = (\"a\", 2)\ny = x == \"a\"");
    assert!(e.contains("cannot compare element 1 of the list (number) with a string"), "{e}");
}

#[test]
fn filter_takes_the_list_that_map_returns() {
    holds(
        "T = table(s=(\"a\", \"b\", \"a\"), v=[1, 2, 4])\n\
         m = map(T.s, (x) := x == \"a\")\na = filter(T, m)\nassert sum(a.v) == 5",
    );
    let e = fails("T = table(v=[1, 2])\nfilter(T, (true, 1))");
    assert!(e.contains("element 1 of the list is a number"), "{e}");
    let e = fails("T = table(v=[1, 2])\nfilter(T, (true, false, true))");
    assert!(e.contains("3") && e.contains("2"), "{e}");
}

#[test]
fn value_counts_orders_and_counts() {
    holds(
        "x = (\"b\", \"c\", \"a\", \"c\", \"a\", \"d\")\n\
         t = value_counts(x)\n\
         assert colnames(t) == (\"value\", \"count\")\n\
         assert t.value == (\"c\", \"a\", \"b\", \"d\")\n\
         assert join(map(t.count, (n) := str(n)), \",\") == \"2,2,1,1\"\n\
         v = value_counts(x, sort=\"value\")\nassert v.value == (\"a\", \"b\", \"c\", \"d\")\n\
         f = value_counts(x, sort=\"first\")\nassert f.value == (\"b\", \"c\", \"a\", \"d\")\n\
         p = value_counts(x, normalize=true)\n\
         assert colnames(p) == (\"value\", \"share\")\nassert abs(sum(p.share) - 1) < 1e-12",
    );
}

#[test]
fn value_counts_on_numbers_masks_nan_and_nothing() {
    holds(
        "t = value_counts([3, 1, nan, 3, nan])\nassert nrow(t) == 2\nassert t.value[0] == 3\nassert t.count[0] == 2\n\
         m = value_counts([3, 1, nan, 3, nan], missing=true)\n\
         assert nrow(m) == 3\nassert isnan(m.value[2])\nassert m.count[2] == 2\n\
         s = value_counts([2, 1, 2], sort=\"value\")\nassert s.value[0] == 1\n\
         k = value_counts([1, 2, 3] > 1)\nassert k.value[0] == 1\nassert k.count[0] == 2\n\
         z = value_counts(())\nassert nrow(z) == 0\nassert colnames(z) == (\"value\", \"count\")\n\
         z2 = value_counts([])\nassert nrow(z2) == 0",
    );
    let e = fails("value_counts((\"a\",), sort=\"abc\")");
    assert!(e.contains("value_counts: unknown sort \"abc\" -- use \"count\", \"value\" or \"first\""), "{e}");
    let e = fails("value_counts((\"a\", 1))");
    assert!(e.contains("element 1"), "{e}");
    let e = fails("value_counts([1, 2] * 1 V)");
    assert!(e.contains("could not keep the unit"), "{e}");
    let e = fails("value_counts((\"a\",), sorted=true)");
    assert!(e.contains("sorted"), "{e}");
}

#[test]
fn unique_takes_strings_and_keeps_numbers_as_before() {
    holds(
        "assert unique((\"b\", \"a\", \"b\")) == (\"a\", \"b\")\n\
         n = unique([3, 1, 3, 2])\nassert length(n) == 3\nassert n[0] == 1\n\
         k = unique((2, 1, 2))\nassert length(k) == 2",
    );
    let e = fails("unique((\"a\", 1))");
    assert!(e.contains("distinct(x)"), "{e}");
}

#[test]
fn many_strings_finish_quickly() {
    let t = std::time::Instant::now();
    holds(
        "x = [\"k\" + str(i) for i in 0:99999]\n\
         c = value_counts(x)\nassert nrow(c) == 100000\n\
         u = unique(x)\nassert length(u) == 100000\n\
         m = x == \"k5\"\nassert sum(m) == 1",
    );
    assert!(t.elapsed().as_secs() < 60, "{:?}", t.elapsed());
}

#[test]
fn describe_leaves_nan_out() {
    holds(
        "d = describe(table(x=[1, nan, 3], y=[nan, nan, nan]))\n\
         want = [2, 2, 1.4142135623730951, 1, 1.5, 2, 2.5, 3]\n\
         assert length(d.x) == 8\n\
         for i = 0 to 7\n  assert abs(d.x[i] - want[i]) < 1e-9\nend\n\
         assert d.y[0] == 0\n\
         for i = 1 to 7\n  assert isnan(d.y[i])\nend",
    );
}

#[test]
fn an_empty_vector_against_a_string_is_an_empty_mask() {
    // `[]` is a vector, and so is a column of a CSV text with only a header.
    let it = run("a = [] == \"a\"\nb = \"a\" != []");
    assert_eq!(mask(&it, "a"), [] as [bool; 0]);
    assert_eq!(mask(&it, "b"), [] as [bool; 0]);
    holds("T = table(\"site,temp\\n\")\nassert(length(filter(T, T.site == \"A\").temp) == 0)");
    assert!(fails("[1, 2] == \"a\"").contains("expected a number, found string"));
}
