//! The `jiff` feature: `jiff`'s types drawn on proptastic's own calendar, each only a conversion
//! to and from what the calendar draws (decision 134, E24), so the same choices draw the same
//! value as in Java's edition. Drawn by type too, `any::<Date>()`, and pinned as source that
//! compiles with the type in scope.

use std::collections::HashSet;
use std::rc::Rc;

use jiff::civil::{Date, Weekday};

use super::dates::{self, sealed::Dated};
use super::excluding::{Excluded, IntoExcluding};
use crate::arbitrary::{Arbitrary, ByType};
use crate::calendar::Day;
use crate::form::Form;
use crate::source_form::SourceForm;
use crate::{Domain, Source};

impl dates::Date for Date {
    type Weekday = Weekday;

    fn monday_zero(weekday: Weekday) -> u32 {
        weekday.to_monday_zero_offset() as u32
    }
}

impl Dated for Date {
    const FIRST: i64 = Day::of(-9_999, 1, 1).0;
    const LAST: i64 = Day::of(9_999, 12, 31).0;

    fn epoch_day(self) -> i64 {
        let (month, day) = (self.month() as u32, self.day() as u32);
        Day::of(i64::from(self.year()), month, day).0
    }

    fn of_epoch_day(day: i64) -> Self {
        let civil = Day(day).civil();
        Date::constant(civil.year as i16, civil.month as i8, civil.day as i8)
    }
}

/// Days of the week a date domain leaves out, `[Weekday::Saturday, Weekday::Sunday]`: as an array,
/// a slice, a `Vec` or a `HashSet`.
fn weekdays(days: impl IntoIterator<Item = Weekday>) -> Excluded<Date> {
    let out: HashSet<Weekday> = days.into_iter().collect();
    Excluded::Named(Rc::new(move |date: &Date| out.contains(&date.weekday())))
}

impl<const N: usize> IntoExcluding<Date> for [Weekday; N] {
    fn into_excluded(self) -> Excluded<Date> {
        weekdays(self)
    }
}

impl IntoExcluding<Date> for &[Weekday] {
    fn into_excluded(self) -> Excluded<Date> {
        weekdays(self.iter().copied())
    }
}

impl IntoExcluding<Date> for Vec<Weekday> {
    fn into_excluded(self) -> Excluded<Date> {
        weekdays(self)
    }
}

impl IntoExcluding<Date> for HashSet<Weekday> {
    fn into_excluded(self) -> Excluded<Date> {
        weekdays(self)
    }
}

/// As [`dates`](crate::dates) draws them: from 1900 to 2100.
impl Arbitrary for Date {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        crate::dates::<Date>().draw(source)
    }
}

/// `Date::constant(2000, 2, 29)`, shown as ISO 8601 writes it, `2000-02-29`.
impl SourceForm for Date {
    fn source_form(&self) -> Option<Form> {
        let (year, month, day) = (self.year(), self.month(), self.day());
        Some(Form::text(format!(
            "Date::constant({year}, {month}, {day})"
        )))
    }

    fn shown(&self) -> Form {
        Form::text(self.to_string())
    }
}

#[cfg(test)]
mod tests;
