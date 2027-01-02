//! `encrypt` and `decrypt`: round trips, wrong passwords, and (when PDFium
//! is there) an independent reader opening the result.

use super::*;
use std::borrow::Cow;
use lopdf::{dictionary, Document, Object, Stream};

const BODY: &str = "BT /F1 24 Tf 20 100 Td (SECRET-TEXT) Tj ET";
const TITLE: &str = "SECRET-TITLE";

fn plain() -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier" });
    let content = doc.add_object(Stream::new(dictionary! {}, BODY.as_bytes().to_vec()));
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "Contents" => content,
        "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        "MediaBox" => vec![0.into(), 0.into(), 300.into(), 200.into()],
    });
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }));
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", cat);
    let info = doc.add_object(dictionary! { "Title" => Object::string_literal(TITLE) });
    doc.trailer.set("Info", info);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn contains(hay: &[u8], needle: &str) -> bool {
    hay.windows(needle.len()).any(|w| w == needle.as_bytes())
}

#[test]
fn encrypted_files_hide_their_content_and_round_trip() {
    let src = plain();
    assert!(contains(&src, "SECRET-TEXT") && contains(&src, TITLE), "the plain file shows both");
    let locked = encrypt(&src, "open sesame", None).unwrap();
    assert!(!contains(&locked, "SECRET-TEXT") && !contains(&locked, TITLE));
    assert!(info(&locked).unwrap().encrypted);

    // AES-256, revision 6.
    let raw = Document::load_mem(&locked).unwrap();
    let dict = raw.get_encrypted().expect("an /Encrypt dictionary");
    assert_eq!(dict.get(b"V").unwrap().as_i64().unwrap(), 5);
    assert_eq!(dict.get(b"R").unwrap().as_i64().unwrap(), 6);
    assert_eq!(raw.trailer.get(b"ID").unwrap().as_array().unwrap().len(), 2);

    let open = decrypt(&locked, "open sesame").unwrap();
    let back = info(&open).unwrap();
    assert!(!back.encrypted);
    assert_eq!(back.title.as_deref(), Some(TITLE));
    assert_eq!(extract_text(&open, None).unwrap(), extract_text(&src, None).unwrap());
    assert!(extract_text(&open, None).unwrap().contains("SECRET-TEXT"));

    // A fresh key every time.
    assert_ne!(encrypt(&src, "open sesame", None).unwrap(), locked);
}

#[test]
fn wrong_passwords_and_misuse_are_errors() {
    let src = plain();
    let locked = encrypt(&src, "user pw", Some("owner pw")).unwrap();
    for wrong in ["", "User pw", "user pw ", "nonsense"] {
        let e = decrypt(&locked, wrong).unwrap_err();
        assert!(e.contains("wrong password"), "{wrong:?}: {e}");
    }
    for right in ["user pw", "owner pw"] {
        assert!(extract_text(&decrypt(&locked, right).unwrap(), None).unwrap().contains("SECRET-TEXT"), "{right}");
    }
    let unicode = encrypt(&src, "pässwörd-日本", None).unwrap();
    assert!(decrypt(&unicode, "pässwörd-日本").is_ok());
    assert!(decrypt(&unicode, "passwort").unwrap_err().contains("wrong password"));
    assert!(encrypt(&src, "", None).unwrap_err().contains("empty"));
    assert!(encrypt(&src, "a", Some("")).unwrap_err().contains("empty"));
    assert!(encrypt(&locked, "again", None).unwrap_err().contains("encrypted"));
    assert!(decrypt(&src, "x").unwrap_err().contains("not encrypted"));
    assert!(decrypt(b"not a pdf", "x").is_err());
    // Nothing else silently works on, or strips, a protected file.
    assert!(compress(&locked).is_err());
}

/// Another implementation reads what was written. Without PDFium this test
/// SKIPS and says so.
#[test]
fn pdfium_opens_the_encrypted_file_with_the_password_only() {
    if let Err(e) = render(&plain(), 1, 10.0) {
        assert!(e.contains("pdfium-binaries"), "{e}");
        eprintln!("SKIPPED pdfium_opens_the_encrypted_file_with_the_password_only: PDFium not found (set QU_PDFIUM)");
        return;
    }
    let locked = encrypt(&plain(), "right", None).unwrap();
    let e = render(&locked, 1, 72.0).unwrap_err();
    assert!(e.contains("pdf.decrypt"), "{e}");
    let pdfium = pdfium().unwrap();
    assert!(pdfium.load_pdf_from_byte_slice(&locked, None).is_err(), "opened without a password");
    assert!(pdfium.load_pdf_from_byte_slice(&locked, Some("wrong")).is_err(), "opened with a wrong password");
    let doc = pdfium.load_pdf_from_byte_slice(&locked, Some("right")).expect("the right password opens it");
    assert_eq!(doc.pages().len(), 1);
    let text = doc.pages().get(0).unwrap().text().unwrap().all();
    assert!(text.contains("SECRET-TEXT"), "{text:?}");
    drop(doc);
    // And pdf.render itself on the decrypted bytes draws what the plain file draws.
    let a = render(&decrypt(&locked, "right").unwrap(), 1, 72.0).unwrap();
    let b = render(&plain(), 1, 72.0).unwrap();
    assert!(a.rgb == b.rgb && a.rgb.iter().any(|&c| c < 128));
}

/// What MuPDF does: the entries of the encryption stand in the trailer itself.
fn with_encryption_in_the_trailer(locked: &[u8]) -> Vec<u8> {
    let locked_doc = Document::load_mem(locked).unwrap();
    let id = locked_doc.trailer.get(b"Encrypt").unwrap().as_reference().unwrap();
    let mut how = Vec::new();
    write_plain(&mut how, locked_doc.get_object(id).unwrap());
    let text = format!("/Encrypt {} {} R", id.0, id.1).into_bytes();
    let at = locked.windows(text.len()).rposition(|w| w == text).expect("the trailer names the encryption");
    [&locked[..at], b"/Encrypt ", &how, &locked[at + text.len()..]].concat()
}

#[test]
fn encryption_written_into_the_trailer_is_seen() {
    let locked = encrypt(&plain(), "open sesame", None).unwrap();
    let direct = with_encryption_in_the_trailer(&locked);
    assert!(matches!(Document::load_mem(&direct).unwrap().trailer.get(b"Encrypt"), Ok(Object::Dictionary(_))));
    assert!(info(&direct).unwrap().encrypted);
    assert!(extract_text(&direct, None).is_err(), "it must not read as a document without pages");
    assert!(decrypt(&direct, "wrong").is_err());
    let open = decrypt(&direct, "open sesame").unwrap();
    assert!(extract_text(&open, None).unwrap().contains("SECRET-TEXT"));
    // a file that is not encrypted stays as it is, also when it speaks of it
    assert!(matches!(with_encrypt_object(&plain()), Cow::Borrowed(_)));
    assert!(matches!(with_encrypt_object(&locked), Cow::Borrowed(_)));
}

#[test]
fn a_page_that_is_its_own_ancestor_is_an_error() {
    let mut doc = Document::load_mem(&plain()).unwrap();
    let page = *doc.get_pages().get(&1).unwrap();
    let parent = doc.get_dictionary(page).unwrap().get(b"Parent").unwrap().as_reference().unwrap();
    let d = doc.get_object_mut(page).unwrap().as_dict_mut().unwrap();
    d.remove(b"MediaBox");
    doc.get_object_mut(parent).unwrap().as_dict_mut().unwrap().set("Parent", page);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    assert!(media_box(&bytes, 1).unwrap_err().contains("its own parent"));
    assert!(rotate_page(&bytes, 1, 90).unwrap_err().contains("its own parent"));
}
