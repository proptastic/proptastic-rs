//! The domains proptastic draws from, and the types their functions return: numbers, strings,
//! byte strings, sizes, collections, picks, identifiers with a check, decimals behind the
//! `rust_decimal` feature, UUIDs behind the `uuid` feature, and domains made from others. The
//! functions themselves are at the crate's root, `proptastic::integers`, as the
//! contract's words.

pub mod alphabets;
mod bytes;
mod collections;
mod combinators;
#[cfg(feature = "rust_decimal")]
mod decimals;
mod doubles;
mod identifiers;
mod integers;
mod picks;
mod sizes;
mod strings;
#[cfg(feature = "uuid")]
mod uuids;
mod whole;

pub use crate::arbitrary::Any;
pub use bytes::{Bytes, InBase64, InHex, NonCanonical, bytes};
pub use collections::{Lists, Maps, Optionals, Sets, lists, maps, optionals, sets};
pub use combinators::{Edges, Filter, FlatMap, Map, Named, Tuple, WrittenAs, domain, domain_of};
#[cfg(feature = "rust_decimal")]
pub use decimals::{Decimals, decimals};
pub use doubles::{Doubles, Float, doubles, floats};
pub use identifiers::{Identifiers, ibans, isbns, isins, luhn_numbers};
pub use integers::{Integer, Integers, integers};
pub use picks::{Booleans, Elements, OneOf, Weighted, booleans, elements, one_of, weighted};
pub use sizes::{Bound, Size, at_least, at_most, greater_than, less_than};
pub use strings::{Alphabets, Matching, Strings, strings};
pub(crate) use strings::{BOUND as CHARACTER_BOUND, Characters, EVERYDAY, char_at};
#[cfg(feature = "uuid")]
pub use uuids::{Uuids, uuids};

// What `any::<T>()` draws its collections and enums by, as these domains draw theirs.
pub(crate) use picks::drawn as picked;
pub(crate) use sizes::{MAX, MORE};
pub(crate) use whole::Whole;

/// What `domain` draws from `text`'s choices, and the choices it drew, as their text.
#[cfg(test)]
pub(crate) fn replayed<T>(domain: impl crate::IntoDomain<T>, text: &str) -> (T, String) {
    let choices = proptastic_files::choices::Choices::parse(text).unwrap();
    let mut source = crate::Source::replay(&choices);
    let value = source.draw(domain);
    (value, source.choices().text().to_string())
}

/// `count` values `domain` draws at random from `seed`.
#[cfg(test)]
pub(crate) fn sampled<T>(domain: impl crate::IntoDomain<T>, seed: u64, count: usize) -> Vec<T> {
    let domain = domain.into_domain();
    let mut source = crate::Source::random(seed);
    (0..count).map(|_| source.draw(&domain)).collect()
}
