//! The fonts of the computer.
//!
//! The list is made once per run of the program, when a figure first has a
//! letter that Qu's own fonts lack. Of each font only its names, its weight
//! and its table of characters are read.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use skrifa::raw::tables::cmap::Cmap;
use skrifa::raw::{FontData, FontRead};
use skrifa::{DrawMemory, Font, GlyphId, PathSink, ScalerFont, Tag};

/// One font of a font file.
pub struct Installed {
    path: PathBuf,
    /// Which font of a collection (`.ttc`).
    index: u32,
    /// Its families, in every language the font names them, in lower case.
    families: Vec<String>,
    /// The first family as the font writes it.
    pub name: String,
    weight: u16,
    width: u16,
    italic: bool,
    cmap_at: (u64, usize),
    cmap: OnceLock<Vec<u8>>,
}

impl Installed {
    /// The glyph of a character.
    pub fn glyph(&self, c: char) -> Option<GlyphId> {
        let bytes = self.cmap.get_or_init(|| {
            let (at, len) = self.cmap_at;
            File::open(&self.path).ok().and_then(|mut f| part(&mut f, at, len)).unwrap_or_default()
        });
        Cmap::read(FontData::new(bytes)).ok()?.map_codepoint(c).filter(|g| g.to_u32() != 0)
    }

    pub fn is(&self, family: &str) -> bool {
        self.families.iter().any(|f| f == family)
    }

    /// Small for a font that suits upright text of this weight.
    fn distance(&self, bold: bool) -> u32 {
        let weight = u32::from(self.weight.abs_diff(if bold { 700 } else { 400 }));
        weight + 2000 * u32::from(self.italic) + 1000 * u32::from(self.width.abs_diff(5))
    }

    pub fn load(&'static self, bold: bool) -> Option<Font> {
        // a figure is often saved many times, and a Chinese font has 20 MB
        static LOADED: OnceLock<Mutex<HashMap<(usize, bool), Font>>> = OnceLock::new();
        let key = (std::ptr::from_ref(self) as usize, bold);
        let mut loaded = LOADED.get_or_init(Default::default).lock().ok()?;
        if let Some(f) = loaded.get(&key) {
            return Some(f.clone());
        }
        let font = at_weight(Font::new(std::fs::read(&self.path).ok()?, self.index)?, bold);
        if loaded.len() >= 8 {
            loaded.clear();
        }
        loaded.insert(key, font.clone());
        Some(font)
    }
}

/// A font with a weight axis at the weight of the text. Such a font may well
/// be hairline thin when nothing is said.
pub fn at_weight(font: Font, bold: bool) -> Font {
    if font.axes().get_by_tag(Tag::new(b"wght")).is_none() {
        return font;
    }
    font.instance_builder().variations([("wght", if bold { 700.0 } else { 400.0 })]).build()
}

/// Whether a font draws something for a glyph. Some fonts have an entry for
/// every character and an empty picture behind it.
pub fn draws(font: &Font, glyph: GlyphId) -> bool {
    struct Any(bool);
    impl PathSink for Any {
        fn move_to(&mut self, _: f32, _: f32) {}
        fn line_to(&mut self, _: f32, _: f32) {
            self.0 = true;
        }
        fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {
            self.0 = true;
        }
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
            self.0 = true;
        }
        fn close(&mut self) {}
    }
    let mut any = Any(false);
    let scaler = ScalerFont::unhinted(font.clone(), None);
    if let Some(outline) = scaler.outline(glyph) {
        let _ = outline.draw(DrawMemory::Scratch, &mut any);
    }
    any.0
}

/// The fonts to choose from: those of the folder in `QU_FONTS` first, then
/// those of the computer. `QU_FONTS=none` leaves only Qu's own.
pub fn lists() -> Vec<&'static [Installed]> {
    static COMPUTER: OnceLock<Vec<Installed>> = OnceLock::new();
    static FOLDERS: OnceLock<Mutex<HashMap<PathBuf, &'static [Installed]>>> = OnceLock::new();
    if is_off() {
        return Vec::new();
    }
    let named = std::env::var_os("QU_FONTS").filter(|v| !v.is_empty());
    let mut all = Vec::new();
    if let Some(folder) = named {
        let folder = PathBuf::from(folder);
        let mut known = FOLDERS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
        all.push(*known.entry(folder.clone()).or_insert_with(|| Box::leak(read_folders(&[folder]).into_boxed_slice())));
    }
    all.push(COMPUTER.get_or_init(|| read_folders(&folders())));
    all
}

/// Whether the search goes beyond Qu's own fonts.
pub fn is_off() -> bool {
    std::env::var_os("QU_FONTS").is_some_and(|v| v.eq_ignore_ascii_case("none"))
}

/// The folder of `QU_FONTS` when no font is found in it.
pub fn empty_folder() -> Option<PathBuf> {
    let folder = std::env::var_os("QU_FONTS").filter(|v| !v.is_empty())?;
    (!is_off() && lists()[0].is_empty()).then(|| folder.into())
}

/// The best font of a family for upright text.
pub fn family(list: &'static [Installed], name: &str, bold: bool) -> Option<&'static Installed> {
    let name = name.to_lowercase();
    list.iter().filter(|f| f.is(&name)).min_by_key(|f| f.distance(bold))
}

/// Any font that draws a character, the plainest first.
pub fn any(list: &'static [Installed], c: char, bold: bool) -> Option<&'static Installed> {
    // a look into every font of the computer takes a moment
    type Seen = HashMap<(usize, char, bool), Option<&'static Installed>>;
    static SEEN: OnceLock<Mutex<Seen>> = OnceLock::new();
    let key = (list.as_ptr() as usize, c, bold);
    if let Some(known) = SEEN.get_or_init(Default::default).lock().ok()?.get(&key) {
        return *known;
    }
    let mut order: Vec<&Installed> = list.iter().collect();
    order.sort_by_key(|f| f.distance(bold));
    let found = order.into_iter().find(|f| {
        let Some(glyph) = f.glyph(c) else { return false };
        f.load(bold).is_some_and(|font| draws(&font, glyph))
    });
    SEEN.get()?.lock().ok()?.insert(key, found);
    found
}

fn folders() -> Vec<PathBuf> {
    let mut all = Vec::new();
    let mut add = |root: Option<std::ffi::OsString>, rest: &str| {
        if let Some(root) = root.filter(|r| !r.is_empty()) {
            all.push(Path::new(&root).join(rest));
        }
    };
    let var = |name: &str| std::env::var_os(name);
    if cfg!(windows) {
        add(var("WINDIR").or_else(|| Some("C:\\Windows".into())), "Fonts");
        add(var("LOCALAPPDATA"), "Microsoft\\Windows\\Fonts");
    } else if cfg!(target_os = "macos") {
        add(Some("/System/Library/Fonts".into()), "");
        add(Some("/Library/Fonts".into()), "");
        add(var("HOME"), "Library/Fonts");
        // where newer versions keep the larger ones
        add(Some("/System/Library/AssetsV2".into()), "");
    } else {
        add(Some("/usr/share/fonts".into()), "");
        add(Some("/usr/local/share/fonts".into()), "");
        add(var("HOME"), ".fonts");
        add(var("XDG_DATA_HOME"), "fonts");
        add(var("HOME"), ".local/share/fonts");
        for root in var("XDG_DATA_DIRS").iter().flat_map(std::env::split_paths) {
            add(Some(root.into_os_string()), "fonts");
        }
    }
    all
}

fn read_folders(roots: &[PathBuf]) -> Vec<Installed> {
    let mut files = Vec::new();
    let mut open: Vec<(PathBuf, usize)> = roots.iter().map(|r| (r.clone(), 0)).collect();
    while let Some((folder, depth)) = open.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                files.push(path);
            } else if depth < 6 && path.is_dir() {
                open.push((path, depth + 1));
            }
        }
        // a folder that is no font folder after all
        if files.len() > 20_000 {
            break;
        }
    }
    files.sort();
    files.dedup();
    files.iter().flat_map(|p| read_file(p).unwrap_or_default()).collect()
}

fn part(f: &mut File, at: u64, len: usize) -> Option<Vec<u8>> {
    // no table that is read here comes near this
    if len > 16_000_000 {
        return None;
    }
    let mut b = vec![0; len];
    f.seek(SeekFrom::Start(at)).ok()?;
    f.read_exact(&mut b).ok()?;
    Some(b)
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn read_file(path: &Path) -> Option<Vec<Installed>> {
    let mut f = File::open(path).ok()?;
    let head = part(&mut f, 0, 12)?;
    if &head[..4] != b"ttcf" {
        return Some(read_font(&mut f, path, 0, 0).into_iter().collect());
    }
    let count = u32_at(&head, 8)?.min(64);
    let starts = part(&mut f, 12, count as usize * 4)?;
    Some((0..count).filter_map(|i| read_font(&mut f, path, i, u64::from(u32_at(&starts, i as usize * 4)?))).collect())
}

fn read_font(f: &mut File, path: &Path, index: u32, start: u64) -> Option<Installed> {
    let head = part(f, start, 12)?;
    let count = usize::from(u16_at(&head, 4)?);
    let list = part(f, start + 12, count * 16)?;
    let table = |tag: &[u8; 4]| {
        list.chunks_exact(16).find(|t| &t[..4] == tag).and_then(|t| Some((u64::from(u32_at(t, 8)?), u32_at(t, 12)? as usize)))
    };
    // a font of pictures alone cannot be drawn as outlines
    table(b"glyf").or_else(|| table(b"CFF ")).or_else(|| table(b"CFF2"))?;
    let (mut weight, mut width, mut italic) = (400, 5, false);
    if let Some((at, len)) = table(b"OS/2") {
        let os2 = part(f, at, len.min(78))?;
        (weight, width) = (u16_at(&os2, 4)?, u16_at(&os2, 6)?);
        italic = u16_at(&os2, 62).is_some_and(|s| s & 1 != 0);
        // Its maker does not allow it in a document: "restricted", or
        // pictures only, or only as a whole.
        let allowed = u16_at(&os2, 8)?;
        if allowed & 0xF == 2 || allowed & 0x0300 != 0 {
            return None;
        }
    }
    let (at, len) = table(b"name")?;
    let (families, name) = families(&part(f, at, len)?)?;
    // these have an empty or a boxed picture for everything
    if families.iter().any(|n| n.contains("blank") || n.contains("last") && n.contains("resort")) {
        return None;
    }
    let cmap_at = table(b"cmap")?;
    Some(Installed { path: path.to_path_buf(), index, families, name, weight, width, italic, cmap_at, cmap: OnceLock::new() })
}

/// The family names of a `name` table, and the English one as it is written.
fn families(t: &[u8]) -> Option<(Vec<String>, String)> {
    let text = usize::from(u16_at(t, 4)?);
    let (mut all, mut shown) = (Vec::new(), String::new());
    for i in 0..usize::from(u16_at(t, 2)?) {
        let r = t.get(6 + i * 12..18 + i * 12)?;
        let (platform, language, id) = (u16_at(r, 0)?, u16_at(r, 4)?, u16_at(r, 6)?);
        let (len, at) = (usize::from(u16_at(r, 8)?), usize::from(u16_at(r, 10)?));
        if !matches!(id, 1 | 16) {
            continue;
        }
        let Some(raw) = t.get(text + at..text + at + len) else { continue };
        let name = match platform {
            0 | 3 => char::decode_utf16(raw.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]]))).map(|c| c.unwrap_or('?')).collect::<String>(),
            1 if raw.is_ascii() => String::from_utf8_lossy(raw).into_owned(),
            _ => continue,
        };
        if shown.is_empty() || (platform == 3 && language == 0x409 && id == 1) {
            shown.clone_from(&name);
        }
        let name = name.to_lowercase();
        if !all.contains(&name) {
            all.push(name);
        }
    }
    (!all.is_empty()).then_some((all, shown))
}
