//! `compress`, `from_images` and `watermark`.

use super::*;
use lopdf::content::Content;
use lopdf::{dictionary, Document, Object, Stream};

/// One page per entry of `pages` (`/Rotate`), 200 x 300 points, each with
/// `body` as its content. Unfiltered, so there is something to compress.
fn build(pages: &[i64], body: &str) -> Vec<u8> {
    let mut doc = Document::with_version("1.3");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier" });
    let res = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font } });
    let mut kids: Vec<Object> = Vec::new();
    for &rotate in pages {
        let c = doc.add_object(Stream::new(dictionary! {}, body.as_bytes().to_vec()));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => c, "Resources" => res, "Rotate" => rotate,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 300.into()],
        });
        kids.push(page.into());
    }
    let count = kids.len() as u32;
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }));
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", cat);
    // An object nothing refers to.
    doc.add_object(Stream::new(dictionary! {}, vec![b'u'; 5000]));
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

#[test]
fn compress_shrinks_keeps_the_content_and_drops_unused_objects() {
    let body = format!("BT /F1 12 Tf 10 100 Td (Compress me) Tj ET {}", "1 1 5 5 re f ".repeat(2000));
    let src = build(&[0, 0, 0], &body);
    let small = compress(&src).unwrap();
    assert!(small.len() < src.len() / 5, "{} -> {}", src.len(), small.len());
    assert_eq!(page_count(&small).unwrap(), 3);
    assert_eq!(extract_text(&small, Some(&[2])).unwrap(), extract_text(&src, Some(&[2])).unwrap());
    let doc = Document::load_mem(&small).unwrap();
    assert!(
        !doc.objects.values().any(|o| o.as_stream().is_ok_and(|s| s.content.iter().all(|&b| b == b'u') && !s.content.is_empty())),
        "the unreferenced stream survived"
    );
    let o = page_objects(&small, 1).unwrap();
    assert_eq!(o.paths.len(), 2000);
}

#[test]
fn compress_never_grows_a_file() {
    let once = compress(&build(&[0], "1 1 5 5 re f")).unwrap();
    let twice = compress(&once).unwrap();
    assert!(twice.len() <= once.len(), "{} -> {}", once.len(), twice.len());
    // Already as small as this writer makes it: handed back untouched.
    let thrice = compress(&twice).unwrap();
    assert!(thrice.len() <= twice.len());
    if thrice.len() == twice.len() {
        assert_eq!(thrice, twice);
    }
    assert!(compress(b"not a pdf").is_err());
}

fn xobject(pdf: &[u8], page: u32) -> Stream {
    let doc = Document::load_mem(pdf).unwrap();
    let id = doc.get_pages()[&page];
    let res = doc.get_dictionary(id).unwrap().get(b"Resources").unwrap().as_dict().unwrap().clone();
    let xo = res.get(b"XObject").unwrap().as_dict().unwrap();
    let image = xo.get(b"Im0").unwrap().as_reference().unwrap();
    doc.get_object(image).unwrap().as_stream().unwrap().clone()
}

/// The first bytes of a JPEG up to its frame header; enough for the reader.
fn jpeg(width: u16, height: u16, components: u8, sof: u8) -> Vec<u8> {
    let mut j = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, sof, 0, 8 + 3 * components, 8];
    j.extend_from_slice(&height.to_be_bytes());
    j.extend_from_slice(&width.to_be_bytes());
    j.push(components);
    j.extend(std::iter::repeat(0).take(3 * components as usize));
    j.extend_from_slice(&[0xFF, 0xD9]);
    j
}

#[test]
fn from_images_sizes_pages_by_dpi_and_passes_jpeg_through() {
    let j = jpeg(300, 150, 3, 0xC2);
    let gray = vec![7u8; 4 * 2 * 3];
    let colour: Vec<u8> = (0..2 * 2 * 3).collect();
    let pdf = from_images(
        &[
            PageImage::Jpeg(j.clone()),
            PageImage::Rgb { width: 4, height: 2, rgb: gray },
            PageImage::Rgb { width: 2, height: 2, rgb: colour.clone() },
        ],
        150.0,
    )
    .unwrap();
    assert_eq!(page_count(&pdf).unwrap(), 3);
    // 300 px at 150 dpi = 2 in = 144 pt.
    assert_eq!(page_size(&pdf, 1).unwrap(), (144.0, 72.0));
    let (w, h) = page_size(&pdf, 2).unwrap();
    assert!((w - 1.92).abs() < 1e-3 && (h - 0.96).abs() < 1e-3);
    let s = xobject(&pdf, 1);
    assert_eq!(s.content, j, "the JPEG bytes are embedded unchanged");
    assert_eq!(s.dict.get(b"Filter").unwrap().as_name().unwrap(), b"DCTDecode");
    assert_eq!(s.dict.get(b"ColorSpace").unwrap().as_name().unwrap(), b"DeviceRGB");
    assert_eq!(xobject(&pdf, 2).dict.get(b"ColorSpace").unwrap().as_name().unwrap(), b"DeviceGray");
    match extract_image(&pdf, 3, 1).unwrap() {
        ExtractedImage::Rgb { width, height, rgb } => assert_eq!((width, height, rgb), (2, 2, colour)),
        other => panic!("{other:?}"),
    }
    // The picture fills its page.
    let b = content_box(&pdf, 1, ContentMethod::Objects).unwrap().unwrap();
    assert_eq!((b.x0, b.y0, b.x1, b.y1), (0.0, 0.0, 144.0, 72.0));

    assert_eq!(xobject(&from_images(&[PageImage::Jpeg(jpeg(8, 8, 1, 0xC0))], 72.0).unwrap(), 1).dict.get(b"ColorSpace").unwrap().as_name().unwrap(), b"DeviceGray");
    assert!(from_images(&[], 150.0).unwrap_err().contains("empty"));
    assert!(from_images(&[PageImage::Jpeg(j.clone())], 0.0).unwrap_err().contains("dpi"));
    assert!(from_images(&[PageImage::Jpeg(jpeg(30000, 10, 3, 0xC0))], 72.0).unwrap_err().contains("14400"));
    assert!(from_images(&[PageImage::Jpeg(jpeg(8, 8, 3, 0xC9))], 72.0).unwrap_err().contains("baseline"));
    let e = from_images(&[PageImage::Jpeg(j), PageImage::Jpeg(vec![0xFF, 0xD8])], 72.0).unwrap_err();
    assert!(e.contains("image 2"), "{e}");
}

fn mark(text: &str) -> Watermark {
    Watermark { text: text.into(), opacity: 0.25, angle: 0.0, size: Some(20.0), color: [1.0, 0.0, 0.0] }
}

/// The watermark's box on each page, found by the content walker.
fn stamp_box(pdf: &[u8], page: u32) -> TextObject {
    let o = page_objects(pdf, page).unwrap();
    o.text.into_iter().find(|t| t.font == "Helvetica").expect("a watermark")
}

#[test]
fn watermark_is_centred_transparent_and_over_the_content() {
    // An unbalanced `q` and a scale that must not reach the stamp.
    let src = build(&[0], "q 5 0 0 5 0 0 cm BT /F1 12 Tf 1 1 Td (body) Tj ET");
    let out = watermark(&src, None, &mark("AB")).unwrap();
    // Helvetica A and B are 667 each: 26.68 pt wide at size 20, centred on
    // (100, 150); the baseline sits half a cap height (7.18) below.
    let t = stamp_box(&out, 1);
    assert_eq!((t.text.as_str(), t.size, t.visible), ("AB", 20.0, true));
    let want = [100.0 - 13.34, 142.82 - 0.207 * 20.0, 100.0 + 13.34, 142.82 + 0.718 * 20.0];
    assert!(t.bbox.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3), "{:?} vs {want:?}", t.bbox);
    // Drawn after the page's own text.
    assert_eq!(page_objects(&out, 1).unwrap().text.last().unwrap().text, "AB");
    let doc = Document::load_mem(&out).unwrap();
    let states: Vec<f32> = doc
        .objects
        .values()
        .filter_map(|o| o.as_dict().ok())
        .filter(|d| d.has_type(b"ExtGState"))
        .map(|d| d.get(b"ca").unwrap().as_float().unwrap())
        .collect();
    assert_eq!(states, vec![0.25]);
    assert!(doc.version.as_str() >= "1.4", "transparency needs 1.4, got {}", doc.version);
    let data = doc.get_page_content(doc.get_pages()[&1]);
    let ops = Content::decode(&data).unwrap().operations;
    assert!(ops.iter().any(|o| o.operator == "gs"));
    let (q, big_q) = ops.iter().fold((0, 0), |(a, b), o| (a + (o.operator == "q") as i32, b + (o.operator == "Q") as i32));
    assert_eq!(q, big_q, "saves and restores balance");
}

#[test]
fn watermark_reads_horizontally_on_rotated_pages() {
    let src = build(&[90, 180, 270, 0], "");
    let out = watermark(&src, None, &mark("WWWWWW")).unwrap();
    // The middle of the cap height is the page centre; the font box (718 up,
    // 207 down) then sits 2.07 pt toward the text's "down". Down on the
    // displayed page is user +x at /Rotate 90, +y at 180, -x at 270 and -y
    // unrotated -- which fixes both the angle and which way up it is.
    for (page, rotate, centre) in
        [(1u32, 90, (102.07, 150.0)), (2, 180, (100.0, 152.07)), (3, 270, (97.93, 150.0)), (4, 0, (100.0, 147.93))]
    {
        let b = stamp_box(&out, page).bbox;
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        // 6 x 944 x 20 / 1000 = 113.28 pt long: along y in user space on a
        // quarter-turned page, so that it displays along x.
        let long = if rotate % 180 == 0 { w } else { h };
        assert!((long - 113.28).abs() < 1e-3, "rotate {rotate}: {w} x {h}");
        let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        assert!((cx - centre.0).abs() < 1e-3 && (cy - centre.1).abs() < 1e-3, "rotate {rotate}: ({cx}, {cy})");
    }
}

#[test]
fn watermark_fits_the_page_selects_pages_and_validates() {
    let src = build(&[0, 0], "");
    let auto = Watermark { size: None, angle: 45.0, ..mark("CONFIDENTIAL") };
    let out = watermark(&src, Some(&[2]), &auto).unwrap();
    assert!(page_objects(&out, 1).unwrap().text.is_empty());
    let b = stamp_box(&out, 2).bbox;
    // Inside the page and most of the way across it.
    assert!(b[0] > 0.0 && b[1] > 0.0 && b[2] < 200.0 && b[3] < 300.0, "{b:?}");
    assert!(b[2] - b[0] > 150.0, "{b:?}");
    // Parentheses and non-ASCII WinAnsi survive.
    let t = stamp_box(&watermark(&src, None, &mark("(Ünpaid)")).unwrap(), 1);
    assert_eq!(t.text, "(Ünpaid)");
    for (bad, needle) in [
        (Watermark { opacity: 0.0, ..mark("x") }, "opacity"),
        (Watermark { opacity: 1.5, ..mark("x") }, "opacity"),
        (Watermark { size: Some(-1.0), ..mark("x") }, "size"),
        (mark("  "), "empty"),
        (mark("a\nb"), "one line"),
        (mark("日本"), "WinAnsi"),
    ] {
        let e = watermark(&src, None, &bad).unwrap_err();
        assert!(e.contains(needle), "{e}");
    }
    assert!(watermark(&src, Some(&[3]), &mark("x")).unwrap_err().contains("no page 3"));
    assert!(watermark(&src, Some(&[1, 1]), &mark("x")).unwrap_err().contains("twice"));
}
