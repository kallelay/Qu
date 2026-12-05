//! `units("domain")` (v0.4.19): the default is untouched, the mechanical
//! domain adds kg, N, Pa, K, T with derived dimensions that check, and the
//! error and scoping rules.

use qu_interp::{Interp, Value, UNIT_DOMAINS};

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn err(src: &str) -> String {
    let mut it = Interp::new();
    it.run(src).expect_err("expected an error").to_string()
}

fn truth(it: &Interp, n: &str) -> bool {
    match it.get(n) {
        Some(Value::Bool(b)) => *b,
        other => panic!("`{n}` is {other:?}"),
    }
}

fn text(it: &Interp, n: &str) -> String {
    match it.get(n) {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("`{n}` is {other:?}"),
    }
}

#[test]
fn default_domain_is_electrical_and_changes_nothing() {
    let it = run("d = units()\nx = 5 m\nok = x == 0.005\ny = 5 mm");
    assert_eq!(text(&it, "d"), "electrical");
    assert!(truth(&it, "ok"), "bare m must still be milli by default");
    for u in ["kg", "N", "Pa", "K", "T", "kN"] {
        let m = err(&format!("x = 1 {u}"));
        assert!(m.contains("unknown unit"), "`1 {u}` by default: {m}");
    }
}

#[test]
fn declaring_electrical_is_todays_behaviour() {
    let it = run("units(\"electrical\")\nd = units()\nok = (5 m) == 0.005\nok2 = (3 kHz) == 3000 Hz");
    assert_eq!(text(&it, "d"), "electrical");
    assert!(truth(&it, "ok") && truth(&it, "ok2"));
    assert!(err("units(\"electrical\")\nx = 1 N").contains("unknown unit"));
}

#[test]
fn bare_m_means_metre_in_mechanical() {
    let it = run("units(\"mechanical\")\nd = units()\na = (5 m) == 5000 mm\nb = (2 m + 30 cm) == 2.3 m");
    assert_eq!(text(&it, "d"), "mechanical");
    assert!(truth(&it, "a") && truth(&it, "b"));
}

#[test]
fn derived_dimensions_check() {
    let it = run(
        "units(\"mechanical\")
n = (3 kg * 2 m / (1 s * 1 s)) == 6 N
j = (5 N * 2 m) == 10 J
w = (10 J / 2 s) == 5 W
p = (10 N / (2 m * 1 m)) == 5 Pa
pw = (2 N * 3 m / 1 s) == 6 W
t = (1 T * 1 A * 1 m) == 1 N",
    );
    for k in ["n", "j", "w", "p", "pw", "t"] {
        assert!(truth(&it, k), "identity {k} failed");
    }
}

#[test]
fn prefixes_scale_to_si() {
    let it = run("units(\"mechanical\")\na = (2 kN) == 2000 N\nb = (1 MPa) == 1000 kPa\nc = (1 GPa) == 1e9 Pa\nd = (1 mN) == 0.001 N\ne = (1 mT) == 0.001 T");
    for k in ["a", "b", "c", "d", "e"] {
        assert!(truth(&it, k), "{k}");
    }
}

#[test]
fn clamp_works_on_forces() {
    let it = run("units(\"mechanical\")\nc = clamp(70 N, -50 N, 50 N)\nok = c == 50 N\nlo = clamp(-70 N, -50 N, 50 N) == -50 N\nmid = clamp(10 N, -50 N, 50 N) == 10 N");
    assert!(truth(&it, "ok") && truth(&it, "lo") && truth(&it, "mid"));
}

#[test]
fn mismatched_dimensions_are_errors() {
    let m = err("units(\"mechanical\")\nx = 3 N + 2 kg");
    assert!(m.contains("N") && m.contains("kg"), "got: {m}");
    let m = err("units(\"mechanical\")\nx = 3 Pa + 2 N");
    assert!(m.contains("Pa") || m.contains("kg"), "got: {m}");
}

#[test]
fn conversion_with_in_works_for_domain_units() {
    let it = run("units(\"mechanical\")\na = (2 kN) in N\nb = (5 km) in m\nok = a == 2 kN\nok2 = b == 5 km\ns = str(a)");
    assert!(truth(&it, "ok") && truth(&it, "ok2"));
    assert!(text(&it, "s").contains('N'), "display: {}", text(&it, "s"));
}

#[test]
fn in_a_domain_unit_without_the_domain_says_how_to_get_it() {
    let m = err("x = (5 km) in kN");
    assert!(m.contains("units(\"mechanical\")"), "got: {m}");
}

#[test]
fn unknown_domain_lists_the_valid_ones() {
    let m = err("units(\"thermal\")");
    assert!(m.contains("thermal") && m.contains("electrical") && m.contains("mechanical"), "got: {m}");
    let m = err("units(5)");
    assert!(m.contains("string") && m.contains("mechanical"), "got: {m}");
    let m = err("units(\"mechanical\", \"electrical\")");
    assert!(m.contains("at most one"), "got: {m}");
}

#[test]
fn switching_back_restores_the_old_meaning() {
    let it = run("units(\"mechanical\")\na = units()\nunits(\"electrical\")\nb = units()\nok = (5 m) == 0.005");
    assert_eq!(text(&it, "a"), "mechanical");
    assert_eq!(text(&it, "b"), "electrical");
    assert!(truth(&it, "ok"));
}

#[test]
fn derived_names_only_print_in_the_declaring_script() {
    // No domain: kg m s^-2 has no name, exactly as before this feature.
    let it = run("m means meter\nf = 1 W * 1 s / 1 m\ns = str(f)");
    assert!(text(&it, "s").contains("kg m s^-2"), "undeclared display changed: {}", text(&it, "s"));
    let it = run("units(\"mechanical\")\nf = 1 W * 1 s / 1 m\ns = str(f)");
    assert!(text(&it, "s").contains('N') && !text(&it, "s").contains("kg m"), "declared display: {}", text(&it, "s"));
}

#[test]
fn an_imported_module_cannot_change_the_importers_domain() {
    let dir = std::env::temp_dir().join(format!("qu_units_domain_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let module = dir.join("mech_mod.qu");
    std::fs::write(&module, "units(\"mechanical\")\ninside = units()\nfunction mass_of(w)\n    return w\nend function\n").unwrap();
    let path = module.to_string_lossy().replace('\\', "/");
    let it = run(&format!("import \"{path}\"\nafter = units()\nok = (5 m) == 0.005"));
    assert_eq!(text(&it, "after"), "electrical");
    assert!(truth(&it, "ok"), "importer's bare m must stay milli");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn kelvin_adds_and_compares() {
    let it = run("units(\"mechanical\")\na = (3 K + 2 K) == 5 K\nb = 3 K < 4 K");
    assert!(truth(&it, "a") && truth(&it, "b"));
}

#[test]
fn lexer_and_interpreter_agree_on_the_domain_spellings() {
    let mut from_domains: Vec<&str> = UNIT_DOMAINS.iter().flat_map(|d| d.units.iter().map(|u| u.spelling)).collect();
    let mut from_lexer: Vec<&str> = qu_lexer::DOMAIN_UNITS.to_vec();
    from_domains.sort_unstable();
    from_lexer.sort_unstable();
    assert_eq!(from_domains, from_lexer);
    // None may collide with a built-in spelling: a domain adds, it never redefines.
    for s in &from_domains {
        assert!(!qu_lexer::UNITS.contains(s), "`{s}` is already a built-in unit");
    }
}

#[test]
fn a_temperature_shifts_by_a_kelvin_difference() {
    let it = run(
        "units(\"mechanical\")
a = (20 degC + 5 K) == 25 degC
b = (5 K + 20 degC) == 25 degC
c = (25 degC - 5 K) == 20 degC
d = (50 degF + 5 K) == 59 degF",
    );
    for k in ["a", "b", "c", "d"] {
        assert!(truth(&it, k), "{k}");
    }
    let m = err("units(\"mechanical\")\nx = 20 degC * 2 K");
    assert!(m.contains("temperature") && m.contains("kelvin"), "got: {m}");
}

#[test]
fn clamp_rejects_mixed_dimensions_and_keeps_the_unit() {
    let m = err("units(\"mechanical\")\nx = clamp(70 N, -50 kg, 50 N)");
    assert!(m.contains("clamp") && m.contains("dimension"), "got: {m}");
    let it = run("units(\"mechanical\")\nc = clamp(70 N, -50 N, 50 N)\ns = str(c)");
    assert!(text(&it, "s").contains('N'), "unit lost: {}", text(&it, "s"));
}
