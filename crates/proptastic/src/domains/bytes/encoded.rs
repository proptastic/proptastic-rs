//! Byte strings drawn as text, base64 or hex: `bytes().in_base64()`. The text is always the
//! canonical encoding of the bytes drawn; `non_canonical()` draws what a strict decoder must
//! refuse.

use super::Bytes;
use crate::{Domain, Source};

/// RFC 4648's standard base64 alphabet, in index order.
const STANDARD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// RFC 4648's URL-safe base64 alphabet, in index order: `-` and `_` for `+` and `/`.
const URL_SAFE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Byte strings as base64 text: made by [`Bytes::in_base64`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InBase64 {
    bytes: Bytes,
    base64: Base64,
}

impl InBase64 {
    pub(super) fn new(bytes: Bytes) -> Self {
        Self {
            bytes,
            base64: Base64 {
                url_safe: false,
                padded: true,
            },
        }
    }

    /// In the URL-safe alphabet, `-` and `_` for `+` and `/`, as URLs and JSON Web Tokens write it.
    pub fn url_safe(self) -> Self {
        Self {
            base64: Base64 {
                url_safe: true,
                ..self.base64
            },
            ..self
        }
    }

    /// Without the `=` that pads the last group to four characters.
    pub fn unpadded(self) -> Self {
        Self {
            base64: Base64 {
                padded: false,
                ..self.base64
            },
            ..self
        }
    }

    /// Text a strict decoder must refuse, made from drawn bytes in this alphabet: non-zero pad bits
    /// where the last group has them, padding that's wrong, short, or there when this writes none,
    /// or a group cut off after its first character, such as `A` or `A=`, too few bits for a byte.
    /// Many decoders accept some of it, which is the point: a signature or a hash over the text
    /// then differs for the same bytes.
    pub fn non_canonical(self) -> NonCanonical {
        NonCanonical {
            bytes: self.bytes,
            encoding: Encoding::Base64(self.base64),
        }
    }
}

impl Domain<String> for InBase64 {
    /// The bytes, then their encoding, which draws nothing.
    fn draw(&self, source: &mut Source) -> String {
        let bytes = source.draw(self.bytes);
        self.base64.encoded(&bytes)
    }
}

/// Byte strings as hex text: made by [`Bytes::in_hex`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InHex {
    bytes: Bytes,
}

impl InHex {
    pub(super) fn new(bytes: Bytes) -> Self {
        Self { bytes }
    }

    /// Text a strict decoder must refuse, made from drawn bytes: their hex and a digit too many.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{bytes, for_all};
    ///
    /// for_all(bytes().in_hex().non_canonical())
    ///     .id("non_canonical_hex_has_a_digit_left_over")
    ///     .check(|text| assert_eq!(text.len() % 2, 1));
    /// ```
    pub fn non_canonical(self) -> NonCanonical {
        NonCanonical {
            bytes: self.bytes,
            encoding: Encoding::Hex,
        }
    }
}

impl Domain<String> for InHex {
    /// The bytes, then a flag for upper case, lower the simplest.
    fn draw(&self, source: &mut Source) -> String {
        let bytes = source.draw(self.bytes);
        hex(&bytes, source)
    }
}

/// Encoded text no encoder writes: made by [`InBase64::non_canonical`] and
/// [`InHex::non_canonical`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NonCanonical {
    bytes: Bytes,
    encoding: Encoding,
}

impl Domain<String> for NonCanonical {
    /// The bytes, then what makes their text wrong: in base64, which way it's wrong, of three where
    /// the last group has pad bits and two where it has none, then a cut group's padding; in hex, the case.
    fn draw(&self, source: &mut Source) -> String {
        let bytes = source.draw(self.bytes);
        match self.encoding {
            Encoding::Base64(base64) => base64.malformed(&bytes, source),
            Encoding::Hex => hex(&bytes, source) + "0",
        }
    }
}

/// How bytes become text.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Encoding {
    Base64(Base64),
    Hex,
}

/// Base64 in one of RFC 4648's two alphabets, padded or not.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Base64 {
    url_safe: bool,
    padded: bool,
}

impl Base64 {
    fn alphabet(self) -> &'static [u8; 64] {
        if self.url_safe { URL_SAFE } else { STANDARD }
    }

    /// `bytes` as this base64 writes them: each group of three bytes four digits, a last group of
    /// one or two bytes two or three, then `=` to four when padded.
    fn encoded(self, bytes: &[u8]) -> String {
        let alphabet = self.alphabet();
        let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for group in bytes.chunks(3) {
            let bits = group.iter().enumerate().fold(0_u32, |bits, (at, byte)| {
                bits | u32::from(*byte) << (16 - 8 * at)
            });
            let digits = group.len() + 1;
            for place in 0..digits {
                let index = (bits >> (18 - 6 * place)) & 0b11_1111;
                text.push(char::from(alphabet[index as usize]));
            }
            if self.padded {
                text.extend(std::iter::repeat_n('=', 4 - digits));
            }
        }
        text
    }

    /// `bytes`' text made wrong: a pad bit set, where the last group has some, the padding wrong, or
    /// the last group cut off. An even choice picks, in that order, so a saved choice keeps its
    /// meaning.
    fn malformed(self, bytes: &[u8], source: &mut Source) -> String {
        let text = self.encoded(bytes);
        let left = bytes.len() % 3;
        let way = match bytes.last() {
            Some(&last) if left != 0 => match source.even(2) {
                0 => return self.with_pad_bit(text, last, left),
                way => way,
            },
            _ => source.even(1) + 1,
        };
        if way == 1 {
            wrong_padding(text, left)
        } else {
            cut_off(text, left, source)
        }
    }

    /// `text` with the first unused bit of its last digit set: that digit is made from `last`, the
    /// last byte, the last group holding `left` bytes.
    fn with_pad_bit(self, mut text: String, last: u8, left: usize) -> String {
        let index = if left == 1 {
            (last & 0b11) << 4 | 0b1000
        } else {
            (last & 0b1111) << 2 | 0b10
        };
        let end = text.trim_end_matches('=').len();
        text.replace_range(
            end - 1..end,
            &char::from(self.alphabet()[usize::from(index)]).to_string(),
        );
        text
    }
}

/// `text`'s padding made wrong: one `=` short, or, where it has none, one `=` where none belongs or
/// one too few or too many where some does.
fn wrong_padding(mut text: String, left: usize) -> String {
    if text.ends_with('=') {
        text.pop();
        return text;
    }
    let padding = if left == 2 { 2 } else { 1 };
    text.extend(std::iter::repeat_n('=', padding));
    text
}

/// `text` with its last group's first digit alone, or, where `left` is 0 and its groups are whole,
/// one more digit, the first of either alphabet; then no padding, one `=`, or the three that fill
/// the group.
fn cut_off(mut text: String, left: usize, source: &mut Source) -> String {
    if left == 0 {
        text.push('A');
    } else {
        text.truncate(text.trim_end_matches('=').len() - left);
    }
    text.push_str(match source.even(2) {
        0 => "",
        1 => "=",
        _ => "===",
    });
    text
}

/// `bytes`' hex, two digits a byte, then a flag for upper case.
fn hex(bytes: &[u8], source: &mut Source) -> String {
    let upper = source.flag(0.5);
    bytes
        .iter()
        .map(|byte| {
            if upper {
                format!("{byte:02X}")
            } else {
                format!("{byte:02x}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
