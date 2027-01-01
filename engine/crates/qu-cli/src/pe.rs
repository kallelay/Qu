//! The icon, the name and the version of a Windows program.
//!
//! `qu build` copies `qu.exe`, and a copy calls itself "Qu scientific
//! scripting language" in the Task Manager and wears its icon. This writes
//! what the program made with it is called. In plain Rust instead of the
//! Windows function for it (`UpdateResource`), so that a Windows program can
//! be made on another system too, and because a virus scanner that looks at
//! the new file at the wrong moment makes that function fail.
//!
//! A file in the PE format has its resources in a section `.rsrc`: a tree of
//! kind, name and language. It is read, changed and written again; the one
//! section behind it (`.reloc`) moves. Everything else stays as it is.

use std::collections::BTreeMap;

const KIND_ICON: Id = Id::Num(3);
const KIND_ICON_GROUP: Id = Id::Num(14);
const KIND_VERSION: Id = Id::Num(16);
/// US English, what every program without another language is marked with.
const LANGUAGE: u32 = 0x0409;

/// How a kind or a resource is named. Names come before numbers in the file.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Id {
    Name(Vec<u16>),
    Num(u32),
}

/// kind -> name -> language -> (code page, bytes)
type Tree = BTreeMap<Id, BTreeMap<Id, BTreeMap<u32, (u32, Vec<u8>)>>>;

/// What the program is to show.
pub struct Look<'a> {
    /// The bytes of an `.ico` file, or of a `.png` up to 256 x 256.
    pub icon: Option<&'a [u8]>,
    pub name: &'a str,
    pub version: [u16; 4],
    /// The version as text, the way it was given.
    pub version_text: &'a str,
    /// Name of the program's file.
    pub file: &'a str,
}

/// `exe` with that look. `Err`: the icon cannot be used. `Ok(None)`: this is
/// no Windows program of the kind this knows, and nothing was changed.
pub fn dress(exe: &[u8], look: &Look) -> Result<Option<Vec<u8>>, String> {
    let icon = look.icon.map(icon_parts).transpose()?;
    let Some(pe) = Pe::read(exe) else { return Ok(None) };
    let Some(mut tree) = pe.tree(exe) else { return Ok(None) };
    if let Some((group, pictures)) = icon {
        tree.remove(&KIND_ICON);
        tree.remove(&KIND_ICON_GROUP);
        let leaf = |bytes: Vec<u8>| BTreeMap::from([(LANGUAGE, (0, bytes))]);
        tree.insert(KIND_ICON, pictures.into_iter().zip(1..).map(|(p, n)| (Id::Num(n), leaf(p))).collect());
        tree.insert(KIND_ICON_GROUP, BTreeMap::from([(Id::Num(1), leaf(group))]));
    }
    let version = version_block(look);
    tree.insert(KIND_VERSION, BTreeMap::from([(Id::Num(1), BTreeMap::from([(LANGUAGE, (0, version))]))]));
    Ok(pe.with_tree(exe, &tree))
}

// ------------------------------------------------------------------ the file

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn up_to(n: usize, step: usize) -> usize {
    n.div_ceil(step) * step
}

#[derive(Clone, Copy)]
struct Section {
    /// Where its line in the table is.
    line: usize,
    name: [u8; 8],
    size: usize,
    address: usize,
    raw_size: usize,
    raw_at: usize,
}

struct Pe {
    /// Start of the optional header.
    head: usize,
    /// Start of the table of directories.
    dirs: usize,
    section_step: usize,
    file_step: usize,
    resources: Section,
    behind: Option<Section>,
}

impl Pe {
    fn read(b: &[u8]) -> Option<Pe> {
        if b.get(..2)? != b"MZ" {
            return None;
        }
        let sign = u32_at(b, 0x3c)? as usize;
        if b.get(sign..sign.checked_add(4)?)? != b"PE\0\0" {
            return None;
        }
        let head = sign + 24;
        let dirs = head
            + match u16_at(b, head)? {
                0x20b => 112,
                0x10b => 96,
                _ => return None,
            };
        // the certificate of a signed program is behind its end and would be
        // wrong afterwards: such a file is left alone
        if u32_at(b, dirs - 4)? < 6 || u32_at(b, dirs + 8 * 4)? != 0 {
            return None;
        }
        let table = head + u16_at(b, sign + 20)? as usize;
        let mut sections = (0..u16_at(b, sign + 6)? as usize)
            .map(|i| {
                let line = table + 40 * i;
                Some(Section {
                    line,
                    name: b.get(line..line + 8)?.try_into().ok()?,
                    size: u32_at(b, line + 8)? as usize,
                    address: u32_at(b, line + 12)? as usize,
                    raw_size: u32_at(b, line + 16)? as usize,
                    raw_at: u32_at(b, line + 20)? as usize,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        sections.sort_by_key(|s| s.address);
        let at = sections.iter().position(|s| &s.name == b".rsrc\0\0\0")?;
        let behind = match &sections[at + 1..] {
            [] => None,
            [s] if &s.name == b".reloc\0\0" => Some(*s),
            _ => return None,
        };
        let resources = sections[at];
        let section_step = u32_at(b, head + 32)? as usize;
        let file_step = u32_at(b, head + 36)? as usize;
        let fits = |s: &Section| s.raw_at.checked_add(s.raw_size).is_some_and(|end| end <= b.len());
        let sound = section_step.is_power_of_two()
            && file_step.is_power_of_two()
            && fits(&resources)
            && u32_at(b, dirs + 8 * 2)? as usize == resources.address
            && behind.is_none_or(|s| fits(&s) && s.raw_at >= resources.raw_at + resources.raw_size);
        sound.then_some(Pe { head, dirs, section_step, file_step, resources, behind })
    }

    fn tree(&self, b: &[u8]) -> Option<Tree> {
        let s = &self.resources;
        let part = &b[s.raw_at..s.raw_at + s.raw_size];
        let mut tree = Tree::new();
        for (kind, at) in entries(part, 0)? {
            let names = tree.entry(kind).or_default();
            for (name, at) in entries(part, below(at)?)? {
                let languages = names.entry(name).or_default();
                for (language, at) in entries(part, below(at)?)? {
                    let Id::Num(language) = language else { return None };
                    let from = (u32_at(part, at as usize)? as usize).checked_sub(s.address)?;
                    let size = u32_at(part, at as usize + 4)? as usize;
                    let page = u32_at(part, at as usize + 8)?;
                    languages.insert(language, (page, part.get(from..from.checked_add(size)?)?.to_vec()));
                }
            }
        }
        Some(tree)
    }

    fn with_tree(&self, b: &[u8], tree: &Tree) -> Option<Vec<u8>> {
        let s = &self.resources;
        let new = section_bytes(tree, s.address as u32);
        let raw_size = up_to(new.len(), self.file_step);
        let mut out = Vec::with_capacity(b.len() + raw_size);
        out.extend_from_slice(&b[..s.raw_at]);
        out.extend_from_slice(&new);
        out.resize(s.raw_at + raw_size, 0);
        out.extend_from_slice(&b[s.raw_at + s.raw_size..]);

        put32(&mut out, s.line + 8, new.len() as u32);
        put32(&mut out, s.line + 16, raw_size as u32);
        put32(&mut out, self.dirs + 8 * 2 + 4, new.len() as u32);
        let mut end = s.address + new.len();
        if let Some(r) = &self.behind {
            let address = up_to(end, self.section_step);
            put32(&mut out, r.line + 12, address as u32);
            put32(&mut out, r.line + 20, (r.raw_at - s.raw_size + raw_size) as u32);
            let dir = self.dirs + 8 * 5;
            let was = u32_at(b, dir)? as usize;
            if was != 0 {
                put32(&mut out, dir, (was.checked_sub(r.address)? + address) as u32);
            }
            end = address + r.size;
        }
        put32(&mut out, self.head + 56, up_to(end, self.section_step) as u32);
        // the size of all data sections; nothing checks it, but it should be right
        let data = u32_at(b, self.head + 8)? as usize + raw_size;
        put32(&mut out, self.head + 8, data.saturating_sub(s.raw_size) as u32);
        // the check sum would be wrong now; 0 says that there is none
        put32(&mut out, self.head + 64, 0);
        Some(out)
    }
}

/// The highest bit says that the place is another table, not the data.
fn below(at: u32) -> Option<usize> {
    (at & 0x8000_0000 != 0).then_some((at & 0x7fff_ffff) as usize)
}

/// The lines of one table: name and place.
fn entries(part: &[u8], at: usize) -> Option<Vec<(Id, u32)>> {
    let count = u16_at(part, at.checked_add(12)?)? as usize + u16_at(part, at + 14)? as usize;
    (0..count)
        .map(|i| {
            let line = at + 16 + 8 * i;
            let id = u32_at(part, line)?;
            let id = match below(id) {
                None => Id::Num(id),
                Some(text) => {
                    let len = u16_at(part, text)? as usize;
                    Id::Name((0..len).map(|k| u16_at(part, text + 2 + 2 * k)).collect::<Option<_>>()?)
                }
            };
            Some((id, u32_at(part, line + 4)?))
        })
        .collect()
}

/// The section: all tables, then the lines about the data, then the names,
/// then the data.
fn section_bytes(tree: &Tree, address: u32) -> Vec<u8> {
    let size = |lines: usize| 16 + 8 * lines;
    let kinds = tree.len();
    let names: usize = tree.values().map(|n| n.len()).sum();
    let leaves: usize = tree.values().flat_map(|n| n.values()).map(|l| l.len()).sum();
    let tables = size(kinds) + tree.values().map(|n| size(n.len())).sum::<usize>() + 16 * names + 8 * leaves;
    let texts_at = tables + 16 * leaves;

    let mut texts: Vec<u8> = Vec::new();
    let mut id = |id: &Id| match id {
        Id::Num(n) => *n,
        Id::Name(s) => {
            let at = texts_at + texts.len();
            texts.extend_from_slice(&(s.len() as u16).to_le_bytes());
            s.iter().for_each(|c| texts.extend_from_slice(&c.to_le_bytes()));
            at as u32 | 0x8000_0000
        }
    };
    let table = |ids: &mut dyn Iterator<Item = &Id>| {
        let mut b = vec![0u8; 16];
        let (mut named, mut numbered) = (0u16, 0u16);
        ids.for_each(|i| if matches!(i, Id::Name(_)) { named += 1 } else { numbered += 1 });
        b[12..14].copy_from_slice(&named.to_le_bytes());
        b[14..16].copy_from_slice(&numbered.to_le_bytes());
        b
    };
    let line = |b: &mut Vec<u8>, id: u32, at: u32| {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&at.to_le_bytes());
    };

    // three levels, each written as one block, so the places can be counted
    let (mut first, mut second, mut third) = (table(&mut tree.keys()), Vec::new(), Vec::new());
    let second_at = size(kinds);
    let third_at = second_at + tree.values().map(|n| size(n.len())).sum::<usize>();
    let mut data: Vec<&(u32, Vec<u8>)> = Vec::new();
    for (kind, names) in tree {
        line(&mut first, id(kind), (second_at + second.len()) as u32 | 0x8000_0000);
        second.append(&mut table(&mut names.keys()));
        for (name, languages) in names {
            line(&mut second, id(name), (third_at + third.len()) as u32 | 0x8000_0000);
            let numbers: Vec<Id> = languages.keys().map(|n| Id::Num(*n)).collect();
            third.append(&mut table(&mut numbers.iter()));
            for (language, leaf) in languages {
                line(&mut third, *language, (tables + 16 * data.len()) as u32);
                data.push(leaf);
            }
        }
    }
    let mut out = [first, second, third].concat();
    debug_assert_eq!(out.len(), tables);
    let mut at = up_to(texts_at + texts.len(), 8);
    for (page, bytes) in &data {
        for v in [address + at as u32, bytes.len() as u32, *page, 0] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        at = up_to(at + bytes.len(), 8);
    }
    out.append(&mut texts);
    for (_, bytes) in &data {
        out.resize(up_to(out.len(), 8), 0);
        out.extend_from_slice(bytes);
    }
    out
}

// ------------------------------------------------------------------ the icon

/// Can this file be the icon of a program?
pub fn check_icon(file: &[u8]) -> Result<(), String> {
    icon_parts(file).map(drop)
}

/// The list of an icon's pictures, as a program keeps it, and the pictures.
fn icon_parts(file: &[u8]) -> Result<(Vec<u8>, Vec<Vec<u8>>), String> {
    const NOT: &str = "the icon has to be an .ico file, or a .png with at most 256 x 256 pixels";
    if file.starts_with(b"\x89PNG\r\n\x1a\n") {
        let side = |at: usize| file.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
        let (Some(w @ 1..=256), Some(h @ 1..=256)) = (side(16), side(20)) else { return Err(NOT.into()) };
        let mut group = vec![0, 0, 1, 0, 1, 0, w as u8, h as u8, 0, 0, 1, 0, 32, 0];
        group.extend_from_slice(&(file.len() as u32).to_le_bytes());
        group.extend_from_slice(&[1, 0]);
        return Ok((group, vec![file.to_vec()]));
    }
    let count = match (u16_at(file, 0), u16_at(file, 2), u16_at(file, 4)) {
        (Some(0), Some(1), Some(n @ 1..)) => n,
        _ => return Err(NOT.into()),
    };
    let mut group = file[..6].to_vec();
    let mut pictures = Vec::new();
    for i in 0..count as usize {
        let line = 6 + 16 * i;
        let picture = (|| {
            let size = u32_at(file, line + 8)? as usize;
            let from = u32_at(file, line + 12)? as usize;
            file.get(from..from.checked_add(size)?)
        })();
        // Real icons have a dozen pictures. A list that names the same bytes
        // thousands of times would fill the memory.
        let all: usize = pictures.iter().map(Vec::len).sum();
        // a PNG, or a bitmap, which begins with the size of its header
        let drawn = |p: &[u8]| p.starts_with(b"\x89PNG\r\n\x1a\n") || (matches!(u32_at(p, 0), Some(40 | 108 | 124)) && p.len() > 40);
        let Some(picture) = picture.filter(|p| drawn(p) && all + p.len() <= file.len()) else {
            return Err("the icon file is damaged".into());
        };
        group.extend_from_slice(&file[line..line + 12]);
        group.extend_from_slice(&(i as u16 + 1).to_le_bytes());
        pictures.push(picture.to_vec());
    }
    Ok((group, pictures))
}

// --------------------------------------------------------- name and version

/// One block of the version information: its size, its kind, its key, its
/// value and the blocks in it, each on a multiple of 4 bytes.
fn block(key: &str, value: &[u8], text: bool, inner: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0u8; 6];
    let long = if text { value.len() / 2 } else { value.len() };
    b[2..4].copy_from_slice(&(long as u16).to_le_bytes());
    b[4] = u8::from(text || value.is_empty());
    b.append(&mut wide(key));
    b.resize(up_to(b.len(), 4), 0);
    b.extend_from_slice(value);
    for i in inner {
        b.resize(up_to(b.len(), 4), 0);
        b.extend_from_slice(i);
    }
    let size = b.len() as u16;
    b[..2].copy_from_slice(&size.to_le_bytes());
    b
}

/// UTF-16 with a 0 at the end.
fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn version_block(look: &Look) -> Vec<u8> {
    let [a, b, c, d] = look.version.map(u32::from);
    let (high, low) = (a << 16 | b, c << 16 | d);
    let mut fixed = Vec::new();
    // signature, version of this layout, file and product version, mask and
    // flags, Windows (32-bit API), a program, no kind, no date
    for v in [0xfeef_04bd, 0x0001_0000, high, low, high, low, 0x3f, 0, 0x0004_0004, 1, 0, 0, 0u32] {
        fixed.extend_from_slice(&v.to_le_bytes());
    }
    let made = concat!("Made with Qu ", env!("CARGO_PKG_VERSION"));
    let texts: Vec<Vec<u8>> = [
        ("Comments", made),
        ("FileDescription", look.name),
        ("FileVersion", look.version_text),
        ("OriginalFilename", look.file),
        ("ProductName", look.name),
        ("ProductVersion", look.version_text),
    ]
    .iter()
    .map(|(key, value)| block(key, &wide(value), true, &[]))
    .collect();
    let texts = block("StringFileInfo", &[], true, &[block("040904B0", &[], true, &texts)]);
    let language = block("VarFileInfo", &[], true, &[block("Translation", &[0x09, 0x04, 0xb0, 0x04], false, &[])]);
    block("VS_VERSION_INFO", &fixed, false, &[texts, language])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look<'a>(icon: Option<&'a [u8]>) -> Look<'a> {
        Look { icon, name: "Größe", version: [1, 2, 3, 0], version_text: "1.2.3", file: "a.exe" }
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nabc";
    /// The first bytes of a bitmap and a few of its points.
    const BITMAP: &[u8] = &{
        let mut b = [7u8; 44];
        (b[0], b[1], b[2], b[3]) = (40, 0, 0, 0);
        b
    };

    /// Two pictures of 11 and 44 bytes.
    fn ico() -> Vec<u8> {
        let mut b = vec![0, 0, 1, 0, 2, 0];
        for (size, at) in [(11u32, 38u32), (44, 49)] {
            b.extend_from_slice(&[16, 16, 0, 0, 1, 0, 32, 0]);
            b.extend_from_slice(&size.to_le_bytes());
            b.extend_from_slice(&at.to_le_bytes());
        }
        [&b, PNG, BITMAP].concat()
    }

    #[test]
    fn names_numbers_and_languages_survive_being_written_and_read() {
        let mut tree = Tree::new();
        let kind = |s: &str| Id::Name(s.encode_utf16().collect());
        tree.entry(kind("ZIP")).or_default().entry(kind("A")).or_default().insert(0, (1252, vec![1; 13]));
        tree.entry(Id::Num(24)).or_default().entry(Id::Num(1)).or_default().insert(1033, (0, b"<xml>".to_vec()));
        let two = tree.entry(Id::Num(3)).or_default();
        two.entry(Id::Num(2)).or_default().insert(1031, (0, vec![]));
        two.entry(Id::Num(2)).or_default().insert(1033, (0, vec![7; 8]));
        let bytes = section_bytes(&tree, 0x5000);
        let s = Section { line: 0, name: *b".rsrc\0\0\0", size: bytes.len(), address: 0x5000, raw_size: bytes.len(), raw_at: 0 };
        let pe = Pe { head: 0, dirs: 0, section_step: 4096, file_step: 512, resources: s, behind: None };
        assert_eq!(pe.tree(&bytes), Some(tree));
    }

    #[test]
    fn an_icon_file_is_taken_apart() {
        let (group, pictures) = icon_parts(&ico()).unwrap();
        assert_eq!(pictures, [PNG.to_vec(), BITMAP.to_vec()]);
        assert_eq!(group.len(), 6 + 2 * 14);
        assert_eq!((group[18], group[32]), (1, 2));
        assert!(icon_parts(b"GIF89a").unwrap_err().contains(".ico"));
        let mut cut = ico();
        cut.truncate(80);
        assert!(icon_parts(&cut).unwrap_err().contains("damaged"));
        // the list is right, but what it leads to is no picture
        let mut none = ico();
        none[38] = b'x';
        assert!(icon_parts(&none).unwrap_err().contains("damaged"));
    }

    #[test]
    fn a_program_gets_its_icon_and_name() {
        let exe = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let Some(before) = Pe::read(&exe).and_then(|p| p.tree(&exe)) else {
            // not Windows, or a program without resources: left as it is
            assert_eq!(dress(&exe, &look(None)).unwrap(), None);
            return;
        };
        let new = dress(&exe, &look(Some(&ico()))).unwrap().unwrap();
        let after = Pe::read(&new).unwrap().tree(&new).unwrap();
        assert_eq!(after[&KIND_ICON].len(), 2);
        assert_eq!(after.get(&Id::Num(24)), before.get(&Id::Num(24)), "the manifest stays");
        let version = &after[&KIND_VERSION][&Id::Num(1)][&LANGUAGE].1;
        let name: Vec<u8> = wide("Größe");
        assert!(version.windows(name.len()).any(|w| w == name));
    }

    #[test]
    fn a_file_that_is_no_program_is_left_alone() {
        for b in [&b""[..], b"MZ", b"#!/bin/sh\n", &[0x4d, 0x5a, 0xff, 0xff].repeat(40)] {
            assert!(dress(b, &look(None)).unwrap().is_none());
        }
    }
}
