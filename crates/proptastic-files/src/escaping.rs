//! Which characters proptastic escapes in a value, a pin line or an event, so a drawn string can't
//! hide or reorder what a person or an agent reads (decisions 17 and 101): controls, format
//! characters (U+202E among them), surrogates, private use, unassigned code points, and the line
//! and paragraph separators, the general categories Cc, Cf, Cs, Co, Cn, Zl and Zp as Unicode
//! [`UNICODE`] assigns them, the contract's `escaping`.
//!
//! The version is the contract's, never the toolchain's: `char`'s own methods move with Rust's
//! Unicode, so a character assigned since would print as an escape on one toolchain and as itself
//! on another. The table is written from Unicode's own data, `unicode/` beside this crate, by
//! `BLESS=1 cargo test -p proptastic-files escaping`, and the tests check it against that data.

use std::cmp::Ordering;

mod table;

pub use table::UNICODE;

/// Whether `c` is escaped: a control, format, surrogate, private-use, unassigned or separator
/// character, as Unicode [`UNICODE`] says.
pub fn escaped(c: char) -> bool {
    let point = u32::from(c);
    // The ranges are ascending and apart, so at most one holds `point`.
    let held = table::RANGES.binary_search_by(|&(first, last)| {
        if last < point {
            Ordering::Less
        } else if first > point {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
    held.is_ok()
}

/// `text` with each escaped character written as JSON's escape, `\u202e`, a character past the
/// Basic Multilingual Plane as its two surrogates' (decision 17). For JSON that escapes the rest
/// already, as serde_json's does: its syntax is ASCII, so only a string can hold one.
pub fn json_escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if escaped(c) {
            let mut units = [0_u16; 2];
            for unit in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests;
