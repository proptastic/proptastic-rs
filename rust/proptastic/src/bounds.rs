//! Every bound word in one place: the integer bounds, and the size words
//! `of_size(…)` / `of_length(…)` take as arguments.

use std::ops::{Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};

use crate::domains::{DEFAULT_MAX_SIZE, Integer, Integers, Said};

impl<T: Integer> Integers<T> {
    /// `n` or more.
    pub fn at_least(self, n: T) -> Self {
        let said = Said {
            lo: Some(("at_least", n.widen())),
            ..self.said
        };
        Self {
            lo: n.widen(),
            said,
            ..self
        }
    }

    /// `n` or less.
    pub fn at_most(self, n: T) -> Self {
        let said = Said {
            hi: Some(("at_most", n.widen())),
            ..self.said
        };
        Self {
            hi: n.widen(),
            said,
            ..self
        }
    }

    /// More than `n`.
    pub fn greater_than(self, n: T) -> Self {
        let said = Said {
            lo: Some(("greater_than", n.widen())),
            ..self.said
        };
        Self {
            lo: n.widen() + 1,
            said,
            ..self
        }
    }

    /// Less than `n`.
    pub fn less_than(self, n: T) -> Self {
        let said = Said {
            hi: Some(("less_than", n.widen())),
            ..self.said
        };
        Self {
            hi: n.widen() - 1,
            said,
            ..self
        }
    }
}

/// A size of `n` or more: `.of_size(at_least(1))`.
pub fn at_least(n: usize) -> AtLeast {
    AtLeast(n)
}

/// A size of `n` or less: `.of_size(at_most(50))`.
pub fn at_most(n: usize) -> AtMost {
    AtMost(n)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtLeast(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtMost(pub usize);

/// What `of_size` and `of_length` take:
/// - `n`, exactly;
/// - `at_least(1)`, `at_most(50)`, or both as a tuple,
///   `(at_least(1), at_most(50))`, since Rust has no overloads;
/// - range sugar with its Rust meaning: `1..=50`, `0..50`, `..=8`, `2..`.
pub trait SizeRange {
    fn bounds(self) -> (usize, usize);
}

impl SizeRange for usize {
    fn bounds(self) -> (usize, usize) {
        (self, self)
    }
}

impl SizeRange for AtLeast {
    fn bounds(self) -> (usize, usize) {
        (self.0, self.0 + DEFAULT_MAX_SIZE)
    }
}

impl SizeRange for AtMost {
    fn bounds(self) -> (usize, usize) {
        (0, self.0)
    }
}

impl SizeRange for (AtLeast, AtMost) {
    fn bounds(self) -> (usize, usize) {
        (self.0.0, self.1.0)
    }
}

impl SizeRange for RangeInclusive<usize> {
    fn bounds(self) -> (usize, usize) {
        (*self.start(), *self.end())
    }
}

impl SizeRange for Range<usize> {
    fn bounds(self) -> (usize, usize) {
        assert!(self.start < self.end, "an empty size range {self:?}");
        (self.start, self.end - 1)
    }
}

impl SizeRange for RangeToInclusive<usize> {
    fn bounds(self) -> (usize, usize) {
        (0, self.end)
    }
}

impl SizeRange for RangeTo<usize> {
    fn bounds(self) -> (usize, usize) {
        assert!(self.end > 0, "an empty size range {self:?}");
        (0, self.end - 1)
    }
}

impl SizeRange for RangeFrom<usize> {
    fn bounds(self) -> (usize, usize) {
        (self.start, self.start + DEFAULT_MAX_SIZE)
    }
}

/// `of_size` (or `of_length`) and `non_empty`, the same on every sized domain.
macro_rules! size_connectors_ {
    ($ty:ident $(<$($p:ident),*>)?, $of:ident) => {
        #[allow(clippy::needless_update)] // `Strings` has no other field
        impl$(<$($p),*>)? $ty$(<$($p),*>)? {
            #[doc = concat!(
                "`.", stringify!($of), "(at_least(1), at_most(50))` as a tuple, `.",
                stringify!($of), "(at_most(50))`, `.", stringify!($of), "(3)` or `.",
                stringify!($of), "(1..=50)`."
            )]
            pub fn $of(self, size: impl SizeRange) -> Self {
                Self { size: Size::new(size), ..self }
            }

            /// At least one.
            pub fn non_empty(self) -> Self {
                let min = self.size.min.max(1);
                Self { size: Size { min, max: self.size.max.max(min) }, ..self }
            }
        }
    };
}

pub(crate) use size_connectors_ as size_connectors;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_words_mean_what_they_say() {
        assert_eq!((at_least(1), at_most(50)).bounds(), (1, 50));
        assert_eq!(at_most(50).bounds(), (0, 50));
        assert_eq!(at_least(3).bounds(), (3, 3 + DEFAULT_MAX_SIZE));
        assert_eq!(7.bounds(), (7, 7));
        assert_eq!((1..=50).bounds(), (1, 50));
        assert_eq!((0..50).bounds(), (0, 49));
    }
}
