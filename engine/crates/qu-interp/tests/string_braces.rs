//! Braces in ordinary strings that cannot be expressions stay text.

use qu_interp::Interp;

fn run(src: &str) -> Result<String, String> {
    let mut it = Interp::new();
    it.run(src).map_err(|e| e.msg)?;
    Ok(it.out.clone())
}

#[test]
fn empty_braces_and_json_text_stay_as_written() {
    let out = run("print(\"set {} done\")\nprint(\"{ }\")").unwrap();
    assert_eq!(out, "set {} done\n{ }\n");
    let out = run("d = parse_json(\"{}\")\nprint('a: {\"k\": 1}')\nprint('{\"a\":\"x\", \"b\": [1,2]}')\nprint('{\"a\": {\"b\": 1}}')").unwrap();
    assert_eq!(out, "a: {\"k\": 1}\n{\"a\":\"x\", \"b\": [1,2]}\n{\"a\": {\"b\": 1}}\n");
}

#[test]
fn json_written_without_spaces_stays_as_written() {
    // `{"id":42}` printed `id` padded to 42 columns: `:42` is a format spec.
    for json in [
        r#"{"k":1}"#,
        r#"{"id":42}"#,
        r#"{"a":1.5}"#,
        r#"{"a":1,"b":2}"#,
        r#"[{"a":1},{"a":2}]"#,
        r#"{"a":{"b":[1,2]}}"#,
    ] {
        assert_eq!(run(&format!("print('{json}')")).unwrap(), format!("{json}\n"));
    }
    assert_eq!(run("d = parse_json('{\"id\":42}')\nprint(d.id)").unwrap(), "42\n");
}

#[test]
fn a_value_to_fill_in_inside_json_says_how_to_write_it() {
    for json in [r#"{"a": {x}}"#, r#"{"a": "{x}"}"#, r#"{"a": "v", "b": {x}}"#] {
        let err = run(&format!("x = 5\nprint('{json}')")).unwrap_err();
        assert!(err.contains("`{{` and `}}`"), "{json}: {err}");
    }
    assert_eq!(run("x = 5\nprint('{{\"a\": {x}}}')").unwrap(), "{\"a\": 5}\n");
}

#[test]
fn expressions_in_braces_still_substitute() {
    assert_eq!(run("print('|{\"\":4}|')").unwrap(), "|    |\n");
    let out = run("x = 5\nprint('val {x}')\nprint('{\"ab\":>4}|')\nprint(\"{x + 1}\")").unwrap();
    assert_eq!(out, "val 5\n  ab|\n6\n");
}

#[test]
fn a_parse_error_in_braces_quotes_the_piece_without_a_position() {
    let err = run("a = 1\nb = \"{1 +}\"").unwrap_err();
    assert!(err.starts_with("parse error in the string's `{1 +}`"), "{err}");
    assert!(!err.contains("1:1"), "{err}");
}
