//! `form_fields(..).duplicate`, `fix_field_names` and `fill_form`'s refusal of a
//! shared name, on forms built here. The main one has the shape of a real
//! LaTeX/hyperref form: five top-level text fields that are their own
//! widgets, named `SurName`, `GivenName`, `GivenName`, `GivenName`, `GivenName`.

use super::*;
use lopdf::{dictionary, Document, Object, ObjectId, Stream};

fn rect(r: [f64; 4]) -> Vec<Object> {
    r.iter().map(|&v| Object::Real(v as f32)).collect()
}

fn t(s: &str) -> Object {
    Object::string_literal(s)
}

/// One page with the given labels `(x, y, text)` and the form's fields.
fn assemble(mut doc: Document, pages_id: ObjectId, page_id: ObjectId, annots: Vec<Object>, fields: Vec<Object>, labels: &[(f64, f64, &str)]) -> Vec<u8> {
    let mut content = String::new();
    for (x, y, text) in labels {
        // A label starting with `[` is a TJ array: words separated by kerning
        // only, as TeX writes them, with no space character in the string.
        if text.starts_with('[') {
            content += &format!("BT /F1 10.9 Tf {x} {y} Td {text} TJ ET\n");
        } else {
            content += &format!("BT /F1 10.9 Tf {x} {y} Td ({text}) Tj ET\n");
        }
    }
    let content = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
    doc.objects.insert(
        page_id,
        Object::Dictionary(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content, "Annots" => annots,
            "MediaBox" => rect([0.0, 0.0, 612.0, 792.0]),
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        }),
    );
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1 }));
    let acro = doc.add_object(dictionary! {
        "Fields" => fields, "DA" => t("/Helv 0 Tf 0 g"), "NeedAppearances" => true,
    });
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id, "AcroForm" => acro });
    doc.trailer.set("Root", cat);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

/// A merged field/widget.
fn text_field(doc: &mut Document, name: &str, r: [f64; 4], extra: lopdf::Dictionary) -> ObjectId {
    let mut d = dictionary! { "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "T" => t(name), "Rect" => rect(r) };
    for (k, v) in extra {
        d.set(k, v);
    }
    doc.add_object(d)
}

const LABELS: [(f64, f64, &str); 10] = [
    (40.8, 626.9, "Your PIN * :"),
    (40.8, 595.8, "The PIN you use to connect"),
    (40.8, 549.5, "Paper ID * :"),
    (40.8, 518.5, "This is the number assigned to your submission"),
    (40.8, 472.2, "Presentation mode * :"),
    (40.8, 441.1, "Please answer by Face-To-face or Virtual"),
    (40.8, 394.8, "Presenter's PIN * :"),
    (40.8, 363.7, "The PIN of the participant"),
    (40.8, 317.5, "Your status * :"),
    (40.8, 290.4, "choose between Academic or Student"),
];
const BOXES: [[f64; 4]; 5] = [
    [39.8, 612.4, 211.8, 625.3],
    [39.8, 535.0, 211.8, 547.9],
    [39.8, 457.6, 211.8, 470.5],
    [39.8, 380.3, 211.8, 393.2],
    [39.8, 302.9, 211.8, 315.8],
];

/// The exact shape of the reported form. `order` picks the order of the
/// `/Fields` array (indices into the five boxes, top to bottom).
fn latex_shape_in(order: &[usize]) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    let names = ["SurName", "GivenName", "GivenName", "GivenName", "GivenName"];
    let ids: Vec<ObjectId> = (0..5).map(|i| text_field(&mut doc, names[i], BOXES[i], dictionary! {})).collect();
    let refs: Vec<Object> = order.iter().map(|&i| ids[i].into()).collect();
    assemble(doc, pages_id, page_id, refs.clone(), refs, &LABELS)
}

fn latex_shape() -> Vec<u8> {
    latex_shape_in(&[0, 1, 2, 3, 4])
}

fn names(pdf: &[u8]) -> Vec<String> {
    form_fields(pdf).unwrap().into_iter().map(|f| f.name).collect()
}

fn dups(pdf: &[u8]) -> Vec<bool> {
    form_fields(pdf).unwrap().into_iter().map(|f| f.duplicate).collect()
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn value(pdf: &[u8], name: &str) -> FormValue {
    form_fields(pdf).unwrap().into_iter().find(|f| f.name == name).unwrap_or_else(|| panic!("no field {name}")).value
}

fn text(s: &str) -> FillValue {
    FillValue::Text(s.into())
}

fn fix(pdf: &[u8]) -> Vec<u8> {
    fix_field_names(pdf, &NameSource::Suffix).unwrap()
}

#[test]
fn the_reported_form_has_three_flagged_duplicates() {
    let pdf = latex_shape();
    assert_eq!(names(&pdf), strs(&["SurName", "GivenName", "GivenName", "GivenName", "GivenName"]));
    // The first GivenName is the field itself; the three after it repeat it.
    assert_eq!(dups(&pdf), vec![false, false, true, true, true]);
}

#[test]
fn one_field_with_two_widgets_is_not_a_duplicate() {
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    // One field "agree" shown twice (two kid widgets without /T), plus "name".
    let parent = doc.new_object_id();
    let k1 = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Widget", "Parent" => parent, "Rect" => rect([10.0, 10.0, 80.0, 24.0]) });
    let k2 = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Widget", "Parent" => parent, "Rect" => rect([10.0, 100.0, 80.0, 114.0]) });
    doc.objects.insert(
        parent,
        Object::Dictionary(dictionary! { "FT" => "Tx", "T" => t("agree"), "V" => t("shared"), "Kids" => vec![k1.into(), k2.into()] }),
    );
    let name = text_field(&mut doc, "name", [10.0, 200.0, 80.0, 214.0], dictionary! {});
    let annots: Vec<Object> = vec![k1.into(), k2.into(), name.into()];
    let pdf = assemble(doc, pages_id, page_id, annots, vec![parent.into(), name.into()], &[]);
    assert_eq!(names(&pdf), strs(&["agree", "name"]));
    assert_eq!(dups(&pdf), vec![false, false]);
    assert_eq!(value(&pdf, "agree"), FormValue::Text("shared".into()));
    // Nothing to repair: the bytes come back as they were.
    assert_eq!(fix(&pdf), pdf);
    // And it is still fillable by name without any fuss.
    let filled = fill_form(&pdf, &[("agree".into(), text("x"))]).unwrap();
    assert_eq!(value(&filled, "agree"), FormValue::Text("x".into()));
}

#[test]
fn nested_duplicates_are_renamed_below_their_parent() {
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    let parent = doc.new_object_id();
    let c1 = text_field(&mut doc, "city", [10.0, 200.0, 80.0, 214.0], dictionary! { "Parent" => parent });
    let c2 = text_field(&mut doc, "city", [10.0, 100.0, 80.0, 114.0], dictionary! { "Parent" => parent });
    doc.objects.insert(
        parent,
        Object::Dictionary(dictionary! { "FT" => "Tx", "T" => t("address"), "Kids" => vec![c1.into(), c2.into()] }),
    );
    let name = text_field(&mut doc, "name", [10.0, 300.0, 80.0, 314.0], dictionary! {});
    let annots: Vec<Object> = vec![c1.into(), c2.into(), name.into()];
    let pdf = assemble(doc, pages_id, page_id, annots, vec![parent.into(), name.into()], &[]);
    assert_eq!(names(&pdf), strs(&["address.city", "address.city", "name"]));
    assert_eq!(dups(&pdf), vec![false, true, false]);
    let out = fix(&pdf);
    // The field that is higher on the page (c1, y 200) keeps its name.
    assert_eq!(names(&out), strs(&["address.city", "address.city_2", "name"]));
    assert_eq!(dups(&out), vec![false, false, false]);
    let doc = Document::load_mem(&out).unwrap();
    let own = |id: ObjectId| doc.get_dictionary(id).unwrap().get(b"T").unwrap().as_str().unwrap().to_vec();
    assert_eq!(own(parent), b"address");
    assert_eq!(own(c1), b"city");
    assert_eq!(own(c2), b"city_2");
    // The kids still hang below the same parent.
    assert_eq!(doc.get_dictionary(c2).unwrap().get(b"Parent").unwrap().as_reference().unwrap(), parent);
}

#[test]
fn a_form_without_duplicates_comes_back_unchanged() {
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    let a = text_field(&mut doc, "a", [10.0, 200.0, 80.0, 214.0], dictionary! {});
    let b = text_field(&mut doc, "b", [10.0, 100.0, 80.0, 114.0], dictionary! {});
    let annots: Vec<Object> = vec![a.into(), b.into()];
    let pdf = assemble(doc, pages_id, page_id, annots.clone(), annots, &[]);
    assert_eq!(dups(&pdf), vec![false, false]);
    let out = fix(&pdf);
    assert_eq!(out, pdf);
    assert_eq!(names(&out), strs(&["a", "b"]));
    // A document without any form is not an error either.
    let plain = from_images(&[PageImage::Rgb { width: 2, height: 2, rgb: vec![0; 12] }], 72.0).unwrap();
    assert_eq!(fix(&plain), plain);
}

#[test]
fn before_the_fix_one_box_fills_all_and_the_default_refuses() {
    let pdf = latex_shape();
    let e = fill_form(&pdf, &[("GivenName".into(), text("12345"))]).unwrap_err();
    assert!(e.contains("pdf.fix_field_names") && e.contains("4 separate fields") && e.contains("all=true"), "{e}");
    // A name used once still fills without all=true.
    let sur = fill_form(&pdf, &[("SurName".into(), text("Ada"))]).unwrap();
    assert_eq!(value(&sur, "SurName"), FormValue::Text("Ada".into()));
    // What a viewer does: every field of that name takes the value.
    let all = fill_form_opts(&pdf, &[("GivenName".into(), text("12345"))], true).unwrap();
    let got: Vec<FormValue> = form_fields(&all).unwrap().into_iter().map(|f| f.value).collect();
    let five = FormValue::Text("12345".into());
    assert_eq!(got, vec![FormValue::Empty, five.clone(), five.clone(), five.clone(), five]);
}

#[test]
fn after_the_fix_only_the_named_field_changes() {
    let fixed = fix(&latex_shape());
    assert_eq!(names(&fixed), strs(&["SurName", "GivenName", "GivenName_2", "GivenName_3", "GivenName_4"]));
    assert_eq!(dups(&fixed), vec![false; 5]);
    let out = fill_form(&fixed, &[("GivenName_2".into(), text("12345"))]).unwrap();
    let got: Vec<FormValue> = form_fields(&out).unwrap().into_iter().map(|f| f.value).collect();
    assert_eq!(
        got,
        vec![FormValue::Empty, FormValue::Empty, FormValue::Text("12345".into()), FormValue::Empty, FormValue::Empty]
    );
    // The first of the old group is now filled alone, too.
    let out = fill_form(&fixed, &[("GivenName".into(), text("A"))]).unwrap();
    assert_eq!(value(&out, "GivenName"), FormValue::Text("A".into()));
    assert_eq!(value(&out, "GivenName_2"), FormValue::Empty);
}

#[test]
fn the_fix_is_idempotent() {
    let once = fix(&latex_shape());
    let twice = fix(&once);
    let thrice = fix(&twice);
    assert_eq!(twice, once, "a second run changes nothing");
    assert_eq!(thrice, once);
    let n = names(&thrice);
    let unique: std::collections::BTreeSet<&String> = n.iter().collect();
    assert_eq!(unique.len(), 5);
}

#[test]
fn reading_order_decides_who_keeps_the_name_and_the_numbers() {
    // The /Fields array runs bottom to top, but the top box keeps "GivenName".
    let pdf = latex_shape_in(&[4, 3, 2, 1, 0]);
    let out = fix(&pdf);
    assert_eq!(names(&out), strs(&["GivenName_4", "GivenName_3", "GivenName_2", "GivenName", "SurName"]));
    // Same page positions as before: y 302.9 got _4, 535.0 got none.
    let doc = Document::load_mem(&out).unwrap();
    let page = doc.get_pages()[&1];
    let mut at_y: Vec<(i64, Vec<u8>)> = doc
        .get_page_annotations(page)
        .unwrap()
        .into_iter()
        .map(|d| {
            let y = d.get(b"Rect").unwrap().as_array().unwrap()[1].as_float().unwrap().round() as i64;
            (y, d.get(b"T").unwrap().as_str().unwrap().to_vec())
        })
        .collect();
    at_y.sort();
    let want: Vec<(i64, Vec<u8>)> =
        vec![(303, b"GivenName_4".to_vec()), (380, b"GivenName_3".to_vec()), (458, b"GivenName_2".to_vec()), (535, b"GivenName".to_vec()), (612, b"SurName".to_vec())];
    assert_eq!(at_y, want);
}

#[test]
fn a_suffix_never_collides_with_a_name_already_in_use() {
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    let spec = [("x", 300.0), ("x", 250.0), ("x_2", 200.0), ("x", 150.0)];
    let ids: Vec<Object> = spec.iter().map(|(n, y)| text_field(&mut doc, n, [10.0, *y, 80.0, y + 14.0], dictionary! {}).into()).collect();
    let pdf = assemble(doc, pages_id, page_id, ids.clone(), ids, &[]);
    assert_eq!(dups(&pdf), vec![false, true, false, true]);
    let out = fix(&pdf);
    // "x_2" is taken, so the second "x" becomes x_3 and the third x_4.
    assert_eq!(names(&out), strs(&["x", "x_3", "x_2", "x_4"]));
}

#[test]
fn renaming_changes_nothing_but_the_name() {
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    let ap = doc.add_object(Stream::new(dictionary! { "Subtype" => "Form", "BBox" => rect([0.0, 0.0, 70.0, 14.0]) }, b"q Q".to_vec()));
    let extra = |v: &str| dictionary! { "V" => t(v), "DV" => t("d"), "TU" => t("tip"), "MaxLen" => 20, "AP" => dictionary! { "N" => ap } };
    let a = text_field(&mut doc, "n", [10.0, 200.0, 80.0, 214.0], extra("first"));
    let b = text_field(&mut doc, "n", [10.0, 100.0, 80.0, 114.0], extra("second"));
    let annots: Vec<Object> = vec![a.into(), b.into()];
    let pdf = assemble(doc, pages_id, page_id, annots.clone(), annots, &[]);
    let out = fix(&pdf);
    assert_eq!(names(&out), strs(&["n", "n_2"]));
    assert_eq!(value(&out, "n"), FormValue::Text("first".into()));
    assert_eq!(value(&out, "n_2"), FormValue::Text("second".into()));

    let (before, after) = (Document::load_mem(&pdf).unwrap(), Document::load_mem(&out).unwrap());
    // (The cross-reference stream is the file's own bookkeeping, not content.)
    let content = |d: &Document| d.objects.iter().filter(|(_, o)| !o.as_stream().is_ok_and(|s| s.dict.has_type(b"XRef"))).map(|(i, o)| (*i, o.clone())).collect::<std::collections::BTreeMap<_, _>>();
    let (before_objects, after_objects) = (content(&before), content(&after));
    assert_eq!(before_objects.len(), after_objects.len(), "no object added or dropped");
    for (id, o) in &before_objects {
        let (Object::Dictionary(x), Some(Object::Dictionary(y))) = (o, after_objects.get(id)) else {
            assert_eq!(Some(o), after_objects.get(id), "object {id:?}");
            continue;
        };
        let (mut x, mut y) = (x.clone(), y.clone());
        x.remove(b"T");
        y.remove(b"T");
        assert_eq!(x, y, "object {id:?} differs beyond /T");
    }
    let acro = after.catalog().unwrap().get(b"AcroForm").unwrap().as_reference().unwrap();
    assert!(matches!(after.get_dictionary(acro).unwrap().get(b"NeedAppearances"), Ok(Object::Boolean(true))));
}

#[test]
fn given_names_name_every_field_in_reading_order() {
    // Fields array bottom to top; the names go to the boxes top to bottom.
    let pdf = latex_shape_in(&[4, 3, 2, 1, 0]);
    let given = NameSource::Given(strs(&["Pin", "PaperId", "Mode", "PresenterPin", "Status"]));
    let out = fix_field_names(&pdf, &given).unwrap();
    assert_eq!(names(&out), strs(&["Status", "PresenterPin", "Mode", "PaperId", "Pin"]));
    let filled = fill_form(&out, &[("PaperId".into(), text("12345"))]).unwrap();
    let got: Vec<FormValue> = form_fields(&filled).unwrap().into_iter().map(|f| f.value).collect();
    assert_eq!(got[3], FormValue::Text("12345".into()));
    assert_eq!(got.iter().filter(|v| **v != FormValue::Empty).count(), 1);
}

#[test]
fn given_names_that_do_not_fit_are_refused_and_change_nothing() {
    let pdf = latex_shape();
    for (list, needle) in [
        (strs(&["a", "b", "c", "d"]), "names= has 4 names but the form has 5 fields"),
        (strs(&["a", "b", "c", "d", "e", "f"]), "has 6 names"),
        (strs(&["a", "b", "c", "d", "a"]), "name \"a\" to more than one field"),
        (strs(&["a", "b", "", "d", "e"]), "entry 3"),
        (strs(&["a", "b", "c", "d.e", "e"]), "contains a dot"),
        (strs(&["a", "b", "c", "d", "  "]), "is empty"),
    ] {
        let e = fix_field_names(&pdf, &NameSource::Given(list.clone())).unwrap_err();
        assert!(e.contains(needle), "{list:?}: {e}");
    }
    // An empty list on a form with fields is a count error too.
    assert!(fix_field_names(&pdf, &NameSource::Given(Vec::new())).unwrap_err().contains("has 0 names"));
}

#[test]
fn labels_above_the_boxes_become_the_names() {
    let out = fix_field_names(&latex_shape(), &NameSource::FromLabels).unwrap();
    // The hint lines below each box are not taken; "Presenter's" loses its apostrophe.
    assert_eq!(names(&out), strs(&["YourPIN", "PaperID", "PresentationMode", "PresentersPIN", "YourStatus"]));
    let filled = fill_form(&out, &[("PaperID".into(), text("7"))]).unwrap();
    assert_eq!(value(&filled, "PaperID"), FormValue::Text("7".into()));
    assert_eq!(value(&filled, "YourPIN"), FormValue::Empty);
}

#[test]
fn words_that_are_only_kerning_apart_are_still_separate_words() {
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    let a = text_field(&mut doc, "f", [40.0, 700.0, 220.0, 714.0], dictionary! {});
    let b = text_field(&mut doc, "f", [40.0, 600.0, 220.0, 614.0], dictionary! {});
    let annots: Vec<Object> = vec![a.into(), b.into()];
    let labels = [(40.0, 716.0, "[(Presentation) -333 (mode) -333 (*) -333 (:)]"), (40.0, 616.0, "[(Y) 83 (our) -333 (status)]")];
    let pdf = assemble(doc, pages_id, page_id, annots.clone(), annots, &labels);
    let out = fix_field_names(&pdf, &NameSource::FromLabels).unwrap();
    assert_eq!(names(&out), strs(&["PresentationMode", "YourStatus"]));
}

#[test]
fn labels_to_the_left_are_found_when_nothing_is_above() {
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    let a = text_field(&mut doc, "f", [120.0, 700.0, 220.0, 714.0], dictionary! {});
    let b = text_field(&mut doc, "f", [120.0, 650.0, 220.0, 664.0], dictionary! {});
    let annots: Vec<Object> = vec![a.into(), b.into()];
    let labels = [(40.0, 703.0, "first name"), (40.0, 653.0, "Last Name:")];
    let pdf = assemble(doc, pages_id, page_id, annots.clone(), annots, &labels);
    let out = fix_field_names(&pdf, &NameSource::FromLabels).unwrap();
    assert_eq!(names(&out), strs(&["FirstName", "LastName"]));
}

#[test]
fn labels_that_are_missing_or_equal_are_refused() {
    // A box with no text near it.
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    let a = text_field(&mut doc, "a", [120.0, 700.0, 220.0, 714.0], dictionary! {});
    let b = text_field(&mut doc, "b", [120.0, 400.0, 220.0, 414.0], dictionary! {});
    let annots: Vec<Object> = vec![a.into(), b.into()];
    let pdf = assemble(doc, pages_id, page_id, annots.clone(), annots, &[(40.0, 703.0, "Name")]);
    let e = fix_field_names(&pdf, &NameSource::FromLabels).unwrap_err();
    assert!(e.contains("found no label for field \"b\"") && e.contains("names="), "{e}");

    // Two boxes under the same wording.
    let mut doc = Document::with_version("1.5");
    let (pages_id, page_id) = (doc.new_object_id(), doc.new_object_id());
    let a = text_field(&mut doc, "a", [40.0, 700.0, 220.0, 714.0], dictionary! {});
    let b = text_field(&mut doc, "b", [40.0, 600.0, 220.0, 614.0], dictionary! {});
    let annots: Vec<Object> = vec![a.into(), b.into()];
    let pdf = assemble(doc, pages_id, page_id, annots.clone(), annots, &[(40.0, 716.0, "Date"), (40.0, 616.0, "Date:")]);
    let e = fix_field_names(&pdf, &NameSource::FromLabels).unwrap_err();
    assert!(e.contains("labels give the name \"Date\" to more than one field"), "{e}");
}

#[test]
fn an_encrypted_form_is_refused() {
    let locked = encrypt(&latex_shape(), "pw", None).unwrap();
    let e = fix_field_names(&locked, &NameSource::Suffix).unwrap_err();
    assert!(e.contains("decrypt"), "{e}");
}

#[test]
fn camel_case_keeps_letters_and_digits_only() {
    assert_eq!(super::fix_names::camel_case("Your PIN * :"), "YourPIN");
    assert_eq!(super::fix_names::camel_case("Presenter\u{2019}s PIN"), "PresentersPIN");
    assert_eq!(super::fix_names::camel_case("e-mail (2nd)"), "EMail2nd");
    assert_eq!(super::fix_names::camel_case("* :"), "");
}
