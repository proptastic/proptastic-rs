//! [`Class`], the characters one part of a pattern draws one of: a literal's one, a class's, or
//! `.`'s every character but `\n`.

use std::sync::LazyLock;

use super::super::characters::{BOUND, CodePoints, char_at, index_of};
use crate::{Domain, Source};

/// A class this small is drawn evenly from its characters, simplest first (decision 42).
const LISTED: u64 = 4096;

/// A class this large holds most of Unicode, so it leans as `strings()` does.
const MOST_OF_UNICODE: u64 = 0x10_FFFF / 2;

/// The first surrogate and the last, which no `char` is.
const SURROGATES: (u32, u32) = (0xD800, 0xDFFF);

/// Every character, as `strings()` draws one, leaning to the edges.
static EVERY: LazyLock<CodePoints> = LazyLock::new(CodePoints::all);

/// Characters to draw one of. A small class draws each as likely as another, the simplest in
/// strings' order first; one that holds most of Unicode, such as `.` or `[^"]`, draws a character
/// as `strings()` does and takes the first it holds from there in strings' order; any other draws
/// evenly by code point.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Class {
    /// Its code points as ranges, in order, none holding a surrogate.
    ranges: Vec<(u32, u32)>,
    /// How many characters it holds.
    size: u64,
    /// A small class's characters, simplest first.
    listed: Option<Vec<char>>,
}

impl Class {
    /// The characters of `ranges`, which are in order and don't overlap.
    pub(crate) fn of(ranges: impl IntoIterator<Item = (char, char)>) -> Self {
        let ranges: Vec<(u32, u32)> = ranges
            .into_iter()
            .flat_map(|(from, to)| without_surrogates(u32::from(from), u32::from(to)))
            .collect();
        let size = ranges
            .iter()
            .map(|&(from, to)| u64::from(to - from) + 1)
            .sum();
        let listed = (size <= LISTED).then(|| simplest_first(&ranges));
        Self {
            ranges,
            size,
            listed,
        }
    }

    /// Whether it holds no character.
    pub(crate) fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// Whether it holds `c`.
    fn contains(&self, c: char) -> bool {
        let point = u32::from(c);
        let at = self.ranges.partition_point(|&(_, to)| to < point);
        self.ranges.get(at).is_some_and(|&(from, _)| from <= point)
    }

    /// Its character at `index`, by code point.
    fn at(&self, index: u64) -> char {
        let mut index = index;
        for &(from, to) in &self.ranges {
            let size = u64::from(to - from) + 1;
            if index < size {
                return char::from_u32(from + index as u32).unwrap_or_default();
            }
            index -= size;
        }
        char::default()
    }

    /// The first character it holds at or after `place` in strings' order, coming round to the
    /// start.
    fn first_from(&self, place: u64) -> char {
        (place..=BOUND)
            .chain(0..place)
            .map(char_at)
            .find(|&c| self.contains(c))
            .unwrap_or_default()
    }
}

impl Domain<char> for Class {
    fn draw(&self, source: &mut Source) -> char {
        match &self.listed {
            Some(listed) => listed[source.even(listed.len() as u64 - 1) as usize],
            None if self.size >= MOST_OF_UNICODE => self.first_from(index_of(EVERY.draw(source))),
            None => self.at(source.choice(self.size - 1)),
        }
    }
}

/// The parts of `from..=to` either side of the surrogates.
fn without_surrogates(from: u32, to: u32) -> impl Iterator<Item = (u32, u32)> {
    let (first, last) = SURROGATES;
    [(from, to.min(first - 1)), (from.max(last + 1), to)]
        .into_iter()
        .filter(|&(from, to)| from <= to)
}

/// The characters of `ranges`, simplest first: in strings' order.
fn simplest_first(ranges: &[(u32, u32)]) -> Vec<char> {
    let mut characters: Vec<char> = ranges
        .iter()
        .flat_map(|&(from, to)| (from..=to).filter_map(char::from_u32))
        .collect();
    characters.sort_by_key(|&c| index_of(c));
    characters
}
