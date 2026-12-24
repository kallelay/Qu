//! `T.col = values` writes a table column; `insert_column` takes one value
//! for every row and `replace=true`.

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

const T: &str = "T = table(site=(\"a\", \"b\"), temp=[10, 20], n=[1, 2])\n";

#[test]
fn replace_keeps_the_place_and_a_new_name_goes_last() {
    run(&format!(
        "{T}T.temp = T.temp * 9/5 + 32\n\
         assert(colnames(T) == (\"site\", \"temp\", \"n\"))\n\
         assert(T.temp[0] == 50)\nassert(T.temp[1] == 68)\nassert(T.n[1] == 2)\nassert(T.site == (\"a\", \"b\"))\n\
         T.ratio = T.temp ./ T.n\nassert(colnames(T) == (\"site\", \"temp\", \"n\", \"ratio\"))\nassert(T.ratio[1] == 34)"
    ));
}

#[test]
fn text_mask_and_single_values() {
    run(&format!(
        "{T}T.site = map(T.site, upper)\nassert(join(T.site, \",\") == \"A,B\")\n\
         T.temp = (\"x\", \"y\")\nassert(join(T.temp, \",\") == \"x,y\")\n\
         T.big = T.n > 1\nassert(T.big[0] == 0)\nassert(T.big[1] == 1)\n\
         T.run = 7\nassert(sum(T.run) == 14)\n\
         T.ok = true\nassert(sum(T.ok) == 2)\n\
         T.tag = \"z\"\nassert(join(T.tag, \",\") == \"z,z\")\n\
         T.roots = map(T.n, (x) := x * x)\nassert(sum(T.roots) == 5)\n\
         E = drop(table(z=[1]), \"z\")\nE.a = [1, 2, 3]\nE.b = 0\nassert(nrow(E) == 3)"
    ));
}

#[test]
fn another_variable_keeps_the_old_table() {
    run(&format!("{T}U = T\nT.n = 0\nassert(sum(T.n) == 0)\nassert(sum(U.n) == 3)"));
}

#[test]
fn functions_follow_the_scope_rule_of_element_writes() {
    run(&format!(
        "{T}function local_only()\n  T.n = 100\n  return sum(T.n)\nend function\n\
         assert(local_only() == 200)\nassert(sum(T.n) == 3)\n\
         function outer()\n  global T\n  T.n = 100\n  T.n += 1\n  return 0\nend function\n\
         x = outer()\nassert(sum(T.n) == 202)"
    ));
}

#[test]
fn const_tables_are_refused() {
    let (e, _) = fails("const T = table(a=[1, 2])\nT.a = 0");
    assert!(e.contains("const"), "{e}");
}

#[test]
fn a_wrong_length_leaves_the_table_alone() {
    let (e, mut it) = fails(&format!("{T}T.temp = [1, 2, 3]"));
    assert!(e.contains("T.temp: 3 values for a table with 2 rows"), "{e}");
    it.run("assert(sum(T.temp) == 30)\nassert(ncol(T) == 3)").unwrap();
    let (e, _) = fails(&format!("{T}T.temp = {{a = 1}}"));
    assert!(e.contains("T.temp: a column holds numbers or text, found record"), "{e}");
    let (e, _) = fails(&format!("{T}T.temp = [1, 2] * 1 V"));
    assert!(e.contains("T.temp") && e.contains("could not keep the unit") && e.contains("x / (1 V)"), "{e}");
    let (e, _) = fails("E = drop(table(z=[1]), \"z\")\nE.a = 1");
    assert!(e.contains("no columns"), "{e}");
}

#[test]
fn compound_assignment() {
    run(&format!(
        "{T}T.temp += 1\nT.temp -= 1\nT.temp *= 4\nT.temp /= 2\nT.temp .*= T.n\nT.temp ./= T.n\nT.n ^= 2\n\
         assert(T.temp[0] == 20)\nassert(T.temp[1] == 40)\nassert(T.n[1] == 4)"
    ));
    let (e, _) = fails(&format!("{T}T.x += 1"));
    assert!(e.contains("T.x += ...: table has no column x (columns: site, temp, n)"), "{e}");
    let (e, mut it) = fails(&format!("{T}T.site += \"!\""));
    assert!(e.contains("text column"), "{e}");
    it.run("assert(join(T.site, \",\") == \"a,b\")").unwrap();
    let (e, _) = fails(&format!("{T}T.temp += \"C\""));
    assert!(e.contains("a column of numbers"), "{e}");
    let (e, _) = fails("x = 1\nx.a += 1");
    assert!(e.contains("x.a"), "{e}");
}

#[test]
fn the_row_index_survives() {
    run(&format!(
        "{T}T = index(T, \"site\")\nT.temp = T.temp + 1\nr = T[\"b\"]\nassert(r.temp == 21)"
    ));
}

#[test]
fn bracket_writes_say_how_to_write_a_column() {
    let (e, _) = fails(&format!("{T}T[\"temp\"] = 0"));
    assert!(
        e.contains("T[...] picks rows; to write a column use T.temp = values, or insert_column(T, \"name\", values, replace=true)"),
        "{e}"
    );
}

#[test]
fn insert_column_takes_one_value_and_replace() {
    run(&format!(
        "{T}U = insert_column(T, \"k\", 7)\nassert(sum(U.k) == 14)\n\
         V = insert_column(T, \"k\", \"x\")\nassert(join(V.k, \",\") == \"x,x\")\n\
         W = insert_column(T, \"temp\", [1, 1], replace=true)\n\
         assert(colnames(W) == (\"site\", \"temp\", \"n\"))\nassert(sum(W.temp) == 2)\nassert(sum(T.temp) == 30)\n\
         M = insert_column(T, \"n\", 5, replace=true, pos=0)\nassert(colnames(M) == (\"n\", \"site\", \"temp\"))\n\
         N = insert_column(T, \"max temp\", [3, 4], replace=true)\nassert(ncol(N) == 4)"
    ));
    let (e, _) = fails(&format!("{T}insert_column(T, \"temp\", [1, 1])"));
    assert!(e.contains("already exists"), "{e}");
    let (e, _) = fails(&format!("{T}insert_column(T, \"temp\", [1, 1], replace=false)"));
    assert!(e.contains("already exists"), "{e}");
    let (e, _) = fails(&format!("{T}insert_column(T, \"temp\", [1, 1, 1], replace=true)"));
    assert!(e.contains("3 rows"), "{e}");
    let (e, _) = fails(&format!("{T}insert_column(T, \"q\", (\"a\", 1))"));
    assert!(e.contains("must all be strings"), "{e}");
}

#[test]
fn handlers_that_watch_the_table_fire() {
    for kind in ["change", "every"] {
        run(&format!(
            "{T}hits = 0\nwhole = 0\n\
             on {kind}(T.temp) do\n  hits += 1\nend\n\
             on {kind}(T) do\n  whole += 1\nend\n\
             T.temp = T.temp + 1\nassert(hits == 1)\nT.temp += 1\nassert(hits == 2)\n\
             T.n = 0\nassert(hits == 2)\nassert(whole == 3)"
        ));
    }
}
