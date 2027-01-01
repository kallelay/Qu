//! Writing to a place inside a place: `t.v[1] = 0`, `dots[2].x += 5`,
//! `r.a.b = 1`.

use qu_interp::Interp;

fn run(src: &str) -> Result<String, String> {
    let mut it = Interp::new();
    it.run(src).map_err(|e| e.msg)?;
    Ok(it.out.trim_end().to_string())
}

const DATA: &str = "r = {x = [1, 2, 3], y = \"a\", s = {k = 1, m = [1, 2; 3, 4]}}\n\
dots = [{x = 1, y = 2}, {x = 3, y = 4}, {x = 5, y = 6}]\n\
t = table(v = [1.0, 2, 3], name = [\"a\", \"b\", \"c\"])\n\
d = dict()\nd[\"a\"] = [1, 2, 3]\nd[\"b\"] = {c = 5}\n";

fn after(statements: &str, show: &str, want: &str) {
    let got = run(&format!("{DATA}{statements}\nprint({show})")).unwrap_or_else(|err| panic!("{statements}\n{err}"));
    assert_eq!(got, want, "{statements}");
}

fn refused(statement: &str, words: &[&str]) {
    let err = run(&format!("{DATA}{statement}")).expect_err(statement);
    for w in words {
        assert!(err.contains(w), "{statement}: {err}");
    }
}

#[test]
fn elements_of_a_field() {
    after("r.x[1] = 50", "r.x", "[1, 50, 3]");
    after("r.x[end] += 5", "r.x", "[1, 2, 8]");
    after("r.x[0:1] = 0", "r.x", "[0, 0, 3]");
    after("r.x[r.x > 1] *= 10", "r.x", "[1, 20, 30]");
    after("r.s.k = 9", "r", "{x = [1, 2, 3], y = \"a\", s = {k = 9, m = [1, 2; 3, 4]}}");
    after("r.s.m[1, 0] = 77\nr.s.m[:, 1] *= 10", "r.s.m", "[1, 20; 77, 40]");
    after("r.s.extra = 1", "r.s.extra", "1");
    after("r.q = [1 V, 2 V]\nr.q[1] = 20 mV", "r.q", "[1, 0.02] V");
}

#[test]
fn fields_of_an_element() {
    after("dots[2].x = 50\ndots[end].y += 1", "dots[2]", "{x = 50, y = 7}");
    after("for i = 0:2\n  dots[i].x = i * 100\nend", "dots[1].x + dots[2].x", "300");
    after("xs = [[1, 2], \"a\", [3, 4]]\nxs[0][1] = 22", "xs", "([1, 22], \"a\", [3, 4])");
    after("d[\"a\"][2] = 9\nd[\"b\"][\"c\"] += 1\nd[\"b\"].c *= 2", "d", "dict{\"a\" = [1, 2, 9], \"b\" = {c = 12}}");
    after("xs = [1, \"a\", 3]\nxs[0] += 5", "xs", "(6, \"a\", 3)");
}

#[test]
fn cells_of_a_table() {
    after("t.v[1] = 0", "t.v", "[1, 0, 3]");
    after("t.v[t.v > 1] = -1", "t.v", "[1, -1, -1]");
    after("t.name[0] = \"zz\"", "t.name", "(\"zz\", \"b\", \"c\")");
    after("t[2].v = 8\nt[0:1].v += 1\nt[0][\"v\"] *= 10", "t.v", "[20, 3, 8]");
    after("t[\"v\"][0] = 7", "t.v", "[7, 2, 3]");
    after("t.v[0:1] = [5, 6]", "t.v", "[5, 6, 3]");
    after("r.table = t\nr.table.v[0] = 5", "r.table.v + t.v", "[6, 4, 6]");
}

/// With an index a number in brackets is a label, and `end` still the last row.
#[test]
fn cells_of_a_table_with_an_index_in_a_record() {
    let k = "k = table(k=[3, 2, 1, 0], v=[1, 2, 3, 4], w=[0, 0, 0, 0]).index(\"k\")\nq = {t = k}\n";
    after(&format!("{k}q.t[end, \"v\"] = -7\nk[end, \"v\"] = -7"), "q.t.v - k.v + q.t.v", "[1, 2, 3, -7]");
    after(&format!("{k}q.t[3, \"v\"] = -7\nq.t[end-1, \"v\"] += 100"), "q.t.v", "[-7, 2, 103, 4]");
    after(&format!("{k}q.t[end].v = 9\nq.t[[3, 2], [\"v\", \"w\"]] = [5, 6]"), "q.t.v + 10 * q.t.w", "[65, 65, 3, 9]");
    after(&format!("{k}q.t[k.v > 2, \"v\"] = 0"), "q.t.v", "[1, 2, 0, 0]");
}

#[test]
fn a_handler_writes_to_a_place_while_the_right_side_runs() {
    let out = run(
        "q = 0\nh = {a = [0, 0, 0]}\non change(q) do\n  h.a[[0, 1]] += 1\nend\nfunction f()\n  global q\n  q += 1\n  return 100\nend\n\
         m = {a = [1, 2, 3]}\nm.a[[1, 2]] = f()\nm.a[m.a > 50] += f()\nprint(m.a, h.a)",
    );
    assert_eq!(out.unwrap(), "[1, 200, 200] [2, 2, 0]");
}

#[test]
fn a_copy_is_not_changed() {
    after("c = r\nr.x[1] = 50\nr.s.k = 9", "c", "{x = [1, 2, 3], y = \"a\", s = {k = 1, m = [1, 2; 3, 4]}}");
    after("c = dots\ndots[0].x = 50", "c[0].x", "1");
    after("function f(q)\n  q.x[0] = -1\n  return q\nend\nz = f(r)", "z.x[0] + 10 * r.x[0]", "9");
    // A `ref` is the same variable.
    after("ref c = r\nc.x[0] = 100", "r.x[0]", "100");
    after("function g()\n  global r\n  r.x[0] = 100\nend\ng()", "r.x[0]", "100");
}

#[test]
fn an_error_leaves_the_value_as_it_was() {
    let whole = "{x = [1, 2, 3], y = \"a\", s = {k = 1, m = [1, 2; 3, 4]}}";
    for bad in ["r.x[1] = \"a\"", "r.x[9] = 1", "r.s.m[5, 5] = 1", "r.x[0] = r.nothing", "r.s.k = 1 / nothing_here", "r.s.k.z = 1"] {
        after(&format!("try\n  {bad}\ncatch err\nend"), "r", whole);
    }
}

#[test]
fn a_place_that_is_not_there_is_named() {
    refused("r.z[1] = 5", &["`r` has no `z`", "x, y, s"]);
    refused("r.s.z.k = 5", &["`r.s` has no `z`", "k, m"]);
    refused("dots[5].x = 1", &["index 5", "3 elements"]);
    refused("dots[0].z += 1", &["`dots[0]`", "\"z\""]);
    refused("d[\"zz\"][0] = 1", &["`d` has no `zz`"]);
    refused("t.z[0] = 1", &["no column `z`", "v, name"]);
    refused("t.v[7] = 1", &["no row 7", "3 rows"]);
    refused("t.v[0] = \"text\"", &["column of numbers"]);
    refused("nope.a.b = 1", &["`nope` is not defined"]);
    refused("d.a[0] = 1", &["d[\"a\"]"]);
    refused("dots[0:1].x = 1", &["one element of the list at a time"]);
    refused("m = [1, 2; 3, 4]\nm[0][1] = 5", &["m[row, column]"]);
    refused("r.x[0].z = 5", &["an element of `r.x` is a number"]);
    refused("r.x.k.z = 5", &["r.x"]);
    refused("const K = {a = [1, 2]}\nK.a[0] = 5", &["constant"]);
}

#[test]
fn handles_of_a_picture_in_a_list() {
    let out = run("h = [text(1, 2, \"one\"), text(2, 3, \"two\")]\nh[1].color = \"red\"\nprint(\"ok\")").unwrap();
    assert_eq!(out, "ok");
}

#[test]
fn handlers_see_which_part_was_written() {
    let out = run(&format!(
        "{DATA}on every change(dots[1].x) do\n  print(\"dot\", dots[1].x)\nend\non every change(t.v) do\n  print(\"v\", t.v)\nend\n\
         dots[0].x = 9\ndots[1].x = 9\nt.name[0] = \"q\"\nt.v[0] = 10"
    ));
    assert_eq!(out.unwrap(), "dot 9\nv [10, 2, 3]");
}

/// Filling an array that is a field takes as long as filling a variable: the
/// field is taken out, not copied.
#[test]
fn a_loop_that_fills_a_field_copies_nothing() {
    let fill = |n: usize| {
        let mut it = Interp::new();
        it.run(&format!("x = {{v = zeros({n})}}")).unwrap_or_else(|e| panic!("{}", e.msg));
        let start = std::time::Instant::now();
        it.run(&format!("for i = 0:{}\n  x.v[i] = i\nend", n - 1)).unwrap_or_else(|e| panic!("{}", e.msg));
        start.elapsed().as_secs_f64()
    };
    fill(2_000);
    let (small, large) = (fill(5_000), fill(80_000));
    // 16 times the elements; copying would make it 256 times the work.
    assert!(large < 80.0 * small, "{small} s for 5000, {large} s for 80000");
}

#[test]
fn comparing_a_place_is_no_assignment() {
    after("q = dots[1].x == 3\nw = r.x[1] == 2", "(q, w)", "(true, true)");
}
