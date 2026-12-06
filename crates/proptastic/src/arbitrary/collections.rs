//! `Vec`, `HashSet`, `HashMap`, `BTreeSet` and `BTreeMap` by type: drawn as `lists`, `sets` and
//! `maps` draw them, shortest first, and fewer the deeper they are in a type that holds itself.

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

    fn size(&self) -> usize;
}

/// A collection as `lists(…)` draws one: each element a flag of 1 and the element, ended by a
/// flag of 0, in the collection's span, each element in its own from its flag. A set or a map
/// keeps what's new, and stops at its most elements, 100, as `sets(…)` and `maps(…)` do.
fn gathered<C: Gathered>(source: &mut Source, by_type: &ByType<'_>) -> C {
    let more = by_type.more::<C::Element>();
    let depth = source.sizing();
    let span = source.open(C::LABEL);
    let mut out = C::default();
    while out.size() < MAX {
        let flag = source.mark();
        if !source.flag(more) {
            break;
        }
        out.add(source, flag, by_type);
    }
    source.close(span);
    source.sized(depth, C::KIND, out.size());
    out
}

impl<T: Arbitrary> Gathered for Vec<T> {
    type Element = T;
    const LABEL: Label = Label::List;
    const KIND: Kind = Kind::List;

    fn add(&mut self, source: &mut Source, flag: usize, by_type: &ByType<'_>) {
        self.push(source.draw_in_at(Label::Element, flag, &Drawn::new(by_type)));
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
