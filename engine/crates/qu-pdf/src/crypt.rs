//! `pdf.encrypt` and `pdf.decrypt` (v0.4.15), on `lopdf`'s standard
//! security handler. Encryption is always the strongest the format has:
//! AES-256, revision 6 (PDF 2.0, also read by PDF 1.7 readers).

use std::collections::BTreeMap;
use std::sync::Arc;

use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
use lopdf::{EncryptionState, EncryptionVersion, Permissions, StringFormat};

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

/// The document with its encryption removed. `password` is the user or the
/// owner password; a file that opens without one (permissions only) needs
/// none to be unlocked.
pub fn decrypt(bytes: &[u8], password: &str) -> Result<Vec<u8>, String> {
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
