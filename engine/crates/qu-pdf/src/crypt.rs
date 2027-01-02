//! `pdf.encrypt` and `pdf.decrypt` (v0.4.15), on `lopdf`'s standard
//! security handler. Encryption is always the strongest the format has:
//! AES-256, revision 6 (PDF 2.0, also read by PDF 1.7 readers).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
use lopdf::{Dictionary, EncryptionState, EncryptionVersion, Permissions, StringFormat};

use super::*;

fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| format!("encrypt: the system random number generator failed: {e}"))?;
    Ok(b)
}

/// Containers the writer rebuilds, and which must not be encrypted as they
/// are.
fn drop_containers(doc: &mut Document) {
    doc.objects.retain(|_, o| !matches!(o, Object::Stream(s) if s.dict.has_type(b"XRef") || s.dict.has_type(b"ObjStm")));
}

/// A copy of the document that opens only with `password` (or `owner`, which
/// defaults to it): AES-256, all permissions granted to whoever opens it.
pub fn encrypt(bytes: &[u8], password: &str, owner: Option<&str>) -> Result<Vec<u8>, String> {
    if password.is_empty() || owner == Some("") {
        return Err("encrypt: a password must not be empty".to_string());
    }
    let mut doc = load(bytes)?;
    if doc.is_encrypted() || doc.was_encrypted() {
        return Err("encrypt: this PDF is already encrypted -- pdf.decrypt it first".to_string());
    }
    if doc.get_pages().is_empty() {
        return Err("encrypt: this document has no pages".to_string());
    }
    doc.prune_objects();
    drop_containers(&mut doc);
    // An encrypted file must carry a document identifier.
    if doc.trailer.get(b"ID").and_then(Object::as_array).map_or(true, |a| a.len() != 2) {
        let id = Object::String(random::<16>()?.to_vec(), StringFormat::Hexadecimal);
        doc.trailer.set("ID", vec![id.clone(), id]);
    }
    // AES-256 is PDF 1.7 with Adobe's extension level 8 (and PDF 2.0).
    if doc.version.as_str() < "1.7" {
        doc.version = "1.7".to_string();
    }
    if doc.version == "1.7" {
        if let Ok(catalog) = doc.catalog_mut() {
            if !catalog.has(b"Extensions") {
                catalog.set(
                    "Extensions",
                    dictionary! { "ADBE" => dictionary! { "BaseVersion" => "1.7", "ExtensionLevel" => 8 } },
                );
            }
        }
    }
    let key = random::<32>()?;
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filter)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: owner.unwrap_or(password),
        user_password: password,
        permissions: Permissions::all(),
    })
    .map_err(|e| format!("encrypt: {e}"))?;
    doc.encrypt(&state).map_err(|e| format!("encrypt: {e}"))?;
    save(&mut doc)
}

/// MuPDF writes what belongs to the encryption into the trailer itself, and
/// `lopdf` looks for it in an object only: such a file was read as an empty one
/// that is not encrypted. Here it gets an object, in an addition to the file
/// (ISO 32000-1, 7.5.6); every other file stays as it is.
pub(crate) fn with_encrypt_object(bytes: &[u8]) -> Cow<'_, [u8]> {
    let find = |what: &[u8]| bytes.windows(what.len()).rposition(|w| w == what);
    if find(b"/Encrypt").is_none() {
        return Cow::Borrowed(bytes);
    }
    let Ok(doc) = Document::load_mem(bytes) else { return Cow::Borrowed(bytes) };
    let Ok(Object::Dictionary(how)) = doc.trailer.get(b"Encrypt") else { return Cow::Borrowed(bytes) };
    let before = find(b"startxref").and_then(|at| {
        let digits: String = bytes[at + 9..].iter().map(|b| *b as char).skip_while(|c| c.is_ascii_whitespace()).take_while(char::is_ascii_digit).collect();
        digits.parse::<usize>().ok()
    });
    let Some(before) = before else { return Cow::Borrowed(bytes) };
    let id = doc.max_id + 1;
    let mut out = bytes.to_vec();
    out.push(b'\n');
    let at = out.len();
    out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
    write_plain(&mut out, &Object::Dictionary(how.clone()));
    out.extend_from_slice(b"\nendobj\n");
    let xref = out.len();
    let mut trailer = Dictionary::new();
    for key in [&b"Root"[..], b"Info", b"ID"] {
        if let Ok(v) = doc.trailer.get(key) {
            trailer.set(key, v.clone());
        }
    }
    trailer.set("Size", i64::from(id) + 1);
    trailer.set("Prev", before as i64);
    trailer.set("Encrypt", Object::Reference((id, 0)));
    out.extend_from_slice(format!("xref\n{id} 1\n{at:010} 00000 n \ntrailer\n").as_bytes());
    write_plain(&mut out, &Object::Dictionary(trailer));
    out.extend_from_slice(format!("\nstartxref\n{xref}\n%%EOF\n").as_bytes());
    Cow::Owned(out)
}

/// An object as text, with its strings as hexadecimal numbers.
pub(crate) fn write_plain(out: &mut Vec<u8>, o: &Object) {
    match o {
        Object::Null | Object::Stream(_) => out.extend_from_slice(b"null"),
        Object::Boolean(v) => out.extend_from_slice(v.to_string().as_bytes()),
        Object::Integer(v) => out.extend_from_slice(v.to_string().as_bytes()),
        Object::Real(v) => out.extend_from_slice(format!("{v}").as_bytes()),
        Object::Name(n) => {
            out.push(b'/');
            for b in n {
                if b.is_ascii_alphanumeric() {
                    out.push(*b);
                } else {
                    out.extend_from_slice(format!("#{b:02X}").as_bytes());
                }
            }
        }
        Object::String(s, _) => {
            out.push(b'<');
            out.extend(s.iter().flat_map(|b| format!("{b:02X}").into_bytes()));
            out.push(b'>');
        }
        Object::Array(items) => {
            out.push(b'[');
            for item in items {
                write_plain(out, item);
                out.push(b' ');
            }
            out.push(b']');
        }
        Object::Dictionary(d) => {
            out.extend_from_slice(b"<<");
            for (key, v) in d.iter() {
                write_plain(out, &Object::Name(key.clone()));
                out.push(b' ');
                write_plain(out, v);
                out.push(b' ');
            }
            out.extend_from_slice(b">>");
        }
        Object::Reference((id, generation)) => out.extend_from_slice(format!("{id} {generation} R").as_bytes()),
    }
}

/// The document with its encryption removed. `password` is the user or the
/// owner password; a file that opens without one (permissions only) needs
/// none to be unlocked.
pub fn decrypt(bytes: &[u8], password: &str) -> Result<Vec<u8>, String> {
    let bytes = &*with_encrypt_object(bytes);
    // Loading without a password tells encrypted files from plain ones: a
    // protected file keeps its /Encrypt entry, one with an empty user
    // password is opened on the spot.
    let plain = Document::load_mem(bytes);
    if plain.as_ref().is_ok_and(|d| !d.is_encrypted() && !d.was_encrypted()) {
        return Err("decrypt: this PDF is not encrypted".to_string());
    }
    let mut doc = Document::load_mem_with_options(bytes, lopdf::LoadOptions::with_password(password)).map_err(|e| match e {
        lopdf::Error::InvalidPassword => "decrypt: wrong password".to_string(),
        other => format!("decrypt: cannot open this PDF: {other}"),
    })?;
    if doc.is_encrypted() {
        doc.decrypt(password).map_err(|e| format!("decrypt: {e}"))?;
    }
    doc.encryption_state = None;
    doc.trailer.remove(b"Encrypt");
    doc.prune_objects();
    drop_containers(&mut doc);
    if doc.get_pages().is_empty() {
        return Err("decrypt: the file opened but no pages could be read -- its encryption is not supported".to_string());
    }
    doc.renumber_objects();
    save(&mut doc)
}
