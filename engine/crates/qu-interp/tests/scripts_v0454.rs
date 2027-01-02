//! Letters of other scripts in figures, text files in the encodings that are
//! older than Unicode, and lines of Chinese text.

use qu_interp::{display_value, Interp};

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("{e}\n{src}"));
    it
}

fn refused(src: &str) -> String {
    Interp::new().run(src).expect_err(src).msg
}

fn said(it: &Interp, name: &str) -> String {
    display_value(it.get(name).unwrap_or_else(|| panic!("{name} is not set")))
}

/// A new folder for one test, with `/` in its name.
fn folder(name: &str) -> String {
    let p = std::env::temp_dir().join(format!("qu_scripts_{}_{name}", std::process::id()));
    std::fs::create_dir_all(&p).unwrap();
    p.display().to_string().replace('\\', "/")
}

/// Whether this computer has a font with the character. Windows and macOS have
/// one for every script of these tests.
fn there(c: char) -> bool {
    let there = qu_fonts::Setter::new("", Vec::new(), Vec::new(), false).knows(c, false);
    assert!(there || !(cfg!(windows) || cfg!(target_os = "macos")), "no font for {c}");
    there
}

fn saved(d: &str, file: &str, body: &str) -> (Vec<u8>, String) {
    let mut it = Interp::new();
    it.run(&format!("plot([1, 2, 3], [1, 4, 9])\n{body}\nsavefig(\"{d}/{file}\")")).unwrap();
    (std::fs::read(format!("{d}/{file}")).unwrap(), it.out.to_string())
}

#[test]
fn a_pdf_carries_the_letters_that_qu_does_not_bring() {
    if !(there('电') && there('ب') && there('ש') && there('の')) {
        return;
    }
    let d = folder("pdf");
    let (pdf, out) = saved(&d, "a.pdf", "title(\"电压 の\")\nxlabel(\"جهد (V)\")\nylabel(\"מתח\")");
    let pdf = String::from_utf8_lossy(&pdf);
    assert!(!out.contains("no character") && !out.contains('?'), "{out}");
    // the text can be found and copied: each glyph says which character it is
    for c in ['电', '压', 'の', 'ج', 'ه', 'د', 'מ', 'ת', 'ח'] {
        assert!(pdf.contains(&format!("> <{:04X}>", c as u32)), "{c} is not in the document");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_figure_without_such_letters_has_only_the_fonts_of_qu() {
    let d = folder("plain");
    let (pdf, _) = saved(&d, "a.pdf", "title(\"Spannung $U_0$ √2 µm Ω\")");
    let pdf = String::from_utf8_lossy(&pdf);
    let fonts = pdf.matches("/FontFile").count();
    assert!(fonts <= 5, "{fonts} fonts");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_label_that_begins_with_arabic_reads_from_right_to_left_in_an_svg() {
    let d = folder("svg");
    let (svg, _) = saved(&d, "a.svg", "title(\"الزمن (s)\")\nxlabel(\"time الزمن\")\nylabel(\"电压\")");
    let svg = String::from_utf8(svg).unwrap();
    assert!(svg.contains("\u{2067}الزمن (s)\u{2069}"));
    assert_eq!(svg.matches('\u{2067}').count(), 1);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_long_chinese_title_breaks_into_lines() {
    let d = folder("title");
    let title = "不同温度下锂离子电池的电化学阻抗谱测量结果与等效电路模型参数的比较以及老化过程中的变化趋势分析，包括高频和低频范围。";
    let (svg, _) = saved(&d, "a.svg", &format!("title(\"{title}\")"));
    let svg = String::from_utf8(svg).unwrap();
    assert!(!svg.contains(title), "the title is one line");
    assert!(svg.contains("不同温度下"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn text_files_of_older_programs() {
    let d = folder("encodings");
    for (encoding, text, bytes) in [
        ("shift_jis", "電圧", vec![0x93, 0x64, 0x88, 0xB3]),
        ("cp932", "の", vec![0x82, 0xCC]),
        ("euc-jp", "電圧", vec![0xC5, 0xC5, 0xB0, 0xB5]),
        ("gbk", "电压", vec![0xB5, 0xE7, 0xD1, 0xB9]),
        ("GB18030", "电压", vec![0xB5, 0xE7, 0xD1, 0xB9]),
        ("big5", "電壓", vec![0xB9, 0x71, 0xC0, 0xA3]),
        ("euc-kr", "전압", vec![0xC0, 0xFC, 0xBE, 0xD0]),
        ("windows-1256", "جهد", vec![0xCC, 0xE5, 0xCF]),
        ("windows-1255", "מתח", vec![0xEE, 0xFA, 0xE7]),
        ("cp1252", "10 €", vec![0x31, 0x30, 0x20, 0x80]),
        ("iso_8859_2", "šř", vec![0xB9, 0xF8]),
        ("koi8-r", "ток", vec![0xD4, 0xCF, 0xCB]),
    ] {
        let it = run(&format!(
            "n = write_text(\"{d}/a.txt\", \"{text}\", encoding=\"{encoding}\")\nback = read_all_text(\"{d}/a.txt\", encoding=\"{encoding}\")"
        ));
        assert_eq!(std::fs::read(format!("{d}/a.txt")).unwrap(), bytes, "{encoding}");
        assert_eq!((said(&it, "back"), said(&it, "n")), (text.to_string(), bytes.len().to_string()), "{encoding}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_encoding_refuses_what_it_cannot_hold() {
    let d = folder("refused");
    let why = refused(&format!("write_text(\"{d}/a.txt\", \"U = 电\", encoding=\"windows-1252\")"));
    assert!(why.contains("U+7535") && why.contains("position 4") && why.contains("windows-1252"), "{why}");
    assert!(!std::path::Path::new(&format!("{d}/a.txt")).exists());
    // Shift JIS would write the yen sign as a backslash
    let why = refused(&format!("write_text(\"{d}/a.txt\", \"5 ¥\", encoding=\"shift_jis\")"));
    assert!(why.contains("U+00A5"), "{why}");
    run(&format!("write_text(\"{d}/a.txt\", \"U = 电!\", encoding=\"windows-1252\", errors=\"replace\")"));
    assert_eq!(std::fs::read(format!("{d}/a.txt")).unwrap(), b"U = ?!");
    // 0x80 begins no character of Shift JIS
    std::fs::write(format!("{d}/b.txt"), [b'a', b'b', 0x80, b'c']).unwrap();
    let why = refused(&format!("read_all_text(\"{d}/b.txt\", encoding=\"euc-kr\")"));
    assert!(why.contains("0x80 at offset 2"), "{why}");
    let it = run(&format!("t = read_all_text(\"{d}/b.txt\", encoding=\"euc-kr\", errors=\"replace\")"));
    assert_eq!(said(&it, "t"), "ab\u{FFFD}c");
    for name in ["ascii", "klingon", "iso-2022-kr"] {
        let why = refused(&format!("read_all_text(\"{d}/b.txt\", encoding=\"{name}\")"));
        assert!(why.contains(name) && why.contains("shift_jis"), "{why}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_csv_file_of_an_older_program() {
    let d = folder("csv");
    std::fs::write(format!("{d}/a.csv"), b"Gr\xF6\xDFe;Wert\r\nL\xE4nge;1,5\r\n").unwrap();
    let why = refused(&format!("read_csv(\"{d}/a.csv\", sep=\";\", decimal=\",\")"));
    assert!(why.contains("read_csv") && why.contains("valid UTF-8") && why.contains("encoding="), "{why}");
    let it = run(&format!(
        "t = read_csv(\"{d}/a.csv\", sep=\";\", decimal=\",\", encoding=\"windows-1252\")\nname = t[\"Größe\"][0]\nv = t[\"Wert\"][0]\n\
         write_csv(t, \"{d}/b.csv\", encoding=\"utf-8-sig\")\nwrite_csv(t, \"{d}/c.csv\", encoding=\"latin-1\")\nwrite_csv(t, \"{d}/d.csv\")\n\
         same = read_csv(\"{d}/b.csv\")[\"Größe\"][0]"
    ));
    assert_eq!((said(&it, "name"), said(&it, "v"), said(&it, "same")), ("Länge".into(), "1.5".into(), "Länge".into()));
    let bytes = |f: &str| std::fs::read(format!("{d}/{f}")).unwrap();
    assert!(bytes("b.csv").starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(bytes("c.csv").starts_with(b"Gr\xF6\xDFe,Wert"));
    assert!(bytes("d.csv").starts_with("Größe,Wert".as_bytes()));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn word_wrap_knows_chinese_and_japanese() {
    let it = run("a = word_wrap(\"测量结果显示，电压随温度升高。\", 10)\nb = word_wrap(\"the cell 电压 is low\", 12)\nc = word_wrap(\"one two three\", 7)");
    let a = said(&it, "a");
    for line in a.lines() {
        assert!(qu_fonts::width::text_columns(line) <= 10, "{line}");
        assert!(!line.starts_with(['，', '。']), "{line}");
    }
    assert_eq!(a.replace('\n', ""), "测量结果显示，电压随温度升高。");
    assert_eq!(said(&it, "b"), "the cell 电\n压 is low");
    assert_eq!(said(&it, "c"), "one two\nthree");
}

#[test]
fn the_columns_of_a_table_stand_below_each_other() {
    let it = run("t = table(名称=[\"电压\", \"I\", \"Länge\"], x=[1, 20, 300])");
    let text = said(&it, "t");
    let places: Vec<usize> = text.lines().filter(|l| !l.trim().is_empty()).map(qu_fonts::width::text_columns).collect();
    assert!(places.len() >= 5 && places.windows(2).all(|w| w[0] == w[1]), "{text}");
}

#[test]
fn an_encoding_refuses_a_character_that_it_would_change() {
    let d = folder("alike");
    for (encoding, text, left) in [("shift_jis", "a¥b", "a?b"), ("shift_jis", "a‾b", "a?b"), ("euc-jp", "5−3", "5?3"), ("iso-2022-jp", "あ−い", "あ?い"), ("iso-2022-jp", "ｱあ", "?あ")] {
        let msg = refused(&format!("write_text(\"{d}/a.txt\", \"{text}\", encoding=\"{encoding}\")"));
        assert!(msg.contains("cannot be written"), "{msg}");
        let it = run(&format!("write_text(\"{d}/a.txt\", \"{text}\", encoding=\"{encoding}\", errors=\"replace\")\nx = read_all_text(\"{d}/a.txt\", encoding=\"{encoding}\")"));
        assert_eq!(said(&it, "x"), left, "{encoding}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_member_of_an_archive_with_bytes_that_are_no_text() {
    let d = folder("member");
    std::fs::write(format!("{d}/g.txt"), b"\xCF\xF0\xE8").unwrap();
    run(&format!("archive(\"{d}/a.zip\", [\"{d}/g.txt\"])"));
    let msg = refused(&format!("x = read_entry(\"{d}/a.zip\", \"g.txt\", as=\"text\")"));
    // `encoding=` is that of the names in the archive
    assert!(msg.contains("text_encoding=\"latin-1\"") && !msg.contains(" encoding="), "{msg}");
    let it = run(&format!("a = read_entry(\"{d}/a.zip\", \"g.txt\", as=\"text\", text_encoding=\"windows-1251\")\nb = read_entry(\"{d}/a.zip\", \"g.txt\", as=\"text\", errors=\"replace\")"));
    assert_eq!((said(&it, "a"), said(&it, "b")), ("При".into(), "\u{FFFD}".repeat(said(&it, "b").chars().count())));
    std::fs::remove_dir_all(d).unwrap();
}

/// The attribute of an SVG tag as a number.
fn number(tag: &str, name: &str) -> Option<f64> {
    tag.split(&format!(" {name}=\"")).nth(1)?.split('"').next()?.parse().ok()
}

#[test]
fn what_stands_beside_the_plot_covers_no_label() {
    let d = folder("beside");
    for side in ["right", "left", "top", "bottom"] {
        for (legend, second) in [(false, false), (false, true), (true, false), (true, true)] {
            let second = if second { "yyaxis right\nplot(x, 40*cos(x), label=\"two\")\nylabel(\"right label\")" } else { "" };
            let legend = if legend { format!("legend outside {side}") } else { String::new() };
            let (svg, _) = saved(&d, "a.svg", &format!(
                "figure()\nx = linspace(0, 10, 50)\nplot(x, 1e5*sin(x), label=\"one\")\nxlabel(\"below\")\nylabel(\"left label\")\ntitle(\"the title\")\n{second}\n{legend}\nzoom_inset(2, 4, 5e4, 11e4, position=\"{side}\", outside=true)"
            ));
            let svg = String::from_utf8(svg).unwrap();
            let wide = number(&svg, "width").unwrap();
            let boxes: Vec<[f64; 4]> = svg
                .split("<rect")
                .skip(1)
                .filter_map(|t| Some([number(t, "x")?, number(t, "y")?, number(t, "width")?, number(t, "height")?]))
                .filter(|b| b[2] < wide * 0.9)
                .collect();
            assert!(!boxes.is_empty());
            for tag in svg.split("<text").skip(1) {
                if !["below", "left label", "right label", "the title"].iter().any(|l| tag.contains(&format!(">{l}<"))) {
                    continue;
                }
                let (x, y) = (number(tag, "x").unwrap(), number(tag, "y").unwrap());
                let hit = boxes.iter().find(|b| x > b[0] && x < b[0] + b[2] && y > b[1] && y < b[1] + b[3]);
                assert!(hit.is_none(), "{side} {legend} {second}: {hit:?} lies on {}", tag.split("</text>").next().unwrap());
            }
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_numbers_of_an_axis_differ_and_tiny_ones_are_not_zero() {
    let d = folder("far");
    let words = |body: &str| -> Vec<String> {
        let (svg, _) = saved(&d, "a.svg", body);
        let svg = String::from_utf8(svg).unwrap();
        svg.split("<text").skip(1).map(|t| t.split_once('>').unwrap().1.split("</text>").next().unwrap().to_string()).collect()
    };
    // seconds since 1970: each tick was "1.700000"
    let w = words("figure()\nplot(1700000000 + (0 to 60), sin(0 to 60))");
    assert!(w.iter().any(|t| t == "30") && w.iter().any(|t| t.contains("+1.7")) && !w.iter().any(|t| t.contains("1.700000")), "{w:?}");
    // 3.7001, 3.7002 V have the room, and for more digits the common part
    // stands at the end of the axis
    let w = words("figure()\nplot(0 to 5, 3.7001 + (0 to 5)*1e-4)");
    assert!(w.iter().any(|t| t == "3.70030"), "{w:?}");
    let w = words("figure()\nplot(0 to 5, 3.70001 + (0 to 5)*1e-5)");
    assert!(w.iter().any(|t| t == "3.0") && w.iter().any(|t| t.contains("3.7</tspan>")), "{w:?}");
    // pico on the right axis and at bars was "0"
    let w = words("figure()\nplot(0 to 5, 0 to 5)\nyyaxis right\nplot(0 to 5, (0 to 5)*1e-12)");
    assert!(w.iter().any(|t| t.contains("-12") || t.contains("−12")), "{w:?}");
    let w = words("figure()\nbar([1, 2, 3], [2e-12, 5e-12, 9e-12], values=true)");
    assert!(w.iter().filter(|t| t.contains("-12") || t.contains("−12")).count() >= 3, "{w:?}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_zoomed_region_far_away_and_a_heat_map_draw_no_box() {
    let d = folder("zoom_far");
    let svg = |file: &str, body: &str| {
        let (bytes, out) = saved(&d, file, body);
        (String::from_utf8(bytes).unwrap(), out)
    };
    // it was made of millions of dashes
    let (far, _) = svg("far.svg", "plot(0 to 10, 0 to 10)\nzoom_inset(1e6, 2e6, 4, 16)");
    assert!(far.len() < 60_000, "{}", far.len());
    let (near, _) = svg("near.svg", "plot(0 to 10, 0 to 10)\nzoom_inset(1, 2, 1, 2)");
    assert!(near.matches("<line").count() > far.matches("<line").count());
    let (heat, out) = svg("heat.svg", "heatmap([1,2;3,4])\nzoom_inset(0, 1, 0, 1, outside=true)");
    let (alone, _) = svg("alone.svg", "heatmap([1,2;3,4])");
    assert!(out.contains("zoom_inset shows lines and markers larger"), "{out}");
    assert_eq!(heat.matches("<rect").count(), alone.matches("<rect").count());
    let width = |s: &str| number(s.split("<rect").nth(3).unwrap(), "width");
    assert_eq!(width(&heat), width(&alone), "no room is kept for an inset that is not drawn");
}

#[test]
fn a_long_title_of_a_heat_map_has_two_lines() {
    let d = folder("heat_title");
    let long = "A long title of a heat map that does not fit on one line of the figure, however wide it is";
    for (file, chart) in [("h.svg", "heatmap([1,2;3,4])"), ("p.svg", "pie([1, 2, 3])")] {
        let (svg, _) = saved(&d, file, &format!("clear\n{chart}\ntitle(\"{long}\")"));
        let svg = String::from_utf8(svg).unwrap();
        assert!(svg.contains(">A long title") && !svg.contains(long), "{file}");
    }
}

#[test]
fn the_label_of_a_right_axis_stands_beyond_its_numbers() {
    let d = folder("right");
    for size in [11, 18] {
        let body = format!("fontsize({size})\nyyaxis right\nplot([1, 2, 3], [1.2345e-4, 2e-4, 3e-4])\nylabel(\"right\")");
        let (svg, _) = saved(&d, "r.svg", &body);
        let svg = String::from_utf8(svg).unwrap();
        let texts: Vec<&str> = svg.split("<text").skip(1).collect();
        let at = |t: &&str| number(t, "x").unwrap();
        let label = texts.iter().find(|t| t.contains(">right<")).map(at).unwrap();
        let first = texts.iter().filter(|t| t.contains("text-anchor=\"start\"")).map(at).fold(0.0, f64::max);
        // `1.5×10⁻⁴` in this type
        assert!(label - first > 3.9 * f64::from(size), "{size}: {first} to {label}");
    }
}

#[test]
fn the_number_of_a_root_is_no_value_to_fill_in() {
    let it = run("x = 7\na = \"$\\\\sqrt[3]{x}$\"\nb = \"[3]{x}\"");
    assert_eq!(said(&it, "a"), "$\\\\sqrt[3]{x}$");
    assert_eq!(said(&it, "b"), "[3]7");
}

#[test]
fn a_command_that_a_formula_does_not_know_is_said() {
    let d = folder("unknown");
    let (_, out) = saved(&d, "a.svg", r#"title("$\foo{x}$ and $\hat{x}$")"#);
    assert!(out.contains(r"`\foo` is not a command"), "{out}");
    let (_, out) = saved(&d, "a.tikz", r#"title("$\foo{x}$")"#);
    assert!(!out.contains("not a command"), "{out}");
    let (_, out) = saved(&d, "a.pdf", r#"title("$\\frac{\\hat Z}{2}$")"#);
    assert!(!out.contains("not a command"), "{out}");
    std::fs::remove_dir_all(d).unwrap();
}
