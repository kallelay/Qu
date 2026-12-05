//! A function that changes a module-level name without declaring it `global`
//! gets its own copy; the caller's value stays exactly as it was. Every
//! in-place write path used to leave the caller's variable holding `false`.
//! Expected values are written out by hand.

use qu_interp::{Interp, Value};

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn vec_of(it: &Interp, n: &str) -> Vec<f64> {
    match it.get(n) {
        Some(Value::Vec(v)) => v.to_vec(),
        other => panic!("`{n}` is {other:?}"),
    }
}

fn num_of(it: &Interp, n: &str) -> f64 {
    match it.get(n) {
        Some(Value::Num(v)) => *v,
        other => panic!("`{n}` is {other:?}"),
    }
}

fn str_of(it: &Interp, n: &str) -> String {
    match it.get(n) {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("`{n}` is {other:?}"),
    }
}

/// `w = [1, 2, 3]`, then `f` runs `body` and returns `w`.
fn with_w(body: &str) -> Interp {
    run(&format!(
        "w = [1, 2, 3]\nfunction f()\n    {body}\n    return w\nend function\nr = f()\n"
    ))
}

fn check(body: &str, inside: &[f64]) {
    let it = with_w(body);
    assert_eq!(vec_of(&it, "r"), inside, "value seen inside, for `{body}`");
    assert_eq!(vec_of(&it, "w"), vec![1.0, 2.0, 3.0], "caller's value, for `{body}`");
}

#[test]
fn element_write_copies() {
    check("w[0] = 99", &[99.0, 2.0, 3.0]);
}

#[test]
fn element_compound_write_copies() {
    check("w[0] += 10", &[11.0, 2.0, 3.0]);
}

#[test]
fn compound_assign_copies() {
    check("w += 1", &[2.0, 3.0, 4.0]);
}

#[test]
fn slice_write_copies() {
    check("w[0:1] = [7, 8]", &[7.0, 8.0, 3.0]);
}

#[test]
fn self_append_copies() {
    check("w = append(w, 4)", &[1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn in_place_method_copies() {
    let it = run("w = [3, 1, 2]\nfunction f()\n    @w.sort()\n    return w\nend function\nr = f()\n");
    assert_eq!(vec_of(&it, "r"), vec![1.0, 2.0, 3.0]);
    assert_eq!(vec_of(&it, "w"), vec![3.0, 1.0, 2.0]);
}

#[test]
fn scalar_compound_copies() {
    let it = run("t = 5\nfunction f()\n    t += 1\n    return t\nend function\nr = f()\n");
    assert_eq!(num_of(&it, "r"), 6.0);
    assert_eq!(num_of(&it, "t"), 5.0);
}

#[test]
fn string_concat_copies() {
    let it = run("s = \"ab\"\nfunction f()\n    s = s + \"cd\"\n    return s\nend function\nr = f()\n");
    assert_eq!(str_of(&it, "r"), "abcd");
    assert_eq!(str_of(&it, "s"), "ab");
}

#[test]
fn dict_set_copies() {
    let it = run(
        "d = dict()\nd = set(d, \"a\", 1)\nfunction f()\n    d = set(d, \"b\", 2)\n    return len(d)\nend function\n\
         inside = f()\nafter = len(d)\n",
    );
    assert_eq!(num_of(&it, "inside"), 2.0);
    assert_eq!(num_of(&it, "after"), 1.0);
}

#[test]
fn matrix_write_copies() {
    let it = run(
        "M = [1, 2; 3, 4]\nfunction f()\n    M[0, 0] = 99\n    return M[0, 0]\nend function\n\
         inside = f()\nafter = M[0, 0]\n",
    );
    assert_eq!(num_of(&it, "inside"), 99.0);
    assert_eq!(num_of(&it, "after"), 1.0);
}

#[test]
fn a_second_write_in_the_same_call_uses_the_local_copy() {
    check("w[0] = 7\n    w[1] = 8\n    w += 1", &[8.0, 9.0, 4.0]);
}

#[test]
fn repeated_and_nested_calls_start_from_the_untouched_global() {
    let it = run(
        "w = [1, 2]\nfunction g()\n    w[1] += 5\n    return w\nend function\n\
         function f()\n    a = g()\n    b = g()\n    return b\nend function\nr = f()\n",
    );
    assert_eq!(vec_of(&it, "r"), vec![1.0, 7.0]);
    assert_eq!(vec_of(&it, "w"), vec![1.0, 2.0]);
}

#[test]
fn global_declaration_still_writes_through() {
    let it = run(
        "t = 5\nw = [1, 2]\nfunction f()\n    global t, w\n    t += 1\n    w[0] += 1\n    w = append(w, 0)\nend function\nf()\nf()\n",
    );
    assert_eq!(num_of(&it, "t"), 7.0);
    assert_eq!(vec_of(&it, "w"), vec![3.0, 2.0, 0.0, 0.0]);
}

#[test]
fn parameters_are_still_copies() {
    let it = run("function f(v)\n    v[0] = 99\n    return v\nend function\nw = [1, 2]\nr = f(w)\n");
    assert_eq!(vec_of(&it, "r"), vec![99.0, 2.0]);
    assert_eq!(vec_of(&it, "w"), vec![1.0, 2.0]);
}

#[test]
fn top_level_writes_are_unchanged() {
    let it = run("w = [1, 2]\nw[0] = 5\nw += 1\nw = append(w, 9)\n");
    assert_eq!(vec_of(&it, "w"), vec![6.0, 3.0, 9.0]);
}

#[test]
fn parallel_for_inside_a_function_does_not_write_the_global() {
    let it = run(
        "w = [0, 0, 0, 0]\nfunction f()\n    parallel for i in 0 to 3\n        w[i] = i + 1\n    end parallel\n    return w\nend function\nr = f()\n",
    );
    assert_eq!(vec_of(&it, "r"), vec![1.0, 2.0, 3.0, 4.0]);
    assert_eq!(vec_of(&it, "w"), vec![0.0, 0.0, 0.0, 0.0]);
}
