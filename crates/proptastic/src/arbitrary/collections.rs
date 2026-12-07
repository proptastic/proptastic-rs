//! `Vec`, `HashSet`, `HashMap`, `BTreeSet` and `BTreeMap` by type: drawn as `lists`, `sets` and
//! `maps` draw them, shortest first, and fewer the deeper they are in a type that holds itself.

use std::any::TypeId;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::Hash;

use super::by_type::Drawn;
use super::{Arbitrary, ByType, Parts};
use crate::Source;
use crate::domains::MAX;
use crate::spans::Label;
use crate::statistics::sizes::Kind;

/// A collection drawn by type: its span's label, how it grows by one, and how big it is.
trait Gathered: Default {
    /// The element's type, whose depth decides how many are drawn.
    type Element: Arbitrary;

    const LABEL: Label;

    /// Its kind, as the sizes statistics name it.
    const KIND: Kind;

    /// Adds one element, its span from `flag`, the choice that said it follows.
    fn add(&mut self, source: &mut Source, flag: usize, by_type: &ByType<'_>);

    /// Where the random draw leans this collection to an edge, writes the edge's plain choices
    /// ahead: only a list of `u16`s has one.
    fn leaned(source: &mut Source) {
        let _ = source;
    }

    fn size(&self) -> usize;
}

/// A collection as `lists(…)` draws one: each element a flag of 1 and the element, ended by a
/// flag of 0, in the collection's span, each element in its own from its flag. A set or a map
/// keeps what's new, and stops at its most elements, 100, as `sets(…)` and `maps(…)` do.
fn gathered<C: Gathered>(source: &mut Source, by_type: &ByType<'_>) -> C {
    let more = by_type.more::<C::Element>();
    let depth = source.sizing();
    let span = source.open(C::LABEL);
    C::leaned(source);
    let mut out = C::default();
    while out.size() < MAX {
        let flag = source.mark();
        if !source.flag(more) {
            break;
        }
        out.add(source, flag, by_type);
    }
    source.unwrite();
    source.close(span);
    source.sized(depth, C::KIND, out.size());
    out
}

/// How often a list of `u16`s is UTF-16 with a surrogate unpaired, at random.
const UNPAIRED: f64 = 1.0 / 8.0;

/// UTF-16 that `String::from_utf16` refuses, a surrogate unpaired: a high half alone, a low half
/// alone, a high half cut from its low one at the end, and a low half left at the start. A `String`
/// can't hold one, so a list of code units is where Rust code meets it (R53, Java's lone
/// surrogates).
pub(super) const UNPAIRED_UNITS: [&[u16]; 4] =
    [&[0xD800], &[0xDFFF], &[0x61, 0xD83D], &[0xDE00, 0x61]];

/// Writes ahead, one list in 8 at random, a list of `UNPAIRED_UNITS` as the plain path draws it:
/// each unit after a flag of 1, its choice the number itself, then the end's flag of 0. So it
/// replays, shrinks and reads in another edition as any list of `u16`s (decision 136).
fn unpaired(source: &mut Source) {
    if let Some(at) = source.lean(UNPAIRED, UNPAIRED_UNITS.len()) {
        let units = UNPAIRED_UNITS[at]
            .iter()
            .flat_map(|&unit| [1, u64::from(unit)]);
        source.write(&units.chain([0]).collect::<Vec<u64>>());
    }
}

impl<T: Arbitrary> Gathered for Vec<T> {
    type Element = T;
    const LABEL: Label = Label::List;
    const KIND: Kind = Kind::List;

    fn add(&mut self, source: &mut Source, flag: usize, by_type: &ByType<'_>) {
        self.push(source.draw_in_at(Label::Element, flag, &Drawn::new(by_type)));
    }

    fn leaned(source: &mut Source) {
        if TypeId::of::<T>() == TypeId::of::<u16>() {
            unpaired(source);
        }
    }

    fn size(&self) -> usize {
        self.len()
    }
}

impl<T: Arbitrary + Eq + Hash> Gathered for HashSet<T> {
    type Element = T;
    const LABEL: Label = Label::Set;
    const KIND: Kind = Kind::Set;

    fn add(&mut self, source: &mut Source, flag: usize, by_type: &ByType<'_>) {
        self.insert(source.draw_in_at(Label::Element, flag, &Drawn::new(by_type)));
    }

    fn size(&self) -> usize {
        self.len()
    }
}

impl<T: Arbitrary + Ord> Gathered for BTreeSet<T> {
    type Element = T;
    const LABEL: Label = Label::Set;
    const KIND: Kind = Kind::Set;

    fn add(&mut self, source: &mut Source, flag: usize, by_type: &ByType<'_>) {
        self.insert(source.draw_in_at(Label::Element, flag, &Drawn::new(by_type)));
    }

    fn size(&self) -> usize {
        self.len()
    }
}

/// A map's entry in its span from `flag`: its key, then its value.
fn entry<K: Arbitrary, V: Arbitrary>(
    source: &mut Source,
    flag: usize,
    by_type: &ByType<'_>,
) -> (K, V) {
    let span = source.open_at(Label::Entry, flag);
    let key = by_type.draw(source);
    let value = by_type.draw(source);
    source.close(span);
    (key, value)
}

impl<K: Arbitrary + Eq + Hash, V: Arbitrary> Gathered for HashMap<K, V> {
    type Element = (K, V);
    const LABEL: Label = Label::Map;
    const KIND: Kind = Kind::Map;

    /// The entry, kept unless its key is here already.
    fn add(&mut self, source: &mut Source, flag: usize, by_type: &ByType<'_>) {
        let (key, value) = entry(source, flag, by_type);
        self.entry(key).or_insert(value);
    }

    fn size(&self) -> usize {
        self.len()
    }
}

impl<K: Arbitrary + Ord, V: Arbitrary> Gathered for BTreeMap<K, V> {
    type Element = (K, V);
    const LABEL: Label = Label::Map;
    const KIND: Kind = Kind::Map;

    /// The entry, kept unless its key is here already.
    fn add(&mut self, source: &mut Source, flag: usize, by_type: &ByType<'_>) {
        let (key, value) = entry(source, flag, by_type);
        self.entry(key).or_insert(value);
    }

    fn size(&self) -> usize {
        self.len()
    }
}

/// Each collection's `Arbitrary`, by its [`Gathered`]: it holds its elements' types.
macro_rules! arbitrary {
    ($([$($generics:tt)*] $collection:ty => $($part:ident),+;)*) => {$(
        impl<$($generics)*> Arbitrary for $collection {
            fn arbitrary(source: &mut Source, by_type: &ByType<'_>) -> Self {
                gathered(source, by_type)
            }

            fn holds(parts: &mut Parts) {
                $(parts.holds::<$part>();)+
            }
        }
    )*};
}

arbitrary!(
    [T: Arbitrary] Vec<T> => T;
    [T: Arbitrary + Eq + Hash] HashSet<T> => T;
    [T: Arbitrary + Ord] BTreeSet<T> => T;
    [K: Arbitrary + Eq + Hash, V: Arbitrary] HashMap<K, V> => K, V;
    [K: Arbitrary + Ord, V: Arbitrary] BTreeMap<K, V> => K, V;
);
