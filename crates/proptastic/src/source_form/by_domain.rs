//! How a domain writes its values (decision 127): by their type where it's a [`SourceForm`], as
//! proptastic's own domains do; and a list, set, map or option through its parts' domain, so
//! `lists(versions())` is written when `versions()` is, whatever `Version` is. A tuple's are in
//! `domain.rs`, and `.written_as(…)`'s and the combinators' beside them.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

use super::{SourceForm, natural, set_source};
use crate::arbitrary::{Any, Arbitrary};
use crate::domains::{
    Booleans, Bytes, Doubles, Elements, Float, Identifiers, InBase64, InHex, Integer, Integers,
    Matching, Named, NonCanonical, Recursive, Strings,
};
use crate::form::Form;
use crate::internet::{Emails, Hosts, IpAddresses, Urls};
use crate::{Domain, Source, Writes};

/// The body of a [`Writes`] that writes a domain's values, of type `$value`, by their type, as
/// [`SourceForm`] writes them; `$this` is the impl's `self`.
macro_rules! writes_by_type {
    ($this:tt, $value:ty) => {
        fn shown(&$this, value: &$value) -> $crate::form::Form {
            $crate::SourceForm::shown(value)
        }

        fn source(&$this, value: &$value) -> Option<$crate::form::Form> {
            $crate::SourceForm::pinned(value)
        }

        fn unnamed(&$this, value: &$value, shapes: &mut Vec<String>) {
            $crate::SourceForm::unnamed(value, shapes);
        }

        fn byte_string(&$this, items: &[$value]) -> Option<String> {
            <$value as $crate::SourceForm>::byte_string(items)
        }
    };
}

pub(crate) use writes_by_type;

/// Each domain writes its values by their type.
macro_rules! by_type {
    ($([$($generics:tt)*] $domain:ty => $value:ty),* $(,)?) => {$(
        impl<$($generics)*> Writes<$value> for $domain {
            writes_by_type!(self, $value);
        }
    )*};
}

by_type!(
    [T: Integer + SourceForm] Integers<T> => T,
    [T: Float + SourceForm] Doubles<T> => T,
    [] Strings => String,
    [] Matching => String,
    [] Identifiers => String,
    [] InBase64 => String,
    [] InHex => String,
    [] NonCanonical => String,
    [] Booleans => bool,
    [] Bytes => Vec<u8>,
    [] IpAddresses => IpAddr,
    [S: AsRef<str>, D: Domain<S>] Hosts<D, S> => String,
    [S: AsRef<str>, H: Domain<S>] Emails<H, S> => String,
    [S: AsRef<str>, H: Domain<S>] Urls<H, S> => String,
    [T: Clone + SourceForm] Elements<T> => T,
    [T: Arbitrary + SourceForm, ] Any<T> => T,
    [T: SourceForm, F: Fn(&mut Source) -> T] Named<F> => T,
    [T: SourceForm] Recursive<T> => T,
    [] () => (),
);

/// `items` as a `Vec` written through `domain`: a byte string where its values have one, else
/// `vec![…]`; none if any item has no source.
pub(crate) fn list_source<T>(domain: &impl Writes<T>, items: &[T]) -> Option<Form> {
    if let Some(bytes) = domain.byte_string(items) {
        return Some(Form::text(format!("{bytes}.to_vec()")));
    }
    let sources = items.iter().map(|item| domain.source(item));
    Some(Form::call("vec![", sources.collect::<Option<_>>()?, "]"))
}

/// `items` as a failure shows a `Vec` of them: a byte string where its values have one, else
/// `[…]`.
pub(crate) fn list_shown<T>(domain: &impl Writes<T>, items: &[T]) -> Form {
    match domain.byte_string(items) {
        Some(bytes) => Form::text(format!("{bytes}.to_vec()")),
        None => Form::call(
            "[",
            items.iter().map(|item| domain.shown(item)).collect(),
            "]",
        ),
    }
}

/// A set's items in a stable order, by how `domain` shows each (B16).
pub(crate) fn in_order<'a, T>(domain: &impl Writes<T>, set: &'a HashSet<T>) -> Vec<&'a T> {
    let mut keyed: Vec<(String, &T)> = set
        .iter()
        .map(|item| (domain.shown(item).flat(), item))
        .collect();
    keyed.sort_by(|(a, _), (b, _)| natural(a, b));
    keyed.into_iter().map(|(_, item)| item).collect()
}

/// A set written through `domain`: `HashSet::from([…])`; none if any item has no source.
pub(crate) fn set_written<T>(domain: &impl Writes<T>, set: &HashSet<T>) -> Option<Form> {
    let items = in_order(domain, set)
        .into_iter()
        .map(|item| domain.source(item));
    set_source("HashSet", items.collect::<Option<_>>()?)
}

/// A set as a failure shows it, `{…}`, its items in a stable order.
pub(crate) fn set_shown<T>(domain: &impl Writes<T>, set: &HashSet<T>) -> Form {
    let items = in_order(domain, set)
        .into_iter()
        .map(|item| domain.shown(item));
    Form::call("{", items.collect(), "}")
}

/// A map's entries in a stable order, by how `keys` shows each key (B16).
pub(crate) fn entries_in_order<'a, K, V>(
    keys: &impl Writes<K>,
    map: &'a HashMap<K, V>,
) -> Vec<(&'a K, &'a V)> {
    let mut keyed: Vec<(String, (&K, &V))> = map
        .iter()
        .map(|entry| (keys.shown(entry.0).flat(), entry))
        .collect();
    keyed.sort_by(|(a, _), (b, _)| natural(a, b));
    keyed.into_iter().map(|(_, entry)| entry).collect()
}

/// A map written through its keys' and values' domains: `HashMap::from([(k, v), …])`; none if any
/// part has no source.
pub(crate) fn map_written<K, V>(
    keys: &impl Writes<K>,
    values: &impl Writes<V>,
    map: &HashMap<K, V>,
) -> Option<Form> {
    let entries = entries_in_order(keys, map).into_iter().map(|(key, value)| {
        let pair = vec![keys.source(key)?, values.source(value)?];
        Some(Form::call("(", pair, ")"))
    });
    set_source("HashMap", entries.collect::<Option<_>>()?)
}

/// A map as a failure shows it, `{k: v, …}`, its entries in a stable order.
pub(crate) fn map_shown<K, V>(
    keys: &impl Writes<K>,
    values: &impl Writes<V>,
    map: &HashMap<K, V>,
) -> Form {
    let entries = entries_in_order(keys, map)
        .into_iter()
        .map(|(key, value)| Form::entry(keys.shown(key), values.shown(value)));
    Form::call("{", entries.collect(), "}")
}

#[cfg(test)]
mod tests;
