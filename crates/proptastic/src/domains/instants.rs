//! `instants::<T>()`, points on the timeline (decision 81, E24): a date and time in UTC, as
//! `date_times()` draws one, each type only a conversion to and from it. With no feature, std's
//! [`SystemTime`]; with the `jiff` feature, `jiff::Timestamp`.

use std::time::{Duration, SystemTime};

use super::Length;
use super::stamps::{Stamped, Stamps};
use crate::arbitrary::{Arbitrary, ByType};
use crate::calendar::{DAY, Day, NANOS};
use crate::form::Form;
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes};

/// A type of instant `instants::<T>()` draws: std's [`SystemTime`], and with the `jiff` feature,
/// `jiff::Timestamp`. Sealed: proptastic draws its own.
pub trait Instant: Stamped {}

/// Instants of type `T`, in the dates' window, 1900 to 2100 in UTC, unless bounded with
/// `.at_least`, `.at_most`, `.greater_than` and `.less_than`: a date and a time on it in UTC, as
/// `date_times()`, behind the `jiff` feature, draws them, with the calendar's edges, so a
/// counterexample shrinks toward `2001-01-01T00:00:00Z`, or the bound nearest it. `.every(step)`
/// keeps them on a grid of whole steps from midnight UTC.
///
/// # Examples
///
/// ```
/// use std::time::SystemTime;
///
/// use proptastic::{for_all, instants};
///
/// for_all(instants::<SystemTime>().at_least(SystemTime::UNIX_EPOCH))
///     .id("an_instant_is_after_the_epoch")
///     .check(|at| assert!(at.duration_since(SystemTime::UNIX_EPOCH).is_ok()));
/// ```
pub fn instants<T: Instant>() -> Instants<T> {
    let said = format!("instants::<{}>()", super::durations::short_name::<T>());
    Instants::with(Stamps::of::<T>(said))
}

/// Instants of type `T`: made by [`instants`].
#[derive(Clone)]
pub struct Instants<T> {
    stamps: Stamps,
    of: std::marker::PhantomData<fn() -> T>,
}

impl<T: Instant> Instants<T> {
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

    /// Only instants a whole number of `step`s from midnight UTC:
    /// `.every(Duration::from_secs(60))`. The step must divide a day.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::{Duration, SystemTime};
    ///
    /// use proptastic::{for_all, instants};
    ///
    /// let minutes = instants::<SystemTime>()
    ///     .at_least(SystemTime::UNIX_EPOCH)
    ///     .every(Duration::from_secs(60));
    /// for_all(minutes)
    ///     .id("an_instant_on_the_minute_has_no_seconds")
    ///     .check(|at| {
    ///         let since = at.duration_since(SystemTime::UNIX_EPOCH).unwrap();
    ///         assert_eq!((since.as_secs() % 60, since.subsec_nanos()), (0, 0));
    ///     });
    /// ```
    #[track_caller]
    pub fn every(self, step: impl Length) -> Self {
        Self::with(self.stamps.every(step))
    }
}

impl<T: Instant> Domain<T> for Instants<T> {
    fn draw(&self, source: &mut Source) -> T {
        self.stamps.draw(source)
    }

    fn plain_choices(&self, at: &T) -> Option<Vec<u64>> {
        self.stamps.plain_choices(*at)
    }
}

impl<T: Instant + SourceForm> Writes<T> for Instants<T> {
    writes_by_type!(self, T);
}

/// The nanoseconds `day` and `nanos` into it are from 1970, which may be before it.
pub(crate) fn nanos_from_1970(day: i64, nanos: u64) -> i128 {
    i128::from(day) * i128::from(DAY) + i128::from(nanos)
}

/// The day and the nanosecond into it that are `nanos` from 1970.
pub(crate) fn day_and_nanos_of(nanos: i128) -> (i64, u64) {
    let day = nanos.div_euclid(i128::from(DAY));
    (day as i64, nanos.rem_euclid(i128::from(DAY)) as u64)
}

/// On Windows a `SystemTime` holds 100 nanoseconds at a time, so a fraction drawn finer is cut to
/// them there.
impl Instant for SystemTime {}

/// std's instants: as far as Windows' 1 January 1601 back, where its `SystemTime` starts, and on
/// every system as far as 31 December 9999 on, as the other types of the editions go.
impl Stamped for SystemTime {
    const DAYS: (i64, i64) = (
        if cfg!(windows) {
            Day::of(1601, 1, 1).0
        } else {
            Day::of(-9_999, 1, 1).0
        },
        Day::of(9_999, 12, 31).0,
    );

    fn day_and_nanos(self) -> (i64, u64) {
        let nanos = match self.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(after) => after.as_nanos() as i128,
            Err(before) => -(before.duration().as_nanos() as i128),
        };
        day_and_nanos_of(nanos)
    }

    fn of_day_and_nanos(day: i64, nanos: u64) -> Self {
        let from_1970 = nanos_from_1970(day, nanos);
        let length = |nanos: u128| {
            Duration::new(
                (nanos / u128::from(NANOS)) as u64,
                (nanos % u128::from(NANOS)) as u32,
            )
        };
        match u128::try_from(from_1970) {
            Ok(after) => SystemTime::UNIX_EPOCH + length(after),
            Err(_) => SystemTime::UNIX_EPOCH - length(from_1970.unsigned_abs()),
        }
    }

    /// As Java's `Instant` writes it, [`instant_text`]: its `Debug` is a system's fields.
    fn quoted(self) -> String {
        instant_text(self.day_and_nanos())
    }
}

/// The instant `nanos` into `day`, in UTC, as Java's `Instant` writes it (decision 117):
/// `2001-01-01T00:00:00Z`, its seconds always, and its fraction in groups of three digits,
/// `2001-01-01T09:30:15.500Z`.
pub(crate) fn instant_text((day, nanos): (i64, u64)) -> String {
    let seconds = nanos / NANOS;
    let (hour, minute, second) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    let fraction = match nanos % NANOS {
        0 => String::new(),
        part if part % 1_000_000 == 0 => format!(".{:03}", part / 1_000_000),
        part if part % 1_000 == 0 => format!(".{:06}", part / 1_000),
        part => format!(".{part:09}"),
    };
    format!("{}T{hour:02}:{minute:02}:{second:02}{fraction}Z", Day(day))
}

/// As [`instants`] draws them: from 1900 to 2100, in UTC.
impl Arbitrary for SystemTime {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        instants::<SystemTime>().draw(source)
    }
}

/// `SystemTime::UNIX_EPOCH + Duration::from_secs(978307200)`, or `-` before 1970, the length as
/// `Duration`'s own form writes it; shown in UTC, `2001-01-01T00:00:00Z`.
impl SourceForm for SystemTime {
    fn source_form(&self) -> Option<Form> {
        let (sign, length) = match self.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(after) => ('+', after),
            Err(before) => ('-', before.duration()),
        };
        let length = super::durations::written(length);
        Some(Form::text(format!(
            "SystemTime::UNIX_EPOCH {sign} {length}"
        )))
    }

    fn shown(&self) -> Form {
        Form::text(self.quoted())
    }
}

#[cfg(test)]
mod tests;
