//! `times::<T>()`, times of day (decision 81, E24): each crate's time type drawn by proptastic's
//! own clock, the type only a conversion to and from a nanosecond of the day. With the `jiff`
//! feature, `jiff::civil::Time`.

use std::fmt::Debug;

use super::Length;
use super::stamps::step_of;
use crate::calendar::{Clock, DAY, NANOS, Time};
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes};

/// A type of time of day `times::<T>()` draws: with the `jiff` feature, `jiff::civil::Time`.
/// Sealed: proptastic draws its own.
pub trait TimeOfDay: Copy + Debug + PartialEq + 'static + sealed::Clocked {}

pub(crate) mod sealed {
    /// A time of day by its nanosecond, from midnight.
    pub trait Clocked: Sized {
        fn nanos_of_day(self) -> u64;
        /// The time `nanos` after midnight, less than a day.
        fn of_nanos_of_day(nanos: u64) -> Self;
    }
}

/// Times of day of type `T`, from midnight to the last nanosecond before the next unless bounded
/// with `.at_least`, `.at_most`, `.greater_than` and `.less_than`: drawn as a second of the day,
/// then one try in 8 a fraction of a second, or with `.every(step)` on a grid of whole steps from
/// midnight. A counterexample shrinks toward midnight, the fraction first, or the bound nearest it.
///
/// About one try in five it draws an edge, each in range and on the grid as likely as another:
/// midnight, half a microsecond and half a millisecond after it, 00:59:59, 11:59:59, noon, 12:59:59,
/// 13:00, 23:59:59, the half millisecond and half microsecond before midnight that round up into
/// the next day, and the day's last nanosecond. So a format with `hh` for `HH`, or that rounds where
/// it should cut, fails within a run's tries (decision 146).
///
/// # Examples
///
/// ```
/// # #[cfg(feature = "jiff")] {
/// use std::time::Duration;
///
/// use jiff::civil::Time;
/// use proptastic::{for_all, times};
///
/// for_all(times::<Time>().every(Duration::from_secs(15 * 60)))
///     .id("a_slot_starts_on_a_quarter_hour")
///     .check(|slot| assert_eq!(slot.minute() % 15, 0));
/// # }
/// ```
#[cfg_attr(docsrs, doc(cfg(feature = "jiff")))]
pub fn times<T: TimeOfDay>() -> Times<T> {
    let said = format!("times::<{}>()", super::durations::short_name::<T>());
    Times::between(said, (Time(0), Time(DAY - 1)), None)
}

/// Times of day of type `T`: made by [`times`].
#[cfg_attr(docsrs, doc(cfg(feature = "jiff")))]
#[derive(Debug, Clone)]
pub struct Times<T> {
    /// How the domain was written, `times::<Time>().at_least(…)`, for an error to quote.
    said: String,
    low: Time,
    high: Time,
    /// The grid's step in nanoseconds, and how it was written, where there is one.
    step: Option<(u64, String)>,
    clock: Clock,
    /// The edges in range and on the grid, the earliest first.
    edges: Vec<Time>,
    of: std::marker::PhantomData<fn() -> T>,
}

/// How often a time is an edge: the contract's `calendar.edgeShare`.
const EDGE_SHARE: f64 = 0.2;

/// The times of day where 12- and 24-hour clocks and rounding break, the earliest first, as
/// nanoseconds of the day (decision 146).
const EDGES: [u64; 12] = [
    0,
    500,
    500_000,
    3_599 * NANOS,
    43_199 * NANOS,
    43_200 * NANOS,
    46_799 * NANOS,
    46_800 * NANOS,
    86_399 * NANOS,
    DAY - 500_000,
    DAY - 500,
    DAY - 1,
];

impl<T: TimeOfDay> Times<T> {
    #[track_caller]
    fn between(said: String, (low, high): (Time, Time), step: Option<(u64, String)>) -> Self {
        let said_step = step.as_ref().map(|(step, said)| (*step, said.as_str()));
        let clock = Clock::new(&said, (low, high), said_step);
        let on_grid = |nanos: &u64| step.as_ref().is_none_or(|(step, _)| nanos % step == 0);
        let edges = EDGES
            .into_iter()
            .filter(|nanos| (low.0..=high.0).contains(nanos) && on_grid(nanos))
            .map(Time)
            .collect();
        Self {
            said,
            low,
            high,
            step,
            clock,
            edges,
            of: std::marker::PhantomData,
        }
    }

    /// `time` or later.
    #[track_caller]
    pub fn at_least(self, time: T) -> Self {
        let said = self.word("at_least", time);
        Self::between(said, (time_of(time), self.high), self.step)
    }

    /// `time` or sooner.
    #[track_caller]
    pub fn at_most(self, time: T) -> Self {
        let said = self.word("at_most", time);
        Self::between(said, (self.low, time_of(time)), self.step)
    }

    /// Later than `time`.
    ///
    /// # Panics
    ///
    /// When no time of day is later than `time`, or the bounds leave none to draw.
    #[track_caller]
    pub fn greater_than(self, time: T) -> Self {
        let said = self.word("greater_than", time);
        let Some(later) = time_of(time).0.checked_add(1).filter(|&nanos| nanos < DAY) else {
            panic!(
                "proptastic: {said} has no values, because no time of day is later than {time:?}."
            );
        };
        Self::between(said, (Time(later), self.high), self.step)
    }

    /// Sooner than `time`.
    ///
    /// # Panics
    ///
    /// When no time of day is sooner than `time`, or the bounds leave none to draw.
    #[track_caller]
    pub fn less_than(self, time: T) -> Self {
        let said = self.word("less_than", time);
        let Some(sooner) = time_of(time).0.checked_sub(1) else {
            panic!(
                "proptastic: {said} has no values, because no time of day is sooner than {time:?}."
            );
        };
        Self::between(said, (self.low, Time(sooner)), self.step)
    }

    /// Only times a whole number of `step`s from midnight: `.every(Duration::from_secs(900))`. The
    /// step must divide a day, so the grid is the same every day; a counterexample shrinks to the
    /// grid's point nearest midnight, or the bound.
    #[track_caller]
    pub fn every(self, step: impl Length) -> Self {
        let step = step_of(step);
        let said = format!("{}.every({})", self.said, step.1);
        Self::between(said, (self.low, self.high), Some(step))
    }

    /// How this domain is written with `word(time)` after it.
    fn word(&self, word: &str, time: T) -> String {
        format!("{}.{word}({time:?})", self.said)
    }
}

/// `time`'s nanosecond of the day.
fn time_of<T: TimeOfDay>(time: T) -> Time {
    Time(time.nanos_of_day())
}

impl<T: TimeOfDay> Domain<T> for Times<T> {
    /// Whether it's an edge, where any is in range, then which, or the time as the clock draws it.
    fn draw(&self, source: &mut Source) -> T {
        let mark = source.mark();
        if !self.edges.is_empty() && source.edge(EDGE_SHARE) {
            let at = source.even(self.edges.len() as u64 - 1) as usize;
            let edge = T::of_nanos_of_day(self.edges[at].0);
            source.plainly(mark, self, &edge, self.plain_choices(&edge));
            return edge;
        }
        T::of_nanos_of_day(self.clock.draw(source).0)
    }

    /// No edge, where there could be one, then the clock's choices.
    fn plain_choices(&self, time: &T) -> Option<Vec<u64>> {
        let edge = (!self.edges.is_empty()).then_some(0);
        let clock = self.clock.plain_choices(&time_of(*time))?;
        Some(edge.into_iter().chain(clock).collect())
    }
}

impl<T: TimeOfDay + SourceForm> Writes<T> for Times<T> {
    writes_by_type!(self, T);
}

#[cfg(test)]
mod tests;
