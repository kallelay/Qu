//! `Text`: the shared, cheaply-cloneable string behind `Value::Str`.
//!
//! A variable read used to deep-copy the whole `String`; on a megabyte of text
//! that made every `len(big)` / `z = big` / `substr(big, ..)` call O(n). `Text`
//! is reference-counted, so a read is a refcount bump. Strings are immutable
//! in Qu (every mutating builtin builds a new string), so sharing is invisible.
//! `Arc`, not `Rc`: `Interp` (and so `Value`) crosses threads in `listen_pool`
//! and the worker builtins.
//!
//! Two representations, chosen by how the text was made:
//! * built from a `&str` (a `split` piece, a regex match, a literal): an
//!   `Arc<str>`, one allocation, which keeps lists of many small pieces as
//!   cheap as they were with `String`;
//! * built from an owned `String` (the result of a builtin): an `Arc<String>`,
//!   which adopts the buffer without copying and lets `s = s + "..."` append in
//!   place (amortized O(1)) while the text has a single owner.

use std::borrow::Borrow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::Arc;

#[derive(Clone)]
enum Repr {
    Small(Arc<str>),
    Big(Arc<String>),
}

#[derive(Clone)]
pub struct Text(Repr);

impl Text {
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Repr::Small(s) => s,
            Repr::Big(s) => s.as_str(),
        }
    }
    /// True when both texts share one allocation (a read did not copy).
    pub fn ptr_eq(a: &Text, b: &Text) -> bool {
        let (x, y) = (a.as_str(), b.as_str());
        x.as_ptr() == y.as_ptr() && x.len() == y.len()
    }
    /// Append in place. O(1) amortized when this is the only handle (the
    /// `s = s + "..."` fast path takes the value out of the variable first);
    /// copies once if the buffer is still shared.
    pub fn push_str(&mut self, s: &str) {
        if let Repr::Small(a) = &self.0 {
            let mut owned = String::with_capacity((a.len() + s.len()).max(16) * 2);
            owned.push_str(a);
            self.0 = Repr::Big(Arc::new(owned));
        }
        if let Repr::Big(a) = &mut self.0 {
            Arc::make_mut(a).push_str(s);
        }
    }
    /// Take the owned `String` (no copy when unshared).
    pub fn into_string(self) -> String {
        String::from(self)
    }
}

impl Default for Text {
    fn default() -> Self {
        Text::from("")
    }
}
impl Deref for Text {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}
impl AsRef<str> for Text {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}
impl Borrow<str> for Text {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}
impl AsRef<std::path::Path> for Text {
    fn as_ref(&self) -> &std::path::Path {
        std::path::Path::new(self.as_str())
    }
}
impl AsRef<std::ffi::OsStr> for Text {
    fn as_ref(&self) -> &std::ffi::OsStr {
        std::ffi::OsStr::new(self.as_str())
    }
}
impl AsRef<[u8]> for Text {
    fn as_ref(&self) -> &[u8] {
        self.as_str().as_bytes()
    }
}
impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}
impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}
impl PartialEq for Text {
    fn eq(&self, o: &Text) -> bool {
        self.as_str() == o.as_str()
    }
}
impl Eq for Text {}
impl Hash for Text {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.as_str().hash(h)
    }
}
impl PartialOrd for Text {
    fn partial_cmp(&self, o: &Text) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Text {
    fn cmp(&self, o: &Text) -> Ordering {
        self.as_str().cmp(o.as_str())
    }
}
impl From<String> for Text {
    fn from(s: String) -> Self {
        Text(Repr::Big(Arc::new(s)))
    }
}
impl From<&String> for Text {
    fn from(s: &String) -> Self {
        Text(Repr::Small(Arc::from(s.as_str())))
    }
}
impl From<&str> for Text {
    fn from(s: &str) -> Self {
        Text(Repr::Small(Arc::from(s)))
    }
}
impl From<Text> for String {
    fn from(t: Text) -> String {
        match t.0 {
            Repr::Big(a) => Arc::try_unwrap(a).unwrap_or_else(|a| (*a).clone()),
            Repr::Small(a) => a.to_string(),
        }
    }
}
impl From<&Text> for String {
    fn from(t: &Text) -> String {
        t.as_str().to_string()
    }
}
impl PartialEq<str> for Text {
    fn eq(&self, o: &str) -> bool {
        self.as_str() == o
    }
}
impl PartialEq<&str> for Text {
    fn eq(&self, o: &&str) -> bool {
        self.as_str() == *o
    }
}
impl PartialEq<String> for Text {
    fn eq(&self, o: &String) -> bool {
        self.as_str() == o.as_str()
    }
}
impl PartialEq<Text> for str {
    fn eq(&self, o: &Text) -> bool {
        self == o.as_str()
    }
}
impl PartialEq<Text> for &str {
    fn eq(&self, o: &Text) -> bool {
        *self == o.as_str()
    }
}
impl PartialEq<Text> for String {
    fn eq(&self, o: &Text) -> bool {
        self.as_str() == o.as_str()
    }
}
impl std::iter::FromIterator<char> for Text {
    fn from_iter<I: IntoIterator<Item = char>>(i: I) -> Self {
        Text::from(i.into_iter().collect::<String>())
    }
}
impl<'a> std::iter::FromIterator<&'a char> for Text {
    fn from_iter<I: IntoIterator<Item = &'a char>>(i: I) -> Self {
        Text::from(i.into_iter().collect::<String>())
    }
}
