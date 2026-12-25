//! [`SourceForm`], how a failure writes a value twice over (decision 30): for people on the
//! counterexample line, `[0, i32::MIN]`, and as the Rust source that builds it on the pin line,
//! `vec![0_i32, i32::MIN]`, so the line compiles where it's pasted (the `literals` binding, E6).
//! `Debug` isn't enough for either: a `Vec` debugs as `[0, 0]`, a `String` lacks its
//! `.to_string()`, and a `HashMap` debugs in a different order each run.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Debug;

use proptastic_files::escaping;

use crate::form::Form;

#[cfg(feature = "num-bigint")]
mod big_int;
pub(crate) mod by_domain;
mod decimal;
mod standard;
pub(crate) mod whole;
pub(crate) mod written;

/// A value a failure can write: for people, and as the Rust source that builds it. proptastic's
/// own types are, and `#[derive(SourceForm)]` makes a struct or an enum one, written as its
/// literal, `Order { held: 0_i64, … }` or `Side::Buy`.
///
/// `impl SourceForm for Opaque {}` says a type has no source form: the failure shows it by its
/// `Debug`, and pins the seed instead, `pin it: .seed(0x…)  // no source form for this input`.
///
/// Another crate's type can't be one, as the orphan rule keeps a test crate from implementing a
/// trait of proptastic's for it: its domain says how to write it instead,
/// [`.written_as(…)`](crate::Domain::written_as), and a property over it asks only that it's
/// `Debug` ([`Writes`](crate::Writes)). A newtype of your own still works.
///
/// # Examples
///
/// ```
/// use proptastic::{Form, SourceForm};
///
/// #[derive(Debug)]
/// struct Cents(u64);
///
/// impl SourceForm for Cents {
///     fn source_form(&self) -> Option<Form> {
///         Some(Form::text(format!("Cents::parse(\"{}\")", self.0)))
///     }
/// }
///
/// assert_eq!(Cents(250).source_form().unwrap().flat(), "Cents::parse(\"250\")");
/// ```
pub trait SourceForm: Debug {
    /// The Rust source that builds this value, or `None` when it has none.
    fn source_form(&self) -> Option<Form> {
        None
    }

    /// The Rust source a pin line writes this value as: as its domain's `.written_as(…)` said, when
    /// one did, else its [`source_form`](SourceForm::source_form) (decision 95).
    #[doc(hidden)]
    fn pinned(&self) -> Option<Form> {
        match written::noted(std::any::type_name::<Self>(), || format!("{self:?}")) {
            Some(source) => source,
            None => self.source_form(),
        }
    }

    /// The value as a failure shows it to people: numbers as written, `50`, strings quoted and
    /// escaped. Its `Debug` unless said.
    fn shown(&self) -> Form {
        Form::text(said(self))
    }

    /// The value's type as Rust names it, so two draws of one type can be said one by the other,
    /// `b = a` (decision 193).
    #[doc(hidden)]
    fn kind(&self) -> &'static str {
        std::any::type_name::<Self>()
    }

    /// Adds each type in this value, at any depth, whose source form doesn't name its fields,
    /// as its declaration reads, `Point(i64, i64)`, in the order they first appear (decision 35).
    #[doc(hidden)]
    fn unnamed(&self, shapes: &mut Vec<String>) {
        let _ = shapes;
    }

    /// The draws a tuple holds, each one apart; anything else is one draw.
    #[doc(hidden)]
    fn draws(&self) -> Vec<&dyn SourceForm>
    where
        Self: Sized,
    {
        vec![self]
    }

    /// The value as a plain kind of value, which a TLA+ spec's `last` compares a step's argument
    /// with: a whole number, text, a boolean, a list, a set or a map, or an enum's unit variant as
    /// the text of its name; none when its kind isn't one of these, as a float's or a struct's, and a
    /// spec then never matches it.
    #[doc(hidden)]
    fn plain(&self) -> Option<Plain> {
        None
    }

    /// A `Vec` of these written as a literal of its own, where the type has one: bytes as a byte
    /// string (decision 93). Any other `Vec` is `vec![…]`.
    #[doc(hidden)]
    fn byte_string(items: &[Self]) -> Option<String>
    where
        Self: Sized,
    {
        let _ = items;
        None
    }
}

/// A value as a TLA+ spec's `last` compares a step's argument with it: each kind compared only
/// with its own, so `"1"` is never `1`, nor `"true"` `true` (decision 133, and the `tlaValues`
/// binding, E30).
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plain {
    /// A whole number, by its digits.
    Whole(String),
    /// A string, or an enum's unit variant by its name.
    Text(String),
    Bool(bool),
    /// A list, in order.
    List(Vec<Plain>),
    /// A set, in any order.
    Set(Vec<Plain>),
    /// A map's entries, in any order: a TLA+ function or a record, by its keys' text.
    Map(Vec<(Plain, Plain)>),
}

/// Each of `items` as a plain value, none when one has no plain kind.
fn plains<'a, T: SourceForm + 'a>(items: impl Iterator<Item = &'a T>) -> Option<Vec<Plain>> {
    items.map(SourceForm::plain).collect()
}

/// Each of `entries` as plain values, none when a key or a value has no plain kind.
fn plain_entries<'a, K: SourceForm + 'a, V: SourceForm + 'a>(
    entries: impl Iterator<Item = (&'a K, &'a V)>,
) -> Option<Vec<(Plain, Plain)>> {
    entries
        .map(|(key, value)| Some((key.plain()?, value.plain()?)))
        .collect()
}

/// Adds `shape` to `shapes` unless it's there, so each type is named once, where it first appears.
#[doc(hidden)]
pub fn unnamed_shape(shapes: &mut Vec<String>, shape: &str) {
    if !shapes.iter().any(|seen| seen == shape) {
        shapes.push(shape.to_string());
    }
}

/// The [`whole::Width`] of each integer type, and its number as a [`whole::Whole`], for the
/// forms decision 188 writes it in.
macro_rules! whole {
    ($integer:ident, $min:expr, $whole:expr) => {
        impl SourceForm for $integer {
            fn source_form(&self) -> Option<Form> {
                Some(Form::text(whole::source(
                    $whole(*self),
                    width!($integer, $min),
                )))
            }

            fn shown(&self) -> Form {
                whole::shown($whole(*self), width!($integer, $min))
            }

            fn plain(&self) -> Option<Plain> {
                Some(Plain::Whole(self.to_string()))
            }
        }
    };
}

macro_rules! width {
    ($integer:ident, $min:expr) => {
        whole::Width {
            name: stringify!($integer),
            bits: $integer::BITS,
            max: $integer::MAX as u128,
            min: $min,
        }
    };
}

macro_rules! signed {
    ($($integer:ident),*) => {$(
        whole!($integer, $integer::MIN.unsigned_abs() as u128, |number: $integer| {
            whole::Whole { negative: number < 0, magnitude: number.unsigned_abs() as u128 }
        });
    )*};
}

macro_rules! unsigned {
    ($($integer:ident),*) => {$(
        whole!($integer, 0, |number: $integer| {
            whole::Whole { negative: false, magnitude: number as u128 }
        });
    )*};
}

signed!(i8, i16, i32, i64, i128, isize);
unsigned!(u16, u32, u64, u128, usize);

/// A byte alone is a number, `255_u8`; a `Vec` of them is a byte string, every byte escaped in hex,
/// `b"\xca\xfe".to_vec()`, on the counterexample line and the pin line alike.
impl SourceForm for u8 {
    fn source_form(&self) -> Option<Form> {
        Some(Form::text(format!("{self}_u8")))
    }

    fn plain(&self) -> Option<Plain> {
        Some(Plain::Whole(self.to_string()))
    }

    fn shown(&self) -> Form {
        Form::text(self.to_string())
    }

    fn byte_string(bytes: &[u8]) -> Option<String> {
        let escaped: String = bytes.iter().map(|byte| format!("\\x{byte:02x}")).collect();
        Some(format!("b\"{escaped}\""))
    }
}

macro_rules! floats {
    ($($float:ident),*) => {$(
        impl SourceForm for $float {
            fn source_form(&self) -> Option<Form> {
                Some(Form::text(if self.is_nan() {
                    concat!(stringify!($float), "::NAN").to_string()
                } else if *self == $float::INFINITY {
                    concat!(stringify!($float), "::INFINITY").to_string()
                } else if *self == $float::NEG_INFINITY {
                    concat!(stringify!($float), "::NEG_INFINITY").to_string()
                } else {
                    format!(concat!("{:?}_", stringify!($float)), self)
                }))
            }

            /// As every edition prints it: the infinities `Infinity` and `-Infinity`, as Java
            /// does, where Rust's `Debug` writes `inf`, and a finite value as
            /// Java 19 writes it, `1.0E-5` where `Debug` writes `1e-5`.
            fn shown(&self) -> Form {
                let sign = if self.is_sign_negative() { "-" } else { "" };
                Form::text(if self.is_infinite() {
                    format!("{sign}Infinity")
                } else if self.is_nan() || *self == 0.0 {
                    format!("{self:?}")
                } else {
                    format!("{sign}{}", decimal::written(self.abs()))
                })
            }
        }
    )*};
}

floats!(f64, f32);

impl SourceForm for bool {
    fn source_form(&self) -> Option<Form> {
        Some(self.shown())
    }

    fn plain(&self) -> Option<Plain> {
        Some(Plain::Bool(*self))
    }

    fn shown(&self) -> Form {
        Form::text(self.to_string())
    }
}

impl SourceForm for () {
    fn source_form(&self) -> Option<Form> {
        Some(self.shown())
    }

    fn shown(&self) -> Form {
        Form::text("()")
    }

    /// No draws: a step that takes nothing shows as `reset()`.
    fn draws(&self) -> Vec<&dyn SourceForm> {
        Vec::new()
    }
}

impl SourceForm for char {
    fn source_form(&self) -> Option<Form> {
        Some(self.shown())
    }

    fn shown(&self) -> Form {
        let mut out = String::from('\'');
        escaped(&mut out, *self, '\'');
        out.push('\'');
        Form::text(out)
    }
}

impl SourceForm for &str {
    fn source_form(&self) -> Option<Form> {
        Some(self.shown())
    }

    fn plain(&self) -> Option<Plain> {
        Some(Plain::Text((*self).to_string()))
    }

    fn shown(&self) -> Form {
        Form::text(quoted(self))
    }
}

impl SourceForm for String {
    fn source_form(&self) -> Option<Form> {
        Some(Form::text(format!("{}.to_string()", quoted(self))))
    }

    fn plain(&self) -> Option<Plain> {
        Some(Plain::Text(self.clone()))
    }

    fn shown(&self) -> Form {
        Form::text(quoted(self))
    }
}

impl<T: SourceForm> SourceForm for Vec<T> {
    fn source_form(&self) -> Option<Form> {
        if let Some(bytes) = byte_vec(self) {
            return Some(bytes);
        }
        Some(Form::call("vec![", sources(self.iter())?, "]"))
    }

    fn shown(&self) -> Form {
        byte_vec(self).unwrap_or_else(|| Form::call("[", self.iter().map(T::shown).collect(), "]"))
    }

    fn plain(&self) -> Option<Plain> {
        plains(self.iter()).map(Plain::List)
    }

    fn unnamed(&self, shapes: &mut Vec<String>) {
        self.iter().for_each(|item| item.unnamed(shapes));
    }
}

impl<T: SourceForm> SourceForm for Option<T> {
    fn source_form(&self) -> Option<Form> {
        match self {
            Some(inner) => Some(Form::call("Some(", vec![inner.pinned()?], ")")),
            None => Some(Form::text("None")),
        }
    }

    fn shown(&self) -> Form {
        match self {
            Some(inner) => Form::call("Some(", vec![inner.shown()], ")"),
            None => Form::text("None"),
        }
    }

    fn unnamed(&self, shapes: &mut Vec<String>) {
        if let Some(inner) = self {
            inner.unnamed(shapes);
        }
    }
}

impl<T: SourceForm> SourceForm for Box<T> {
    fn source_form(&self) -> Option<Form> {
        Some(Form::call("Box::new(", vec![(**self).pinned()?], ")"))
    }

    fn shown(&self) -> Form {
        (**self).shown()
    }

    fn unnamed(&self, shapes: &mut Vec<String>) {
        (**self).unnamed(shapes);
    }

    fn plain(&self) -> Option<Plain> {
        (**self).plain()
    }
}

impl<T: SourceForm> SourceForm for BTreeSet<T> {
    fn source_form(&self) -> Option<Form> {
        set_source("BTreeSet", sources(self.iter())?)
    }

    fn plain(&self) -> Option<Plain> {
        plains(self.iter()).map(Plain::Set)
    }

    fn shown(&self) -> Form {
        Form::call("{", self.iter().map(T::shown).collect(), "}")
    }

    fn unnamed(&self, shapes: &mut Vec<String>) {
        self.iter().for_each(|item| item.unnamed(shapes));
    }
}

impl<K: SourceForm, V: SourceForm> SourceForm for BTreeMap<K, V> {
    fn source_form(&self) -> Option<Form> {
        set_source("BTreeMap", entry_sources(self.iter())?)
    }

    fn shown(&self) -> Form {
        Form::call("{", self.iter().map(shown_entry).collect(), "}")
    }

    fn plain(&self) -> Option<Plain> {
        plain_entries(self.iter()).map(Plain::Map)
    }

    fn unnamed(&self, shapes: &mut Vec<String>) {
        for (key, value) in self {
            key.unnamed(shapes);
            value.unnamed(shapes);
        }
    }
}

/// A set's items in a stable order, so a seed's failure reads the same byte for byte each run: by
/// how each is shown, a number's digits by their value.
impl<T: SourceForm, S> SourceForm for HashSet<T, S> {
    fn source_form(&self) -> Option<Form> {
        set_source("HashSet", sources(in_order(self.iter()).into_iter())?)
    }

    fn plain(&self) -> Option<Plain> {
        plains(self.iter()).map(Plain::Set)
    }

    fn shown(&self) -> Form {
        let items = in_order(self.iter()).into_iter().map(T::shown).collect();
        Form::call("{", items, "}")
    }

    fn unnamed(&self, shapes: &mut Vec<String>) {
        in_order(self.iter())
            .into_iter()
            .for_each(|item| item.unnamed(shapes));
    }
}

/// A map's entries in a stable order, by how each key is shown.
impl<K: SourceForm, V: SourceForm, S> SourceForm for HashMap<K, V, S> {
    fn source_form(&self) -> Option<Form> {
        set_source(
            "HashMap",
            entry_sources(entries_in_order(self).into_iter())?,
        )
    }

    fn plain(&self) -> Option<Plain> {
        plain_entries(self.iter()).map(Plain::Map)
    }

    fn shown(&self) -> Form {
        let entries = entries_in_order(self)
            .into_iter()
            .map(shown_entry)
            .collect();
        Form::call("{", entries, "}")
    }

    fn unnamed(&self, shapes: &mut Vec<String>) {
        for (key, value) in entries_in_order(self) {
            key.unnamed(shapes);
            value.unnamed(shapes);
        }
    }
}

/// `items` as a byte string made a `Vec`, `b"\x00".to_vec()`, where they're bytes.
fn byte_vec<T: SourceForm>(items: &[T]) -> Option<Form> {
    T::byte_string(items).map(|literal| Form::text(format!("{literal}.to_vec()")))
}

/// Each item's source, or `None` if any has none.
fn sources<'a, T: SourceForm + 'a>(items: impl Iterator<Item = &'a T>) -> Option<Vec<Form>> {
    items.map(T::pinned).collect()
}

/// Each entry's source as a pair, `(1_i64, true)`, or `None` if any part has none.
fn entry_sources<'a, K: SourceForm + 'a, V: SourceForm + 'a>(
    entries: impl Iterator<Item = (&'a K, &'a V)>,
) -> Option<Vec<Form>> {
    entries
        .map(|(key, value)| {
            let pair = vec![key.pinned()?, value.pinned()?];
            Some(Form::call("(", pair, ")"))
        })
        .collect()
}

/// `Kind::new()` when empty, else `Kind::from([…])`.
pub(crate) fn set_source(kind: &str, items: Vec<Form>) -> Option<Form> {
    Some(if items.is_empty() {
        Form::text(format!("{kind}::new()"))
    } else {
        let array = Form::call("[", items, "]");
        Form::call(format!("{kind}::from("), vec![array], ")")
    })
}

/// `key: value`, as a map's `Debug` shows an entry.
fn shown_entry<K: SourceForm, V: SourceForm>((key, value): (&K, &V)) -> Form {
    Form::entry(key.shown(), value.shown())
}

/// `items` in a stable order: by how each is shown.
fn in_order<'a, T: SourceForm>(items: impl Iterator<Item = &'a T>) -> Vec<&'a T> {
    let mut keyed: Vec<(String, &T)> = items.map(|item| (item.shown().flat(), item)).collect();
    keyed.sort_by(|(a, _), (b, _)| natural(a, b));
    keyed.into_iter().map(|(_, item)| item).collect()
}

/// A map's entries in a stable order: by how each key is shown.
fn entries_in_order<K: SourceForm, V: SourceForm, S>(map: &HashMap<K, V, S>) -> Vec<(&K, &V)> {
    let mut keyed: Vec<(String, (&K, &V))> = map
        .iter()
        .map(|entry| (entry.0.shown().flat(), entry))
        .collect();
    keyed.sort_by(|(a, _), (b, _)| natural(a, b));
    keyed.into_iter().map(|(_, entry)| entry).collect()
}

/// `a` against `b` as a person orders them: runs of digits by their value, so `2` comes before
/// `10`, and the rest character by character.
pub(crate) fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let (Some(x), Some(y)) = (a.chars().next(), b.chars().next()) else {
            return a.len().cmp(&b.len());
        };
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let (number_a, rest_a) = digits(a);
            let (number_b, rest_b) = digits(b);
            let by_value = number_a
                .len()
                .cmp(&number_b.len())
                .then(number_a.cmp(number_b));
            if by_value.is_ne() {
                return by_value;
            }
            (a, b) = (rest_a, rest_b);
        } else if x != y {
            return x.cmp(&y);
        } else {
            (a, b) = (&a[x.len_utf8()..], &b[y.len_utf8()..]);
        }
    }
}

/// The run of digits `text` starts with, its leading zeros dropped, and what follows it.
fn digits(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (run, rest) = text.split_at(end);
    let trimmed = run.trim_start_matches('0');
    (trimmed, rest)
}

macro_rules! tuples {
    ($(($($part:ident $index:tt),+)),*) => {$(
        impl<$($part: SourceForm),+> SourceForm for ($($part,)+) {
            fn source_form(&self) -> Option<Form> {
                let parts = vec![$(self.$index.pinned()?),+];
                Some(tuple(parts))
            }

            fn shown(&self) -> Form {
                tuple(vec![$(self.$index.shown()),+])
            }

            fn unnamed(&self, shapes: &mut Vec<String>) {
                $(self.$index.unnamed(shapes);)+
            }

            fn draws(&self) -> Vec<&dyn SourceForm> {
                vec![$(&self.$index),+]
            }
        }
    )*};
}

tuples!(
    (A 0),
    (A 0, B 1),
    (A 0, B 1, C 2),
    (A 0, B 1, C 2, D 3),
    (A 0, B 1, C 2, D 3, E 4),
    (A 0, B 1, C 2, D 3, E 4, F 5)
);

/// `(a, b)`, or `(a,)` for a tuple of one.
pub(crate) fn tuple(parts: Vec<Form>) -> Form {
    let close = if parts.len() == 1 { ",)" } else { ")" };
    Form::call("(", parts, close)
}

/// `text` as a Rust string literal: quotes, backslashes and the characters a reader can't see
/// escaped, so a drawn string can't reorder or hide what a person or an agent reads (decision 17):
/// those the contract's Unicode version says (decision 101), as `\u{202e}` (E7), never as `char`'s
/// methods or `str`'s `Debug` would.
pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::from('"');
    text.chars().for_each(|c| escaped(&mut out, c, '"'));
    out.push('"');
    out
}

/// `value` as its `Debug` says it, on one line, what a reader can't see escaped as [`quoted`] escapes
/// it: a derived `Debug` escapes most of it already, and one written by hand may escape none. Its
/// quotes and backslashes stay as it wrote them.
pub(crate) fn said(value: &(impl Debug + ?Sized)) -> String {
    let mut out = String::new();
    for c in format!("{value:?}").chars() {
        match c {
            '\\' | '"' => out.push(c),
            _ => escaped(&mut out, c, '"'),
        }
    }
    out
}

/// `c` as it reads inside a literal closed by `quote`.
fn escaped(out: &mut String, c: char, quote: char) {
    match c {
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        '\t' => out.push_str("\\t"),
        '\r' => out.push_str("\\r"),
        _ if c == quote => {
            out.push('\\');
            out.push(c);
        }
        _ if escaping::escaped(c) => out.push_str(&format!("\\u{{{:x}}}", u32::from(c))),
        _ => out.push(c),
    }
}

#[cfg(test)]
mod tests;
