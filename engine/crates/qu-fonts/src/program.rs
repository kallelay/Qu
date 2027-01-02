//! A small font with the glyphs of one figure.
//!
//! The outlines are drawn from the font of the computer and written as a new
//! OpenType font with CFF outlines. So it makes no difference whether that
//! font is a collection, has TrueType or CFF outlines or several weights in
//! one file, and a glyph gets the number that the figure asks for.

use skrifa::{DrawMemory, Font, GlyphId, PathSink, ScalerFont};

/// One glyph of the new font, in units of the font it comes from.
pub struct Shape {
    /// The glyphs it is drawn from, each with its place: a letter and its
    /// dots are one.
    pub parts: Vec<(GlyphId, i32, i32)>,
    pub advance: f64,
}

/// Finer than the em of an old font, whose curves would lose their shape when
/// their points are rounded.
fn finer(per_em: u16) -> i32 {
    (2000 / i32::from(per_em.max(1))).max(1)
}

enum Step {
    Move,
    Line,
    Curve,
}

/// The box of a glyph, in units of its font.
pub fn bounds(font: &Font, glyph: GlyphId) -> Option<[f64; 4]> {
    let mut pen = Pen::new(1, 0);
    ScalerFont::unhinted(font.clone(), None).outline(glyph)?.draw(DrawMemory::Scratch, &mut pen).ok()?;
    Some(pen.end().1?.map(f64::from))
}

/// Writes an outline as a Type 2 charstring.
struct Pen {
    k: f64,
    /// Where the part that is being drawn stands.
    place: (f64, f64),
    /// The point the program stands at, and the one the outline stands at.
    at: (i32, i32),
    from: (f64, f64),
    open: Vec<i32>,
    step: Step,
    out: Vec<u8>,
    low: (i32, i32),
    high: (i32, i32),
}

impl Pen {
    fn new(k: i32, advance: i32) -> Pen {
        let (low, high) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
        // the first number before the first command is the width
        Pen { k: f64::from(k), place: (0.0, 0.0), at: (0, 0), from: (0.0, 0.0), open: vec![advance], step: Step::Move, out: Vec::new(), low, high }
    }

    fn flush(&mut self) {
        if matches!(self.step, Step::Move) || self.open.is_empty() {
            return;
        }
        for v in std::mem::take(&mut self.open) {
            number(&mut self.out, v);
        }
        self.out.push(if matches!(self.step, Step::Line) { 5 } else { 8 });
    }

    fn step_to(&mut self, x: f64, y: f64) {
        let to = (((x + self.place.0) * self.k).round() as i32, ((y + self.place.1) * self.k).round() as i32);
        self.open.extend([to.0 - self.at.0, to.1 - self.at.1]);
        self.low = (self.low.0.min(to.0), self.low.1.min(to.1));
        self.high = (self.high.0.max(to.0), self.high.1.max(to.1));
        self.at = to;
    }

    fn cubic(&mut self, a: (f64, f64), b: (f64, f64), to: (f64, f64)) {
        // a command takes at most 48 numbers
        if !matches!(self.step, Step::Curve) || self.open.len() > 42 {
            self.flush();
            self.step = Step::Curve;
        }
        for (x, y) in [a, b, to] {
            self.step_to(x, y);
        }
        self.from = to;
    }

    fn end(mut self) -> (Vec<u8>, Option<[i32; 4]>) {
        let moved = self.low.0 <= self.high.0;
        if moved {
            self.flush();
        } else {
            // nothing to draw: the width alone
            number(&mut self.out, self.open[0]);
        }
        self.out.push(14);
        (self.out, moved.then_some([self.low.0, self.low.1, self.high.0, self.high.1]))
    }
}

impl PathSink for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.flush();
        self.step = Step::Move;
        self.step_to(f64::from(x), f64::from(y));
        for v in std::mem::take(&mut self.open) {
            number(&mut self.out, v);
        }
        self.out.push(21);
        self.from = (f64::from(x), f64::from(y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        if !matches!(self.step, Step::Line) || self.open.len() > 46 {
            self.flush();
            self.step = Step::Line;
        }
        self.step_to(f64::from(x), f64::from(y));
        self.from = (f64::from(x), f64::from(y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (c, to) = ((f64::from(cx), f64::from(cy)), (f64::from(x), f64::from(y)));
        // the same curve with two control points
        let near = |p: (f64, f64)| (p.0 + (c.0 - p.0) * 2.0 / 3.0, p.1 + (c.1 - p.1) * 2.0 / 3.0);
        let (a, b) = (near(self.from), near(to));
        self.cubic(a, b, to);
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.cubic((f64::from(ax), f64::from(ay)), (f64::from(bx), f64::from(by)), (f64::from(x), f64::from(y)));
    }
    // a contour is closed by the next one or by the end
    fn close(&mut self) {}
}

/// A whole number of a charstring.
fn number(out: &mut Vec<u8>, v: i32) {
    match v {
        -107..=107 => out.push((v + 139) as u8),
        108..=1131 => out.extend([((v - 108) / 256 + 247) as u8, ((v - 108) % 256) as u8]),
        -1131..=-108 => out.extend([((-v - 108) / 256 + 251) as u8, ((-v - 108) % 256) as u8]),
        _ => {
            out.push(28);
            out.extend((v.clamp(-32768, 32767) as i16).to_be_bytes());
        }
    }
}

/// A whole number of a dictionary, always five bytes long, so that an offset
/// does not change its own place.
fn long(out: &mut Vec<u8>, v: i32) {
    out.push(29);
    out.extend(v.to_be_bytes());
}

/// A number with decimals of a dictionary.
fn real(out: &mut Vec<u8>, v: f64) {
    out.push(30);
    let mut half: Vec<u8> = format!("{v:.9}")
        .bytes()
        .map(|b| match b {
            b'.' => 10,
            b'-' => 14,
            d => d - b'0',
        })
        .collect();
    half.push(15);
    if half.len() % 2 == 1 {
        half.push(15);
    }
    out.extend(half.chunks(2).map(|p| p[0] << 4 | p[1]));
}

fn index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = (items.len() as u16).to_be_bytes().to_vec();
    if items.is_empty() {
        return out;
    }
    out.push(4);
    let mut at = 1u32;
    out.extend(at.to_be_bytes());
    for i in items {
        at += i.len() as u32;
        out.extend(at.to_be_bytes());
    }
    for i in items {
        out.extend(i);
    }
    out
}

/// The font. Glyph 0 is the empty one, `shapes[i]` is glyph `i + 1`.
pub fn build(font: &Font, name: &str, shapes: &[Shape]) -> Vec<u8> {
    let scaler = ScalerFont::unhinted(font.clone(), None);
    let k = finer(font.units_per_em());
    let per_em = i32::from(font.units_per_em()) * k;
    let mut programs = vec![Pen::new(k, 0).end().0];
    let mut advances = vec![0u16];
    let mut whole: Option<[i32; 4]> = None;
    for s in shapes {
        let advance = (s.advance * f64::from(k)).round().clamp(0.0, 32767.0);
        let mut pen = Pen::new(k, advance as i32);
        for (glyph, x, y) in &s.parts {
            pen.place = (f64::from(*x), f64::from(*y));
            if let Some(outline) = scaler.outline(*glyph) {
                let _ = outline.draw(DrawMemory::Scratch, &mut pen);
            }
        }
        let (program, bounds) = pen.end();
        if let Some(b) = bounds {
            whole = Some(whole.map_or(b, |w| [w[0].min(b[0]), w[1].min(b[1]), w[2].max(b[2]), w[3].max(b[3])]));
        }
        programs.push(program);
        advances.push(advance as u16);
    }
    let bounds = whole.unwrap_or([0, 0, per_em, per_em]);
    let plain: String = name.chars().filter(char::is_ascii_alphanumeric).take(60).collect();
    let cff = cff(if plain.is_empty() { "Font" } else { &plain }, per_em, bounds, &programs);
    sfnt(font, k, per_em, bounds, &advances, cff)
}

fn cff(name: &str, per_em: i32, bounds: [i32; 4], programs: &[Vec<u8>]) -> Vec<u8> {
    let count = programs.len();
    let names: Vec<Vec<u8>> = (1..count).map(|i| format!("g{i}").into_bytes()).collect();
    let (names, glyphs) = (index(&names), index(programs));
    // every glyph has the first own name onwards (391), in order
    let mut charset = vec![0u8];
    for i in 1..count as u16 {
        charset.extend((390 + i).to_be_bytes());
    }
    // widths as they stand, no zones to align with
    let private: Vec<u8> = vec![139, 20, 139, 21];
    let top = |at: [i32; 3]| {
        let mut d = Vec::new();
        for v in [1.0 / f64::from(per_em), 0.0, 0.0, 1.0 / f64::from(per_em), 0.0, 0.0] {
            real(&mut d, v);
        }
        d.extend([12, 7]);
        for v in bounds {
            long(&mut d, v);
        }
        d.push(5);
        long(&mut d, at[0]);
        d.push(15);
        long(&mut d, at[1]);
        d.push(17);
        long(&mut d, private.len() as i32);
        long(&mut d, at[2]);
        d.push(18);
        index(&[d])
    };
    let mut out = vec![1, 0, 4, 4];
    out.extend(index(&[name.as_bytes().to_vec()]));
    let charset_at = out.len() + top([0; 3]).len() + names.len() + 2;
    let glyphs_at = charset_at + charset.len();
    let private_at = glyphs_at + glyphs.len();
    out.extend(top([charset_at as i32, glyphs_at as i32, private_at as i32]));
    out.extend(names);
    // no shared subroutines
    out.extend([0, 0]);
    out.extend(charset);
    out.extend(glyphs);
    out.extend(private);
    out
}

fn sfnt(font: &Font, k: i32, per_em: i32, bounds: [i32; 4], advances: &[u16], cff: Vec<u8>) -> Vec<u8> {
    let short = |v: i32| (v.clamp(-32768, 32767) as i16).to_be_bytes();
    let line = font.metrics().h_line();
    let (up, down) = line.map_or((per_em * 8 / 10, -per_em / 5), |l| (l.ascender.to_f64() as i32 * k, l.descender.to_f64() as i32 * k));

    let mut head = Vec::new();
    head.extend([0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    head.extend(0x5F0F_3CF5u32.to_be_bytes());
    head.extend([0, 3]);
    head.extend((per_em as u16).to_be_bytes());
    head.extend([0; 16]);
    for v in bounds {
        head.extend(short(v));
    }
    // style, smallest size, direction, offsets, outlines
    head.extend([0, 0, 0, 6, 0, 2, 0, 0, 0, 0]);

    let mut hhea = vec![0, 1, 0, 0];
    hhea.extend(short(up));
    hhea.extend(short(down));
    hhea.extend([0, 0]);
    hhea.extend(advances.iter().max().unwrap_or(&0).to_be_bytes());
    hhea.extend(short(bounds[0]));
    hhea.extend([0, 0]);
    hhea.extend(short(bounds[2]));
    hhea.extend([0, 1, 0, 0, 0, 0]);
    hhea.extend([0; 10]);
    hhea.extend((advances.len() as u16).to_be_bytes());

    let hmtx = advances.iter().flat_map(|a| { let a = a.to_be_bytes(); [a[0], a[1], 0, 0] }).collect();
    let mut maxp = vec![0, 0, 0x50, 0];
    maxp.extend((advances.len() as u16).to_be_bytes());
    let mut post = vec![0, 3, 0, 0];
    post.extend([0; 28]);
    // No character: the glyphs are named by their number. The one entry is
    // the one that ends every such table.
    #[rustfmt::skip]
    let cmap = vec![
        0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12,
        0, 4, 0, 24, 0, 0, 0, 2, 0, 2, 0, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 1, 0, 0,
    ];

    // in the order of their names
    let tables: [(&[u8; 4], Vec<u8>); 7] =
        [(b"CFF ", cff), (b"cmap", cmap), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx), (b"maxp", maxp), (b"post", post)];
    let sum = |b: &[u8]| {
        b.chunks(4).fold(0u32, |s, c| {
            let mut w = [0; 4];
            w[..c.len()].copy_from_slice(c);
            s.wrapping_add(u32::from_be_bytes(w))
        })
    };
    let mut out = b"OTTO".to_vec();
    // seven tables; 4 is the largest power of two in it
    out.extend([0, 7, 0, 64, 0, 2, 0, 48]);
    let mut at = 12 + 16 * tables.len();
    let mut head_at = 0;
    for (tag, t) in &tables {
        if *tag == b"head" {
            head_at = at;
        }
        out.extend(*tag);
        out.extend(sum(t).to_be_bytes());
        out.extend((at as u32).to_be_bytes());
        out.extend((t.len() as u32).to_be_bytes());
        at += t.len().next_multiple_of(4);
    }
    for (_, t) in tables {
        out.extend(t);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    let adjust = 0xB1B0_AFBAu32.wrapping_sub(sum(&out));
    out[head_at + 8..head_at + 12].copy_from_slice(&adjust.to_be_bytes());
    out
}
