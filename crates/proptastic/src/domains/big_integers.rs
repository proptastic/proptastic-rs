//! `big_integers()`, `num_bigint::BigInt`s, behind the `num-bigint` feature (the contract's
//! `bigint` scalar, decisions 87 and 88).

use num_bigint::{BigInt, BigUint};

use super::integers::empty;
use super::whole::WIDTHS;
use crate::{Domain, Source};

/// How often the range's near end is drawn at random: as often as its far end.
const NEAR_END: f64 = 1.0 / 16.0;

/// Integers of any size, `BigInt`s: unbounded, -2^127 to 2^127-1, `i128`'s range, so
/// `big_integers()` and `integers::<i128>()` draw the same values from the same choices, as the
/// Java edition's `bigIntegers()` does. Bound it with `.at_least(n)`, `.at_most(n)`,
/// `.greater_than(n)` and `.less_than(n)`, past `i128`'s ends if you like: a bound past an end
/// moves the other end a range's width beyond it.
///
/// As `integers::<T>()` does, it orders the range from the number nearest 0 outwards, the positive
/// before the negative, so a counterexample shrinks toward 0, or the bound nearest it, and both
/// bounds are drawn often. A number takes one 64-bit choice for each 64 bits of the range, the
/// most significant first, and no length choice.
///
/// ```
/// use num_bigint::BigInt;
/// use proptastic::{big_integers, for_all};
///
/// for_all(big_integers().at_least(0).at_most(BigInt::from(1) << 200))
///     .id("a_big_integer_has_its_bits")
///     .tries(50)
///     .check(|n| assert!(n.bits() <= 201));
/// ```
#[cfg_attr(docsrs, doc(cfg(feature = "num-bigint")))]
pub fn big_integers() -> BigIntegers {
    BigIntegers::new("big_integers()".to_string(), None, None)
}

/// Integers of any size in a range: made by [`big_integers`].
#[cfg_attr(docsrs, doc(cfg(feature = "num-bigint")))]
#[derive(Debug, Clone)]
pub struct BigIntegers {
    /// How the domain was written, `big_integers().at_least(10)`, for an error to quote.
    said: String,
    low: Option<BigInt>,
    high: Option<BigInt>,
    /// The number nearest 0, index 0.
    origin: BigInt,
    /// How far the nearer end is from the origin.
    near: BigUint,
    /// How many numbers past the origin there are: the largest index.
    span: BigUint,
    /// Whether the farther end is above the origin.
    upper: bool,
}

impl BigIntegers {
    /// The numbers from `low` to `high`, an end left out `i128`'s, or a range's width past the
    /// other bound when that bound is past it.
    #[track_caller]
    fn new(said: String, low: Option<BigInt>, high: Option<BigInt>) -> Self {
        let least = BigInt::from(i128::MIN);
        let most = BigInt::from(i128::MAX);
        let width = &most - &least;
        let min = match (&low, &high) {
            (Some(low), _) => low.clone(),
            (None, Some(high)) if *high < least => high - &width,
            (None, _) => least,
        };
        let max = match (&high, &low) {
            (Some(high), _) => high.clone(),
            (None, Some(low)) if *low > most => low + &width,
            (None, _) => most,
        };
        if min > max {
            panic!("{}", empty(&said, "big_integers()", &min, &max));
        }
        let zero = BigInt::from(0);
        let origin = zero.clamp(min.clone(), max.clone());
        let up = magnitude(&max - &origin);
        let down = magnitude(&origin - &min);
        Self {
            said,
            low,
            high,
            origin,
            near: up.clone().min(down.clone()),
            upper: up > down,
            span: up + down,
        }
    }

    /// `n` or more.
    #[track_caller]
    pub fn at_least(self, n: impl Into<BigInt>) -> Self {
        let n = n.into();
        let said = format!("{}.at_least({n})", self.said);
        Self::new(said, Some(n), self.high)
    }

    /// `n` or less.
    #[track_caller]
    pub fn at_most(self, n: impl Into<BigInt>) -> Self {
        let n = n.into();
        let said = format!("{}.at_most({n})", self.said);
        Self::new(said, self.low, Some(n))
    }

    /// More than `n`.
    #[track_caller]
    pub fn greater_than(self, n: impl Into<BigInt>) -> Self {
        let n = n.into();
        let said = format!("{}.greater_than({n})", self.said);
        Self::new(said, Some(n + 1), self.high)
    }

    /// Less than `n`.
    #[track_caller]
    pub fn less_than(self, n: impl Into<BigInt>) -> Self {
        let n = n.into();
        let said = format!("{}.less_than({n})", self.said);
        Self::new(said, self.low, Some(n - 1))
    }

    /// The near end's index, where it isn't the origin: the last of the pairs either side of it.
    fn near_end(&self) -> Option<BigUint> {
        if self.near == BigUint::ZERO {
            return None;
        }
        let paired = &self.near * 2_u32;
        Some(if self.upper { paired } else { paired - 1_u32 })
    }

    /// The number at `index`: the origin, then a pair either side of it for each step out, the
    /// positive first, until the near end; past it, on toward the far end.
    fn at(&self, index: BigUint) -> BigInt {
        let paired = &self.near * 2_u32;
        if index <= paired {
            let half = BigInt::from(&index >> 1);
            return if index.bit(0) {
                &self.origin + half + 1
            } else {
                &self.origin - half
            };
        }
        let rest = BigInt::from(index - paired);
        let near = BigInt::from(self.near.clone());
        if self.upper {
            &self.origin + near + rest
        } else {
            &self.origin - near - rest
        }
    }
}

impl BigIntegers {
    /// The index of `number`, the inverse of [`at`](Self::at); none outside the range.
    fn index_of(&self, number: &BigInt) -> Option<BigUint> {
        let above = *number > self.origin;
        let out = magnitude(if above {
            number - &self.origin
        } else {
            &self.origin - number
        });
        let index = if out <= self.near {
            if above {
                out * 2_u32 - 1_u32
            } else {
                out * 2_u32
            }
        } else if above == self.upper {
            &self.near + out
        } else {
            return None;
        };
        (index <= self.span).then_some(index)
    }

    /// The indices of the widths in range that aren't its ends, in the contract's order (decision
    /// 149), each as many limbs as `count`.
    fn widths(&self, count: usize) -> Vec<Vec<u64>> {
        let near = self.near_end();
        WIDTHS
            .iter()
            .filter_map(|&width| self.index_of(&BigInt::from(width)))
            .filter(|index| *index != self.span && Some(index) != near.as_ref())
            .map(|index| padded(&index, count))
            .collect()
    }
}

impl Domain<BigInt> for BigIntegers {
    fn draw(&self, source: &mut Source) -> BigInt {
        let bound = limbs(&self.span);
        let near = self.near_end().map(|near| padded(&near, bound.len()));
        let widths = self.widths(bound.len());
        let index = source.wider(&bound, (near.as_deref(), NEAR_END), &widths);
        self.at(index_of(&index))
    }
}

/// A difference known not to be negative, as its magnitude.
fn magnitude(number: BigInt) -> BigUint {
    number.into_parts().1
}

/// `number`'s 64-bit limbs, the most significant first: at least one.
fn limbs(number: &BigUint) -> Vec<u64> {
    let mut limbs = number.to_u64_digits();
    if limbs.is_empty() {
        limbs.push(0);
    }
    limbs.reverse();
    limbs
}

/// `number`'s limbs, the most significant first, with 0s before them to make `count`.
fn padded(number: &BigUint, count: usize) -> Vec<u64> {
    let limbs = limbs(number);
    let mut out = vec![0; count.saturating_sub(limbs.len())];
    out.extend(limbs);
    out
}

/// The number limbs write, the most significant first.
fn index_of(limbs: &[u64]) -> BigUint {
    limbs
        .iter()
        .fold(BigUint::ZERO, |index, &limb| (index << 64_u32) + limb)
}

#[cfg(test)]
mod tests;
