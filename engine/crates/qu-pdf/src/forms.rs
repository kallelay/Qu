//! `pdf.form_fields` and `pdf.fill_form` (v0.4.15): AcroForm fields.

use lopdf::{Dictionary, StringFormat};

use super::*;
use crate::content::helvetica_width;
use crate::create::refuse_encrypted;
use crate::edit_text::{fmt_num, win_ansi};
use crate::extras::{deref, dict_of, num_of};

// Field flags (/Ff), ISO 32000 tables 221, 226, 228 and 230.
const MULTILINE: i64 = 1 << 12;
const PASSWORD: i64 = 1 << 13;
const RADIO: i64 = 1 << 15;
const PUSHBUTTON: i64 = 1 << 16;
const EDITABLE: i64 = 1 << 18;
const MULTISELECT: i64 = 1 << 21;
const COMB: i64 = 1 << 24;

/// A field's current value.
#[derive(Debug, Clone, PartialEq)]
pub enum FormValue {
    /// No value set.
    Empty,
    Text(String),
    /// A check box.
    Checked(bool),
    /// A multiple selection.
    Many(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormField {
    /// The fully qualified name (`parent.child`).
    pub name: String,
    /// `text`, `checkbox`, `radio`, `choice`, `button` or `signature`.
    pub kind: &'static str,
    pub value: FormValue,
    /// What a radio group or choice accepts; a check box's "on" names.
    pub options: Vec<String>,
    /// `true` when another SEPARATE field (earlier in this list) has the same
    /// fully qualified name. A viewer treats such fields as one, so typing in
    /// one box fills them all. Widgets of ONE field that share a value are not
    /// duplicates. `pdf.fix_field_names` repairs it.
    pub duplicate: bool,
}

/// What `fill_form` puts into one field.
#[derive(Debug, Clone, PartialEq)]
pub enum FillValue {
    Text(String),
    Bool(bool),
    Many(Vec<String>),
}

/// A terminal field with what it inherits.
pub(crate) struct Field {
    pub(crate) id: ObjectId,
    pub(crate) name: String,
    /// The fully qualified name of the parent chain (`""` at top level), and
    /// the field's own partial name `/T`, if it has one.
    pub(crate) prefix: String,
    pub(crate) leaf: Option<String>,
    kind: &'static str,
    flags: i64,
    value: Option<Object>,
    /// Default appearance string and alignment.
    da: Option<Vec<u8>>,
    align: i64,
    max_len: Option<i64>,
    /// `(export value, displayed text)` of `/Opt`.
    opt: Vec<(String, String)>,
    /// The widget annotations (the field itself when they are merged).
    pub(crate) widgets: Vec<ObjectId>,
}

#[derive(Clone, Default)]
struct Inherited {
    kind: Option<Vec<u8>>,
    flags: Option<i64>,
    value: Option<Object>,
    da: Option<Vec<u8>>,
    align: Option<i64>,
    max_len: Option<i64>,
    opt: Option<Object>,
}

/// A text string object (PDFDocEncoding or UTF-16), or a name.
fn text_of(doc: &Document, o: &Object) -> Option<String> {
    match deref(doc, o) {
        s @ Object::String(..) => lopdf::decode_text_string(s).ok(),
        Object::Name(n) => Some(String::from_utf8_lossy(n).into_owned()),
        Object::Stream(s) => s
            .decompressed_content_with_limit(crate::max_content_bytes())
            .ok()
            .or_else(|| Some(s.content.clone()))
            .and_then(|b| lopdf::decode_text_string(&Object::String(b, StringFormat::Literal)).ok()),
        _ => None,
    }
}

fn walk(doc: &Document, id: ObjectId, prefix: &str, mut up: Inherited, seen: &mut std::collections::BTreeSet<ObjectId>, depth: usize, out: &mut Vec<Field>) {
    if depth > 32 || !seen.insert(id) {
        return;
    }
    let Ok(d) = doc.get_dictionary(id) else { return };
    let get = |key: &[u8]| d.get(key).ok();
    let int = |key: &[u8]| get(key).and_then(|o| deref(doc, o).as_i64().ok());
    if let Some(Ok(k)) = get(b"FT").map(|o| deref(doc, o).as_name()) {
        up.kind = Some(k.to_vec());
    }
    up.flags = int(b"Ff").or(up.flags);
    up.align = int(b"Q").or(up.align);
    up.max_len = int(b"MaxLen").or(up.max_len);
    if let Some(v) = get(b"V") {
        up.value = Some(deref(doc, v).clone());
    }
    if let Some(Ok(s)) = get(b"DA").map(|o| deref(doc, o).as_str()) {
        up.da = Some(s.to_vec());
    }
    if let Some(o) = get(b"Opt") {
        up.opt = Some(deref(doc, o).clone());
    }
    let own = get(b"T").and_then(|o| text_of(doc, o));
    let name = match own.clone() {
        Some(t) if prefix.is_empty() => t,
        Some(t) => format!("{prefix}.{t}"),
        None => prefix.to_string(),
    };
    let kids: Vec<ObjectId> = get(b"Kids")
        .and_then(|o| deref(doc, o).as_array().ok())
        .map(|a| a.iter().filter_map(|k| k.as_reference().ok()).collect())
        .unwrap_or_default();
    // Kids with a name are fields of their own; kids without one are widgets.
    let (fields, widgets): (Vec<ObjectId>, Vec<ObjectId>) =
        kids.into_iter().partition(|&k| doc.get_dictionary(k).is_ok_and(|d| d.has(b"T")));
    if !fields.is_empty() {
        for k in fields {
            walk(doc, k, &name, up.clone(), seen, depth + 1, out);
        }
        return;
    }
    let Some(ft) = up.kind else { return };
    let flags = up.flags.unwrap_or(0);
    let kind = match ft.as_slice() {
        b"Tx" => "text",
        b"Btn" if flags & PUSHBUTTON != 0 => "button",
        b"Btn" if flags & RADIO != 0 => "radio",
        b"Btn" => "checkbox",
        b"Ch" => "choice",
        b"Sig" => "signature",
        _ => return,
    };
    let opt = up
        .opt
        .as_ref()
        .and_then(|o| o.as_array().ok())
        .map(|a| {
            a.iter()
                .filter_map(|e| match deref(doc, e) {
                    Object::Array(pair) if pair.len() == 2 => Some((text_of(doc, &pair[0])?, text_of(doc, &pair[1])?)),
                    other => text_of(doc, other).map(|s| (s.clone(), s)),
                })
                .collect()
        })
        .unwrap_or_default();
    out.push(Field {
        id,
        name,
        prefix: prefix.to_string(),
        leaf: own,
        kind,
        flags,
        value: up.value,
        da: up.da,
        align: up.align.unwrap_or(0),
        max_len: up.max_len,
        opt,
        widgets: if widgets.is_empty() { vec![id] } else { widgets },
    });
}

/// The `/AcroForm` dictionary, if the document has one.
fn acro_form(doc: &Document) -> Option<&Dictionary> {
    doc.catalog().ok()?.get(b"AcroForm").ok().and_then(|o| dict_of(doc, o))
}

pub(crate) fn collect(doc: &Document) -> Vec<Field> {
    let mut out = Vec::new();
    let Some(form) = acro_form(doc) else { return out };
    let Some(top) = form.get(b"Fields").ok().and_then(|o| deref(doc, o).as_array().ok()) else { return out };
    let da = form.get(b"DA").ok().and_then(|o| deref(doc, o).as_str().ok()).map(<[u8]>::to_vec);
    let align = form.get(b"Q").ok().and_then(|o| deref(doc, o).as_i64().ok());
    let mut seen = std::collections::BTreeSet::new();
    for f in top {
        if let Ok(id) = f.as_reference() {
            walk(doc, id, "", Inherited { da: da.clone(), align, ..Default::default() }, &mut seen, 0, &mut out);
        }
    }
    out
}

/// The "on" state names of one button widget.
fn on_states(doc: &Document, widget: ObjectId) -> Vec<String> {
    doc.get_dictionary(widget)
        .ok()
        .and_then(|d| d.get(b"AP").ok())
        .and_then(|o| dict_of(doc, o))
        .and_then(|ap| ap.get(b"N").ok())
        .and_then(|n| match deref(doc, n) {
            Object::Dictionary(states) => Some(
                states.iter().map(|(k, _)| String::from_utf8_lossy(k).into_owned()).filter(|k| k != "Off").collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

/// A radio group's choices as `(name to give, appearance state)`. With
/// `/Opt`, widget `i` stands for the export value `Opt[i]`.
fn radio_choices(doc: &Document, f: &Field) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (i, &w) in f.widgets.iter().enumerate() {
        for state in on_states(doc, w) {
            let name = f.opt.get(i).map_or_else(|| state.clone(), |(export, _)| export.clone());
            if !out.contains(&(name.clone(), state.clone())) {
                out.push((name, state));
            }
        }
    }
    out
}

fn dedup(mut v: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    v.retain(|s| seen.insert(s.clone()));
    v
}

fn describe(doc: &Document, f: &Field) -> FormField {
    let options = match f.kind {
        "checkbox" => dedup(f.widgets.iter().flat_map(|&w| on_states(doc, w)).collect()),
        "radio" => dedup(radio_choices(doc, f).into_iter().map(|c| c.0).collect()),
        "choice" => f.opt.iter().map(|o| o.0.clone()).collect(),
        _ => Vec::new(),
    };
    let text = f.value.as_ref().and_then(|v| text_of(doc, v));
    let value = match f.kind {
        "checkbox" => FormValue::Checked(text.is_some_and(|t| t != "Off")),
        "radio" => match text.filter(|t| t != "Off") {
            Some(state) => FormValue::Text(
                radio_choices(doc, f).into_iter().find(|c| c.1 == state).map_or(state, |c| c.0),
            ),
            None => FormValue::Empty,
        },
        "button" | "signature" => FormValue::Empty,
        _ => match &f.value {
            Some(Object::Array(a)) => FormValue::Many(a.iter().filter_map(|v| text_of(doc, v)).collect()),
            _ => text.map_or(FormValue::Empty, FormValue::Text),
        },
    };
    FormField { name: f.name.clone(), kind: f.kind, value, options, duplicate: false }
}

/// The fillable fields of a PDF form, in the document's order. Empty for a
/// document without a form.
pub fn form_fields(bytes: &[u8]) -> Result<Vec<FormField>, String> {
    let doc = load(bytes)?;
    let mut seen = std::collections::BTreeSet::new();
    Ok(collect(&doc)
        .iter()
        .map(|f| {
            let mut d = describe(&doc, f);
            d.duplicate = !f.name.is_empty() && !seen.insert(f.name.clone());
            d
        })
        .collect())
}

fn text_object(s: &str) -> Object {
    Object::String(encode_pdf_text(s), StringFormat::Literal)
}

/// What filling one field changes.
struct Change {
    value: Object,
    /// Appearance state per widget (buttons).
    states: Vec<(ObjectId, String)>,
    /// Lines to draw in each widget (text and choice).
    lines: Option<Vec<String>>,
}

fn listed(names: &[String]) -> String {
    if names.is_empty() {
        return "(none)".into();
    }
    names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ")
}

fn plan(doc: &Document, f: &Field, given: &FillValue) -> Result<Change, String> {
    let name = &f.name;
    let name_obj = |s: &str| Object::Name(s.as_bytes().to_vec());
    match (f.kind, given) {
        ("text", FillValue::Text(s)) => {
            if let Some(max) = f.max_len.filter(|&m| m >= 0) {
                if s.chars().count() as i64 > max {
                    return Err(format!("field \"{name}\" holds at most {max} characters, got {}", s.chars().count()));
                }
            }
            let shown = if f.flags & PASSWORD != 0 { "*".repeat(s.chars().count()) } else { s.clone() };
            let lines = if f.flags & MULTILINE != 0 {
                shown.replace("\r\n", "\n").split(['\n', '\r']).map(str::to_string).collect()
            } else if s.contains(['\n', '\r']) {
                return Err(format!("field \"{name}\" is a single line; the value has a line break"));
            } else {
                vec![shown]
            };
            Ok(Change { value: text_object(s), states: Vec::new(), lines: Some(lines) })
        }
        ("checkbox", given) => {
            let on: Vec<String> = dedup(f.widgets.iter().flat_map(|&w| on_states(doc, w)).collect());
            let first = on.first().cloned().unwrap_or_else(|| "Yes".to_string());
            let chosen = match given {
                FillValue::Bool(true) => Some(first),
                FillValue::Bool(false) => None,
                FillValue::Text(s) if s == "Off" => None,
                FillValue::Text(s) if on.contains(s) || *s == first => Some(s.clone()),
                _ => return Err(format!("check box \"{name}\" takes true, false or one of {}", listed(&on))),
            };
            let states = f
                .widgets
                .iter()
                .map(|&w| {
                    let own = on_states(doc, w);
                    let state = match &chosen {
                        Some(c) if own.is_empty() || own.contains(c) => c.clone(),
                        // A second widget may call its "on" state differently.
                        Some(_) if matches!(given, FillValue::Bool(true)) => own[0].clone(),
                        _ => "Off".to_string(),
                    };
                    (w, state)
                })
                .collect();
            Ok(Change { value: name_obj(chosen.as_deref().unwrap_or("Off")), states, lines: None })
        }
        ("radio", given) => {
            let choices = radio_choices(doc, f);
            let names = dedup(choices.iter().map(|c| c.0.clone()).collect());
            let state = match given {
                FillValue::Bool(false) => None,
                FillValue::Text(s) if s == "Off" && !names.contains(s) => None,
                FillValue::Text(s) => match choices.iter().find(|c| &c.0 == s).or_else(|| choices.iter().find(|c| &c.1 == s)) {
                    Some(c) => Some(c.1.clone()),
                    None => return Err(format!("radio group \"{name}\" has no option \"{s}\"; it has {}", listed(&names))),
                },
                _ => return Err(format!("radio group \"{name}\" takes one of {} (or false to clear it)", listed(&names))),
            };
            let states = f
                .widgets
                .iter()
                .map(|&w| {
                    let s = state.as_ref().filter(|s| on_states(doc, w).contains(s));
                    (w, s.cloned().unwrap_or_else(|| "Off".to_string()))
                })
                .collect();
            Ok(Change { value: name_obj(state.as_deref().unwrap_or("Off")), states, lines: None })
        }
        ("choice", given) => {
            let wanted: Vec<String> = match given {
                FillValue::Text(s) => vec![s.clone()],
                FillValue::Many(v) => {
                    if f.flags & MULTISELECT == 0 && v.len() > 1 {
                        return Err(format!("field \"{name}\" takes a single choice"));
                    }
                    v.clone()
                }
                FillValue::Bool(_) => return Err(format!("field \"{name}\" is a choice: give one of its options as text")),
            };
            let mut export = Vec::new();
            let mut shown = Vec::new();
            for w in wanted {
                match f.opt.iter().find(|o| o.0 == w).or_else(|| f.opt.iter().find(|o| o.1 == w)) {
                    Some((x, d)) => {
                        export.push(x.clone());
                        shown.push(d.clone());
                    }
                    None if f.flags & EDITABLE != 0 => {
                        export.push(w.clone());
                        shown.push(w);
                    }
                    None => {
                        let names: Vec<String> = f.opt.iter().map(|o| o.0.clone()).collect();
                        return Err(format!("field \"{name}\" has no option \"{w}\"; it has {}", listed(&names)));
                    }
                }
            }
            let value = if export.len() == 1 {
                text_object(&export[0])
            } else {
                Object::Array(export.iter().map(|s| text_object(s)).collect())
            };
            Ok(Change { value, states: Vec::new(), lines: Some(shown) })
        }
        ("text", _) => Err(format!("field \"{name}\" is a text field: give it text or a number")),
        (kind, _) => Err(format!("field \"{name}\" is a {kind}, which cannot be filled")),
    }
}

// ------------------------------------------------------------ appearances

/// Font size and colour operator of a default appearance string.
fn parse_da(da: &[u8]) -> (f64, String) {
    let text = String::from_utf8_lossy(da);
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut size = 0.0;
    let mut color = "0 g".to_string();
    for (i, w) in words.iter().enumerate() {
        let take = match *w {
            "Tf" if i >= 1 => {
                size = words[i - 1].parse().unwrap_or(0.0);
                continue;
            }
            "g" => 1,
            "rg" => 3,
            "k" => 4,
            _ => continue,
        };
        if i >= take && words[i - take..i].iter().all(|n| n.parse::<f64>().is_ok()) {
            color = words[i - take..=i].join(" ");
        }
    }
    (size, color)
}

/// A `/MK` colour array as a fill (or stroke) operator.
fn mk_color(doc: &Document, mk: &Dictionary, key: &[u8], stroke: bool) -> Option<String> {
    let a = deref(doc, mk.get(key).ok()?).as_array().ok()?;
    let v: Vec<String> = a.iter().filter_map(num_of).map(fmt_num).collect();
    let op = match (v.len(), stroke) {
        (1, false) => "g",
        (1, true) => "G",
        (3, false) => "rg",
        (3, true) => "RG",
        (4, false) => "k",
        (4, true) => "K",
        _ => return None,
    };
    Some(format!("{} {op}", v.join(" ")))
}

/// A Form XObject showing `lines` in a widget's rectangle, in Helvetica.
/// `None` when it cannot be drawn here (characters outside WinAnsi, a
/// rotated widget, no area): the viewer then has to build it.
fn appearance(doc: &Document, widget: &Dictionary, f: &Field, lines: &[String], font: ObjectId) -> Option<Stream> {
    let rect: Vec<f64> = deref(doc, widget.get(b"Rect").ok()?).as_array().ok()?.iter().filter_map(|o| num_of(deref(doc, o))).collect();
    if rect.len() != 4 {
        return None;
    }
    let (w, h) = ((rect[2] - rect[0]).abs(), (rect[3] - rect[1]).abs());
    if !(w > 2.0 && h > 2.0) {
        return None;
    }
    let mk = widget.get(b"MK").ok().and_then(|o| dict_of(doc, o));
    if mk.and_then(|m| m.get(b"R").ok()).and_then(|o| deref(doc, o).as_i64().ok()).is_some_and(|r| r % 360 != 0) {
        return None;
    }
    let mut encoded: Vec<Vec<u8>> = Vec::with_capacity(lines.len());
    for l in lines {
        encoded.push(l.chars().map(|c| win_ansi(c).filter(|_| !c.is_control())).collect::<Option<Vec<u8>>>()?);
    }
    let width_of = |t: &[u8]| t.iter().map(|&b| helvetica_width(b) / 1000.0).sum::<f64>();
    let da = widget.get(b"DA").ok().and_then(|o| deref(doc, o).as_str().ok()).map(<[u8]>::to_vec).or_else(|| f.da.clone());
    let (mut size, color) = parse_da(da.as_deref().unwrap_or(b""));
    let multiline = f.flags & MULTILINE != 0 || lines.len() > 1;
    let comb = f.flags & COMB != 0 && f.flags & (MULTILINE | PASSWORD) == 0 && f.max_len.is_some_and(|m| m > 0);
    if !(size > 0.0) {
        // Size 0 means "fit".
        size = if multiline { 12f64.min((h - 4.0) / (1.15 * lines.len().max(1) as f64)) } else { 12f64.min((h - 2.0) * 0.75) };
        if !comb {
            let widest = encoded.iter().map(|t| width_of(t)).fold(0.0, f64::max);
            if widest > 0.0 {
                size = size.min((w - 4.0) / widest);
            }
        }
        size = size.max(4.0);
    }
    let mut body = String::new();
    if let Some(bg) = mk.and_then(|m| mk_color(doc, m, b"BG", false)) {
        body += &format!("q {bg} 0 0 {} {} re f Q\n", fmt_num(w), fmt_num(h));
    }
    if let Some(bc) = mk.and_then(|m| mk_color(doc, m, b"BC", true)) {
        body += &format!("q {bc} 1 w 0.5 0.5 {} {} re S Q\n", fmt_num(w - 1.0), fmt_num(h - 1.0));
    }
    let mut body = body.into_bytes();
    body.extend_from_slice(
        format!("/Tx BMC\nq\n1 1 {} {} re W n\nBT\n/Helv {} Tf\n{color}\n", fmt_num(w - 2.0), fmt_num(h - 2.0), fmt_num(size)).as_bytes(),
    );
    let mut put = |x: f64, y: f64, text: &[u8]| {
        body.extend_from_slice(format!("1 0 0 1 {} {} Tm\n(", fmt_num(x), fmt_num(y)).as_bytes());
        for &b in text {
            if matches!(b, b'(' | b')' | b'\\') {
                body.push(b'\\');
            }
            body.push(b);
        }
        body.extend_from_slice(b") Tj\n");
    };
    // Baseline that centres capitals vertically.
    let middle = (h - 0.718 * size) / 2.0;
    if comb {
        let cell = w / f.max_len.unwrap_or(1) as f64;
        for (i, &b) in encoded.first().map(Vec::as_slice).unwrap_or_default().iter().enumerate() {
            put(cell * i as f64 + (cell - width_of(&[b]) * size) / 2.0, middle, &[b]);
        }
    } else {
        for (i, t) in encoded.iter().enumerate() {
            let x = match f.align {
                1 => (w - width_of(t) * size) / 2.0,
                2 => w - 2.0 - width_of(t) * size,
                _ => 2.0,
            };
            let y = if multiline { h - 2.0 - 0.8 * size - 1.15 * size * i as f64 } else { middle };
            put(x, y, t);
        }
    }
    body.extend_from_slice(b"ET\nQ\nEMC\n");
    Some(Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), Object::Real(w as f32), Object::Real(h as f32)],
            "Resources" => dictionary! { "Font" => dictionary! { "Helv" => font } },
        },
        body,
    ))
}

/// A copy of the form with the given fields set, by fully qualified name.
/// Every name and value is checked before anything is changed. Text and
/// choice widgets get a new Helvetica appearance, and `/NeedAppearances` is
/// set so that a viewer may redraw them with the form's own font.
///
/// A name shared by several SEPARATE fields is refused (a viewer would fill
/// them all at once, usually by mistake): use `fix_field_names`, or
/// `fill_form_opts` with `all` to fill every field of that name.
pub fn fill_form(bytes: &[u8], values: &[(String, FillValue)]) -> Result<Vec<u8>, String> {
    fill_form_opts(bytes, values, false)
}

/// `fill_form`, where `all` fills every field of a shared name.
pub fn fill_form_opts(bytes: &[u8], values: &[(String, FillValue)], all: bool) -> Result<Vec<u8>, String> {
    const WHO: &str = "fill_form";
    if values.is_empty() {
        return Err(format!("{WHO}: no values given"));
    }
    let mut doc = load(bytes)?;
    refuse_encrypted(&doc, WHO)?;
    let fields = collect(&doc);
    if fields.is_empty() {
        return Err(format!("{WHO}: this PDF has no form fields"));
    }
    let mut changes = Vec::new();
    for (name, given) in values {
        // A name shared by several field objects is one field to a viewer.
        let matching: Vec<&Field> = fields.iter().filter(|f| &f.name == name).collect();
        if matching.is_empty() {
            let names = dedup(fields.iter().map(|f| f.name.clone()).collect());
            return Err(format!("{WHO}: there is no field \"{name}\"; the form has {}", listed(&names)));
        }
        if matching.len() > 1 && !all {
            return Err(format!(
                "{WHO}: \"{name}\" is the name of {} separate fields, which a viewer fills together; give them unique names with pdf.fix_field_names(src), or pass all=true to fill all {} of them",
                matching.len(),
                matching.len()
            ));
        }
        for f in matching {
            changes.push((f, plan(&doc, f, given).map_err(|e| format!("{WHO}: {e}"))?));
        }
    }
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding",
    });
    for (f, change) in changes {
        {
            let d = doc.get_dictionary_mut(f.id).map_err(|e| e.to_string())?;
            d.set("V", change.value);
            if f.kind == "choice" {
                // The selected indices would contradict the new value.
                d.remove(b"I");
            }
        }
        for (widget, state) in change.states {
            let d = doc.get_dictionary_mut(widget).map_err(|e| e.to_string())?;
            d.set("AS", Object::Name(state.into_bytes()));
        }
        if let Some(lines) = change.lines {
            for &widget in &f.widgets {
                let drawn = doc.get_dictionary(widget).ok().and_then(|d| appearance(&doc, d, f, &lines, font));
                let stream = drawn.map(|s| doc.add_object(s));
                let d = doc.get_dictionary_mut(widget).map_err(|e| e.to_string())?;
                match stream {
                    Some(id) => d.set("AP", dictionary! { "N" => id }),
                    // A stale picture of the old value is worse than none.
                    None => {
                        d.remove(b"AP");
                    }
                }
            }
        }
    }
    // Tell viewers to redraw; drop an XFA packet, which would otherwise be
    // shown in place of the values just set.
    let root = doc.trailer.get(b"Root").and_then(Object::as_reference).map_err(|e| e.to_string())?;
    let form_ref = doc.get_dictionary(root).ok().and_then(|c| c.get(b"AcroForm").ok()).and_then(|o| o.as_reference().ok());
    let form = match form_ref {
        Some(id) => doc.get_dictionary_mut(id).map_err(|e| e.to_string())?,
        None => doc
            .get_dictionary_mut(root)
            .and_then(|c| c.get_mut(b"AcroForm"))
            .and_then(Object::as_dict_mut)
            .map_err(|e| e.to_string())?,
    };
    form.set("NeedAppearances", Object::Boolean(true));
    form.remove(b"XFA");
    save(&mut doc)
}
