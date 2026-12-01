//! Content analysis on PDFs built here with known geometry. Every expected
//! number is derived by hand from the content stream (see the comments).

use super::*;
use lopdf::{dictionary, Dictionary, Document, Object, Stream};

/// One page being built: its content, resources and boxes.
struct Page {
    content: Vec<u8>,
    media: [i64; 4],
    crop: Option<[i64; 4]>,
    rotate: i64,
}

fn page(content: &str) -> Page {
    Page { content: content.as_bytes().to_vec(), media: [0, 0, 200, 300], crop: None, rotate: 0 }
}

fn ints(v: [i64; 4]) -> Vec<Object> {
    v.iter().map(|&n| n.into()).collect()
}

/// Resources every test page shares: fonts F1 (Courier), H (Helvetica),
/// W (a font with /Widths), C (composite), T3 (Type3); image Im1 (2x1 RGB);
/// form Fm (see `build`); alpha states and colour spaces.
fn resources(doc: &mut Document) -> Dictionary {
    let courier = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier" });
    let helv = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
    let file = doc.add_object(Stream::new(dictionary! {}, vec![0u8; 4]));
    let desc = doc.add_object(dictionary! { "Type" => "FontDescriptor", "FontName" => "Mine", "Ascent" => 900, "Descent" => -300, "FontFile2" => file });
    let widths = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "Mine", "FirstChar" => 65,
        "Widths" => vec![500.into(), 700.into()], "FontDescriptor" => desc, "Encoding" => "WinAnsiEncoding",
    });
    let cid_desc = doc.add_object(dictionary! { "Type" => "FontDescriptor", "FontName" => "Cid", "Ascent" => 800, "Descent" => -200 });
    let cid = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "Cid", "DW" => 1000, "FontDescriptor" => cid_desc,
        "W" => vec![1.into(), Object::Array(vec![500.into(), 600.into()]), 3.into(), 5.into(), 250.into()],
    });
    let type0 = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "Cid", "Encoding" => "Identity-H",
        "DescendantFonts" => vec![cid.into()],
    });
    let type3 = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type3", "FontMatrix" => vec![0.01.into(), 0.into(), 0.into(), 0.01.into(), 0.into(), 0.into()],
        "FontBBox" => ints([0, 0, 50, 70]), "FirstChar" => 65, "Widths" => vec![50.into()],
    });
    let image = doc.add_object(Stream::new(
        dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 1, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8 },
        vec![255, 0, 0, 0, 0, 255],
    ));
    // Form: two squares, the second reaching past the /BBox.
    let form = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Form", "BBox" => ints([0, 0, 20, 20]),
            "Matrix" => vec![2.into(), 0.into(), 0.into(), 2.into(), 10.into(), 10.into()],
        },
        b"0 0 5 5 re f 10 10 50 50 re f".to_vec(),
    ));
    // A form holding the image, and a form that draws itself.
    let inner = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Form", "BBox" => ints([0, 0, 100, 100]),
            "Resources" => dictionary! { "XObject" => dictionary! { "Pic" => image }, "Font" => dictionary! { "Z" => type0 } },
        },
        b"q 10 0 0 20 1 2 cm /Pic Do Q".to_vec(),
    ));
    let looped = doc.new_object_id();
    doc.objects.insert(
        looped,
        Object::Stream(Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Form", "BBox" => ints([0, 0, 100, 100]),
                "Resources" => dictionary! { "XObject" => dictionary! { "Me" => looped } },
            },
            b"1 1 2 2 re f /Me Do".to_vec(),
        )),
    );
    dictionary! {
        "Font" => dictionary! { "F1" => courier, "H" => helv, "W" => widths, "C" => type0, "T3" => type3 },
        "XObject" => dictionary! { "Im1" => image, "Fm" => form, "Fi" => inner, "Loop" => looped },
        "ExtGState" => dictionary! { "Clear" => dictionary! { "ca" => 0, "CA" => 0 } },
        "ColorSpace" => dictionary! {
            "Spot" => vec!["Separation".into(), "Ink".into(), "DeviceCMYK".into(), Object::Null],
            "P" => "Pattern",
        },
    }
}

fn build(pages: Vec<Page>) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let res = resources(&mut doc);
    let res = doc.add_object(res);
    let mut kids: Vec<Object> = Vec::new();
    for p in pages {
        let content = doc.add_object(Stream::new(dictionary! {}, p.content));
        let mut d = dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content, "Resources" => res, "MediaBox" => ints(p.media),
        };
        if let Some(c) = p.crop {
            d.set("CropBox", ints(c));
        }
        if p.rotate != 0 {
            d.set("Rotate", p.rotate);
        }
        kids.push(doc.add_object(d).into());
    }
    let count = kids.len() as u32;
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }));
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", cat);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn one(content: &str) -> Vec<u8> {
    build(vec![page(content)])
}

fn close(a: [f64; 4], b: [f64; 4], tol: f64) {
    assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() <= tol), "got {a:?}, expected {b:?}");
}

fn arr(b: PageBox) -> [f64; 4] {
    [b.x0, b.y0, b.x1, b.y1]
}

fn cbox(content: &str) -> Option<[f64; 4]> {
    content_box(&one(content), 1, ContentMethod::Objects).unwrap().map(arr)
}

fn check(content: &str, expect: [f64; 4]) {
    close(cbox(content).unwrap_or_else(|| panic!("nothing visible in {content}")), expect, 1e-3);
}

#[test]
fn rectangles_strokes_matrices_and_curves() {
    check("10 20 100 50 re f", [10.0, 20.0, 110.0, 70.0]);
    // 4 pt wide line: 2 pt each side.
    check("4 w 10 10 m 50 10 l S", [8.0, 8.0, 52.0, 12.0]);
    // x -> 2x+10, y -> 3y+20.
    check("q 2 0 0 3 10 20 cm 0 0 5 5 re f Q", [10.0, 20.0, 20.0, 35.0]);
    // Quarter turn about (100,100): (x,y) -> (100-y, 100+x).
    check("0 1 -1 0 100 100 cm 0 0 10 20 re f", [80.0, 100.0, 100.0, 110.0]);
    // The control-point hull of a curve (the ink only reaches y = 40).
    check("10 10 m 10 50 50 50 50 10 c f", [10.0, 10.0, 50.0, 50.0]);
    // Stroke width under a 3x scale: 2 pt line becomes 6 pt.
    check("q 3 0 0 3 0 0 cm 2 w 10 10 m 20 10 l S Q", [27.0, 27.0, 63.0, 33.0]);
    // A close before the first segment keeps the starting point.
    check("10 10 m h 20 20 l S", [9.5, 9.5, 20.5, 20.5]);
    // A lone move adds nothing.
    check("10 10 20 20 re f 150 250 m n", [10.0, 10.0, 30.0, 30.0]);
}

#[test]
fn white_and_invisible_paint_do_not_count() {
    let mark = "0 g 10 20 100 50 re f";
    for white in ["1 1 1 rg", "1 g", "0 0 0 0 k", "/DeviceRGB cs 1 1 1 sc", "/Spot cs 0 scn"] {
        check(&format!("{white} 0 0 200 300 re f {mark}"), [10.0, 20.0, 110.0, 70.0]);
    }
    // Off-white and a full-strength spot ink or a pattern DO count.
    check("0.98 g 0 0 200 300 re f", [0.0, 0.0, 200.0, 300.0]);
    check("/Spot cs 1 scn 5 5 10 10 re f", [5.0, 5.0, 15.0, 15.0]);
    check("/P cs /Pat scn 5 5 10 10 re f", [5.0, 5.0, 15.0, 15.0]);
    // Fully transparent, white stroke, no-op paint.
    check(&format!("q /Clear gs 0 0 200 300 re f Q {mark}"), [10.0, 20.0, 110.0, 70.0]);
    check(&format!("1 G 9 w 0 0 200 300 re S {mark}"), [10.0, 20.0, 110.0, 70.0]);
    // A dark fill outlined in white is no wider than the fill.
    check("1 G 20 w 0 g 50 50 10 10 re B", [50.0, 50.0, 60.0, 60.0]);
    // Invisible text, white text and blank text.
    check(&format!("BT /F1 40 Tf 3 Tr 0 0 Td (hidden) Tj ET {mark}"), [10.0, 20.0, 110.0, 70.0]);
    check(&format!("BT /F1 40 Tf 1 g 0 0 Td (white) Tj ET {mark}"), [10.0, 20.0, 110.0, 70.0]);
    check(&format!("BT /F1 40 Tf 0 0 Td (   ) Tj ET {mark}"), [10.0, 20.0, 110.0, 70.0]);
    assert_eq!(cbox("1 g 0 0 200 300 re f"), None);
    assert_eq!(cbox(""), None);
}

#[test]
fn clipping_paths() {
    // `W n` paints nothing itself.
    check("0 0 200 300 re W n 50 60 10 10 re f", [50.0, 60.0, 60.0, 70.0]);
    assert_eq!(cbox("20 20 100 100 re W n"), None);
    // It does limit what follows.
    check("0 0 55 300 re W n 50 60 10 10 re f", [50.0, 60.0, 55.0, 70.0]);
    // ... until the state is restored.
    check("q 0 0 5 5 re W n Q 50 60 10 10 re f", [50.0, 60.0, 60.0, 70.0]);
    // Clipped away entirely.
    assert_eq!(cbox("0 0 5 5 re W n 50 60 10 10 re f"), None);
    let o = page_objects(&one("0 0 5 5 re W n 50 60 10 10 re f"), 1).unwrap();
    assert_eq!(o.paths.len(), 1, "the clip path itself is not listed");
    assert!(!o.paths[0].visible);
}

#[test]
fn path_objects_report_paint_and_colour() {
    let o = page_objects(&one("1 0 0 RG 0 0 1 rg 10 10 20 20 re B 0 0 0 1 k 50 50 5 5 re f 100 100 m 110 100 l S n"), 1).unwrap();
    assert_eq!(o.paths.len(), 3);
    let p = &o.paths[0];
    assert!(p.stroke && p.fill && p.visible);
    assert_eq!((p.stroke_color, p.fill_color), (Some([1.0, 0.0, 0.0]), Some([0.0, 0.0, 1.0])));
    close(p.bbox, [9.5, 9.5, 30.5, 30.5], 1e-9);
    let q = &o.paths[1];
    assert!(!q.stroke && q.fill);
    assert_eq!((q.stroke_color, q.fill_color), (None, Some([0.0, 0.0, 0.0])));
    assert!(o.paths[2].stroke && !o.paths[2].fill);
}

#[test]
fn text_boxes_from_each_kind_of_width_table() {
    let text = |content: &str| page_objects(&one(content), 1).unwrap().text;
    // Courier: 600 per glyph; ascender 629, descender -157.
    let t = text("BT /F1 10 Tf 20 100 Td (AB) Tj ET");
    assert_eq!((t[0].text.as_str(), t[0].font.as_str(), t[0].size), ("AB", "Courier", 10.0));
    close(t[0].bbox, [20.0, 98.43, 32.0, 106.29], 1e-6);
    // Leading and trailing blanks advance but are not ink.
    close(text("BT /F1 10 Tf 20 100 Td ( AB ) Tj ET")[0].bbox, [26.0, 98.43, 38.0, 106.29], 1e-6);
    // Helvetica without /Widths: H 722 + i 222 = 944.
    close(text("BT /H 10 Tf 0 100 Td (Hi) Tj ET")[0].bbox, [0.0, 97.93, 9.44, 107.18], 1e-6);
    // /Widths (A 500, B 700) with the descriptor's 900 / -300.
    close(text("BT /W 10 Tf 0 100 Td (AB) Tj ET")[0].bbox, [0.0, 97.0, 12.0, 109.0], 1e-6);
    // Composite: W gives CID 1 = 500, 2 = 600, 3..5 = 250, others DW 1000.
    close(text("BT /C 10 Tf 0 100 Td <0001000200030009> Tj ET")[0].bbox, [0.0, 98.0, 23.5, 108.0], 1e-6);
    // Type3: 50 * 0.01 = 0.5 em wide, 0.7 em tall.
    close(text("BT /T3 10 Tf 0 100 Td (A) Tj ET")[0].bbox, [0.0, 100.0, 5.0, 107.0], 1e-6);
    // A TJ adjustment of -1000 moves a whole em (10 pt) right: 6 + 10 + 6.
    close(text("BT /F1 10 Tf 0 100 Td [(A) -1000 (B)] TJ ET")[0].bbox, [0.0, 98.43, 22.0, 106.29], 1e-6);
    // 2 pt character spacing: B starts at 8. Then half horizontal scale.
    close(text("BT /F1 10 Tf 2 Tc 0 100 Td (AB) Tj ET")[0].bbox, [0.0, 98.43, 14.0, 106.29], 1e-6);
    close(text("BT /F1 10 Tf 50 Tz 0 100 Td (AB) Tj ET")[0].bbox, [0.0, 98.43, 6.0, 106.29], 1e-6);
    // The second operator starts where the first ended, one leading lower.
    let t = text("BT /F1 10 Tf 12 TL 0 100 Td (AB) Tj (C) Tj (D) ' ET");
    close(t[1].bbox, [12.0, 98.43, 18.0, 106.29], 1e-6);
    close(t[2].bbox, [0.0, 86.43, 6.0, 94.29], 1e-6);
    // Text matrix scale: effective size 20.
    let t = text("BT /F1 10 Tf 2 0 0 2 30 40 Tm (A) Tj ET");
    assert_eq!(t[0].size, 20.0);
    close(t[0].bbox, [30.0, 36.86, 42.0, 52.58], 1e-6);
    // Invisible text is listed, marked so.
    assert!(!text("BT /F1 10 Tf 3 Tr 0 100 Td (x) Tj ET")[0].visible);
}

#[test]
fn images_forms_and_inline_images() {
    let pdf = one("q 40 0 0 30 100 150 cm /Im1 Do Q q 10 0 0 10 5 5 cm BI /W 3 /H 1 /BPC 8 /CS /G ID abc EI Q");
    let o = page_objects(&pdf, 1).unwrap();
    assert_eq!(o.images.len(), 2);
    close(o.images[0].bbox, [100.0, 150.0, 140.0, 180.0], 1e-9);
    assert_eq!((o.images[0].width, o.images[0].height), (Some(2), Some(1)));
    // The index is the one extract_image and images() use.
    let index = o.images[0].index.expect("an XObject image has an index");
    match extract_image(&pdf, 1, index).unwrap() {
        ExtractedImage::Rgb { width, height, rgb } => assert_eq!((width, height, rgb), (2, 1, vec![255, 0, 0, 0, 0, 255])),
        other => panic!("{other:?}"),
    }
    close(o.images[1].bbox, [5.0, 5.0, 15.0, 15.0], 1e-9);
    assert_eq!((o.images[1].width, o.images[1].height, o.images[1].index), (Some(3), Some(1), None));

    // Form: p -> 2p + (10,10), then moved by (30,40). The second square is
    // clipped to the 20x20 BBox.
    let pdf = one("q 1 0 0 1 30 40 cm /Fm Do Q");
    let o = page_objects(&pdf, 1).unwrap();
    close(o.paths[0].bbox, [40.0, 50.0, 50.0, 60.0], 1e-9);
    close(o.paths[1].bbox, [60.0, 70.0, 80.0, 90.0], 1e-9);
    close(arr(content_box(&pdf, 1, ContentMethod::Objects).unwrap().unwrap()), [40.0, 50.0, 80.0, 90.0], 1e-9);

    // An image inside a form, with the form's own resources and index.
    let pdf = one("q 1 0 0 1 50 60 cm /Fi Do Q");
    let o = page_objects(&pdf, 1).unwrap();
    close(o.images[0].bbox, [51.0, 62.0, 61.0, 82.0], 1e-9);
    let listed = images(&pdf, Some(&[1])).unwrap();
    let want = listed.iter().find(|i| i.name == "Fi/Pic").expect("listed as Form/Image");
    assert_eq!(o.images[0].index, Some(want.index));

    // A form that draws itself is followed once.
    check("/Loop Do", [1.0, 1.0, 3.0, 3.0]);
}

#[test]
fn annotations_count_toward_the_content_box() {
    let pdf = one("10 10 10 10 re f");
    let pdf = add_annotation(&pdf, 1, "Square", [100.0, 100.0, 120.0, 130.0], None).unwrap();
    close(arr(content_box(&pdf, 1, ContentMethod::Objects).unwrap().unwrap()), [10.0, 10.0, 120.0, 130.0], 1e-3);
    // A link is not a mark.
    let linked = add_link(&one("10 10 10 10 re f"), 1, [0.0, 0.0, 200.0, 300.0], 1).unwrap();
    close(arr(content_box(&linked, 1, ContentMethod::Objects).unwrap().unwrap()), [10.0, 10.0, 20.0, 20.0], 1e-3);
}

#[test]
fn an_unparsable_stream_is_an_error_not_a_partial_answer() {
    let pdf = one("10 10 20 20 re f (never closed 100 100 20 20 re f");
    let e = content_box(&pdf, 1, ContentMethod::Objects).unwrap_err();
    assert!(e.contains("could not be parsed"), "{e}");
    assert!(page_objects(&pdf, 1).unwrap_err().contains("could not be parsed"));
    assert!(page_objects(&pdf, 2).unwrap_err().contains("no page 2"));
}

#[test]
fn offset_boxes_cropping_padding_and_page_size() {
    // Media box away from the origin; a square outside the page is unseen.
    let mut p = page("150 150 20 40 re f 0 0 10 10 re f");
    p.media = [100, 100, 300, 400];
    let pdf = build(vec![p]);
    close(arr(content_box(&pdf, 1, ContentMethod::Objects).unwrap().unwrap()), [150.0, 150.0, 170.0, 190.0], 1e-9);
    assert_eq!(page_size(&pdf, 1).unwrap(), (200.0, 300.0));

    let cropped = crop_to_content(&pdf, None, 5.0, ContentMethod::Objects).unwrap();
    close(arr(crop_box(&cropped, 1).unwrap()), [145.0, 145.0, 175.0, 195.0], 1e-3);
    close(arr(media_box(&cropped, 1).unwrap()), [100.0, 100.0, 300.0, 400.0], 1e-9);
    assert_eq!(page_size(&cropped, 1).unwrap(), (30.0, 50.0));
    // Padding is clamped to the media box: 150-100 < 100 on the left/bottom.
    let wide = crop_to_content(&pdf, None, 100.0, ContentMethod::Objects).unwrap();
    close(arr(crop_box(&wide, 1).unwrap()), [100.0, 100.0, 270.0, 290.0], 1e-3);
    assert!(crop_to_content(&pdf, None, -1.0, ContentMethod::Objects).unwrap_err().contains("padding"));
    assert!(crop_to_content(&pdf, Some(&[2]), 0.0, ContentMethod::Objects).unwrap_err().contains("no page 2"));

    // Rotated: the crop box is in user space, the size as displayed swaps.
    for rotate in [90, 270, -90] {
        let mut p = page("150 150 20 40 re f");
        p.media = [100, 100, 300, 400];
        p.rotate = rotate;
        let pdf = build(vec![p]);
        assert_eq!(page_size(&pdf, 1).unwrap(), (300.0, 200.0), "{rotate}");
        let c = crop_to_content(&pdf, None, 0.0, ContentMethod::Objects).unwrap();
        close(arr(crop_box(&c, 1).unwrap()), [150.0, 150.0, 170.0, 190.0], 1e-3);
        assert_eq!(page_size(&c, 1).unwrap(), (40.0, 20.0), "{rotate}");
    }

    // An existing crop box limits what counts as visible.
    let mut p = page("10 10 10 10 re f 150 150 10 10 re f");
    p.crop = Some([100, 100, 200, 300]);
    let pdf = build(vec![p]);
    close(arr(content_box(&pdf, 1, ContentMethod::Objects).unwrap().unwrap()), [150.0, 150.0, 160.0, 160.0], 1e-9);
    assert_eq!(page_size(&pdf, 1).unwrap(), (100.0, 200.0));

    // A single hairline still gets a box with area.
    let line = crop_to_content(&one("0 w 10 50 m 90 50 l S"), None, 0.0, ContentMethod::Objects).unwrap();
    close(arr(crop_box(&line, 1).unwrap()), [10.0, 49.5, 90.0, 50.5], 1e-3);
}

#[test]
fn crop_to_content_pages_and_blank_pages() {
    let pdf = build(vec![page("10 10 20 20 re f"), page("1 g 0 0 200 300 re f"), page("50 50 20 20 re f")]);
    let e = crop_to_content(&pdf, None, 0.0, ContentMethod::Objects).unwrap_err();
    assert!(e.contains("page 2 shows nothing"), "{e}");
    let c = crop_to_content(&pdf, Some(&[1, 3]), 0.0, ContentMethod::Objects).unwrap();
    close(arr(crop_box(&c, 1).unwrap()), [10.0, 10.0, 30.0, 30.0], 1e-3);
    close(arr(crop_box(&c, 2).unwrap()), [0.0, 0.0, 200.0, 300.0], 1e-9);
    close(arr(crop_box(&c, 3).unwrap()), [50.0, 50.0, 70.0, 70.0], 1e-3);
}

#[test]
fn fonts_are_listed_once_with_type_and_embedding() {
    let list = fonts(&build(vec![page(""), page("")])).unwrap();
    let get = |name: &str| list.iter().filter(|f| f.name == name).collect::<Vec<_>>();
    assert_eq!(list.len(), 5, "{list:?}");
    assert_eq!((get("Courier")[0].kind.as_str(), get("Courier")[0].embedded), ("Type1", false));
    assert_eq!((get("Mine")[0].kind.as_str(), get("Mine")[0].embedded), ("TrueType", true));
    assert_eq!((get("Cid")[0].kind.as_str(), get("Cid")[0].embedded), ("Type0/CIDFontType2", false));
    assert_eq!((get("")[0].kind.as_str(), get("")[0].embedded), ("Type3", true));
    assert_eq!(get("Helvetica").len(), 1);
}

#[test]
fn displayed_rectangles_map_back_to_user_space() {
    // A 200 x 300 pt box at (100, 200); a displayed rectangle 10..30 across,
    // 20..60 down from the top-left corner of the page as shown.
    let shown = PageBox { x0: 100.0, y0: 200.0, x1: 300.0, y1: 500.0 };
    let d = [10.0, 20.0, 30.0, 60.0];
    close(arr(display_to_user(d, shown, 0)), [110.0, 440.0, 130.0, 480.0], 1e-9);
    // Turned clockwise: the user bottom-left corner is displayed top-left.
    close(arr(display_to_user(d, shown, 90)), [120.0, 210.0, 160.0, 230.0], 1e-9);
    close(arr(display_to_user(d, shown, 180)), [270.0, 220.0, 290.0, 260.0], 1e-9);
    close(arr(display_to_user(d, shown, 270)), [240.0, 470.0, 280.0, 490.0], 1e-9);
}

#[test]
fn ink_pixels_bounds_the_non_white_ones() {
    let (w, h) = (6usize, 4usize);
    let mut rgb = vec![255u8; w * h * 3];
    assert_eq!(ink_pixels(&Rendered { width: w, height: h, rgb: rgb.clone() }, 0.99), None);
    let mut set = |x: usize, y: usize, v: [u8; 3]| rgb[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&v);
    set(2, 1, [0, 0, 0]);
    set(4, 2, [255, 255, 200]); // one channel below the limit is enough
    set(0, 0, [254, 254, 254]); // above 0.99 * 255: still paper
    let img = Rendered { width: w, height: h, rgb };
    assert_eq!(ink_pixels(&img, 0.99), Some([2, 1, 5, 3]));
    assert_eq!(ink_pixels(&img, 0.5), Some([2, 1, 3, 2]));
    assert_eq!(ink_pixels(&img, 1.0), Some([0, 0, 5, 3]));
}

/// The two methods against each other, which needs PDFium. Without it this
/// test SKIPS and says so (run with `--nocapture` to see which happened).
#[test]
fn render_and_object_boxes_agree_when_pdfium_is_available() {
    if let Err(e) = render(&one(""), 1, 10.0) {
        assert!(e.contains("pdfium-binaries"), "{e}");
        eprintln!("SKIPPED render_and_object_boxes_agree_when_pdfium_is_available: PDFium not found (set QU_PDFIUM)");
        return;
    }
    // At 144 dpi one pixel is half a point.
    let method = ContentMethod::Render { dpi: 144.0, threshold: 0.99 };
    for rotate in [0, 90, 180, 270] {
        for crop in [None, Some([110, 120, 280, 360])] {
            // An asymmetric shape, a white background and an image.
            let mut p = page("1 g 100 100 200 300 re f 0 g 150 160 20 40 re f 1 0 0 rg 200 250 30 10 re f q 25 0 0 15 180 300 cm /Im1 Do Q");
            p.media = [100, 100, 300, 400];
            p.crop = crop;
            p.rotate = rotate;
            let pdf = build(vec![p]);
            let expect = [150.0, 160.0, 230.0, 315.0];
            close(arr(content_box(&pdf, 1, ContentMethod::Objects).unwrap().unwrap()), expect, 1e-9);
            let seen = content_box(&pdf, 1, method).unwrap().unwrap();
            close(arr(seen), expect, 0.75);
        }
    }
    assert_eq!(content_box(&one("1 g 0 0 200 300 re f"), 1, method).unwrap(), None);
    // Text: the rendered ink lies inside the font-metric box.
    let pdf = one("BT /H 40 Tf 20 100 Td (Hxg) Tj ET");
    let outer = content_box(&pdf, 1, ContentMethod::Objects).unwrap().unwrap();
    let ink = content_box(&pdf, 1, method).unwrap().unwrap();
    assert!(
        ink.x0 >= outer.x0 - 1.0 && ink.x1 <= outer.x1 + 1.0 && ink.y0 >= outer.y0 - 1.0 && ink.y1 <= outer.y1 + 1.0,
        "ink {ink:?} outside {outer:?}"
    );
    assert!((ink.x1 - ink.x0) > 0.8 * (outer.x1 - outer.x0), "ink {ink:?} much narrower than {outer:?}");
    let e = content_box(&pdf, 1, ContentMethod::Render { dpi: 144.0, threshold: 0.0 }).unwrap_err();
    assert!(e.contains("threshold"), "{e}");
}
