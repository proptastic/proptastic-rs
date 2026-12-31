//! [`DateTimes`], what every date-time and instant domain draws by: a day as [`Days`] draws one,
//! with its edges, then a time on it as [`Clock`] draws one, so a counterexample shrinks toward
//! `2001-01-01T00:00` (decision 81). A bound holds the time only on the bound's own day.

use std::fmt;

use super::times::{Clock, DAY, Time, divides_a_day};
use super::{Day, Days};
use crate::{Domain, Source};

/// A day and a time on it, with no zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct DateTime {
    pub(crate) day: Day,
    pub(crate) time: Time,
}

/// As ISO 8601 writes it, `2001-01-01T00:00`.
impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}T{}", self.day, self.time)
    }
}

/// The date-times a domain draws from, and how.
#[derive(Clone)]
pub(crate) struct DateTimes {
    said: String,
    low: Option<DateTime>,
    high: Option<DateTime>,
    /// The grid's step in nanoseconds, and how it was written, where there is one.
    step: Option<(u64, String)>,
    days: Days,
}

impl DateTimes {
    /// The date-times from `low` to `high`, on `step`'s grid where there is one, a domain
    /// written as `said`; an unsaid bound as [`Days`] takes one, within `limits`. A low bound off
    /// the grid moves to its next point. Refused with none, or a step that doesn't divide a day.
    #[track_caller]
    pub(crate) fn new(
        said: &str,
        (low, high): (Option<DateTime>, Option<DateTime>),
        step: Option<(u64, &str)>,
        limits: (Day, Day),
    ) -> Self {
        if let Some((step, step_said)) = step {
            divides_a_day(said, step, step_said);
        }
        let low = match (low, step) {
            (Some(low), Some((step, step_said))) => {
                Some(on_grid_from(low, divides_a_day(said, step, step_said)))
            }
            _ => low,
        };
        if let Some((low, high)) = low.zip(high).filter(|(low, high)| low > high) {
            panic!(
                "proptastic: {said} has no values, because {low} is after {high}.\nSwap the \
                 bounds, or drop one."
            );
        }
        let days = Days::new(
            said,
            (low.map(|low| low.day), high.map(|high| high.day)),
            &[],
            limits,
        );
        Self {
            said: said.to_string(),
            low,
            high,
            step: step.map(|(step, step_said)| (step, step_said.to_string())),
            days,
        }
    }

    /// The times allowed on `day`: all of them, but on a bound's own day, from or to the bound's.
    fn times_on(&self, day: Day) -> Clock {
        let from = self.low.filter(|low| low.day == day).map(|low| low.time);
        let to = self
            .high
            .filter(|high| high.day == day)
            .map(|high| high.time);
        let bounds = (from.unwrap_or(Time(0)), to.unwrap_or(Time(DAY - 1)));
        let step = self
            .step
            .as_ref()
            .map(|(step, said)| (*step, said.as_str()));
        Clock::new(&self.said, bounds, step)
    }

    /// The first and last days it draws.
    pub(crate) fn days(&self) -> (Day, Day) {
        self.days.range()
    }
}

/// The first point of the grid at or after `time`: on its day, or the next midnight.
fn on_grid_from(time: DateTime, step: u64) -> DateTime {
    let first = time.time.0.div_ceil(step) * step;
    if first >= DAY {
        DateTime {
            day: time.day.plus(1),
            time: Time(0),
        }
    } else {
        DateTime {
            day: time.day,
            time: Time(first),
        }
    }
}

impl Domain<DateTime> for DateTimes {
    fn draw(&self, source: &mut Source) -> DateTime {
        let mark = source.mark();
        let day = self.days.draw(source);
        // No edge and its place: an edge's class and member say nothing of the day before.
        if source.mark() == mark + 2 {
            source.time_follows();
        }
        let time = self.times_on(day).draw(source);
        DateTime { day, time }
    }

    /// The day's choices, then the time's on it.
    fn plain_choices(&self, value: &DateTime) -> Option<Vec<u64>> {
        let day = self.days.plain_choices(&value.day)?;
        let time = self.times_on(value.day).plain_choices(&value.time)?;
        Some(day.into_iter().chain(time).collect())
    }
}

#[cfg(test)]
mod tests;
