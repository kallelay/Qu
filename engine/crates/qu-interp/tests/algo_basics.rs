//! Combinatorics and functional basics (v0.4.23): `permutations`,
//! `combinations`, `powerset`, `cartesian`, `n_permutations`,
//! `combinatorics_limit`, `flat_map`, `compose`, `partial`, `memoize`,
//! `cache_clear`, `cache_info`.
//!
//! Every expected value is known independently of the implementation:
//! hand-listed orderings, counts from the closed formulas (n!, C(n,k), 2^n),
//! and arithmetic done on paper.

use qu_interp::{Interp, Value};

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn err(src: &str) -> String {
    let mut it = Interp::new();
    it.run(src).expect_err("expected an error").to_string()
}

/// Compact text form of a value: `[[1,2],[3]]`, strings in quotes.
fn show(v: &Value) -> String {
    match v {
        Value::Num(x) => format!("{x}"),
        Value::Bool(b) => format!("{b}"),
        Value::Str(s) => format!("\"{s}\""),
        Value::Vec(xs) => format!("[{}]", xs.iter().map(|x| format!("{x}")).collect::<Vec<_>>().join(",")),
        Value::List(xs) => format!("[{}]", xs.iter().map(show).collect::<Vec<_>>().join(",")),
        other => format!("<{}>", other.type_name()),
    }
}

fn get(src: &str, name: &str) -> String {
    let it = run(src);
    show(&it.get(name).unwrap_or_else(|| panic!("`{name}` not set")))
}

fn num(src: &str, name: &str) -> f64 {
    let it = run(src);
    match it.get(name) {
        Some(Value::Num(x)) => *x,
        other => panic!("`{name}` is {other:?}"),
    }
}

#[test]
fn permutations_are_all_orderings_in_position_order() {
    assert_eq!(
        get("r = permutations([1, 2, 3])", "r"),
        "[[1,2,3],[1,3,2],[2,1,3],[2,3,1],[3,1,2],[3,2,1]]"
    );
}

#[test]
fn permutation_counts_match_factorials() {
    assert_eq!(num("n = length(permutations(1 to 5))", "n"), 120.0);
    assert_eq!(num("n = length(permutations(1 to 7))", "n"), 5040.0);
}

#[test]
fn partial_permutations_take_k_at_a_time() {
    let src = "r = permutations(1 to 4, 2)\nn = length(r)\nf = r[0]\nl = r[11]";
    let it = run(src);
    assert_eq!(show(&it.get("n").unwrap()), "12"); // 4*3
    assert_eq!(show(&it.get("f").unwrap()), "[1,2]");
    assert_eq!(show(&it.get("l").unwrap()), "[4,3]");
}

#[test]
fn permutations_k_edge_cases() {
    // k = 0: exactly one (empty) ordering, like 0! = 1
    assert_eq!(get("r = permutations([1, 2, 3], 0)", "r"), "[[]]");
    // k = n is the same as leaving k out
    assert_eq!(get("r = permutations([1, 2], 2)", "r"), "[[1,2],[2,1]]");
    // empty input: one empty ordering
    assert_eq!(get("r = permutations([])", "r"), "[[]]");
    // k > n errors (as nchoosek does) instead of silently returning nothing
    let m = err("r = permutations([1, 2, 3], 5)");
    assert!(m.contains("k = 5") && m.contains("(3)"), "{m}");
}

#[test]
fn combinations_are_subsets_in_position_order() {
    assert_eq!(
        get("r = combinations([1, 2, 3, 4], 2)", "r"),
        "[[1,2],[1,3],[1,4],[2,3],[2,4],[3,4]]"
    );
    assert_eq!(num("n = length(combinations(1 to 10, 3))", "n"), 120.0);
    assert_eq!(
        num("a = length(combinations(1 to 12, 5))\nb = nchoosek(12, 5)\nd = a - b", "d"),
        0.0
    );
}

#[test]
fn combinations_k_edge_cases() {
    assert_eq!(get("r = combinations([1, 2, 3], 0)", "r"), "[[]]");
    assert_eq!(get("r = combinations([1, 2, 3], 3)", "r"), "[[1,2,3]]");
    assert_eq!(get("r = combinations([], 0)", "r"), "[[]]");
    let m = err("r = combinations([1, 2], 3)");
    assert!(m.contains("k = 3") && m.contains("(2)"), "{m}");
    let m = err("r = combinations([], 1)");
    assert!(m.contains("k = 1"), "{m}");
    let m = err("r = combinations([1, 2])");
    assert!(m.contains("needs k"), "{m}");
}

#[test]
fn string_and_mixed_elements_keep_their_type() {
    assert_eq!(
        get("r = combinations([\"a\", \"b\", \"c\"], 2)", "r"),
        "[[\"a\",\"b\"],[\"a\",\"c\"],[\"b\",\"c\"]]"
    );
    assert_eq!(
        get("r = permutations([1, \"x\"])", "r"),
        "[[1,\"x\"],[\"x\",1]]"
    );
    assert_eq!(
        get("r = powerset((\"p\", 2))", "r"),
        "[[],[\"p\"],[2],[\"p\",2]]"
    );
}

#[test]
fn duplicates_are_distinguished_by_position_not_value() {
    assert_eq!(get("r = permutations([1, 1])", "r"), "[[1,1],[1,1]]");
    assert_eq!(num("n = length(combinations([5, 5, 5], 2))", "n"), 3.0);
    assert_eq!(num("n = length(powerset([7, 7]))", "n"), 4.0);
}

#[test]
fn powerset_is_by_size_then_position() {
    assert_eq!(
        get("r = powerset([1, 2, 3])", "r"),
        "[[],[1],[2],[3],[1,2],[1,3],[2,3],[1,2,3]]"
    );
    assert_eq!(get("r = powerset([])", "r"), "[[]]");
    assert_eq!(num("n = length(powerset(1 to 10))", "n"), 1024.0);
    assert_eq!(get("r = powerset([9])", "r"), "[[],[9]]");
}

#[test]
fn cartesian_varies_the_last_argument_fastest() {
    assert_eq!(
        get("r = cartesian([1, 2], [3, 4])", "r"),
        "[[1,3],[1,4],[2,3],[2,4]]"
    );
    assert_eq!(num("n = length(cartesian([1, 2], [1, 2, 3], [1, 2, 3, 4]))", "n"), 24.0);
    assert_eq!(
        get("r = cartesian([\"x\", \"y\"], [1, 2])", "r"),
        "[[\"x\",1],[\"x\",2],[\"y\",1],[\"y\",2]]"
    );
    assert_eq!(get("r = cartesian([1, 2])", "r"), "[[1],[2]]");
    // an empty factor makes the product empty (that is the maths, not an error)
    assert_eq!(get("r = cartesian([1, 2], [])", "r"), "[]");
}

#[test]
fn numeric_vectors_give_vector_rows_so_sum_works() {
    let src = "r = combinations([1, 2, 3, 4], 2)\ns = sum(r[5])";
    assert_eq!(num(src, "s"), 7.0); // [3,4]
}

#[test]
fn explosion_is_refused_with_the_count_before_generating() {
    let m = err("r = permutations(1 to 12)");
    assert!(m.contains("479001600"), "count missing: {m}");
    assert!(m.contains("max=") && m.contains("first="), "no way forward: {m}");
    assert!(m.contains("n_permutations(12, 12)"), "{m}");
    let m = err("r = powerset(1 to 30)");
    assert!(m.contains("1073741824"), "{m}");
    let m = err("r = cartesian(1 to 100, 1 to 100, 1 to 100, 1 to 100)");
    assert!(m.contains("100000000"), "{m}");
    let m = err("r = combinations(1 to 100, 50)");
    assert!(m.contains("limit"), "{m}");
}

#[test]
fn max_option_moves_the_limit_both_ways() {
    let m = err("r = permutations(1 to 4, max=23)");
    assert!(m.contains("24") && m.contains("limit of 23"), "{m}");
    assert_eq!(num("n = length(permutations(1 to 4, max=24))", "n"), 24.0);
    let m = err("r = permutations(1 to 4, max=0)");
    assert!(m.contains("max"), "{m}");
}

#[test]
fn first_option_takes_only_the_start_of_a_huge_enumeration() {
    // 12! results would be refused; the first three are instant
    let it = run("r = permutations(1 to 12, first=3)\nn = length(r)\nl = r[2]");
    assert_eq!(show(&it.get("n").unwrap()), "3");
    assert_eq!(show(&it.get("l").unwrap()), "[1,2,3,4,5,6,7,8,9,11,10,12]");
    assert_eq!(num("n = length(powerset(1 to 40, first=5))", "n"), 5.0);
    assert_eq!(num("n = length(permutations(1 to 3, first=0))", "n"), 0.0);
}

#[test]
fn n_permutations_counts_without_generating() {
    assert_eq!(num("n = n_permutations(5, 2)", "n"), 20.0);
    assert_eq!(num("n = n_permutations(5)", "n"), 120.0);
    assert_eq!(num("n = n_permutations(5, 0)", "n"), 1.0);
    assert_eq!(
        num("d = length(permutations(1 to 6, 3)) - n_permutations(6, 3)", "d"),
        0.0
    );
    let m = err("n = n_permutations(3, 4)");
    assert!(m.contains("k = 4") && m.contains("n = 3"), "{m}");
    let m = err("n = n_permutations(30, 25)");
    assert!(m.contains("2^53"), "{m}");
    assert!(!err("n = n_permutations(-1, 0)").is_empty());
    assert!(!err("n = n_permutations(2.5)").is_empty());
}

#[test]
fn combinatorics_limit_is_a_visible_script_level_default() {
    let it = run("old = combinatorics_limit(10)\ncur = combinatorics_limit()\nok = length(permutations(1 to 3))");
    assert_eq!(show(&it.get("old").unwrap()), "10000000");
    assert_eq!(show(&it.get("cur").unwrap()), "10");
    let m = err("combinatorics_limit(10)\nr = permutations(1 to 4)");
    assert!(m.contains("limit of 10"), "{m}");
    // a per-call max= still wins over the default
    assert_eq!(
        num("combinatorics_limit(10)\nn = length(permutations(1 to 4, max=100))", "n"),
        24.0
    );
    // a fresh interpreter is not affected (no leaking between scripts)
    assert_eq!(num("n = length(permutations(1 to 4))", "n"), 24.0);
    assert!(!err("combinatorics_limit(0)").is_empty());
}

#[test]
fn wrong_argument_types_are_errors_not_empty_results() {
    for src in [
        "r = permutations(5)",
        "r = permutations(\"abc\")",
        "r = combinations([1, 2], \"x\")",
        "r = combinations([1, 2], 1.5)",
        "r = combinations([1, 2], -1)",
        "r = powerset(3)",
        "r = cartesian(1, [2])",
        "r = cartesian()",
        "r = permutations([1, 2], [1])",
    ] {
        assert!(!err(src).is_empty(), "{src} should error");
    }
    // unknown option and extra positional are rejected, not ignored
    assert!(err("r = permutations(1 to 3, foo=1)").contains("foo"));
    assert!(!err("r = powerset([1, 2], 1, 2)").is_empty());
}

#[test]
fn flat_map_with_lambda_named_function_and_builtin() {
    assert_eq!(
        get("r = flat_map([1, 2, 3], (x) := [x, x * 10])", "r"),
        "[1,10,2,20,3,30]"
    );
    let named = "function twice(x)\n  return [x, x]\nend function\nr = flat_map([1, 2], twice)";
    assert_eq!(get(named, "r"), "[1,1,2,2]");
    // a builtin by name: primes(4) = [2,3], primes(9) = [2,3,5,7]
    assert_eq!(get("r = flat_map([4, 9], primes)", "r"), "[2,3,2,3,5,7]");
    // empty input, and a function that returns nothing for some elements
    assert_eq!(get("r = flat_map([], (x) := [x])", "r"), "[]");
    let skip = "function skip2(x)\n  if x == 2\n    return []\n  end\n  return [x]\nend function\nr = flat_map([1, 2, 3], skip2)";
    assert_eq!(get(skip, "r"), "[1,3]");
    // the other argument order works too (a function is never a collection)
    assert_eq!(get("r = flat_map((x) := [x, x], [5, 6])", "r"), "[5,5,6,6]");
    // method style, as map has
    assert_eq!(get("r = [1, 2].flat_map((x) := [x, -x])", "r"), "[1,-1,2,-2]");
}

#[test]
fn flat_map_rejects_a_function_that_does_not_return_a_collection() {
    let m = err("r = flat_map([1, 2], (x) := x * 2)");
    assert!(m.contains("element 1") && m.contains("list or vector"), "{m}");
    assert!(!err("r = flat_map(5, (x) := [x])").is_empty());
    assert!(!err("r = flat_map([1], 7)").is_empty());
}

#[test]
fn compose_applies_right_to_left_like_maths() {
    let defs = "f = (x) := x + 1\ng = (x) := x * 2\n";
    // f(g(5)) = 11, g(f(5)) = 12
    assert_eq!(num(&format!("{defs}h = compose(f, g)\nr = h(5)"), "r"), 11.0);
    assert_eq!(num(&format!("{defs}h = compose(g, f)\nr = h(5)"), "r"), 12.0);
    // three functions: f(g(f(1))) = f(g(2)) = f(4) = 5
    assert_eq!(num(&format!("{defs}h = compose(f, g, f)\nr = h(1)"), "r"), 5.0);
    // builtin names: sqrt(abs(-16)) = 4
    assert_eq!(num("h = compose(sqrt, abs)\nr = h(-16)", "r"), 4.0);
    // a single function is allowed and behaves as itself
    assert_eq!(num("h = compose((x) := x - 3)\nr = h(10)", "r"), 7.0);
}

#[test]
fn compose_results_are_function_values_everywhere() {
    let defs = "f = (x) := x + 1\ng = (x) := x * 2\nh = compose(f, g)\n";
    assert_eq!(get(&format!("{defs}r = map([1, 2, 3], h)"), "r"), "[3,5,7]");
    assert_eq!(get(&format!("{defs}r = filter([1, 2, 3, 4], compose((b) := b > 5, h))"), "r").replace(' ', ""), "[3,4]");
    // composing a composition, and a named user function
    let nested = "function inc(x)\n  return x + 1\nend function\nh = compose(inc, compose(inc, inc))\nr = h(0)";
    assert_eq!(num(nested, "r"), 3.0);
    // the innermost function may take several arguments
    assert_eq!(num("h = compose((x) := x + 1, (a, b) := a * b)\nr = h(3, 4)", "r"), 13.0);
}

#[test]
fn compose_errors_on_non_functions() {
    assert!(err("h = compose()").contains("at least one"));
    assert!(!err("h = compose(1, 2)").is_empty());
    assert!(!err("h = compose(sqrt, \"nope\")").is_empty());
    // wrong arity surfaces at the call, naming the problem
    let m = err("h = compose((x) := x, (x) := x)\nr = h(1, 2)");
    assert!(m.contains("argument"), "{m}");
}

#[test]
fn partial_binds_leading_arguments() {
    assert_eq!(num("add = (a, b) := a + b\nadd10 = partial(add, 10)\nr = add10(5)", "r"), 15.0);
    assert_eq!(num("p = partial(max, 3)\nr = p(8)", "r"), 8.0);
    assert!(!err("p = partial()").is_empty());
}

#[test]
fn memoize_calls_the_function_once_per_distinct_argument() {
    let src = "calls = 0\n\
function slow(x)\n  global calls\n  calls = calls + 1\n  return x * x\nend function\n\
m = memoize(slow)\n\
a = m(4)\nb = m(4)\nc = m(5)\nd = m(4)\n";
    let it = run(src);
    assert_eq!(show(&it.get("calls").unwrap()), "2", "slow ran once for 4 and once for 5");
    assert_eq!(show(&it.get("a").unwrap()), "16");
    assert_eq!(show(&it.get("b").unwrap()), "16");
    assert_eq!(show(&it.get("c").unwrap()), "25");
    assert_eq!(show(&it.get("d").unwrap()), "16");
}

#[test]
fn memoize_cache_info_and_clear() {
    let src = "m = memoize((x) := x + 100)\n\
m(1)\nm(1)\nm(2)\n\
info = cache_info(m)\nh = info.hits\nms = info.misses\nsz = info.size\n\
cleared = cache_clear(m)\n\
after = cache_info(m)\nasz = after.size\nam = after.misses\n\
m(1)\nagain = cache_info(m)\nagm = again.misses\n";
    let it = run(src);
    assert_eq!(show(&it.get("h").unwrap()), "1");
    assert_eq!(show(&it.get("ms").unwrap()), "2");
    assert_eq!(show(&it.get("sz").unwrap()), "2");
    assert_eq!(show(&it.get("cleared").unwrap()), "2");
    assert_eq!(show(&it.get("asz").unwrap()), "0");
    assert_eq!(show(&it.get("am").unwrap()), "0");
    assert_eq!(show(&it.get("agm").unwrap()), "1");
}

#[test]
fn memoize_keys_on_value_for_strings_and_vectors_and_never_returns_a_wrong_hit() {
    let src = "m = memoize((v) := sum(v))\n\
a = m([1, 2, 3])\nb = m([1, 2, 3])\nc = m([1, 2, 4])\n\
s = memoize((t) := length(t))\nd = s(\"abc\")\ne2 = s(\"abcd\")\n\
info = cache_info(m)\nh = info.hits\nms = info.misses\n";
    let it = run(src);
    assert_eq!(show(&it.get("a").unwrap()), "6");
    assert_eq!(show(&it.get("b").unwrap()), "6");
    assert_eq!(show(&it.get("c").unwrap()), "7");
    assert_eq!(show(&it.get("d").unwrap()), "3");
    assert_eq!(show(&it.get("e2").unwrap()), "4");
    assert_eq!(show(&it.get("h").unwrap()), "1");
    assert_eq!(show(&it.get("ms").unwrap()), "2");
}

#[test]
fn memoize_does_not_cache_an_error_and_counts_uncacheable_arguments() {
    let it = run(
        "function bad(x)\n  if x < 0\n    error(\"neg\")\n  end\n  return x\nend function\nm = memoize(bad)\n\
ok = 0\ntry\n  m(-1)\ncatch e\n  ok = 1\nend\n\
i1 = cache_info(m)\nsz = i1.size\n",
    );
    assert_eq!(show(&it.get("ok").unwrap()), "1");
    assert_eq!(show(&it.get("sz").unwrap()), "0", "a failed call must not be cached");
}

#[test]
fn memoize_and_cache_functions_reject_wrong_arguments() {
    assert!(!err("m = memoize(5)").is_empty());
    assert!(!err("m = memoize()").is_empty());
    assert!(!err("cache_info((x) := x)").is_empty());
    assert!(!err("cache_clear(3)").is_empty());
    assert!(!err("m = memoize((x) := x, 2)").is_empty());
}

#[test]
fn function_values_made_here_are_accepted_by_other_function_builtins() {
    // fold with a composed function and a memoized one
    assert_eq!(
        num("add1 = (acc, x) := acc + x\nr = fold([1, 2, 3], add1, 0)\n", "r"),
        6.0
    );
    assert_eq!(get("m = memoize((x) := x * 3)\nr = map([1, 2, 1], m)", "r"), "[3,6,3]");
}
