//! Rows and columns by condition or name, `join`, `group_by_agg`, `pivot`,
//! `melt`, `vstack` and the rest of the table functions. The numbers can be
//! checked by eye; `private/tables_check/vs_pandas.py` compares random tables
//! with pandas.

use qu_interp::Interp;

fn run(src: &str) -> Result<String, String> {
    let mut it = Interp::new();
    it.run(src).map_err(|e| e.msg)?;
    Ok(it.out.trim_end().to_string())
}

const DATA: &str = "t = table(id=[1, 2, 3, 4, 5], v=[2.5, nan, 0.5, 7, 1.5], g=[\"a\", \"b\", \"a\", \"b\", \"c\"])\n\
b = table(g=[\"a\", \"b\", \"d\"], name=[\"Anna\", \"Bert\", \"Dora\"])\n";

/// The table as CSV text, a line for each row, joined with `|`.
fn table(call: &str, want: &str) {
    let out = run(&format!("{DATA}print(csvify({call}))")).unwrap_or_else(|err| panic!("{call}\n{err}"));
    let got: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    assert_eq!(got.join("|"), want, "{call}");
}

fn value(call: &str, want: &str) {
    assert_eq!(run(&format!("{DATA}print({call})")).unwrap_or_else(|err| panic!("{call}\n{err}")), want, "{call}");
}

fn refused(call: &str, words: &[&str]) {
    let err = run(&format!("{DATA}print({call})")).expect_err(call);
    for w in words {
        assert!(err.contains(w), "{call}: {err}");
    }
}

#[test]
fn rows_and_columns_in_brackets() {
    table("t[t.v > 1]", "id,v,g|1,2.5,a|4,7,b|5,1.5,c");
    table("t[(t.v > 1) and (t.g == \"a\")]", "id,v,g|1,2.5,a");
    table("t[0:1]", "id,v,g|1,2.5,a|2,NaN,b");
    table("t[[4, 0]]", "id,v,g|5,1.5,c|1,2.5,a");
    table("t[[\"g\", \"id\"]]", "g,id|a,1|b,2|a,3|b,4|c,5");
    table("t[t.g == \"b\", [\"g\", \"v\"]]", "g,v|b,NaN|b,7");
    table("t[:, 0:1][0:0]", "id,v|1,2.5");
    table("t[t.v > 100]", "id,v,g");
    value("t[\"v\"]", "[2.5, NaN, 0.5, 7, 1.5]");
    value("t[\"g\"]", "(\"a\", \"b\", \"a\", \"b\", \"c\")");
    value("t[t.v > 1, \"g\"]", "(\"a\", \"b\", \"c\")");
    value("t[2, \"v\"]", "0.5");
    value("t[end].id", "5");
    refused("t[\"V\"]", &["no column `V`", "`v`"]);
    refused("t[9]", &["row 9", "5 rows"]);
    refused("t[[true, false]]", &["2", "5"]);
    refused("t[0, 1, 2]", &["one index for the rows, or two"]);
}

#[test]
fn a_table_with_an_index_is_looked_up_by_its_labels() {
    value("t.index(\"g\")[\"c\"].id", "5");
    value("len(t.index(\"g\")[\"a\"])", "2");
    value("t.index(\"g\")[\"c\", \"v\"]", "1.5");
    value("t.index(\"g\")[\"a\", \"v\"]", "[2.5, 0.5]");
    table("t.index(\"id\")[t.v > 2]", "id,v,g|1,2.5,a|4,7,b");
    refused("t.index(\"g\")[0:1]", &["looked up by `g`"]);
}

#[test]
fn cells_and_columns_are_written_in_brackets() {
    let ends = |body: &str, want: &str| {
        let out = run(&format!("{DATA}u = t\n{body}\nprint(csvify(t))\nprint(u.id)")).unwrap_or_else(|err| panic!("{body}\n{err}"));
        let mut got: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        assert_eq!(got.pop(), Some("[1, 2, 3, 4, 5]"), "{body}: the other table changed");
        assert_eq!(got.join("|"), want, "{body}");
    };
    ends("t[isnan(t.v), \"v\"] = 0", "id,v,g|1,2.5,a|2,0,b|3,0.5,a|4,7,b|5,1.5,c");
    ends("t[0:1, \"id\"] += 10", "id,v,g|11,2.5,a|12,NaN,b|3,0.5,a|4,7,b|5,1.5,c");
    ends("t[4, \"g\"] = \"z\"", "id,v,g|1,2.5,a|2,NaN,b|3,0.5,a|4,7,b|5,1.5,z");
    ends("t[[0, 4], \"id\"] = [7, 8]", "id,v,g|7,2.5,a|2,NaN,b|3,0.5,a|4,7,b|8,1.5,c");
    ends("t[\"v\"] = 1", "id,v,g|1,1,a|2,1,b|3,1,a|4,1,b|5,1,c");
    let fails = |body: &str, word: &str| {
        let err = run(&format!("{DATA}{body}")).expect_err(body);
        assert!(err.contains(word), "{body}: {err}");
    };
    fails("t[0, \"v\"] = \"x\"", "column of numbers");
    fails("t[0:1, \"v\"] = [1, 2, 3]", "3 values for 2 rows");
    fails("t[0, \"nope\"] = 1", "no column `nope`");
    fails("t[0] = 5", "writes a column by its name");
}

#[test]
fn sorting_puts_missing_values_last_and_keeps_the_order_of_equal_rows() {
    // Until v0.4.52 a missing value ended the program.
    value("sort_by(t, \"v\").id", "[3, 5, 1, 4, 2]");
    value("sort_by(t, \"v\", true).id", "[4, 1, 5, 3, 2]");
    value("sort_by(t, \"g\", descending=true).id", "[5, 2, 4, 1, 3]");
    value("sort_by(t, [\"g\", \"v\"], descending=[true, false]).id", "[5, 4, 2, 3, 1]");
    refused("sort_by(t, \"x\")", &["no column `x`", "id, v, g"]);
    refused("sort_by(t, [\"g\", \"v\"], descending=[true])", &["1 direction for 2 columns"]);
}

#[test]
fn groups_become_one_row_each() {
    table("group_by_agg(t, \"g\", \"id\", \"median\")", "g,median_id|a,2|b,3|c,5");
    table("group_by_agg(t, \"g\", \"id\")", "g,mean_id|a,2|b,3|c,5");
    table("group_by_agg(t, \"g\", {id = (\"sum\", \"count\"), v = \"first\"})", "g,sum_id,count_id,first_v|a,4,2,2.5|b,6,2,NaN|c,5,1,1.5");
    table("group_by_agg(t, \"g\", {low = (\"id\", \"min\"), high = (\"id\", \"max\")})", "g,low,high|a,1,3|b,2,4|c,5,5");
    table("group_by_agg(t, \"g\", \"id\", x => max(x) - min(x))", "g,f_id|a,2|b,2|c,0");
    table("group_by_agg(t, \"g\", \"v\", \"count\")", "g,count_v|a,2|b,1|c,1");
    table("group_by_agg(t, \"g\", \"v\", \"mean\", on_invalid=\"ignore\")", "g,mean_v|a,1.5|b,7|c,1.5");
    table("group_by_agg(t, \"g\", \"v\", \"mean\")", "g,mean_v|a,1.5|b,NaN|c,1.5");
    // Numbers stay numbers, and close ones are not one group.
    value("group_by_agg(table(k=[2, 1, 2], x=[1, 2, 3]), \"k\", \"x\", \"sum\").k + 1", "[3, 2]");
    value("nrow(group_by_agg(table(k=[1, 1 + 1e-12], x=[1, 2]), \"k\", \"x\", \"sum\"))", "2");
    table("group_by_agg(table(a=[1, 1, 2], b=[\"x\", \"x\", \"x\"], v=[1, 2, 4]), [\"a\", \"b\"], \"v\", \"sum\")", "a,b,sum_v|1,x,3|2,x,4");
    // The standard deviation is that of `std`.
    value("group_by_agg(t, \"g\", \"id\", \"std\").std_id[0] == std([1, 3])", "true");
    refused("group_by_agg(t, \"g\", \"v\", \"medain\")", &["\"medain\" is not known", "\"median\""]);
    refused("group_by_agg(t, \"g\", \"g\", \"mean\")", &["holds text"]);
    refused("group_by_agg(t, \"g\", \"v\", x => x)", &["one number or text"]);
}

#[test]
fn tables_are_joined_by_a_key() {
    table("join(t, b, \"g\")", "id,v,g,name|1,2.5,a,Anna|2,NaN,b,Bert|3,0.5,a,Anna|4,7,b,Bert");
    table("join(t, b)", "id,v,g,name|1,2.5,a,Anna|2,NaN,b,Bert|3,0.5,a,Anna|4,7,b,Bert");
    table("join(t, b, on=\"g\", how=\"left\")[4:4]", "id,v,g,name|5,1.5,c,");
    table("join(t, b, \"g\", \"right\")[4:4]", "id,v,g,name|NaN,NaN,d,Dora");
    value("nrow(join(t, b, \"g\", \"outer\"))", "6");
    table("join(t, b, \"g\", \"anti\")", "id,v,g|5,1.5,c");
    table("join(b, table(who=[\"d\"], name=[\"x\"]), left_on=\"g\", right_on=\"who\")", "g,name,name_right|d,Dora,x");
    table("join(b, table(g=[\"d\"], name=[\"x\"]), \"g\", suffix=\"_2\")", "g,name,name_2|d,Dora,x");
    // A missing key has no partner.
    value("nrow(join(table(k=[nan, 1]), table(k=[nan, 1], z=[1, 2]), \"k\"))", "1");
    refused("join(t, table(id=[\"1\"]), \"id\")", &["`id` holds numbers in the first table", "text in the second"]);
    refused("join(t, table(q=[1]))", &["no column in common"]);
    refused("join(t, b, \"g\", \"middle\")", &["\"inner\"", "\"anti\""]);
    // The two older meanings of the name.
    value("join([\"a\", \"b\"], \"-\")", "a-b");
}

#[test]
fn a_join_that_multiplies_rows_or_finds_none_says_so() {
    let out = run("a = table(k=[1, 1, 2], x=[1, 2, 3])\nc = join(a, a, \"k\")\nprint(nrow(c))").unwrap();
    assert!(out.contains("more than once in both tables") && out.trim_end().ends_with('5'), "{out}");
    let out = run("c = join(table(k=[\"A\"]), table(k=[\"a\"]), \"k\")\nprint(nrow(c))").unwrap();
    assert!(out.contains("no row of the two tables agrees") && out.trim_end().ends_with('0'), "{out}");
}

#[test]
fn wide_and_long() {
    let long = "long = table(day=[2, 1, 1, 2], s=[\"y\", \"x\", \"y\", \"x\"], temp=[13, 10, 11, 12])\n";
    let csv = |call: &str| {
        let out = run(&format!("{long}print(csvify({call}))")).unwrap_or_else(|err| panic!("{call}\n{err}"));
        out.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("|")
    };
    assert_eq!(csv("pivot(long, \"day\", \"s\", \"temp\")"), "day,x,y|1,10,11|2,12,13");
    assert_eq!(csv("pivot(long, \"s\", \"day\", \"temp\")"), "s,1,2|x,10,12|y,11,13");
    assert_eq!(csv("pivot(long[0:2], \"day\", \"s\", \"temp\")"), "day,x,y|1,10,11|2,NaN,13");
    assert_eq!(csv("pivot(long[0:2], \"day\", \"s\", \"temp\", fill=0)"), "day,x,y|1,10,11|2,0,13");
    assert_eq!(csv("pivot(vstack(long, long), \"day\", \"s\", \"temp\", \"sum\")"), "day,x,y|1,20,22|2,24,26");
    assert_eq!(csv("melt(pivot(long, \"day\", \"s\", \"temp\"), \"day\", name=\"s\", value=\"temp\")"), "day,s,temp|1,x,10|2,x,12|1,y,11|2,y,13");
    let err = run(&format!("{long}pivot(vstack(long, long[0:0]), \"day\", \"s\", \"temp\")")).unwrap_err();
    assert!(err.contains("2 values for day = 2, s = y") && err.contains("agg="), "{err}");
    refused("melt(t, \"id\")", &["`v` holds numbers and `g` text"]);
}

#[test]
fn rows_below_rows_and_columns_beside_columns() {
    table("[b; b[0:0]]", "g,name|a,Anna|b,Bert|d,Dora|a,Anna");
    table("vstack([b, b[0:0]])", "g,name|a,Anna|b,Bert|d,Dora|a,Anna");
    table("vstack(b, b[[\"name\", \"g\"]][0:0])", "g,name|a,Anna|b,Bert|d,Dora|a,Anna");
    table("vstack(b[0:0], table(g=[\"q\"], n=[1]), fill=true)", "g,name,n|a,Anna,NaN|q,,1");
    table("hstack(b, table(n=[1, 2, 3]))", "g,name,n|a,Anna,1|b,Bert,2|d,Dora,3");
    table("append(b, {g = \"e\", name = \"Emil\"})[3:3]", "g,name|e,Emil");
    // A row of tables stays a list.
    value("len([b, b])", "2");
    refused("vstack(b, table(g=[\"q\"]))", &["table 2 has no column `name`", "fill=true"]);
    refused("hstack(b, b)", &["two columns `g`"]);
    refused("hstack(b, t)", &["3 rows", "5"]);
    refused("append(b, {g = \"e\"})", &["the row has no `name`"]);
    refused("append(b, {g = 5, name = \"E\"})", &["`g` is a number in the row", "holds text"]);
}

#[test]
fn names_missing_cells_and_repeated_rows() {
    table("rename(b, \"name\", \"who\")[0:0]", "g,who|a,Anna");
    table("rename(b, {g = \"key\", name = \"who\"})[0:0]", "key,who|a,Anna");
    refused("rename(b, \"g\", \"name\")", &["two columns `name`"]);
    table("dropna(t)[1:1]", "id,v,g|3,0.5,a");
    value("nrow(dropna(t, \"id\"))", "5");
    value("dropna([1, nan, 2])", "[1, 2]");
    value("fillna(t, 0).v", "[2.5, 0, 0.5, 7, 1.5]");
    value("fillna(t, {v = -1}).v[1]", "-1");
    refused("fillna(t, {v = \"x\"})", &["holds numbers"]);
    let out = run(&format!("{DATA}u = fillna(t, \"x\")")).unwrap();
    assert!(out.contains("nothing filled") && out.contains("`v`, which holds numbers"), "{out}");
    value("distinct(t[[4, 3, 2, 1, 0]], \"g\").id", "[5, 4, 3]");
    value("unique(t, \"g\").g", "(\"a\", \"b\", \"c\")");
    value("nrow(unique(vstack(t, t)))", "5");
}

/// What the functions do not read is an error, not a different answer.
#[test]
fn an_unknown_option_or_one_argument_too_many_is_refused() {
    for (call, word) in [
        ("join(t, b, \"g\", hwo=\"outer\")", "did you mean `how=`"),
        ("sort_by(t, \"v\", ascending=false)", "did you mean `descending=`"),
        ("dropna(t, subset=\"v\")", "subset"),
        ("melt(t.select(\"id\", \"v\"), \"id\", zzz=1)", "zzz"),
        ("pivot(t, \"id\", \"g\", \"v\", aggfunc=\"sum\")", "aggfunc"),
        ("vstack(t, t, zzz=1)", "zzz"),
        ("hstack(t, table(q=[1, 2, 3, 4, 5]), zzz=1)", "zzz"),
        ("append(t, {id=1, v=2, g=\"a\"}, zzz=1)", "zzz"),
        ("rename(t, \"g\", \"h\", zzz=1)", "zzz"),
        ("fillna(t, 0, zzz=1)", "zzz"),
        ("group_by_agg(t, \"g\", \"v\", \"sum\", \"max\")", "5 arguments"),
        ("rename(t, \"g\", \"h\", \"v\", \"w\")", "5 arguments"),
    ] {
        refused(call, &[word]);
    }
}

#[test]
fn missing_values_and_names_in_groups() {
    table("group_by_agg(t, \"g\", \"v\", agg=\"max\")", "g,max_v|a,2.5|b,NaN|c,1.5");
    table("group_by_agg(t, \"g\", \"v\", (\"std\", \"first\"))", "g,std_v,first_v|a,1.4142135623730951,2.5|b,NaN,NaN|c,0,1.5");
    table("group_by_agg(t, \"g\", \"v\", (\"std\", \"first\"), on_invalid=\"ignore\")", "g,std_v,first_v|a,1.4142135623730951,2.5|b,0,7|c,0,1.5");
    table("group_by_agg(t, \"g\", \"v\", x => sum(x), on_invalid=\"ignore\")", "g,f_v|a,3|b,7|c,1.5");
    value("std([nan])", "NaN");
    value("std([5])", "0");
    refused("group_by_agg(t, \"g\", \"v\", \"count\", on_invalid=\"bogus\")", &["bogus"]);
    refused("group_by_agg(t, \"g\", \"v\", \"sum\", on_invalid=\"error\")", &["`v`", "row 1"]);
    // A name of its own for a value, also the name of the column itself.
    table("group_by_agg(t, \"g\", {v = (\"v\", \"min\"), n = (\"id\", \"count\")})", "g,v,n|a,0.5,2|b,NaN,2|c,1.5,1");
    let two = "z = table(g=[\"a\", \"b\"], count=[1, 2], total=[4, 5])\n";
    let err = run(&format!("{two}group_by_agg(z, \"g\", {{total = (\"count\", \"max\")}})")).unwrap_err();
    assert!(err.contains("two things"), "{err}");
}

/// A column made from a condition is a condition when it is read again.
#[test]
fn a_column_of_true_and_false_picks_rows() {
    let hot = "h = table(v=[1, 2, 3], n=[\"a\", \"b\", \"c\"])\nh[\"hot\"] = h.v > 1\n";
    let show = |call: &str| run(&format!("{hot}{call}")).unwrap_or_else(|err| panic!("{call}\n{err}"));
    assert_eq!(show("print(h[h.hot, \"v\"])"), "[2, 3]");
    assert_eq!(show("print(h[not h.hot, \"v\"])"), "[1]");
    assert_eq!(show("h[h.hot, \"v\"] = 0\nprint(h.v)"), "[1, 0, 0]");
    assert_eq!(show("print(filter(h, h.hot).v)"), "[2, 3]");
    assert_eq!(show("print(h[0].hot)\nprint(sum(h.hot), mean(h.hot) * 3)"), "false\n2 2");
    // Through every function that moves rows.
    for call in [
        "sort_by(h, \"v\", true)", "vstack(h, h)", "join(h, table(v=[1, 2, 3], w=[1, 2, 3]), \"v\")", "h[0:2]", "distinct(h)", "rename(h, \"v\", \"w\")",
        "append(h, {v = 9, n = \"z\", hot = true})", "insert_row(h, 0, {v = 9, n = \"z\", hot = false})", "head(h, 3)", "h.select(\"hot\")", "table(hot = h.v > 1)", "table([{hot = true}, {hot = false}])",
        "parse_json(jsonify(h))", "fillna(h, 0)",
    ] {
        assert_eq!(show(&format!("k = {call}\nprint(type(k.hot))")), show("print(type(h.v > 1))"), "{call}");
    }
    // Other numbers make it a column of numbers.
    assert_eq!(show("h.hot[0] = true\nprint(h.hot)\nh.hot[0] = 5\nprint(h.hot)"), "[T, T, T]\n[5, 1, 1]");
    assert_eq!(show("h[[0, 2], [\"v\", \"hot\"]] = [100, true]\nprint(h.v, h.hot)\nh.hot[0] = 0\nprint(h.hot)"), "[100, 2, 100] [T, T, T]\n[F, T, T]");
    assert_eq!(show("k = hstack(h.select(\"v\"), h.select(\"hot\"))\nprint(type(k.hot) == type(h.v > 1))"), "true");
    // Files hold 1 and 0, and such numbers are not taken for places.
    for two in ["[1, 0]", "[0, 1]"] {
        let err = run(&format!("w = table(v=[1, 2], hot={two})\nw[w.hot]")).unwrap_err();
        assert!(err.contains("t[x == 1]"), "{err}");
        assert_eq!(run(&format!("w = table(v=[1, 2])\nr = {{order = {two}}}\nprint(nrow(w[r.order]))")).unwrap(), "2");
    }
    let err = run("w = table(v=[1, 2, 3], hot=[0, 1, 1])\nw[w.hot]").unwrap_err();
    assert!(err.contains("t[x == 1]"), "{err}");
    assert_eq!(run("w = table(v=[1, 2, 3], hot=[0, 1, 1])\nprint(w[w.hot == 1, \"v\"])").unwrap(), "[2, 3]");
}

#[test]
fn end_counts_rows_with_an_index_too() {
    let n = "n = table(k=[3, 0, 2, 1], v=[5, 6, 7, 8]).index(\"k\")\nc = table(name=[\"a\", \"b\", \"c\"], v=[1, 2, 3]).index(\"name\")\n";
    let show = |call: &str| run(&format!("{n}{call}")).unwrap_or_else(|err| panic!("{call}\n{err}"));
    assert_eq!(show("print(n[end])\nprint(n[end-1, \"v\"], n[2, \"v\"], c[end].v)"), "{k = 1, v = 8}\n7 7 3");
    assert_eq!(show("n[end, \"v\"] = 100\nprint(n.v)"), "[5, 6, 7, 100]");
    assert_eq!(show("print(c[[\"c\", \"a\"], \"v\"])"), "[3, 1]");
    let err = |call: &str| run(&format!("{n}{call}")).unwrap_err();
    let e = err("c[\"v\"]");
    assert!(e.contains("no row with index value \"v\"") && e.contains("t.v"), "{e}");
    let e = err("c[\"v\"] = 5");
    assert!(e.contains("looked up by `name`") && e.contains("c.v = "), "{e}");
}

#[test]
fn several_columns_take_one_value_each() {
    let m = "m = table(id=[1, 2, 3], v=[4, 5, 6], n=[\"a\", \"b\", \"c\"])\n";
    let show = |call: &str| run(&format!("{m}{call}\nprint(csvify(m))")).unwrap_or_else(|err| panic!("{call}\n{err}")).replace('\n', "|");
    assert_eq!(show("m[m.id > 1, [\"id\", \"v\"]] = [100, 200]"), "id,v,n|1,4,a|100,200,b|100,200,c");
    assert_eq!(show("m[0, :] = [7, 8, \"z\"]"), "id,v,n|7,8,z|2,5,b|3,6,c");
    assert_eq!(show("m[0:1, [\"id\", \"v\"]] = [1, 2; 3, 4]"), "id,v,n|1,2,a|3,4,b|3,6,c");
    assert_eq!(show("m[0:1, [\"id\", \"v\"]] = 0"), "id,v,n|0,0,a|0,0,b|3,6,c");
    assert_eq!(show("m[0:1, [\"id\", \"v\"]] += [10, 20]"), "id,v,n|11,24,a|12,25,b|3,6,c");
    let err = run(&format!("{m}m[0:2, [\"id\", \"v\"]] = [1, 2, 3]")).unwrap_err();
    assert!(err.contains("3 values for 2 columns"), "{err}");
}

/// Fields in quotes, as spreadsheets write them. The same files read and
/// written by Python's `csv` agree (139 random ones, 2027-01-01).
#[test]
fn csv_with_quoted_texts() {
    let show = |src: &str| run(src).unwrap_or_else(|err| panic!("{src}\n{err}"));
    assert_eq!(show(r#"t = parse_csv("name,note,v\n\"Smith, J\",\"he said \"\"hi\"\"\",3\n\"line1\nline2\",5\" pipe,4")
print(t.name[0])
print(t.note[0])
print(contains(t.name[1], "\n"), t.note[1], sum(t.v))"#), "Smith, J\nhe said \"hi\"\ntrue 5\" pipe 7");
    for text in ["a,b", "say \\\"hi\\\"", "two\\nlines", " space", "", "\\\""] {
        assert_eq!(show(&format!("t = table(a=[\"{text}\", \"x\"])\nu = parse_csv(csvify(t))\nprint(nrow(u), u.a[0] == t.a[0])")), "2 true", "{text:?}");
    }
    // Quoted numbers are numbers; without quotes nothing changes.
    assert_eq!(show(r#"print(sum(parse_csv("a,b\n\"1\",\"x\"\n\"2\",\"y\"").a))"#), "3");
    assert_eq!(show("print(csvify(table(a=[1, 2], b=[\"x\", \"y z\"])))"), "a,b\n1,x\n2,y z");
    let err = run(r#"parse_csv("a,b\n\"x,1\n2,3")"#).unwrap_err();
    assert!(err.contains("line 2") && err.contains("closing"), "{err}");
}

/// What other programs write: a mark in front, carriage returns, numbers in a
/// column of texts, comments beside texts that begin like one.
#[test]
fn csv_files_of_other_programs() {
    let dir = std::env::temp_dir().join(format!("qu_csv_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.csv").to_string_lossy().replace('\\', "/");
    let read = |text: &str, rest: &str| {
        std::fs::write(&file, text).unwrap();
        run(&rest.replace("FILE", &format!("\"{file}\""))).unwrap_or_else(|err| panic!("{text:?}\n{err}"))
    };
    assert_eq!(read("\u{feff}\"name, first\",\"b\"\nx,2\n", "t = read_csv(FILE)\nprint(colnames(t))\nprint(t.b)"), "(\"name, first\", \"b\")\n[2]");
    assert_eq!(read("\u{feff}a,b\n1,2\n", "print(read_csv(FILE).a)"), "[1]");
    assert_eq!(read("a,b\r1,2\r3,x\r", "t = read_csv(FILE)\nprint(t.a, t.b)"), "[1, 3] (\"2\", \"x\")");
    assert_eq!(read("id,n\n007,1\n,2\n1.50,3\nabc,4\n", "t = read_csv(FILE)\nprint(t.id, t.n)"), "(\"007\", \"\", \"1.50\", \"abc\") [1, 2, 3, 4]");
    assert_eq!(read("007\nabc\n", "print(read_csv(FILE, headers=false).col1)"), "(\"007\", \"abc\")");
    assert_eq!(read("# run 5\nid,note\n  # more\n1,\"first\n# second\nthird\"\n2,c\n", "t = read_csv(FILE, comment=\"#\")\nprint(t.id, t.note[0] == \"first\\n# second\\nthird\")"), "[1, 2] true");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `007` is the name of a cell and not the number 7.
#[test]
fn csv_columns_get_the_type_that_is_asked_for() {
    let show = |src: &str| run(src).unwrap_or_else(|err| panic!("{src}\n{err}"));
    let csv = |text: &str, rest: &str| show(&format!("t = parse_csv(\"{}\"{rest}", text.replace('\n', "\\n").replace('"', "\\\"")));
    assert_eq!(csv("id,n\n007,1\n012,2", ", types={id = \"text\"})\nprint(t.id, t.n)"), "(\"007\", \"012\") [1, 2]");
    assert_eq!(csv("id,n\n007,1", ", types=dict(id=\"text\"))\nprint(t.id, t.n)"), "(\"007\") [1]");
    assert_eq!(csv("id,n\n007,1", ", types=\"text\")\nprint(t.id, t.n)"), "(\"007\") (\"1\")");
    assert_eq!(csv("a,b\n,\n,", ", types={a = \"number\"})\nprint(t.a, t.b)"), "[NaN, NaN] (\"\", \"\")");
    assert_eq!(csv("a;hot\n1,5;true\n2;False\n3;1", ", sep=\";\", decimal=\",\", types={hot = \"bool\"})\nprint(t[t.hot].a)"), "[1.5, 3]");

    // Without a word about it nothing is lost: a note, and none once it is said.
    let note = csv("id,n,zip\n7,1,01\n007,2,02", ")\nprint(t.id)");
    assert!(note.contains("`007` became 7 (and 1 more column)") && note.contains("types={id = \"text\"}") && note.ends_with("[7, 7]"), "{note}");
    let odd = csv("cell id\n007", ")");
    assert!(odd.contains("types=dict([\"cell id\"], [\"text\"])"), "{odd}");
    assert_eq!(csv("cell id\n007", ", types=dict([\"cell id\"], [\"text\"]))\nprint(t[\"cell id\"])"), "(\"007\")");
    let long = csv("sn\n9007199254740993", ")");
    assert!(long.contains("`9007199254740993` became 9007199254740992"), "{long}");
    for (cell, now) in [("-007", "-7"), ("+012", "12"), ("-9007199254740993", "-9007199254740992")] {
        assert!(csv(&format!("v\n{cell}"), ")").contains(&format!("`{cell}` became {now};")), "{cell}");
    }
    // What the note proposes can be copied, whatever the name is.
    for name in ["cell id", "end", "a\u{a0}b", "{{x}}", "a = 1", "50% \\ x", "2nd", "größe", "e\u{301}"] {
        let note = csv(&format!("{name}\n007").replace('\\', "\\\\"), ")");
        let types = note.split("types=").nth(1).and_then(|s| s.split(") keeps it").next()).unwrap_or_else(|| panic!("{name}: {note}"));
        let again = csv(&format!("{name}\n007").replace('\\', "\\\\"), &format!(", types={types})\nprint(csvify(t))"));
        assert!(again.ends_with("\n007") && !again.contains("became"), "{name}: {types}: {again}");
    }
    // Other files have other numbers, but a hundred files are no hundred notes.
    let many = show("for k in 1:5\n  t = parse_csv(\"id\\n007\")\nend");
    assert_eq!((many.matches("became 7").count(), many.matches("no more notes").count()), (3, 1), "{many}");
    for quiet in ["0\n10\n0.5\n00.5", "9007199254740992", "007\nabc", "1e5\n-7"] {
        assert_eq!(csv(&format!("v\n{quiet}"), ")"), "", "{quiet}");
    }
    assert_eq!(csv("id\n007", ", types={id = \"number\"})\nprint(t.id)"), "[7]");

    for (text, types, parts) in [
        ("a,b\n1,2\n\n3,x", "{b = \"number\"}", ["line 4, column `b`", "`x` is not a number"]),
        ("a,b\n1,", "{b = \"bool\"}", ["line 2, column `b`", "no empty cells"]),
        ("a,b\n'x',", "{b = \"bool\"}", ["line 2, column `b`", "no empty cells"]),
        ("a,b\n1,2\n\n1,'x\ny'\n2,3", "{b = \"number\"}", ["line 4, column `b`", "is not a number"]),
        ("a,b\n1,2", "{b = \"bool\"}", ["line 2, column `b`", "`2` is not true"]),
        ("a,b\n1,2", "{c = \"text\"}", ["column `c`", "a, b"]),
        ("a,b\n1,2", "{b = \"int\"}", ["`int`", "\"number\""]),
        ("a,b\n1,2", "5", ["types= takes", "{id = \"text\"}"]),
    ] {
        let err = run(&format!("parse_csv(\"{}\", types={types})", text.replace('\n', "\\n").replace('\'', "\\\""))).unwrap_err();
        assert!(err.contains("parse_csv: ") && parts.iter().all(|p| err.contains(p)), "{types}: {err}");
    }
}

/// A tab that separates is no blank in front of a comment, nor an empty line.
#[test]
fn csv_rows_with_empty_cells_between_tabs() {
    let show = |src: &str| run(src).unwrap_or_else(|err| panic!("{src}\n{err}"));
    let tabs = "t = parse_csv(\"a\\tb\\n1\\t2\\n\\t#N/A\\n\\t\\n  # note\\n3\\t4\", sep=\"\\t\", comment=\"#\")\nprint(t.a, t.b)";
    assert_eq!(show(tabs), "[1, NaN, NaN, 3] [2, NaN, NaN, 4]");
    assert_eq!(show("t = parse_csv(\"a b\\n1 2\\n   \\n3 4\", sep=\" \")\nprint(t.a, t.b)"), "[1, 3] [2, 4]");
}

/// The converters take the options of `read_csv`, and true stays true.
#[test]
fn csv_to_json_and_xml_with_options() {
    let show = |src: &str| run(src).unwrap_or_else(|err| panic!("{src}\n{err}"));
    assert_eq!(show("print(csv2json(\"id\\n007\", types={id = \"text\"}))"), "[{\"id\":\"007\"}]");
    let json = "j = csv2json(\"ok;v\\ntrue;1,5\\n0;2\", sep=\";\", decimal=\",\", types={ok = \"bool\"})\n";
    assert_eq!(show(&format!("{json}print(j)")), "[{\"ok\":true,\"v\":1.5},{\"ok\":false,\"v\":2.0}]");
    assert_eq!(show(&format!("{json}print(json2csv(j))")), "ok,v\n1,1.5\n0,2");
    assert!(show(&format!("{json}print(json2xml(j))")).contains("<v>1.5</v>"));
    let xml = show("print(csv2xml(\"# x\\n007;1,5\", headers=false, sep=\";\", decimal=\",\", comment=\"#\", types={col1 = \"text\"}))");
    assert!(xml.contains("<col1>007</col1>") && xml.contains("<col2>1.5</col2>"), "{xml}");
}

/// What the handbook says about a function, for a program with its own help.
#[test]
fn the_functions_of_qu_as_a_table() {
    let out = run("t = builtins(docs=true)\nr = t[t.name == \"pivot\", [\"name\", \"chapter\"]]\nprint(csvify(r), length(t.name) > 1500)").unwrap();
    assert!(out.starts_with("name,chapter\npivot,") && out.ends_with("true"), "{out}");
}

#[test]
fn a_table_from_records_or_a_matrix() {
    table("table([{a = 1, b = \"x\"}, {b = \"y\", a = 2}, {a = 3}])", "a,b|1,x|2,y|3,");
    table("table([1, 2; 3, 4], [\"p\", \"q\"])", "p,q|1,2|3,4");
    table("table([1, 2; 3, 4])", "col1,col2|1,2|3,4");
    refused("table([{a = 1}, {a = \"x\"}])", &["`a` is text in one row"]);
    refused("table([1, 2; 3, 4], [\"p\"])", &["1 names for a matrix with 2 columns"]);
}
