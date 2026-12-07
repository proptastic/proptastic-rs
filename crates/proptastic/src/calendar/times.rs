//! [`Clock`], what every time-of-day domain draws by: a time as its nanosecond of the day, drawn
//! as its second, then one try in 8 a fraction, or on a grid of whole steps from midnight
//! (decision 81). A crate's time domain converts what this draws.

use std::fmt;

use crate::domains::Whole;
use crate::{Domain, Source};

/// Nanoseconds in a second.
pub(crate) const NANOS: u64 = 1_000_000_000;

/// Nanoseconds in a day: a step must divide it.
pub(crate) const DAY: u64 = 86_400 * NANOS;

/// How often a time has a fraction of a second: one try in 8.
const FRACTION: f64 = 1.0 / 8.0;

/// A time of day as its nanosecond, from midnight, `0`, to `DAY - 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Time(pub(crate) u64);

/// As ISO 8601 writes it, the way `java.time` does: `09:30`, `09:30:15`, `09:30:15.250`, with a
/// fraction's digits in threes, as few as it needs.
impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let seconds = self.0 / NANOS;
        let nanos = self.0 % NANOS;
        let (hour, minute, second) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
        write!(f, "{hour:02}:{minute:02}")?;
        if second == 0 && nanos == 0 {
            return Ok(());
        }
        write!(f, ":{second:02}")?;
        match nanos {
            0 => Ok(()),
            _ if nanos % 1_000_000 == 0 => write!(f, ".{:03}", nanos / 1_000_000),
            _ if nanos % 1_000 == 0 => write!(f, ".{:06}", nanos / 1_000),
            _ => write!(f, ".{nanos:09}"),
        }
    }
}

/// The times a time-of-day domain draws from, and how.
#[derive(Debug, Clone)]
pub(crate) enum Clock {
    /// Each a whole number of steps from midnight: the grid's points, by their place from the
    /// first.
    OnGrid {
        step: u64,
        first: u64,
        points: Whole,
    },
    /// Any time from `low` to `high`: a second, each as likely as another, then its fraction.
    Free {
        low: Time,
        high: Time,
        seconds: Whole,
    },
}

impl Clock {
    /// The times from `low` to `high`, on `step`'s grid where there is one, a domain written as
    /// `said`, whose step reads as `step_said`. Refused with none, or a step that doesn't divide a
    /// day.
    #[track_caller]
    pub(crate) fn new(said: &str, (low, high): (Time, Time), step: Option<(u64, &str)>) -> Self {
        if low > high {
            panic!(
                "proptastic: {said} has no values, because {low} is after {high}.\nSwap the \
                 bounds, or drop one."
            );
        }
        let Some((step, step_said)) = step else {
            let seconds = Whole::new(u128::from(low.0 / NANOS), u128::from(high.0 / NANOS), 0);
            return Self::Free { low, high, seconds };
        };
        let step = divides_a_day(said, step, step_said);
        let first = low.0.div_ceil(step);
        let last = high.0 / step;
        if first > last {
            panic!(
                "proptastic: {said} has no values: no time between its bounds is a whole \
                 {step_said} from midnight"
            );
        }
        let points = Whole::new(0, u128::from(last - first), 0);
        Self::OnGrid {
            step,
            first,
            points,
        }
    }

    /// The nanoseconds a time of `second` can have: from the low bound's, on its second, to the
    /// high bound's, on its.
    fn nanos_on(low: Time, high: Time, second: u64) -> (u64, u64) {
        let least = if second == low.0 / NANOS {
            low.0 % NANOS
        } else {
            0
        };
        let most = if second == high.0 / NANOS {
            high.0 % NANOS
        } else {
            NANOS - 1
        };
        (least, most)
    }
}

/// `step`, refused unless it's a whole number of nanoseconds that divides a day, so its grid is
/// the same every day.
#[track_caller]
pub(crate) fn divides_a_day(said: &str, step: u64, step_said: &str) -> u64 {
    if step == 0 || DAY % step != 0 {
        panic!(
            "proptastic: {said} takes a step that divides a day, so its grid is the same every \
             day: {step_said} doesn't"
        );
    }
    step
}

impl Domain<Time> for Clock {
    fn draw(&self, source: &mut Source) -> Time {
        match self {
            Self::OnGrid {
                step,
                first,
                points,
            } => Time((first + points.evenly(source) as u64) * step),
            Self::Free { low, high, seconds } => {
                let second = seconds.evenly(source) as u64;
                let (least, most) = Self::nanos_on(*low, *high, second);
                let nanos = if least == most || !source.flag(FRACTION) {
                    least
                } else {
                    least + source.choice(most - least)
                };
                Time(second * NANOS + nanos)
            }
        }
    }

    /// The grid point's place, or the second and whether it has a fraction, and the fraction.
    fn plain_choices(&self, time: &Time) -> Option<Vec<u64>> {
        match self {
            Self::OnGrid {
                step,
                first,
                points,
            } => {
                let point = (time.0 % step == 0).then(|| time.0 / step)?;
                points.choices_of(u128::from(point.checked_sub(*first)?))
            }
            Self::Free { low, high, seconds } => {
                let second = time.0 / NANOS;
                let nanos = time.0 % NANOS;
                let (least, most) = Self::nanos_on(*low, *high, second);
                if nanos < least || nanos > most {
                    return None;
                }
                let index = seconds.choices_of(u128::from(second))?;
                let fraction = match (least == most, nanos == least) {
                    (true, _) => vec![],
                    (false, true) => vec![0],
                    (false, false) => vec![1, nanos - least],
                };
                Some(index.into_iter().chain(fraction).collect())
            }
        }
    }
}

#[cfg(test)]
mod tests;
