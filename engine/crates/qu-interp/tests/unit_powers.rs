//! v0.4.51: whole-number powers of quantities, `hypot` with units, and the
//! hint of `as <unit>`.

use qu_interp::{display_value, Interp};

fn show(src: &str, name: &str) -> String {
    let mut it = Interp::new();
    if let Err(err) = it.run(src) {
        panic!("{src}\n-> {}", err.msg);
    }
    display_value(it.get(name).unwrap_or_else(|| panic!("no `{name}` after {src}")))
}

#[track_caller]
fn is(src: &str, name: &str, want: &str) {
    assert_eq!(show(src, name), want, "{src}");
}

#[track_caller]
fn fails(src: &str, part: &str) {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => panic!("should fail: {src}"),
        Err(err) => assert!(err.msg.contains(part), "{src}\n-> {}", err.msg),
    }
}

/// The parse error of `src`, or a panic.
#[track_caller]
fn parse_fails(src: &str, want: &str) {
    match qu_syntax::parse(src) {
        Ok(_) => panic!("should not parse: {src}"),
        Err(err) => assert_eq!(err.msg, want, "{src}"),
    }
}

const M: &str = "m means meter\n";

#[test]
fn a_length_squared_is_an_area() {
    is(&format!("{M}y = (3 m)^2"), "y", "9 m^2");
    is(&format!("{M}r = 3 m\ny = r^2 == r*r"), "y", "true");
    is(&format!("{M}r = 3 m\ny = r**2"), "y", "9 m^2");
    is(&format!("{M}r = [1 m, 2 m]\ny = all(r.^2 == r.*r)"), "y", "true");
    is(&format!("{M}r = [1 m, 2 m]\ny = r^2"), "y", "[1, 4] m^2");
}

#[test]
fn everyday_formulas() {
    is("v = [1 V, 2 V]\ny = v.^2 / (50 Ohm)", "y", "[0.02, 0.08] W");
    is(
        "units(\"mechanical\")\nv = (3 m)/(1 s)\ny = 0.5 * (2 kg) * v^2",
        "y",
        "9 J",
    );
}

#[test]
fn exponent_zero_minus_one_and_a_half() {
    is("x = 4 V\ny = x^0", "y", "1");
    is("x = 4 V\ny = x^-1 == 1/x", "y", "true");
    is(&format!("{M}r = 3 m\ny = (r*r)^0.5"), "y", "3 m");
    is("x = 4 V\ny = (x^-1)^-1", "y", "4 V");
}

#[test]
fn the_spelling_after_in_does_not_change_the_power() {
    is("a = (4 V in mV)^2\ny = a == (4 V)^2", "y", "true");
}

#[test]
fn a_unit_literal_directly_before_a_power_is_refused() {
    parse_fails(
        "a = 3 m^2",
        "`3 m^2` is unclear: write (3 m)^2 for 9 m^2, or 3 * (1 m)^2 for 3 m^2",
    );
    parse_fails(
        "a = 3 m**2",
        "`3 m**2` is unclear: write (3 m)**2 for 9 m^2, or 3 * (1 m)**2 for 3 m^2",
    );
    parse_fails(
        "a = [1 V, 2 V^2]",
        "`2 V^2` is unclear: write (2 V)^2 for 4 V^2, or 2 * (1 V)^2 for 2 V^2",
    );
    assert!(qu_syntax::parse("a = -5 kHz.^2").is_err());
    assert!(qu_syntax::parse("a = (3 m)^2\nb = 9.81 m/s^2").is_ok());
    // Unit words that are plain numbers have one reading and still work.
    is("y = 2k^2", "y", "4000000");
    is("y = 2 KiB^2 == 2048^2", "y", "true");
}

#[test]
fn powers_that_have_no_unit_are_errors() {
    fails(
        "x = 2 V\ny = x^0.5",
        "x^0.5 would need the unit V^0.5, and units have whole powers only -- divide first: (x / (1 V))^0.5",
    );
    fails("x = 2 V\ny = x^[1, 2]", "the exponent of a quantity must be one number");
    fails("x = [1 V, 2 V]\ny = x.^[1, 2]", "the exponent of a quantity must be one number");
    fails("y = 2^(3 V)", "`^`");
    fails("y = (5 degC)^2", "temperature");
    fails("x = [1 V]\ny = x^1000", "overflows");
    fails("x = 1 V\ny = x^(2 V)", "`^`");
}

#[test]
fn compound_assignment_loops_and_interpolation() {
    is("v = 3 V\nv ^= 2\ny = v / (1 V)", "y", "9 V");
    is(
        "r = 2 V\ns = 0 V * (1 V)\nfor i in range(1, 3)\n  s += r^2\nend\ny = s == 12 V * (1 V)",
        "y",
        "true",
    );
    is("r = 2 V\nq = [r^2 for i in range(1, 2)]\ny = q[1] == r*r", "y", "true");
    is(&format!("{M}r = 2 m\ny = \"{{r^2}}\""), "y", "4 m^2");
}

#[test]
fn plain_numbers_are_unchanged() {
    is("y = -2^2", "y", "-4");
    is("y = 2^3^2", "y", "512");
    is("y = 2^-1", "y", "0.5");
}

#[test]
fn complex_and_matrix_quantities() {
    is("z = (1 + 2i) * (1 V)\ny = z^2 == z*z", "y", "true");
    is("A = [1 V, 2 V; 3 V, 4 V]\ny = all(A^2 == A*A)", "y", "true");
}

#[test]
fn hypot_keeps_one_unit_and_refuses_two() {
    is("y = hypot(3 V, 4 V)", "y", "5 V");
    is("y = hypot(3 V, 4000 mV)", "y", "5 V");
    is("y = hypot([3 V, 6 V], [4 V, 8 V])", "y", "[5, 10] V");
    is("y = hypot((3 V in mV), 4 V)", "y", "5 V");
    is("y = hypot(3, 4)", "y", "5");
    fails("y = hypot(3 V, 4 A)", "hypot needs both arguments in the same unit (or both plain numbers), got 3 V and 4 A");
    fails("y = hypot(3 V, 4)", "got 3 V and 4");
    fails("y = hypot(3 degC, 4 degC)", "temperatures");
}

#[test]
fn as_a_unit_points_to_in() {
    fails("x = 1234 mV\ny = x as V", "o convert to a unit write `x in V`.");
    fails("x = 5 km\ny = x as m", "o convert to a unit write `x in m`.");
    let mut it = Interp::new();
    let err = it.run("x = 5\ny = x as banana").unwrap_err();
    assert!(!err.msg.contains("convert to a unit"), "{}", err.msg);
    assert!(!err.msg.contains("not implemented either"), "{}", err.msg);
}

#[test]
fn a_power_of_a_temperature_literal_keeps_its_own_error() {
    // Neither `(5 degC)^2` nor `5 * (1 degC)^2` works, so neither is offered.
    for src in ["x = 5 degC^2", "x = (5 degC)^2", "x = 5 degF**2"] {
        fails(src, "is not defined on a temperature");
    }
}
