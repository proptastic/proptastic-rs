//! A finite float as every edition prints it (decision 195): as the javadoc of JDK 19 and later
//! specifies Java's `Double.toString` and `Float.toString`. Rust's `Debug` picks the same digits
//! but for two cases, and lays them out its own way, `1e-5` and `0.0001` where Java writes
//! `1.0E-5` and `1.0E-4`.
//!
//! The digits: of the decimals that round to the value, those of the fewest digits, or of one or
//! two where one is the fewest, and of those the closest, the one whose last digit is even on a
//! tie. So the least `f64` is `4.9E-324`, where `Debug` writes the one digit, `5e-324`, and the
//! `f32` 2^-12 is `2.4414062E-4`, where `Debug` rounds the tie up, `0.00024414063`. The layout:
//! written out from 10^-3 up to, not including, 10^7, else in E notation.
//!
//! The arithmetic is exact: the value's own decimal expansion, which `{:.800e}` writes in full
//! (no `f64` needs more than 767 significant digits), and a candidate rounds to the value when
//! Rust's parser, correctly rounded, reads it back as the value.

use std::fmt::LowerExp;
use std::str::FromStr;

/// The digits after the first that `{:e}` writes to give any value's expansion in full.
const IN_FULL: usize = 800;

/// A float this module writes: `f64` or `f32`.
pub(crate) trait Float: Copy + PartialEq + LowerExp + FromStr {
    /// The most digits a shortest decimal of the type needs: 17 for `f64`, 9 for `f32`.
    const MOST: usize;
}

impl Float for f64 {
    const MOST: usize = 17;
}

impl Float for f32 {
    const MOST: usize = 9;
}

/// A decimal's digits, the first not zero, and the power of ten of the first.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Decimal {
    digits: Vec<u8>,
    exponent: i32,
}

/// `magnitude`, finite and above zero, as Java 19 writes it. A decimal of `F::MOST` digits always
/// reads back, so the search for the fewest ends there.
pub(crate) fn written<F: Float>(magnitude: F) -> String {
    let exact = expansion(magnitude);
    let reads_back = |decimal: &Decimal| decimal.text().parse::<F>().ok() == Some(magnitude);
    let mut fewest = 1;
    while fewest < F::MOST && {
        let (below, above) = either_side(&exact, fewest);
        !reads_back(&below) && !reads_back(&above)
    } {
        fewest += 1;
    }
    laid_out(&closest(&exact, fewest.max(2), reads_back))
}

/// The value's whole decimal expansion, its trailing zeros dropped.
fn expansion<F: Float>(magnitude: F) -> Decimal {
    let text = format!("{magnitude:.IN_FULL$e}");
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let mut digits: Vec<u8> = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|digit| digit - b'0')
        .collect();
    while digits.len() > 1 && digits.last() == Some(&0) {
        digits.pop();
    }
    Decimal {
        digits,
        exponent: exponent.parse().unwrap_or(0),
    }
}

/// The decimals of `length` digits at and above `exact`, or the same one twice when `exact` has
/// no more digits than that.
fn either_side(exact: &Decimal, length: usize) -> (Decimal, Decimal) {
    let mut below = exact.digits.clone();
    below.resize(length, 0);
    let below = Decimal {
        digits: below,
        exponent: exact.exponent,
    };
    if exact.digits.len() <= length {
        return (below.clone(), below);
    }
    let above = below.next();
    (below, above)
}

/// Of the decimals of `length` digits either side of `exact`, the nearer, the one whose last
/// digit is even on a tie, if it reads back, else the other. One of them does: a shorter decimal
/// that reads back lies beyond the one on its side. Only the one below can be nearer and not read
/// back: the decimals that do reach no further below a value than above it, and half as far below
/// a power of two.
fn closest(exact: &Decimal, length: usize, reads_back: impl Fn(&Decimal) -> bool) -> Decimal {
    let (below, above) = either_side(exact, length);
    let below_is_nearer = match rest_against_half(&exact.digits[length.min(exact.digits.len())..]) {
        std::cmp::Ordering::Less => true,
        std::cmp::Ordering::Greater => false,
        std::cmp::Ordering::Equal => below.digits.last().is_some_and(|last| last % 2 == 0),
    };
    if below_is_nearer && reads_back(&below) {
        below
    } else {
        above
    }
}

/// How the digits past the cut, as a fraction of the last digit kept, compare with a half.
fn rest_against_half(rest: &[u8]) -> std::cmp::Ordering {
    match rest.split_first() {
        None => std::cmp::Ordering::Less,
        Some((&5, after)) if after.iter().all(|&digit| digit == 0) => std::cmp::Ordering::Equal,
        Some((&first, _)) if first >= 5 => std::cmp::Ordering::Greater,
        Some(_) => std::cmp::Ordering::Less,
    }
}

impl Decimal {
    /// The decimal one unit in its last digit above, `1.00` above `0.999`.
    fn next(&self) -> Decimal {
        let mut digits = self.digits.clone();
        for digit in digits.iter_mut().rev() {
            if *digit == 9 {
                *digit = 0;
            } else {
                *digit += 1;
                return Decimal {
                    digits,
                    exponent: self.exponent,
                };
            }
        }
        digits.insert(0, 1);
        digits.pop();
        Decimal {
            digits,
            exponent: self.exponent + 1,
        }
    }

    /// The digits as text Rust's parser reads: `4.9e-324`.
    fn text(&self) -> String {
        let digits: String = self
            .digits
            .iter()
            .map(|digit| char::from(b'0' + digit))
            .collect();
        format!("{}.{}e{}", &digits[..1], &digits[1..], self.exponent)
    }
}

/// `0.001` and `9999999.0` written out; `1.0E-4` and `1.0E7` in E notation.
fn laid_out(decimal: &Decimal) -> String {
    let mut digits: String = decimal
        .digits
        .iter()
        .map(|digit| char::from(b'0' + digit))
        .collect();
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    let exponent = decimal.exponent;
    if (-3..7).contains(&exponent) {
        return written_out(&digits, exponent);
    }
    let rest = if digits.len() == 1 { "0" } else { &digits[1..] };
    format!("{}.{rest}E{exponent}", &digits[..1])
}

/// The digits, the first at 10^`exponent`, with at least one after the point.
fn written_out(digits: &str, exponent: i32) -> String {
    let Ok(first) = usize::try_from(exponent) else {
        let zeros = "0".repeat(usize::try_from(-exponent - 1).unwrap_or(0));
        return format!("0.{zeros}{digits}");
    };
    let whole = first + 1;
    if digits.len() <= whole {
        return format!("{digits}{}.0", "0".repeat(whole - digits.len()));
    }
    format!("{}.{}", &digits[..whole], &digits[whole..])
}

#[cfg(test)]
mod tests;
