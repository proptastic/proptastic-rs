//! `.excluding(…)` on every domain, by value (decision 92), and [`IntoExcluding`], the shapes it
//! takes (R3): Rust has no variadic functions, so an array, a slice, a `Vec` or a set of values,
//! and for dates, the days of the week or a closure that names the days left out (decision 79).

use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

use super::combinators::filtered;
use crate::domain::writes_through;
use crate::{Domain, Source, Writes};

/// What `.excluding(…)` takes: the values to leave out, as an array, `[0, 7]`, a slice, a `Vec`, a
/// `HashSet` or a `BTreeSet`; for a date, also its crate's days of the week,
/// `[Weekday::Saturday, Weekday::Sunday]`, or a closure that's true for each date left out.
pub trait IntoExcluding<T> {
    /// What it leaves out.
    #[doc(hidden)]
    fn into_excluded(self) -> Excluded<T>;
}

/// What `.excluding(…)` leaves out: values, told apart by `PartialEq`, or those a rule names.
#[doc(hidden)]
#[derive(Clone)]
pub enum Excluded<T> {
    Values(Vec<T>),
    Named(Rc<dyn Fn(&T) -> bool>),
}

impl<T> Excluded<T> {
    /// The values, for a domain that steps over each by its index: refused for a rule, which
    /// such a domain can't step over without drawing every value.
    #[track_caller]
    pub(crate) fn values(self, said: &str) -> Vec<T> {
        match self {
            Self::Values(values) => values,
            Self::Named(_) => panic!(
                "proptastic: {said} steps over the values it leaves out, so it takes them as \
                 values, not a rule: an array, a slice, a `Vec` or a set"
            ),
        }
    }

    /// Whether it leaves `value` out.
    pub(crate) fn leaves(&self, value: &T) -> bool
    where
        T: PartialEq,
    {
        match self {
            Self::Values(values) => values.contains(value),
            Self::Named(rule) => rule(value),
        }
    }
}

impl<T, const N: usize> IntoExcluding<T> for [T; N] {
    fn into_excluded(self) -> Excluded<T> {
        Excluded::Values(self.into())
    }
}

impl<T: Clone> IntoExcluding<T> for &[T] {
    fn into_excluded(self) -> Excluded<T> {
        Excluded::Values(self.to_vec())
    }
}

impl<T> IntoExcluding<T> for Vec<T> {
    fn into_excluded(self) -> Excluded<T> {
        Excluded::Values(self)
    }
}

impl<T> IntoExcluding<T> for HashSet<T> {
    fn into_excluded(self) -> Excluded<T> {
        Excluded::Values(self.into_iter().collect())
    }
}

impl<T> IntoExcluding<T> for BTreeSet<T> {
    fn into_excluded(self) -> Excluded<T> {
        Excluded::Values(self.into_iter().collect())
    }
}

/// A domain's values but those left out: made by [`Domain::excluding`] on a domain that doesn't
/// draw by index. A value drawn that's left out is rejected, as a filter rejects one, and the
/// discard health check counts it.
#[derive(Clone)]
pub struct Excluding<D, T> {
    domain: D,
    out: Excluded<T>,
}

impl<D, T> Excluding<D, T> {
    pub(crate) fn new(domain: D, out: Excluded<T>) -> Self {
        Self { domain, out }
    }
}

impl<T: PartialEq, D: Domain<T>> Domain<T> for Excluding<D, T> {
    /// As a filter draws, a value left out rejected.
    fn draw(&self, source: &mut Source) -> T {
        let keep = |value: &T| !self.out.leaves(value);
        filtered(source, &self.domain, &keep, "`.excluding(…)`")
    }

    fn cases(&self) -> usize {
        self.domain.cases()
    }

    /// The domain's label: leaving values out names the draw no differently (decision 141).
    fn labels(&self) -> Vec<Option<String>> {
        self.domain.labels()
    }
}

/// Written as its domain writes them.
impl<T: PartialEq, D: Writes<T>> Writes<T> for Excluding<D, T> {
    writes_through!(self => self.domain);
}

#[cfg(test)]
mod tests;
