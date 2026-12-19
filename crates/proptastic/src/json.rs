//! A model's JSON (decision 33, the `modelJson` binding, E15): serde's data model, written and read
//! by proptastic's own JSON, never `serde_json`'s, so a value is written the same way in every
//! edition and a model's answer is compared with the code's as JSON values.
//!
//! `#[derive(Serialize)]` needs no attribute: a unit variant is its name, one carrying data
//! `{"Variant": …}`, a struct an object of its fields. Every integer up to `i128` and `u128` is an
//! exact whole number, with no `arbitrary_precision` feature, which Cargo would turn on for your own
//! `serde_json` too; `f32` and `f64` are floating point. serde writes a set as it writes a list, so
//! a set is marked: a field with `#[serde(with = "proptastic::json::set")]`, or a whole answer as
//! [`Set(…)`](crate::Set) (R12). Then a model's array is compared with it as a set: the same
//! members in any order, one given twice counting once.
//!
//! ```
//! use std::collections::BTreeSet;
//!
//! #[derive(serde::Serialize)]
//! struct Desk {
//!     #[serde(with = "proptastic::json::set")]
//!     traders: BTreeSet<String>,
//!     limit: u128,
//! }
//! ```

use std::fmt::Write as _;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

mod read;
mod write;

pub(crate) use read::read;
pub(crate) use write::{untagged, written};

/// The name a set is marked with, as a newtype struct around it: proptastic's JSON writes what's in
/// it as a set, and any other serializer, as serde's own do with a newtype struct, as what's in it.
const SET: &str = "$proptastic::Set";

/// A whole answer that's a set, `Set(holders)`: a model's array is compared with it as a set, the
/// same members in any order, one given twice counting once (R12). serde writes a `HashSet` exactly
/// as a `Vec`, so without it a set is compared as a list, in order.
///
/// # Examples
///
/// ```
/// use std::collections::HashSet;
/// use proptastic::Set;
///
/// let holders: HashSet<&str> = ["alice", "bob"].into();
/// let answer = Set(holders);
/// assert_eq!(answer.0.len(), 2);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Set<T>(pub T);

impl<T: Serialize> Serialize for Set<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        set::serialize(&self.0, serializer)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Set<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        set::deserialize(deserializer).map(Set)
    }
}

/// A field that's a set, for serde's `with`: `#[serde(with = "proptastic::json::set")]`. A
/// model's array is compared with it as a set (R12); any other serializer writes it as serde
/// writes it unmarked, and reads it the same.
pub mod set {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// Writes `value`, any collection serde writes as a list, marked as a set.
    ///
    /// # Errors
    ///
    /// What `serializer` fails with.
    pub fn serialize<T, S>(value: &T, serializer: S) -> Result<S::Ok, S::Error>
    where
        T: Serialize + ?Sized,
        S: Serializer,
    {
        serializer.serialize_newtype_struct(super::SET, value)
    }

    /// Reads the set as serde reads it unmarked.
    ///
    /// # Errors
    ///
    /// What `deserializer` fails with.
    pub fn deserialize<'de, T, D>(deserializer: D) -> Result<T, D::Error>
    where
        T: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        T::deserialize(deserializer)
    }
}

/// A JSON value as a model's protocol carries it: whole numbers exact at any size, as their
/// digits; other numbers as 64-bit floating point; an object's members in the order written; and a
/// set, which is written as an array but compared as a set.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    /// A whole number's digits, with a `-` before them when it's below zero, and no leading zero.
    Whole(String),
    Float(f64),
    Text(String),
    Array(Vec<Json>),
    /// What was marked a set: written as an array, compared as a set.
    Set(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    /// The value as a line of the protocol: compact JSON, nothing between its parts.
    pub(crate) fn line(&self) -> String {
        self.written(",", ":")
    }

    /// The value as a failure shows it to people: JSON, with a space after each comma and colon.
    pub(crate) fn shown(&self) -> String {
        self.written(", ", ": ")
    }

    /// The value written with `comma` between items and `colon` after a key.
    fn written(&self, comma: &str, colon: &str) -> String {
        let mut out = String::new();
        self.write(&mut out, comma, colon);
        out
    }

    fn write(&self, out: &mut String, comma: &str, colon: &str) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Json::Whole(digits) => out.push_str(digits),
            Json::Float(value) => out.push_str(&float(*value)),
            Json::Text(text) => quote(out, text),
            Json::Array(items) | Json::Set(items) => {
                let parts = items.iter().map(|item| item.written(comma, colon));
                out.push_str(&format!("[{}]", parts.collect::<Vec<_>>().join(comma)));
            }
            Json::Object(members) => {
                let parts = members.iter().map(|(key, value)| {
                    let mut member = String::new();
                    quote(&mut member, key);
                    format!("{member}{colon}{}", value.written(comma, colon))
                });
                out.push_str(&format!("{{{}}}", parts.collect::<Vec<_>>().join(comma)));
            }
        }
    }

    /// The member `key` of an object, if this is one and has it.
    pub(crate) fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members
                .iter()
                .rev()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    /// The text of a string, or the value written as JSON when it isn't one.
    pub(crate) fn text(&self) -> String {
        match self {
            Json::Text(text) => text.clone(),
            other => other.line(),
        }
    }

    /// The items of an array, none when this isn't one.
    pub(crate) fn items(&self) -> &[Json] {
        match self {
            Json::Array(items) | Json::Set(items) => items,
            _ => &[],
        }
    }
}

/// Whether the model's answer, as read, is the code's, as written (decision 33): equal, but where
/// the code's is a set, the model's array holds the same members in any order, each counting once;
/// an object's members compared by name, whatever their order.
pub(crate) fn same(model: &Json, code: &Json) -> bool {
    match (model, code) {
        (Json::Array(said) | Json::Set(said), Json::Set(members)) => {
            said.iter()
                .all(|one| members.iter().any(|member| same(one, member)))
                && members
                    .iter()
                    .all(|member| said.iter().any(|one| same(one, member)))
        }
        (Json::Array(said), Json::Array(items)) => {
            said.len() == items.len() && said.iter().zip(items).all(|(one, item)| same(one, item))
        }
        (Json::Object(said), Json::Object(fields)) => {
            names(said) == names(fields)
                && fields.iter().all(|(name, _)| {
                    let both = model.get(name).zip(code.get(name));
                    both.is_some_and(|(one, it)| same(one, it))
                })
        }
        (Json::Float(said), Json::Float(it)) => {
            said.to_bits() == it.to_bits() || both_nan(*said, *it)
        }
        _ => model == code,
    }
}

/// An object's member names, each once, in order.
fn names(members: &[(String, Json)]) -> Vec<&str> {
    let mut names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// Whether both are not a number, which are the same answer, as Java's `Double.equals` holds.
fn both_nan(one: f64, other: f64) -> bool {
    one.is_nan() && other.is_nan()
}

/// A floating point number as Java writes a `double`: always with a point or an exponent, so it's
/// read back as one; `NaN`, as Rust's `Debug` writes it too, and `Infinity` as Java spells it.
fn float(value: f64) -> String {
    if value == f64::INFINITY {
        "Infinity".to_string()
    } else if value == f64::NEG_INFINITY {
        "-Infinity".to_string()
    } else {
        format!("{value:?}")
    }
}

/// `text` as a JSON string: quoted, with `"`, `\`, the line breaks and tab escaped, and what a
/// reader couldn't see as `\u` and its UTF-16 code units (decision 101).
fn quote(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if proptastic_files::escaping::escaped(c) => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests;
