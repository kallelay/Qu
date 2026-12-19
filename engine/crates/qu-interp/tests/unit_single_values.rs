//! v0.4.48: a single value with a unit is refused where the unit would be
//! lost silently (`sin(1 V)`, `exp(2 V)`), and a vector literal no longer
//! adopts the unit for a bare number (`[1 V, 2]`).

use qu_interp::Interp;

fn out(src: &str) -> String {
    let mut it = Interp::new();
    if let Err(err) = it.run(src) {
        panic!("{src}\n-> {}", err.msg);
    }
    it.out.trim_end().replace("\r\n", "\n")
}

#[track_caller]
fn fails_with(src: &str, parts: &[&str]) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("should fail: {src}"),
        Err(err) => {
            for p in parts {
                assert!(err.msg.contains(p), "{src}\n-> {}\n(missing `{p}`)", err.msg);
            }
            err.msg
        }
    }
}

// ------------------------------------------- transcendental functions refuse

#[test]
fn a_transcendental_function_of_a_physical_quantity_is_an_error() {
    for f in ["sin", "cos", "tan", "exp", "log", "log10", "log2", "asin", "acos", "atan", "sinh", "cosh", "tanh", "log1p", "expm1"] {
        // 0.5 V keeps asin/acos/atanh-style domains out of the picture: the
        // refusal comes before any number is looked at.
        fails_with(&format!("x = {f}(0.5 V)"), &[&format!("{f} needs a dimensionless or angle value"), "got 500 mV", "divide by a reference"]);
    }
}

#[test]
fn the_message_names_the_function_the_unit_and_the_fix() {
    fails_with(
        "x = sin(1 V)",
        &["sin needs a dimensionless or angle value, got 1 V; divide by a reference, e.g. `x / (1 V)`"],
    );
    fails_with("x = exp(2 Hz)", &["exp needs", "got 2 Hz", "`x / (1 Hz)`"]);
    fails_with("x = log(3 s)", &["log needs", "got 3 s"]);
}

#[test]
fn a_temperature_is_refused_with_its_own_fix() {
    fails_with("x = sin(1 degC)", &["sin needs a dimensionless or angle value", "got 1 degC", "x - 0 degC"]);
}

#[test]
fn an_array_with_a_unit_gets_the_same_message() {
    fails_with("x = sin([1 V, 2 V])", &["sin needs a dimensionless or angle value", "[1, 2] V"]);
    fails_with("x = exp([1 V, 2 V])", &["exp needs a dimensionless or angle value"]);
}

#[test]
fn angles_still_work_in_trig() {
    assert_eq!(out("print(sin(30 deg))"), "0.5");
    assert_eq!(out("print(sin(1 rad))"), "0.841471");
    assert_eq!(out("print(cos(0 deg))"), "1");
    assert_eq!(out("print(tan(45 deg))"), out("print(tan(0.785398163397448))"));
}

#[test]
fn dividing_by_a_reference_makes_the_value_plain_and_works() {
    assert_eq!(out("print(sin((1 V) / (1 V)))"), "0.841471");
    assert_eq!(out("x = 3 V\nprint(exp(x / (1 V)))"), "20.085537");
    // Quantities that cancel are plain numbers already.
    assert_eq!(out("print(exp(-(1 s) / (2 s)))"), "0.606531");
    assert_eq!(out("print(sin(2 * pi * (50 Hz) * (0.01 s)))"), out("print(sin(pi))"));
    assert_eq!(out("print(exp(-(1 ms) / (2 s)))"), "0.9995");
}

#[test]
fn plain_numbers_and_arrays_are_untouched() {
    assert_eq!(out("print(sin(0))"), "0");
    assert_eq!(out("print(exp(0))"), "1");
    assert_eq!(out("print(sin([0, 0]))"), "[0, 0]");
}

#[test]
fn atan2_needs_both_arguments_in_the_same_unit() {
    assert_eq!(out("print(atan2(1 V, 1 V))"), "0.785398");
    assert_eq!(out("print(atan2(1, 1))"), "0.785398");
    fails_with("x = atan2(1 V, 1 A)", &["atan2 needs both arguments in the same unit"]);
    fails_with("x = atan2(1 V, 1)", &["atan2 needs both arguments in the same unit"]);
}

// --------------------------------------------------------------------- sqrt

#[test]
fn sqrt_of_a_quantity_keeps_its_unit_when_the_result_has_one() {
    assert_eq!(out("x = sqrt((2 V) * (2 V))\nprint(x)"), "2 V");
    assert_eq!(out("x = sqrt(9 mV * 1 V)\nprint(type(x))"), "unit");
}

#[test]
fn sqrt_of_an_odd_dimension_is_what_it_always_was() {
    // A half-power unit cannot be held; the plain number is returned.
    assert_eq!(out("print(sqrt(4 V))"), "2");
    assert_eq!(out("print(sqrt(4 W))"), "2");
}

// ----------------------------------------------------------- list literals

#[test]
fn a_literal_with_a_quantity_and_a_bare_number_is_an_error() {
    for src in ["x = [1 V, 2]", "x = [0, 1 V]", "x = [1 V, 0]", "x = [1 V; 2]", "x = [1 V, true]", "x = [[1 V, 2], [3, 4]]"] {
        fails_with(src, &["this literal mixes a value in V with a bare number", "[1 V, 2 V]", "[1, 2] * (1 V)"]);
    }
    fails_with("x = [1 degC, 2]", &["mixes a value in degC with a bare number"]);
}

#[test]
fn a_bare_variable_beside_a_quantity_is_refused_too() {
    fails_with("offset = 2\nx = [1 V, offset]", &["bare number"]);
}

#[test]
fn a_literal_of_one_unit_still_works_and_converts_scales() {
    assert_eq!(out("print([1 V, 2 V])"), "[1, 2] V");
    assert_eq!(out("print([1 V, 500 mV])"), "[1, 0.5] V");
    assert_eq!(out("print([1, 2] * (1 V))"), "[1, 2] V");
    assert_eq!(out("print([1 degC, 2 degC])"), "[1, 2] degC");
}

#[test]
fn two_different_units_in_a_literal_are_still_an_error() {
    fails_with("x = [1 V, 2 A]", &["this literal mixes V and A"]);
}

#[test]
fn an_empty_array_and_plain_literals_are_untouched() {
    assert_eq!(out("print([1, 2, 3])"), "[1, 2, 3]");
    assert_eq!(out("print(append([], 1 V))"), "[1] V");
    assert_eq!(out("print([30 deg, 2])"), "[0.523599, 2]");
}

// ------------------------------------------------- unchanged, for the record

#[test]
fn already_correct_behaviour_does_not_change() {
    fails_with("x = 1 V + 2", &["cannot combine a V quantity and a plain number"]);
    fails_with("x = max(1 V, 2)", &["no unit"]);
    assert_eq!(out("print(1 V * 2 A)"), "2 W");
    assert_eq!(out("print(abs(-3 V))"), "3 V");
    assert_eq!(out("print(max(1 V, 2 V))"), "2 V");
}
