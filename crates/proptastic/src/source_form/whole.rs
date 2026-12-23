//! A drawn whole number as a failure writes it (decision 188): at or near its type's bound by the
//! bound's name, `u64::MAX`, `i32::MIN + 2`; within one of a power of two from 2^17 in hex,
//! `0xFFFF_FFFF`, `0x1_0000_0000_u64`; any other in decimal. One of five digits or fewer is always
//! decimal, as it's below the least such power and far from any bound of 32 bits or more, so an
//! `i8`'s, a `u8`'s, an `i16`'s and a `u16`'s never change. Each form is source Rust reads as the
//! same number, so the pin line still compiles to the value that failed. An event's values keep
//! every number in decimal, as it is, for a program to read: [`raw`]. `PROPTASTIC_NUMBERS=decimal`
//! writes them so everywhere (decision 206): [`names_numbers`].

use std::cell::Cell;

use crate::form::Form;

/// How far from its bound a number is still named by it: two digits. The nearest multiple of
/// 1,000 to any bound of 32 bits or more is 295 from it (`4_294_967_000`), so a number a person
/// rounded, such as a threshold, prints as they wrote it.
const NEAR: u128 = 99;

/// The fewest bits a type's bound is named in: a number of five digits or fewer is always
/// decimal, and every bound of fewer bits, `u16::MAX`, has five, where every one of more is at
/// least 99 + 100,000 from zero.
const NAMED_BITS: u32 = 32;

/// The least power of two a number within one of is written in hex: the first past five digits.
const LEAST_POWER: u128 = 1 << 17;

thread_local! {
    /// Whether whole numbers are shown in decimal, as they are, never by a bound or in hex.
    static RAW: Cell<bool> = const { Cell::new(false) };

    /// Whether the property running on this thread writes its numbers by name and in hex, as
    /// `PROPTASTIC_NUMBERS` says.
    static NAMED: Cell<bool> = const { Cell::new(true) };
}

/// What `show` returns, with every whole number it shows written in decimal, as it is,
/// `4294967295` where people read `u32::MAX`: for what a program reads, an event's values.
pub(crate) fn raw<R>(show: impl FnOnce() -> R) -> R {
    /// Puts the flag back as it was, even when `show` panics.
    struct Restore(bool);

    impl Drop for Restore {
        fn drop(&mut self) {
            RAW.with(|raw| raw.set(self.0));
        }
    }

    let _restore = Restore(RAW.with(|raw| raw.replace(true)));
    show()
}

/// Writes whole numbers by a bound's name and in hex from here on, on this thread, or each in
/// decimal: as a property starts, which says so either way, so the next on its thread is its own.
pub(crate) fn names_numbers(named: bool) {
    NAMED.with(|kept| kept.set(named));
}

/// A fixed-width integer type: its name, and the magnitudes of its bounds.
#[derive(Clone, Copy)]
pub(crate) struct Width {
    /// The type's name, `u64`, which is its bounds' and its suffix's.
    pub name: &'static str,
    /// How many bits it has.
    pub bits: u32,
    /// Its largest number.
    pub max: u128,
    /// Its least number's magnitude: 0 for an unsigned type, whose least no negative number
    /// nears, and which five digits keep as `0`.
    pub min: u128,
}

/// A whole number by its sign and magnitude, so every type's fits one.
#[derive(Clone, Copy)]
pub(crate) struct Whole {
    pub negative: bool,
    pub magnitude: u128,
}

/// Whether whole numbers are shown as they are: inside [`raw`], or where the property asks.
pub(crate) fn is_raw() -> bool {
    RAW.with(Cell::get) || !NAMED.with(Cell::get)
}

/// `number` as people read it, `u64::MAX`, `0xFFFF_FFFF`, `50`, with no suffix; and in decimal,
/// as it is, while [`raw`], however long after it was drawn it's written.
pub(crate) fn shown(number: Whole, width: Width) -> Form {
    let named = bound(number, width).or_else(|| hex(number));
    let raw = decimal(number);
    Form::whole(named.unwrap_or_else(|| raw.clone()), raw)
}

/// `number` as Rust source: `u64::MAX`, `i32::MIN + 1`, `0xFFFF_FFFF_u64`, `50_u64`.
pub(crate) fn source(number: Whole, width: Width) -> String {
    let named = NAMED.with(Cell::get);
    let bound = named.then(|| bound(number, width)).flatten();
    bound.unwrap_or_else(|| {
        let hex = named.then(|| hex(number)).flatten();
        format!("{}_{}", hex.unwrap_or_else(|| decimal(number)), width.name)
    })
}

/// `-5`, the number as it is.
fn decimal(number: Whole) -> String {
    let sign = if number.negative { "-" } else { "" };
    format!("{sign}{}", number.magnitude)
}

/// `u64::MAX`, `u32::MAX - 99` or `i64::MIN + 2`, for a number within [`NEAR`] of its type's
/// bound, where the type has [`NAMED_BITS`] or more; none for any other.
fn bound(number: Whole, width: Width) -> Option<String> {
    if width.bits < NAMED_BITS {
        return None;
    }
    let (name, from, sign) = if number.negative {
        ("MIN", width.min - number.magnitude, " + ")
    } else {
        ("MAX", width.max - number.magnitude, " - ")
    };
    if from > NEAR {
        return None;
    }
    let near = if from == 0 {
        String::new()
    } else {
        format!("{sign}{from}")
    };
    Some(format!("{}::{name}{near}", width.name))
}

/// `0x7FFF_FFFF`, `0x1_0000_0000` or `-0x8000_0001`, for a number within one of a power of two
/// from [`LEAST_POWER`]: all ones, the high bit, or one past it; none for any other.
fn hex(number: Whole) -> Option<String> {
    let magnitude = number.magnitude;
    if magnitude < LEAST_POWER - 1 || !near_power(magnitude) {
        return None;
    }
    let sign = if number.negative { "-" } else { "" };
    Some(format!("{sign}0x{}", grouped(&format!("{magnitude:X}"))))
}

/// Whether `magnitude` is a power of two, or one either side of one.
fn near_power(magnitude: u128) -> bool {
    magnitude.is_power_of_two()
        || magnitude.checked_add(1).is_some_and(u128::is_power_of_two)
        || (magnitude - 1).is_power_of_two()
}

/// `digits` with an underscore between each four from the right: `1_0000_0000`.
fn grouped(digits: &str) -> String {
    let first = digits.len() % 4;
    let mut groups = vec![&digits[..first]];
    groups.extend(
        (first..digits.len())
            .step_by(4)
            .map(|at| &digits[at..at + 4]),
    );
    groups.retain(|group| !group.is_empty());
    groups.join("_")
}

#[cfg(test)]
mod tests;
