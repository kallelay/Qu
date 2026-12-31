//! `pdf.from_html`: what is checked before a browser starts, and, where a
//! Chromium browser is installed, the PDF itself.
#![cfg(feature = "pdf")]

use qu_interp::Interp;

fn run(src: &str) -> Result<String, String> {
    let mut it = Interp::new();
    match it.run(src) {
        Ok(_) => Ok(it.out.clone()),
        Err(err) => Err(err.to_string()),
    }
}

fn refused(call: &str, why: &str) {
    let got = run(&format!("import pdf\n{call}\n")).unwrap_err();
    assert!(got.contains(why), "{call}: {got}");
}

#[test]
fn mistakes_are_said_before_a_browser_starts() {
    refused("pdf.from_html(\"no such page.html\")", "there is no file `no such page.html`");
    refused("pdf.from_html(3)", "takes the path of an .html file");
    refused("pdf.from_html(\"<p>a\", width=100)", "a width= and a height=");
    refused("pdf.from_html(\"<p>a\", width=100, height=2)", "height= is between 5 and 5000");
    refused("pdf.from_html(\"<p>a\", width=100, height=50, margin=30)", "leaves nothing");
    refused("pdf.from_html(\"<p>a\", size=100)", "unknown option `size`");
    refused("pdf.from_html(\"<p>a\", browser=\"nothing.exe\")", "there is no file `nothing.exe`");
}

#[test]
fn a_sandbox_starts_no_browser_and_no_dialog() {
    for call in ["pdf.from_html(\"<p>a\")", "pick_file()", "pick_folder()"] {
        let mut it = Interp::new();
        it.set_sandboxed(true);
        let got = it.run(&format!("import pdf\n{call}\n")).unwrap_err().to_string();
        assert!(got.contains("sandbox"), "{call}: {got}");
    }
}

#[test]
fn dialogs_refuse_what_they_do_not_know() {
    refused("pick_file(\"csv\")", "everything is named");
    refused("pick_file(save=true, many=true)", "leave out many=");
    refused("pick_file(type=\"csv\")", "unknown option `type`");
    refused("pick_file(types=[1, 2])", "types= is \"csv\"");
    refused("pick_file(folder=\"no such folder\")", "is not a folder");
    refused("pick_folder(types=\"csv\")", "unknown option `types`");
}

/// Needs a browser, so it is skipped (and says so) where there is none.
#[test]
fn a_page_becomes_a_pdf_of_the_asked_size() {
    let src = r#"
import pdf
b = pdf.from_html("<style>body{{margin:0}}</style><h1>Größe 1</h1><svg width='100' height='20'><defs><linearGradient id='g'><stop stop-color='red'/></linearGradient></defs><rect width='100' height='20' fill='url(#g)'/></svg><img src='missing.png'>", width=88.9, height=50)
print(pdf.page_count(b))
s = pdf.page_size(b, 1)
print(round(s.width * 25.4 / 72 * 10) / 10, round(s.height * 25.4 / 72 * 10) / 10)
print(pdf.extract_text(b))
"#;
    match run(src) {
        Err(m) if m.contains("none was found") => eprintln!("skipped: no browser here"),
        Err(m) => panic!("{m}"),
        Ok(out) => {
            assert!(out.contains("missing.png"), "a missing picture is said: {out}");
            let lines: Vec<&str> = out.lines().filter(|l| !l.contains("note:")).collect();
            assert_eq!(lines[0], "1", "{out}");
            assert_eq!(lines[1], "88.9 50", "{out}");
            assert!(lines[2..].join("\n").contains("Größe 1"), "{out}");
        }
    }
}
