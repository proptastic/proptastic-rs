//! A collection's size: `of_size((at_least(1), at_most(50)))`, `of_size(at_most(9))`, `of_size(3)`
//! or `of_size(1..=50)`, and `non_empty()` (decision 8, R1).

use std::fmt;
use std::ops::{Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};

use super::written_range::WrittenRange;

/// The longest a collection is unless sized.
pub(crate) const MAX: usize = 100;

/// A size of `n` or more: `of_size(at_least(1))`.
///
/// # Examples
///
/// ```
/// use proptastic::{at_least, at_most, booleans, for_all, lists};
///
/// for_all(lists(booleans()).of_size((at_least(1), at_most(5))))
///     .id("a_short_list_has_a_first")
///     .check(|flags| assert!(flags.first().is_some()));
/// ```
pub fn at_least(n: usize) -> Bound {
    Bound::new(true, n as i128)
}

/// A size of `n` or less: `of_size(at_most(50))`.
///
/// # Examples
///
/// ```
/// use proptastic::{at_most, for_all, integers, lists};
///
/// for_all(lists(integers::<u8>()).of_size(at_most(4)))
///     .id("four_bytes_fit_a_u32")
///     .check(|bytes| assert!(bytes.iter().fold(0_u64, |total, byte| total * 256 + u64::from(*byte)) <= u64::from(u32::MAX)));
/// ```
pub fn at_most(n: usize) -> Bound {
    Bound::new(false, n as i128)
}

/// A size of more than `n`: `of_size(greater_than(0))`.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, greater_than, integers, lists};
///
/// for_all(lists(integers::<i32>()).of_size(greater_than(0)))
///     .id("a_list_with_an_element_has_a_least")
///     .check(|list| assert!(list.iter().min().is_some()));
/// ```
pub fn greater_than(n: usize) -> Bound {
    Bound::new(true, n as i128 + 1)
}

/// A size of less than `n`: `of_size(less_than(10))`.
///
/// # Examples
///
/// ```
/// use proptastic::{booleans, for_all, less_than, lists};
///
/// for_all(lists(booleans()).of_size(less_than(10)))
///     .id("fewer_than_ten_flags_count_in_a_digit")
///     .check(|flags| assert!(flags.len().to_string().len() == 1));
/// ```
pub fn less_than(n: usize) -> Bound {
    Bound::new(false, n as i128 - 1)
}

/// One end of a size, inclusive: made by [`at_least`], [`at_most`], [`greater_than`] and
/// [`less_than`], for `of_size(…)`. Two go as a tuple, `of_size((at_least(1), at_most(50)))`, as
/// Rust has no overloads (R1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bound {
    lower: bool,
    n: i128,
}

impl Bound {
    fn new(lower: bool, n: i128) -> Self {
        Self { lower, n }
    }
}

impl fmt::Display for Bound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let word = if self.lower { "at_least" } else { "at_most" };
        write!(f, "{word}({})", self.n)
    }
}

/// What `of_size` takes: a size, `3`; a bound, `at_most(50)`; two bounds as a tuple,
/// `(at_least(1), at_most(50))`; or a range with its Rust meaning, `1..=50`, `0..50`, `..=8`, `2..`
/// (decision 10). A bound not said is 0 below and, above, 100 or twice the lower, whichever is more,
/// so `at_least(500)` still varies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Size {
    lower: Option<i128>,
    upper: Option<i128>,
    /// As it was written, for an error to quote.
    written: String,
    /// The range it was written as, if it was one: `1..=50`.
    range: Option<WrittenRange<usize>>,
}

impl Size {
    fn of(bounds: &[Bound], written: String) -> Self {
        let mut size = Self {
            lower: None,
            upper: None,
            written,
            range: None,
        };
        for bound in bounds {
            if bound.lower {
                size.lower = Some(bound.n);
            } else {
                size.upper = Some(bound.n);
            }
        }
        size
    }

    /// The sizes in `range`, from `lower` to `upper`.
    fn in_range(range: WrittenRange<usize>, lower: Option<i128>, upper: Option<i128>) -> Self {
        Self {
            lower,
            upper,
            written: range.to_string(),
            range: Some(range),
        }
    }

    /// The least and the most, or the error for a size with nothing between its bounds.
    pub(crate) fn range(&self) -> Result<(usize, usize), String> {
        self.range_of("of_size", "size")
    }

    /// The least and the most, or the error for nothing between its bounds, naming the `word`
    /// that took it and what it has none of, `length` for `of_length`.
    pub(crate) fn range_of(&self, word: &str, one: &str) -> Result<(usize, usize), String> {
        if let Some(error) = self.range_refused(word, one) {
            return Err(error);
        }
        let least = self.lower.unwrap_or(0);
        let most = self
            .upper
            .unwrap_or((2 * least).max(MAX as i128))
            .min(usize::MAX as i128);
        if least > most {
            return Err(format!(
                "proptastic: {word}({}) has no {one}s, because {least} is above {most}.\nSwap the \
                 bounds, or drop one:\n  {word}((at_least({most}), at_most({least})))",
                self.written
            ));
        }
        Ok((least as usize, most as usize))
    }

    /// The error for a range that holds no sizes, naming it and the range to write as Rust does:
    /// `of_size(10..=1)`, and `of_size(1..=10)` in its place.
    fn range_refused(&self, word: &str, one: &str) -> Option<String> {
        let range = self.range.as_ref()?;
        let holds =
            |range: &WrittenRange<usize>| range.holds(0, usize::MAX, |end| end.checked_sub(1));
        let refusal = range.refusal(holds, one)?;
        let fix = refusal.fix.map_or_else(String::new, |(what, range)| {
            format!("\n{what}:\n  {word}({range})")
        });
        Some(format!(
            "proptastic: {word}({range}) has no {one}s, because {}.{fix}",
            refusal.reason
        ))
    }
}

impl From<usize> for Size {
    fn from(n: usize) -> Self {
        Self::of(&[at_least(n), at_most(n)], n.to_string())
    }
}

impl From<Bound> for Size {
    fn from(bound: Bound) -> Self {
        Self::of(&[bound], bound.to_string())
    }
}

impl From<(Bound, Bound)> for Size {
    fn from((first, second): (Bound, Bound)) -> Self {
        Self::of(&[first, second], format!("({first}, {second})"))
    }
}

impl From<RangeInclusive<usize>> for Size {
    fn from(range: RangeInclusive<usize>) -> Self {
        let (start, end) = (*range.start() as i128, *range.end() as i128);
        Self::in_range(WrittenRange::from(&range), Some(start), Some(end))
    }
}

impl From<Range<usize>> for Size {
    fn from(range: Range<usize>) -> Self {
        let (start, end) = (range.start as i128, range.end as i128);
        Self::in_range(WrittenRange::from(&range), Some(start), Some(end - 1))
    }
}

impl From<RangeFrom<usize>> for Size {
    fn from(range: RangeFrom<usize>) -> Self {
        Self::in_range(WrittenRange::from(&range), Some(range.start as i128), None)
    }
}

impl From<RangeTo<usize>> for Size {
    fn from(range: RangeTo<usize>) -> Self {
        Self::in_range(
            WrittenRange::from(&range),
            None,
            Some(range.end as i128 - 1),
        )
    }
}

impl From<RangeToInclusive<usize>> for Size {
    fn from(range: RangeToInclusive<usize>) -> Self {
        Self::in_range(WrittenRange::from(&range), None, Some(range.end as i128))
    }
}

/// A collection's least and most elements, and the average size asked for, if any: what its
/// chance of one more past the least is worked from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sizing {
    pub(crate) least: usize,
    pub(crate) most: usize,
    pub(crate) average: Option<f64>,
}

/// A collection's chance of one more element past its least, at random: about 7 more on average.
pub(crate) const MORE: f64 = 0.875;

/// The chance of one more element past `least`: [`MORE`], or what `average` needs. Each element
/// past the least is one more flag, so the extra is geometric, its mean `p / (1 - p)`.
pub(crate) fn more(average: Option<f64>, least: usize) -> f64 {
    match average {
        Some(average) => {
            let extra = (average - least as f64).max(0.0);
            extra / (extra + 1.0)
        }
        None => MORE,
    }
}

/// Panics unless `n`, an average `word` was given, is 0 or more and finite.
#[track_caller]
pub(crate) fn refuse_average(word: &str, what: &str, n: f64) {
    if !(n >= 0.0 && n.is_finite()) {
        panic!("proptastic: {word}() needs a {what} of 0 or more, not {n}.");
    }
}

impl Sizing {
    /// 0 to 100 elements, usually few.
    pub(crate) fn unbounded() -> Self {
        Self {
            least: 0,
            most: MAX,
            average: None,
        }
    }

    /// Sized as `size` says, its average kept, panicking where nothing is between its bounds.
    #[track_caller]
    pub(crate) fn of(self, size: impl Into<Size>) -> Self {
        match size.into().range() {
            Ok((least, most)) => Self {
                least,
                most,
                ..self
            },
            Err(message) => panic!("{message}"),
        }
    }

    /// Long as `length` says, its average kept, panicking where nothing is between its bounds.
    #[track_caller]
    pub(crate) fn of_length(self, length: impl Into<Size>) -> Self {
        match length.into().range_of("of_length", "length") {
            Ok((least, most)) => Self {
                least,
                most,
                ..self
            },
            Err(message) => panic!("{message}"),
        }
    }

    /// At least one element.
    pub(crate) fn non_empty(self) -> Self {
        Self {
            least: self.least.max(1),
            most: self.most.max(1),
            ..self
        }
    }

    /// About `average` elements on average, within the bounds.
    pub(crate) fn averaging(self, average: f64) -> Self {
        Self {
            average: Some(average),
            ..self
        }
    }

    /// The chance of one more element past the least: [`MORE`], or what the average needs.
    pub(crate) fn more(&self) -> f64 {
        more(self.average, self.least)
    }
}

/// `of_size`, `non_empty` and `average_size`, the same on every collection's domain.
macro_rules! sized {
    ($($domain:ident<$($parameter:ident),+>),*) => {$(
        impl<$($parameter),+> $domain<$($parameter),+> {
            /// Sized: `of_size(3)`, `of_size(at_most(50))`, `of_size((at_least(1), at_most(50)))` or
            /// `of_size(1..=50)`.
            ///
            /// # Examples
            ///
            /// ```
            /// use proptastic::{for_all, integers, lists};
            ///
            /// for_all(lists(integers::<i32>()).of_size(3))
            ///     .id("a_triple_has_a_middle")
            ///     .check(|triple| assert!(triple.get(1).is_some()));
            /// ```
            #[track_caller]
            pub fn of_size(self, size: impl Into<Size>) -> Self {
                Self {
                    sizing: self.sizing.of(size),
                    ..self
                }
            }

            /// About `n` elements on average, within the bounds: `lists(integers::<i32>())
            /// .average_size(20.0)`. Without it, a collection is its least size and about 7 more.
            /// The most still cuts a draw off, so an average near it comes out a little smaller.
            ///
            /// # Examples
            ///
            /// ```
            /// use proptastic::{for_all, integers, lists};
            ///
            /// for_all(lists(integers::<u8>()).average_size(20.0))
            ///     .id("sorting_twice_sorts_once")
            ///     .check(|list| {
            ///         let mut once = list.clone();
            ///         once.sort();
            ///         let mut twice = once.clone();
            ///         twice.sort();
            ///         assert_eq!(twice, once);
            ///     });
            /// ```
            #[track_caller]
            pub fn average_size(self, n: f64) -> Self {
                $crate::domains::sizes::refuse_average("average_size", "size", n);
                Self {
                    sizing: self.sizing.averaging(n),
                    ..self
                }
            }

            /// At least one element.
            ///
            /// # Examples
            ///
            /// ```
            /// use proptastic::{for_all, integers, lists};
            ///
            /// for_all(lists(integers::<i32>()).non_empty())
            ///     .id("a_list_with_an_element_has_a_largest")
            ///     .check(|list| assert!(list.iter().max().is_some()));
            /// ```
            pub fn non_empty(self) -> Self {
                Self {
                    sizing: self.sizing.non_empty(),
                    ..self
                }
            }
        }
    )*};
}

pub(crate) use sized;

#[cfg(test)]
mod tests;
