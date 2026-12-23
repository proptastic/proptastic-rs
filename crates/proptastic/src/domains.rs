//! The domains proptastic draws from, and the types their functions return: numbers, strings,
//! byte strings, sizes, collections, picks, identifiers with a check, lengths of time, dates and
//! times behind the `jiff` feature, decimals behind the `rust_decimal` feature, UUIDs behind the
//! `uuid` feature, and domains made from others. The functions themselves are at the crate's
//! root, `proptastic::integers`.

pub mod alphabets;
#[cfg(feature = "num-bigint")]
mod big_integers;
mod bytes;
mod collections;
mod combinators;
#[cfg(feature = "jiff")]
mod date_times;
#[cfg(feature = "jiff")]
mod dates;
#[cfg(feature = "rust_decimal")]
mod decimals;
mod doubles;
mod durations;
mod excluding;
mod identifiers;
mod instants;
mod integers;
#[cfg(feature = "jiff")]
mod jiff_types;
mod labelled;
mod numerals;
#[cfg(feature = "jiff")]
mod offsets;
mod picks;
mod recursive;
mod sizes;
pub(crate) mod stamps;
mod strings;
#[cfg(feature = "jiff")]
mod times;
#[cfg(feature = "uuid")]
mod uuids;
mod whole;
mod written_range;
#[cfg(feature = "jiff")]
mod zoned;

pub use crate::arbitrary::Any;
#[cfg(feature = "num-bigint")]
pub use big_integers::{BigIntegers, big_integers};
pub use bytes::{Bytes, InBase64, InHex, NonCanonical, bytes};
pub use collections::{Lists, Maps, Optionals, Sets, lists, maps, optionals, sets};
pub use combinators::{Edges, Filter, FlatMap, Map, Named, Tuple, WrittenAs, domain, domain_of};
#[cfg(feature = "jiff")]
pub use date_times::{DateTime, DateTimes, date_times};
#[cfg(feature = "jiff")]
pub use dates::{Date, Dates, dates};
#[cfg(feature = "rust_decimal")]
pub use decimals::{Decimals, decimals};
pub use doubles::{Doubles, Float, doubles, floats};
pub use durations::{Durations, Length, durations};
pub use excluding::{Excluding, IntoExcluding};
pub use identifiers::{Identifiers, ibans, isbns, isins, luhn_numbers};
pub use instants::{Instant, Instants, instants};
pub use integers::{Integer, Integers, integers};
pub use labelled::Labelled;
pub use numerals::{Numerals, numerals};
#[cfg(feature = "jiff")]
pub use offsets::{Offset, Offsets, offsets};
pub use picks::{Booleans, Elements, OneOf, Weighted, booleans, elements, one_of, weighted};
pub use recursive::{Recursive, recursive, recursive_from};
pub use sizes::{Bound, Size, at_least, at_most, greater_than, less_than};
pub use strings::{Alphabets, Matching, Strings, strings};
pub(crate) use strings::{BOUND as CHARACTER_BOUND, Characters, EVERYDAY, char_at};
#[cfg(feature = "jiff")]
pub use times::{TimeOfDay, Times, times};
#[cfg(feature = "uuid")]
pub use uuids::{Uuids, uuids};
#[cfg(feature = "jiff")]
pub use zoned::{InZones, Zone};
#[cfg(feature = "zones")]
pub(crate) use zoned::{is_region, sealed::Placed};

// What `any::<T>()` draws its collections and enums by, as these domains draw theirs.
pub(crate) use picks::drawn as picked;
pub(crate) use sizes::{MAX, MORE};
pub(crate) use whole::Whole;
pub(crate) use written_range::WrittenRange;

/// What `domain` draws from `text`'s choices, and the choices it drew, as their text.
#[cfg(test)]
pub(crate) fn replayed<T>(domain: impl crate::IntoDomain<T>, text: &str) -> (T, String) {
    let choices = proptastic_files::choices::Choices::parse(text).unwrap();
    let mut source = crate::Source::replay(&choices);
    let value = source.draw(domain);
    (value, source.choices().text().to_string())
}

/// A share the catalogue measures: whether a value is one of its, and Java's figure.
#[cfg(test)]
pub(crate) type Measure<'a, T> = (&'a dyn Fn(&T) -> bool, f64);

/// How `drawn` falls into `measures`, each a test and Java's share of the domains catalogue
/// (Java's `docs/src/data/drawing.json`, 40,000 draws from `0x5eed`), each value counted by the
/// first that holds for it: each share within a point of Java's, the noise of 40,000 draws being
/// under a quarter of one.
#[cfg(test)]
pub(crate) fn shares_held<T>(drawn: &[T], measures: &[Measure<'_, T>]) {
    let mut counts = vec![0_u32; measures.len()];
    for value in drawn {
        let first = measures.iter().position(|(holds, _)| holds(value));
        counts[first.unwrap()] += 1;
    }
    for (count, (_, java)) in counts.into_iter().zip(measures) {
        let measured = 100.0 * f64::from(count) / drawn.len() as f64;
        assert!((measured - java).abs() < 1.0, "{measured} against {java}");
    }
}

/// `count` values `domain` draws at random from `seed`.
#[cfg(test)]
pub(crate) fn sampled<T>(domain: impl crate::IntoDomain<T>, seed: u64, count: usize) -> Vec<T> {
    let domain = domain.into_domain();
    let mut source = crate::Source::random(seed);
    (0..count).map(|_| source.draw(&domain)).collect()
}
