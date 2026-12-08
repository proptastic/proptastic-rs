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

/// The edge characters, the likeliest to break text handling first, as Java's, in the contract's
/// order (decisions 143, 144, 147, 152 and 156).
const EDGES: [char; 95] = [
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
    // letters whose case mapping changes their length or crosses scripts (decision 143)
    'ß',
    'İ',
    'ı',
    'Σ',
    'ς',
    '\u{212a}',
    'ſ',
    'ﬁ',
    'ǅ',
    // what regular expressions and templates read as syntax (decision 144)
    '$',
    '{',
    '}',
    '(',
    ')',
    '[',
    ']',
    '.',
    '*',
    '+',
    '?',
    '^',
    '`',
    // digits other than ASCII's (decision 147)
    '٠',
    '١',
    '٢',
    '٣',
    '٤',
    '٥',
    '٦',
    '٧',
    '٨',
    '٩',
    '०',
    '０',
    '１',
    '²',
    // what a spreadsheet reads as a formula, besides `+` (decision 152)
    '=',
    '-',
    '@',
    '＝',
    // characters that look like others, or fold to them (decision 156)
    'ᴮ',
    'Ａ',
    'ℌ',
    'а',
    'Α',
];

/// How often a string's first character, drawn as an edge, is one a spreadsheet reads as a
/// formula (decision 152).
const TRIGGER: f64 = 1.0 / 8.0;

/// What a spreadsheet reads as a formula when a cell starts with it, each as likely as another.
const TRIGGERS: [char; 7] = ['=', '+', '-', '@', '＝', '\t', '\r'];

/// Where a string's edges put the grapheme clusters: after the formula triggers, before the
/// confusables (decision 155).
const CLUSTERS_AT: usize = 90;

/// Grapheme clusters, what a person sees as one character written as several: a family joined by
/// zero-width joiners, a flag of two regional indicators, a thumb and a skin tone, and a keycap
/// (decision 155). Code that cuts text by characters leaves half of one.
const CLUSTERS: [&str; 4] = [
    "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
    "\u{1f1fa}\u{1f1f8}",
    "\u{1f44d}\u{1f3fd}",
    "1\u{fe0f}\u{20e3}",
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

/// The places of `characters` in strings' order with `skipped` left out, those left out dropped.
fn places_left_in(characters: &[char], skipped: &[u64]) -> Vec<u64> {
    characters
        .iter()
        .map(|&c| index_of(c))
        // A place left out is found; one left in is where it would go, after those before it.
        .filter_map(|place| match skipped.binary_search(&place) {
            Ok(_) => None,
            Err(before) => Some(place - before as u64),
        })
        .collect()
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
    /// The formula triggers left in, as places in this order.
    triggers: Vec<u64>,
    /// A string's edges, each a character's place or a cluster's places, in the contract's order:
    /// the edge characters with the clusters among them.
    in_strings: Vec<Vec<u64>>,
}

impl CodePoints {
    /// Every character, as `strings()` draws them.
    pub(crate) fn all() -> Self {
        Self::skipping(Vec::new())
    }

    fn skipping(skipped: Vec<u64>) -> Self {
        let edges = places_left_in(&EDGES, &skipped);
        let triggers = places_left_in(&TRIGGERS, &skipped);
        let single = |characters: &[char]| -> Vec<Vec<u64>> {
            places_left_in(characters, &skipped)
                .into_iter()
                .map(|place| vec![place])
                .collect()
        };
        let clusters = CLUSTERS.iter().filter_map(|cluster| {
            let characters: Vec<char> = cluster.chars().collect();
            let places = places_left_in(&characters, &skipped);
            (places.len() == characters.len()).then_some(places)
        });
        let in_strings = single(&EDGES[..CLUSTERS_AT])
            .into_iter()
            .chain(clusters)
            .chain(single(&EDGES[CLUSTERS_AT..]))
            .collect();
        Self {
            skipped,
            edges,
            triggers,
            in_strings,
        }
    }

    /// Where a string's next character leans, at random: one time in four to an edge, one time in
    /// 8 of those a formula trigger when it's the first (decision 152), and a cluster written whole
    /// where the string has room for it, `room` characters with this one: each edge that fits as
    /// likely as another, so where a cluster doesn't, an edge character is drawn (decision 155). What it picks it writes ahead as the plain choices that draw it, a flag of
    /// 1 before each character after the first that `flagged` says is past the least length, so
    /// [`plain`](Self::plain) and the string's flags draw it as a plain draw would.
    pub(crate) fn lean(
        &self,
        source: &mut Source,
        first: bool,
        room: usize,
        flagged: impl Fn(usize) -> bool,
    ) {
        let fitting: Vec<&Vec<u64>> = self
            .in_strings
            .iter()
            .filter(|edge| edge.len() <= room)
            .collect();
        let Some(at) = source.lean(EDGE, fitting.len()) else {
            return;
        };
        if let Some(trigger) = first
            .then(|| source.lean(TRIGGER, self.triggers.len()))
            .flatten()
        {
            source.write(&[self.triggers[trigger]]);
            return;
        }
        let picked = fitting[at];
        let mut choices = vec![picked[0]];
        for (after, &place) in picked.iter().enumerate().skip(1) {
            if flagged(after) {
                choices.push(1);
            }
            choices.push(place);
        }
        source.write(&choices);
    }

    /// A character of this order drawn plainly, leaning only to small places and the last, as any
    /// choice does: what a string draws after [`lean`](Self::lean).
    pub(crate) fn plain(&self, source: &mut Source) -> char {
        let bound = BOUND - self.skipped.len() as u64;
        char_at(self.place_at(source.choice(bound)))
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

/// A string's character from every character, drawn plainly after its lean: see
/// [`CodePoints::lean`].
pub(crate) struct Plainly<'a>(pub(crate) &'a CodePoints);

impl Domain<char> for Plainly<'_> {
    fn draw(&self, source: &mut Source) -> char {
        self.0.plain(source)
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
