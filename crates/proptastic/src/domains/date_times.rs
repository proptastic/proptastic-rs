//! `date_times::<T>()`, dates with times of day and no zone (decision 81, E24): a day as
//! `dates()` draws it, with its edges, then a time on it, each crate's type only a conversion to
//! and from them. With the `jiff` feature, `jiff::civil::DateTime`.

use std::fmt::Debug;

use super::Length;
use super::times::step_of;
use crate::calendar::{self, DAY, Day, Time};
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes};

/// A type of date and time `date_times::<T>()` draws: with the `jiff` feature,
/// `jiff::civil::DateTime`. Sealed: proptastic draws its own.
pub trait DateTime: Copy + Debug + PartialEq + 'static + sealed::Stamped {}

pub(crate) mod sealed {
    /// A date and time by its day, counted from 1 January 1970, and its nanosecond of that day.
    pub trait Stamped: Sized {
        /// The first day the type holds, and the last.
        const DAYS: (i64, i64);
        fn day_and_nanos(self) -> (i64, u64);
        /// The date and time `nanos` into `day`, which is within [`DAYS`](Self::DAYS).
        fn of_day_and_nanos(day: i64, nanos: u64) -> Self;
    }
}

/// Dates and times of type `T`, in the dates' window, 1900 to 2100, unless bounded with
/// `.at_least`, `.at_most`, `.greater_than` and `.less_than`: a date as [`dates`](crate::dates)
/// draws it, with its calendar edges, then a time on that date as [`times`](crate::times) draws
/// it, so a counterexample shrinks toward `2001-01-01T00:00`, or the bound nearest it. A bound
/// holds the time only on the bound's own date. `.every(step)` keeps them on a grid of whole steps
/// from midnight.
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
    DateTimes::between(said, (None, None), None)
}

/// Dates and times of type `T`: made by [`date_times`].
#[cfg_attr(docsrs, doc(cfg(feature = "jiff")))]
#[derive(Clone)]
pub struct DateTimes<T> {
    /// How the domain was written, `date_times::<DateTime>().at_least(…)`, for an error to quote.
    said: String,
    low: Option<calendar::DateTime>,
    high: Option<calendar::DateTime>,
    /// The grid's step in nanoseconds, and how it was written, where there is one.
    step: Option<(u64, String)>,
    drawn: calendar::DateTimes,
    of: std::marker::PhantomData<fn() -> T>,
}

/// A bound, if any, by its day and time.
type Bounds = (Option<calendar::DateTime>, Option<calendar::DateTime>);

impl<T: DateTime> DateTimes<T> {
    #[track_caller]
    fn between(said: String, (low, high): Bounds, step: Option<(u64, String)>) -> Self {
        let said_step = step.as_ref().map(|(step, said)| (*step, said.as_str()));
        let limits = (Day(T::DAYS.0), Day(T::DAYS.1));
        let drawn = calendar::DateTimes::new(&said, (low, high), said_step, limits);
        Self {
            said,
            low,
            high,
            step,
            drawn,
            of: std::marker::PhantomData,
        }
    }

    /// `at` or later.
    #[track_caller]
    pub fn at_least(self, at: T) -> Self {
        let said = self.word("at_least", at);
        Self::between(said, (Some(stamp_of(at)), self.high), self.step)
    }

    /// `at` or sooner.
    #[track_caller]
    pub fn at_most(self, at: T) -> Self {
        let said = self.word("at_most", at);
        Self::between(said, (self.low, Some(stamp_of(at))), self.step)
    }

    /// Later than `at`.
    #[track_caller]
    pub fn greater_than(self, at: T) -> Self {
        let said = self.word("greater_than", at);
        let Some(later) = moved::<T>(stamp_of(at), true) else {
            panic!(
                "proptastic: {said} has no values, because no date and time is later than {at:?}."
            );
        };
        Self::between(said, (Some(later), self.high), self.step)
    }

    /// Sooner than `at`.
    #[track_caller]
    pub fn less_than(self, at: T) -> Self {
        let said = self.word("less_than", at);
        let Some(sooner) = moved::<T>(stamp_of(at), false) else {
            panic!(
                "proptastic: {said} has no values, because no date and time is sooner than {at:?}."
            );
        };
        Self::between(said, (self.low, Some(sooner)), self.step)
    }

    /// Only times a whole number of `step`s from midnight: `.every(Duration::from_secs(3_600))`.
    /// The step must divide a day; a low bound off the grid moves to its next point.
    #[track_caller]
    pub fn every(self, step: impl Length) -> Self {
        let step = step_of(step);
        let said = format!("{}.every({})", self.said, step.1);
        Self::between(said, (self.low, self.high), Some(step))
    }

    /// How this domain is written with `word(at)` after it.
    fn word(&self, word: &str, at: T) -> String {
        format!("{}.{word}({at:?})", self.said)
    }
}

/// `at` as the calendar's day and time.
fn stamp_of<T: DateTime>(at: T) -> calendar::DateTime {
    let (day, nanos) = at.day_and_nanos();
    calendar::DateTime {
        day: Day(day),
        time: Time(nanos),
    }
}

/// The date and time a nanosecond `later` than `at`, or sooner: none past what `T` holds.
fn moved<T: DateTime>(at: calendar::DateTime, later: bool) -> Option<calendar::DateTime> {
    let (day, nanos) = match (later, at.time.0) {
        (true, nanos) if nanos == DAY - 1 => (at.day.plus(1), 0),
        (true, nanos) => (at.day, nanos + 1),
        (false, 0) => (at.day.plus(-1), DAY - 1),
        (false, nanos) => (at.day, nanos - 1),
    };
    (T::DAYS.0..=T::DAYS.1)
        .contains(&day.0)
        .then_some(calendar::DateTime {
            day,
            time: Time(nanos),
        })
}

impl<T: DateTime> Domain<T> for DateTimes<T> {
    fn draw(&self, source: &mut Source) -> T {
        let drawn = self.drawn.draw(source);
        T::of_day_and_nanos(drawn.day.0, drawn.time.0)
    }

    fn plain_choices(&self, at: &T) -> Option<Vec<u64>> {
        self.drawn.plain_choices(&stamp_of(*at))
    }
}

impl<T: DateTime + SourceForm> Writes<T> for DateTimes<T> {
    writes_by_type!(self, T);
}

#[cfg(test)]
mod tests;
