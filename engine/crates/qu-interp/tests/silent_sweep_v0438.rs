//! v0.4.38 silent-wrong-answer sweep: input that should error, or carry
//! its unit and time origin, used to return a plausible wrong value.

use qu_interp::Interp;

fn out(src: &str) -> String {
    let mut it = Interp::new();
    if let Err(err) = it.run(src) {
        panic!("{src}\n-> {}", err.msg);
    }
    it.out.trim_end().replace("\r\n", "\n")
}

#[track_caller]
fn fails(src: &str, part: &str) {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("should fail: {src}"),
        Err(err) => assert!(err.msg.contains(part), "{src}\n-> {}", err.msg),
    }
}

// ---- 4: a failed compound assignment leaves the variable alone ----

#[test]
fn failed_compound_assignment_in_try_leaves_the_variable_as_it_was() {
    // A tuple is not a number: `x += (1, 2)` fails. It used to leave `x`
    // holding the placeholder `false`.
    let src = "x = 5\ntry\n  x += (1, 2)\ncatch err\n  print(\"caught\")\nend\nprint(x)";
    assert_eq!(out(src), "caught\n5");
    // A same-length-only vector update that fails also keeps the vector.
    let src = "v = [1, 2, 3]\ntry\n  v += [1, 2]\ncatch err\n  print(\"caught\")\nend\nprint(v)";
    assert_eq!(out(src), "caught\n[1, 2, 3]");
}

#[test]
fn compound_assignment_with_text_is_the_same_as_writing_it_out() {
    // `x += "a"` is `x = x + "a"`: both give the text "5a".
    assert_eq!(out("x = 5\nx += \"a\"\nprint(x)"), "5a");
    assert_eq!(out("x = 5\nx = x + \"a\"\nprint(x)"), "5a");
}

#[test]
fn in_place_vector_updates_still_work() {
    assert_eq!(out("v = [1, 2, 3]\nv += 1\nv *= [2, 2, 2]\nprint(v)"), "[4, 6, 8]");
}

// ---- 5: format specs ----

#[test]
fn percent_format_multiplies_by_100() {
    assert_eq!(out("x = 0.256\nprint(\"{x:.1%}|{x:%}|{x:.0%}\")"), "25.6%|25.60%|26%");
    assert_eq!(out("x = -0.0049\nprint(\"{x:.1%}\")"), "-0.5%");
}

#[test]
fn width_sign_fill_and_precision_are_honoured_together() {
    let src = "y = 3.14159\n\
               print(\"[{y:8.3f}] [{y:08.3f}] [{y:+.2f}] [{y:<8.1f}] [{y:^9.2f}] [{y:*>9.1f}]\")";
    assert_eq!(
        out(src),
        "[   3.142] [0003.142] [+3.14] [3.1     ] [  3.14   ] [******3.1]"
    );
    assert_eq!(out("s = \"ab\"\nprint(\"[{s:>5}] [{s:<5}] [{s:^6}]\")"), "[   ab] [ab   ] [  ab  ]");
}

#[test]
fn integer_radix_types_and_grouping() {
    let src = "n = 255\nbig = 1234567.891\nprint(\"{n:x} {n:04X} {n:b} {n:o} {n:6d} {big:,.2f}\")";
    assert_eq!(out(src), "ff 00FF 11111111 377    255 1,234,567.89");
    fails("x = 2.5\ns = \"{x:x}\"", "whole number");
}

#[test]
fn an_unknown_format_spec_is_an_error_naming_what_is_supported() {
    fails("y = 1.5\ns = \"{y:.2q}\"", "not understood");
    fails("y = 1.5\ns = \"{y:.2q}\"", "{x:.1%}");
}

#[test]
fn the_old_specs_are_unchanged() {
    assert_eq!(
        out("y = 2.5\nprint(\"{y:.2f}|{y:.1e}|{y:.3g}|{y}\")"),
        "2.50|2.5e+00|2.5|2.5"
    );
}

// ---- 7: bit builtins past 2^53 ----

#[test]
fn bit_builtins_refuse_numbers_that_have_already_lost_their_low_bits() {
    fails("x = bitor(2^53 + 2, 1)", "limit 2^53");
    fails("x = bitand(2^62, 2^62)", "limit 2^53");
    fails("x = bitxor(1, 2^60)", "limit 2^53");
    fails("x = bitcmp(2^60)", "limit 2^53");
    fails("x = bitor(2^60, 1)", "floor(x / 2^32)");
    assert_eq!(
        out("print(bitand(255, 15)); print(bitxor(5, 1)); print(bitcmp(5)); print(bitor(2^53, 0))"),
        "15\n4\n-6\n9007199254740992"
    );
}

// ---- 10: append to an empty array ----

#[test]
fn appending_a_bool_to_an_empty_array_starts_a_mask() {
    assert_eq!(out("a = append([], true)\nprint(a)\nprint(type(a))"), "[T]\nmask");
    // the in-place spelling takes the same route
    assert_eq!(
        out("h = []\nh = append(h, true)\nh = append(h, false)\nprint(h)\nprint(type(h))"),
        "[T, F]\nmask"
    );
    // numbers still make a vector
    assert_eq!(out("h = []\nh = append(h, 2.5)\nprint(type(h))"), "vector");
    assert_eq!(out("print(append([1, 2], true))"), "[1, 2, 1]");
}

// ---- 3 and 9: a signal keeps what it knows ----

const S: &str = "s = signal_unit(signal(0:9, 10), \"V\")\ns = set_start_time(s, 5)\n";

#[test]
fn printing_a_signal_shows_its_unit_and_start_time() {
    assert_eq!(out(&format!("{S}print(s)")), "signal(Fs=10, unit=V, t0=5) [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]");
    // an unannotated signal prints as it always did
    assert_eq!(out("print(signal(0:2, 10))"), "signal(Fs=10) [0, 1, 2]");
}

#[test]
fn smoothers_and_filters_keep_the_signal_metadata() {
    for call in ["medfilt(s, 3)", "smooth(s, 3)", "savgol(s, 5, 2)", "detrend(s)", "conv(s, [0.5, 0.5], mode=\"same\")"] {
        let src = format!("{S}r = {call}\nprint(type(r))\nprint(r.unit)\nprint(r.t0)\nprint(r.Fs)\nprint(len(r))");
        assert_eq!(out(&src), "signal\nV\n5\n10\n10", "{call}");
    }
}

#[test]
fn full_and_valid_convolution_stay_plain_vectors() {
    // They change the length and where sample 0 sits, so no axis is kept.
    assert_eq!(out(&format!("{S}print(type(conv(s, [1, 1])))")), "vector");
    assert_eq!(out(&format!("{S}print(type(conv(s, [1, 1], mode=\"valid\")))")), "vector");
}

#[test]
fn a_plain_vector_through_the_same_functions_is_still_a_vector() {
    for call in ["medfilt(x, 3)", "smooth(x, 3)", "detrend(x)", "conv(x, [1, 1], mode=\"same\")"] {
        assert_eq!(out(&format!("x = 0:9\nprint(type({call}))")), "vector", "{call}");
    }
}

// ---- 6: already correct, pinned ----

#[test]
fn extra_positional_arguments_are_refused() {
    fails("x = sqrt(4, 5)", "would be silently ignored");
    fails("x = abs(1, 2)", "would be silently ignored");
    fails("x = bitand(1, 3, 5)", "would be silently ignored");
}
