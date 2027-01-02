//! Letters that no font of Qu has.
//!
//! An .svg leaves the letters to the browser, which looks through the fonts
//! of the computer for a Chinese character and joins the letters of an Arabic
//! word. A PDF and a PNG have nobody to do that for them. This crate does it:
//!
//! 1. [`Setter::line`] puts a label in the order in which it is drawn (Arabic
//!    and Hebrew from right to left, the numbers in them from left to right)
//!    and splits it into stretches of one font;
//! 2. a letter that the fonts of the figure lack gets a font of the computer
//!    ([`find`]), the same kind a browser would choose;
//! 3. HarfBuzz's rules, ported to Rust, turn the letters into glyphs: Arabic
//!    letters join, marks sit where they belong;
//! 4. [`Setter::fonts`] gives small fonts with only the glyphs that are drawn,
//!    for the PDF to carry.

mod find;
mod program;
pub mod width;

pub use find::{empty_folder, is_off};

use std::collections::BTreeMap;

use harfrust::{Buffer, ClusterLevel, Direction, Language, ShapeOptions, ShaperFont};
use skrifa::{Font, GlyphId};
use unicode_bidi::{BidiInfo, Level};
use unicode_normalization::UnicodeNormalization;

use find::Installed;

/// A font that the program brings with it: its name and its file.
pub type Carried = (&'static str, &'static [u8]);

/// A glyph of a stretch.
#[derive(Debug, Clone, Copy)]
pub struct Glyph {
    /// Its number in the font that [`Setter::fonts`] gives.
    pub id: u16,
    /// Where it stands, in 1/1000 of the font size from the start of its
    /// stretch.
    pub x: f64,
    /// How far it moves the next glyph by itself. The same syllable may be
    /// a little narrower before another one: then the next `x` says so.
    pub advance: f64,
}

/// A piece of a line with one font, from left to right.
#[derive(Debug, Clone)]
pub struct Stretch {
    /// Which of the spans of the label it comes from.
    pub span: usize,
    pub kind: Kind,
}

#[derive(Debug, Clone)]
pub enum Kind {
    /// Letters for the fonts of the figure, in the order they are drawn.
    Own(String),
    /// Glyphs of a font of [`Setter::fonts`].
    Set { font: usize, glyphs: Vec<Glyph>, advance: f64 },
}

/// A font to put into the document.
pub struct Made {
    pub name: String,
    pub data: Vec<u8>,
    /// For every glyph its number, its width in 1/1000 of the font size, and
    /// the text it stands for.
    pub glyphs: Vec<(u16, f64, String)>,
}

struct Used {
    font: Font,
    name: String,
    /// The number of a glyph: one for each text it stands for, because a
    /// reader of the document learns one text per number.
    ids: BTreeMap<(Vec<(u32, i32, i32)>, String), u16>,
    shapes: Vec<program::Shape>,
}

/// Where a font comes from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Carried(usize),
    Computer(*const Installed),
}

/// Sets the labels of one figure.
pub struct Setter {
    serif: bool,
    wanted: Vec<String>,
    carried: Vec<Carried>,
    chinese: Chinese,
    used: Vec<(Source, bool, Used)>,
    /// Those of `used` that something was drawn with, in this order.
    drawn: Vec<usize>,
    chosen: BTreeMap<(char, bool), Option<usize>>,
}

/// Whose form of the shared Chinese characters a figure means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chinese {
    Simplified,
    Traditional,
    Japanese,
    Korean,
}

impl Chinese {
    fn of(text: &str) -> Chinese {
        let in_range = |from: u32, to: u32| text.chars().any(|c| (from..=to).contains(&(c as u32)));
        if in_range(0x3041, 0x30FF) || in_range(0x31F0, 0x31FF) || in_range(0xFF66, 0xFF9F) {
            return Chinese::Japanese;
        }
        if in_range(0xAC00, 0xD7A3) || in_range(0x1100, 0x11FF) || in_range(0x3131, 0x318E) {
            return Chinese::Korean;
        }
        // Characters that only one of the old encodings holds.
        let (mut simplified, mut traditional, mut japanese, mut others) = (0, 0, 0, false);
        for c in text.chars().filter(|c| (0x4E00..=0x9FFF).contains(&(*c as u32))) {
            let mut b = [0; 4];
            let s = &*c.encode_utf8(&mut b);
            let (gbk, _, no_gbk) = encoding_rs::GBK.encode(s);
            // the first part of GBK is GB 2312, the simplified characters
            let gb2312 = !no_gbk && gbk.len() == 2 && gbk[0] >= 0xB0 && gbk[1] >= 0xA1;
            let big5 = !encoding_rs::BIG5.encode(s).2;
            let jis = !encoding_rs::SHIFT_JIS.encode(s).2;
            others |= !jis;
            match (gb2312, big5) {
                (true, false) => simplified += 1,
                (false, true) => traditional += 1,
                (false, false) if jis => japanese += 1,
                _ => {}
            }
        }
        // Japanese has kept many of the traditional characters, so they say
        // nothing beside one that only Japanese has.
        if japanese > 0 && !others {
            return Chinese::Japanese;
        }
        if traditional > simplified {
            return Chinese::Traditional;
        }
        if simplified == 0 {
            // characters that look the same everywhere: as the computer says
            let said = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|v| !v.is_empty())).unwrap_or_default();
            if said.starts_with("ja") {
                return Chinese::Japanese;
            }
            if ["zh_TW", "zh_HK", "zh_MO"].iter().any(|z| said.starts_with(z)) {
                return Chinese::Traditional;
            }
        }
        Chinese::Simplified
    }

    fn language(self) -> &'static str {
        match self {
            Chinese::Simplified => "zh-hans",
            Chinese::Traditional => "zh-hant",
            Chinese::Japanese => "ja",
            Chinese::Korean => "ko",
        }
    }
}

/// Families to look for, by script: the first one that is there. Those of
/// Windows, macOS and Linux stand side by side.
fn families(c: char, serif: bool, chinese: Chinese) -> &'static [&'static str] {
    match (c as u32, serif) {
        (0x590..=0x5FF | 0xFB1D..=0xFB4F, false) => &["Segoe UI", "Noto Sans Hebrew", "Arial Hebrew", "Arial", "DejaVu Sans"],
        (0x590..=0x5FF | 0xFB1D..=0xFB4F, true) => &["Times New Roman", "Noto Serif Hebrew", "David Libre", "Arial Hebrew", "DejaVu Serif", "Segoe UI"],
        (0x600..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF, false) => &["Segoe UI", "Noto Sans Arabic", "Geeza Pro", "Arial", "DejaVu Sans", "Noto Naskh Arabic"],
        (0x600..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF, true) => &["Times New Roman", "Noto Naskh Arabic", "Amiri", "Geeza Pro", "Segoe UI", "DejaVu Sans"],
        (0x900..=0xDFF, _) => &["Nirmala UI", "Noto Sans Devanagari", "Kohinoor Devanagari", "Lohit Devanagari"],
        (0xE00..=0xEFF, _) => &["Leelawadee UI", "Noto Sans Thai", "Thonburi", "Loma", "Tahoma"],
        (0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF, _) => korean(serif),
        (0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF, _) => match chinese {
            Chinese::Japanese if serif => &["Yu Mincho", "Hiragino Mincho ProN", "Noto Serif CJK JP", "Noto Serif JP", "Source Han Serif", "IPAexMincho", "IPAMincho", "MS Mincho", "Yu Gothic", "Hiragino Sans", "Noto Sans CJK JP"],
            Chinese::Japanese => &["Yu Gothic", "Hiragino Sans", "Hiragino Kaku Gothic ProN", "Noto Sans CJK JP", "Noto Sans JP", "Source Han Sans", "Meiryo", "IPAexGothic", "IPAGothic", "TakaoGothic", "VL Gothic", "MS Gothic"],
            Chinese::Korean => korean(serif),
            Chinese::Traditional if serif => &["PMingLiU", "Songti TC", "Noto Serif CJK TC", "Noto Serif TC", "Source Han Serif TC", "MingLiU", "Microsoft JhengHei", "Noto Sans CJK TC"],
            Chinese::Traditional => &["Microsoft JhengHei", "PingFang TC", "Heiti TC", "Noto Sans CJK TC", "Noto Sans TC", "Source Han Sans TC", "WenQuanYi Micro Hei", "PMingLiU"],
            Chinese::Simplified if serif => &["SimSun", "Songti SC", "Noto Serif CJK SC", "Noto Serif SC", "Source Han Serif SC", "Microsoft YaHei", "Noto Sans CJK SC"],
            Chinese::Simplified => &["Microsoft YaHei", "PingFang SC", "Hiragino Sans GB", "Heiti SC", "Noto Sans CJK SC", "Noto Sans SC", "Source Han Sans SC", "WenQuanYi Micro Hei", "WenQuanYi Zen Hei", "Droid Sans Fallback", "SimHei", "SimSun"],
        },
        // letters of Latin, Greek and Cyrillic that are rare
        (0x100..=0x58F | 0x1E00..=0x1FFF, true) => &["Times New Roman", "Noto Serif", "DejaVu Serif"],
        (0x100..=0x58F | 0x1E00..=0x1FFF, false) => &["Segoe UI", "Helvetica Neue", "Noto Sans", "DejaVu Sans", "Arial"],
        // signs and emoji, in one colour
        _ => &["Segoe UI Symbol", "Noto Sans Symbols 2", "Noto Sans Symbols2", "Noto Sans Symbols", "Noto Sans Math", "Apple Symbols", "Cambria Math", "STIX Two Math", "DejaVu Sans", "Noto Emoji", "Segoe UI Emoji"],
    }
}

fn korean(serif: bool) -> &'static [&'static str] {
    if serif {
        &["Batang", "AppleMyungjo", "Noto Serif CJK KR", "Noto Serif KR", "NanumMyeongjo", "Malgun Gothic", "Apple SD Gothic Neo", "Noto Sans CJK KR"]
    } else {
        &["Malgun Gothic", "Apple SD Gothic Neo", "Noto Sans CJK KR", "Noto Sans KR", "NanumGothic", "Baekmuk Gulim", "Gulim"]
    }
}

/// Written from right to left.
pub fn right_to_left(c: char) -> bool {
    use unicode_bidi::BidiClass::{AL, R};
    (c as u32) >= 0x590 && matches!(unicode_bidi::bidi_class(c), R | AL)
}

/// Put before and behind a part that keeps its own order from left to right
/// in a text that runs from right to left: a formula. This embeds it and does
/// not isolate it: what stands beside a formula belongs to it, and the
/// Hebrew label `$x$ = -3.5` was drawn as `3.5- = x` with an isolate.
pub const KEEP: char = '\u{202A}';
pub const KEEP_END: char = '\u{202C}';

/// Whether a label as a whole runs from right to left: its first letter says,
/// but not one between [`KEEP`] and [`KEEP_END`].
pub fn runs_right_to_left(text: &str) -> bool {
    use unicode_bidi::BidiClass::L;
    let mut inside = 0;
    for c in text.chars() {
        match c {
            KEEP => inside += 1,
            KEEP_END => inside -= 1,
            _ if inside > 0 => {}
            _ if right_to_left(c) => return true,
            _ if unicode_bidi::bidi_class(c) == L => return false,
            _ => {}
        }
    }
    false
}

/// The lines that a label was broken into, each with the direction of the
/// whole label: a line that begins with another script gets a sign in front.
pub fn one_direction(label: &str, lines: &mut [String], plain: &dyn Fn(&str) -> String) {
    let whole = runs_right_to_left(&plain(label));
    for line in lines {
        if runs_right_to_left(&plain(line)) != whole {
            line.insert(0, if whole { '\u{200F}' } else { '\u{200E}' });
        }
    }
}

/// Sits on the letter before it, or only says how letters join.
fn belongs_to_the_one_before(c: char) -> bool {
    (c as u32) >= 0x300 && width::columns(c) == 0
}

/// Says something about the text and is never drawn.
fn silent(c: char) -> bool {
    matches!(c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFE00..=0xFE0F | 0xFEFF | 0xE0100..=0xE01EF)
}

/// Says in which direction a text runs. No letter joins with it.
fn directs(c: char) -> bool {
    matches!(c as u32, 0x200E..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069)
}

const PAIRS: &str = "()[]{}<>«»‹›≤≥≪≫⟨⟩⟦⟧";

fn mirrored(c: char) -> char {
    let at = PAIRS.chars().position(|p| p == c);
    at.and_then(|i| PAIRS.chars().nth(i ^ 1)).unwrap_or(c)
}

/// The accent over or under a letter, as in x̄.
pub fn accent(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36F | 0x20D0..=0x20F0)
}

/// The box of a character in a font file, in thousandths of an em: left,
/// bottom, right and top.
pub fn bounds(data: &'static [u8], c: char) -> Option<[f64; 4]> {
    let font = Font::new(data, 0)?;
    let glyph = font.charmap().map_unicode(c)?;
    let k = 1000.0 / f64::from(font.units_per_em().max(1));
    Some(program::bounds(&font, glyph)?.map(|v| v * k))
}

/// A letter and its accent as one letter, where there is one.
pub fn composed(text: &str) -> String {
    let apart = |c: char| matches!(c as u32, 0x300..=0x36F | 0x1100..=0x11FF | 0x3099..=0x309A | 0x653..=0x655);
    if text.chars().any(apart) { text.nfc().collect() } else { text.to_string() }
}

impl Setter {
    /// `text` is all the text of the figure. `wanted` are the families that
    /// the figure names, `carried` fonts that are the same on every computer.
    pub fn new(text: &str, wanted: Vec<String>, carried: Vec<Carried>, serif: bool) -> Setter {
        Setter { serif, wanted, carried, chinese: Chinese::of(text), used: Vec::new(), drawn: Vec::new(), chosen: BTreeMap::new() }
    }

    /// Whether some font draws a character.
    pub fn knows(&mut self, c: char, bold: bool) -> bool {
        silent(c) || self.font_for(c, bold).is_some()
    }

    fn font_for(&mut self, c: char, bold: bool) -> Option<usize> {
        if let Some(known) = self.chosen.get(&(c, bold)) {
            return *known;
        }
        let found = self.search(c, bold);
        self.chosen.insert((c, bold), found);
        found
    }

    fn search(&mut self, c: char, bold: bool) -> Option<usize> {
        for i in 0..self.carried.len() {
            let (name, data) = self.carried[i];
            let Some(at) = self.used_font(Source::Carried(i), bold, name, || Font::new(data, 0).map(|f| find::at_weight(f, bold))) else { continue };
            if self.used[at].2.font.charmap().map_unicode(c).is_some_and(|g| g != GlyphId::NOTDEF) {
                return Some(at);
            }
        }
        let found = find::lists().into_iter().find_map(|list| {
            let names = self.wanted.iter().map(String::as_str).chain(families(c, self.serif, self.chinese).iter().copied());
            names.filter_map(|n| find::family(list, n, bold)).find(|f| f.glyph(c).is_some()).or_else(|| find::any(list, c, bold))
        })?;
        self.used_font(Source::Computer(found), bold, &found.name, || found.load(bold))
    }

    fn used_font(&mut self, source: Source, bold: bool, name: &str, load: impl FnOnce() -> Option<Font>) -> Option<usize> {
        if let Some(i) = self.used.iter().position(|(s, b, _)| *s == source && *b == bold) {
            return Some(i);
        }
        let used = Used { font: load()?, name: name.to_string(), ids: BTreeMap::new(), shapes: Vec::new() };
        self.used.push((source, bold, used));
        Some(self.used.len() - 1)
    }

    /// Sets a label, given as spans of one size each, with its letters
    /// [`composed`]. `own` says which characters the fonts of the figure
    /// draw themselves.
    pub fn line(&mut self, spans: &[&str], bold: bool, own: &dyn Fn(char) -> bool) -> Vec<Stretch> {
        let mut text = String::new();
        // the span of every byte
        let mut of: Vec<usize> = Vec::new();
        for (i, s) in spans.iter().enumerate() {
            text.extend(s.chars().filter(|c| (*c as u32) >= 32));
            of.resize(text.len(), i);
        }
        let level = if runs_right_to_left(&text) { Level::rtl() } else { Level::ltr() };
        let order = BidiInfo::new(&text, Some(level));
        let mut all = Vec::new();
        for paragraph in &order.paragraphs {
            let (levels, runs) = order.visual_runs(paragraph, paragraph.range.clone());
            for run in runs {
                let backwards = levels[run.start].is_rtl();
                let mut pieces = self.pieces(&text, run, &of, bold, backwards, own);
                if backwards {
                    pieces.reverse();
                }
                for (from, to, font) in pieces {
                    let kind = match font {
                        Some(font) => self.shape(&text, from, to, font, backwards),
                        None if backwards => Kind::Own(text[from..to].chars().rev().map(mirrored).collect()),
                        None => Kind::Own(text[from..to].to_string()),
                    };
                    all.push(Stretch { span: of[from], kind });
                }
            }
        }
        all
    }

    /// Splits a run of one direction where the span or the font changes, in
    /// the order of reading.
    fn pieces(&mut self, text: &str, run: std::ops::Range<usize>, of: &[usize], bold: bool, backwards: bool, own: &dyn Fn(char) -> bool) -> Vec<(usize, usize, Option<usize>)> {
        struct One {
            at: usize,
            c: char,
            font: Option<usize>,
            /// Takes the font of its neighbour when that has it.
            soft: bool,
        }
        let start = run.start;
        let mut all: Vec<One> = Vec::new();
        for (i, c) in text[run.clone()].char_indices() {
            let before = all.last().map(|o| o.font);
            let one = |font, soft| One { at: start + i, c, font, soft };
            all.push(match before {
                _ if directs(c) => one(None, false),
                Some(Some(f)) if silent(c) || (belongs_to_the_one_before(c) && self.has(f, c)) => one(Some(f), false),
                _ if silent(c) => one(None, true),
                _ if own(c) => one(None, backwards),
                _ => one(self.font_for(c, bold), false),
            });
        }
        // An accent that the figure's fonts lack brings its letter along.
        for i in (1..all.len()).rev() {
            if let (true, Some(f), None) = (accent(all[i].c), all[i].font, all[i - 1].font) {
                if !silent(all[i - 1].c) && self.has(f, all[i - 1].c) {
                    all[i - 1].font = Some(f);
                }
            }
        }
        // A space in an Arabic text comes from the same font, and a bracket
        // from that of the text it encloses: both of a pair look the same.
        for i in 0..all.len() {
            if all[i].font.is_none() && all[i].soft {
                let before = i.checked_sub(1).and_then(|j| all[j].font);
                let after = || all[i + 1..].iter().find_map(|o| o.font);
                let near = match PAIRS.chars().position(|p| p == all[i].c) {
                    Some(at) if at % 2 == 0 => after(),
                    Some(_) => before,
                    None => before.or_else(after),
                };
                if let Some(f) = near {
                    if silent(all[i].c) || self.has(f, all[i].c) {
                        all[i].font = Some(f);
                    }
                }
            }
        }
        let mut out: Vec<(usize, usize, Option<usize>)> = Vec::new();
        for o in &all {
            let end = o.at + o.c.len_utf8();
            // nothing to draw, and no font that should join by it
            if o.font.is_none() && silent(o.c) {
                continue;
            }
            match out.last_mut() {
                Some((from, to, font)) if *font == o.font && of[*from] == of[o.at] && *to == o.at => *to = end,
                _ => out.push((o.at, end, o.font)),
            }
        }
        out
    }

    fn has(&self, font: usize, c: char) -> bool {
        self.used[font].2.font.charmap().map_unicode(c).is_some_and(|g| g != GlyphId::NOTDEF)
    }

    /// The glyphs of a piece of text in one font.
    fn shape(&mut self, text: &str, from: usize, to: usize, font: usize, backwards: bool) -> Kind {
        let language = self.chinese.language();
        let used = &mut self.used[font].2;
        let shaper = ShaperFont::new(&used.font);
        let mut buffer = Buffer::new();
        buffer.set_cluster_level(ClusterLevel::MonotoneCharacters);
        buffer.push_str(&text[from..to]);
        // an Arabic letter joins with one in the next span, too
        buffer.set_pre_context(&text[..from]);
        buffer.set_post_context(&text[to..]);
        buffer.set_direction(if backwards { Direction::RightToLeft } else { Direction::LeftToRight });
        buffer.set_language(language.parse::<Language>().ok());
        buffer.guess_segment_properties();
        if harfrust::shape(&shaper, &mut buffer, ShapeOptions::new()).is_err() {
            return Kind::Own("?".repeat(text[from..to].chars().count()));
        }
        let k = 1000.0 / f64::from(used.font.units_per_em().max(1));
        // which part of the text a glyph stands for
        let mut starts: Vec<usize> = buffer.glyph_infos().iter().map(|g| g.cluster as usize).collect();
        starts.sort_unstable();
        starts.dedup();
        let mut all = buffer.glyph_infos().iter().zip(buffer.glyph_positions()).peekable();
        let mut glyphs = Vec::new();
        let mut pen = 0;
        while let Some((first, place)) = all.next() {
            let i = starts.partition_point(|s| *s <= first.cluster as usize) - 1;
            let end = starts.get(i + 1).copied().unwrap_or(to - from);
            let stands_for = text[from + starts[i]..from + end].to_string();
            let mut parts = vec![(first.glyph_id, place.x_offset, place.y_offset)];
            let (mut x, mut wide) = (0, place.x_advance);
            // A letter of several glyphs, its dots for one, becomes a single
            // one: a reader of the document finds a letter and not its parts.
            while let Some((info, place)) = all.next_if(|(g, _)| g.cluster == first.cluster) {
                parts.push((info.glyph_id, wide + place.x_offset, place.y_offset));
                wide += place.x_advance;
            }
            let mut own = wide;
            if let [(glyph, shift, _)] = &mut parts[..] {
                // the same glyph before every other letter
                own = shaper.glyph_h_advance(GlyphId::new(*glyph)).max(0);
                x = std::mem::take(shift);
            }
            let next = used.shapes.len() as u16 + 1;
            let id = *used.ids.entry((parts.clone(), stands_for)).or_insert(next);
            if id == next {
                let parts = parts.iter().map(|p| (GlyphId::new(p.0), p.1, p.2)).collect();
                used.shapes.push(program::Shape { parts, advance: f64::from(own) });
            }
            let advance = used.shapes[usize::from(id) - 1].advance * k;
            glyphs.push(Glyph { id, x: f64::from(pen + x) * k, advance });
            pen += wide;
        }
        let pen = f64::from(pen) * k;
        let drawn = self.drawn.iter().position(|d| *d == font).unwrap_or_else(|| {
            self.drawn.push(font);
            self.drawn.len() - 1
        });
        Kind::Set { font: drawn, glyphs, advance: pen }
    }

    /// The fonts with the glyphs that were drawn, in the numbering of
    /// [`Kind::Set`].
    pub fn fonts(&self) -> Vec<Made> {
        self.drawn
            .iter()
            .map(|i| {
                let u = &self.used[*i].2;
                let k = 1000.0 / f64::from(u.font.units_per_em().max(1));
                let mut glyphs: Vec<(u16, f64, String)> =
                    u.ids.iter().map(|((_, text), id)| (*id, u.shapes[usize::from(*id) - 1].advance * k, text.clone())).collect();
                glyphs.sort_unstable_by_key(|g| g.0);
                Made { name: u.name.clone(), data: program::build(&u.font, &u.name, &u.shapes), glyphs }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setter(text: &str) -> Setter {
        Setter::new(text, Vec::new(), Vec::new(), false)
    }

    fn latin(c: char) -> bool {
        (c as u32) < 256
    }

    /// Windows and macOS always have a font for these scripts. A Linux
    /// computer may have none, and then there is nothing to look at.
    fn there(s: &mut Setter, c: char) -> bool {
        let there = s.knows(c, false);
        assert!(there || !(cfg!(windows) || cfg!(target_os = "macos")), "no font for {c}");
        if !there {
            eprintln!("this computer has no font for {c}");
        }
        there
    }

    /// The line as it is seen from left to right, with the text of every glyph.
    fn seen(s: &mut Setter, spans: &[&str]) -> Vec<String> {
        let line = s.line(spans, false, &latin);
        let fonts = s.fonts();
        line.iter()
            .map(|p| match &p.kind {
                Kind::Own(t) => t.clone(),
                Kind::Set { font, glyphs, .. } => {
                    glyphs.iter().map(|g| fonts[*font].glyphs[usize::from(g.id) - 1].2.as_str()).collect()
                }
            })
            .collect()
    }

    #[test]
    fn hebrew_runs_from_right_to_left_and_a_number_in_it_does_not() {
        let mut s = setter("");
        if !there(&mut s, 'ש') {
            return;
        }
        let line = seen(&mut s, &["זמן 12 (s)"]).concat();
        assert_eq!(line, "(s) 12 ןמז");
        // in a text that begins with Latin letters only the word is turned
        assert_eq!(seen(&mut s, &["t: זמן (s)"]).concat(), "t: ןמז (s)");
    }

    #[test]
    fn a_formula_keeps_its_order() {
        let mut s = setter("");
        if !there(&mut s, 'ש') {
            return;
        }
        // 10 and its exponent are spans of their own
        let line = seen(&mut s, &["זמן (", "\u{202A}10", "-3\u{202C}", " s)"]).concat();
        assert_eq!(line, "(10-3 s) ןמז");
        let line = seen(&mut s, &["זמן \u{202A}x\u{202C} = -3.5 V"]).concat();
        assert_eq!(line, "x = -3.5 V ןמז");
        // a formula in front does not turn the label round
        let line = seen(&mut s, &["\u{202A}U\u{202C} זמן"]).concat();
        assert_eq!(line, "ןמז U");
        assert!(runs_right_to_left("\u{202A}t\u{202C} זמן") && !runs_right_to_left("t זמן"));
        // both brackets of a pair are of one font: that of the text in them
        let fonts = |s: &mut Setter, t: &str| -> Vec<bool> {
            let line = s.line(&[t], false, &latin);
            line.iter().map(|p| matches!(&p.kind, Kind::Own(t) if t.contains(['(', ')']))).collect()
        };
        assert_eq!(fonts(&mut s, "זמן (s)").iter().filter(|own| **own).count(), 2);
        assert!(!fonts(&mut s, "זמן (ב)").contains(&true));
    }

    #[test]
    fn the_lines_of_a_label_run_as_the_label_does() {
        let plain = |t: &str| t.to_string();
        let mut lines = ["זמן של", "LFP (A)", "עד"].map(String::from);
        one_direction("זמן של LFP (A) עד", &mut lines, &plain);
        assert_eq!(lines, ["זמן של", "\u{200F}LFP (A)", "עד"]);
        let mut lines = ["Time", "זמן"].map(String::from);
        one_direction("Time זמן", &mut lines, &plain);
        assert_eq!(lines, ["Time", "\u{200E}זמן"]);
        assert!(!runs_right_to_left(&lines[1]));
    }

    #[test]
    fn arabic_letters_join() {
        let mut s = setter("");
        if !there(&mut s, 'ب') {
            return;
        }
        let ids = |s: &mut Setter, t: &str| -> Vec<u16> {
            match &s.line(&[t], false, &latin)[0].kind {
                Kind::Set { glyphs, .. } => glyphs.iter().map(|g| g.id).collect(),
                Kind::Own(t) => panic!("{t} was not set"),
            }
        };
        let alone = ids(&mut s, "ب");
        // at the start, in the middle and at the end of a word the letter
        // has three forms, and none of them is the one that stands alone
        let word = ids(&mut s, "ببب");
        assert_eq!(word.len(), 3);
        assert!(word[0] != word[1] && word[1] != word[2] && word[0] != word[2]);
        assert!(!word.contains(&alone[0]));
        // also across a change of size, which is another span
        let line = s.line(&["ب", "ب"], false, &latin);
        let Kind::Set { glyphs, .. } = &line[0].kind else { panic!() };
        assert_eq!(line[0].span, 1);
        assert_ne!(glyphs[0].id, alone[0]);
    }

    #[test]
    fn a_bracket_of_the_own_font_is_turned_round() {
        // no font for the letters: they stay with the caller
        let mut s = Setter::new("", Vec::new(), Vec::new(), false);
        s.chosen.extend(['א', 'ב'].map(|c| ((c, false), None)));
        let line = s.line(&["א (ב)"], false, &latin);
        let all: String = line.iter().map(|p| if let Kind::Own(t) = &p.kind { t.as_str() } else { "" }).collect();
        assert_eq!(all, "(ב) א");
    }

    #[test]
    fn a_letter_and_its_accent_are_one() {
        assert_eq!(composed("Me\u{301}thode"), "Méthode");
        assert_eq!(composed("plain"), "plain");
    }

    #[test]
    fn whose_characters() {
        assert_eq!(Chinese::of("时间 (s)"), Chinese::Simplified);
        assert_eq!(Chinese::of("電壓與電流"), Chinese::Traditional);
        assert_eq!(Chinese::of("電圧と電流"), Chinese::Japanese);
        // without kana, by a character that only Japanese writes so
        assert_eq!(Chinese::of("電圧"), Chinese::Japanese);
        assert_eq!(Chinese::of("전압 電壓"), Chinese::Korean);
    }

    #[test]
    fn the_font_for_the_document_can_be_read_again() {
        let mut s = setter("时");
        if !there(&mut s, '时') {
            return;
        }
        s.line(&["时间 t"], true, &latin);
        let made = s.fonts();
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].glyphs.iter().map(|g| g.2.as_str()).collect::<Vec<_>>(), ["时", "间"]);
        // two characters of many thousands
        assert!(made[0].data.len() < 4000, "{} bytes", made[0].data.len());
        let font = Font::new(made[0].data.clone(), 0).expect("a font");
        assert_eq!(font.num_glyphs(), 3);
        for id in 1..3 {
            assert!(find::draws(&font, GlyphId::new(id)));
            let per_em = f32::from(font.units_per_em());
            assert!((font.glyph_metrics().h_advance(GlyphId::new(id)) / per_em - 1.0).abs() < 0.1);
        }
    }
}
