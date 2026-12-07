//! `.excluding(…)` on every domain, by value (decision 92), and [`IntoExcluding`], the shapes it
//! takes (R3): Rust has no variadic functions, so an array, a slice, a `Vec` or a set of values.

use std::collections::{BTreeSet, HashSet};

use super::combinators::FILTER_ATTEMPTS;
use crate::attempt::reject;
use crate::domain::writes_through;
use crate::spans::Label;
use crate::{Domain, Source, Writes};

/// What `.excluding(…)` takes: the values to leave out, as an array, `[0, 7]`, a slice, a `Vec`, a
/// `HashSet` or a `BTreeSet`.
pub trait IntoExcluding<T> {
    /// The values it leaves out.
    #[doc(hidden)]
    fn into_excluded(self) -> Vec<T>;
}

impl<T, const N: usize> IntoExcluding<T> for [T; N] {
    fn into_excluded(self) -> Vec<T> {
        self.into()
    }
}

impl<T: Clone> IntoExcluding<T> for &[T] {
    fn into_excluded(self) -> Vec<T> {
        self.to_vec()
    }
}

impl<T> IntoExcluding<T> for Vec<T> {
    fn into_excluded(self) -> Vec<T> {
        self
    }
}

impl<T> IntoExcluding<T> for HashSet<T> {
    fn into_excluded(self) -> Vec<T> {
        self.into_iter().collect()
    }
}

impl<T> IntoExcluding<T> for BTreeSet<T> {
    fn into_excluded(self) -> Vec<T> {
        self.into_iter().collect()
    }
}

/// A domain's values but those left out: made by [`Domain::excluding`] on a domain that doesn't
/// draw by index. A value drawn that's left out is rejected, as a filter rejects one, and the
/// discard health check counts it.
#[derive(Clone)]
pub struct Excluding<D, T> {
    domain: D,
    out: Vec<T>,
}

impl<D, T> Excluding<D, T> {
    pub(crate) fn new(domain: D, out: Vec<T>) -> Self {
        Self { domain, out }
    }
}

impl<T: PartialEq, D: Domain<T>> Domain<T> for Excluding<D, T> {
    /// In a filter's span, each value drawn in an attempt's.
    fn draw(&self, source: &mut Source) -> T {
        let filter = source.open(Label::Filter);
        for _ in 0..FILTER_ATTEMPTS {
            let value = source.draw_in(Label::Attempt, &self.domain);
            let kept = !self.out.contains(&value);
            crate::health::filtered(kept);
            if kept {
                source.close(filter);
                return value;
            }
        }
        reject("`.excluding(…)`")
    }
}

/// Written as its domain writes them.
impl<T: PartialEq, D: Writes<T>> Writes<T> for Excluding<D, T> {
    writes_through!(self => self.domain);
}

#[cfg(test)]
mod tests;
