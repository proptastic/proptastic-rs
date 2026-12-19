//! `strings()`: `String`s, their lengths counted in characters, Unicode scalar values, as they're
//! drawn. The simplest character is `a`; after the letters come digits, the rest of printable
//! ASCII, the controls, then the rest of Unicode, so a counterexample shrinks to the plainest
//! characters that still fail.

mod case_pairs;
mod characters;
mod matching;

use super::sizes::{Size, Sizing, more, refuse_average};
use crate::spans::Label;
use crate::statistics::sizes::Kind;
use crate::{Domain, Source};
use characters::{CodePoints, Letters, Plainly};

pub(crate) use characters::{BOUND, CodePoints as Characters, EVERYDAY, char_at};
pub use matching::Matching;

/// Whitespace, as [`non_blank`](Strings::non_blank) knows it: Unicode's White_Space characters
/// and the four separators below the space, U+001C to U+001F, so a string of none but these is
/// blank in every edition's sense, Rust's `trim().is_empty()` among them (decision 96).
const WHITESPACE: [char; 29] = [
    '\t', '\n', '\u{b}', '\u{c}', '\r', '\u{1c}', '\u{1d}', '\u{1e}', '\u{1f}', ' ', '\u{85}',
    '\u{a0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}', '\u{2005}',
    '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}', '\u{200a}', '\u{2028}', '\u{2029}', '\u{202f}',
    '\u{205f}', '\u{3000}',
];

/// Line breaks, as [`single_line`](Strings::single_line) knows them: Unicode's mandatory breaks,
/// line feed, the vertical tab, form feed, carriage return, next line and the line and paragraph
/// separators (decision 96).
const LINE_BREAKS: [char; 7] = [
    '\n', '\u{b}', '\u{c}', '\r', '\u{85}', '\u{2028}', '\u{2029}',
];

/// Strings of any characters, `String`s, shortest first: `strings()`, `strings().of_length(1..=8)`,
/// `strings().from("ACGT")`. Each character past the least length is a choice of 1, then the
/// character's place in strings' order, and the string ends with a 0: `"é\n\"😀"` is
/// `1/1 233/1112063 1/1 105/1112063 1/1 64/1112063 1/1 126464/1112063 0/1`.
///
/// A length counts characters, as `chars().count()` does, while `len()` counts UTF-8 bytes, so
/// `é` is two and `😀` four (E17). A failure turns on characters past printable ASCII last: a
/// check that `len() > 5` fails shrinks to `"aaaaaa"`, not to `"aa😀"` (decision 43).
///
/// At random, about one character in four is an edge character, where text handling breaks: the
/// characters escapes and separators use, whitespace beyond the space, the ends of ASCII and
/// Latin-1, characters past the Basic Multilingual Plane, combining marks and joiners, the bidi
/// controls, letters whose case mapping changes their length or script (`ß`, `İ`, `ı`, the Kelvin
/// sign), what regexes and templates read as syntax (`$`, `{`, `.`), digits other than ASCII's
/// (`٣`, `１`, `²`), and characters that look like others or fold to them (`Ａ`, Cyrillic `а`). A
/// first character drawn as an edge is one time in 8 one a spreadsheet reads as a formula: `=`,
/// `+`, `-`, `@`, `＝`, a tab or a carriage return. Only the random draw leans to them, so a saved
/// counterexample draws as it always did.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, strings};
///
/// for_all(strings())
///     .id("a_string_reversed_twice_is_itself")
///     .check(|text| {
///         let reversed: String = text.chars().rev().collect();
///         let twice: String = reversed.chars().rev().collect();
///         assert_eq!(twice, text);
///     });
/// ```
pub fn strings() -> Strings {
    Strings::new(Spec {
        sizing: Sizing::unbounded(),
        alphabet: None,
        non_blank: false,
        single_line: false,
    })
}

/// What a string domain was asked for: its lengths and average length, its alphabet and its words.
#[derive(Debug, Clone, PartialEq)]
struct Spec {
    sizing: Sizing,
    alphabet: Option<Vec<char>>,
    non_blank: bool,
    single_line: bool,
}

/// Strings: made by [`strings`].
#[derive(Debug, Clone, PartialEq)]
pub struct Strings {
    spec: Spec,
    /// The least length, at least 1 for a string that isn't blank.
    least: usize,
    /// The characters drawn: the alphabet's, or every character, either without line breaks when
    /// asked.
    letters: Letters,
    /// The characters a blank string's mend draws from: the letters without whitespace.
    solid: Letters,
}

impl Strings {
    /// The domain `spec` asks for, refused where it leaves nothing to draw.
    #[track_caller]
    fn new(spec: Spec) -> Self {
        let all = match &spec.alphabet {
            Some(alphabet) => Letters::Alphabet(alphabet.clone()),
            None => Letters::All(CodePoints::all()),
        };
        let letters = if spec.single_line {
            all.without(&LINE_BREAKS)
        } else {
            all
        };
        let solid = letters.without(&WHITESPACE);
        refuse_nothing_to_draw(&spec, &letters, &solid);
        Self {
            least: spec.sizing.least.max(usize::from(spec.non_blank)),
            spec,
            letters,
            solid,
        }
    }

    /// Exactly so many characters, `of_length(8)`, or between bounds: `of_length(at_most(8))`,
    /// `of_length((at_least(1), at_most(8)))` or `of_length(1..=8)`. A length counts characters,
    /// `chars().count()`, not `len()`'s bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, strings};
    ///
    /// for_all(strings().of_length(1..=8))
    ///     .id("a_short_name_has_one_to_eight_characters")
    ///     .check(|name| assert!((1..=8).contains(&name.chars().count())));
    /// ```
    #[track_caller]
    pub fn of_length(self, length: impl Into<Size>) -> Self {
        Self::new(Spec {
            sizing: self.spec.sizing.of_length(length),
            ..self.spec
        })
    }

    /// At least one character.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, strings};
    ///
    /// for_all(strings().non_empty())
    ///     .id("a_string_with_a_character_has_a_first")
    ///     .check(|text| assert!(text.chars().next().is_some()));
    /// ```
    #[track_caller]
    pub fn non_empty(self) -> Self {
        Self::new(Spec {
            sizing: self.spec.sizing.non_empty(),
            ..self.spec
        })
    }

    /// About `n` characters on average, within the bounds: `strings().average_length(30.0)`.
    /// Without it, a string is its least length and about 7 more. The longest bound still cuts a
    /// draw off, so an average near it comes out a little shorter.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, strings};
    ///
    /// for_all(strings().average_length(30.0))
    ///     .id("a_string_comes_back_from_its_characters")
    ///     .check(|text| assert_eq!(text.chars().collect::<String>(), text));
    /// ```
    #[track_caller]
    pub fn average_length(self, n: f64) -> Self {
        refuse_average("average_length", "length", n);
        Self::new(Spec {
            sizing: self.spec.sizing.averaging(n),
            ..self.spec
        })
    }

    /// Strings of the alphabets' characters only: `strings().from("ACGT")`, or several, one after
    /// another, `strings().from([alphabets::LETTERS, alphabets::DIGITS])`, with proptastic's
    /// [`alphabets`](crate::alphabets). Each character is drawn as often as another, so one given
    /// twice is drawn twice as often, and the first is the simplest, the character a counterexample
    /// shrinks to. An alphabet turns off the awkward characters `strings()` leans to, so keep
    /// `strings()` where untrusted text comes in.
    ///
    /// # Panics
    ///
    /// When the alphabets hold no character.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, strings};
    ///
    /// /// The base each pairs with in DNA's other strand.
    /// fn complement(strand: &str) -> String {
    ///     strand
    ///         .chars()
    ///         .map(|base| match base {
    ///             'A' => 'T',
    ///             'T' => 'A',
    ///             'C' => 'G',
    ///             _ => 'C',
    ///         })
    ///         .collect()
    /// }
    ///
    /// for_all(strings().from("ACGT"))
    ///     .id("a_strand_s_complement_s_complement_is_the_strand")
    ///     .check(|strand| assert_eq!(complement(&complement(&strand)), strand));
    /// ```
    #[track_caller]
    pub fn from(self, alphabets: impl Alphabets) -> Self {
        let alphabet = alphabets.characters();
        if alphabet.is_empty() {
            panic!("proptastic: from() needs at least one character.");
        }
        Self::new(Spec {
            alphabet: Some(alphabet),
            ..self.spec
        })
    }

    /// At least one character that isn't whitespace, so `text.trim().is_empty()` is false, and
    /// blank in no edition's sense: built so, never filtered. A string drawn all whitespace has
    /// one of its characters, at a drawn place, drawn again from those that aren't, so no try is
    /// discarded and a counterexample shrinks to `"a"`. Whitespace is Unicode's White_Space and
    /// the separators below the space (decision 96).
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, strings};
    ///
    /// for_all(strings().non_blank())
    ///     .id("a_non_blank_string_is_something_once_trimmed")
    ///     .check(|text| assert!(!text.trim().is_empty()));
    /// ```
    #[track_caller]
    pub fn non_blank(self) -> Self {
        Self::new(Spec {
            non_blank: true,
            ..self.spec
        })
    }

    /// No line breaks: line feed, carriage return, the vertical tab, form feed, next line, and the
    /// line and paragraph separators are never drawn, left out by their place rather than filtered
    /// (decision 96). Other awkward characters stay.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, strings};
    ///
    /// for_all(strings().single_line())
    ///     .id("a_single_line_is_one_line_at_most")
    ///     .check(|text| assert!(text.lines().count() <= 1));
    /// ```
    #[track_caller]
    pub fn single_line(self) -> Self {
        Self::new(Spec {
            single_line: true,
            ..self.spec
        })
    }

    /// Strings `regex` matches in full, in the `regex` crate's syntax:
    /// `strings().matching(r"[A-Z]{3}-\d{4}")`. Each alternative is as likely as another, the
    /// first the simplest; a repeat is its least and about 7 more, unless it says its most; each
    /// character is as likely as another its class holds, the simplest first, so a counterexample
    /// shrinks to the first alternative, the fewest repeats and the plainest characters:
    /// `"AAA-0000"` here. A class that holds most of Unicode, such as `.` or `[^"]`, leans as
    /// `strings()` does; `\d`, `\w` and `\s` are Unicode's, as the crate reads them. Every draw is
    /// checked with the `regex` crate.
    ///
    /// A part that limits a match without drawing a character is refused, naming it: a lookaround,
    /// a back reference, a boundary such as `\b`, a flag, a class intersection, a Unicode property,
    /// an anchor other than `^` at the start and `$` at the end, or a quantifier on a quantifier.
    /// The regex sets the length and the characters, so it takes no bounds or alphabet of its own
    /// (decision 42).
    ///
    /// # Panics
    ///
    /// When these strings already have a length or an alphabet, as the regex sets both, and when
    /// `regex` isn't one the `regex` crate reads or holds a part refused above, naming it.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, strings};
    ///
    /// for_all(strings().matching(r"[A-Z]{3}-\d{4}"))
    ///     .id("a_sku_has_its_dash_fourth")
    ///     .check(|sku| assert_eq!(sku.chars().nth(3), Some('-')));
    /// ```
    #[track_caller]
    pub fn matching(self, regex: &str) -> Matching {
        if self != strings() {
            panic!(
                "proptastic: matching() sets a string's length and characters itself: call it on \
                 strings() alone."
            );
        }
        Matching::new(regex)
    }

    /// The chance of one more character past the least: about 7 more, or what the average needs.
    fn more(&self) -> f64 {
        more(self.spec.sizing.average, self.least)
    }

    /// The character at `at` in a string, in an element's span from `flag`: from every character,
    /// after its lean to the edges, the triggers and the clusters; from an alphabet, as it draws.
    fn character(&self, source: &mut Source, flag: usize, at: usize) -> char {
        let Letters::All(all) = &self.letters else {
            return source.draw_in_at(Label::Element, flag, &self.letters);
        };
        let room = self.spec.sizing.most - at;
        all.lean(source, at == 0, room, |after| at + after >= self.least);
        source.draw_in_at(Label::Element, flag, &Plainly(all))
    }

    /// `text`, all whitespace, with the character at a drawn place drawn again from the solid
    /// letters.
    fn mended(&self, mut text: Vec<char>, source: &mut Source) -> Vec<char> {
        let at = source.choice(text.len() as u64 - 1) as usize;
        text[at] = self.solid.draw(source);
        text
    }
}

/// Panics where `spec` leaves no character to draw: a string that isn't blank with no room for a
/// character or none but whitespace to draw, or a single line of an alphabet of line breaks.
#[track_caller]
fn refuse_nothing_to_draw(spec: &Spec, letters: &Letters, solid: &Letters) {
    if spec.non_blank && spec.sizing.most < 1 {
        panic!(
            "proptastic: non_blank() needs room for a character: a longest length of 1 or more."
        );
    }
    if spec.non_blank && solid.none() {
        panic!("proptastic: non_blank() needs a character that isn't whitespace in the alphabet.");
    }
    if letters.none() {
        panic!("proptastic: single_line() leaves no characters: the alphabet is only line breaks.");
    }
}

impl Domain<String> for Strings {
    /// In a string's span, each character in its own, from its flag where it has one.
    fn draw(&self, source: &mut Source) -> String {
        let depth = source.sizing();
        let string = source.open(Label::String);
        let mut text = Vec::new();
        let mut blank = true;
        loop {
            let flag = source.mark();
            let more = text.len() < self.least
                || (text.len() < self.spec.sizing.most && source.flag(self.more()));
            if !more {
                break;
            }
            let c = self.character(source, flag, text.len());
            blank &= WHITESPACE.contains(&c);
            text.push(c);
        }
        if self.spec.non_blank && blank {
            text = self.mended(text, source);
        }
        if let Some(hint) = source.hint() {
            if let Some(swapped) = self.case_swapped(&text, hint) {
                source.hinted();
                text = swapped;
            }
        }
        source.close(string);
        source.sized(depth, Kind::String, text.len());
        text.into_iter().collect()
    }
}

impl Strings {
    /// `text` with one letter's case swapped, where a law's near draw hints: of its letters in
    /// the contract's table whose other case this domain draws, counted from the start, the one at
    /// `hint` mod their count (decision 171). None where there's no such letter.
    fn case_swapped(&self, text: &[char], hint: u64) -> Option<Vec<char>> {
        let swaps: Vec<(usize, char)> = text
            .iter()
            .enumerate()
            .filter_map(|(at, &c)| other_case(c).map(|other| (at, other)))
            .filter(|&(_, other)| self.letters.holds(other))
            .collect();
        let count = u64::try_from(swaps.len()).ok().filter(|&count| count > 0)?;
        let (at, other) = swaps[(hint % count) as usize];
        let mut text = text.to_vec();
        text[at] = other;
        Some(text)
    }
}

/// `c`'s other case, by the contract's `strings.casePairs`, never the toolchain's own case data:
/// none where `c` isn't a letter of an upper and lower case that map to each other.
fn other_case(c: char) -> Option<char> {
    let pairs = &case_pairs::CASE_PAIRS;
    let at = pairs.binary_search_by_key(&c, |&(letter, _)| letter).ok()?;
    Some(pairs[at].1)
}

/// What [`from`](Strings::from) takes: one alphabet, `"ACGT"`, or several, one after another,
/// `[alphabets::LETTERS, alphabets::DIGITS]`, their characters in the order given.
pub trait Alphabets {
    /// The characters, in order.
    fn characters(&self) -> Vec<char>;
}

impl Alphabets for &str {
    fn characters(&self) -> Vec<char> {
        self.chars().collect()
    }
}

impl Alphabets for String {
    fn characters(&self) -> Vec<char> {
        self.chars().collect()
    }
}

impl<const N: usize> Alphabets for [&str; N] {
    fn characters(&self) -> Vec<char> {
        self.iter().flat_map(|alphabet| alphabet.chars()).collect()
    }
}

impl Alphabets for &[&str] {
    fn characters(&self) -> Vec<char> {
        self.iter().flat_map(|alphabet| alphabet.chars()).collect()
    }
}

#[cfg(test)]
mod tests;
