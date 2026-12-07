//! [`Stamps`], what `date_times()` and `instants()` both draw by: a day and a time on it, as the
//! calendar's date-times draw them, between bounds a type's values convert to (decision 81). An
//! instant is a date and time in UTC, so the two differ only in their types and how they're said.

use super::Length;
use crate::Source;
use crate::calendar::{DAY, DateTime, DateTimes, Day, Time};
use crate::domain::Domain;
#[cfg(all(feature = "serials", feature = "jiff"))]
use crate::serials::{self, InSerials, Serial, Values};

pub(crate) mod sealed {
    use std::fmt::Debug;

    /// A value by its day, counted from 1 January 1970, and its nanosecond of that day: a date and
    /// time, or an instant's in UTC.
    pub trait Stamped: Copy + Debug + PartialEq + 'static {
        /// The first day the type holds whole, and the last.
        const DAYS: (i64, i64);
        fn day_and_nanos(self) -> (i64, u64);
        /// The value `nanos` into `day`, which is within [`DAYS`](Self::DAYS).
        fn of_day_and_nanos(day: i64, nanos: u64) -> Self;
        /// How an error quotes it: its `Debug`, unless that's no way to read it.
        fn quoted(self) -> String {
            format!("{self:?}")
        }
    }
}

pub(crate) use sealed::Stamped;

/// A grid's step in nanoseconds, and how it's written: a negative length is 0, as a length too
/// long for 64 bits is, which the clock refuses, as no grid of them divides a day.
pub(crate) fn step_of(step: impl Length) -> (u64, String) {
    let nanos = u64::try_from(step.parts().nanos_in()).unwrap_or(0);
    (nanos, format!("{step:?}"))
}

/// Dates and times between bounds, on a grid where there's a step, of a type that holds the days
/// `limits`.
#[derive(Clone)]
pub(crate) struct Stamps {
    /// How the domain was written, `date_times::<DateTime>().at_least(…)`, for an error to quote.
    said: String,
    low: Option<DateTime>,
    high: Option<DateTime>,
    /// The grid's step in nanoseconds, and how it was written, where there is one.
    step: Option<(u64, String)>,
    limits: (Day, Day),
    drawn: DateTimes,
}

impl Stamps {
    /// Every date and time of a type `T`, written as `said`.
    #[track_caller]
    pub(crate) fn of<T: Stamped>(said: String) -> Self {
        let limits = (Day(T::DAYS.0), Day(T::DAYS.1));
        Self::between(said, (None, None), None, limits)
    }

    #[track_caller]
    fn between(
        said: String,
        (low, high): (Option<DateTime>, Option<DateTime>),
        step: Option<(u64, String)>,
        limits: (Day, Day),
    ) -> Self {
        let said_step = step.as_ref().map(|(step, said)| (*step, said.as_str()));
        let drawn = DateTimes::new(&said, (low, high), said_step, limits);
        Self {
            said,
            low,
            high,
            step,
            limits,
            drawn,
        }
    }

    /// `at` or later.
    #[track_caller]
    pub(crate) fn at_least<T: Stamped>(self, at: T) -> Self {
        let said = self.word("at_least", at);
        Self::between(
            said,
            (Some(stamp_of(at)), self.high),
            self.step,
            self.limits,
        )
    }

    /// `at` or sooner.
    #[track_caller]
    pub(crate) fn at_most<T: Stamped>(self, at: T) -> Self {
        let said = self.word("at_most", at);
        Self::between(said, (self.low, Some(stamp_of(at))), self.step, self.limits)
    }

    /// Later than `at`.
    #[track_caller]
    pub(crate) fn greater_than<T: Stamped>(self, at: T) -> Self {
        let said = self.word("greater_than", at);
        let Some(later) = self.moved(stamp_of(at), true) else {
            panic!(
                "proptastic: {said} has no values, because none is later than {}.",
                at.quoted()
            );
        };
        Self::between(said, (Some(later), self.high), self.step, self.limits)
    }

    /// Sooner than `at`.
    #[track_caller]
    pub(crate) fn less_than<T: Stamped>(self, at: T) -> Self {
        let said = self.word("less_than", at);
        let Some(sooner) = self.moved(stamp_of(at), false) else {
            panic!(
                "proptastic: {said} has no values, because none is sooner than {}.",
                at.quoted()
            );
        };
        Self::between(said, (self.low, Some(sooner)), self.step, self.limits)
    }

    /// Only times a whole number of `step`s from midnight. The step must divide a day; a low
    /// bound off the grid moves to its next point.
    #[track_caller]
    pub(crate) fn every(self, step: impl Length) -> Self {
        let step = step_of(step);
        let said = format!("{}.every({})", self.said, step.1);
        Self::between(said, (self.low, self.high), Some(step), self.limits)
    }

    /// How this domain is written with `word(at)` after it.
    fn word<T: Stamped>(&self, word: &str, at: T) -> String {
        format!("{}.{word}({})", self.said, at.quoted())
    }

    /// The date and time a nanosecond `later` than `at`, or sooner: none past what the type holds.
    fn moved(&self, at: DateTime, later: bool) -> Option<DateTime> {
        let (day, nanos) = match (later, at.time.0) {
            (true, nanos) if nanos == DAY - 1 => (at.day.plus(1), 0),
            (true, nanos) => (at.day, nanos + 1),
            (false, 0) => (at.day.plus(-1), DAY - 1),
            (false, nanos) => (at.day, nanos - 1),
        };
        (self.limits.0..=self.limits.1)
            .contains(&day)
            .then_some(DateTime {
                day,
                time: Time(nanos),
            })
    }

    /// These as serial numbers in `system` (decision 85), from the system's first day where the
    /// low bound is unsaid.
    #[cfg(all(feature = "serials", feature = "jiff"))]
    #[track_caller]
    pub(crate) fn in_serials(self, system: Serial) -> InSerials {
        let days = self.drawn.days();
        let range = serials::range(&self.said, days, self.low.is_some(), system);
        let stamps = if range.0 == days.0 {
            self
        } else {
            let from = DateTime {
                day: range.0,
                time: Time(0),
            };
            Self::between(self.said, (Some(from), self.high), self.step, self.limits)
        };
        InSerials::new(Values::Stamps(Box::new(stamps)), system, range, true)
    }

    /// The first date and time it draws and the last: its bounds, or its first day's midnight and
    /// its last day's last nanosecond.
    #[cfg(feature = "jiff")]
    pub(crate) fn walls(&self) -> (DateTime, DateTime) {
        let (first, last) = self.drawn.days();
        let earliest = self.low.unwrap_or(DateTime {
            day: first,
            time: Time(0),
        });
        let latest = self.high.unwrap_or(DateTime {
            day: last,
            time: Time(DAY - 1),
        });
        (earliest, latest)
    }

    /// Whether it keeps to a grid, `.every(…)`.
    #[cfg(feature = "jiff")]
    pub(crate) fn on_grid(&self) -> bool {
        self.step.is_some()
    }

    /// How the domain was written.
    #[cfg(feature = "jiff")]
    pub(crate) fn said(&self) -> &str {
        &self.said
    }

    /// A day with its edges, then a time on it.
    #[cfg(any(feature = "serials", feature = "jiff"))]
    pub(crate) fn draw_at(&self, source: &mut Source) -> DateTime {
        self.drawn.draw(source)
    }

    /// The choices of `at`: its day's, then its time's.
    #[cfg(any(feature = "serials", feature = "jiff"))]
    pub(crate) fn plain_choices_at(&self, at: DateTime) -> Option<Vec<u64>> {
        self.drawn.plain_choices(&at)
    }

    /// A value of `T`, a day with its edges, then a time on it.
    pub(crate) fn draw<T: Stamped>(&self, source: &mut Source) -> T {
        let drawn = self.drawn.draw(source);
        T::of_day_and_nanos(drawn.day.0, drawn.time.0)
    }

    /// The day's choices, then the time's on it.
    pub(crate) fn plain_choices<T: Stamped>(&self, at: T) -> Option<Vec<u64>> {
        self.drawn.plain_choices(&stamp_of(at))
    }
}

/// `at` as the calendar's day and time.
fn stamp_of<T: Stamped>(at: T) -> DateTime {
    let (day, nanos) = at.day_and_nanos();
    DateTime {
        day: Day(day),
        time: Time(nanos),
    }
}

#[cfg(test)]
mod tests;
