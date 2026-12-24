//! `d[key] = value` on a dict or record.

use qu_interp::Interp;

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn fails(src: &str) -> (String, Interp) {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("expected an error:\n{src}"),
        Err(e) => (e.to_string(), it),
    }
}

#[test]
fn new_and_existing_keys_keep_order() {
    run("d = dict()\nd[\"a\"] = 1\nd[\"b\"] = 2\nd[\"a\"] = 10\n\
         assert(join(keys(d), \",\") == \"a,b\")\nassert(d[\"a\"] == 10)\n\
         e = d\ne[\"x\"] = 1\nassert(length(d) == 2)\nassert(length(e) == 3)\n\
         d[\"a\"] -= 1\nd[\"a\"] *= 2\nd[\"a\"] /= 3\nassert(d[\"a\"] == 6)");
}

#[test]
fn word_count() {
    run("d = dict()\nwords = (\"x\", \"y\", \"x\", \"z\", \"x\")\n\
         for w in words\n  if not has_key(d, w)\n    d[w] = 0\n  end\n  d[w] += 1\nend\n\
         assert(d[\"x\"] == 3)\nassert(d[\"z\"] == 1)\nassert(length(d) == 3)");
}

#[test]
fn compound_on_a_missing_key_is_an_error() {
    let (e, mut it) = fails("d = dict()\nd[\"a\"] = 1\nd[\"b\"] += 1");
    assert!(
        e.contains("`d` has no key \"b\" -- it has: a (start it with d[\"b\"] = 0, or use get(d, \"b\", 0) + 1)"),
        "{e}"
    );
    it.run("assert(length(d) == 1)").unwrap();
}

#[test]
fn number_keys_are_their_printed_text() {
    run("d = dict()\nd[1] = \"a\"\nd[\"1\"] = \"b\"\nassert(length(d) == 1)\nassert(d[1] == \"b\")");
}

#[test]
fn inside_a_for_loop() {
    run("d = dict()\nfor i = 0 to 9\n  d[i] = i * i\nend\nassert(length(d) == 10)\nassert(d[9] == 81)\n\
         d[\"n\"] = length(d)\nassert(d[\"n\"] == 10)");
}

#[test]
fn scope_and_const() {
    run("d = dict()\nfunction f()\n  d[\"a\"] = 1\n  return length(d)\nend function\n\
         assert(f() == 1)\nassert(length(d) == 0)\n\
         function g()\n  global d\n  d[\"a\"] = 1\n  return 0\nend function\n\
         x = g()\nassert(length(d) == 1)");
    let (e, _) = fails("const d = dict()\nd[\"a\"] = 1");
    assert!(e.contains("const"), "{e}");
}

#[test]
fn records_by_dot_and_by_bracket() {
    run("cfg = {tol = 1e-6}\nold = cfg\ncfg.tol = 1e-8\nassert(cfg.tol == 1e-8)\nassert(old.tol == 1e-6)\n\
         cfg[\"tol\"] = 1e-3\ncfg.n = 4\ncfg[\"m\"] = 5\ncfg.n += 1\ncfg[\"m\"] *= 2\n\
         assert(cfg.tol == 1e-3)\nassert(cfg.n == 5)\nassert(cfg.m == 10)\nassert(type(cfg) == \"record\")");
    let (e, _) = fails("cfg = {tol = 1}\ncfg.x += 1");
    assert!(e.contains("`cfg` has no key \"x\""), "{e}");
}

#[test]
fn refused_shapes() {
    for bad in ["d[1:3] = 0", "d[1, 2] = 0", "d[[1, 2]] = 0"] {
        let (e, _) = fails(&format!("d = dict()\n{bad}"));
        assert!(e.contains("a dict takes one key, not a slice or two indices"), "{bad}: {e}");
    }
    let (e, _) = fails("d = {a = 1}\nd[\"a\"] .= abs()");
    assert!(e.contains("`.=` does not work on one record entry"), "{e}");
    let (e, _) = fails("d = dict()\nd[true] = 1");
    assert!(e.contains("dict: keys must be strings or numbers, found bool"), "{e}");
    let (e, _) = fails("zz[\"a\"] = 1");
    assert!(e.contains("`zz` is not defined"), "{e}");
    let (e, _) = fails("d = dict()\nd.a = 1");
    assert!(e.contains("d[\"a\"]"), "{e}");
}

#[test]
fn handlers_fire_on_entry_writes() {
    for kind in ["change", "every"] {
        run(&format!(
            "d = dict([\"k\"], [0])\nr = {{a = 1}}\nhd = 0\nhr = 0\nha = 0\n\
             on {kind}(d) do\n  hd += 1\nend\n\
             on {kind}(r.a) do\n  hr += 1\nend\n\
             on {kind}(d[\"k\"]) do\n  ha += 1\nend\n\
             d[\"k\"] = 1\nassert(hd == 1)\n\
             r[\"a\"] = 2\nassert(hr == 1)\nr.a = 3\nassert(hr == 2)\n\
             d[\"k\"] += 1\nassert(hd == 2)"
        ));
    }
}

#[test]
fn many_inserts_are_linear() {
    let t = std::time::Instant::now();
    run("d = dict()\nfor i = 0 to 99999\n  d[i] = i\nend\nassert(length(d) == 100000)");
    assert!(t.elapsed().as_secs() < 60, "{:?}", t.elapsed());
}

#[test]
fn a_missing_key_offers_zero_only_where_zero_is_a_start() {
    let (sum, _) = fails("d = dict()\nd[\"b\"] += 2");
    assert!(sum.contains("start it with d[\"b\"] = 0"), "{sum}");
    let (product, _) = fails("d = dict()\nd[\"b\"] *= 2");
    assert!(product.contains("write d[\"b\"] = value first") && !product.contains("= 0"), "{product}");
}
