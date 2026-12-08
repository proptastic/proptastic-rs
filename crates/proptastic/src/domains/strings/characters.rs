//! Strings' order of characters, the one every edition draws by: printable ASCII first, letters,
//! digits, then the rest; the controls; then every other Unicode scalar value, in order. A
//! character is one choice, its place in this order, so lowering the choice makes the character
//! plainer, and shrinking ends at `a`. A `char` is never a surrogate, so the order skips them, as
//! Java's does.
//!
//! At random a character leans to the edges, where text handling breaks; only the random draw does,
//! so a replay draws as it always did.

use crate::{Domain, Source};

/// Printable ASCII, in strings' order: the letters, the digits, then the rest from the space on.
const ASCII: &[u8; 95] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 \
!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";

/// The everyday characters, printable ASCII, first in the order: a failure with fewer characters
/// past them is simpler, however many choices it takes (decision 43).
pub(crate) const EVERYDAY: u64 = ASCII.len() as u64;

/// The controls, after printable ASCII: U+0000 to U+001F, then U+007F.
const CONTROLS: u64 = 33;

/// The surrogates, which no `char` is.
const SURROGATES: u32 = 0x800;

/// The first surrogate.
const SURROGATE: u32 = 0xD800;

/// The bound a character's choice is drawn under: so shrinking knows a character's choice by it.
/// One less than every Unicode scalar value, 1,112,064.
pub(crate) const BOUND: u64 = EVERYDAY + CONTROLS + (0x11_0000 - 128 - SURROGATES as u64) - 1;

/// A character's chance of being an edge character, at random.
const EDGE: f64 = 0.25;

/// The edge characters, the likeliest to break text handling first, as Java's.
const EDGES: [char; 50] = [
    // where escapes and separators live
    '\\',
    '|',
    '"',
    '\'',
    '/',
    ',',
    ';',
    '%',
    '&',
    '<',
    '>',
    // whitespace other than the space, which ASCII already has
    '\t',
    '\n',
    '\r',
    '\u{b}',
    '\u{c}',
    '\u{85}',
    '\u{a0}',
    '\u{1680}',
    '\u{2000}',
    '\u{200b}',
    '\u{2028}',
    '\u{2029}',
    '\u{3000}',
    '\u{feff}',
    // the ends of ASCII and Latin-1
    '\u{0}',
    '\u{1f}',
    '\u{7f}',
    '\u{80}',
    '\u{9f}',
    '\u{ff}',
    // past the Basic Multilingual Plane, and the last characters inside it
    '\u{10000}',
    '\u{1f600}',
    '\u{1f468}',
    '\u{10ffff}',
    '\u{fffd}',
    '\u{ffff}',
    // combining marks and joiners, which attach to the character before them
    '\u{301}',
    '\u{308}',
    '\u{327}',
    '\u{20dd}',
    '\u{200c}',
    '\u{200d}',
    '\u{fe0f}',
    // bidi controls and right-to-left letters
    '\u{202e}',
    '\u{202d}',
    '\u{200f}',
    '\u{2066}',
    '\u{5d0}',
    '\u{627}',
];

/// The character at `index` in strings' order, `index` at most [`BOUND`].
pub(crate) fn char_at(index: u64) -> char {
    if index < EVERYDAY {
        return char::from(ASCII[index as usize]);
    }
    let index = index - EVERYDAY;
    let point = if index < CONTROLS {
        if index < 32 { index as u32 } else { 0x7F }
    } else {
        let point = 128 + (index - CONTROLS) as u32;
        if point >= SURROGATE {
            point + SURROGATES
        } else {
            point
        }
    };
    char::from_u32(point).unwrap_or_default()
}

/// The place of `c` in strings' order: the choice that draws it, the inverse of [`char_at`].
pub(crate) fn index_of(c: char) -> u64 {
    if let Some(place) = ASCII.iter().position(|&ascii| char::from(ascii) == c) {
        return place as u64;
    }
    let point = u32::from(c);
    // U+0000 to U+001F follow printable ASCII; U+007F, the last control, follows them, where the
    // rest's own reckoning below puts it too.
    if point <= 0x1F {
        return EVERYDAY + u64::from(point);
    }
    let above = if point >= SURROGATE + SURROGATES {
        point - SURROGATES
    } else {
        point
    };
    EVERYDAY + CONTROLS + u64::from(above) - 128
}

/// Strings' order with some characters left out, drawn by index, so a left-out one is never drawn
/// and no shrink lands on one: nothing is filtered, and no try is discarded. With none left out it
/// draws exactly as `strings()` always has, an edge character one time in four (decision 96).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CodePoints {
    /// The places left out, in strings' order, ascending.
    skipped: Vec<u64>,
    /// The edge characters left in, as places in this order.
    edges: Vec<u64>,
}

impl CodePoints {
    /// Every character, as `strings()` draws them.
    pub(crate) fn all() -> Self {
        Self::skipping(Vec::new())
    }

    fn skipping(skipped: Vec<u64>) -> Self {
        let edges = EDGES
            .iter()
            .map(|&edge| index_of(edge))
            // A place left out is found; one left in is where it would go, after those before it.
            .filter_map(|place| match skipped.binary_search(&place) {
                Ok(_) => None,
                Err(before) => Some(place - before as u64),
            })
            .collect();
        Self { skipped, edges }
    }

    /// This order without `left_out` as well.
    pub(crate) fn without(&self, left_out: &[char]) -> Self {
        let mut skipped = self.skipped.clone();
        skipped.extend(left_out.iter().map(|&c| index_of(c)));
        skipped.sort_unstable();
        skipped.dedup();
        Self::skipping(skipped)
    }

    /// The place in strings' order of `index` in this one.
    fn place_at(&self, index: u64) -> u64 {
        let mut place = index;
        for &left in &self.skipped {
            if left > place {
                break;
            }
            place += 1;
        }
        place
    }
}

impl Domain<char> for CodePoints {
    /// A character of this order; at random, an edge character one time in four.
    fn draw(&self, source: &mut Source) -> char {
        let bound = BOUND - self.skipped.len() as u64;
        char_at(self.place_at(source.choice_or(bound, &self.edges, EDGE)))
    }
}

/// The characters a string domain draws from: an alphabet's, each as likely as another, the first
/// the simplest; or every character in strings' order. Either can leave some out, by index, so a
/// left-out character is never drawn and nothing is filtered (decision 96).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Letters {
    /// An alphabet's characters, in the order given, one given twice drawn twice as often.
    Alphabet(Vec<char>),
    /// Every character in strings' order, less any left out.
    All(CodePoints),
}

impl Letters {
    /// These characters without `left_out`.
    pub(crate) fn without(&self, left_out: &[char]) -> Self {
        match self {
            Letters::Alphabet(alphabet) => Letters::Alphabet(
                alphabet
                    .iter()
                    .copied()
                    .filter(|c| !left_out.contains(c))
                    .collect(),
            ),
            Letters::All(all) => Letters::All(all.without(left_out)),
        }
    }

    /// Whether `c` is one of these characters.
    pub(crate) fn holds(&self, c: char) -> bool {
        match self {
            Letters::Alphabet(alphabet) => alphabet.contains(&c),
            Letters::All(all) => all.skipped.binary_search(&index_of(c)).is_err(),
        }
    }

    /// Whether there's no character left to draw.
    pub(crate) fn none(&self) -> bool {
        matches!(self, Letters::Alphabet(alphabet) if alphabet.is_empty())
    }
}

impl Domain<char> for Letters {
    fn draw(&self, source: &mut Source) -> char {
        match self {
            Letters::Alphabet(alphabet) => {
                alphabet[source.even(alphabet.len() as u64 - 1) as usize]
            }
            Letters::All(all) => all.draw(source),
        }
    }
}

#[cfg(test)]
mod tests;
