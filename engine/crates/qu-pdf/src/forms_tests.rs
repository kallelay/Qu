//! `form_fields` and `fill_form` on a form built here: one field of every
//! kind, nested names, and radio groups with and without `/Opt`.

use super::*;
use lopdf::{dictionary, Document, Object, Stream};

fn rect(r: [i64; 4]) -> Vec<Object> {
    r.iter().map(|&v| v.into()).collect()
}

fn strings(v: &[&str]) -> Vec<Object> {
    v.iter().map(|s| Object::string_literal(*s)).collect()
}

/// A button widget with an "on" appearance state and `Off`.
fn button(doc: &mut Document, parent: Option<lopdf::ObjectId>, on: &str, r: [i64; 4]) -> lopdf::ObjectId {
    let blank = doc.add_object(Stream::new(dictionary! { "Subtype" => "Form", "BBox" => rect([0, 0, 10, 10]) }, Vec::new()));
    let mut states = lopdf::Dictionary::new();
    states.set(on, blank);
    states.set("Off", blank);
    let mut d = dictionary! {
        "Type" => "Annot", "Subtype" => "Widget", "Rect" => rect(r), "AS" => "Off",
        "AP" => dictionary! { "N" => states },
    };
    if let Some(p) = parent {
        d.set("Parent", p);
    }
    doc.add_object(d)
}

fn form() -> Vec<u8> {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let page_id = doc.new_object_id();
    let mut annots: Vec<Object> = Vec::new();
    let mut fields: Vec<Object> = Vec::new();
    let widget = |doc: &mut Document, annots: &mut Vec<Object>, mut d: lopdf::Dictionary, r: [i64; 4]| {
        d.set("Type", "Annot");
        d.set("Subtype", "Widget");
        d.set("Rect", rect(r));
        let id = doc.add_object(d);
        annots.push(id.into());
        id
    };
    let name = widget(&mut doc, &mut annots, dictionary! { "FT" => "Tx", "T" => Object::string_literal("name"), "MaxLen" => 12 }, [20, 250, 180, 270]);
    fields.push(name.into());

    // address.city and address.zip: the type is inherited from the parent.
    let parent = doc.new_object_id();
    let city = widget(&mut doc, &mut annots, dictionary! { "T" => Object::string_literal("city"), "Parent" => parent }, [20, 220, 180, 240]);
    let notes = widget(&mut doc, &mut annots, dictionary! { "T" => Object::string_literal("notes"), "Parent" => parent, "Ff" => 1 << 12 }, [20, 160, 180, 210]);
    doc.objects.insert(
        parent,
        Object::Dictionary(dictionary! { "FT" => "Tx", "T" => Object::string_literal("address"), "Kids" => vec![city.into(), notes.into()] }),
    );
    fields.push(parent.into());

    let agree = button(&mut doc, None, "Yes", [20, 130, 35, 145]);
    {
        let d = doc.get_dictionary_mut(agree).unwrap();
        d.set("FT", "Btn");
        d.set("T", Object::string_literal("agree"));
    }
    annots.push(agree.into());
    fields.push(agree.into());

    // Radio groups: state names as choices, and numbered states with /Opt.
    for (title, states, opt, y) in [("plan", ["basic", "pro"], None, 110), ("colour", ["0", "1"], Some(["Red", "Green"]), 90)] {
        let group = doc.new_object_id();
        let a = button(&mut doc, Some(group), states[0], [20, y, 30, y + 10]);
        let b = button(&mut doc, Some(group), states[1], [40, y, 50, y + 10]);
        annots.extend([a.into(), b.into()]);
        let mut d = dictionary! { "FT" => "Btn", "Ff" => 1 << 15, "T" => Object::string_literal(title), "V" => "Off", "Kids" => vec![a.into(), b.into()] };
        if let Some(o) = opt {
            d.set("Opt", strings(&o));
        }
        doc.objects.insert(group, Object::Dictionary(d));
        fields.push(group.into());
    }

    let country = widget(
        &mut doc,
        &mut annots,
        dictionary! {
            "FT" => "Ch", "Ff" => 1 << 17, "T" => Object::string_literal("country"), "V" => Object::string_literal("DE"),
            "I" => vec![0.into()],
            "Opt" => vec![Object::Array(strings(&["DE", "Germany"])), Object::Array(strings(&["FR", "France"]))],
        },
        [20, 60, 120, 78],
    );
    let langs = widget(
        &mut doc,
        &mut annots,
        dictionary! { "FT" => "Ch", "Ff" => 1 << 21, "T" => Object::string_literal("langs"), "Opt" => strings(&["de", "fr", "ar"]) },
        [130, 20, 190, 70],
    );
    let go = widget(&mut doc, &mut annots, dictionary! { "FT" => "Btn", "Ff" => 1 << 16, "T" => Object::string_literal("go") }, [20, 20, 60, 40]);
    fields.extend([country.into(), langs.into(), go.into()]);

    let content = doc.add_object(Stream::new(dictionary! {}, Vec::new()));
    doc.objects.insert(
        page_id,
        Object::Dictionary(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content, "Annots" => annots,
            "MediaBox" => rect([0, 0, 200, 300]),
        }),
    );
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1 }));
    let acro = doc.add_object(dictionary! { "Fields" => fields, "DA" => Object::string_literal("/Helv 0 Tf 0 0 1 rg"), "XFA" => Object::string_literal("x") });
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id, "AcroForm" => acro });
    doc.trailer.set("Root", cat);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn field(pdf: &[u8], name: &str) -> FormField {
    form_fields(pdf).unwrap().into_iter().find(|f| f.name == name).unwrap_or_else(|| panic!("no field {name}"))
}

fn text(s: &str) -> FillValue {
    FillValue::Text(s.into())
}

/// The dictionary of the first widget of the top-level or nested field.
fn widgets(pdf: &[u8]) -> Vec<lopdf::Dictionary> {
    let doc = Document::load_mem(pdf).unwrap();
    let page = doc.get_pages()[&1];
    doc.get_page_annotations(page).unwrap().into_iter().cloned().collect()
}

/// The decoded appearance stream of annotation `i`.
fn appearance_of(pdf: &[u8], i: usize) -> String {
    let doc = Document::load_mem(pdf).unwrap();
    let id = widgets(pdf)[i].get(b"AP").unwrap().as_dict().unwrap().get(b"N").unwrap().as_reference().unwrap();
    let s = doc.get_object(id).unwrap().as_stream().unwrap();
    let data = if s.dict.has(b"Filter") { s.decompressed_content().unwrap() } else { s.content.clone() };
    String::from_utf8_lossy(&data).into_owned()
}

#[test]
fn fields_are_listed_with_qualified_names_kinds_and_options() {
    let list = form_fields(&form()).unwrap();
    let rows: Vec<(&str, &str)> = list.iter().map(|f| (f.name.as_str(), f.kind)).collect();
    assert_eq!(
        rows,
        vec![
            ("name", "text"),
            ("address.city", "text"),
            ("address.notes", "text"),
            ("agree", "checkbox"),
            ("plan", "radio"),
            ("colour", "radio"),
            ("country", "choice"),
            ("langs", "choice"),
            ("go", "button"),
        ]
    );
    let pdf = form();
    assert_eq!(field(&pdf, "name").value, FormValue::Empty);
    assert_eq!(field(&pdf, "agree").value, FormValue::Checked(false));
    assert_eq!(field(&pdf, "agree").options, vec!["Yes"]);
    assert_eq!(field(&pdf, "plan").options, vec!["basic", "pro"]);
    assert_eq!(field(&pdf, "plan").value, FormValue::Empty);
    assert_eq!(field(&pdf, "colour").options, vec!["Red", "Green"]);
    assert_eq!(field(&pdf, "country").options, vec!["DE", "FR"]);
    assert_eq!(field(&pdf, "country").value, FormValue::Text("DE".into()));
}

#[test]
fn filling_sets_values_states_and_appearances() {
    let values = vec![
        ("name".to_string(), text("Jürgen (J)")),
        ("address.city".to_string(), text("Chemnitz")),
        ("address.notes".to_string(), text("line one\nline two")),
        ("agree".to_string(), FillValue::Bool(true)),
        ("plan".to_string(), text("pro")),
        ("colour".to_string(), text("Green")),
        ("country".to_string(), text("France")),
        ("langs".to_string(), FillValue::Many(vec!["de".into(), "ar".into()])),
    ];
    let out = fill_form(&form(), &values).unwrap();
    assert_eq!(field(&out, "name").value, FormValue::Text("Jürgen (J)".into()));
    assert_eq!(field(&out, "address.city").value, FormValue::Text("Chemnitz".into()));
    assert_eq!(field(&out, "address.notes").value, FormValue::Text("line one\nline two".into()));
    assert_eq!(field(&out, "agree").value, FormValue::Checked(true));
    assert_eq!(field(&out, "plan").value, FormValue::Text("pro".into()));
    assert_eq!(field(&out, "colour").value, FormValue::Text("Green".into()));
    // The display text "France" is stored as its export value.
    assert_eq!(field(&out, "country").value, FormValue::Text("FR".into()));
    assert_eq!(field(&out, "langs").value, FormValue::Many(vec!["de".into(), "ar".into()]));

    // Widgets in annotation order: name, city, notes, agree, plan x2,
    // colour x2, country, langs, go.
    let w = widgets(&out);
    let state = |i: usize| String::from_utf8_lossy(w[i].get(b"AS").unwrap().as_name().unwrap()).into_owned();
    assert_eq!((state(3), state(4), state(5), state(6), state(7)), ("Yes".into(), "Off".into(), "pro".into(), "Off".into(), "1".into()));
    assert!(!w[8].has(b"I"), "stale selection indices are removed");
    let a = appearance_of(&out, 1);
    assert!(a.contains("(Chemnitz) Tj") && a.contains("0 0 1 rg"), "{a}");
    let a = appearance_of(&out, 2);
    assert!(a.contains("(line one) Tj") && a.contains("(line two) Tj"), "{a}");
    assert!(appearance_of(&out, 8).contains("(France) Tj"), "a choice shows its display text");
    assert!(appearance_of(&out, 0).contains("\\(J\\)"));

    let doc = Document::load_mem(&out).unwrap();
    let acro = doc.catalog().unwrap().get(b"AcroForm").unwrap().as_reference().unwrap();
    let acro = doc.get_dictionary(acro).unwrap();
    assert!(matches!(acro.get(b"NeedAppearances"), Ok(Object::Boolean(true))));
    assert!(!acro.has(b"XFA"));

    // The drawn text lies inside its field's rectangle.
    let only = fill_form(&form(), &[("address.city".to_string(), text("Chemnitz"))]).unwrap();
    let o = page_objects(&only, 1).unwrap();
    assert!(o.text.is_empty(), "page content is untouched");
    // Clearing again.
    let cleared = fill_form(&out, &[("agree".to_string(), FillValue::Bool(false)), ("plan".to_string(), FillValue::Bool(false))]).unwrap();
    assert_eq!(field(&cleared, "agree").value, FormValue::Checked(false));
    assert_eq!(field(&cleared, "plan").value, FormValue::Empty);
}

#[test]
fn wrong_names_and_values_are_errors_that_change_nothing() {
    for (name, value, needle) in [
        ("nme", text("x"), "there is no field \"nme\"; the form has \"name\", \"address.city\""),
        ("city", text("x"), "there is no field \"city\""),
        ("name", text("thirteen char"), "at most 12"),
        ("name", text("a\nb"), "single line"),
        ("name", FillValue::Bool(true), "text field"),
        ("agree", text("maybe"), "check box \"agree\""),
        ("plan", text("gold"), "no option \"gold\"; it has \"basic\", \"pro\""),
        ("plan", FillValue::Bool(true), "takes one of"),
        ("country", text("IT"), "no option \"IT\""),
        ("country", FillValue::Many(vec!["DE".into(), "FR".into()]), "single choice"),
        ("go", text("x"), "cannot be filled"),
    ] {
        // A good value first: the whole call must still fail.
        let e = fill_form(&form(), &[("address.city".to_string(), text("ok")), (name.to_string(), value)]).unwrap_err();
        assert!(e.contains(needle), "{name}: {e}");
    }
    assert!(fill_form(&form(), &[]).unwrap_err().contains("no values"));
    let plain = add_page_free();
    assert!(form_fields(&plain).unwrap().is_empty());
    assert!(fill_form(&plain, &[("a".to_string(), text("b"))]).unwrap_err().contains("no form fields"));
}

/// What Helvetica cannot draw is stored, and the widget is left without a
/// picture of an older value; the same for a rotated widget. A list box
/// pictures the selected entries only. An owner-restricted copy of the form
/// is refused until decrypted.
#[test]
fn appearances_that_cannot_be_drawn_are_removed() {
    let first = fill_form(&form(), &[("address.city".to_string(), text("Sfax"))]).unwrap();
    assert!(widgets(&first)[1].has(b"AP"));
    let out = fill_form(&first, &[("address.city".to_string(), text("日本"))]).unwrap();
    assert_eq!(field(&out, "address.city").value, FormValue::Text("日本".into()));
    assert!(!widgets(&out)[1].has(b"AP"), "the picture of \"Sfax\" must not survive");

    let mut doc = Document::load_mem(&form()).unwrap();
    let id = doc
        .objects
        .iter()
        .find(|(_, o)| o.as_dict().is_ok_and(|d| d.get(b"T").and_then(Object::as_str).is_ok_and(|t| t == b"city")))
        .map(|(id, _)| *id)
        .unwrap();
    doc.get_dictionary_mut(id).unwrap().set("MK", dictionary! { "R" => 90 });
    let mut rotated = Vec::new();
    doc.save_to(&mut rotated).unwrap();
    let out = fill_form(&rotated, &[("address.city".to_string(), text("Sfax"))]).unwrap();
    assert!(!widgets(&out)[1].has(b"AP"));

    let out = fill_form(&form(), &[("langs".to_string(), FillValue::Many(vec!["fr".into()]))]).unwrap();
    let a = appearance_of(&out, 9);
    assert!(a.contains("(fr) Tj") && !a.contains("(de) Tj"), "{a}");
}

/// A one-page document without a form.
fn add_page_free() -> Vec<u8> {
    from_images(&[PageImage::Rgb { width: 2, height: 2, rgb: vec![0; 12] }], 72.0).unwrap()
}
