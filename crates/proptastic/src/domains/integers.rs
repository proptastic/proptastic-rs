//! `integers::<T>()`, every integer type from `i8` to `u128`, bounded by the words of decision 8.

use std::any::TypeId;
use std::fmt::{Debug, Display};
use std::rc::Rc;

use super::whole::Whole;
use super::written_range::WrittenRange;
use crate::typed::Amount;
use crate::{Domain, Source};

/// An integer type `integers::<T>()` draws: `i8` to `i128`, `u8` to `u128`, `isize` and `usize`.
/// Sealed: proptastic draws its own.
pub trait Integer: Copy + Display + sealed::Keyed + 'static {}

mod sealed {
    /// An integer by its key: an unsigned 128-bit image of it that keeps its order.
    pub trait Keyed: Sized {
        const LEAST: Self;
        const MOST: Self;
        const ZERO: Self;
        fn key(self) -> u128;
        fn from_key(key: u128) -> Self;
    }
}

/// The top bit, which a signed integer's key flips, so the least is key 0.
const SIGN: u128 = 1 << 127;

macro_rules! signed {
    ($($integer:ty),*) => {$(
        impl Integer for $integer {}

        impl sealed::Keyed for $integer {
            const LEAST: Self = <$integer>::MIN;
            const MOST: Self = <$integer>::MAX;
            const ZERO: Self = 0;

            fn key(self) -> u128 {
                (i128::from(self) as u128) ^ SIGN
            }

            fn from_key(key: u128) -> Self {
                ((key ^ SIGN) as i128) as $integer
            }
        }
    )*};
}

macro_rules! unsigned {
    ($($integer:ty),*) => {$(
        impl Integer for $integer {}

        impl sealed::Keyed for $integer {
            const LEAST: Self = <$integer>::MIN;
            const MOST: Self = <$integer>::MAX;
            const ZERO: Self = 0;

            fn key(self) -> u128 {
                u128::from(self)
            }

            fn from_key(key: u128) -> Self {
                key as $integer
            }
        }
    )*};
}

signed!(i8, i16, i32, i64, i128);
unsigned!(u8, u16, u32, u64, u128);

// The platform's widths, drawn through 64 bits: their keys are those of `i64` and `u64`.
impl Integer for isize {}

impl sealed::Keyed for isize {
    const LEAST: Self = isize::MIN;
    const MOST: Self = isize::MAX;
    const ZERO: Self = 0;

    fn key(self) -> u128 {
        (self as i64).key()
    }

    fn from_key(key: u128) -> Self {
        i64::from_key(key) as isize
    }
}

impl Integer for usize {}

impl sealed::Keyed for usize {
    const LEAST: Self = usize::MIN;
    const MOST: Self = usize::MAX;
    const ZERO: Self = 0;

    fn key(self) -> u128 {
        self as u128
    }

    fn from_key(key: u128) -> Self {
        key as usize
    }
}

/// Every value of the integer type `T`; bound it with `.at_least(n)`, `.at_most(n)`,
/// `.greater_than(n)` and `.less_than(n)`, or write a range, `1..=100`, where a domain goes. Name
/// the type where nothing else does, `integers::<i64>()`.
///
/// A choice of 0 draws the number nearest 0, then they go outwards, the positive before the
/// negative: so a counterexample shrinks toward 0, or the bound nearest it. Both ends are drawn
/// often. `integers::<i32>()` draws -1 as the choice `2/4294967295`; a 128-bit integer takes two
/// choices, the most significant first.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, integers};
///
/// for_all(integers::<i64>())
///     .id("a_number_comes_back_from_its_bytes")
///     .check(|n| assert_eq!(i64::from_le_bytes(n.to_le_bytes()), n));
/// ```
pub fn integers<T: Integer>() -> Integers<T> {
    Integers::all()
}

/// Integers of type `T` in a range: made by [`integers`].
#[derive(Debug, Clone)]
pub struct Integers<T> {
    min: T,
    max: T,
    whole: Whole,
    /// The keys `.excluding` left out, in or out of range, so a bound after it leaves them out too
    /// (decision 92).
    left_out: Rc<[u128]>,
    /// How the domain was written, `integers::<i32>().at_least(10)`, for an error to quote.
    said: String,
}

impl<T: Integer> Integers<T> {
    pub(crate) fn all() -> Self {
        let said = format!("integers::<{}>()", std::any::type_name::<T>());
        Self::between(T::LEAST, T::MOST, said, true)
    }

    /// From `min` to `max`, written as `said`, leaning to the widths in range where `widths` says.
    fn between(min: T, max: T, said: String, widths: bool) -> Self {
        Self {
            min,
            max,
            whole: Whole::new(min.key(), max.key(), T::ZERO.key()).with_widths(widths),
            left_out: Rc::new([]),
            said,
        }
    }

    /// These integers without the lean to widths: a part of another domain, a length's seconds or a
    /// decimal's digits, whose own edges are its domain's (decision 149).
    pub(crate) fn without_widths(self) -> Self {
        Self {
            whole: self.whole.with_widths(false),
            ..self
        }
    }

    /// `n` or more.
    ///
    /// # Panics
    ///
    /// When the bounds leave no integer to draw: `.at_most(5).at_least(10)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers};
    ///
    /// for_all(integers::<u32>().at_least(1))
    ///     .id("a_number_above_zero_divides_itself")
    ///     .check(|n| assert_eq!(n / n, 1));
    /// ```
    #[track_caller]
    pub fn at_least(self, n: T) -> Self {
        let max = self.max;
        self.bounded(format!("at_least({n})"), n, max)
    }

    /// `n` or less.
    ///
    /// # Panics
    ///
    /// When the bounds leave no integer to draw: `.at_least(10).at_most(5)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers};
    ///
    /// for_all(integers::<u8>().at_most(99))
    ///     .id("a_number_to_99_has_two_digits_at_most")
    ///     .check(|n| assert!(n.to_string().len() <= 2));
    /// ```
    #[track_caller]
    pub fn at_most(self, n: T) -> Self {
        let min = self.min;
        self.bounded(format!("at_most({n})"), min, n)
    }

    /// More than `n`.
    ///
    /// # Panics
    ///
    /// When no integer of `T` is more than `n`, `integers::<u8>().greater_than(255)`, or the bounds
    /// leave none to draw.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers};
    ///
    /// for_all(integers::<i32>().greater_than(0))
    ///     .id("half_a_positive_number_is_less")
    ///     .check(|n| assert!(n / 2 < n));
    /// ```
    #[track_caller]
    pub fn greater_than(self, n: T) -> Self {
        let word = format!("greater_than({n})");
        match above(n) {
            Some(min) => {
                let max = self.max;
                self.bounded(word, min, max)
            }
            None => panic!("{}", self.beyond(&word, "greater than", n)),
        }
    }

    /// Less than `n`.
    ///
    /// # Panics
    ///
    /// When no integer of `T` is less than `n`, `integers::<u8>().less_than(0)`, or the bounds
    /// leave none to draw.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers};
    ///
    /// let digits = [0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9];
    /// for_all(integers::<usize>().less_than(digits.len()))
    ///     .id("an_index_below_the_length_reaches_an_element")
    ///     .check(|index| assert_eq!(digits.get(index), Some(&(index as u8))));
    /// ```
    #[track_caller]
    pub fn less_than(self, n: T) -> Self {
        let word = format!("less_than({n})");
        match below(n) {
            Some(max) => {
                let min = self.min;
                self.bounded(word, min, max)
            }
            None => panic!("{}", self.beyond(&word, "less than", n)),
        }
    }

    /// This domain without `values`, each stepped over by its index, so the rest are drawn in the
    /// same order and a shrink never lands on one left out: `.excluding([0])`. An end left out
    /// passes its edge to the next number in on its side, and a bound after it keeps them left out.
    /// Refused if none is left.
    #[track_caller]
    pub fn excluding(self, values: impl crate::IntoExcluding<T>) -> Self {
        let said = format!("{}.excluding(…)", self.said);
        let values = values.into_excluded().values(&said);
        let keys: Vec<u128> = values.into_iter().map(|value| value.key()).collect();
        let left_out = self.left_out.iter().chain(&keys).copied().collect();
        Self {
            said,
            left_out,
            ..self
        }
        .without(keys)
    }

    /// This domain with the keys `keys` stepped over: refused, as it's written, if none is left.
    #[track_caller]
    fn without(self, keys: impl IntoIterator<Item = u128>) -> Self {
        let Some(whole) = self.whole.without(keys) else {
            panic!("proptastic: {} leaves no value to draw", self.said);
        };
        Self { whole, ..self }
    }

    /// This domain from `min` to `max`, said with `word` after it: an empty range refused.
    #[track_caller]
    fn bounded(self, word: String, min: T, max: T) -> Self {
        let written = format!("{}.{word}", self.said);
        if min.key() > max.key() {
            let base = format!("integers::<{}>()", std::any::type_name::<T>());
            panic!("{}", empty(&written, &base, min, max));
        }
        let bounded = Self::between(min, max, written, self.whole.leans_to_widths());
        let keys = self.left_out.to_vec();
        Self {
            left_out: self.left_out,
            ..bounded
        }
        .without(keys)
    }

    /// Refuses `range` if it holds no integer, naming it as written: `10..=1`.
    #[track_caller]
    pub(crate) fn refuse_empty(range: &WrittenRange<T>)
    where
        T: PartialOrd + Debug,
    {
        let holds = |range: &WrittenRange<T>| range.holds(T::LEAST, T::MOST, below);
        if let Some(refusal) = range.refusal(holds, std::any::type_name::<T>()) {
            panic!("{}", refusal.of_domain(range));
        }
    }

    /// The error for a bound past the type's end: `greater_than(i8::MAX)`.
    fn beyond(&self, word: &str, relation: &str, n: T) -> String {
        format!(
            "proptastic: {}.{word} has no values, because no {} is {relation} {n}.",
            self.said,
            std::any::type_name::<T>()
        )
    }
}

impl<T: Integer> Domain<T> for Integers<T> {
    fn draw(&self, source: &mut Source) -> T {
        let at = source.mark();
        let key = self.whole.draw(source);
        let one_choice = source.mark() == at + 1;
        // the lean is only a whole-number domain's own value's, never another domain's part
        if one_choice && self.whole.leans_to_widths() && self.min.key() >= T::ZERO.key() {
            let (of, most) = (TypeId::of::<T>(), self.max.key());
            source.trades(at, Amount { of, most });
        }
        T::from_key(key)
    }

    fn plain_choices(&self, value: &T) -> Option<Vec<u64>> {
        self.whole.choices_of(value.key())
    }
}

/// A number in `[min, max]`, drawn as `integers::<T>()` draws one, for a domain that draws whole
/// numbers on its way to its own values.
pub(crate) fn drawn_between<T: Integer>(min: T, max: T, source: &mut Source) -> T {
    T::from_key(Whole::new(min.key(), max.key(), T::ZERO.key()).draw(source))
}

/// The integer after `n`, if `T` has one.
fn above<T: Integer>(n: T) -> Option<T> {
    (n.key() != T::MOST.key()).then(|| T::from_key(n.key() + 1))
}

/// The integer before `n`, if `T` has one.
fn below<T: Integer>(n: T) -> Option<T> {
    (n.key() != T::LEAST.key()).then(|| T::from_key(n.key() - 1))
}

/// The error for bounds with nothing between them, in the person's words (Java's `RangeDomain`).
pub(crate) fn empty(written: &str, base: &str, min: impl Display, max: impl Display) -> String {
    format!(
        "proptastic: {written} has no values, because {min} is above {max}.\nSwap the bounds, or \
         drop one:\n  {base}.at_least({max}).at_most({min})"
    )
}

#[cfg(test)]
mod tests;
