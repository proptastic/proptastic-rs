//! A collection's size: `of_size((at_least(1), at_most(50)))`, `of_size(at_most(9))`, `of_size(3)`
//! or `of_size(1..=50)`, and `non_empty()` (decision 8, R1).

use std::fmt;
use std::ops::{Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};

/// The longest a collection is unless sized.
pub(crate) const MAX: usize = 100;

/// A size of `n` or more: `of_size(at_least(1))`.
pub fn at_least(n: usize) -> Bound {
    Bound::new(true, n as i128)
}

/// A size of `n` or less: `of_size(at_most(50))`.
pub fn at_most(n: usize) -> Bound {
    Bound::new(false, n as i128)
}

/// A size of more than `n`: `of_size(greater_than(0))`.
pub fn greater_than(n: usize) -> Bound {
    Bound::new(true, n as i128 + 1)
}

/// A size of less than `n`: `of_size(less_than(10))`.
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
}

impl Size {
    fn of(bounds: &[Bound], written: String) -> Self {
        let mut size = Self {
            lower: None,
            upper: None,
            written,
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

    fn between(lower: Option<i128>, upper: Option<i128>, written: String) -> Self {
        Self {
            lower,
            upper,
            written,
        }
    }

    /// The least and the most, or the error for a size with nothing between its bounds.
    pub(crate) fn range(&self) -> Result<(usize, usize), String> {
        self.range_of("of_size", "sizes")
    }

    /// The least and the most, or the error for nothing between its bounds, naming the `word`
    /// that took it and what it has none of, `lengths` for `of_length`.
    pub(crate) fn range_of(&self, word: &str, what: &str) -> Result<(usize, usize), String> {
        let least = self.lower.unwrap_or(0);
        let most = self
            .upper
            .unwrap_or((2 * least).max(MAX as i128))
            .min(usize::MAX as i128);
        if least > most {
            return Err(format!(
                "proptastic: {word}({}) has no {what}, because {least} is above {most}.\nSwap the \
                 bounds, or drop one:\n  {word}((at_least({most}), at_most({least})))",
                self.written
            ));
        }
        Ok((least as usize, most as usize))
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
        Self::between(Some(start), Some(end), format!("{range:?}"))
    }
}

impl From<Range<usize>> for Size {
    fn from(range: Range<usize>) -> Self {
        let (start, end) = (range.start as i128, range.end as i128);
        Self::between(Some(start), Some(end - 1), format!("{range:?}"))
    }
}

impl From<RangeFrom<usize>> for Size {
    fn from(range: RangeFrom<usize>) -> Self {
        Self::between(Some(range.start as i128), None, format!("{range:?}"))
    }
}

impl From<RangeTo<usize>> for Size {
    fn from(range: RangeTo<usize>) -> Self {
        Self::between(None, Some(range.end as i128 - 1), format!("{range:?}"))
    }
}

impl From<RangeToInclusive<usize>> for Size {
    fn from(range: RangeToInclusive<usize>) -> Self {
        Self::between(None, Some(range.end as i128), format!("{range:?}"))
    }
}

/// A collection's least and most elements, and its chance of one more past the least.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sizing {
    pub(crate) least: usize,
    pub(crate) most: usize,
}

/// A collection's chance of one more element past its least, at random: about 7 more on average.
pub(crate) const MORE: f64 = 0.875;

impl Sizing {
    /// 0 to 100 elements, usually few.
    pub(crate) fn unbounded() -> Self {
        Self {
            least: 0,
            most: MAX,
        }
    }

    /// Sized as `size` says, panicking where nothing is between its bounds.
    #[track_caller]
    pub(crate) fn of(size: impl Into<Size>) -> Self {
        match size.into().range() {
            Ok((least, most)) => Self { least, most },
            Err(message) => panic!("{message}"),
        }
    }

    /// Long as `length` says, panicking where nothing is between its bounds.
    #[track_caller]
    pub(crate) fn of_length(length: impl Into<Size>) -> Self {
        match length.into().range_of("of_length", "lengths") {
            Ok((least, most)) => Self { least, most },
            Err(message) => panic!("{message}"),
        }
    }

    /// At least one element.
    pub(crate) fn non_empty(self) -> Self {
        Self {
            least: self.least.max(1),
            most: self.most.max(1),
        }
    }
}

/// `of_size` and `non_empty`, the same on every collection's domain.
macro_rules! sized {
    ($($domain:ident<$($parameter:ident),+>),*) => {$(
        impl<$($parameter),+> $domain<$($parameter),+> {
            /// Sized: `of_size(3)`, `of_size(at_most(50))`, `of_size((at_least(1), at_most(50)))` or
            /// `of_size(1..=50)`.
            #[track_caller]
            pub fn of_size(self, size: impl Into<Size>) -> Self {
                Self {
                    sizing: Sizing::of(size),
                    ..self
                }
            }

            /// At least one element.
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
