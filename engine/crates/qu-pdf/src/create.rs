//! `pdf.compress`, `pdf.from_images` and `pdf.watermark` (v0.4.15).

use lopdf::content::Content;
use lopdf::Dictionary;

use super::*;
use crate::content::{display_geometry, helvetica_width};
use crate::edit_text::{fmt_num, win_ansi};

// --------------------------------------------------------------- compress

/// Zlib at the highest level.
pub(crate) fn deflate(data: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(data).map_err(|e| e.to_string())?;
    z.finish().map_err(|e| e.to_string())
}

/// Store a stream smaller when that is possible without touching what it
/// decodes to: an unfiltered one is deflated, a plain Flate one (no
/// predictor parameters) is deflated again at the highest level.
fn shrink(s: &mut Stream) {
    // XMP metadata is meant to be readable without a PDF library.
    if !s.allows_compression || s.dict.get(b"Type").and_then(|o| o.as_name()).is_ok_and(|n| n == b"Metadata") {
        return;
    }
    let raw = match s.dict.get(b"Filter") {
        Err(_) => s.content.clone(),
        Ok(_) => {
            let plain_flate = s.filters().is_ok_and(|f| f.len() == 1 && f[0] == b"FlateDecode")
                && !s.dict.has(b"DecodeParms");
            if !plain_flate {
                return;
            }
            // A stream too large to inflate safely stays as it is.
            match s.decompressed_content_with_limit(crate::max_content_bytes()) {
                Ok(d) => d,
                Err(_) => return,
            }
        }
    };
    let Ok(packed) = deflate(&raw) else { return };
    // The /Filter entry costs about 19 bytes where there was none.
    let cost = if s.dict.has(b"Filter") { 0 } else { 19 };
    if packed.len() + cost < s.content.len() {
        s.dict.set("Filter", "FlateDecode");
        s.set_content(packed);
    }
}

/// Refuse a file that is, or was, encrypted: saving it again would silently
/// drop the protection.
pub(crate) fn refuse_encrypted(doc: &Document, who: &str) -> Result<(), String> {
    if doc.is_encrypted() || doc.was_encrypted() {
        return Err(format!("{who}: this PDF is encrypted -- remove that with pdf.decrypt first"));
    }
    Ok(())
}

/// The same document stored smaller: objects nothing refers to are dropped,
/// streams are deflated (again) at the highest level and the objects are
/// packed into object streams. Images are NOT downsampled or re-encoded, so
/// a file that is mostly JPEG pictures barely changes. When nothing is
/// gained the input bytes come back unchanged: the result is never larger.
pub fn compress(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut doc = load(bytes)?;
    refuse_encrypted(&doc, "compress")?;
    let pages = doc.get_pages().len();
    doc.prune_objects();
    for object in doc.objects.values_mut() {
        if let Object::Stream(s) = object {
            shrink(s);
        }
    }
    // Old cross-reference and object streams are rebuilt by the writer.
    doc.objects.retain(|_, o| !matches!(o, Object::Stream(s) if s.dict.has_type(b"XRef") || s.dict.has_type(b"ObjStm")));
    doc.renumber_objects();
    let classic = save(&mut doc.clone())?;
    let mut modern = Vec::new();
    let packed = doc.save_modern(&mut modern).is_ok();
    let mut best = bytes.to_vec();
    for candidate in [Some(classic), packed.then_some(modern)].into_iter().flatten() {
        // Only a result that reads back with every page counts.
        if candidate.len() < best.len() && Document::load_mem(&candidate).is_ok_and(|d| d.get_pages().len() == pages) {
            best = candidate;
        }
    }
    Ok(best)
}

// ------------------------------------------------------------ from images

/// One picture for `from_images`.
#[derive(Debug, Clone)]
pub enum PageImage {
    /// A JPEG file, embedded as it is.
    Jpeg(Vec<u8>),
    /// 8-bit RGB, row-major, top row first.
    Rgb { width: usize, height: usize, rgb: Vec<u8> },
}

struct JpegHeader {
    width: u32,
    height: u32,
    components: u8,
    adobe: bool,
}

fn jpeg_header(j: &[u8]) -> Result<JpegHeader, String> {
    if !j.starts_with(&[0xFF, 0xD8]) {
        return Err("not a JPEG (no start-of-image marker)".into());
    }
    let mut at = 2;
    let mut adobe = false;
    while at + 4 <= j.len() {
        if j[at] != 0xFF {
            return Err("damaged JPEG: a marker was expected".into());
        }
        let marker = j[at + 1];
        if marker == 0xFF {
            at += 1; // fill byte
            continue;
        }
        if marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            at += 2;
            continue;
        }
        let len = u16::from_be_bytes([j[at + 2], j[at + 3]]) as usize;
        let body = j.get(at + 4..at + 2 + len).ok_or("truncated JPEG header")?;
        if marker == 0xEE && body.starts_with(b"Adobe") {
            adobe = true;
        }
        if (0xC0..=0xCF).contains(&marker) && ![0xC4, 0xC8, 0xCC].contains(&marker) {
            if ![0xC0, 0xC1, 0xC2].contains(&marker) || body.first() != Some(&8) {
                return Err("only 8-bit baseline and progressive JPEGs can be put in a PDF as they are".into());
            }
            if body.len() < 6 {
                return Err("truncated JPEG frame header".into());
            }
            return Ok(JpegHeader {
                height: u16::from_be_bytes([body[1], body[2]]) as u32,
                width: u16::from_be_bytes([body[3], body[4]]) as u32,
                components: body[5],
                adobe,
            });
        }
        if marker == 0xDA {
            break;
        }
        at += 2 + len;
    }
    Err("this JPEG has no frame header".into())
}

/// The image XObject of one picture, with its pixel size.
fn image_xobject(img: &PageImage) -> Result<(Stream, u32, u32), String> {
    let mut dict = dictionary! { "Type" => "XObject", "Subtype" => "Image", "BitsPerComponent" => 8 };
    let (width, height, data, filter) = match img {
        PageImage::Jpeg(j) => {
            let h = jpeg_header(j)?;
            let space = match h.components {
                1 => "DeviceGray",
                3 => "DeviceRGB",
                4 => "DeviceCMYK",
                n => return Err(format!("a JPEG with {n} colour components is not supported")),
            };
            dict.set("ColorSpace", space);
            // Adobe writes CMYK inverted.
            if h.components == 4 && h.adobe {
                dict.set("Decode", [1, 0, 1, 0, 1, 0, 1, 0].iter().map(|&v| Object::Integer(v)).collect::<Vec<_>>());
            }
            (h.width, h.height, j.clone(), "DCTDecode")
        }
        PageImage::Rgb { width, height, rgb } => {
            if width.checked_mul(*height).and_then(|n| n.checked_mul(3)) != Some(rgb.len()) {
                return Err("pixel buffer does not match the image size".into());
            }
            let gray = rgb.chunks_exact(3).all(|p| p[0] == p[1] && p[1] == p[2]);
            dict.set("ColorSpace", if gray { "DeviceGray" } else { "DeviceRGB" });
            let data = if gray { deflate(&rgb.iter().step_by(3).copied().collect::<Vec<_>>())? } else { deflate(rgb)? };
            (*width as u32, *height as u32, data, "FlateDecode")
        }
    };
    if width == 0 || height == 0 {
        return Err("the image is empty".into());
    }
    dict.set("Width", width as i64);
    dict.set("Height", height as i64);
    dict.set("Filter", filter);
    let mut stream = Stream::new(dict, data);
    stream.allows_compression = false;
    Ok((stream, width, height))
}

/// A new PDF with one page per picture, in order. Each page is exactly the
/// picture at `dpi` pixels per inch (`pixels * 72 / dpi` points); resolution
/// recorded inside the image files is not read.
pub fn from_images(images: &[PageImage], dpi: f64) -> Result<Vec<u8>, String> {
    if images.is_empty() {
        return Err("from_images: the list is empty -- no pages to make".into());
    }
    if !(dpi > 0.0 && dpi.is_finite()) {
        return Err(format!("from_images: dpi={dpi} -- use a positive number"));
    }
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut kids = Vec::with_capacity(images.len());
    for (i, img) in images.iter().enumerate() {
        let fail = |e: String| format!("from_images: image {}: {e}", i + 1);
        let (stream, w, h) = image_xobject(img).map_err(fail)?;
        let (pw, ph) = (w as f64 * 72.0 / dpi, h as f64 * 72.0 / dpi);
        // The largest page side PDF readers are required to handle.
        if pw > 14400.0 || ph > 14400.0 {
            return Err(fail(format!("at dpi={dpi} the page would be {pw:.0} x {ph:.0} points; the limit is 14400 -- raise dpi=")));
        }
        let image_id = doc.add_object(stream);
        let body = format!("q {} 0 0 {} 0 0 cm /Im0 Do Q", fmt_num(pw), fmt_num(ph));
        let content_id = doc.add_object(Stream::new(dictionary! {}, body.into_bytes()));
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), Object::Real(pw as f32), Object::Real(ph as f32)],
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => image_id } },
            "Contents" => content_id,
        });
        kids.push(Object::Reference(page));
    }
    let count = kids.len() as u32;
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    save(&mut doc)
}

// -------------------------------------------------------------- watermark

/// What `watermark` stamps.
#[derive(Debug, Clone)]
pub struct Watermark {
    pub text: String,
    /// 1 is solid.
    pub opacity: f64,
    /// Degrees counter-clockwise from horizontal, on the page as displayed.
    pub angle: f64,
    /// Font size in points; `None` fits the text to each page.
    pub size: Option<f64>,
    pub color: [f64; 3],
}

/// A copy of the resource dictionary `key` of `resources` (inline or
/// referenced) with a new entry, under a name starting with `stem` that is
/// not taken. Returns that name.
fn add_resource(doc: &Document, resources: &mut Dictionary, key: &str, stem: &str, value: ObjectId) -> String {
    let mut sub = match resources.get(key.as_bytes()) {
        Ok(Object::Dictionary(d)) => d.clone(),
        Ok(Object::Reference(id)) => doc.get_dictionary(*id).cloned().unwrap_or_default(),
        _ => Dictionary::new(),
    };
    let mut n = 1;
    let name = loop {
        let candidate = format!("{stem}{n}");
        if !sub.has(candidate.as_bytes()) {
            break candidate;
        }
        n += 1;
    };
    sub.set(name.as_bytes().to_vec(), Object::Reference(value));
    resources.set(key, Object::Dictionary(sub));
    name
}

/// How many `q` of a page's content are never matched by a `Q`.
fn open_saves(doc: &Document, page: ObjectId) -> usize {
    let Ok(data) = doc.get_page_content_with_limit(page, crate::max_content_bytes()) else { return 0 };
    let Ok(content) = Content::decode(&data) else { return 0 };
    content.operations.iter().fold(0usize, |depth, op| match op.operator.as_str() {
        "q" => depth + 1,
        "Q" => depth.saturating_sub(1),
        _ => depth,
    })
}

/// `text` across the middle of each page (all pages when `None`), drawn over
/// the content in Helvetica with real transparency, upright with respect to
/// the page as displayed (`/Rotate` and `/CropBox` are taken into account).
pub fn watermark(bytes: &[u8], pages: Option<&[u32]>, mark: &Watermark) -> Result<Vec<u8>, String> {
    const WHO: &str = "watermark";
    if !(mark.opacity > 0.0 && mark.opacity <= 1.0) {
        return Err(format!("{WHO}: opacity={} -- use a value above 0 and at most 1", mark.opacity));
    }
    if !mark.angle.is_finite() {
        return Err(format!("{WHO}: angle= must be a number of degrees"));
    }
    if mark.size.is_some_and(|s| !(s > 0.0 && s.is_finite())) {
        return Err(format!("{WHO}: size= must be a positive number of points"));
    }
    if mark.text.trim().is_empty() {
        return Err(format!("{WHO}: the text is empty"));
    }
    let mut encoded = Vec::new();
    // Width of the text at size 1.
    let mut width = 0.0;
    for c in mark.text.chars() {
        let Some(b) = win_ansi(c).filter(|_| !c.is_control()) else {
            return Err(format!(
                "{WHO}: character U+{:04X} cannot be written -- the text is one line of Western European characters (WinAnsi)",
                c as u32
            ));
        };
        width += helvetica_width(b) / 1000.0;
        if matches!(b, b'(' | b')' | b'\\') {
            encoded.push(b'\\');
        }
        encoded.push(b);
    }
    let mut doc = load(bytes)?;
    let all: Vec<u32> = doc.get_pages().into_keys().collect();
    let wanted = pages.map(<[u32]>::to_vec).unwrap_or(all);
    distinct_pages(&wanted, WHO)?;
    let mut targets = Vec::with_capacity(wanted.len());
    for &p in &wanted {
        let id = find_page(&doc, p, WHO)?;
        targets.push((id, display_geometry(&doc, id, WHO, p)?));
    }
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding",
    });
    let alpha = Object::Real(mark.opacity as f32);
    let state = doc.add_object(dictionary! { "Type" => "ExtGState", "ca" => alpha.clone(), "CA" => alpha });
    for (id, (shown, rotate)) in targets {
        bake_inherited_attrs(&mut doc, id);
        let (w, h) = (shown.x1 - shown.x0, shown.y1 - shown.y0);
        let (dw, dh) = if rotate == 90 || rotate == 270 { (h, w) } else { (w, h) };
        let (sin, cos) = mark.angle.to_radians().sin_cos();
        // The largest size whose turned text box (cap height 0.718) stays
        // within 85 % of the page, and no taller than half its short side.
        const CAP: f64 = 0.718;
        let size = mark.size.unwrap_or_else(|| {
            let across = 0.85 * dw / (width * cos.abs() + CAP * sin.abs());
            let up = 0.85 * dh / (width * sin.abs() + CAP * cos.abs());
            across.min(up).min(0.5 * dw.min(dh))
        });
        // /Rotate turns the page clockwise for display: draw that much more.
        let (sin, cos) = (mark.angle + rotate as f64).to_radians().sin_cos();
        let (cx, cy) = (shown.x0 + w / 2.0, shown.y0 + h / 2.0);

        let mut resources = {
            let d = doc.get_dictionary(id).map_err(|e| e.to_string())?;
            match d.get(b"Resources") {
                Ok(Object::Dictionary(r)) => r.clone(),
                Ok(Object::Reference(r)) => doc.get_dictionary(*r).cloned().unwrap_or_default(),
                _ => Dictionary::new(),
            }
        };
        let font_name = add_resource(&doc, &mut resources, "Font", "QuWmF", font);
        let state_name = add_resource(&doc, &mut resources, "ExtGState", "QuWmG", state);

        let close = "Q\n".repeat(open_saves(&doc, id) + 1);
        let mut body = format!(
            "\n{close}q\n/{state_name} gs\n{} {} {} {} {} {} cm\nBT\n/{font_name} {} Tf\n{} {} {} rg\n{} {} Td\n(",
            fmt_num(cos),
            fmt_num(sin),
            fmt_num(-sin),
            fmt_num(cos),
            fmt_num(cx),
            fmt_num(cy),
            fmt_num(size),
            fmt_num(mark.color[0]),
            fmt_num(mark.color[1]),
            fmt_num(mark.color[2]),
            fmt_num(-width * size / 2.0),
            fmt_num(-CAP * size / 2.0),
        )
        .into_bytes();
        body.extend_from_slice(&encoded);
        body.extend_from_slice(b") Tj\nET\nQ\n");
        let head = doc.add_object(Stream::new(dictionary! {}, b"q\n".to_vec()));
        let tail = doc.add_object(Stream::new(dictionary! {}, body));
        let mut contents = vec![Object::Reference(head)];
        match doc.get_dictionary(id).ok().and_then(|d| d.get(b"Contents").ok()).cloned() {
            Some(Object::Array(a)) => contents.extend(a),
            Some(Object::Reference(r)) => match doc.get_object(r) {
                Ok(Object::Array(a)) => contents.extend(a.clone()),
                _ => contents.push(Object::Reference(r)),
            },
            _ => {}
        }
        contents.push(Object::Reference(tail));
        let d = doc.get_dictionary_mut(id).map_err(|e| e.to_string())?;
        d.set("Resources", Object::Dictionary(resources));
        d.set("Contents", Object::Array(contents));
    }
    // Transparency needs PDF 1.4.
    if doc.version.parse::<f64>().is_ok_and(|v| v < 1.4) {
        doc.version = "1.4".to_string();
    }
    save(&mut doc)
}
