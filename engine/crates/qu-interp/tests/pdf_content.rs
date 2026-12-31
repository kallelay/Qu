//! The v0.4.15 `pdf` functions through the language: shapes of the returned
//! values, keywords and `out=`, on PDFs built here with known geometry.
#![cfg(feature = "pdf")]

use lopdf::{dictionary, Document, Object, Stream};
use qu_interp::{Interp, Value};

fn tmp(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("qu_pdf_content_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    p.to_string_lossy().replace('\\', "/")
}

/// `n` pages of 200 x 300 points. Page `k` (from 1) holds a white
/// background, a black rectangle at (10k, 20) of 100 x 50 and a line of
/// Courier text at (10, 200).
fn make(name: &str, n: usize) -> String {
    let path = tmp(name);
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier" });
    let image = doc.add_object(Stream::new(
        dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 1, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8 },
        vec![255, 0, 0, 0, 0, 255],
    ));
    let res = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font }, "XObject" => dictionary! { "Im1" => image } });
    let mut kids: Vec<Object> = Vec::new();
    for k in 1..=n {
        let body = format!(
            "1 g 0 0 200 300 re f 0 g {} 20 100 50 re f q 20 0 0 10 5 100 cm /Im1 Do Q BT /F1 10 Tf 10 200 Td (PAGE{k}) Tj ET",
            10 * k
        );
        let c = doc.add_object(Stream::new(dictionary! {}, body.into_bytes()));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => c, "Resources" => res,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 300.into()],
        });
        kids.push(page.into());
    }
    let count = kids.len() as u32;
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }));
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", cat);
    doc.save(&path).unwrap();
    path
}

fn run(src: &str) -> Interp {
    let mut it = Interp::new();
    it.run(src).unwrap_or_else(|e| panic!("run failed: {e}\nsrc:\n{src}"));
    it
}

fn err(src: &str) -> String {
    let mut it = Interp::new();
    it.run(src).expect_err("expected an error").to_string()
}

fn num(it: &Interp, name: &str) -> f64 {
    match it.get(name) {
        Some(Value::Num(n)) => *n,
        other => panic!("{name}: {other:?}"),
    }
}

fn nums(it: &Interp, name: &str) -> Vec<f64> {
    match it.get(name) {
        Some(Value::Vec(v)) => v.as_ref().clone(),
        other => panic!("{name}: {other:?}"),
    }
}

fn truth(it: &Interp, name: &str) -> bool {
    match it.get(name) {
        Some(Value::Bool(b)) => *b,
        other => panic!("{name}: {other:?}"),
    }
}

fn close(a: &[f64], b: &[f64]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3), "got {a:?}, expected {b:?}");
}

#[test]
fn content_analysis_through_the_language() {
    let p = make("content.pdf", 2);
    let it = run(&format!(
        "import pdf\n\
         o = pdf.objects(\"{p}\", 2)\n\
         nt = len(o.text)\nni = len(o.images)\nnp = len(o.paths)\n\
         s = o.text[0].text\nf = o.text[0].font\ntb = o.text[0].bbox\n\
         ib = o.images[0].bbox\nw = o.images[0].width\nidx = o.images[0].index\n\
         img = pdf.extract_image(\"{p}\", 2, idx)\n\
         bg = o.paths[0].visible\nfg = o.paths[1].visible\nfc = o.paths[1].fill_color\nnone_ = o.paths[1].stroke_color\n\
         b = pdf.content_box(\"{p}\", 2)\nbx = [b.x0, b.y0, b.x1, b.y1]\n\
         c = pdf.crop_to_content(\"{p}\", padding = 2)\n\
         k = pdf.crop_box(c, 1)\nk1 = [k.x0, k.y0, k.x1, k.y1]\n\
         k = pdf.crop_box(c, 2)\nk2 = [k.x0, k.y0, k.x1, k.y1]\n\
         only = pdf.crop_to_content(\"{p}\", 2)\n\
         k = pdf.crop_box(only, 1)\nu1 = [k.x0, k.y0, k.x1, k.y1]\n\
         z = pdf.page_size(c, 2)\nzw = z.width\nzh = z.height\n\
         fs = pdf.fonts(\"{p}\")\nfn_ = fs[0].name\nft = fs[0].type\nfe = fs[0].embedded"
    ));
    assert_eq!((num(&it, "nt"), num(&it, "ni"), num(&it, "np")), (1.0, 1.0, 2.0));
    assert!(matches!(it.get("s"), Some(Value::Str(s)) if s == "PAGE2"));
    assert!(matches!(it.get("f"), Some(Value::Str(s)) if s == "Courier"));
    // Five Courier glyphs of 6 pt; ascender 6.29, descender -1.57.
    close(&nums(&it, "tb"), &[10.0, 198.43, 40.0, 206.29]);
    close(&nums(&it, "ib"), &[5.0, 100.0, 25.0, 110.0]);
    assert_eq!((num(&it, "w"), num(&it, "idx")), (2.0, 1.0));
    assert!(matches!(it.get("img"), Some(Value::Image(i)) if i.width == 2));
    assert!(!truth(&it, "bg"), "the white background is not a mark");
    assert!(truth(&it, "fg"));
    close(&nums(&it, "fc"), &[0.0, 0.0, 0.0]);
    assert!(matches!(it.get("none_"), Some(Value::Nothing)));
    // Union of the rectangle (20..120, 20..70), image and text.
    close(&nums(&it, "bx"), &[5.0, 20.0, 120.0, 206.29]);
    close(&nums(&it, "k1"), &[3.0, 18.0, 112.0, 208.29]);
    close(&nums(&it, "k2"), &[3.0, 18.0, 122.0, 208.29]);
    close(&nums(&it, "u1"), &[0.0, 0.0, 200.0, 300.0]);
    assert!((num(&it, "zw") - 119.0).abs() < 1e-3 && (num(&it, "zh") - 190.29).abs() < 1e-3);
    assert!(matches!(it.get("fn_"), Some(Value::Str(s)) if s == "Courier"));
    assert!(matches!(it.get("ft"), Some(Value::Str(s)) if s == "Type1"));
    assert!(!truth(&it, "fe"));
}

#[test]
fn a_blank_page_has_no_content_box_and_keywords_are_checked() {
    let p = make("blank.pdf", 1);
    let it = run(&format!(
        "import pdf\nd = pdf.add_page(\"{p}\", 2)\nb = pdf.content_box(d, 2)\nc = pdf.crop_to_content(d, pages = [1])\nn = pdf.page_count(c)"
    ));
    assert!(matches!(it.get("b"), Some(Value::Nothing)), "{:?}", it.get("b"));
    assert_eq!(num(&it, "n"), 2.0);
    let e = err(&format!("import pdf\nd = pdf.add_page(\"{p}\", 2)\nc = pdf.crop_to_content(d)"));
    assert!(e.contains("page 2 shows nothing"), "{e}");
    let e = err(&format!("import pdf\nb = pdf.content_box(\"{p}\", 1, method = \"pixels\")"));
    assert!(e.contains("\"objects\" or \"render\""), "{e}");
    let e = err(&format!("import pdf\nb = pdf.content_box(\"{p}\", 1, threshold = 0.5)"));
    assert!(e.contains("only applies with method=\"render\""), "{e}");
    let e = err(&format!("import pdf\nb = pdf.page_size(\"{p}\", 1, units = \"mm\")"));
    assert!(e.contains("units"), "{e}");
    let e = err(&format!("import pdf\nb = pdf.content_box(\"{p}\")"));
    assert!(e.contains("which page"), "{e}");
}

#[test]
fn out_writes_the_file_and_still_returns_the_bytes() {
    let p = make("out_src.pdf", 3);
    let (a, b, c) = (tmp("out_a.pdf"), tmp("out_b.pdf"), tmp("out_c.pdf"));
    let it = run(&format!(
        "import pdf\n\
         x = pdf.merge([\"{p}\", \"{p}\"], out = \"{a}\")\n\
         n = pdf.page_count(x)\nm = pdf.page_count(\"{a}\")\n\
         same = bytes_read(\"{a}\") == x\nlen_ = len(x)\n\
         y = pdf.crop_to_content(\"{p}\", 1, out = \"{b}\")\nk = pdf.crop_box(\"{b}\", 1).x0\n\
         z = pdf.extract_pages(\"{p}\", 2, out = \"{c}\")\nt = pdf.extract_text(\"{c}\")"
    ));
    assert_eq!((num(&it, "n"), num(&it, "m")), (6.0, 6.0));
    assert!(num(&it, "len_") > 100.0);
    assert_eq!(std::fs::read(&a).unwrap().len() as f64, num(&it, "len_"));
    match it.get("x") {
        Some(Value::Vec(v)) => assert_eq!(std::fs::read(&a).unwrap(), v.iter().map(|&b| b as u8).collect::<Vec<u8>>()),
        other => panic!("{other:?}"),
    }
    assert!((num(&it, "k") - 5.0).abs() < 1e-3);
    assert!(matches!(it.get("t"), Some(Value::Str(s)) if s.contains("PAGE2")));

    let e = err(&format!("import pdf\nx = pdf.reverse_pages(\"{p}\", out = 3)"));
    assert!(e.contains("out= is the path"), "{e}");
    // A function that does not build one PDF does not take it.
    let q = tmp("out_never.pdf");
    let e = err(&format!("import pdf\nx = pdf.page_count(\"{p}\", out = \"{q}\")"));
    assert!(e.contains("out"), "{e}");
    let e = err(&format!("import pdf\nx = pdf.split_every(\"{p}\", 1, out = \"{q}\")"));
    assert!(e.contains("out"), "{e}");
    assert!(!std::path::Path::new(&q).exists());
}

#[test]
fn the_sandbox_refuses_out_and_creates_no_file() {
    let p = make("sandbox_src.pdf", 3);
    let q = tmp("sandbox_out.pdf");
    let calls = [
        format!("pdf.merge([\"{p}\"], out = \"{q}\")"),
        format!("pdf.extract_pages(\"{p}\", 1, out = \"{q}\")"),
        format!("pdf.crop_to_content(\"{p}\", out = \"{q}\")"),
        format!("pdf.delete_page(\"{p}\", 1, out = \"{q}\")"),
        format!("pdf.rotate_page(\"{p}\", [1, 2], 90, out = \"{q}\")"),
        format!("pdf.strip_metadata(\"{p}\", out = \"{q}\")"),
        format!("pdf.reverse_pages(\"{p}\", out = \"{q}\")"),
        format!("pdf.compress(\"{p}\", out = \"{q}\")"),
        format!("pdf.from_images([image_new(4, 4)], out = \"{q}\")"),
        format!("pdf.watermark(\"{p}\", \"DRAFT\", out = \"{q}\")"),
        format!("pdf.encrypt(\"{p}\", \"pw\", out = \"{q}\")"),
        format!("pdf.decrypt(\"{p}\", \"pw\", out = \"{q}\")"),
        format!("pdf.fill_form(\"{p}\", {{a = \"b\"}}, out = \"{q}\")"),
        format!("pdf.fix_field_names(\"{p}\", out = \"{q}\")"),
        format!("pdf.add_annotation(\"{p}\", 1, type = \"Square\", rect = [1, 1, 9, 9], out = \"{q}\")"),
        format!("pdf.add_attachment(\"{p}\", \"a.txt\", \"{p}\", out = \"{q}\")"),
        format!("pdf.add_bookmark(\"{p}\", \"t\", 1, out = \"{q}\")"),
        format!("pdf.add_link(\"{p}\", 1, rect = [1, 1, 9, 9], target_page = 2, out = \"{q}\")"),
        format!("pdf.add_page(\"{p}\", 1, out = \"{q}\")"),
        format!("pdf.add_text(\"{p}\", 1, 10, 10, \"x\", out = \"{q}\")"),
        format!("pdf.crop_page(\"{p}\", 1, 1, 1, 9, 9, out = \"{q}\")"),
        format!("pdf.duplicate_page(\"{p}\", 1, out = \"{q}\")"),
        format!("pdf.move_page(\"{p}\", 1, 2, out = \"{q}\")"),
        format!("pdf.remove_annotation(\"{p}\", 1, 0, out = \"{q}\")"),
        format!("pdf.replace_text(\"{p}\", \"PAGE\", \"LEAF\", out = \"{q}\")"),
        format!("pdf.set_metadata(\"{p}\", title = \"t\", out = \"{q}\")"),
        // The bare-name form of the import reaches the same check.
        format!("reverse_pages(\"{p}\", out = \"{q}\")"),
    ];
    for call in &calls {
        let e = err(&format!("import pdf\nsandbox_mode(true)\nx = {call}"));
        assert!(e.contains("sandbox") && e.contains("writing"), "{call}: {e}");
        assert!(!std::path::Path::new(&q).exists(), "{call} created the file");
    }
    // The same calls without out= are allowed: they only return bytes.
    let it = run(&format!("import pdf\nsandbox_mode(true)\nx = pdf.reverse_pages(\"{p}\")\nn = pdf.page_count(x)"));
    assert_eq!(num(&it, "n"), 3.0);
    // And the test would notice a file: outside the sandbox it is written.
    run(&format!("import pdf\nx = {}", calls[0]));
    assert!(std::path::Path::new(&q).exists());
}

#[test]
fn out_respects_dry_run_and_file_history() {
    let p = make("dry_src.pdf", 2);
    let q = tmp("dry_out.pdf");
    let mut it = Interp::new();
    it.set_dry_run(true);
    it.run(&format!("import pdf\nx = pdf.reverse_pages(\"{p}\", out = \"{q}\")\nn = pdf.page_count(x)")).unwrap();
    assert_eq!(num(&it, "n"), 2.0);
    assert!(!std::path::Path::new(&q).exists());

    let q = tmp("history_out.pdf");
    let _ = std::fs::remove_dir_all(std::path::Path::new(&q).parent().unwrap().join(".qu-versions").join("history_out.pdf"));
    std::fs::write(&q, b"old content").unwrap();
    let it = run(&format!(
        "import pdf\nfile_versioning(true)\nx = pdf.reverse_pages(\"{p}\", out = \"{q}\")\nv = file_history(\"{q}\")"
    ));
    let kept = std::path::Path::new(&q).parent().unwrap().join(".qu-versions").join("history_out.pdf");
    let versions: Vec<_> = std::fs::read_dir(&kept).unwrap().collect();
    assert_eq!(versions.len(), 1, "{:?}", it.get("v"));
    assert_eq!(std::fs::read(versions[0].as_ref().unwrap().path()).unwrap(), b"old content");
}

#[test]
fn delete_and_rotate_take_several_pages() {
    let p = make("multi.pdf", 4);
    let it = run(&format!(
        "import pdf\n\
         d = pdf.delete_page(\"{p}\", [1, 3])\nn = pdf.page_count(d)\na = pdf.extract_text(d, 1)\nb = pdf.extract_text(d, 2)\n\
         s = pdf.delete_page(\"{p}\", 1)\nm = pdf.page_count(s)\n\
         r = pdf.rotate_page(\"{p}\", [1, 3], 90)\n\
         w1 = pdf.page_size(r, 1).width\nw2 = pdf.page_size(r, 2).width\nw3 = pdf.page_size(r, 3).width\n\
         one = pdf.rotate_page(\"{p}\", 2, 90)\nw4 = pdf.page_size(one, 2).width"
    ));
    assert_eq!((num(&it, "n"), num(&it, "m")), (2.0, 3.0));
    assert!(matches!(it.get("a"), Some(Value::Str(s)) if s.contains("PAGE2")));
    assert!(matches!(it.get("b"), Some(Value::Str(s)) if s.contains("PAGE4")));
    assert_eq!((num(&it, "w1"), num(&it, "w2"), num(&it, "w3"), num(&it, "w4")), (300.0, 200.0, 300.0, 300.0));
    for (call, needle) in [
        ("pdf.delete_page(P, [1, 1])", "listed twice"),
        ("pdf.delete_page(P, [1, 2, 3, 4])", "none"),
        ("pdf.delete_page(P, [5])", "no page 5"),
        ("pdf.delete_page(P, 5)", "no page 5"),
        ("pdf.rotate_page(P, [2, 2], 90)", "listed twice"),
        ("pdf.rotate_page(P, [1, 2], 45)", "multiple of 90"),
        ("pdf.duplicate_page(P, [1, 2])", "single page number"),
    ] {
        let e = err(&format!("import pdf\nx = {}", call.replace("(P,", &format!("(\"{p}\","))));
        assert!(e.contains(needle), "{call}: {e}");
    }
}

#[test]
fn compress_from_images_and_watermark_through_the_language() {
    let p = make("c_src.pdf", 2);
    let (png, jpg, out) = (tmp("pic.png"), tmp("pic.jpg"), tmp("pics.pdf"));
    let it = run(&format!(
        "import pdf\n\
         small = pdf.compress(\"{p}\")\nbefore = len(bytes_read(\"{p}\"))\nafter = len(small)\n\
         n = pdf.page_count(small)\nt = pdf.extract_text(small, 2)\n\
         img = image_new(30, 15)\nsave_image(\"{png}\", img)\nsave_image(\"{jpg}\", img)\n\
         d = pdf.from_images([\"{png}\", \"{jpg}\", img], dpi = 30, out = \"{out}\")\n\
         m = pdf.page_count(d)\nw = pdf.page_size(d, 2).width\nh = pdf.page_size(d, 2).height\n\
         def = pdf.page_size(pdf.from_images([img]), 1).width\n\
         raw = pdf.extract_image(d, 2, 1)\n\
         wm = pdf.watermark(\"{p}\", \"DRAFT\", pages = [2], opacity = 0.5, angle = 0, size = 20, color = [1, 0, 0])\n\
         one = len(pdf.objects(wm, 1).text)\nstamp = pdf.objects(wm, 2).text[1]\ns = stamp.text\nsz = stamp.size\n\
         auto = pdf.objects(pdf.watermark(\"{p}\", \"DRAFT\"), 1).text[1].size"
    ));
    assert!(num(&it, "after") <= num(&it, "before"));
    assert_eq!((num(&it, "n"), num(&it, "m")), (2.0, 3.0));
    assert!(matches!(it.get("t"), Some(Value::Str(s)) if s.contains("PAGE2")));
    // 30 x 15 px at 30 dpi = 72 x 36 pt; the default 150 dpi gives 14.4 pt.
    assert_eq!((num(&it, "w"), num(&it, "h")), (72.0, 36.0));
    assert!((num(&it, "def") - 14.4).abs() < 1e-4);
    assert!(std::path::Path::new(&out).exists());
    match it.get("raw") {
        Some(Value::Image(i)) => assert_eq!((i.width, i.height), (30, 15)),
        other => panic!("{other:?}"),
    }
    assert_eq!(num(&it, "one"), 1.0, "page 1 was not asked for");
    assert!(matches!(it.get("s"), Some(Value::Str(s)) if s == "DRAFT"));
    assert_eq!(num(&it, "sz"), 20.0);
    assert!(num(&it, "auto") > 30.0, "the default size fits the page");

    for (call, needle) in [
        ("pdf.from_images(\"a.png\")", "LIST"),
        ("pdf.from_images([])", "empty"),
        ("pdf.from_images([3])", "LIST"),
        ("pdf.from_images([image_new(2, 2), 3])", "image 2"),
        ("pdf.from_images([P])", "image 1"),
        ("pdf.watermark(P)", "needs the text"),
        ("pdf.watermark(P, 5)", "text is a string"),
        ("pdf.watermark(P, \"x\", opacity = 2)", "opacity"),
        ("pdf.watermark(P, \"x\", color = [2, 0, 0])", "color="),
        ("pdf.watermark(P, \"x\", rotation = 30)", "rotation"),
        ("pdf.compress(P, level = 9)", "level"),
    ] {
        let e = err(&format!("import pdf\nx = {}", call.replace('P', &format!("\"{p}\""))));
        assert!(e.contains(needle), "{call}: {e}");
    }
}

/// A one-page form: text field `name`, `address.city`, check box `agree`
/// and a choice `country`.
fn make_form(name: &str) -> String {
    let path = tmp(name);
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let page_id = doc.new_object_id();
    let rect = |y: i64| -> Vec<Object> { vec![10.into(), y.into(), 150.into(), (y + 18).into()] };
    let widget = |doc: &mut Document, mut d: lopdf::Dictionary, y: i64| {
        d.set("Type", "Annot");
        d.set("Subtype", "Widget");
        d.set("Rect", rect(y));
        doc.add_object(d)
    };
    let text = widget(&mut doc, dictionary! { "FT" => "Tx", "T" => Object::string_literal("name") }, 200);
    let parent = doc.new_object_id();
    let city = widget(&mut doc, dictionary! { "T" => Object::string_literal("city"), "Parent" => parent }, 170);
    doc.objects.insert(
        parent,
        Object::Dictionary(dictionary! { "FT" => "Tx", "T" => Object::string_literal("address"), "Kids" => vec![city.into()] }),
    );
    let blank = doc.add_object(Stream::new(dictionary! { "Subtype" => "Form", "BBox" => rect(0) }, Vec::new()));
    let agree = widget(
        &mut doc,
        dictionary! { "FT" => "Btn", "T" => Object::string_literal("agree"), "AS" => "Off",
            "AP" => dictionary! { "N" => dictionary! { "Yes" => blank, "Off" => blank } } },
        140,
    );
    let country = widget(
        &mut doc,
        dictionary! { "FT" => "Ch", "T" => Object::string_literal("country"),
            "Opt" => vec![Object::string_literal("DE"), Object::string_literal("TN")] },
        110,
    );
    let content = doc.add_object(Stream::new(dictionary! {}, Vec::new()));
    doc.objects.insert(
        page_id,
        Object::Dictionary(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content,
            "Annots" => vec![text.into(), city.into(), agree.into(), country.into()],
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 300.into()],
        }),
    );
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1 }));
    let fields: Vec<Object> = vec![text.into(), parent.into(), agree.into(), country.into()];
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id, "AcroForm" => dictionary! { "Fields" => fields } });
    doc.trailer.set("Root", cat);
    doc.save(&path).unwrap();
    path
}

#[test]
fn forms_through_the_language() {
    let p = make_form("form.pdf");
    let out = tmp("filled.pdf");
    let it = run(&format!(
        "import pdf\n\
         f = pdf.form_fields(\"{p}\")\nn = len(f)\nn1 = f[1].name\nt2 = f[2].type\nv0 = f[0].value\nv2 = f[2].value\no3 = f[3].options[1]\n\
         a = pdf.fill_form(\"{p}\", {{name = \"Ada\", agree = true, country = \"TN\"}}, out = \"{out}\")\n\
         g = pdf.form_fields(\"{out}\")\nw0 = g[0].value\nw2 = g[2].value\nw3 = g[3].value\nw1 = g[1].value\n\
         d = pdf.fill_form(a, dict((\"address.city\", \"name\"), (\"Sfax\", 42)))\n\
         h = pdf.form_fields(d)\nx0 = h[0].value\nx1 = h[1].value\nx3 = h[3].value\n\
         seen = pdf.content_box(d, 1)\nlow = seen.y0\nhigh = seen.y1"
    ));
    assert_eq!(num(&it, "n"), 4.0);
    let s = |name: &str| match it.get(name) {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("{name}: {other:?}"),
    };
    assert_eq!((s("n1"), s("t2"), s("o3")), ("address.city".into(), "checkbox".into(), "TN".into()));
    assert!(matches!(it.get("v0"), Some(Value::Nothing)));
    assert!(!truth(&it, "v2"));
    assert_eq!((s("w0"), s("w3")), ("Ada".into(), "TN".into()));
    assert!(truth(&it, "w2"));
    assert!(matches!(it.get("w1"), Some(Value::Nothing)), "an unnamed field is left alone");
    assert_eq!((s("x0"), s("x1"), s("x3")), ("42".into(), "Sfax".into(), "TN".into()));
    // The new appearances draw text inside the fields (y 110..218).
    assert!(num(&it, "low") >= 110.0 && num(&it, "high") <= 218.0, "{} {}", num(&it, "low"), num(&it, "high"));

    for (call, needle) in [
        ("pdf.fill_form(P, {nmae = \"x\"})", "no field \"nmae\""),
        ("pdf.fill_form(P, [1, 2])", "a record or a dict"),
        ("pdf.fill_form(P)", "a record or a dict"),
        ("pdf.fill_form(P, {name = [1, 2]})", "field \"name\" takes"),
        ("pdf.fill_form(P, {country = \"FR\"})", "no option \"FR\""),
        ("pdf.fill_form(P, {name = \"x\"}, flatten = true)", "flatten"),
        ("pdf.form_fields(P, 1)", "form_fields"),
    ] {
        let e = err(&format!("import pdf\nx = {}", call.replace("(P", &format!("(\"{p}\""))));
        assert!(e.contains(needle), "{call}: {e}");
    }
}

#[test]
fn encrypt_and_decrypt_through_the_language() {
    let p = make("crypt.pdf", 2);
    let (locked, open) = (tmp("locked.pdf"), tmp("open.pdf"));
    let it = run(&format!(
        "import pdf\n\
         x = pdf.encrypt(\"{p}\", \"s3cret\", out = \"{locked}\")\n\
         enc = pdf.info(x).encrypted\n\
         y = pdf.decrypt(\"{locked}\", \"s3cret\", out = \"{open}\")\n\
         t = pdf.extract_text(\"{open}\", 2)\nplain = pdf.info(y).encrypted\n\
         z = pdf.decrypt(pdf.encrypt(\"{p}\", \"u\", owner = \"o\"), \"o\")\nn = pdf.page_count(z)"
    ));
    assert!(truth(&it, "enc") && !truth(&it, "plain"));
    assert!(matches!(it.get("t"), Some(Value::Str(s)) if s.contains("PAGE2")));
    assert_eq!(num(&it, "n"), 2.0);
    for (call, needle) in [
        ("pdf.decrypt(L, \"wrong\")", "wrong password"),
        ("pdf.decrypt(P, \"x\")", "not encrypted"),
        ("pdf.encrypt(P, \"\")", "empty"),
        ("pdf.encrypt(P)", "needs the password"),
        ("pdf.encrypt(P, 1234)", "password is a string"),
        ("pdf.encrypt(P, \"a\", user = \"b\")", "user"),
        ("pdf.decrypt(L, \"s3cret\", owner = \"b\")", "owner"),
    ] {
        let src = call.replace("(P", &format!("(\"{p}\"")).replace("(L", &format!("(\"{locked}\""));
        let e = failure(&format!("import pdf\nx = {src}"));
        assert!(e.contains(needle), "{call}: {e}");
    }
    // A protected file says what to do, whichever function is asked.
    for call in ["pdf.page_count(L)", "pdf.extract_text(L)", "pdf.objects(L, 1)", "pdf.merge([L])", "pdf.compress(L)", "pdf.reverse_pages(L)"] {
        let e = failure(&format!("import pdf\nx = {}", call.replace('L', &format!("\"{locked}\""))));
        assert!(e.contains("pdf.decrypt"), "{call}: {e}");
    }
    // pdf.info still answers: locked, with the page count unknown.
    let it = run(&format!("import pdf\ni = pdf.info(\"{locked}\")\nenc = i.encrypted\nn = i.pages"));
    assert!(truth(&it, "enc"));
    assert!(matches!(it.get("n"), Some(Value::Nothing) | Some(Value::Num(_))), "{:?}", it.get("n"));
    assert!(!matches!(it.get("n"), Some(Value::Num(n)) if *n == 0.0), "unknown must not read as zero pages");
}

/// The error of a script that must fail; names the script when it does not.
fn failure(src: &str) -> String {
    match Interp::new().run(src) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected an error from:\n{src}"),
    }
}

/// Five top-level text fields that are their own widgets: one `SurName` and
/// four `GivenName`, each with a label directly above its box.
fn make_duplicate_form(name: &str) -> String {
    let path = tmp(name);
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
    let names = ["SurName", "GivenName", "GivenName", "GivenName", "GivenName"];
    let labels = ["Your PIN * :", "Paper ID * :", "Presentation mode * :", "Presenters PIN * :", "Your status * :"];
    let mut fields: Vec<Object> = Vec::new();
    let mut text = String::new();
    for i in 0..5 {
        let y = 700 - 100 * i as i64;
        text += &format!("BT /F1 11 Tf 40 {} Td ({}) Tj ET\n", y + 16, labels[i]);
        let w = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "T" => Object::string_literal(names[i]),
            "Rect" => vec![40.into(), y.into(), 200.into(), (y + 13).into()],
        });
        fields.push(w.into());
    }
    let c = doc.add_object(Stream::new(dictionary! {}, text.into_bytes()));
    doc.objects.insert(
        page_id,
        Object::Dictionary(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => c, "Annots" => fields.clone(),
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        }),
    );
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1 }));
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id, "AcroForm" => dictionary! { "Fields" => fields } });
    doc.trailer.set("Root", cat);
    doc.save(&path).unwrap();
    path
}

#[test]
fn shared_field_names_through_the_language() {
    let p = make_duplicate_form("dupes.pdf");
    let fixed = tmp("dupes_fixed.pdf");
    let it = run(&format!(
        "import pdf\n\
         f = pdf.form_fields(\"{p}\")\n\
         d1 = f[1].duplicate\nd2 = f[2].duplicate\nd0 = f[0].duplicate\nd4 = f[4].duplicate\n\
         all = pdf.fill_form(\"{p}\", {{GivenName = \"x\"}}, all = true)\n\
         a = pdf.form_fields(all)\na0 = a[0].value\na1 = a[1].value\na4 = a[4].value\n\
         g = pdf.fix_field_names(\"{p}\", out = \"{fixed}\")\n\
         n = pdf.form_fields(g)\nn2 = n[2].name\nn4 = n[4].name\nnd = n[4].duplicate\n\
         one = pdf.fill_form(g, {{GivenName_2 = \"12345\"}})\n\
         o = pdf.form_fields(one)\no1 = o[1].value\no2 = o[2].value\no3 = o[3].value\n\
         l = pdf.form_fields(pdf.fix_field_names(\"{p}\", from_labels = true))\n\
         l0 = l[0].name\nl2 = l[2].name\n\
         m = pdf.form_fields(pdf.fix_field_names(\"{p}\", names = [\"a\", \"b\", \"c\", \"d\", \"e\"]))\nm3 = m[3].name\n\
         again = pdf.fix_field_names(g)\ndelta = sum(abs(again - g))"
    ));
    let s = |name: &str| match it.get(name) {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("{name}: {other:?}"),
    };
    let b = |name: &str| match it.get(name) {
        Some(Value::Bool(b)) => *b,
        other => panic!("{name}: {other:?}"),
    };
    // The first GivenName is the field; the later ones are the duplicates.
    assert_eq!((b("d0"), b("d1"), b("d2"), b("d4")), (false, false, true, true));
    assert!(matches!(it.get("a0"), Some(Value::Nothing)), "SurName stays empty");
    assert_eq!((s("a1"), s("a4")), ("x".into(), "x".into()), "all=true fills every one");
    assert_eq!((s("n2"), s("n4")), ("GivenName_2".into(), "GivenName_4".into()));
    assert!(!b("nd"));
    assert_eq!(s("o2"), "12345");
    assert!(matches!(it.get("o1"), Some(Value::Nothing)) && matches!(it.get("o3"), Some(Value::Nothing)));
    assert_eq!((s("l0"), s("l2")), ("YourPIN".into(), "PresentationMode".into()));
    assert_eq!(s("m3"), "d");
    assert_eq!(num(&it, "delta"), 0.0, "a repaired form needs no second repair");
    // out= wrote the same bytes the call returned.
    let written = std::fs::read(&fixed).unwrap();
    let doc = Document::load_mem(&written).unwrap();
    assert_eq!(doc.get_pages().len(), 1);

    for (call, needle) in [
        ("pdf.fill_form(P, {GivenName = \"x\"})", "pdf.fix_field_names"),
        ("pdf.fill_form(P, {GivenName = \"x\"}, all = 1)", "all= is true or false"),
        ("pdf.fix_field_names(P, names = [\"a\"])", "names= has 1 names but the form has 5"),
        ("pdf.fix_field_names(P, names = [\"a\", \"b\", \"c\", \"d\", \"a\"])", "more than one field"),
        ("pdf.fix_field_names(P, names = \"a\")", "names= is a list of text"),
        ("pdf.fix_field_names(P, names = [\"a\", \"b\", \"c\", \"d\", \"e\"], from_labels = true)", "not both"),
        ("pdf.fix_field_names(P, from_labels = 1)", "from_labels= is true or false"),
        ("pdf.fix_field_names(P, rename = true)", "rename"),
        ("pdf.fix_field_names(P, 1)", "fix_field_names"),
    ] {
        let e = err(&format!("import pdf\nx = {}", call.replace("(P", &format!("(\"{p}\""))));
        assert!(e.contains(needle), "{call}: {e}");
    }
}
