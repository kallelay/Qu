//! v0.4.24: Git-Bash style paths (`/c/...`) on Windows, the path helpers,
//! and plain-text files with an explicit encoding.
//!
//! The mapping function is pure and takes the OS as a parameter, so its
//! table runs on every OS; the tests that need a real `/c/...` path to reach
//! the disk are `cfg(windows)`.

use qu_interp::qfs::{normalize_os_path, normalize_os_path_for};
use qu_interp::{Interp, Value};
use std::path::PathBuf;

// ---------------------------------------------------------------- helpers

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn run_err(src: &str) -> String {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(()) => panic!("expected an error, but the script ran:\n{src}"),
        Err(e) => e.msg,
    }
}

/// A fresh scratch folder, removed by the caller.
fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("qu_paths_text_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A path as a Qu string literal body: forward slashes, no escaping needed.
fn q(p: &std::path::Path) -> String {
    p.display().to_string().replace('\\', "/")
}

fn text_of(it: &Interp, name: &str) -> String {
    match it.get(name) {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("{name} should be a string, got {other:?}"),
    }
}

fn bool_of(it: &Interp, name: &str) -> bool {
    match it.get(name) {
        Some(Value::Bool(b)) => *b,
        other => panic!("{name} should be a bool, got {other:?}"),
    }
}

fn list_strs(it: &Interp, name: &str) -> Vec<String> {
    match it.get(name) {
        Some(Value::List(items)) => items
            .iter()
            .map(|v| match v {
                Value::Str(s) => s.to_string(),
                other => panic!("{name}: element {other:?} is not a string"),
            })
            .collect(),
        other => panic!("{name} should be a list, got {other:?}"),
    }
}

// ------------------------------------------------ normalize_os_path table

#[test]
fn drive_forms_map_on_windows() {
    let table = [
        ("/c/Users/x", "C:/Users/x"),
        ("/C/Users/x", "C:/Users/x"),
        ("/d/data/a.csv", "D:/data/a.csv"),
        ("/cygdrive/c/Users/x", "C:/Users/x"),
        ("/cygdrive/D/x", "D:/x"),
        ("//c/Users/x", "C:/Users/x"),
        ("//E/x", "E:/x"),
    ];
    for (input, want) in table {
        assert_eq!(normalize_os_path_for(input, true), want, "input {input}");
    }
}

#[test]
fn drive_root_forms_map_to_a_root() {
    assert_eq!(normalize_os_path_for("/c", true), "C:/");
    assert_eq!(normalize_os_path_for("/c/", true), "C:/");
    assert_eq!(normalize_os_path_for("/cygdrive/c", true), "C:/");
    assert_eq!(normalize_os_path_for("//c", true), "C:/");
}

#[test]
fn a_trailing_slash_and_mixed_separators_are_kept_as_typed() {
    assert_eq!(normalize_os_path_for("/c/Users/", true), "C:/Users/");
    assert_eq!(normalize_os_path_for("/c/Users\\x\\y.txt", true), "C:/Users\\x\\y.txt");
}

#[test]
fn a_name_that_merely_starts_with_a_letter_is_not_a_drive() {
    for p in ["/cx", "/cx/y", "/cygdrivex/c", "/cygdrive", "/cygdrive/", "/1/x", "/_/x", "//cx/share"] {
        assert_eq!(normalize_os_path_for(p, true), p, "input {p}");
    }
}

#[test]
fn paths_that_must_not_change_are_returned_as_they_came() {
    let same = [
        "",
        "/",
        "data/x.csv",
        "./x",
        "../x",
        "C:/Users/x",
        "c:\\Users\\x",
        "C:",
        "\\\\server\\share\\f",
        "//server/share/f",
        "\\\\?\\C:\\x",
        "/tmp/x",
        "/mnt/c/Users/x",
        "/usr/bin",
        "/home/me",
    ];
    for p in same {
        assert_eq!(normalize_os_path_for(p, true), p, "input {p}");
    }
}

#[test]
fn nothing_changes_off_windows() {
    for p in ["/c/Users/x", "/cygdrive/c/x", "//c/x", "/c", "/tmp/x"] {
        assert_eq!(normalize_os_path_for(p, false), p);
    }
}

#[test]
fn the_real_platform_function_agrees_with_the_parameterised_one() {
    for p in ["/c/Users/x", "/tmp/x", "a/b", "C:/x"] {
        assert_eq!(normalize_os_path(p), normalize_os_path_for(p, cfg!(windows)));
    }
}

// ------------------------------------------------------------ path family

#[test]
fn path_is_absolute_table() {
    let it = run(
        "a = path_is_absolute(\"/etc/x\")\n\
         b = path_is_absolute(\"C:/x\")\n\
         c = path_is_absolute(\"c:\\\\x\")\n\
         d = path_is_absolute(\"data/x\")\n\
         e1 = path_is_absolute(\"C:\")\n\
         f1 = path_is_absolute(\"C:x\")\n\
         g = path_is_absolute(\"\")\n\
         h = path_is_absolute(\"\\\\\\\\server\\\\share\")",
    );
    assert!(bool_of(&it, "a") && bool_of(&it, "b") && bool_of(&it, "c") && bool_of(&it, "h"));
    assert!(!bool_of(&it, "d") && !bool_of(&it, "e1") && !bool_of(&it, "f1") && !bool_of(&it, "g"));
}

#[test]
fn path_split_ext_splits_only_the_last_extension() {
    let it = run(
        "a = path_split_ext(\"dir/c.tar.gz\")\n\
         b = path_split_ext(\"dir/.gitignore\")\n\
         c = path_split_ext(\"noext\")\n\
         d = path_split_ext(\"a\\\\b\\\\f.txt\")\n\
         e1 = path_split_ext(\"dir.v2/readme\")",
    );
    assert_eq!(list_strs(&it, "a"), ["dir/c.tar", "gz"]);
    assert_eq!(list_strs(&it, "b"), ["dir/.gitignore", ""]);
    assert_eq!(list_strs(&it, "c"), ["noext", ""]);
    assert_eq!(list_strs(&it, "d"), ["a/b/f", "txt"]);
    assert_eq!(list_strs(&it, "e1"), ["dir.v2/readme", ""]);
}

#[test]
fn the_existing_path_family_still_answers_the_python_names_with_a_hint() {
    let msg = run_err("x = basename(\"a/b.txt\")");
    assert!(msg.contains("path_name"), "got: {msg}");
    let msg = run_err("x = splitext(\"a/b.txt\")");
    assert!(msg.contains("path_split_ext"), "got: {msg}");
}

#[test]
fn path_helpers_reject_a_non_string() {
    for src in ["path_is_absolute(5)", "path_split_ext(5)", "path_is_absolute([1, 2])"] {
        let msg = run_err(src);
        assert!(msg.contains("string"), "{src}: {msg}");
    }
}

// --------------------------------------------------------------- exists()

#[test]
fn exists_is_true_for_a_file_and_a_folder_and_false_for_nothing() {
    let d = scratch("exists");
    let f = d.join("a.txt");
    std::fs::write(&f, "x").unwrap();
    let it = run(&format!(
        "a = exists(\"{}\")\nb = exists(\"{}\")\nc = exists(\"{}/missing\")",
        q(&f),
        q(&d),
        q(&d)
    ));
    assert!(bool_of(&it, "a") && bool_of(&it, "b") && !bool_of(&it, "c"));
    let msg = run_err("exists(5)");
    assert!(msg.contains("string"), "got: {msg}");
    let _ = std::fs::remove_dir_all(&d);
}

// ------------------------------------------------------ text round trips

#[test]
fn utf8_round_trips_including_non_latin_text() {
    let d = scratch("utf8");
    let p = q(&d.join("t.txt"));
    let it = run(&format!(
        "n = write_text(\"{p}\", \"héllo 中文 नमस्ते\")\nr = read_all_text(\"{p}\")"
    ));
    assert_eq!(text_of(&it, "r"), "héllo 中文 नमस्ते");
    assert_eq!(std::fs::read(d.join("t.txt")).unwrap(), "héllo 中文 नमस्ते".as_bytes());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_utf8_bom_is_removed_by_default_and_kept_on_request() {
    let d = scratch("bom8");
    let f = d.join("b.csv");
    std::fs::write(&f, b"\xEF\xBB\xBFname,v\n").unwrap();
    let p = q(&f);
    let it = run(&format!(
        "a = read_all_text(\"{p}\")\n\
         b = read_all_text(\"{p}\", encoding=\"utf-8\")\n\
         c = read_all_text(\"{p}\", encoding=\"utf-8-sig\")"
    ));
    assert_eq!(text_of(&it, "a"), "name,v\n");
    assert_eq!(text_of(&it, "b"), "\u{FEFF}name,v\n");
    assert_eq!(text_of(&it, "c"), "name,v\n");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn utf8_sig_on_a_file_without_a_bom_is_fine() {
    let d = scratch("signo");
    let f = d.join("n.txt");
    std::fs::write(&f, "plain").unwrap();
    let it = run(&format!("a = read_all_text(\"{}\", encoding=\"utf-8-sig\")", q(&f)));
    assert_eq!(text_of(&it, "a"), "plain");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn utf16_boms_are_detected_on_read() {
    let d = scratch("bom16");
    let text = "Zeit,Wert\nπ=3.14 😀\n";
    let mut le = vec![0xFF, 0xFE];
    le.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
    let mut be = vec![0xFE, 0xFF];
    be.extend(text.encode_utf16().flat_map(|u| u.to_be_bytes()));
    std::fs::write(d.join("le.txt"), &le).unwrap();
    std::fs::write(d.join("be.txt"), &be).unwrap();
    let dir = q(&d);
    let it = run(&format!(
        "a = read_all_text(\"{dir}/le.txt\")\nb = read_all_text(\"{dir}/be.txt\")\n\
         c = read_all_text(\"{dir}/le.txt\", encoding=\"utf-16\")"
    ));
    assert_eq!(text_of(&it, "a"), text);
    assert_eq!(text_of(&it, "b"), text);
    assert_eq!(text_of(&it, "c"), text);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn utf16_without_a_bom_needs_a_stated_byte_order() {
    let d = scratch("nobom16");
    let f = d.join("x.txt");
    std::fs::write(&f, b"h\0i\0").unwrap();
    let p = q(&f);
    let msg = run_err(&format!("read_all_text(\"{p}\", encoding=\"utf-16\")"));
    assert!(msg.contains("utf-16le"), "got: {msg}");
    let it = run(&format!("a = read_all_text(\"{p}\", encoding=\"utf-16le\")"));
    assert_eq!(text_of(&it, "a"), "hi");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn writing_utf16_and_bom_encodings_produces_the_expected_bytes() {
    let d = scratch("w16");
    let dir = q(&d);
    run(&format!(
        "write_text(\"{dir}/le.txt\", \"A\u{e9}\", encoding=\"utf-16le\")\n\
         write_text(\"{dir}/be.txt\", \"A\u{e9}\", encoding=\"utf-16be\")\n\
         write_text(\"{dir}/bom.txt\", \"A\", encoding=\"utf-16\")\n\
         write_text(\"{dir}/sig.txt\", \"A\", encoding=\"utf-8-sig\")\n\
         write_text(\"{dir}/l1.txt\", \"A\u{e9}\", encoding=\"latin-1\")"
    ));
    assert_eq!(std::fs::read(d.join("le.txt")).unwrap(), [0x41, 0, 0xE9, 0]);
    assert_eq!(std::fs::read(d.join("be.txt")).unwrap(), [0, 0x41, 0, 0xE9]);
    assert_eq!(std::fs::read(d.join("bom.txt")).unwrap(), [0xFF, 0xFE, 0x41, 0]);
    assert_eq!(std::fs::read(d.join("sig.txt")).unwrap(), [0xEF, 0xBB, 0xBF, 0x41]);
    assert_eq!(std::fs::read(d.join("l1.txt")).unwrap(), [0x41, 0xE9]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn every_encoding_round_trips_through_write_and_read() {
    let d = scratch("rt");
    let dir = q(&d);
    for (i, enc) in ["utf-8", "utf-8-sig", "utf-16le", "utf-16be", "utf-16"].iter().enumerate() {
        let it = run(&format!(
            "write_text(\"{dir}/f{i}.txt\", \"naïve 中 😀\", encoding=\"{enc}\")\n\
             r = read_all_text(\"{dir}/f{i}.txt\", encoding=\"{enc}\")"
        ));
        assert_eq!(text_of(&it, "r"), "naïve 中 😀", "encoding {enc}");
    }
    let it = run(&format!(
        "write_text(\"{dir}/l.txt\", \"caf\u{e9}\", encoding=\"latin-1\")\nr = read_all_text(\"{dir}/l.txt\", encoding=\"latin-1\")"
    ));
    assert_eq!(text_of(&it, "r"), "caf\u{e9}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn invalid_utf8_is_an_error_that_says_what_to_try_and_latin1_reads_it() {
    let d = scratch("bad8");
    let f = d.join("l1.txt");
    std::fs::write(&f, b"caf\xE9\n").unwrap();
    let p = q(&f);
    let msg = run_err(&format!("read_all_text(\"{p}\")"));
    assert!(msg.contains("not valid UTF-8") && msg.contains("0xE9") && msg.contains("offset 3"), "got: {msg}");
    assert!(msg.contains("latin-1") && msg.contains("errors=\"replace\""), "got: {msg}");
    let it = run(&format!(
        "a = read_all_text(\"{p}\", encoding=\"latin-1\")\nb = read_all_text(\"{p}\", errors=\"replace\")"
    ));
    assert_eq!(text_of(&it, "a"), "caf\u{e9}\n");
    assert_eq!(text_of(&it, "b"), "caf\u{FFFD}\n");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn odd_length_utf16_and_utf32_boms_are_refused() {
    let d = scratch("odd16");
    std::fs::write(d.join("odd.txt"), b"\xFF\xFEa\0b").unwrap();
    std::fs::write(d.join("u32.txt"), b"\xFF\xFE\0\0a\0\0\0").unwrap();
    let dir = q(&d);
    let msg = run_err(&format!("read_all_text(\"{dir}/odd.txt\")"));
    assert!(msg.contains("odd number of bytes"), "got: {msg}");
    let msg = run_err(&format!("read_all_text(\"{dir}/u32.txt\")"));
    assert!(msg.contains("UTF-32"), "got: {msg}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn latin1_cannot_hold_a_wide_character_unless_told_to_replace() {
    let d = scratch("l1w");
    let p = q(&d.join("x.txt"));
    let msg = run_err(&format!("write_text(\"{p}\", \"a\u{4e2d}b\", encoding=\"latin-1\")"));
    assert!(msg.contains("U+4E2D") && msg.contains("latin-1"), "got: {msg}");
    assert!(!d.join("x.txt").exists(), "a failed encode must not create the file");
    run(&format!("write_text(\"{p}\", \"a\u{4e2d}b\", encoding=\"latin-1\", errors=\"replace\")"));
    assert_eq!(std::fs::read(d.join("x.txt")).unwrap(), b"a?b");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn encoding_spellings_are_forgiving_and_unknown_ones_are_errors() {
    let d = scratch("spell");
    let p = q(&d.join("x.txt"));
    run(&format!(
        "write_text(\"{p}\", \"x\", encoding=\"UTF8\")\nwrite_text(\"{p}\", \"x\", encoding=\"Latin_1\")\nwrite_text(\"{p}\", \"x\", encoding=\"utf_16_le\")"
    ));
    let msg = run_err(&format!("read_all_text(\"{p}\", encoding=\"ebcdic\")"));
    assert!(msg.contains("ebcdic") && msg.contains("utf-8-sig"), "got: {msg}");
    let msg = run_err(&format!("read_all_text(\"{p}\", encoding=5)"));
    assert!(msg.contains("encoding=") && msg.contains("string"), "got: {msg}");
    let msg = run_err(&format!("read_all_text(\"{p}\", errors=\"ignore\")"));
    assert!(msg.contains("errors="), "got: {msg}");
    let msg = run_err(&format!("read_all_text(\"{p}\", encodng=\"utf-8\")"));
    assert!(msg.contains("encodng"), "a misspelt option must be an error, got: {msg}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn append_writes_a_bom_only_when_it_starts_the_file() {
    let d = scratch("app");
    let p = q(&d.join("log.txt"));
    run(&format!(
        "append_text(\"{p}\", \"a\", encoding=\"utf-8-sig\")\nappend_text(\"{p}\", \"b\", encoding=\"utf-8-sig\")\nappend_all(\"{p}\", \"c\")"
    ));
    assert_eq!(std::fs::read(d.join("log.txt")).unwrap(), b"\xEF\xBB\xBFabc");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn write_text_reports_the_bytes_it_wrote() {
    let d = scratch("count");
    let p = q(&d.join("x.txt"));
    let it = run(&format!("n = write_text(\"{p}\", \"\u{e9}\")\nm = write_text(\"{p}\", \"\u{e9}\", encoding=\"utf-16\")"));
    assert!(matches!(it.get("n"), Some(Value::Num(n)) if *n == 2.0));
    assert!(matches!(it.get("m"), Some(Value::Num(n)) if *n == 4.0)); // BOM + one UTF-16 unit
    let _ = std::fs::remove_dir_all(&d);
}

// ------------------------------------------------------------- splitlines

#[test]
fn splitlines_handles_all_three_terminators() {
    let it = run(
        "a = splitlines(\"one\\ntwo\\r\\nthree\\rfour\")\n\
         b = splitlines(\"x\\n\")\n\
         c = splitlines(\"\")\n\
         d = splitlines(\"a\\n\\nb\")\n\
         e1 = splitlines(\"\\n\")\n\
         f1 = splitlines(\"a\\r\\n\\r\\nb\\r\")\n\
         g = splitlines(\"no newline\")",
    );
    assert_eq!(list_strs(&it, "a"), ["one", "two", "three", "four"]);
    assert_eq!(list_strs(&it, "b"), ["x"]);
    assert!(list_strs(&it, "c").is_empty());
    assert_eq!(list_strs(&it, "d"), ["a", "", "b"]);
    assert_eq!(list_strs(&it, "e1"), [""]);
    assert_eq!(list_strs(&it, "f1"), ["a", "", "b"]);
    assert_eq!(list_strs(&it, "g"), ["no newline"]);
}

#[test]
fn splitlines_keepends_keeps_each_terminator_exactly() {
    let it = run("a = splitlines(\"one\\ntwo\\r\\nthree\\rfour\", keepends=true)\nb = splitlines(\"x\\n\", keepends=true)");
    assert_eq!(list_strs(&it, "a"), ["one\n", "two\r\n", "three\r", "four"]);
    assert_eq!(list_strs(&it, "b"), ["x\n"]);
}

#[test]
fn splitlines_is_exact_on_multibyte_text_and_keepends_joins_back() {
    let it = run("a = splitlines(\"é\\n中\\r\\n😀\", keepends=true)\nj = join(a, \"\")");
    assert_eq!(list_strs(&it, "a"), ["é\n", "中\r\n", "😀"]);
    assert_eq!(text_of(&it, "j"), "é\n中\r\n😀");
}

#[test]
fn splitlines_rejects_wrong_types() {
    assert!(run_err("splitlines(5)").contains("string"));
    assert!(run_err("splitlines([\"a\"])").contains("string"));
    assert!(run_err("splitlines(\"a\", keepends=1)").contains("keepends"));
    assert!(run_err("splitlines(\"a\", keepend=true)").contains("keepend"));
}

// ----------------------------------------------------------- write_atomic

fn names_in(d: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> =
        std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn write_atomic_creates_and_replaces_and_leaves_no_temp_file() {
    let d = scratch("atomic");
    let p = q(&d.join("out.txt"));
    let it = run(&format!(
        "a = write_atomic(\"{p}\", \"first\")\nb = write_atomic(\"{p}\", \"second, longer\")\nr = read_all_text(\"{p}\")"
    ));
    assert_eq!(text_of(&it, "r"), "second, longer");
    assert!(matches!(it.get("a"), Some(Value::Num(n)) if *n == 5.0));
    assert_eq!(names_in(&d), ["out.txt"], "a temporary file was left behind");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn write_atomic_takes_the_same_encoding_options() {
    let d = scratch("atomic_enc");
    let p = q(&d.join("o.txt"));
    run(&format!("write_atomic(\"{p}\", \"é\", encoding=\"utf-16be\")"));
    assert_eq!(std::fs::read(d.join("o.txt")).unwrap(), [0x00, 0xE9]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn write_atomic_failure_keeps_the_old_file_and_leaves_no_temp() {
    let d = scratch("atomic_fail");
    std::fs::write(d.join("keep.txt"), "old").unwrap();
    // A folder as the target: refused up front, nothing created.
    std::fs::create_dir_all(d.join("sub")).unwrap();
    let msg = run_err(&format!("write_atomic(\"{}/sub\", \"x\")", q(&d)));
    assert!(msg.contains("folder"), "got: {msg}");
    // A missing parent folder: the OS error, and still no temp file.
    let msg = run_err(&format!("write_atomic(\"{}/nope/x.txt\", \"x\")", q(&d)));
    assert!(msg.contains("write_atomic"), "got: {msg}");
    // An unencodable character: refused before anything is touched.
    let msg = run_err(&format!("write_atomic(\"{}/keep.txt\", \"\u{4e2d}\", encoding=\"latin-1\")", q(&d)));
    assert!(msg.contains("U+4E2D"), "got: {msg}");
    assert_eq!(std::fs::read_to_string(d.join("keep.txt")).unwrap(), "old");
    assert_eq!(names_in(&d), ["keep.txt", "sub"]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn text_writers_and_readers_reject_wrong_argument_types() {
    let d = scratch("types");
    let p = q(&d.join("t.txt"));
    for src in [
        format!("write_text(\"{p}\", 5)"),
        format!("write_text(\"{p}\", [1, 2])"),
        format!("append_text(\"{p}\", 5)"),
        format!("write_atomic(\"{p}\", 5)"),
        "write_atomic(5, \"x\")".to_string(),
        "read_all_text(5)".to_string(),
    ] {
        let msg = run_err(&src);
        assert!(msg.contains("string"), "{src}: {msg}");
    }
    assert!(!d.join("t.txt").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_sandbox_still_refuses_the_new_writer() {
    let mut it = Interp::new();
    it.set_sandboxed(true);
    let err = it.run("write_atomic(\"x_should_not_exist.txt\", \"x\")").unwrap_err();
    assert!(err.msg.contains("sandbox"), "got: {}", err.msg);
    assert!(!std::path::Path::new("x_should_not_exist.txt").exists());
}

// ------------------------------------- /c/... reaching the disk (Windows)

/// This machine's temp folder spelled the Git-Bash way: `C:\Users\x\Temp`
/// becomes `/c/Users/x/Temp`.
#[cfg(windows)]
fn bash_spelling(p: &std::path::Path) -> String {
    let s = q(p);
    let mut ch = s.chars();
    let drive = ch.next().unwrap().to_ascii_lowercase();
    assert_eq!(ch.next(), Some(':'), "expected a drive path, got {s}");
    format!("/{drive}{}", ch.as_str())
}

#[cfg(windows)]
#[test]
fn bash_style_paths_reach_the_disk_for_every_kind_of_call() {
    let d = scratch("bash");
    let b = bash_spelling(&d);
    let it = run(&format!(
        "mkdir(\"{b}/made/deep\")\n\
         write_text(\"{b}/made/a.txt\", \"alpha\")\n\
         r = read_all_text(\"{b}/made/a.txt\")\n\
         e1 = exists(\"{b}/made/a.txt\")\n\
         e2 = exists(\"{b}/made/deep\")\n\
         e3 = exists(\"{b}/made/missing\")\n\
         de = dir_exists(\"{b}/made/deep\")\n\
         fe = file_exists(\"{b}/made/a.txt\")\n\
         copy_file(\"{b}/made/a.txt\", \"{b}/made/b.txt\")\n\
         names = list_dir(\"{b}/made\")\n\
         hits = glob(\"{b}/made/*.txt\")\n\
         write_atomic(\"{b}/made/c.txt\", \"gamma\")\n\
         append_text(\"{b}/made/c.txt\", \"!\")\n\
         c = read_all_text(\"{b}/made/c.txt\")\n\
         move_file(\"{b}/made/b.txt\", \"{b}/made/moved.txt\")\n\
         remove_file(\"{b}/made/a.txt\", permanent=true)\n\
         gone = exists(\"{b}/made/a.txt\")\n\
         p = \"{b}/made/c.txt\""
    ));
    assert_eq!(text_of(&it, "r"), "alpha");
    assert_eq!(text_of(&it, "c"), "gamma!");
    assert!(bool_of(&it, "e1") && bool_of(&it, "e2") && !bool_of(&it, "e3"));
    assert!(bool_of(&it, "de") && bool_of(&it, "fe") && !bool_of(&it, "gone"));
    let names = list_strs(&it, "names");
    assert!(names.contains(&"a.txt".to_string()) && names.contains(&"deep".to_string()), "{names:?}");
    assert_eq!(list_strs(&it, "hits").len(), 2, "glob over a /c/ pattern");
    // The value the script holds is what it typed, not the translated form.
    assert_eq!(text_of(&it, "p"), format!("{b}/made/c.txt"));
    assert!(d.join("made").join("moved.txt").exists());
    assert!(!d.join("made").join("b.txt").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(windows)]
#[test]
fn bash_style_paths_work_for_figures_csv_and_the_cygwin_spellings() {
    let d = scratch("bash2");
    let b = bash_spelling(&d);
    let cyg = format!("/cygdrive{b}");
    let dbl = format!("/{b}");
    let it = run(&format!(
        "plot([1, 2, 3], [1, 4, 9])\n\
         savefig(\"{b}/fig.svg\")\n\
         write_csv(table(a=[1, 2], b=[3, 4]), \"{b}/t.csv\")\n\
         t = read_csv(\"{b}/t.csv\")\n\
         x = read_all_text(\"{b}/fig.svg\")\n\
         e1 = exists(\"{cyg}/fig.svg\")\n\
         e2 = exists(\"{dbl}/fig.svg\")\n\
         e3 = exists(\"{b}/t.csv\")"
    ));
    assert!(text_of(&it, "x").contains("<svg"));
    assert!(bool_of(&it, "e1") && bool_of(&it, "e2") && bool_of(&it, "e3"));
    assert!(d.join("fig.svg").exists() && d.join("t.csv").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(windows)]
#[test]
fn exists_sees_a_real_system_folder_through_its_bash_spelling() {
    let it = run("a = exists(\"/c/Windows\")\nb = dir_exists(\"/c/Windows\")\nc = exists(\"/c/definitely_not_a_folder_zz\")");
    assert!(bool_of(&it, "a") && bool_of(&it, "b") && !bool_of(&it, "c"));
}

#[cfg(windows)]
#[test]
fn tmp_is_not_translated() {
    // `/tmp` means `\tmp` on the current drive to Windows: not a folder
    // Qu may invent a meaning for.
    let it = run("a = exists(\"/tmp\")");
    assert_eq!(bool_of(&it, "a"), std::path::Path::new("/tmp").exists());
}

#[cfg(not(windows))]
#[test]
fn off_windows_a_c_path_is_just_a_path() {
    let it = run("a = exists(\"/c/Windows\")");
    assert_eq!(bool_of(&it, "a"), std::path::Path::new("/c/Windows").exists());
}
