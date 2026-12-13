//! What is on a page, and where (v0.4.15): `pdf.objects`,
//! `pdf.content_box`, `pdf.crop_to_content`, `pdf.page_size` and
//! `pdf.fonts`.
//!
//! Everything except `ContentMethod::Render` is read from the PDF's own
//! objects with `lopdf`. One walker follows the graphics state (`q`/`Q`,
//! `cm`, `gs`, colours, line width, clipping), path construction and
//! painting, the text state and its glyph advances, image and Form XObjects
//! (with `/Matrix` and `/BBox`, to a bounded depth) and inline images.
//!
//! All coordinates are PDF points in the page's default user space: origin
//! bottom-left, `y` up, `/Rotate` NOT applied -- the same space `media_box`
//! and `crop_page` use.
//!
//! # Approximations, stated
//!
//! * A curve is bounded by its control points (the convex hull contains the
//!   curve, so a box is never too small, but can be larger than the ink).
//! * A stroke widens its path's box by half the line width; miter spikes and
//!   projecting caps that reach further are not modelled.
//! * Text height is the font's ascent and descent, not the outline of the
//!   glyphs actually shown. Widths come from `/Widths`, `/W`/`/DW`; a
//!   standard-14 font that carries none uses built-in Helvetica / Times /
//!   Courier tables (bold and italic variants use the upright ones). A
//!   composite font is read as two bytes per glyph with code = CID, which is
//!   exact for `Identity-H`/`-V` and approximate for other CMaps; vertical
//!   writing is not modelled.
//! * Clipping is tracked as a bounding box, not as the exact clip outline.
//! * Optional-content layers that are switched off, soft masks and blend
//!   modes are ignored. Image pixels are not inspected, so an all-white
//!   picture counts as content (`ContentMethod::Render` sees pixels).

use std::collections::HashMap;
use std::rc::Rc;

use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Encoding};

use super::*;
use crate::extras::{deref, dict_of, int_key, mul, name_string, num_of, page_image_ids, resolve_cs, translate, Cs, M, IDENT};

// ------------------------------------------------------------------ types

/// `[x0, y0, x1, y1]`, `x0 <= x1`, `y0 <= y1`.
pub type Bounds = [f64; 4];

#[derive(Debug, Clone, PartialEq)]
pub struct TextObject {
    /// The characters of one text-showing operator (U+FFFD for a glyph the
    /// font's encoding cannot name).
    pub text: String,
    /// Box of the non-blank glyphs (of all glyphs when every one is blank).
    pub bbox: Bounds,
    /// `/BaseFont` name (or the resource name when the font has none).
    pub font: String,
    /// Effective size in points (font size times the matrices).
    pub size: f64,
    /// Whether it leaves a mark on white paper: `false` for invisible
    /// rendering (`Tr 3`), white or fully transparent paint, blank text,
    /// and anything clipped away or off the page.
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageObject {
    pub bbox: Bounds,
    /// Pixel size; `None` only for an inline image this reader cannot parse.
    pub width: Option<i64>,
    pub height: Option<i64>,
    /// The index `extract_image` takes; `None` for an inline image or one
    /// nested more than one Form XObject deep.
    pub index: Option<usize>,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PathObject {
    pub bbox: Bounds,
    pub stroke: bool,
    pub fill: bool,
    /// RGB in 0..1; `None` when not painted that way, or when the colour is
    /// a pattern, shading or spot colour this reader does not convert.
    pub stroke_color: Option<[f64; 3]>,
    pub fill_color: Option<[f64; 3]>,
    pub visible: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageObjects {
    pub text: Vec<TextObject>,
    pub images: Vec<ImageObject>,
    pub paths: Vec<PathObject>,
}

/// How `content_box` finds the content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ContentMethod {
    /// Union of the boxes of the visible objects (no external library).
    Objects,
    /// Render with PDFium at `dpi` and bound the pixels having a channel
    /// below `threshold * 255`.
    Render { dpi: f64, threshold: f64 },
}

// ----------------------------------------------------------------- bounds

pub(crate) fn norm_box(b: PageBox) -> PageBox {
    PageBox { x0: b.x0.min(b.x1), y0: b.y0.min(b.y1), x1: b.x0.max(b.x1), y1: b.y0.max(b.y1) }
}

fn union(a: Option<Bounds>, b: Bounds) -> Bounds {
    match a {
        None => b,
        Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
    }
}

/// The part of `b` inside `clip`; `None` when nothing of it is. A box with
/// real extent must overlap by more than an edge; a zero-width or
/// zero-height one (a hairline) only has to lie inside.
fn clip_to(b: Bounds, clip: Bounds) -> Option<Bounds> {
    let r = [b[0].max(clip[0]), b[1].max(clip[1]), b[2].min(clip[2]), b[3].min(clip[3])];
    let ok = |lo: f64, hi: f64, own: f64| if own > 0.0 { hi > lo } else { hi >= lo };
    (ok(r[0], r[2], b[2] - b[0]) && ok(r[1], r[3], b[3] - b[1])).then_some(r)
}

fn apply(m: &M, x: f64, y: f64) -> (f64, f64) {
    let m = &m.0;
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn points_box(pts: &[(f64, f64)]) -> Option<Bounds> {
    pts.iter().fold(None, |acc, &(x, y)| Some(union(acc, [x, y, x, y])))
}

/// Box of the rectangle `[x0, y0, x1, y1]` after `m`.
fn transform_rect(m: &M, r: Bounds) -> Bounds {
    let pts = [apply(m, r[0], r[1]), apply(m, r[2], r[1]), apply(m, r[2], r[3]), apply(m, r[0], r[3])];
    points_box(&pts).expect("four points")
}

// ----------------------------------------------------------------- colour

#[derive(Clone)]
enum Space {
    Gray,
    Rgb,
    Cmyk,
    Lab,
    /// Separation / DeviceN: a tint of zero puts no ink on the paper.
    Tint,
    Indexed(Rc<Vec<[u8; 3]>>),
    Pattern,
    Unknown,
}

type Rgb = Option<[f64; 3]>;

fn components_rgb(space: &Space, c: &[f64]) -> Rgb {
    let u = |v: f64| v.clamp(0.0, 1.0);
    match (space, c) {
        (Space::Gray, [g]) => Some([u(*g); 3]),
        (Space::Rgb, [r, g, b]) => Some([u(*r), u(*g), u(*b)]),
        (Space::Cmyk, [c, m, y, k]) => Some([(1.0 - u(*c)) * (1.0 - u(*k)), (1.0 - u(*m)) * (1.0 - u(*k)), (1.0 - u(*y)) * (1.0 - u(*k))]),
        (Space::Lab, [l, a, b]) => (*l >= 99.9 && a.abs() < 0.5 && b.abs() < 0.5).then_some([1.0; 3]),
        (Space::Tint, t) => (!t.is_empty() && t.iter().all(|v| *v <= 0.0)).then_some([1.0; 3]),
        (Space::Indexed(p), [i]) => p.get(i.max(0.0) as usize).map(|e| [e[0] as f64 / 255.0, e[1] as f64 / 255.0, e[2] as f64 / 255.0]),
        _ => None,
    }
}

fn initial_color(space: &Space) -> Rgb {
    match space {
        Space::Gray | Space::Rgb | Space::Cmyk => Some([0.0; 3]),
        Space::Indexed(p) => p.first().map(|e| [e[0] as f64 / 255.0, e[1] as f64 / 255.0, e[2] as f64 / 255.0]),
        _ => None,
    }
}

fn is_white(c: Rgb) -> bool {
    c.is_some_and(|c| c.iter().all(|&v| v >= 0.999))
}

// ------------------------------------------------------------------ fonts

/// Helvetica and Times-Roman advance widths for codes 32..=126 (AFM).
#[rustfmt::skip]
const HELVETICA: [u16; 95] = [
    278,278,355,556,556,889,667,222,333,333,389,584,278,333,278,278,
    556,556,556,556,556,556,556,556,556,556,278,278,584,584,584,556,
    1015,667,667,722,722,667,611,778,722,278,500,667,556,833,722,778,
    667,778,722,667,611,722,667,944,667,667,611,278,278,278,469,556,
    222,556,556,500,556,556,278,556,556,222,222,500,222,833,556,556,
    556,556,333,500,278,556,500,722,500,500,500,334,260,334,584,
];
#[rustfmt::skip]
const TIMES: [u16; 95] = [
    250,333,408,500,500,833,778,333,333,333,500,564,250,333,250,278,
    500,500,500,500,500,500,500,500,500,500,278,278,564,564,564,444,
    921,722,667,667,722,611,556,722,722,333,389,722,611,889,722,722,
    556,722,667,556,611,722,722,944,722,722,611,333,278,333,469,500,
    333,444,500,444,500,444,333,500,500,278,278,500,278,778,500,500,
    500,500,333,389,278,500,500,722,500,500,444,480,200,480,541,
];

/// Advance of a WinAnsi byte in Helvetica, per 1000 of the size.
pub(crate) fn helvetica_width(code: u8) -> f64 {
    match code {
        32..=126 => HELVETICA[(code - 32) as usize] as f64,
        _ => 556.0,
    }
}

struct Font<'d> {
    name: String,
    two_byte: bool,
    widths: HashMap<u32, f64>,
    default_width: f64,
    /// Text-space units per glyph-space unit (0.001, or Type3's FontMatrix).
    scale: f64,
    /// In text-space units per unit of font size.
    ascent: f64,
    descent: f64,
    encoding: Option<Encoding<'d>>,
}

fn nums(doc: &Document, o: &Object) -> Vec<f64> {
    deref(doc, o).as_array().map(|a| a.iter().filter_map(|v| num_of(deref(doc, v))).collect()).unwrap_or_default()
}

fn dict_num(doc: &Document, d: &Dictionary, key: &[u8]) -> Option<f64> {
    d.get(key).ok().and_then(|o| num_of(deref(doc, o)))
}

fn load_font<'d>(doc: &'d Document, res_name: &[u8], font: &'d Dictionary) -> Font<'d> {
    let sub = font.get(b"Subtype").map(|o| name_string(doc, o)).unwrap_or_default();
    let base = font.get(b"BaseFont").map(|o| name_string(doc, o)).unwrap_or_default();
    let name = if base.is_empty() { String::from_utf8_lossy(res_name).into_owned() } else { base.clone() };
    let encoding = font.get_font_encoding_with_limit(doc, crate::max_content_bytes()).ok();
    let mut widths = HashMap::new();
    let mut default_width = 500.0;
    let mut scale = 0.001;
    let two_byte = sub == "Type0";
    // The dictionary carrying widths and the descriptor.
    let carrier: &'d Dictionary = if two_byte {
        font.get(b"DescendantFonts")
            .ok()
            .and_then(|o| deref(doc, o).as_array().ok())
            .and_then(|a| a.first())
            .and_then(|o| dict_of(doc, o))
            .unwrap_or(font)
    } else {
        font
    };
    let lower = base.to_ascii_lowercase();
    // (ascent, descent) of the standard families.
    let (mut ascent, mut descent) = if lower.contains("helvetica") || lower.contains("arial") {
        (0.718, -0.207)
    } else if lower.contains("times") {
        (0.683, -0.217)
    } else if lower.contains("courier") {
        (0.629, -0.157)
    } else {
        (0.8, -0.2)
    };
    if two_byte {
        default_width = dict_num(doc, carrier, b"DW").unwrap_or(1000.0);
        if let Ok(w) = carrier.get(b"W") {
            if let Ok(items) = deref(doc, w).as_array() {
                let mut i = 0;
                while i + 1 < items.len() {
                    let Some(first) = num_of(deref(doc, &items[i])) else { break };
                    let first = first.max(0.0) as u32;
                    match deref(doc, &items[i + 1]) {
                        Object::Array(list) => {
                            for (k, v) in list.iter().take(70_000).enumerate() {
                                if let Some(v) = num_of(deref(doc, v)) {
                                    widths.insert(first.saturating_add(k as u32), v);
                                }
                            }
                            i += 2;
                        }
                        other => {
                            let (Some(last), Some(v)) = (num_of(other), items.get(i + 2).and_then(|v| num_of(deref(doc, v)))) else { break };
                            // CIDs are two bytes; a longer range is nonsense.
                            let last = (last.max(0.0) as u32).min(65_535);
                            for c in first..=last {
                                widths.insert(c, v);
                            }
                            i += 3;
                        }
                    }
                }
            }
        }
    } else {
        let first = dict_num(doc, font, b"FirstChar").unwrap_or(0.0).max(0.0) as u32;
        let list = font.get(b"Widths").map(|o| nums(doc, o)).unwrap_or_default();
        if list.is_empty() {
            let table: Option<&[u16; 95]> = if lower.contains("courier") {
                default_width = 600.0;
                None
            } else if lower.contains("times") {
                Some(&TIMES)
            } else if lower.contains("helvetica") || lower.contains("arial") {
                default_width = 556.0;
                Some(&HELVETICA)
            } else {
                None
            };
            if let Some(t) = table {
                for (k, w) in t.iter().enumerate() {
                    widths.insert(32 + k as u32, *w as f64);
                }
            }
        } else {
            default_width = 0.0;
            for (k, w) in list.iter().enumerate() {
                widths.insert(first.saturating_add(k as u32), *w);
            }
        }
    }
    let descriptor = carrier.get(b"FontDescriptor").ok().and_then(|o| dict_of(doc, o));
    if let Some(d) = descriptor {
        if !two_byte && !widths.is_empty() {
            if let Some(m) = dict_num(doc, d, b"MissingWidth") {
                default_width = m;
            }
        }
        let a = dict_num(doc, d, b"Ascent").unwrap_or(0.0) / 1000.0;
        let b = -(dict_num(doc, d, b"Descent").unwrap_or(0.0) / 1000.0).abs();
        let bbox = d.get(b"FontBBox").map(|o| nums(doc, o)).unwrap_or_default();
        if a > 0.0 && a < 3.0 {
            ascent = a;
            descent = b.max(-2.0);
        } else if bbox.len() == 4 && bbox[3] > bbox[1] {
            ascent = bbox[3] / 1000.0;
            descent = (bbox[1] / 1000.0).min(0.0);
        }
    }
    if sub == "Type3" {
        let m = font.get(b"FontMatrix").map(|o| nums(doc, o)).unwrap_or_default();
        let (a, d) = if m.len() == 6 { (m[0], m[3]) } else { (0.001, 0.001) };
        scale = a;
        let bbox = font.get(b"FontBBox").map(|o| nums(doc, o)).unwrap_or_default();
        if bbox.len() == 4 && bbox[3] != bbox[1] {
            let (p, q) = (bbox[1] * d, bbox[3] * d);
            ascent = p.max(q);
            descent = p.min(q).min(0.0);
        } else {
            (ascent, descent) = (0.8, -0.2);
        }
    }
    Font { name, two_byte, widths, default_width, scale, ascent, descent, encoding }
}

// ----------------------------------------------------------------- walker

#[derive(Clone)]
struct State<'d> {
    ctm: M,
    clip: Option<Bounds>,
    fill_space: Space,
    stroke_space: Space,
    fill: Rgb,
    stroke: Rgb,
    fill_alpha: f64,
    stroke_alpha: f64,
    line_width: f64,
    font: Option<Rc<Font<'d>>>,
    font_size: f64,
    char_space: f64,
    word_space: f64,
    h_scale: f64,
    leading: f64,
    rise: f64,
    render_mode: i64,
}

impl State<'_> {
    fn new(ctm: M) -> Self {
        State {
            ctm,
            clip: None,
            fill_space: Space::Gray,
            stroke_space: Space::Gray,
            fill: Some([0.0; 3]),
            stroke: Some([0.0; 3]),
            fill_alpha: 1.0,
            stroke_alpha: 1.0,
            line_width: 1.0,
            font: None,
            font_size: 1.0,
            char_space: 0.0,
            word_space: 0.0,
            h_scale: 1.0,
            leading: 0.0,
            rise: 0.0,
            render_mode: 0,
        }
    }
    fn fill_marks(&self) -> bool {
        self.fill_alpha > 0.0 && !is_white(self.fill)
    }
    fn stroke_marks(&self) -> bool {
        self.stroke_alpha > 0.0 && !is_white(self.stroke)
    }
}

/// Deepest Form XObject nesting that is followed.
const MAX_FORM_DEPTH: usize = 16;
/// Most operators one page (forms expanded) may hold.
const MAX_OPERATIONS: usize = 20_000_000;

struct Walker<'d> {
    doc: &'d Document,
    page_box: Bounds,
    out: PageObjects,
    /// Boxes of marks that are none of the three object kinds (shadings).
    other_marks: Vec<Bounds>,
    image_list: Vec<(String, ObjectId)>,
    fonts: HashMap<*const Dictionary, Rc<Font<'d>>>,
    form_stack: Vec<ObjectId>,
    budget: usize,
}

/// The operators of a content stream, or an error if any part of it could
/// not be parsed: `lopdf` otherwise returns the readable prefix without
/// saying so, and a box computed from half a page would crop the other half.
fn decode_all(mut data: Vec<u8>) -> Result<Vec<Operation>, String> {
    const END: &str = "quEndOfStream";
    data.extend_from_slice(b"\n");
    data.extend_from_slice(END.as_bytes());
    let mut ops = Content::decode(&data).map_err(|e| e.to_string())?.operations;
    match ops.pop() {
        Some(last) if last.operator == END && last.operands.is_empty() => Ok(ops),
        _ => Err("part of a content stream could not be parsed".into()),
    }
}

impl<'d> Walker<'d> {
    /// `category`/`name` looked up through the resource dictionaries,
    /// nearest first.
    fn resource(&self, res: &[&'d Dictionary], category: &[u8], name: &[u8]) -> Option<&'d Object> {
        let doc = self.doc;
        res.iter().find_map(|r| r.get(category).ok().and_then(|o| dict_of(doc, o)).and_then(|d| d.get(name).ok()))
    }

    fn color_space(&self, res: &[&'d Dictionary], name: &[u8]) -> Space {
        match name {
            b"DeviceGray" => return Space::Gray,
            b"DeviceRGB" => return Space::Rgb,
            b"DeviceCMYK" => return Space::Cmyk,
            b"Pattern" => return Space::Pattern,
            _ => {}
        }
        let Some(o) = self.resource(res, b"ColorSpace", name) else { return Space::Unknown };
        let resolved = deref(self.doc, o);
        let head = match resolved {
            Object::Array(a) => a.first().map(|f| name_string(self.doc, f)).unwrap_or_default(),
            other => name_string(self.doc, other),
        };
        match head.as_str() {
            "DeviceCMYK" => Space::Cmyk,
            "Lab" => Space::Lab,
            "Separation" | "DeviceN" => Space::Tint,
            "Pattern" => Space::Pattern,
            "ICCBased" => {
                let n = resolved
                    .as_array()
                    .ok()
                    .and_then(|a| a.get(1))
                    .and_then(|s| dict_of(self.doc, s))
                    .and_then(|d| int_key(self.doc, d, b"N"));
                match n {
                    Some(1) => Space::Gray,
                    Some(3) => Space::Rgb,
                    Some(4) => Space::Cmyk,
                    _ => Space::Unknown,
                }
            }
            _ => match resolve_cs(self.doc, resolved, 0) {
                Ok(Cs::Gray) => Space::Gray,
                Ok(Cs::Rgb) => Space::Rgb,
                Ok(Cs::Indexed { palette }) => Space::Indexed(Rc::new(palette)),
                Err(_) => Space::Unknown,
            },
        }
    }

    /// The effective clip of a state: its clip path within the page box.
    /// `(box to report, whether any of it can be seen)`.
    fn place(&self, g: &State, geom: Bounds) -> (Bounds, bool) {
        let clipped = match g.clip {
            None => Some(geom),
            Some(c) => clip_to(geom, c),
        };
        match clipped {
            Some(b) => (b, clip_to(b, self.page_box).is_some()),
            None => (geom, false),
        }
    }

    fn image(&mut self, g: &State, size: (Option<i64>, Option<i64>), index: Option<usize>, mask: bool) {
        let (bbox, seen) = self.place(g, transform_rect(&g.ctm, [0.0, 0.0, 1.0, 1.0]));
        let marks = if mask { g.fill_marks() } else { g.fill_alpha > 0.0 };
        self.out.images.push(ImageObject { bbox, width: size.0, height: size.1, index, visible: seen && marks });
    }

    fn run(&mut self, ops: &[Operation], res: &[&'d Dictionary], initial: State<'d>, prefix: &str, depth: usize) -> Result<(), String> {
        let mut g = initial;
        let mut stack: Vec<State<'d>> = Vec::new();
        let (mut tm, mut tlm) = (IDENT, IDENT);
        // Path points in page space, the pending `m` point, and whether the
        // path has any segment.
        let mut path: Vec<(f64, f64)> = Vec::new();
        let mut start: Option<(f64, f64)> = None;
        let mut subpath_start = (0.0, 0.0);
        let mut pending_clip = false;
        for op in ops {
            if self.budget == 0 {
                return Err(format!("the page expands to more than {MAX_OPERATIONS} operators"));
            }
            self.budget -= 1;
            let a = &op.operands;
            let v: Vec<f64> = a.iter().filter_map(num_of).collect();
            let name = || match a.first() {
                Some(Object::Name(n)) => Some(n.as_slice()),
                _ => None,
            };
            match op.operator.as_str() {
                "q" => stack.push(g.clone()),
                "Q" => {
                    if let Some(s) = stack.pop() {
                        g = s;
                    }
                }
                "cm" if v.len() == 6 => g.ctm = mul(&M([v[0], v[1], v[2], v[3], v[4], v[5]]), &g.ctm),
                "w" if v.len() == 1 => g.line_width = v[0].abs(),
                "gs" => {
                    let d = name().and_then(|n| self.resource(res, b"ExtGState", n)).and_then(|o| dict_of(self.doc, o));
                    if let Some(d) = d {
                        if let Some(x) = dict_num(self.doc, d, b"ca") {
                            g.fill_alpha = x;
                        }
                        if let Some(x) = dict_num(self.doc, d, b"CA") {
                            g.stroke_alpha = x;
                        }
                        if let Some(x) = dict_num(self.doc, d, b"LW") {
                            g.line_width = x.abs();
                        }
                    }
                }
                // -------------------------------------------------- colour
                "g" | "rg" | "k" => {
                    g.fill_space = match op.operator.as_str() {
                        "g" => Space::Gray,
                        "rg" => Space::Rgb,
                        _ => Space::Cmyk,
                    };
                    g.fill = components_rgb(&g.fill_space, &v);
                }
                "G" | "RG" | "K" => {
                    g.stroke_space = match op.operator.as_str() {
                        "G" => Space::Gray,
                        "RG" => Space::Rgb,
                        _ => Space::Cmyk,
                    };
                    g.stroke = components_rgb(&g.stroke_space, &v);
                }
                "cs" => {
                    if let Some(n) = name() {
                        g.fill_space = self.color_space(res, n);
                        g.fill = initial_color(&g.fill_space);
                    }
                }
                "CS" => {
                    if let Some(n) = name() {
                        g.stroke_space = self.color_space(res, n);
                        g.stroke = initial_color(&g.stroke_space);
                    }
                }
                // A trailing name selects a pattern: always a visible paint.
                "sc" | "scn" => {
                    g.fill = if matches!(a.last(), Some(Object::Name(_))) { None } else { components_rgb(&g.fill_space, &v) };
                }
                "SC" | "SCN" => {
                    g.stroke = if matches!(a.last(), Some(Object::Name(_))) { None } else { components_rgb(&g.stroke_space, &v) };
                }
                // ---------------------------------------------------- paths
                "m" if v.len() == 2 => {
                    let p = apply(&g.ctm, v[0], v[1]);
                    start = Some(p);
                    subpath_start = p;
                }
                "l" | "c" | "v" | "y" if v.len() >= 2 && v.len() % 2 == 0 => {
                    path.extend(start.take());
                    for c in v.chunks(2) {
                        path.push(apply(&g.ctm, c[0], c[1]));
                    }
                }
                // After `h` the current point is the subpath's start, which
                // is already among the points.
                // (With no segment yet, the pending `m` point simply stays.)
                "h" if !path.is_empty() => start = Some(subpath_start),
                "re" if v.len() == 4 => {
                    let (x, y, w, h) = (v[0], v[1], v[2], v[3]);
                    for (px, py) in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
                        path.push(apply(&g.ctm, px, py));
                    }
                    subpath_start = apply(&g.ctm, x, y);
                    start = None;
                }
                "W" | "W*" => pending_clip = true,
                "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "n" => {
                    let o = op.operator.as_str();
                    let stroke = matches!(o, "S" | "s" | "B" | "B*" | "b" | "b*");
                    let fill = matches!(o, "f" | "F" | "f*" | "B" | "B*" | "b" | "b*");
                    let geom = points_box(&path);
                    if let Some(geom) = geom.filter(|_| stroke || fill) {
                        let fill_vis = fill && g.fill_marks();
                        let stroke_vis = stroke && g.stroke_marks();
                        let mut b = geom;
                        // A visible stroke reaches half a line width beyond
                        // the path; an invisible one must not widen a fill.
                        if stroke && (stroke_vis || !fill_vis) {
                            let m = g.ctm.0;
                            let r = g.line_width / 2.0;
                            let (dx, dy) = (r * m[0].hypot(m[2]), r * m[1].hypot(m[3]));
                            b = [b[0] - dx, b[1] - dy, b[2] + dx, b[3] + dy];
                        }
                        let (bbox, seen) = self.place(&g, b);
                        self.out.paths.push(PathObject {
                            bbox,
                            stroke,
                            fill,
                            stroke_color: if stroke { g.stroke } else { None },
                            fill_color: if fill { g.fill } else { None },
                            visible: seen && (fill_vis || stroke_vis),
                        });
                    }
                    if pending_clip {
                        // An empty or disjoint clip path leaves nothing.
                        const NOTHING: Bounds = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
                        let new = geom.unwrap_or(NOTHING);
                        g.clip = Some(match g.clip {
                            None => new,
                            Some(c) => clip_to(new, c).unwrap_or(NOTHING),
                        });
                        pending_clip = false;
                    }
                    path.clear();
                    start = None;
                }
                "sh" => {
                    // A shading paints the whole current clip.
                    let area = g.clip.unwrap_or(self.page_box);
                    if g.fill_alpha > 0.0 && clip_to(area, self.page_box).is_some() {
                        self.other_marks.push(area);
                        self.out.paths.push(PathObject {
                            bbox: area,
                            stroke: false,
                            fill: true,
                            stroke_color: None,
                            fill_color: None,
                            visible: true,
                        });
                    }
                }
                // ----------------------------------------------------- text
                "BT" => {
                    tm = IDENT;
                    tlm = IDENT;
                }
                "Tf" => {
                    if let Some(n) = name() {
                        g.font = self.resource(res, b"Font", n).and_then(|o| dict_of(self.doc, o)).map(|d| {
                            let doc = self.doc;
                            self.fonts.entry(d as *const Dictionary).or_insert_with(|| Rc::new(load_font(doc, n, d))).clone()
                        });
                    }
                    if let Some(s) = a.get(1).and_then(num_of) {
                        g.font_size = s;
                    }
                }
                "Tc" if v.len() == 1 => g.char_space = v[0],
                "Tw" if v.len() == 1 => g.word_space = v[0],
                "Tz" if v.len() == 1 => g.h_scale = v[0] / 100.0,
                "TL" if v.len() == 1 => g.leading = v[0],
                "Ts" if v.len() == 1 => g.rise = v[0],
                "Tr" if v.len() == 1 => g.render_mode = v[0] as i64,
                "Td" | "TD" if v.len() == 2 => {
                    if op.operator == "TD" {
                        g.leading = -v[1];
                    }
                    tlm = mul(&translate(v[0], v[1]), &tlm);
                    tm = tlm;
                }
                "Tm" if v.len() == 6 => {
                    tlm = M([v[0], v[1], v[2], v[3], v[4], v[5]]);
                    tm = tlm;
                }
                "T*" => {
                    tlm = mul(&translate(0.0, -g.leading), &tlm);
                    tm = tlm;
                }
                "Tj" | "TJ" | "'" | "\"" => {
                    if op.operator == "\"" && a.len() == 3 {
                        g.word_space = num_of(&a[0]).unwrap_or(g.word_space);
                        g.char_space = num_of(&a[1]).unwrap_or(g.char_space);
                    }
                    if op.operator == "'" || op.operator == "\"" {
                        tlm = mul(&translate(0.0, -g.leading), &tlm);
                        tm = tlm;
                    }
                    let items: Vec<&Object> = match op.operator.as_str() {
                        "TJ" => match a.first() {
                            Some(Object::Array(x)) => x.iter().collect(),
                            _ => Vec::new(),
                        },
                        "\"" => a.get(2).into_iter().collect(),
                        _ => a.first().into_iter().collect(),
                    };
                    self.show(&g, &mut tm, &items);
                }
                // -------------------------------------------------- objects
                "BI" => {
                    let (mut size, mut mask) = ((None, None), false);
                    if let Some(Object::Stream(s)) = a.first() {
                        let get = |short: &[u8], long: &[u8]| s.dict.get(short).or_else(|_| s.dict.get(long)).ok();
                        size = (get(b"W", b"Width").and_then(|o| o.as_i64().ok()), get(b"H", b"Height").and_then(|o| o.as_i64().ok()));
                        mask = matches!(get(b"IM", b"ImageMask"), Some(Object::Boolean(true)));
                    }
                    self.image(&g, size, None, mask);
                }
                "Do" => {
                    let Some(n) = name() else { continue };
                    let Some(Object::Reference(id)) = self.resource(res, b"XObject", n) else { continue };
                    let id = *id;
                    let doc = self.doc;
                    let Ok(Object::Stream(s)) = doc.get_object(id) else { continue };
                    let full = format!("{prefix}{}", String::from_utf8_lossy(n));
                    match s.dict.get(b"Subtype").and_then(|o| o.as_name()) {
                        Ok(b"Image") => {
                            let index = self
                                .image_list
                                .iter()
                                .position(|(nm, i)| *i == id && *nm == full)
                                .or_else(|| self.image_list.iter().position(|(_, i)| *i == id))
                                .map(|p| p + 1);
                            let size = (int_key(doc, &s.dict, b"Width"), int_key(doc, &s.dict, b"Height"));
                            let mask = matches!(s.dict.get(b"ImageMask").map(|o| deref(doc, o)), Ok(Object::Boolean(true)));
                            self.image(&g, size, index, mask);
                        }
                        Ok(b"Form") => self.form(s, id, res, g.clone(), &format!("{full}/"), depth + 1)?,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Run a Form XObject: its `/Matrix` onto the CTM, its `/BBox` onto the
    /// clip, its own resources first.
    fn form(&mut self, s: &'d Stream, id: ObjectId, res: &[&'d Dictionary], mut g: State<'d>, prefix: &str, depth: usize) -> Result<(), String> {
        if depth > MAX_FORM_DEPTH {
            return Err(format!("Form XObjects are nested more than {MAX_FORM_DEPTH} deep"));
        }
        if self.form_stack.contains(&id) {
            return Ok(()); // a form that draws itself draws nothing more
        }
        let doc = self.doc;
        let matrix = s.dict.get(b"Matrix").map(|o| nums(doc, o)).unwrap_or_default();
        if matrix.len() == 6 {
            g.ctm = mul(&M([matrix[0], matrix[1], matrix[2], matrix[3], matrix[4], matrix[5]]), &g.ctm);
        }
        let bbox = s.dict.get(b"BBox").map(|o| nums(doc, o)).unwrap_or_default();
        if bbox.len() == 4 {
            let r = [bbox[0].min(bbox[2]), bbox[1].min(bbox[3]), bbox[0].max(bbox[2]), bbox[1].max(bbox[3])];
            let b = transform_rect(&g.ctm, r);
            g.clip = Some(match g.clip {
                None => b,
                Some(c) => match clip_to(b, c) {
                    Some(x) => x,
                    None => return Ok(()),
                },
            });
        }
        let data = if s.dict.get(b"Filter").is_ok() {
            s.decompressed_content_with_limit(crate::max_content_bytes())
                .map_err(|e| format!("a Form XObject cannot be decompressed: {e}"))?
        } else {
            s.content.clone()
        };
        let ops = decode_all(data)?;
        let mut chain: Vec<&'d Dictionary> = Vec::new();
        chain.extend(s.dict.get(b"Resources").ok().and_then(|o| dict_of(doc, o)));
        chain.extend_from_slice(res);
        self.form_stack.push(id);
        let r = self.run(&ops, &chain, g, prefix, depth);
        self.form_stack.pop();
        r
    }

    /// One text-showing operator: advance the text matrix and record the
    /// box of what it showed.
    fn show(&mut self, g: &State<'d>, tm: &mut M, items: &[&Object]) {
        let Some(font) = g.font.clone() else { return };
        let size = g.font_size;
        let first = mul(tm, &g.ctm);
        let effective = size.abs() * first.0[2].hypot(first.0[3]);
        let mut text = String::new();
        let mut all: Option<Bounds> = None;
        let mut ink: Option<Bounds> = None;
        for it in items {
            match it {
                Object::String(bytes, _) => {
                    for code_bytes in bytes.chunks(if font.two_byte { 2 } else { 1 }) {
                        let code = code_bytes.iter().fold(0u32, |c, &b| (c << 8) | b as u32);
                        let w = font.widths.get(&code).copied().unwrap_or(font.default_width) * font.scale;
                        let decoded = font
                            .encoding
                            .as_ref()
                            .and_then(|e| e.bytes_to_string(code_bytes).ok())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "\u{FFFD}".to_string());
                        let blank = decoded.chars().all(|c| c.is_whitespace() || c == '\0')
                            || (decoded == "\u{FFFD}" && !font.two_byte && code == 32);
                        let m = mul(tm, &g.ctm);
                        let advance = w * size * g.h_scale;
                        let b = transform_rect(
                            &m,
                            [
                                advance.min(0.0),
                                (font.descent * size).min(font.ascent * size) + g.rise,
                                advance.max(0.0),
                                (font.descent * size).max(font.ascent * size) + g.rise,
                            ],
                        );
                        all = Some(union(all, b));
                        if !blank {
                            ink = Some(union(ink, b));
                        }
                        text.push_str(&decoded);
                        let word = if !font.two_byte && code == 32 { g.word_space } else { 0.0 };
                        let tx = (w * size + g.char_space + word) * g.h_scale;
                        *tm = mul(&translate(tx, 0.0), tm);
                    }
                }
                other => {
                    if let Some(adj) = num_of(other) {
                        *tm = mul(&translate(-adj / 1000.0 * size * g.h_scale, 0.0), tm);
                    }
                }
            }
        }
        let Some(all) = all else { return };
        let paints = match g.render_mode {
            0 | 4 => g.fill_marks(),
            1 | 5 => g.stroke_marks(),
            2 | 6 => g.fill_marks() || g.stroke_marks(),
            _ => false, // 3 invisible, 7 clip only
        };
        let (bbox, seen) = self.place(g, ink.unwrap_or(all));
        self.out.text.push(TextObject {
            text,
            bbox,
            font: font.name.clone(),
            size: effective,
            visible: seen && paints && ink.is_some() && effective > 0.0,
        });
    }
}

fn resource_chain(doc: &Document, page_id: ObjectId) -> Vec<&Dictionary> {
    let mut out = Vec::new();
    if let Ok((own, inherited)) = doc.get_page_resources(page_id) {
        out.extend(own);
        out.extend(inherited.into_iter().filter_map(|id| doc.get_dictionary(id).ok()));
    }
    out
}

fn media_of(doc: &Document, id: ObjectId, who: &str, page: u32) -> Result<PageBox, String> {
    resolve_box(doc, id, b"MediaBox")?
        .map(norm_box)
        .ok_or_else(|| format!("{who}: page {page} has no /MediaBox, directly or inherited -- this PDF is malformed"))
}

/// The part of a page a viewer shows: the crop box within the media box
/// (the media box when they do not overlap).
fn visible_box(doc: &Document, id: ObjectId, who: &str, page: u32) -> Result<PageBox, String> {
    let m = media_of(doc, id, who, page)?;
    let c = resolve_box(doc, id, b"CropBox")?.map(norm_box).unwrap_or(m);
    let r = PageBox { x0: c.x0.max(m.x0), y0: c.y0.max(m.y0), x1: c.x1.min(m.x1), y1: c.y1.min(m.y1) };
    Ok(if r.x1 > r.x0 && r.y1 > r.y0 { r } else { m })
}

fn walk_page<'d>(doc: &'d Document, page_id: ObjectId, page_box: PageBox) -> Result<Walker<'d>, String> {
    let data = doc
        .get_page_content_with_limit(page_id, crate::max_content_bytes())
        .map_err(|e| crate::content_error("page content", &e))?;
    let ops = decode_all(data)?;
    let res = resource_chain(doc, page_id);
    let mut w = Walker {
        doc,
        page_box: [page_box.x0, page_box.y0, page_box.x1, page_box.y1],
        out: PageObjects::default(),
        other_marks: Vec::new(),
        image_list: page_image_ids(doc, page_id),
        fonts: HashMap::new(),
        form_stack: Vec::new(),
        budget: MAX_OPERATIONS,
    };
    w.run(&ops, &res, State::new(IDENT), "", 0)?;
    Ok(w)
}

/// The text runs, images and painted paths of one page (numbered from 1),
/// in drawing order within each list.
pub fn page_objects(bytes: &[u8], page: u32) -> Result<PageObjects, String> {
    let doc = load(bytes)?;
    let id = find_page(&doc, page, "objects")?;
    let shown = visible_box(&doc, id, "objects", page)?;
    let w = walk_page(&doc, id, shown).map_err(|e| format!("objects: page {page}: {e}"))?;
    Ok(w.out)
}

// ------------------------------------------------------------ content box

/// Annotation types a viewer draws even without an appearance stream.
const DRAWN_ANNOTATIONS: [&[u8]; 13] = [
    b"Square", b"Circle", b"Highlight", b"Underline", b"StrikeOut", b"Squiggly", b"Stamp", b"FreeText", b"Ink", b"Line",
    b"Polygon", b"PolyLine", b"Text",
];

/// Boxes of what the page's annotations show.
fn annotation_marks(doc: &Document, page_id: ObjectId, page_box: PageBox) -> Result<Vec<Bounds>, String> {
    let mut out = Vec::new();
    let Ok(annots) = doc.get_page_annotations(page_id) else { return Ok(out) };
    for a in annots {
        let subtype = a.get(b"Subtype").and_then(|o| o.as_name()).unwrap_or(b"");
        let flags = int_key(doc, a, b"F").unwrap_or(0);
        // Invisible (1), Hidden (2), NoView (32).
        if subtype == b"Popup" || flags & (1 | 2 | 32) != 0 {
            continue;
        }
        let r = a.get(b"Rect").map(|o| nums(doc, o)).unwrap_or_default();
        if r.len() != 4 {
            continue;
        }
        let rect = [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])];
        // The normal appearance: a stream, or a dictionary of states picked by /AS.
        let appearance = a.get(b"AP").ok().and_then(|o| dict_of(doc, o)).and_then(|ap| ap.get(b"N").ok()).and_then(|n| {
            match (n, deref(doc, n)) {
                (Object::Reference(id), Object::Stream(s)) => Some(Some((s, *id))),
                (_, Object::Dictionary(states)) => {
                    let state = a.get(b"AS").and_then(|o| o.as_name()).ok()?;
                    match states.get(state) {
                        Ok(Object::Reference(id)) => match doc.get_object(*id) {
                            Ok(Object::Stream(s)) => Some(Some((s, *id))),
                            _ => Some(None),
                        },
                        _ => Some(None), // no appearance for this state: draws nothing
                    }
                }
                _ => None,
            }
        });
        match appearance {
            Some(Some((s, id))) => {
                let m = s.dict.get(b"Matrix").map(|o| nums(doc, o)).unwrap_or_default();
                let m = if m.len() == 6 { M([m[0], m[1], m[2], m[3], m[4], m[5]]) } else { IDENT };
                let bb = s.dict.get(b"BBox").map(|o| nums(doc, o)).unwrap_or_default();
                if bb.len() != 4 {
                    continue;
                }
                let t = transform_rect(&m, [bb[0], bb[1], bb[2], bb[3]]);
                if !(t[2] > t[0] && t[3] > t[1]) {
                    continue;
                }
                // The transformed appearance box is fitted onto /Rect.
                let (sx, sy) = ((rect[2] - rect[0]) / (t[2] - t[0]), (rect[3] - rect[1]) / (t[3] - t[1]));
                let fit = M([sx, 0.0, 0.0, sy, rect[0] - t[0] * sx, rect[1] - t[1] * sy]);
                let mut w = Walker {
                    doc,
                    page_box: [page_box.x0, page_box.y0, page_box.x1, page_box.y1],
                    out: PageObjects::default(),
                    other_marks: Vec::new(),
                    image_list: Vec::new(),
                    fonts: HashMap::new(),
                    form_stack: Vec::new(),
                    budget: MAX_OPERATIONS,
                };
                w.form(s, id, &[], State::new(fit), "", 1)?;
                out.extend(visible_boxes(&w));
            }
            Some(None) => {}
            None => {
                if DRAWN_ANNOTATIONS.contains(&subtype) {
                    out.push(rect);
                }
            }
        }
    }
    Ok(out)
}

fn visible_boxes(w: &Walker) -> Vec<Bounds> {
    w.out
        .text
        .iter()
        .filter(|o| o.visible)
        .map(|o| o.bbox)
        .chain(w.out.images.iter().filter(|o| o.visible).map(|o| o.bbox))
        .chain(w.out.paths.iter().filter(|o| o.visible).map(|o| o.bbox))
        .chain(w.other_marks.iter().copied())
        .collect()
}

fn objects_content_box(doc: &Document, id: ObjectId, page: u32, who: &str) -> Result<Option<PageBox>, String> {
    let shown = visible_box(doc, id, who, page)?;
    let fail = |e: String| format!("{who}: page {page}: {e}");
    let w = walk_page(doc, id, shown).map_err(fail)?;
    let mut marks = visible_boxes(&w);
    marks.extend(annotation_marks(doc, id, shown).map_err(fail)?);
    let limit = [shown.x0, shown.y0, shown.x1, shown.y1];
    let total = marks.into_iter().filter_map(|b| clip_to(b, limit)).fold(None, |acc, b| Some(union(acc, b)));
    Ok(total.map(|b| PageBox { x0: b[0], y0: b[1], x1: b[2], y1: b[3] }))
}

/// A rectangle of the DISPLAYED page (points from its top-left corner,
/// `y` down) in user space, for a page showing `shown` rotated `rotate`
/// degrees clockwise.
pub(crate) fn display_to_user(d: Bounds, shown: PageBox, rotate: i64) -> PageBox {
    let map = |x: f64, y: f64| match rotate.rem_euclid(360) {
        90 => (shown.x0 + y, shown.y0 + x),
        180 => (shown.x1 - x, shown.y0 + y),
        270 => (shown.x1 - y, shown.y1 - x),
        _ => (shown.x0 + x, shown.y1 - y),
    };
    let (a, b) = (map(d[0], d[1]), map(d[2], d[3]));
    norm_box(PageBox { x0: a.0, y0: a.1, x1: b.0, y1: b.1 })
}

/// The box of the pixels of `img` having a channel below `threshold * 255`,
/// as `[x0, y0, x1, y1]` in pixel edges from the top-left.
pub(crate) fn ink_pixels(img: &Rendered, threshold: f64) -> Option<[usize; 4]> {
    let limit = threshold * 255.0;
    let mut b: Option<[usize; 4]> = None;
    for (i, px) in img.rgb.chunks_exact(3).enumerate() {
        if px.iter().any(|&c| (c as f64) < limit) {
            let (x, y) = (i % img.width, i / img.width);
            b = Some(match b {
                None => [x, y, x + 1, y + 1],
                Some(b) => [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)],
            });
        }
    }
    b
}

fn render_content_box(bytes: &[u8], doc: &Document, id: ObjectId, page: u32, dpi: f64, threshold: f64, who: &str) -> Result<Option<PageBox>, String> {
    if !(threshold > 0.0 && threshold <= 1.0) {
        return Err(format!("{who}: threshold={threshold} -- use a value above 0 and at most 1"));
    }
    let shown = visible_box(doc, id, who, page)?;
    let rotate = resolve_rotate(doc, id)?.rem_euclid(360);
    let img = render(bytes, page, dpi)?;
    let Some(p) = ink_pixels(&img, threshold) else { return Ok(None) };
    let (w, h) = (shown.x1 - shown.x0, shown.y1 - shown.y0);
    let (dw, dh) = if rotate == 90 || rotate == 270 { (h, w) } else { (w, h) };
    let (sx, sy) = (dw / img.width as f64, dh / img.height as f64);
    let d = [p[0] as f64 * sx, p[1] as f64 * sy, p[2] as f64 * sx, p[3] as f64 * sy];
    Ok(Some(display_to_user(d, shown, rotate)))
}

fn box_by(bytes: &[u8], doc: &Document, id: ObjectId, page: u32, method: ContentMethod, who: &str) -> Result<Option<PageBox>, String> {
    match method {
        ContentMethod::Objects => objects_content_box(doc, id, page, who),
        ContentMethod::Render { dpi, threshold } => render_content_box(bytes, doc, id, page, dpi, threshold, who),
    }
}

/// The tight box of what a page visibly shows, inside its crop box;
/// `None` for a page showing nothing.
pub fn content_box(bytes: &[u8], page: u32, method: ContentMethod) -> Result<Option<PageBox>, String> {
    let doc = load(bytes)?;
    let id = find_page(&doc, page, "content_box")?;
    box_by(bytes, &doc, id, page, method, "content_box")
}

/// A new PDF with `/CropBox` set to each page's content box grown by
/// `padding` points and kept inside the media box. `pages` defaults to all.
/// A page that shows nothing is an error, never a made-up box.
pub fn crop_to_content(bytes: &[u8], pages: Option<&[u32]>, padding: f64, method: ContentMethod) -> Result<Vec<u8>, String> {
    const WHO: &str = "crop_to_content";
    if !(padding >= 0.0 && padding.is_finite()) {
        return Err(format!("{WHO}: padding={padding} -- use a number of points, 0 or more"));
    }
    let mut doc = load(bytes)?;
    let all: Vec<u32> = doc.get_pages().into_keys().collect();
    let wanted = pages.map(<[u32]>::to_vec).unwrap_or(all);
    if wanted.is_empty() {
        return Err(format!("{WHO}: no pages asked for"));
    }
    let mut boxes = Vec::with_capacity(wanted.len());
    for &p in &wanted {
        let id = find_page(&doc, p, WHO)?;
        let Some(c) = box_by(bytes, &doc, id, p, method, WHO)? else {
            return Err(format!("{WHO}: page {p} shows nothing, so there is no content to crop to -- leave it out with pages="));
        };
        let m = media_of(&doc, id, WHO, p)?;
        // A crop box must have some area, even around a single hairline.
        let widen = |lo: f64, hi: f64, min: f64, max: f64| {
            let (mut lo, mut hi) = ((lo - padding).max(min), (hi + padding).min(max));
            if hi - lo < 1.0 {
                let mid = (lo + hi) / 2.0;
                lo = (mid - 0.5).max(min);
                hi = (lo + 1.0).min(max);
            }
            (lo, hi)
        };
        let (x0, x1) = widen(c.x0, c.x1, m.x0, m.x1);
        let (y0, y1) = widen(c.y0, c.y1, m.y0, m.y1);
        boxes.push((id, [x0, y0, x1, y1]));
    }
    for (id, b) in boxes {
        // Box coordinates are written to 4 decimals' worth of f32 anyway.
        let d = doc.get_dictionary_mut(id).map_err(|e| e.to_string())?;
        d.set("CropBox", b.iter().map(|&v| Object::Real(v as f32)).collect::<Vec<_>>());
    }
    save(&mut doc)
}

/// `(width, height)` of a page as displayed: its crop box within the media
/// box, with `/Rotate` applied. In points (`/UserUnit` is not applied).
pub fn page_size(bytes: &[u8], page: u32) -> Result<(f64, f64), String> {
    let doc = load(bytes)?;
    let id = find_page(&doc, page, "page_size")?;
    let b = visible_box(&doc, id, "page_size", page)?;
    let (w, h) = (b.x1 - b.x0, b.y1 - b.y0);
    Ok(match resolve_rotate(&doc, id)?.rem_euclid(360) {
        90 | 270 => (h, w),
        _ => (w, h),
    })
}

/// The displayed box and rotation of a page, for functions that place
/// things on it.
pub(crate) fn display_geometry(doc: &Document, id: ObjectId, who: &str, page: u32) -> Result<(PageBox, i64), String> {
    Ok((visible_box(doc, id, who, page)?, resolve_rotate(doc, id)?.rem_euclid(360)))
}

// ------------------------------------------------------------------ fonts

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontEntry {
    /// `/BaseFont` (a subset keeps its `ABCDEF+` prefix); `""` for a Type3
    /// font without one.
    pub name: String,
    /// `/Subtype`; a composite font reads `Type0/CIDFontType2` and the like.
    pub kind: String,
    /// Whether the glyphs travel inside the file.
    pub embedded: bool,
}

fn font_entry(doc: &Document, f: &Dictionary) -> FontEntry {
    let sub = f.get(b"Subtype").map(|o| name_string(doc, o)).unwrap_or_default();
    let name = f.get(b"BaseFont").map(|o| name_string(doc, o)).unwrap_or_default();
    let descendant = f
        .get(b"DescendantFonts")
        .ok()
        .and_then(|o| deref(doc, o).as_array().ok())
        .and_then(|a| a.first())
        .and_then(|o| dict_of(doc, o));
    let kind = match descendant {
        Some(d) if sub == "Type0" => format!("{sub}/{}", d.get(b"Subtype").map(|o| name_string(doc, o)).unwrap_or_default()),
        _ => sub.clone(),
    };
    let embedded = sub == "Type3"
        || descendant
            .unwrap_or(f)
            .get(b"FontDescriptor")
            .ok()
            .and_then(|o| dict_of(doc, o))
            .is_some_and(|d| [&b"FontFile"[..], b"FontFile2", b"FontFile3"].iter().any(|k| d.has(k)));
    FontEntry { name, kind, embedded }
}

fn collect_fonts(doc: &Document, res: &Dictionary, seen: &mut std::collections::BTreeSet<ObjectId>, depth: usize, out: &mut Vec<FontEntry>) {
    if depth > MAX_FORM_DEPTH {
        return;
    }
    if let Some(fonts) = res.get(b"Font").ok().and_then(|o| dict_of(doc, o)) {
        for (_, v) in fonts.iter() {
            if let Some(f) = dict_of(doc, v) {
                let e = font_entry(doc, f);
                if !out.contains(&e) {
                    out.push(e);
                }
            }
        }
    }
    if let Some(xo) = res.get(b"XObject").ok().and_then(|o| dict_of(doc, o)) {
        for (_, v) in xo.iter() {
            let Object::Reference(id) = v else { continue };
            if !seen.insert(*id) {
                continue;
            }
            let Ok(Object::Stream(s)) = doc.get_object(*id) else { continue };
            if let Some(inner) = s.dict.get(b"Resources").ok().and_then(|o| dict_of(doc, o)) {
                collect_fonts(doc, inner, seen, depth + 1, out);
            }
        }
    }
}

/// The fonts the pages (and the Form XObjects on them) can use: one entry
/// per distinct name, type and embedding.
pub fn fonts(bytes: &[u8]) -> Result<Vec<FontEntry>, String> {
    let doc = load(bytes)?;
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for id in doc.get_pages().into_values() {
        for res in resource_chain(&doc, id) {
            collect_fonts(&doc, res, &mut seen, 0, &mut out);
        }
    }
    Ok(out)
}
