//! `lists`, `sets`, `maps` and `optionals`: Rust's own `Vec`, `HashSet`, `HashMap` and `Option`.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use super::sizes::{Size, Sizing, sized};
use crate::attempt::reject;
use crate::form::Form;
use crate::source_form::by_domain::{
    entries_in_order, in_order, list_shown, list_source, map_shown, map_written, set_shown,
    set_written,
};
use crate::spans::Label;
use crate::statistics::sizes::Kind;
use crate::{Domain, IntoDomain, Source, Writes};

/// Lists of values drawn from `elements`, `Vec`s, shortest first: `lists(integers::<i32>())`,
/// `lists(1..=6).of_size(at_most(5))`. Each element past the least is a choice of 1 then the
/// element's own, and the list ends with a 0: `[0, 0]` from `integers::<i32>()` is
/// `1/1 0/4294967295 1/1 0/4294967295 0/1`. So a counterexample shrinks by dropping elements.
///
/// # Examples
///
/// ```
/// use proptastic::{at_most, for_all, lists};
///
/// for_all(lists(1..=6_u8).of_size(at_most(5)))
///     .id("five_dice_show_thirty_at_most")
///     .check(|dice| assert!(dice.iter().map(|die| u32::from(*die)).sum::<u32>() <= 30));
/// ```
pub fn lists<T, D: IntoDomain<T>>(elements: D) -> Lists<D::Domain> {
    Lists {
        elements: elements.into_domain(),
        sizing: Sizing::unbounded(),
    }
}

/// Lists: made by [`lists`].
#[derive(Debug, Clone)]
pub struct Lists<D> {
    elements: D,
    sizing: Sizing,
}

impl<T, D: Domain<T>> Domain<Vec<T>> for Lists<D> {
    /// In a list's span, each element in its own, from its flag where it has one.
    fn draw(&self, source: &mut Source) -> Vec<T> {
        let depth = source.sizing();
        let list = source.open(Label::List);
        let mut out = Vec::new();
        while out.len() < self.sizing.least {
            out.push(source.draw_in(Label::Element, &self.elements));
        }
        while out.len() < self.sizing.most {
            let flag = source.mark();
            if !source.flag(self.sizing.more()) {
                break;
            }
            out.push(source.draw_in_at(Label::Element, flag, &self.elements));
        }
        source.close(list);
        source.sized(depth, Kind::List, out.len());
        out
    }
}

/// A list written through its elements' domain: `vec![…]`, or a byte string of bytes.
impl<T, D: Writes<T>> Writes<Vec<T>> for Lists<D> {
    fn shown(&self, value: &Vec<T>) -> Form {
        list_shown(&self.elements, value)
    }

    fn source(&self, value: &Vec<T>) -> Option<Form> {
        list_source(&self.elements, value)
    }

    fn unnamed(&self, value: &Vec<T>, shapes: &mut Vec<String>) {
        value
            .iter()
            .for_each(|item| self.elements.unnamed(item, shapes));
    }
}

/// Sets of distinct values drawn from `elements`, `HashSet`s, smallest first. A value drawn again
/// is dropped; a set that can't reach its least size from the elements discards the try.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, integers, sets};
///
/// for_all(sets(integers::<u8>()))
///     .id("a_set_sorted_rises_strictly")
///     .check(|set| {
///         let mut sorted: Vec<u8> = set.into_iter().collect();
///         sorted.sort();
///         assert!(sorted.windows(2).all(|pair| pair[0] < pair[1]));
///     });
/// ```
pub fn sets<T: Eq + Hash, D: IntoDomain<T>>(elements: D) -> Sets<D::Domain> {
    Sets {
        elements: elements.into_domain(),
        sizing: Sizing::unbounded(),
    }
}

/// Sets: made by [`sets`].
#[derive(Debug, Clone)]
pub struct Sets<D> {
    elements: D,
    sizing: Sizing,
}

impl<T: Eq + Hash, D: Domain<T>> Domain<HashSet<T>> for Sets<D> {
    /// In a set's span, each element in its own, from its flag where it has one.
    fn draw(&self, source: &mut Source) -> HashSet<T> {
        let depth = source.sizing();
        let set = source.open(Label::Set);
        let mut out = HashSet::new();
        let mut drawn = 0;
        while out.len() < self.sizing.least {
            give_up_past(drawn, self.sizing.least, "sets(…)");
            out.insert(source.draw_in(Label::Element, &self.elements));
            drawn += 1;
        }
        while out.len() < self.sizing.most {
            let flag = source.mark();
            if !source.flag(self.sizing.more()) {
                break;
            }
            out.insert(source.draw_in_at(Label::Element, flag, &self.elements));
        }
        source.close(set);
        source.sized(depth, Kind::Set, out.len());
        out
    }
}

/// A set written through its elements' domain, `HashSet::from([…])`, in a stable order (B16).
impl<T: Eq + Hash, D: Writes<T>> Writes<HashSet<T>> for Sets<D> {
    fn shown(&self, value: &HashSet<T>) -> Form {
        set_shown(&self.elements, value)
    }

    fn source(&self, value: &HashSet<T>) -> Option<Form> {
        set_written(&self.elements, value)
    }

    fn unnamed(&self, value: &HashSet<T>, shapes: &mut Vec<String>) {
        in_order(&self.elements, value)
            .into_iter()
            .for_each(|item| self.elements.unnamed(item, shapes));
    }
}

/// Maps of distinct keys drawn from `keys`, each to a value from `values`, `HashMap`s, smallest
/// first. Each entry draws its key, then its value; a key drawn again keeps its first value.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, integers, maps, strings};
///
/// for_all(maps(strings(), integers::<u32>()))
///     .id("a_price_list_has_a_price_for_each_name")
///     .check(|prices| assert!(prices.keys().all(|name| prices.contains_key(name))));
/// ```
pub fn maps<K: Eq + Hash, V, DK: IntoDomain<K>, DV: IntoDomain<V>>(
    keys: DK,
    values: DV,
) -> Maps<DK::Domain, DV::Domain> {
    Maps {
        keys: keys.into_domain(),
        values: values.into_domain(),
        sizing: Sizing::unbounded(),
    }
}

/// Maps: made by [`maps`].
#[derive(Debug, Clone)]
pub struct Maps<DK, DV> {
    keys: DK,
    values: DV,
    sizing: Sizing,
}

impl<K: Eq + Hash, V, DK: Domain<K>, DV: Domain<V>> Domain<HashMap<K, V>> for Maps<DK, DV> {
    /// In a map's span, each entry in its own, from its flag where it has one.
    fn draw(&self, source: &mut Source) -> HashMap<K, V> {
        let depth = source.sizing();
        let map = source.open(Label::Map);
        let mut out = HashMap::new();
        let mut drawn = 0;
        while out.len() < self.sizing.least {
            give_up_past(drawn, self.sizing.least, "maps(…)");
            self.entry(source, source.mark(), &mut out);
            drawn += 1;
        }
        while out.len() < self.sizing.most {
            let flag = source.mark();
            if !source.flag(self.sizing.more()) {
                break;
            }
            self.entry(source, flag, &mut out);
        }
        source.close(map);
        source.sized(depth, Kind::Map, out.len());
        out
    }
}

/// A map written through its keys' and values' domains, `HashMap::from([(k, v), …])`, in a stable
/// order (B16).
impl<K: Eq + Hash, V, DK: Writes<K>, DV: Writes<V>> Writes<HashMap<K, V>> for Maps<DK, DV> {
    fn shown(&self, value: &HashMap<K, V>) -> Form {
        map_shown(&self.keys, &self.values, value)
    }

    fn source(&self, value: &HashMap<K, V>) -> Option<Form> {
        map_written(&self.keys, &self.values, value)
    }

    fn unnamed(&self, value: &HashMap<K, V>, shapes: &mut Vec<String>) {
        for (key, item) in entries_in_order(&self.keys, value) {
            self.keys.unnamed(key, shapes);
            self.values.unnamed(item, shapes);
        }
    }
}

impl<DK, DV> Maps<DK, DV> {
    /// One entry, its span from `from`: its flag, if it has one, then its key and its value, kept
    /// unless the key is there already.
    fn entry<K: Eq + Hash, V>(&self, source: &mut Source, from: usize, out: &mut HashMap<K, V>)
    where
        DK: Domain<K>,
        DV: Domain<V>,
    {
        let entry = source.open_at(Label::Entry, from);
        let key = self.keys.draw(source);
        let value = self.values.draw(source);
        source.close(entry);
        out.entry(key).or_insert(value);
    }
}

sized!(Lists<D>, Sets<D>, Maps<DK, DV>);

/// Discards the try once `drawn` values have failed to give `least` distinct ones (Java's 10 for
/// each and 100 more), `by` the domain that couldn't.
fn give_up_past(drawn: usize, least: usize, by: &'static str) {
    if drawn > 10 * least + 100 {
        reject(by);
    }
}

/// `None` first, then `Some` of a value from `values`, three tries in four.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, integers, optionals};
///
/// for_all(optionals(integers::<i32>()))
///     .id("an_optional_keeps_its_value_through_map")
///     .check(|maybe| assert_eq!(maybe.map(|n| n.wrapping_mul(2)).is_some(), maybe.is_some()));
/// ```
pub fn optionals<T, D: IntoDomain<T>>(values: D) -> Optionals<D::Domain> {
    Optionals(values.into_domain())
}

/// Optional values: made by [`optionals`].
#[derive(Debug, Clone)]
pub struct Optionals<D>(D);

impl<T, D: Domain<T>> Domain<Option<T>> for Optionals<D> {
    /// In an optional's span: its flag, and the value, if any.
    fn draw(&self, source: &mut Source) -> Option<T> {
        let optional = source.open(Label::Optional);
        let value = source.flag(0.75).then(|| self.0.draw(source));
        source.close(optional);
        value
    }
}

/// An optional written through its value's domain: `Some(…)` or `None`.
impl<T, D: Writes<T>> Writes<Option<T>> for Optionals<D> {
    fn shown(&self, value: &Option<T>) -> Form {
        match value {
            Some(inner) => Form::call("Some(", vec![self.0.shown(inner)], ")"),
            None => Form::text("None"),
        }
    }

    fn source(&self, value: &Option<T>) -> Option<Form> {
        match value {
            Some(inner) => Some(Form::call("Some(", vec![self.0.source(inner)?], ")")),
            None => Some(Form::text("None")),
        }
    }

    fn unnamed(&self, value: &Option<T>, shapes: &mut Vec<String>) {
        if let Some(inner) = value {
            self.0.unnamed(inner, shapes);
        }
    }
}

#[cfg(test)]
mod tests;
