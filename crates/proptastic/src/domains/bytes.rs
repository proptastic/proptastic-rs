//! `bytes()`: byte strings, `Vec<u8>`, the language's own, and the text they encode to, base64 and
//! hex (decision 88).

mod encoded;

use super::integers::drawn_between;
use super::sizes::{Size, Sizing, refuse_average};
use crate::spans::Label;
use crate::statistics::sizes::Kind;
use crate::{Domain, Source};

pub use encoded::{InBase64, InHex, NonCanonical};

/// How often a byte string is one of its edges, at random.
const EDGE: f64 = 1.0 / 8.0;

/// The edges after the least size's zero bytes, all zero and all 0xFF: the invalid UTF-8 a decoder
/// must refuse, in the contract's order (decision 148). An overlong `/`; the surrogate U+D800
/// encoded as if it were a character; a euro sign cut short; a continuation byte with nothing
/// before it; the byte-order mark, valid but a character before the first to a reader that doesn't
/// strip it; and a code point past U+10FFFF.
const INVALID_UTF8: [&[u8]; 6] = [
    &[0xC0, 0xAF],
    &[0xED, 0xA0, 0x80],
    &[0xE2, 0x82],
    &[0x80],
    &[0xEF, 0xBB, 0xBF],
    &[0xF4, 0x90, 0x80, 0x80],
];

/// Byte strings, `Vec<u8>`s, shortest first: `bytes()`, `bytes().of_size(at_most(64))`. Each byte
/// is from 0x00, the simplest, to 0xFF, the ends drawn often; one try in 8 is an edge, empty, all
/// zero or all 0xFF, or the invalid UTF-8 a decoder must refuse: an overlong `/`, `C0 AF`; an
/// encoded surrogate, `ED A0 80`; a cut sequence, `E2 82`; a stray continuation byte, `80`; the
/// byte-order mark, `EF BB BF`; and past U+10FFFF, `F4 90 80 80`, each where the size allows it.
/// A counterexample shrinks toward the empty string, each byte toward 0, and
/// shows in hex, `b"\x00\xff".to_vec()` (decision 93).
///
/// It draws as `lists(integers::<u8>())` draws, a flag before each byte past the least, after one
/// choice more, `0/0`, that says it's no edge: `[0x00, 0xff]` is `0/0 1/1 0/255 1/1 255/255 0/1`.
///
/// [`in_base64`](Bytes::in_base64) and [`in_hex`](Bytes::in_hex) draw the bytes as text, encoded
/// from the bytes drawn, so a shrink stays canonical.
///
/// # Examples
///
/// ```
/// use proptastic::{bytes, for_all};
///
/// for_all(bytes())
///     .id("valid_utf8_comes_back_from_its_text")
///     .check(|raw| {
///         if let Ok(text) = std::str::from_utf8(&raw) {
///             assert_eq!(text.as_bytes(), raw.as_slice());
///         }
///     });
/// ```
pub fn bytes() -> Bytes {
    Bytes {
        sizing: Sizing::unbounded(),
    }
}

/// Byte strings: made by [`bytes`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bytes {
    sizing: Sizing,
}

impl Bytes {
    /// Sized: `of_size(3)`, `of_size(at_most(64))`, `of_size((at_least(1), at_most(64)))` or
    /// `of_size(1..=64)`.
    #[track_caller]
    pub fn of_size(self, size: impl Into<Size>) -> Self {
        Self {
            sizing: self.sizing.of(size),
        }
    }

    /// About `n` bytes on average, within the bounds: `bytes().average_size(64.0)`. Without it, a
    /// byte string is its least size and about 7 more. The most still cuts a draw off, so an
    /// average near it comes out a little smaller.
    #[track_caller]
    pub fn average_size(self, n: f64) -> Self {
        refuse_average("average_size", "size", n);
        Self {
            sizing: self.sizing.averaging(n),
        }
    }

    /// At least one byte.
    pub fn non_empty(self) -> Self {
        Self {
            sizing: self.sizing.non_empty(),
        }
    }

    /// The bytes as base64 text, as RFC 4648 writes it: the standard alphabet, padded, unless
    /// [`url_safe`](InBase64::url_safe) or [`unpadded`](InBase64::unpadded) says. Each draw is the
    /// encoding of the bytes drawn, so shrinking shrinks the bytes and the text stays canonical.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{bytes, for_all};
    ///
    /// for_all(bytes().in_base64())
    ///     .id("padded_base64_comes_in_fours")
    ///     .check(|text| assert_eq!(text.len() % 4, 0));
    /// ```
    pub fn in_base64(self) -> InBase64 {
        InBase64::new(self)
    }

    /// The bytes as hex text, two digits a byte, lower case or upper, lower the simplest.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{bytes, for_all};
    ///
    /// for_all(bytes().in_hex())
    ///     .id("hex_reads_back_two_digits_a_byte")
    ///     .check(|text| {
    ///         let digits: Vec<char> = text.chars().collect();
    ///         let read: Vec<u8> = digits
    ///             .chunks(2)
    ///             .map(|pair| u8::from_str_radix(&pair.iter().collect::<String>(), 16).unwrap())
    ///             .collect();
    ///         assert_eq!(read.len() * 2, text.len());
    ///     });
    /// ```
    pub fn in_hex(self) -> InHex {
        InHex::new(self)
    }

    /// The bytes drawn after the edge's choice: the least, then each past it after a flag, ended
    /// by a 0 short of the most.
    fn plain(&self, source: &mut Source) -> Vec<u8> {
        let mut out = Vec::new();
        while out.len() < self.sizing.least {
            out.push(byte(source, source.mark()));
        }
        while out.len() < self.sizing.most {
            let flag = source.mark();
            if !source.flag(self.sizing.more()) {
                break;
            }
            out.push(byte(source, flag));
        }
        out
    }

    /// The fixed edges the size bounds allow, in order.
    fn fixed(&self) -> Vec<&'static [u8]> {
        let sizes = self.sizing.least..=self.sizing.most;
        INVALID_UTF8
            .into_iter()
            .filter(|edge| sizes.contains(&edge.len()))
            .collect()
    }

    /// An edge, by one even choice over those the size allows: the least size's zero bytes; a size
    /// drawn as the plain path draws one, all zero or all 0xFF; or a fixed edge.
    fn edge(&self, source: &mut Source) -> Vec<u8> {
        let fixed = self.fixed();
        let kind = source.even(2 + fixed.len() as u64) as usize;
        if let Some(edge) = kind.checked_sub(3).map(|at| fixed[at]) {
            return edge.to_vec();
        }
        if kind == 0 {
            return vec![0; self.sizing.least];
        }
        let mut size = self.sizing.least;
        while size < self.sizing.most && source.flag(self.sizing.more()) {
            size += 1;
        }
        vec![if kind == 1 { 0 } else { 0xff }; size]
    }
}

impl Domain<Vec<u8>> for Bytes {
    /// In a byte string's span: whether it's an edge, then the edge or each byte in its own span,
    /// from its flag where it has one. An edge says the choices the plain path draws it from, so it
    /// shrinks as the same bytes drawn plainly would.
    fn draw(&self, source: &mut Source) -> Vec<u8> {
        let depth = source.sizing();
        let span = source.open(Label::Bytes);
        let mark = source.mark();
        let bytes = if source.edge(EDGE) {
            let edge = self.edge(source);
            source.plainly(mark, self, &edge, self.plain_choices(&edge));
            edge
        } else {
            self.plain(source)
        };
        source.close(span);
        source.sized(depth, Kind::Bytes, bytes.len());
        bytes
    }

    /// No edge, then each byte, past the least each after a flag, then the end's flag short of the
    /// most; none for a size outside the bounds.
    fn plain_choices(&self, bytes: &Vec<u8>) -> Option<Vec<u64>> {
        let Sizing { least, most, .. } = self.sizing;
        if !(least..=most).contains(&bytes.len()) {
            return None;
        }
        let mut choices = vec![0];
        for (index, byte) in bytes.iter().enumerate() {
            if index >= least {
                choices.push(1);
            }
            choices.push(u64::from(*byte));
        }
        if bytes.len() < most {
            choices.push(0);
        }
        Some(choices)
    }
}

/// One byte, in an element's span from `from`, drawn as `integers::<u8>()` draws one.
fn byte(source: &mut Source, from: usize) -> u8 {
    let element = source.open_at(Label::Element, from);
    let byte = drawn_between(0, u8::MAX, source);
    source.close(element);
    byte
}

#[cfg(test)]
mod tests;
