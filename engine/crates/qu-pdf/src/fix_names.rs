//! `pdf.fix_field_names` (v0.4.16): give separate form fields that share one
//! fully qualified name unique names.
//!
//! Several fields with one name are ONE field to a viewer (typing in one box
//! fills them all). LaTeX/hyperref makes this when the same `name=` is given
//! to different `\TextField`s. The repair renames the field's own partial name
//! `/T`; nothing else is touched, so values, appearances, `/NeedAppearances`
//! and the hierarchy stay as they were.

use std::collections::{BTreeMap, BTreeSet};

use lopdf::Dictionary;

use super::*;
use crate::create::refuse_encrypted;
use crate::extras::{deref, num_of};
use crate::forms::{collect, Field};

/// Where the new names come from.
#[derive(Debug, Clone, PartialEq)]
pub enum NameSource {
    /// Every duplicate gets a suffix: `GivenName`, `GivenName_2`, ...
    Suffix,
    /// A new own name for every field, in reading order.
    Given(Vec<String>),
    /// Each field is named from the text line above (or to the left of) its box.
    FromLabels,
}

const WHO: &str = "fix_field_names";

/// A widget's page number (1-based) and normalised `/Rect`.
type Place = (u32, [f64; 4]);

fn places(doc: &Document, fields: &[Field]) -> Vec<Option<Place>> {
    let mut page_of: BTreeMap<ObjectId, u32> = BTreeMap::new();
    for (&n, &pid) in &doc.get_pages() {
        let annots = doc.get_dictionary(pid).ok().and_then(|d| d.get(b"Annots").ok()).and_then(|o| deref(doc, o).as_array().ok());
        for a in annots.into_iter().flatten() {
            if let Ok(id) = a.as_reference() {
                page_of.entry(id).or_insert(n);
            }
        }
    }
    fields
        .iter()
        .map(|f| {
            let w = *f.widgets.first()?;
            let d: &Dictionary = doc.get_dictionary(w).ok()?;
            let r: Vec<f64> = deref(doc, d.get(b"Rect").ok()?).as_array().ok()?.iter().filter_map(|o| num_of(deref(doc, o))).collect();
            if r.len() != 4 {
                return None;
            }
            let page = page_of.get(&w).copied().or_else(|| {
                let p = d.get(b"P").ok()?.as_reference().ok()?;
                doc.get_pages().into_iter().find(|(_, id)| *id == p).map(|(n, _)| n)
            });
            Some((page.unwrap_or(0), [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])]))
        })
        .collect()
}

/// Indices of `fields` in reading order: by page, then top to bottom, then
/// left to right. Boxes that overlap a row's first box vertically are one row.
/// Fields without a box come last, in document order.
fn reading_order(places: &[Option<Place>]) -> Vec<usize> {
    let mut placed: Vec<usize> = (0..places.len()).filter(|&i| places[i].is_some()).collect();
    let at = |i: usize| places[i].unwrap();
    placed.sort_by(|&a, &b| {
        let (pa, ra) = at(a);
        let (pb, rb) = at(b);
        pa.cmp(&pb).then(rb[3].total_cmp(&ra[3])).then(ra[0].total_cmp(&rb[0])).then(a.cmp(&b))
    });
    let mut out = Vec::with_capacity(places.len());
    let mut k = 0;
    while k < placed.len() {
        let (page, anchor) = at(placed[k]);
        let mut row = vec![placed[k]];
        k += 1;
        while k < placed.len() {
            let (p, r) = at(placed[k]);
            let centre = (r[1] + r[3]) / 2.0;
            if p == page && centre >= anchor[1] && centre <= anchor[3] {
                row.push(placed[k]);
                k += 1;
            } else {
                break;
            }
        }
        row.sort_by(|&a, &b| at(a).1[0].total_cmp(&at(b).1[0]).then(a.cmp(&b)));
        out.extend(row);
    }
    out.extend((0..places.len()).filter(|&i| places[i].is_none()));
    out
}

fn join(prefix: &str, leaf: &str) -> String {
    if prefix.is_empty() {
        leaf.to_string()
    } else {
        format!("{prefix}.{leaf}")
    }
}

/// Every group name above a terminal field: `a.b.c` makes `a` and `a.b`.
fn ancestors(name: &str, into: &mut BTreeSet<String>) {
    let mut at = 0;
    while let Some(i) = name[at..].find('.') {
        into.insert(name[..at + i].to_string());
        at += i + 1;
    }
}

// ------------------------------------------------------------------ labels

/// A label as a field name: letters and digits, each word capitalised
/// (`Your PIN * :` -> `YourPIN`). Apostrophes vanish without splitting the word.
pub(crate) fn camel_case(label: &str) -> String {
    let mut out = String::new();
    let mut new_word = true;
    for c in label.chars() {
        if matches!(c, '\'' | '\u{2019}' | '\u{2018}' | '`' | '\u{FFFD}') {
            continue;
        }
        if c.is_alphanumeric() {
            if new_word {
                out.extend(c.to_uppercase());
            } else {
                out.push(c);
            }
            new_word = false;
        } else {
            new_word = true;
        }
    }
    out
}

/// The text near a box, as `(distance, text)`: the nearest text line directly
/// above, or to the left of it in the same row, whichever is closer (above
/// wins a tie).
fn label_for(texts: &[crate::TextObject], r: [f64; 4]) -> Option<String> {
    let runs: Vec<&crate::TextObject> =
        texts.iter().filter(|t| t.visible && !t.text.trim().is_empty() && t.bbox.iter().all(|v| v.is_finite())).collect();
    let height = |t: &crate::TextObject| (t.bbox[3] - t.bbox[1]).max(t.size);

    // Above: the bottom edge of the text is at (or above) the top of the box,
    // within three lines, over the box's horizontal extent.
    let above: Vec<&&crate::TextObject> = runs
        .iter()
        .filter(|t| {
            let gap = t.bbox[1] - r[3];
            gap >= -2.0 && gap <= 3.0 * height(t) + 4.0 && t.bbox[2] > r[0] - 2.0 && t.bbox[0] < r[2]
        })
        .collect();
    let best_above = above.iter().min_by(|a, b| (a.bbox[1] - r[3]).total_cmp(&(b.bbox[1] - r[3])));
    let above_line = best_above.map(|best| {
        let mut line: Vec<&crate::TextObject> =
            above.iter().filter(|t| (t.bbox[1] - best.bbox[1]).abs() < 0.6 * height(best)).map(|t| **t).collect();
        line.sort_by(|a, b| a.bbox[0].total_cmp(&b.bbox[0]));
        (best.bbox[1] - r[3], line)
    });

    // Left: overlapping the box vertically, ending before it starts.
    let left: Vec<&&crate::TextObject> = runs
        .iter()
        .filter(|t| t.bbox[2] <= r[0] + 2.0 && t.bbox[3] > r[1] && t.bbox[1] < r[3] && r[0] - t.bbox[2] <= 200.0)
        .collect();
    let left_line = left.iter().max_by(|a, b| a.bbox[2].total_cmp(&b.bbox[2])).map(|nearest| {
        let mut line = vec![**nearest];
        let mut edge = nearest.bbox[0];
        let mut rest: Vec<&crate::TextObject> = left.iter().map(|t| **t).filter(|t| !std::ptr::eq(*t, **nearest)).collect();
        rest.sort_by(|a, b| b.bbox[2].total_cmp(&a.bbox[2]));
        for t in rest {
            if edge - t.bbox[2] < height(t) {
                edge = edge.min(t.bbox[0]);
                line.push(t);
            }
        }
        line.sort_by(|a, b| a.bbox[0].total_cmp(&b.bbox[0]));
        ((r[0] - nearest.bbox[2]).max(0.0), line)
    });

    let chosen = match (above_line, left_line) {
        (Some(a), Some(l)) => Some(if l.0 < a.0 { l } else { a }),
        (a, l) => a.or(l),
    }?;
    let mut text = String::new();
    let mut last_edge: Option<f64> = None;
    for t in &chosen.1 {
        if last_edge.is_some_and(|e| t.bbox[0] - e > 0.15 * t.size) && !text.ends_with(' ') {
            text.push(' ');
        }
        text.push_str(&t.text);
        last_edge = Some(t.bbox[2]);
    }
    Some(text)
}

/// `label` with the word spaces of the text line that has the same letters.
fn respace(label: &str, lines: &[String]) -> String {
    let bare = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let key = bare(label);
    lines.iter().find(|l| bare(l) == key).cloned().unwrap_or_else(|| label.to_string())
}

// ------------------------------------------------------------------- main

/// A copy of the form in which every field has a unique fully qualified name.
/// See `NameSource`. A form that needs no change is returned as it was when
/// `source` is `Suffix`.
pub fn fix_field_names(bytes: &[u8], source: &NameSource) -> Result<Vec<u8>, String> {
    let mut doc = load(bytes)?;
    refuse_encrypted(&doc, WHO)?;
    let all = collect(&doc);
    // Only a field with a name of its own can be renamed.
    let idx: Vec<usize> = (0..all.len()).filter(|&i| all[i].leaf.as_deref().is_some_and(|l| !l.is_empty())).collect();
    let fields: Vec<&Field> = idx.iter().map(|&i| &all[i]).collect();
    let pl = places(&doc, &all);
    let place_of: Vec<Option<Place>> = idx.iter().map(|&i| pl[i]).collect();
    let order = reading_order(&place_of);

    let mut group_names = BTreeSet::new();
    for f in &all {
        ancestors(&f.name, &mut group_names);
    }
    let old_names: BTreeSet<String> = all.iter().map(|f| f.name.clone()).collect();

    // New own names, by position in `fields`.
    let mut renamed: Vec<Option<String>> = vec![None; fields.len()];
    match source {
        NameSource::Suffix => {
            let mut used: BTreeSet<String> = old_names.union(&group_names).cloned().collect();
            let mut kept: BTreeSet<&str> = BTreeSet::new();
            for &i in &order {
                let f = fields[i];
                if kept.insert(f.name.as_str()) {
                    continue;
                }
                let leaf = f.leaf.as_deref().unwrap_or_default();
                let mut n = 2;
                loop {
                    let cand = format!("{leaf}_{n}");
                    if used.insert(join(&f.prefix, &cand)) {
                        renamed[i] = Some(cand);
                        break;
                    }
                    n += 1;
                }
            }
            if renamed.iter().all(Option::is_none) {
                return Ok(bytes.to_vec());
            }
        }
        NameSource::Given(names) => {
            if names.len() != fields.len() {
                let listing: Vec<String> = order.iter().map(|&i| format!("\"{}\"", fields[i].name)).collect();
                return Err(format!(
                    "{WHO}: names= has {} names but the form has {} fields; give one new name per field, in reading order (top to bottom, then left to right): {}",
                    names.len(),
                    fields.len(),
                    listing.join(", ")
                ));
            }
            for (k, &i) in order.iter().enumerate() {
                renamed[i] = Some(valid_name(&names[k]).map_err(|why| format!("{WHO}: names= entry {} (for field \"{}\"): {why}", k + 1, fields[i].name))?);
            }
        }
        NameSource::FromLabels => {
            // Text runs per page, and the same page's text lines: `pdf.objects`
            // loses the word spaces that a PDF stores as kerning, the lines
            // (`pdf.extract_text(lines=true)`) keep them.
            let mut cache: BTreeMap<u32, (Vec<crate::TextObject>, Vec<String>)> = BTreeMap::new();
            for &i in &order {
                let f = fields[i];
                let Some((page, rect)) = place_of[i] else {
                    return Err(format!("{WHO}: field \"{}\" has no box on a page, so it has no label to read", f.name));
                };
                if !cache.contains_key(&page) {
                    let o = page_objects(bytes, page).map_err(|e| format!("{WHO}: page {page}: {e}"))?;
                    let lines = page_lines(bytes, Some(&[page])).map(|v| v.into_iter().map(|l| l.text).collect()).unwrap_or_default();
                    cache.insert(page, (o.text, lines));
                }
                let (runs, lines) = &cache[&page];
                let label = label_for(runs, rect).map(|l| camel_case(&respace(&l, lines))).filter(|l| !l.is_empty());
                let Some(label) = label else {
                    return Err(format!(
                        "{WHO}: found no label for field \"{}\" (page {page}, box {:.0},{:.0} to {:.0},{:.0}): there is no text line directly above it or to its left; use names= for this form",
                        f.name, rect[0], rect[1], rect[2], rect[3]
                    ));
                };
                renamed[i] = Some(label);
            }
        }
    }

    // The result must have one field per name, and no field named like a group.
    let mut finals: BTreeMap<String, &str> = BTreeMap::new();
    for (i, f) in fields.iter().enumerate() {
        let leaf = renamed[i].as_deref().or(f.leaf.as_deref()).unwrap_or_default();
        let full = join(&f.prefix, leaf);
        if renamed[i].is_some() && group_names.contains(&full) {
            return Err(format!("{WHO}: the name \"{full}\" is also the name of a group of fields"));
        }
        if let Some(other) = finals.insert(full.clone(), f.name.as_str()) {
            let from = if matches!(source, NameSource::FromLabels) { "labels give" } else { "names give" };
            return Err(format!(
                "{WHO}: the {from} the name \"{full}\" to more than one field (\"{other}\" and \"{}\"); nothing was changed{}",
                f.name,
                if matches!(source, NameSource::FromLabels) { ". Use names= to choose them yourself" } else { "" }
            ));
        }
    }
    for (i, f) in fields.iter().enumerate() {
        if let Some(leaf) = &renamed[i] {
            let d = doc.get_dictionary_mut(f.id).map_err(|e| e.to_string())?;
            d.set("T", Object::String(encode_pdf_text(leaf), lopdf::StringFormat::Literal));
        }
    }
    save(&mut doc)
}

/// A new own name: not empty, no dots (they separate the levels of the
/// hierarchy), no control characters.
fn valid_name(s: &str) -> Result<String, String> {
    if s.trim().is_empty() {
        return Err("the name is empty".into());
    }
    if s.contains('.') {
        return Err(format!("\"{s}\" contains a dot, which separates the levels of a field's name"));
    }
    if s.chars().any(char::is_control) {
        return Err(format!("\"{s}\" contains a control character"));
    }
    Ok(s.to_string())
}
