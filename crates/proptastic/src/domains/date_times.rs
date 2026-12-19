//! `date_times::<T>()`, dates with times of day and no zone (decision 81, E24): a day as
//! `dates()` draws it, with its edges, then a time on it, each crate's type only a conversion to
//! and from them. With the `jiff` feature, `jiff::civil::DateTime`.

use super::Length;
use super::stamps::{Stamped, Stamps};
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes};

/// A type of date and time `date_times::<T>()` draws: with the `jiff` feature,
/// `jiff::civil::DateTime`. Sealed: proptastic draws its own.
pub trait DateTime: Stamped {}

/// Dates and times of type `T`, in the dates' window, 1900 to 2100, unless bounded with
/// `.at_least`, `.at_most`, `.greater_than` and `.less_than`: a date as [`dates`](crate::dates)
/// draws it, with its calendar edges, then a time on that date as [`times`](crate::times) draws
/// it, so a counterexample shrinks toward `2001-01-01T00:00`, or the bound nearest it. A bound
/// holds the time only on the bound's own date. `.every(step)` keeps them on a grid of whole steps
/// from midnight.
///
/// # Examples
///
/// ```
/// # #[cfg(feature = "jiff")] {
/// use jiff::civil::{DateTime, date};
/// use proptastic::{date_times, for_all};
///
/// let start = date(2026, 3, 1).at(9, 0, 0, 0);
/// for_all(date_times::<DateTime>().at_least(start))
///     .id("a_meeting_is_after_the_start")
///     .check(|meeting| assert!(meeting >= start));
/// # }
/// ```
#[cfg_attr(docsrs, doc(cfg(feature = "jiff")))]
pub fn date_times<T: DateTime>() -> DateTimes<T> {
    let said = format!("date_times::<{}>()", super::durations::short_name::<T>());
    DateTimes {
        stamps: Stamps::of::<T>(said),
        of: std::marker::PhantomData,
    }
}

/// Dates and times of type `T`: made by [`date_times`].
#[cfg_attr(docsrs, doc(cfg(feature = "jiff")))]
#[derive(Clone)]
pub struct DateTimes<T> {
    pub(super) stamps: Stamps,
    of: std::marker::PhantomData<fn() -> T>,
}

impl<T: DateTime> DateTimes<T> {
    fn with(stamps: Stamps) -> Self {
        Self {
            stamps,
            of: std::marker::PhantomData,
        }
    }

    /// `at` or later.
    #[track_caller]
    pub fn at_least(self, at: T) -> Self {
        Self::with(self.stamps.at_least(at))
    }

    /// `at` or sooner.
    #[track_caller]
    pub fn at_most(self, at: T) -> Self {
        Self::with(self.stamps.at_most(at))
    }

    /// Later than `at`.
    #[track_caller]
    pub fn greater_than(self, at: T) -> Self {
        Self::with(self.stamps.greater_than(at))
    }

    /// Sooner than `at`.
    #[track_caller]
    pub fn less_than(self, at: T) -> Self {
        Self::with(self.stamps.less_than(at))
    }

    /// These dates and times as serial numbers in `system`, a day and its fraction:
    /// `date_times::<DateTime>().in_serials(Serial::OleAutomation)`. As [`Dates::in_serials`]
    /// draws them, with times whose fractions are edges too: 0, 0.5, a millisecond, and under half
    /// a millisecond before 1.
    ///
    /// [`Dates::in_serials`]: crate::domains::Dates::in_serials
    #[cfg(feature = "serials")]
    #[cfg_attr(docsrs, doc(cfg(feature = "serials")))]
    #[track_caller]
    pub fn in_serials(self, system: crate::serials::Serial) -> crate::serials::InSerials {
        self.stamps.in_serials(system)
    }

    /// Only times a whole number of `step`s from midnight: `.every(Duration::from_secs(3_600))`.
    /// The step must divide a day; a low bound off the grid moves to its next point.
    #[track_caller]
    pub fn every(self, step: impl Length) -> Self {
        Self::with(self.stamps.every(step))
    }
}

impl<T: DateTime> Domain<T> for DateTimes<T> {
    fn draw(&self, source: &mut Source) -> T {
        self.stamps.draw(source)
    }

    fn plain_choices(&self, at: &T) -> Option<Vec<u64>> {
        self.stamps.plain_choices(*at)
    }
}

impl<T: DateTime + SourceForm> Writes<T> for DateTimes<T> {
    writes_by_type!(self, T);
}

#[cfg(test)]
mod tests;
