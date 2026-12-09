//! Type suffixes on names: `$` text, `%` whole number, `!` decimal (v0.4.29).

use qu_interp::{Interp, Value};

fn out(src: &str) -> String {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("{e}\n--- script ---\n{src}"));
    it.out
}

fn lines(src: &str) -> Vec<String> {
    out(src).lines().filter(|l| !l.starts_with('·')).map(str::to_string).collect()
}

fn fails(src: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Err(e) => e.msg,
        Ok(()) => panic!("expected an error, got output {:?}\n--- script ---\n{src}", it.out),
    }
}

#[track_caller]
fn fails_with(src: &str, needle: &str) {
    let m = fails(src);
    assert!(m.contains(needle), "`{src}`: wanted `{needle}` in `{m}`");
}

#[test]
fn the_owners_example() {
    let got = lines(
        "count% = 3.7\nprint(count)\ncount% = count% + 1\nprint(count)\ntext$ = 42\nprint(text == \"42\")\n\
         gain! = \"2.5\"\nprint(gain + 1)\nraw = \"12.8\"\nn = raw%\nprint(n)\nprint(raw + \"x\")",
    );
    assert_eq!(got, ["4", "5", "true", "3.5", "13", "12.8x"]);
    fails_with("count% = \"abc\"", "\"abc\" is not a valid number");
    fails_with("g! = \"\"", "not a valid number");
    fails_with("x = \"abc\"\ny = x!", "not a valid number");
}

#[test]
fn plain_and_suffixed_names_are_one_variable_with_a_fixed_type() {
    assert_eq!(lines("count% = 1\ncount = 7\nprint(count, count%)"), ["7 7"]);
    fails_with("count% = 1\ncount = 2.5", "whole number");
    fails_with("count% = 1\ncount = \"7\"", "whole number");
    fails_with("count% = 1\ncount = true", "whole number");
    fails_with("count% = 1\ncount = none", "whole number");
    fails_with("count% = 1\ncount = [1, 2.5]", "whole number");
    fails_with("t$ = 1\nt = 5", "text");
    fails_with("g! = 1\ng = \"5\"", "decimal");
    fails_with("g! = 1\ng = 1i", "decimal");
    assert_eq!(lines("g! = 1\ng = 7\ng = 2.5\ng = 1/0\nprint(g)"), ["inf"]);
    // the failed assignment leaves the old value
    assert_eq!(lines("n% = 4\ntry\n n = 2.5\ncatch e\nend\nprint(n)"), ["4"]);
    // reading through another suffix converts without retyping
    assert_eq!(lines("n% = 4\ns = n$\nf = n!\nprint(s + \"!\", f)\nn = 5\nprint(n)"), ["4! 4", "5"]);
}

#[test]
fn a_second_suffix_on_one_variable_is_an_error() {
    fails_with("n% = 4\nn$ = 5", "cannot");
    fails_with("n% = 4\nn! = 5", "cannot");
    fails_with("n$ = 4\nn% = 5", "cannot");
    fails_with("v% = [1]\nv![0] = 2", "cannot");
    // the same suffix again is fine
    assert_eq!(lines("n% = 4\nn% = 5.5\nprint(n)"), ["6"]);
    // an untyped variable can take a suffix later
    assert_eq!(lines("x = \"abc\"\nx% = 3.2\nprint(x)"), ["3"]);
}

#[test]
fn nan_infinity_and_huge_numbers() {
    fails_with("n% = 0/0", "NaN");
    fails_with("n% = 1/0", "inf");
    fails_with("n% = \"nan\"", "NaN");
    fails_with("n% = 1\nn = 1/0", "whole number");
    fails_with("n% = 1e300", "too large");
    fails_with("n% = \"9007199254740993\"", "too large");
    assert_eq!(lines("n% = 9007199254740991\nprint(n)"), ["9007199254740991"]);
    fails_with("n% = 9007199254740991\nn += 1", "whole number");
    assert_eq!(lines("n% = -2.5\nprint(n)\nn% = 2.5\nprint(n)"), ["-3", "3"]);
}

#[test]
fn arrays_lists_matrices_and_signals_convert_element_by_element() {
    assert_eq!(lines("v% = [1.2, 2.7]\nprint(v)"), ["[1, 3]"]);
    assert_eq!(lines("l% = (\"1.2\", 2.7, true)\nprint(l)"), ["(1, 3, 1)"]);
    assert_eq!(lines("l$ = [1, 2.5]\nprint(l)"), ["(\"1\", \"2.5\")"]);
    assert_eq!(lines("l! = (\"1.5\", (\"2\",))\nprint(l)"), ["(1.5, (2))"]);
    assert_eq!(lines("m% = [1.2, 2.7; 3.5, 4]\nprint(m)"), ["[1, 3; 4, 4]"]);
    assert_eq!(lines("x = [1,2,3] > 1\nm% = x\nprint(m)"), ["[0, 1, 1]"]);
    fails_with("l% = (1, \"two\")", "\"two\" is not a valid number");
    fails_with("m$ = [1, 2; 3, 4]", "matrix");
    fails_with("r% = {a = 1}", "record");
    // a signal keeps its rate
    assert_eq!(lines("s = signal([1.2, 2.7], 100)\nn% = s\nprint(n)"), ["signal(Fs=100) [1, 3]"]);
    assert_eq!(lines("s = signal([1.2, 2.7], 100)\nn = s!\nprint(n)"), ["signal(Fs=100) [1.2, 2.7]"]);
    fails_with("s = signal([1, 2], 100)\nt$ = s", "signal");
}

#[test]
fn indexed_assignment() {
    assert_eq!(lines("v% = [1, 2, 3]\nv%[1] = 3.7\nprint(v)"), ["[1, 4, 3]"]);
    assert_eq!(lines("v = [1, 2, 3]\nv%[1] = \"3.7\"\nprint(v)"), ["[1, 4, 3]"]);
    fails_with("v = [1, 2, 3]\nv%[1] = 3.7\nv[0] = 2.5", "whole number");
    fails_with("v% = [1, 2, 3]\nv[0] /= 2", "whole number");
    fails_with("v% = [1, 2, 3]\nv[0:1] = [1, 2.5]", "whole number");
    assert_eq!(lines("v% = [1, 2, 3]\ntry\n v[0] = 2.5\ncatch e\nend\nprint(v)"), ["[1, 2, 3]"]);
    assert_eq!(lines("v% = [1, 2, 3]\nv%[0] += 0.6\nv[2] += 1\nprint(v)"), ["[2, 2, 4]"]);
    // the elements already there are never rounded behind the writer's back
    fails_with("v = [1.5, 2]\nv%[1] = 3", "1.5");
    assert_eq!(lines("m% = zeros(2, 2)\nm%[0, 1] = 1.7\nprint(m)"), ["[0, 2; 0, 0]"]);
    fails_with("m% = zeros(2, 2)\nm[0, 1] = 1.7", "whole number");
    fails_with("m% = zeros(2, 2)\nm[0, :] = [1, 1.7]", "whole number");
    assert_eq!(lines("l$ = (\"a\", \"b\")\nl$[0] = 42\nprint(l)"), ["(\"42\", \"b\")"]);
    fails_with("l$ = (\"a\",)\nl[0] = 42", "text");
    // reading an element converts only that element
    assert_eq!(lines("w = (\"1.7\", \"abc\")\nprint(w%[0] + 1)"), ["3"]);
}

#[test]
fn compound_append_and_dot_assignment() {
    assert_eq!(lines("n% = 1\nn += 2\nn% += 0.6\nn *= 2\nprint(n)"), ["8"]);
    fails_with("n% = 1\nn += 0.5", "whole number");
    fails_with("n% = 5\nn /= 2", "whole number");
    assert_eq!(lines("x = 2.5\nx% += 1\nprint(x)"), ["4"]);
    assert_eq!(lines("v% = [1]\nv = append(v, 2)\nprint(v)"), ["[1, 2]"]);
    fails_with("v% = [1]\nv = append(v, 2.5)", "whole number");
    assert_eq!(lines("l$ = (\"a\",)\nl = append(l, \"b\")\nprint(l)"), ["(\"a\", \"b\")"]);
    fails_with("l$ = (\"a\",)\nl = append(l, 2)", "text");
    assert_eq!(lines("s$ = \"a\"\ns = s + \"b\"\ns += \"c\"\nprint(s)"), ["abc"]);
    assert_eq!(lines("v% = [3, 1]\n@v.sort()\nprint(v)"), ["[1, 3]"]);
    fails_with("n% = 3\nn := 2.5", "whole number");
}

#[test]
fn loops_keep_the_type() {
    // the register fast path must not skip the check
    fails_with("n% = 0\nfor i = 1 to 10\n n = n + 0.5\nend for", "whole number");
    fails_with("n% = 0\nfor i = 1 to 10\n n += 0.5\nend for", "whole number");
    fails_with("n% = 0\nwhile n < 3\n n = n + 0.5\nend while", "whole number");
    fails_with("v% = zeros(4)\nfor i = 0 to 3\n v[i] = i / 2\nend for", "whole number");
    assert_eq!(lines("n = 0\nfor i = 1 to 4\n n% = n + 0.6\nend for\nprint(n)"), ["4"]);
    assert_eq!(lines("for i% = 0 to 1 step 0.6\n print(i)\nend for"), ["0", "1"]);
    assert_eq!(lines("for t$ in (1, 2)\n print(t + \"x\")\nend for"), ["1x", "2x"]);
    assert_eq!(lines("for x% in (\"1.6\",)\n print(x)\nend for x%"), ["2"]);
    fails_with("k% = 0\nfor k = 0 to 1 step 0.5\nend for", "whole number");
    fails_with("parallel for i% in 0 to 3\nend parallel", "suffix");
}

#[test]
fn parallel_for_keeps_the_type() {
    fails_with("v% = zeros(4)\nparallel for i in 0 to 3\n v[i] = i / 2\nend parallel", "whole number");
    assert_eq!(lines("v% = zeros(3)\nparallel for i in 0 to 2\n v%[i] = i * 1.6\nend parallel\nprint(v)"), ["[0, 2, 3]"]);
    fails_with("t% = 0\nparallel for i in 0 to 3 with reduce(+: t)\n t = t + 0.5\nend parallel", "whole number");
    fails_with("v = zeros(3)\nparallel for i in 0 to 2\n v%[i] = i\nend parallel", "before the loop");
}

#[test]
fn function_parameters_and_scope() {
    assert_eq!(lines("function f(n%, s$)\n return s + str(n + 1)\nend function\nprint(f(2.6, 7))"), ["74"]);
    assert_eq!(lines("g(n%) := n * 2\nfor i = 1 to 3\n x = g(1.4)\nend for\nprint(x, g(1.6))"), ["2 4"]);
    assert_eq!(lines("h = (n%) := n + 1\nprint(h(1.6))"), ["3"]);
    assert_eq!(lines("function f(n% = 2.6)\n return n\nend function\nprint(f())"), ["3"]);
    fails_with("function f(n%)\n n = 2.5\n return n\nend function\nf(1)", "whole number");
    fails_with("function f(n%)\n return n\nend function\nf(\"abc\")", "not a valid number");
    // a local is a different variable from the module one
    assert_eq!(lines("n% = 1\nfunction f()\n n = 2.5\n return n\nend function\nprint(f(), n)"), ["2.5 1"]);
    assert_eq!(lines("n = 1.5\nfunction f()\n n% = 2.5\n return n\nend function\nprint(f(), n)\nn = 0.5\nprint(n)"), ["3 1.5", "0.5"]);
    // `global` reaches the typed variable
    fails_with("n% = 1\nfunction f()\n global n\n n = 2.5\nend function\nf()", "whole number");
    assert_eq!(lines("function f()\n global n\n n% = 2.5\nend function\nf()\nprint(n)"), ["3"]);
    fails_with("function f()\n global n\n n% = 2.5\nend function\nf()\nn = 0.5", "whole number");
    // an element write or `+=` starts from the typed value, so keeps its type
    fails_with("v% = [1]\nfunction f()\n v[0] = 2.5\nend function\nf()", "whole number");
    fails_with("n% = 1\nfunction f()\n n += 0.5\nend function\nf()", "whole number");
    // the type does not outlive the call
    assert_eq!(lines("function f(a)\n if a then\n  x% = 1.5\n else\n  x = 1.5\n end if\n return x\nend function\nprint(f(true), f(false))"), ["2 1.5"]);
}

#[test]
fn ref_aliases_share_the_type() {
    fails_with("n% = 1\nref m = n\nm = 2.5", "whole number");
    fails_with("n = 1\nref m = n\nm% = 2\nn = 2.5", "whole number");
    fails_with("n% = 1\nm$ = \"a\"\nref m = n", "cannot");
}

#[test]
fn other_ways_of_writing_a_variable_are_checked() {
    fails_with("x% = 1\nlazy x = 2.5", "whole number");
    fails_with("x% = 1\nconst x = 2.5", "whole number");
    fails_with("x% = 1\nfor x in (2.5,)\nend for", "whole number");
    let p = std::env::temp_dir().join("qu_suffix_load.json").to_string_lossy().replace('\\', "/");
    fails_with(&format!("x = 2.5\ny = 1\nsave_all(\"{p}\")\nx% = 1\nload(\"{p}\")"), "whole number");
}

#[test]
fn fields_calls_and_other_places() {
    assert_eq!(lines("r = {n = \"2.6\"}\nprint(r.n% + 1)"), ["4"]);
    fails_with("r = {n = 1}\nr.n% = 2", "suffix");
    fails_with("x = abs%(1)", "function");
    fails_with("left$(\"abc\", 1)", "function");
    fails_with("a = {b = 1}\nx = a.b%(1)", "function");
    fails_with("const c% = 1", "suffix");
    fails_with("lazy c% = 1", "suffix");
    fails_with("ref c% = d", "suffix");
    fails_with("c% := 1\nc%(x) := x", "suffix");
    fails_with("function f%(x)\nend function", "suffix");
    fails_with("global n%", "suffix");
    fails_with("f(n%=1)", "suffix");
    fails_with("t = {n% = 1}", "suffix");
    fails_with("try\ncatch e$\nend", "suffix");
    fails_with("function f(n%: num)\nend function", "suffix");
}

#[test]
fn suffixes_need_no_space_and_leave_other_syntax_alone() {
    fails("x = 5!");
    fails("x = 50%");
    fails("x = 5$");
    fails("n = 1\nx = n %");
    fails("n = 1\nx = n $");
    fails("n = 1\nx = (n) %");
    fails_with("a = 7\nb = 2\nx = a%b", "mod");
    fails_with("a = 7\nx = a%2", "mod");
    fails_with("a = 7\nprint(a%2)", "mod");
    // `!=` is not-equal, spaced or not
    assert_eq!(lines("a = 1\nb = 2\nprint(a!=b)\nprint(a != 1)\nif a!=b then print(\"ne\") end if"), ["true", "false", "ne"]);
    assert_eq!(lines("a! = 1\nprint(a)\na!+= 1\nprint(a! !=2)"), ["1", "false"]);
}

#[test]
fn a_glued_not_equal_statement_is_refused_rather_than_ignored() {
    // `a!= 1` as a whole statement would silently compare and discard
    fails_with("a = 1\na!= 2", "a! = ");
    fails_with("a = 1\na!=2", "a != ");
    assert_eq!(lines("a! = 2\nprint(a)\na! += 1\nprint(a)"), ["2", "3"]);
    assert_eq!(lines("count%=3.6\ntext$=1\nprint(count, text, count%==4)"), ["4 1 true"]);
}

#[test]
fn strings_format_specs_math_and_units_are_untouched() {
    assert_eq!(lines("x = 0.5\nprint(\"100% of $HOME! {x:.2f}\")"), ["100% of $HOME! 0.50"]);
    assert_eq!(lines("x = 0.5\nprint(r\"a% b$ c! {x}\")"), ["a% b$ c! {x}"]);
    assert_eq!(lines("a = 2\nprint(\"$\\alpha = {a}$ \\$5\")"), ["$\\alpha = 2$ $5"]);
    assert_eq!(lines("n = \"2.6\"\nprint(\"{n%} {n!:.2f} {n% + 1} {n! != 1}\")"), ["3 2.60 4 true"]);
    assert_eq!(lines("f = 5 kHz\nprint(f! / 1000)"), ["5 Hz"]);
    assert_eq!(lines("v = [1.4 V, 2.6 V]\nw% = v\nprint(w)"), ["[1, 3] V"]);
    assert_eq!(lines("q = 1.5 V\nprint(q$ + \"!\")"), ["1.5 V!"]);
}

#[test]
fn suffixes_read_like_names() {
    assert_eq!(lines("v = [1.4, 2.6]\nprint(v%')\nprint(sum(v%))"), ["[1; 3]", "4"]);
    assert_eq!(lines("s = 5\nprint(s$.upper() + \"a\")"), ["5a"]);
    assert_eq!(lines("n = 2.6\nif n% == 3 then print(\"y\") end if\nprint n%"), ["y", "3"]);
    assert_eq!(lines("n = 2.6\nz = n% ^ 2\nprint(z, -n%)"), ["9 -3"]);
}

#[test]
fn on_handlers() {
    assert_eq!(lines("x% = 1\non change(x) do v\n print(v)\nend\nx% = 2.6\nx% = 3.4"), ["3"]);
    assert_eq!(lines("x = 1\non x% > 2 do print(\"hit\") end\nx = 2.4\nx = 2.6"), ["hit"]);
    fails_with("x = 1\non change(x%) do end", "suffix");
    fails_with("x = 1\non change(x) do v%\n print(v)\nend", "suffix");
    fails_with("x% = 1\non change(x) do\nend\nx = 2.5", "whole number");
    fails_with("x% = 1\ny = 0\non y > 0 do\n x = 2.5\nend\ny = 1", "whole number");
}

#[test]
fn repl_lines_echo_the_converted_value_and_keep_the_type() {
    let mut it = Interp::new();
    let echo = it.run_repl_line("n% = 3.7").unwrap().expect("echo");
    assert_eq!(echo.0, "n");
    assert!(matches!(echo.1, Value::Num(x) if x == 4.0));
    assert!(it.run_repl_line("n = 2.5").is_err());
    let echo = it.run_repl_line("n").unwrap().expect("echo");
    assert!(matches!(echo.1, Value::Num(x) if x == 4.0));
    assert!(it.run_repl_line("n$ = 1").is_err());
}
