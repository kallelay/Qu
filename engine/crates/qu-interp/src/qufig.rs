//! `.qufig` -- Qu's editable figure file (the counterpart of MATLAB's `.fig`).
//!
//! An SVG/PDF/TikZ export keeps the picture and discards the figure: the
//! data, the series styles, the axis settings and the theme are gone, so
//! there is nothing left to edit. A `.qufig` file is the opposite: it holds
//! the COMPLETE [`Figure`] state -- every field the renderers read -- as
//! JSON, so `load_figure(path)` restores a figure that then draws exactly as
//! it did and can be changed with the ordinary commands (`title`, `legend`,
//! `theme`, ...) and re-exported.
//!
//! # Format
//!
//! ```json
//! {"qufig":1,"figure":{ ...every Figure field... }}
//! ```
//!
//! * `qufig` is the format version. An unknown version is an error, never a
//!   guess: a newer file may carry state this build would silently drop.
//! * The `figure` object is the serde image of [`Figure`]. Every struct in
//!   it rejects unknown keys and requires all of its keys, so a file this
//!   build cannot represent faithfully fails loudly instead of loading with
//!   state missing.
//! * Non-finite numbers (a `NaN` gap in a series, an infinite limit) are
//!   written as the strings `"NaN"`, `"inf"`, `"-inf"`, because JSON has no
//!   spelling for them and serde_json would otherwise write `null`, which is
//!   indistinguishable from "absent". See [`nf`].
//! * Finite numbers use the shortest text that parses back to the identical
//!   `f64` (the crate builds serde_json with `float_roundtrip`), so a
//!   save/load cycle changes no bit of the data.

use crate::plotting::Figure;

/// The version this build writes and the only one it reads.
pub const VERSION: u64 = 1;

/// The `.qufig` text for `fig`.
pub fn to_string(fig: &Figure) -> Result<String, String> {
    let figure = serde_json::to_value(fig).map_err(|e| format!("could not serialise the figure: {e}"))?;
    let mut top = serde_json::Map::new();
    top.insert("qufig".into(), serde_json::Value::from(VERSION));
    top.insert("figure".into(), figure);
    serde_json::to_string(&serde_json::Value::Object(top)).map_err(|e| format!("could not serialise the figure: {e}"))
}

/// Parse `.qufig` text back into a [`Figure`].
pub fn from_str(text: &str) -> Result<Figure, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("not a valid .qufig file (the JSON is damaged: {e})"))?;
    let serde_json::Value::Object(mut top) = v else {
        return Err("not a .qufig file (expected a JSON object with a \"qufig\" version)".into());
    };
    let version = match top.get("qufig") {
        Some(serde_json::Value::Number(n)) => n.as_u64(),
        Some(_) => None,
        None => return Err("not a .qufig file (no \"qufig\" version key)".into()),
    };
    match version {
        Some(VERSION) => {}
        Some(other) => {
            return Err(format!(
                "this .qufig file is format version {other}, but this build of Qu reads version {VERSION} only -- \
                 it was written by a newer Qu; upgrade Qu to open it"
            ))
        }
        None => return Err("not a valid .qufig file (the \"qufig\" version is not a whole number)".into()),
    }
    let Some(figure) = top.remove("figure") else {
        return Err("damaged .qufig file: no \"figure\" object".into());
    };
    if let Some(extra) = top.keys().find(|k| k.as_str() != "qufig") {
        return Err(format!("damaged .qufig file: unexpected top-level key \"{extra}\""));
    }
    serde_json::from_value(figure).map_err(|e| format!("damaged .qufig file: {e}"))
}

/// serde adapter (`#[serde(with = "crate::qufig::nf")]`) for any field whose
/// type is built from `f64`: `f64`, `Option<f64>`, `Vec<f64>`, `(f64, f64)`,
/// `Option<(f64, f64)>`, `Vec<(f64, f64)>`. The only change from the default
/// is that `NaN` and the infinities survive.
pub mod nf {
    use serde::de::{DeserializeSeed, Deserializer, Error, SeqAccess, Visitor};
    use serde::ser::{SerializeSeq, SerializeTuple, Serializer};
    use serde::Serialize;
    use std::fmt;
    use std::marker::PhantomData;

    pub trait Nf: Sized {
        fn ser<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error>;
        fn de<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error>;
    }

    pub fn serialize<T: Nf, S: Serializer>(v: &T, s: S) -> Result<S::Ok, S::Error> {
        v.ser(s)
    }

    pub fn deserialize<'de, T: Nf, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
        T::de(d)
    }

    struct W<'a, T>(&'a T);
    impl<T: Nf> Serialize for W<'_, T> {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            self.0.ser(s)
        }
    }

    struct Seed<T>(PhantomData<T>);
    impl<'de, T: Nf> DeserializeSeed<'de> for Seed<T> {
        type Value = T;
        fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<T, D::Error> {
            T::de(d)
        }
    }

    impl Nf for f64 {
        fn ser<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            if self.is_finite() {
                s.serialize_f64(*self)
            } else if self.is_nan() {
                s.serialize_str("NaN")
            } else if *self > 0.0 {
                s.serialize_str("inf")
            } else {
                s.serialize_str("-inf")
            }
        }
        fn de<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
            struct V;
            impl Visitor<'_> for V {
                type Value = f64;
                fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                    f.write_str("a number, or \"NaN\" / \"inf\" / \"-inf\"")
                }
                fn visit_f64<E: Error>(self, v: f64) -> Result<f64, E> {
                    Ok(v)
                }
                fn visit_i64<E: Error>(self, v: i64) -> Result<f64, E> {
                    Ok(v as f64)
                }
                fn visit_u64<E: Error>(self, v: u64) -> Result<f64, E> {
                    Ok(v as f64)
                }
                fn visit_str<E: Error>(self, v: &str) -> Result<f64, E> {
                    match v {
                        "NaN" => Ok(f64::NAN),
                        "inf" => Ok(f64::INFINITY),
                        "-inf" => Ok(f64::NEG_INFINITY),
                        other => Err(E::custom(format!("`{other}` is not a number"))),
                    }
                }
            }
            d.deserialize_any(V)
        }
    }

    impl<T: Nf> Nf for Option<T> {
        fn ser<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            match self {
                Some(v) => s.serialize_some(&W(v)),
                None => s.serialize_none(),
            }
        }
        fn de<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V<T>(PhantomData<T>);
            impl<'de, T: Nf> Visitor<'de> for V<T> {
                type Value = Option<T>;
                fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                    f.write_str("a value or null")
                }
                fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
                    Ok(None)
                }
                fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
                    Ok(None)
                }
                fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
                    T::de(d).map(Some)
                }
            }
            d.deserialize_option(V(PhantomData))
        }
    }

    impl<T: Nf> Nf for Vec<T> {
        fn ser<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            let mut seq = s.serialize_seq(Some(self.len()))?;
            for v in self {
                seq.serialize_element(&W(v))?;
            }
            seq.end()
        }
        fn de<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V<T>(PhantomData<T>);
            impl<'de, T: Nf> Visitor<'de> for V<T> {
                type Value = Vec<T>;
                fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                    f.write_str("a list")
                }
                fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Vec<T>, A::Error> {
                    let mut out = Vec::with_capacity(a.size_hint().unwrap_or(0).min(1 << 20));
                    while let Some(v) = a.next_element_seed(Seed::<T>(PhantomData))? {
                        out.push(v);
                    }
                    Ok(out)
                }
            }
            d.deserialize_seq(V(PhantomData))
        }
    }

    impl<A: Nf, B: Nf> Nf for (A, B) {
        fn ser<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            let mut t = s.serialize_tuple(2)?;
            t.serialize_element(&W(&self.0))?;
            t.serialize_element(&W(&self.1))?;
            t.end()
        }
        fn de<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V<A, B>(PhantomData<(A, B)>);
            impl<'de, A: Nf, B: Nf> Visitor<'de> for V<A, B> {
                type Value = (A, B);
                fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                    f.write_str("a pair")
                }
                fn visit_seq<S: SeqAccess<'de>>(self, mut s: S) -> Result<(A, B), S::Error> {
                    let a = s
                        .next_element_seed(Seed::<A>(PhantomData))?
                        .ok_or_else(|| Error::invalid_length(0, &"a pair"))?;
                    let b = s
                        .next_element_seed(Seed::<B>(PhantomData))?
                        .ok_or_else(|| Error::invalid_length(1, &"a pair"))?;
                    Ok((a, b))
                }
            }
            d.deserialize_tuple(2, V(PhantomData))
        }
    }
}
