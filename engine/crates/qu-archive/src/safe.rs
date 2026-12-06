//! Member-name safety (zip-slip) and the shared byte budget (bombs).
//!
//! There is deliberately NO override for a name that escapes the
//! destination: an archive that holds one is hostile or broken, and the
//! remedy is to read single members with `read_entry`, not to switch the
//! check off.

use crate::thousands;

/// Why a member name cannot be written under a destination folder.
pub fn safe_rel(name: &str) -> Result<Vec<String>, String> {
    if name.contains('\0') {
        return Err("it contains a NUL character".into());
    }
    let n = name.replace('\\', "/");
    if n.starts_with('/') {
        return Err(if n.starts_with("//") {
            "it is a network (UNC) path".into()
        } else {
            "it is an absolute path".into()
        });
    }
    let b = n.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return Err("it starts with a drive letter".into());
    }
    let mut out = Vec::new();
    for comp in n.split('/') {
        match comp {
            "" | "." => {}
            ".." => return Err("it contains `..` and would leave the destination".into()),
            c => {
                if c.contains(':') {
                    return Err(format!("component `{c}` contains `:` (a drive or alternate data stream)"));
                }
                if cfg!(windows) {
                    if c.ends_with('.') || c.ends_with(' ') {
                        return Err(format!("component `{c}` ends in a dot or space, which Windows silently strips"));
                    }
                    let stem = c.split('.').next().unwrap_or("").to_ascii_uppercase();
                    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                            && stem.len() == 4
                            && stem.as_bytes()[3].is_ascii_digit());
                    if reserved {
                        return Err(format!("component `{c}` is a reserved Windows device name"));
                    }
                }
                out.push(c.to_string());
            }
        }
    }
    Ok(out)
}

/// Canonical form used to detect two members landing on one path.
pub fn dup_key(comps: &[String]) -> String {
    let j = comps.join("/");
    if cfg!(windows) {
        j.to_lowercase()
    } else {
        j
    }
}

/// The error for a name that cannot be written safely.
pub fn slip_error(who: &str, archive: &str, member: &str, dest: &str, why: &str) -> String {
    format!(
        "{who}: member \"{member}\" in `{archive}` cannot be written under `{dest}`: {why}. Nothing was extracted. \
         There is no option to override this check; to get at the other members use read_entry(\"{archive}\", \"name\") \
         one at a time, or unpack the archive with a tool you trust in a scratch folder"
    )
}

/// The error for crossing the byte budget.
pub fn bomb_error(who: &str, archive: &str, member: &str, written: u64, limit: u64) -> String {
    format!(
        "{who}: stopped while unpacking member \"{member}\" of `{archive}`: {} bytes written, past the \
         max_uncompressed_bytes limit of {} (counted across all members). This looks like a decompression bomb. \
         Files already unpacked stay on disk; the partial member was removed. If the archive is trusted, raise the \
         limit: max_uncompressed_bytes={}",
        thousands(written),
        thousands(limit),
        limit.saturating_mul(8)
    )
}
