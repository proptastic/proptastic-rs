//! `dates::<T>()`, calendar dates (decisions 79 and 80, E24): each crate's date type drawn by
//! proptastic's own calendar, the type only a conversion to and from a day, so the same choices
//! draw the same date in any crate. With the `jiff` feature, `jiff::civil::Date`.

use std::collections::HashSet;
use std::fmt::Debug;
use std::rc::Rc;

use super::IntoExcluding;
use super::excluding::Excluded;
use crate::calendar::{Day, Days, Leave};
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes};

/// A type of calendar date `dates::<T>()` draws: with the `jiff` feature, `jiff::civil::Date`.
/// Sealed: proptastic draws its own.
pub trait Date: Copy + Debug + PartialEq + 'static + sealed::Dated {
    /// Its crate's day of the week, as `.on(…)` takes it: `jiff::civil::Weekday`.
    type Weekday: Copy;

    /// The day of the week's number, Monday 0 to Sunday 6, as ISO 8601 counts from Monday.
    #[doc(hidden)]
    fn monday_zero(weekday: Self::Weekday) -> u32;
}

pub(crate) mod sealed {
    /// A date by its day, counted from 1 January 1970.
    pub trait Dated: Sized {
        /// The first day the type holds.
        const FIRST: i64;
        /// The last day the type holds.
        const LAST: i64;
        fn epoch_day(self) -> i64;
        /// The date of `day`, which is from [`FIRST`](Self::FIRST) to [`LAST`](Self::LAST).
        fn of_epoch_day(day: i64) -> Self;
    }
}

/// Calendar dates of type `T`, from 1 January 1900 to 31 December 2100 unless bounded with
/// `.at_least`, `.at_most`, `.greater_than` and `.less_than`, any bound the type holds taken.
/// About one try in five is a calendar edge (decision 80): a leap day, a month end, the ISO
/// week-year's seam, a quarter end, and after `.excluding` or `.on` the days a business calendar
/// turns on. A counterexample shrinks toward Monday 1 January 2001, or the allowed day nearest it.
///
/// `.excluding(…)` and `.on(…)` are drawn by construction, never by filter (decision 79): the days
/// they allow are listed once, when the domain is made, and each draw picks one by its index, so
/// no try is discarded and no shrink lands on a day left out.
///
/// # Examples
///
/// ```
/// # #[cfg(feature = "jiff")] {
/// use jiff::civil::{Date, Weekday};
/// use proptastic::{dates, for_all};
///
/// for_all(dates::<Date>().excluding([Weekday::Saturday, Weekday::Sunday]))
///     .id("a_business_day_is_a_weekday")
///     .check(|day| assert!(day.weekday().to_monday_zero_offset() < 5));
/// # }
/// ```
#[cfg_attr(docsrs, doc(cfg(feature = "jiff")))]
pub fn dates<T: Date>() -> Dates<T> {
    let said = format!("dates::<{}>()", super::durations::short_name::<T>());
    Dates::between(said, (None, None), Vec::new())
}

/// Calendar dates of type `T`: made by [`dates`].
#[cfg_attr(docsrs, doc(cfg(feature = "jiff")))]
#[derive(Clone)]
pub struct Dates<T> {
    /// How the domain was written, `dates::<Date>().at_least(…)`, for an error to quote.
    said: String,
    low: Option<Day>,
    high: Option<Day>,
    leaving: Vec<Leave>,
    days: Days,
    of: std::marker::PhantomData<fn() -> T>,
}

impl<T: Date> Dates<T> {
    /// The dates from `low` to `high` that none of `leaving` leaves out.
    #[track_caller]
    fn between(said: String, (low, high): (Option<Day>, Option<Day>), leaving: Vec<Leave>) -> Self {
        let limits = (Day(T::FIRST), Day(T::LAST));
        let days = Days::new(&said, (low, high), &leaving, limits);
        Self {
            said,
            low,
            high,
            leaving,
            days,
            of: std::marker::PhantomData,
        }
    }

    /// `date` or later.
    #[track_caller]
    pub fn at_least(self, date: T) -> Self {
        let said = self.word("at_least", date);
        Self::between(said, (Some(day_of(date)), self.high), self.leaving)
    }

    /// `date` or sooner.
    #[track_caller]
    pub fn at_most(self, date: T) -> Self {
        let said = self.word("at_most", date);
        Self::between(said, (self.low, Some(day_of(date))), self.leaving)
    }

    /// Later than `date`.
    ///
    /// # Panics
    ///
    /// When no date is later than `date`, or the bounds leave none to draw.
    #[track_caller]
    pub fn greater_than(self, date: T) -> Self {
        let said = self.word("greater_than", date);
        if day_of(date) == Day(T::LAST) {
            panic!("proptastic: {said} has no values, because no date is later than {date:?}.");
        }
        Self::between(said, (Some(day_of(date).plus(1)), self.high), self.leaving)
    }

    /// Sooner than `date`.
    ///
    /// # Panics
    ///
    /// When no date is sooner than `date`, or the bounds leave none to draw.
    #[track_caller]
    pub fn less_than(self, date: T) -> Self {
        let said = self.word("less_than", date);
        if day_of(date) == Day(T::FIRST) {
            panic!("proptastic: {said} has no values, because no date is sooner than {date:?}.");
        }
        Self::between(said, (self.low, Some(day_of(date).plus(-1))), self.leaving)
    }

    /// These dates but `days`: days of the week, `.excluding([Weekday::Saturday,
    /// Weekday::Sunday])`, a test's own holidays as an array, a slice, a `Vec` or a set, or those a
    /// closure is true for, `.excluding(|date: Date| date.day() == 1)`. Drawn by construction, so
    /// within 100,000 days; refused if no day is left.
    #[track_caller]
    pub fn excluding(self, days: impl IntoExcluding<T>) -> Self {
        let leave: Leave = match days.into_excluded() {
            Excluded::Values(dates) => {
                let out: HashSet<Day> = dates.into_iter().map(day_of).collect();
                Rc::new(move |day| out.contains(&day))
            }
            Excluded::Named(rule) => Rc::new(move |day: Day| rule(&T::of_epoch_day(day.0))),
        };
        self.leave("excluding(…)", leave)
    }

    /// Only dates on `days` of the week: `.on([Weekday::Saturday, Weekday::Sunday])`. Drawn by
    /// construction, as [`excluding`](Self::excluding) is.
    ///
    /// # Examples
    ///
    /// ```
    /// # #[cfg(feature = "jiff")] {
    /// use jiff::civil::{Date, Weekday};
    /// use proptastic::{dates, for_all};
    ///
    /// for_all(dates::<Date>().on([Weekday::Saturday, Weekday::Sunday]))
    ///     .id("a_weekend_day_is_saturday_or_sunday")
    ///     .check(|day| assert!(day.weekday().to_monday_zero_offset() >= 5));
    /// # }
    /// ```
    #[track_caller]
    pub fn on(self, days: impl IntoIterator<Item = T::Weekday>) -> Self {
        let kept: HashSet<u32> = days.into_iter().map(T::monday_zero).collect();
        self.leave(
            "on(…)",
            Rc::new(move |day: Day| !kept.contains(&day.weekday())),
        )
    }

    /// These dates with `leave` leaving more out, said with `word` after them.
    #[track_caller]
    fn leave(mut self, word: &str, leave: Leave) -> Self {
        let said = format!("{}.{word}", self.said);
        self.leaving.push(leave);
        Self::between(said, (self.low, self.high), self.leaving)
    }

    /// These dates as serial numbers in `system`, the spreadsheet's `f64`s:
    /// `dates::<Date>().in_serials(Serial::Excel1900)`. Each is a date's serial, but also, about
    /// as often as one calendar edge, a serial no real date gives, such as Excel 1900's 0 and
    /// fictitious 60, where the range reaches them (decision 85). An unsaid lower end starts at
    /// the system's first day.
    ///
    /// # Examples
    ///
    /// ```
    /// # #[cfg(feature = "jiff")] {
    /// use jiff::civil::Date;
    /// use proptastic::serials::Serial;
    /// use proptastic::{dates, for_all};
    ///
    /// for_all(dates::<Date>().in_serials(Serial::Excel1904))
    ///     .id("a_1904_serial_is_never_negative")
    ///     .check(|serial| assert!(serial >= 0.0));
    /// # }
    /// ```
    #[cfg(feature = "serials")]
    #[cfg_attr(docsrs, doc(cfg(feature = "serials")))]
    #[track_caller]
    pub fn in_serials(self, system: crate::serials::Serial) -> crate::serials::InSerials {
        let bounds = self.days.bounds();
        let range = crate::serials::range(&self.said, bounds, self.low.is_some(), system);
        let dates = Self::between(self.said, (Some(range.0), self.high), self.leaving);
        let values = crate::serials::Values::Dates(dates.days);
        crate::serials::InSerials::new(values, system, range, false)
    }

    /// How this domain is written with `word(date)` after it.
    fn word(&self, word: &str, date: T) -> String {
        format!("{}.{word}({date:?})", self.said)
    }
}

/// A closure that's true for each date it leaves out: `.excluding(|date: Date| date.day() == 1)`.
impl<T: Date, F: Fn(T) -> bool + 'static> IntoExcluding<T> for F {
    fn into_excluded(self) -> Excluded<T> {
        Excluded::Named(Rc::new(move |date: &T| self(*date)))
    }
}

/// `date`'s day.
fn day_of<T: Date>(date: T) -> Day {
    Day(date.epoch_day())
}

impl<T: Date> Domain<T> for Dates<T> {
    fn draw(&self, source: &mut Source) -> T {
        T::of_epoch_day(self.days.draw(source).0)
    }

    fn plain_choices(&self, date: &T) -> Option<Vec<u64>> {
        self.days.plain_choices(&day_of(*date))
    }
}

impl<T: Date + SourceForm> Writes<T> for Dates<T> {
    writes_by_type!(self, T);
}

#[cfg(test)]
mod tests;
