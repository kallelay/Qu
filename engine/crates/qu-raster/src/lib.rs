//! Draws the page of a figure as pixels.
//!
//! The input is the page description `savefig("x.pdf")` writes, with its
//! fonts and images, so a PNG shows what the PDF shows. Only the commands
//! that writer uses are known; any other command is an error, because a
//! command that is passed over is a picture with something missing.

use std::collections::HashMap;
use std::sync::Arc;

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use vello_cpu::color::{AlphaColor, PremulRgba8, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Cap, Join, Point, Rect, Shape, Stroke};
use vello_cpu::peniko::{Extend, ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource, Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};

/// A font of the page. `/F1` is the first one.
pub struct Font<'a> {
    pub data: &'a [u8],
    /// Two-byte glyph numbers instead of one-byte characters.
    pub glyph_numbers: bool,
}

/// An image of the page, `width * height` RGB pixels. `/Im1` is the first one.
pub struct Picture<'a> {
    pub width: usize,
    pub height: usize,
    pub rgb: &'a [u8],
}

pub struct Page<'a> {
    /// The drawing commands of a PDF page.
    pub content: &'a str,
    /// In points, 1/72 inch.
    pub width: f64,
    pub height: f64,
    pub fonts: Vec<Font<'a>>,
    pub images: Vec<Picture<'a>>,
}

pub struct Pixels {
    pub width: usize,
    pub height: usize,
    /// Three bytes per pixel, from the top left.
    pub rgb: Vec<u8>,
}

/// Draws `page` on white with `dpi` pixels per inch.
pub fn draw(page: &Page, dpi: f64) -> Result<Pixels, String> {
    let scale = dpi / 72.0;
    let (w, h) = ((page.width * scale).round().max(1.0), (page.height * scale).round().max(1.0));
    let most = f64::from(u16::MAX);
    if !(w <= most && h <= most && w * h <= 400_000_000.0) {
        return Err(format!("{w}x{h} pixels is too large -- lower dpi="));
    }
    let mut fonts = Vec::new();
    for f in &page.fonts {
        fonts.push(Glyphs::new(f)?);
    }
    let mut painter = Painter {
        // the page has its origin at the bottom left, the pixels at the top left
        state: State::new(Affine::new([scale, 0.0, 0.0, -scale, 0.0, page.height * scale])),
        saved: Vec::new(),
        fonts,
        images: &page.images,
        path: BezPath::new(),
        rect: None,
        clip_next: false,
        text: Affine::IDENTITY,
        thin: Vec::new(),
        out: RenderContext::new(w as u16, h as u16),
    };
    painter.run(page.content)?;
    painter.settle();
    let Painter { mut out, .. } = painter;
    out.flush();
    let mut target = Pixmap::new(w as u16, h as u16);
    let settings = RasterizerSettings { target_init: TargetInit::Clear(AlphaColor::WHITE), ..Default::default() };
    out.render_with(&mut target, &mut Resources::new(), settings);
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    for p in target.data() {
        rgb.extend_from_slice(&[p.r, p.g, p.b]);
    }
    Ok(Pixels { width: w as usize, height: h as usize, rgb })
}

/// The outlines of a font, each read once.
struct Glyphs<'a> {
    font: FontRef<'a>,
    numbers: bool,
    per_em: f64,
    known: HashMap<u32, Arc<(BezPath, f64)>>,
}

impl<'a> Glyphs<'a> {
    fn new(f: &Font<'a>) -> Result<Self, String> {
        let font = FontRef::new(f.data).map_err(|err| format!("a font of the figure cannot be read: {err}"))?;
        let per_em = f64::from(font.metrics(Size::unscaled(), LocationRef::default()).units_per_em).max(1.0);
        Ok(Glyphs { font, numbers: f.glyph_numbers, per_em, known: HashMap::new() })
    }

    /// The glyph numbers a string of the page stands for.
    fn of(&self, bytes: &[u8]) -> Vec<u32> {
        if self.numbers {
            return bytes.chunks_exact(2).map(|b| u32::from(b[0]) << 8 | u32::from(b[1])).collect();
        }
        let map = self.font.charmap();
        bytes.iter().map(|b| map.map(char::from(*b)).map_or(0, |g| g.to_u32())).collect()
    }

    /// Outline and advance of a glyph, in units of the font size.
    fn glyph(&mut self, id: u32) -> Arc<(BezPath, f64)> {
        if let Some(g) = self.known.get(&id) {
            return g.clone();
        }
        let mut pen = Pen { path: BezPath::new(), k: 1.0 / self.per_em };
        if let Some(outline) = self.font.outline_glyphs().get(GlyphId::new(id)) {
            let _ = outline.draw(DrawSettings::unhinted(Size::unscaled(), LocationRef::default()), &mut pen);
        }
        let advance = self.font.glyph_metrics(Size::unscaled(), LocationRef::default()).advance_width(GlyphId::new(id));
        let g = Arc::new((pen.path, f64::from(advance.unwrap_or(0.0)) / self.per_em));
        self.known.insert(id, g.clone());
        g
    }
}

struct Pen {
    path: BezPath,
    k: f64,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Point {
        Point::new(f64::from(x) * self.k, f64::from(y) * self.k)
    }
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.at(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.at(x, y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.path.quad_to(self.at(cx, cy), self.at(x, y));
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.path.curve_to(self.at(ax, ay), self.at(bx, by), self.at(x, y));
    }
    fn close(&mut self) {
        self.path.close_path();
    }
}

/// What `q` keeps and `Q` brings back.
#[derive(Clone)]
struct State {
    at: Affine,
    fill: [f64; 3],
    line: [f64; 3],
    alpha: f64,
    width: f64,
    dash: (Vec<f64>, f64),
    font: usize,
    size: f64,
    clips: usize,
}

impl State {
    fn new(at: Affine) -> Self {
        State { at, fill: [0.0; 3], line: [0.0; 3], alpha: 1.0, width: 1.0, dash: (Vec::new(), 0.0), font: 0, size: 1.0, clips: 0 }
    }

    fn color(&self, c: [f64; 3]) -> AlphaColor<Srgb> {
        AlphaColor::new([c[0] as f32, c[1] as f32, c[2] as f32, self.alpha as f32])
    }

    /// How many pixels one unit is long.
    fn scale(&self) -> f64 {
        self.at.determinant().abs().sqrt()
    }
}

enum Word<'a> {
    Number(f64),
    Name(&'a str),
    Text(Vec<u8>),
    Array(Vec<f64>),
}

struct Painter<'a> {
    state: State,
    saved: Vec<State>,
    fonts: Vec<Glyphs<'a>>,
    images: &'a [Picture<'a>],
    /// In pixels.
    path: BezPath,
    /// The path is one upright rectangle.
    rect: Option<Rect>,
    clip_next: bool,
    text: Affine,
    /// Rectangles narrower than a pixel that follow each other, with colour
    /// and alpha; see `settle`.
    thin: Vec<(Rect, [f64; 3], f64)>,
    out: RenderContext,
}

impl<'a> Painter<'a> {
    fn run(&mut self, content: &'a str) -> Result<(), String> {
        let mut words = Words { s: content.as_bytes(), at: 0 };
        let mut args: Vec<Word<'a>> = Vec::new();
        while let Some(next) = words.next()? {
            match next {
                Token::Word(w) => args.push(w),
                Token::Command(c) => {
                    self.command(c, &args)?;
                    args.clear();
                }
            }
        }
        Ok(())
    }

    fn command(&mut self, c: &str, args: &[Word]) -> Result<(), String> {
        let missing = || format!("the page has a command `{c}` with {} values", args.len());
        let num = |i: usize| match args.get(i) {
            Some(Word::Number(v)) => Ok(*v),
            _ => Err(missing()),
        };
        let name = || match args.first() {
            Some(Word::Name(n)) => Ok(*n),
            _ => Err(missing()),
        };
        let point = |i: usize| Ok::<_, String>(Point::new(num(i)?, num(i + 1)?));
        let matrix = || Ok::<_, String>(Affine::new([num(0)?, num(1)?, num(2)?, num(3)?, num(4)?, num(5)?]));
        match c {
            "q" => self.saved.push(self.state.clone()),
            "Q" => {
                let back = self.saved.pop().ok_or("the page has a `Q` without its `q`")?;
                if back.clips < self.state.clips {
                    self.settle();
                }
                for _ in back.clips..self.state.clips {
                    self.out.pop_clip();
                }
                self.state = back;
            }
            "cm" => self.state.at *= matrix()?,
            "rg" => self.state.fill = [num(0)?, num(1)?, num(2)?],
            "RG" => self.state.line = [num(0)?, num(1)?, num(2)?],
            "w" => self.state.width = num(0)?,
            "d" => match args {
                [Word::Array(on_off), Word::Number(start)] => self.state.dash = (on_off.clone(), *start),
                _ => return Err(missing()),
            },
            // `/GA250`: the name says how much of it is seen, in thousandths
            "gs" => {
                let n = name()?;
                let v: f64 = n.strip_prefix("GA").and_then(|v| v.parse().ok()).ok_or_else(|| format!("the page names a state `{n}`"))?;
                self.state.alpha = (v / 1000.0).clamp(0.0, 1.0);
            }
            "m" => {
                self.rect = None;
                self.path.move_to(self.state.at * point(0)?);
            }
            "l" => self.path.line_to(self.state.at * point(0)?),
            "c" => {
                let at = self.state.at;
                self.path.curve_to(at * point(0)?, at * point(2)?, at * point(4)?);
            }
            "h" => self.path.close_path(),
            "re" => {
                let (p, size) = (point(0)?, point(2)?);
                let r = Rect::from_points(p, (p.x + size.x, p.y + size.y));
                let [a, b, c, d, ..] = self.state.at.as_coeffs();
                let upright = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
                self.rect = (upright && self.path.elements().is_empty()).then(|| self.state.at.transform_rect_bbox(r));
                self.path.extend((self.state.at * r.to_path(0.1)).elements().iter().copied());
            }
            "W" => self.clip_next = true,
            "n" => self.end_path(),
            "f" => self.fill_path(),
            "S" => self.stroke_path(),
            "B" => {
                self.rect = None;
                self.fill();
                self.stroke_path();
            }
            "BT" => self.text = Affine::IDENTITY,
            "ET" => {}
            "Tf" => {
                let n = name()?;
                let i: usize = n.strip_prefix('F').and_then(|v| v.parse().ok()).unwrap_or(0);
                if i == 0 || i > self.fonts.len() {
                    return Err(format!("the page names a font `{n}` it does not have"));
                }
                (self.state.font, self.state.size) = (i - 1, num(1)?);
            }
            "Tm" => self.text = matrix()?,
            "Tj" => match args {
                [Word::Text(bytes)] => self.show(bytes),
                _ => return Err(missing()),
            },
            "Do" => {
                let n = name()?;
                let i: usize = n.strip_prefix("Im").and_then(|v| v.parse().ok()).unwrap_or(0);
                let images = self.images;
                let image = i.checked_sub(1).and_then(|i| images.get(i)).ok_or_else(|| format!("the page names an image `{n}` it does not have"))?;
                self.image(image);
            }
            other => return Err(format!("the page has a command `{other}` this drawing does not know")),
        }
        Ok(())
    }

    fn end_path(&mut self) {
        if std::mem::take(&mut self.clip_next) {
            self.settle();
            match self.rect {
                Some(r) => self.out.push_clip_rect(&r),
                None => self.out.push_clip_path(&self.path),
            }
            self.state.clips += 1;
        }
        self.path.truncate(0);
        self.rect = None;
    }

    fn fill(&mut self) {
        if let Some(r) = self.rect.filter(|r| r.width() < 1.0 || r.height() < 1.0) {
            self.thin.push((r, self.state.fill, self.state.alpha));
            return;
        }
        self.settle();
        self.out.set_paint(self.state.color(self.state.fill));
        match self.rect {
            // Edges on whole pixels: two cells of a heat map that touch would
            // otherwise show a light line where each covers half a pixel.
            Some(r) => self.out.fill_rect(&on_pixels(r)),
            None => self.out.fill_path(&self.path),
        }
    }

    fn fill_path(&mut self) {
        self.fill();
        self.end_path();
    }

    /// Paints the rectangles that are narrower than a pixel. Cells of a large
    /// heat map share a pixel: it gets their mean, by the area each has in it.
    /// Painted one after the other, the last one would hide the others, and a
    /// line of the data would be gone.
    fn settle(&mut self) {
        let cells = std::mem::take(&mut self.thin);
        let page = Rect::new(0.0, 0.0, f64::from(self.out.width()), f64::from(self.out.height()));
        let all = cells.iter().map(|c| c.0).reduce(|a, b| a.union(b)).map_or(Rect::ZERO, |r| r.intersect(page).expand());
        let (w, h) = (all.width() as usize, all.height() as usize);
        if cells.len() < 2 || w * h > 100_000_000 {
            for (r, color, alpha) in cells {
                self.out.set_paint(AlphaColor::<Srgb>::new([color[0] as f32, color[1] as f32, color[2] as f32, alpha as f32]));
                self.out.fill_rect(&on_pixels(r));
            }
            return;
        }
        if w == 0 || h == 0 {
            return;
        }
        // red, green, blue and alpha, each times the covered part, and that part
        let mut sums = vec![[0.0f32; 5]; w * h];
        for (r, color, alpha) in cells {
            let r = r.intersect(all) - all.origin().to_vec2();
            let of = [color[0] * alpha, color[1] * alpha, color[2] * alpha, alpha, 1.0];
            for y in r.y0 as usize..(r.y1.ceil() as usize).min(h) {
                let down = r.y1.min((y + 1) as f64) - r.y0.max(y as f64);
                for x in r.x0 as usize..(r.x1.ceil() as usize).min(w) {
                    let part = down * (r.x1.min((x + 1) as f64) - r.x0.max(x as f64));
                    let sum = &mut sums[y * w + x];
                    // a full pixel: what comes now lies on top
                    let keep = if f64::from(sum[4]) + part > 1.001 { 1.0 - alpha * part } else { 1.0 };
                    for (s, v) in sum.iter_mut().zip(of) {
                        *s = (f64::from(*s) * keep + v * part) as f32;
                    }
                }
            }
        }
        let mut pixels = Pixmap::new(w as u16, h as u16);
        for (p, sum) in pixels.data_mut().iter_mut().zip(&sums) {
            let [r, g, b, a, _] = sum.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
            *p = PremulRgba8 { r: r.min(a), g: g.min(a), b: b.min(a), a };
        }
        self.pixels(pixels, all, 1.0);
    }

    /// Puts `pixels` on the whole pixels of `r`.
    fn pixels(&mut self, pixels: Pixmap, r: Rect, alpha: f64) {
        self.out.set_paint(Image {
            image: ImageSource::Pixmap(Arc::new(pixels)),
            sampler: ImageSampler { x_extend: Extend::Pad, y_extend: Extend::Pad, quality: ImageQuality::Low, alpha: alpha as f32 },
        });
        self.out.set_paint_transform(Affine::translate((r.x0, r.y0)));
        self.out.fill_rect(&r);
        self.out.reset_paint_transform();
    }

    fn stroke_path(&mut self) {
        self.settle();
        let k = self.state.scale();
        // a line thinner than a pixel would fade away
        let width = (self.state.width * k).max(1.0);
        let mut stroke = Stroke::new(width).with_join(Join::Miter).with_miter_limit(10.0).with_caps(Cap::Butt);
        if self.state.dash.0.iter().sum::<f64>() > 0.0 {
            stroke = stroke.with_dashes(self.state.dash.1 * k, self.state.dash.0.iter().map(|v| v * k));
        }
        self.out.set_stroke(stroke);
        self.out.set_paint(self.state.color(self.state.line));
        self.out.stroke_path(&self.path);
        self.end_path();
    }

    fn show(&mut self, bytes: &[u8]) {
        self.settle();
        let font = &mut self.fonts[self.state.font];
        self.out.set_paint(self.state.color(self.state.fill));
        let at = self.state.at * self.text * Affine::scale(self.state.size);
        let mut x = 0.0;
        for id in font.of(bytes) {
            let g = font.glyph(id);
            if !g.0.elements().is_empty() {
                self.out.set_transform(at * Affine::translate((x, 0.0)));
                self.out.fill_path(&g.0);
            }
            x += g.1;
        }
        self.out.reset_transform();
        self.text *= Affine::translate((x * self.state.size, 0.0));
    }

    /// Draws the image on the unit square. Every pixel takes the mean of what
    /// it covers, so a large image does not lose lines and a small one keeps
    /// its squares.
    fn image(&mut self, im: &Picture) {
        self.settle();
        let r = on_pixels(self.state.at.transform_rect_bbox(Rect::new(0.0, 0.0, 1.0, 1.0)));
        let (w, h) = (r.width() as usize, r.height() as usize);
        if im.width == 0 || im.height == 0 || w == 0 || h == 0 || w > usize::from(u16::MAX) || h > usize::from(u16::MAX) {
            return;
        }
        let (across, down) = (shares(im.width, w), shares(im.height, h));
        let mut pixels = Pixmap::new(w as u16, h as u16);
        let mut data = pixels.data_mut().iter_mut();
        for (y0, rows) in &down {
            for (x0, columns) in &across {
                let mut sum = [0.0f64; 3];
                for (j, wy) in rows.iter().enumerate() {
                    for (i, wx) in columns.iter().enumerate() {
                        let at = ((y0 + j) * im.width + x0 + i) * 3;
                        for (s, v) in sum.iter_mut().zip(&im.rgb[at..at + 3]) {
                            *s += wx * wy * f64::from(*v);
                        }
                    }
                }
                let [r, g, b] = sum.map(|v| v.round() as u8);
                if let Some(p) = data.next() {
                    *p = PremulRgba8 { r, g, b, a: 255 };
                }
            }
        }
        self.pixels(pixels, r, self.state.alpha);
    }
}

/// The whole pixels a rectangle stands for, at least one each way: the one its
/// middle is in.
fn on_pixels(r: Rect) -> Rect {
    let side = |a: f64, b: f64| {
        let (from, to) = (a.round(), b.round());
        let middle = ((a + b) / 2.0).floor();
        if to > from { (from, to) } else { (middle, middle + 1.0) }
    };
    let ((x0, x1), (y0, y1)) = (side(r.x0, r.x1), side(r.y0, r.y1));
    Rect::new(x0, y0, x1, y1)
}

/// For each of `to` pixels: the first of the `from` pixels it covers and the
/// share of each.
fn shares(from: usize, to: usize) -> Vec<(usize, Vec<f64>)> {
    let step = from as f64 / to as f64;
    (0..to)
        .map(|i| {
            let (a, b) = (i as f64 * step, (i + 1) as f64 * step);
            let first = (a as usize).min(from - 1);
            let last = ((b - 1e-9).ceil() as usize).clamp(first + 1, from);
            let parts = (first..last).map(|k| ((k + 1) as f64).min(b) - (k as f64).max(a)).map(|v| v.max(0.0) / step);
            (first, parts.collect())
        })
        .collect()
}

enum Token<'a> {
    Word(Word<'a>),
    Command(&'a str),
}

struct Words<'a> {
    s: &'a [u8],
    at: usize,
}

impl<'a> Words<'a> {
    fn plain(&mut self) -> &'a str {
        let from = self.at;
        while self.at < self.s.len() && !self.s[self.at].is_ascii_whitespace() && !b"()<>[]/%".contains(&self.s[self.at]) {
            self.at += 1;
        }
        std::str::from_utf8(&self.s[from..self.at]).unwrap_or("?")
    }

    fn next(&mut self) -> Result<Option<Token<'a>>, String> {
        loop {
            match self.s.get(self.at) {
                None => return Ok(None),
                Some(c) if c.is_ascii_whitespace() => self.at += 1,
                Some(b'%') => {
                    while self.s.get(self.at).is_some_and(|c| *c != b'\n') {
                        self.at += 1;
                    }
                }
                _ => break,
            }
        }
        let word = match self.s[self.at] {
            b'/' => {
                self.at += 1;
                Word::Name(self.plain())
            }
            b'(' => Word::Text(self.text()?),
            b'<' => {
                let end = self.s[self.at..].iter().position(|c| *c == b'>').ok_or("the page ends inside a text")? + self.at;
                let digits: Vec<u8> = self.s[self.at + 1..end].iter().filter_map(|c| char::from(*c).to_digit(16)).map(|d| d as u8).collect();
                self.at = end + 1;
                Word::Text(digits.chunks(2).map(|d| d[0] << 4 | d.get(1).copied().unwrap_or(0)).collect())
            }
            b'[' => {
                let end = self.s[self.at..].iter().position(|c| *c == b']').ok_or("the page ends inside a list")? + self.at;
                let list = std::str::from_utf8(&self.s[self.at + 1..end]).unwrap_or("");
                self.at = end + 1;
                Word::Array(list.split_ascii_whitespace().map(|v| v.parse().map_err(|_| format!("`{v}` is no number"))).collect::<Result<_, _>>()?)
            }
            _ => {
                let w = self.plain();
                if w.is_empty() {
                    return Err(format!("the page has an unexpected `{}`", char::from(self.s[self.at])));
                }
                match w.parse::<f64>() {
                    Ok(v) if v.is_finite() => Word::Number(v),
                    Ok(_) => return Err(format!("the page has a number `{w}`")),
                    Err(_) => return Ok(Some(Token::Command(w))),
                }
            }
        };
        Ok(Some(Token::Word(word)))
    }

    /// `(text)` with `\(`, `\)`, `\\` and `\351`.
    fn text(&mut self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        self.at += 1;
        loop {
            let c = *self.s.get(self.at).ok_or("the page ends inside a text")?;
            self.at += 1;
            match c {
                b')' => return Ok(out),
                b'\\' => {
                    let digits = self.s[self.at..].iter().take(3).take_while(|c| (b'0'..=b'7').contains(c)).count();
                    if digits > 0 {
                        let code = self.s[self.at..self.at + digits].iter().fold(0u32, |v, d| v * 8 + u32::from(d - b'0'));
                        out.push(code as u8);
                        self.at += digits;
                    } else {
                        out.push(*self.s.get(self.at).ok_or("the page ends inside a text")?);
                        self.at += 1;
                    }
                }
                _ => out.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(content: &str) -> Pixels {
        draw(&Page { content, width: 20.0, height: 10.0, fonts: Vec::new(), images: Vec::new() }, 72.0).unwrap()
    }

    fn at(p: &Pixels, x: usize, y: usize) -> [u8; 3] {
        let i = (y * p.width + x) * 3;
        [p.rgb[i], p.rgb[i + 1], p.rgb[i + 2]]
    }

    #[test]
    fn a_rectangle_is_where_the_page_says() {
        let p = page("q 1 0 0 rg 2 1 5 3 re f Q\n");
        assert_eq!((p.width, p.height), (20, 10));
        for y in 0..10 {
            for x in 0..20 {
                // the page counts from the bottom
                let inside = (2..7).contains(&x) && (6..9).contains(&y);
                assert_eq!(at(&p, x, y), if inside { [255, 0, 0] } else { [255; 3] }, "{x} {y}");
            }
        }
    }

    #[test]
    fn cells_that_touch_leave_no_light_line() {
        let cells: String = (0..40).map(|i| format!("q 0 0 0 rg {:.2} 0 0.5 10 re f Q\n", i as f64 * 0.5)).collect();
        assert!(page(&cells).rgb.iter().all(|v| *v == 0));
    }

    /// Ten cells in a pixel, one of them dark: it is seen as a tenth, wherever
    /// it lies, and not lost behind the cell that was painted last.
    #[test]
    fn cells_that_share_a_pixel_give_their_mean() {
        for dark in 0..10 {
            let cells: String = (0..100).map(|i| format!("q {} rg 5 {:.2} 10 0.1 re f Q\n", if i == 40 + dark { "0 0 0" } else { "1 1 1" }, i as f64 * 0.1)).collect();
            let p = page(&cells);
            assert!(at(&p, 9, 5).iter().all(|v| (228..=231).contains(v)), "{dark}: {:?}", at(&p, 9, 5));
            assert_eq!((at(&p, 9, 4), at(&p, 9, 6), at(&p, 2, 5)), ([255; 3], [255; 3], [255; 3]));
        }
        // one on its own keeps its full colour, and a later row covers an earlier one
        assert_eq!(at(&page("q 0 0 0 rg 0 5.2 20 0.1 re f Q\n"), 3, 4), [0; 3]);
        let twice: String = ["1 0 0", "0 0 1"].iter().flat_map(|c| (0..20).map(move |i| format!("q {c} rg {} 0 0.5 10 re f Q\n", f64::from(i) * 0.5))).collect();
        let p = page(&twice);
        let [r, g, b] = at(&p, 4, 4);
        assert!(r < 70 && g == 0 && b > 185, "{r} {g} {b}");
    }

    #[test]
    fn a_clip_ends_with_its_group_and_alpha_mixes() {
        let p = page("q 0 0 5 10 re W n 0 0 1 rg 0 0 20 10 re f Q\nq /GA500 gs 0 0 0 rg 10 0 5 10 re f Q\n");
        assert_eq!(at(&p, 2, 5), [0, 0, 255]);
        assert_eq!(at(&p, 7, 5), [255; 3]);
        assert!(at(&p, 12, 5).iter().all(|v| (126..=129).contains(v)), "{:?}", at(&p, 12, 5));
        assert_eq!(at(&p, 17, 5), [255; 3]);
    }

    #[test]
    fn a_thin_line_is_still_seen_and_dashes_have_gaps() {
        let p = page("q 0 0 0 RG 0.01 w 0 4.5 m 20 4.5 l S Q\n");
        assert!((0..20).all(|x| at(&p, x, 5) == [0; 3]));
        let p = page("q 0 0 0 RG 1 w [5 5] 0 d 0 4.5 m 20 4.5 l S Q\n");
        assert_eq!((at(&p, 2, 5), at(&p, 7, 5), at(&p, 12, 5)), ([0; 3], [255; 3], [0; 3]));
    }

    #[test]
    fn an_image_is_upright_and_a_large_one_is_averaged() {
        // red over blue
        let rgb = [255, 0, 0, 0, 0, 255];
        let images = vec![Picture { width: 1, height: 2, rgb: &rgb }];
        let p = draw(&Page { content: "q 10 0 0 10 5 0 cm /Im1 Do Q", width: 20.0, height: 10.0, fonts: Vec::new(), images }, 72.0).unwrap();
        assert_eq!((at(&p, 10, 1), at(&p, 10, 8), at(&p, 2, 1)), ([255, 0, 0], [0, 0, 255], [255; 3]));
        let stripes: Vec<u8> = (0..200 * 100).flat_map(|i| [if i % 2 == 0 { 0 } else { 255 }; 3]).collect();
        let images = vec![Picture { width: 200, height: 100, rgb: &stripes }];
        let p = draw(&Page { content: "q 20 0 0 10 0 0 cm /Im1 Do Q", width: 20.0, height: 10.0, fonts: Vec::new(), images }, 72.0).unwrap();
        assert!(p.rgb.iter().all(|v| (127..=128).contains(v)), "{:?}", at(&p, 3, 3));
    }

    #[test]
    fn what_is_not_known_is_an_error() {
        let say = |content: &str| draw(&Page { content, width: 20.0, height: 10.0, fonts: Vec::new(), images: Vec::new() }, 72.0).err().unwrap();
        assert!(say("1 0 0 1 k").contains("command `k`"));
        assert!(say("/F1 12 Tf").contains("font `F1`"));
        assert!(say("/Im1 Do").contains("image `Im1`"));
        assert!(say("1 2 re").contains("`re` with 2"));
        assert!(say("(abc").contains("inside a text"));
        assert!(draw(&Page { content: "", width: 1e6, height: 1e6, fonts: Vec::new(), images: Vec::new() }, 300.0).err().unwrap().contains("lower dpi="));
    }
}
