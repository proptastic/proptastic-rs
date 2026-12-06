//! Named alphabets for [`strings().from(…)`](crate::domains::Strings::from), every one ASCII, each
//! in the order `strings()` ranks characters, so a counterexample shrinks to the same character
//! either way: `strings().from([alphabets::LETTERS, alphabets::DIGITS])` (decision 96, E27).
//!
//! They're text, not types: give several and their characters follow one another, a character in
//! two drawn twice as often. Formats such as an email or a host name aren't alphabets.

/// The ten digits.
pub const DIGITS: &str = "0123456789";

/// The digits, then the hex letters, lower case first.
pub const HEX_DIGITS: &str = "0123456789abcdefABCDEF";

/// The lower-case letters.
pub const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";

/// The upper-case letters.
pub const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// The letters, lower case first.
pub const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// The letters, lower case first, then the digits.
pub const ALPHANUMERIC: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// Printable ASCII in strings' own order: the letters, the digits, the space, then punctuation.
pub const PRINTABLE_ASCII: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 \
                                   !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";

/// ASCII's whitespace, the space first: the space, tab, line feed, carriage return, vertical tab
/// and form feed.
pub const WHITESPACE: &str = " \t\n\r\u{b}\u{c}";
