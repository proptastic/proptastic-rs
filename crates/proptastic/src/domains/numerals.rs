//! `numerals()`: text that looks like a number, for code that parses one (decision 154). A parser's
//! bugs are in the text at its edges, which a number drawn and formatted never is.

use super::integers::Integers;
use crate::{Domain, Source};

/// How often a numeral is one of its edges: one try in 8, as every format's.
const EDGE: f64 = 1.0 / 8.0;

/// How often a plain numeral has a point and digits after it.
const FRACTION: f64 = 1.0 / 4.0;

/// The most digits after a point.
const MOST_DIGITS: u64 = 3;

/// Where parsers disagree, in the contract's order: a sign or a point alone; a point with no digit
/// on one side; a negative zero; a leading zero, octal to some; an exponent; hex in either case and
/// past `i32::MAX`; Java's long suffix; the words float parsers take; padding a `trim` would take;
/// the digit separators source code allows and `parse` doesn't; and digits Java's `parseInt` reads
/// and an ASCII check refuses.
const EDGES: [&str; 18] = [
    "-",
    "+",
    ".",
    "1.",
    ".5",
    "-0",
    "00",
    "1e5",
    "0x1F",
    "0X80000000",
    "1L",
    "NaN",
    "Infinity",
    " 1 ",
    "1_000",
    "\u{661}\u{662}\u{663}",
    "\u{ff11}",
    "\u{b2}",
];

/// Text that looks like a number, as a `String`: `numerals()`. Plainly, a whole number drawn as
/// `integers::<i64>()` draws it, written in decimal, `-` before a negative, then one try in 4 a
/// point and one to three digits, so a failure shrinks toward `"0"`. One try in 8 it's an edge
/// instead, each as likely: `-`, `+`, `.`, `1.`, `.5`, `-0`, `00`, `1e5`, `0x1F`, `0X80000000`,
/// `1L`, `NaN`, `Infinity`, ` 1 ` (a space either side), `1_000`, `١٢٣` (Arabic-Indic digits), `１`
/// (fullwidth) and `²`: where `str::parse`, `i32::from_str_radix` and a hand-written parser
/// disagree. An edge no plain path draws shrinks among the edges, toward `-`.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, numerals};
///
/// for_all(numerals())
///     .id("a_parse_never_panics")
///     .check(|text| {
///         let _ = text.parse::<i64>();
///     });
/// ```
pub fn numerals() -> Numerals {
    Numerals {
        whole: Integers::all(),
    }
}

/// Text that looks like a number: made by [`numerals`].
#[derive(Debug, Clone)]
pub struct Numerals {
    whole: Integers<i64>,
}

impl Domain<String> for Numerals {
    /// Whether it's an edge, and which; or the whole number, whether a point follows, how many
    /// digits after it, less one, and each digit.
    fn draw(&self, source: &mut Source) -> String {
        // No edge is text the plain path draws, so an edge shrinks among the edges alone.
        if source.edge(EDGE) {
            let at = source.even(EDGES.len() as u64 - 1) as usize;
            return EDGES[at].to_string();
        }
        let mut text = self.whole.draw(source).to_string();
        if source.flag(FRACTION) {
            text.push('.');
            let digits = 1 + source.choice(MOST_DIGITS - 1);
            for _ in 0..digits {
                text.push(char::from(b'0' + source.choice(9) as u8));
            }
        }
        text
    }

    /// No edge, then the whole number's choice and the fraction's, for text the plain path draws:
    /// a whole number as `i64` writes it, then a point and one to three ASCII digits, or none.
    fn plain_choices(&self, text: &String) -> Option<Vec<u64>> {
        let (whole, fraction) = match text.split_once('.') {
            Some((whole, fraction)) => (whole, Some(fraction)),
            None => (text.as_str(), None),
        };
        let number: i64 = whole.parse().ok()?;
        if number.to_string() != whole {
            return None;
        }
        let mut choices = vec![0];
        // Every `i64` is in the whole number's range, so it has its choices.
        choices.extend(self.whole.plain_choices(&number).unwrap_or_default());
        let Some(fraction) = fraction else {
            choices.push(0);
            return Some(choices);
        };
        let count = fraction.len() as u64;
        if !(1..=MOST_DIGITS).contains(&count) || !fraction.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        choices.extend([1, count - 1]);
        choices.extend(fraction.bytes().map(|digit| u64::from(digit - b'0')));
        Some(choices)
    }
}

#[cfg(test)]
mod tests;
