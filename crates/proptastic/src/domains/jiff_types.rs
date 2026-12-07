//! The `jiff` feature: `jiff`'s types drawn on proptastic's own calendar, each only a conversion
//! to and from what the calendar draws (decision 134, E24), so the same choices draw the same
//! value as in Java's edition. Drawn by type too, `any::<Date>()`, and pinned as source that
//! compiles with the type in scope.

use std::collections::HashSet;
use std::rc::Rc;

use jiff::civil::{Date, DateTime, Time, Weekday};
use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp, ZonedDateTime};

use super::dates::{self, sealed::Dated};
use super::durations::{Parts, sealed::Parted};
use super::excluding::{Excluded, IntoExcluding};
use super::instants::{day_and_nanos_of, instant_text, nanos_from_1970};
use super::offsets::sealed::East;
use super::stamps::Stamped;
use super::times::sealed::Clocked;
use crate::arbitrary::{Arbitrary, ByType};
use crate::calendar::{self, Day, NANOS, offset_text};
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

/// `Date::constant(2000, 2, 29)`, shown as Java's `LocalDate` writes it, `2000-02-29` and
/// `-0001-01-01`, where jiff writes `-000001-01-01` (decision 117).
impl SourceForm for Date {
    fn source_form(&self) -> Option<Form> {
        let (year, month, day) = (self.year(), self.month(), self.day());
        Some(Form::text(format!(
            "Date::constant({year}, {month}, {day})"
        )))
    }

    fn shown(&self) -> Form {
        Form::text(Day(self.epoch_day()).to_string())
    }
}

impl super::TimeOfDay for Time {}

impl Clocked for Time {
    fn nanos_of_day(self) -> u64 {
        let minutes = i64::from(self.hour()) * 60 + i64::from(self.minute());
        let seconds = (minutes * 60 + i64::from(self.second())) as u64;
        seconds * NANOS + self.subsec_nanosecond() as u64
    }

    fn of_nanos_of_day(nanos: u64) -> Self {
        let seconds = nanos / NANOS;
        let (hour, minute, second) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
        let subsec = (nanos % NANOS) as i32;
        Time::constant(hour as i8, minute as i8, second as i8, subsec)
    }
}

/// As [`times`](crate::times) draws them: any time of day.
impl Arbitrary for Time {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        crate::times::<Time>().draw(source)
    }
}

/// `Time::constant(9, 30, 15, 500000000)`, shown as Java's `LocalTime` writes it, `09:30`,
/// `09:30:15` or `09:30:15.500`, never jiff's `09:30:15.5` (decision 117).
impl SourceForm for Time {
    fn source_form(&self) -> Option<Form> {
        let (hour, minute, second) = (self.hour(), self.minute(), self.second());
        let nanos = self.subsec_nanosecond();
        Some(Form::text(format!(
            "Time::constant({hour}, {minute}, {second}, {nanos})"
        )))
    }

    fn shown(&self) -> Form {
        Form::text(calendar::Time(self.nanos_of_day()).to_string())
    }
}

impl super::DateTime for DateTime {}

impl Stamped for DateTime {
    const DAYS: (i64, i64) = (Date::FIRST, Date::LAST);

    fn day_and_nanos(self) -> (i64, u64) {
        (self.date().epoch_day(), self.time().nanos_of_day())
    }

    fn of_day_and_nanos(day: i64, nanos: u64) -> Self {
        DateTime::from_parts(Date::of_epoch_day(day), Time::of_nanos_of_day(nanos))
    }
}

/// `at` as the calendar holds it, which writes it as Java's `LocalDateTime` does.
fn local(at: DateTime) -> calendar::DateTime {
    calendar::DateTime {
        day: Day(at.date().epoch_day()),
        time: calendar::Time(at.time().nanos_of_day()),
    }
}

/// As [`date_times`](crate::date_times) draws them: from 1900 to 2100.
impl Arbitrary for DateTime {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        crate::date_times::<DateTime>().draw(source)
    }
}

/// `DateTime::constant(2001, 1, 1, 9, 30, 0, 0)`, shown as Java's `LocalDateTime` writes it,
/// `2001-01-01T09:30` (decision 117).
impl SourceForm for DateTime {
    fn source_form(&self) -> Option<Form> {
        let (year, month, day) = (self.year(), self.month(), self.day());
        let (hour, minute, second) = (self.hour(), self.minute(), self.second());
        let nanos = self.subsec_nanosecond();
        Some(Form::text(format!(
            "DateTime::constant({year}, {month}, {day}, {hour}, {minute}, {second}, {nanos})"
        )))
    }

    fn shown(&self) -> Form {
        Form::text(local(*self).to_string())
    }
}

impl super::Offset for Offset {}

impl East for Offset {
    fn seconds_east(self) -> i32 {
        self.seconds()
    }

    fn of_seconds_east(seconds: i32) -> Self {
        // jiff holds offsets to 25:59:59 either way, and one drawn is within 18 hours.
        #[expect(
            clippy::expect_used,
            reason = "an offset drawn is within 18 hours of UTC"
        )]
        Offset::from_seconds(seconds).expect("within 18 hours")
    }
}

/// As [`offsets`](crate::offsets) draws them: whole minutes from -18:00 to +18:00.
impl Arbitrary for Offset {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        crate::offsets::<Offset>().draw(source)
    }
}

/// `Offset::constant(5)` for whole hours, else `Offset::from_seconds(19800).unwrap()`, shown as
/// Java's `ZoneOffset` writes it, `Z`, `+05:00` or `+05:30`, never jiff's `+00` (decision 117).
impl SourceForm for Offset {
    fn source_form(&self) -> Option<Form> {
        let seconds = self.seconds();
        Some(Form::text(if seconds % 3_600 == 0 {
            format!("Offset::constant({})", seconds / 3_600)
        } else {
            format!("Offset::from_seconds({seconds}).unwrap()")
        }))
    }

    fn shown(&self) -> Form {
        Form::text(offset_text(self.seconds()))
    }
}

/// `proptastic::zones::zoned("2026-10-25T01:30:00+00:00[Europe/London]")`: RFC 9557's text, its
/// offset and its zone, so a wall time the zone repeats keeps the offset it was drawn at, the
/// later in that one (decision 135), read through the bundled tz database the zone was drawn from
/// (decision 168). A zoned value in a fixed offset, which no database holds, and any without the
/// `zones` feature, is written as before:
/// `"2026-01-01T00:00:00+05:30[+05:30]".parse::<ZonedDateTime>().unwrap()`. Shown as jiff writes
/// it.
impl SourceForm for ZonedDateTime {
    fn source_form(&self) -> Option<Form> {
        let text = crate::source_form::quoted(&self.to_string());
        Some(Form::text(
            if pinned_through_the_bundled_copy(self.time_zone()) {
                format!("proptastic::zones::zoned({text})")
            } else {
                format!("{text}.parse::<ZonedDateTime>().unwrap()")
            },
        ))
    }

    /// As Java's `ZonedDateTime` writes it (decision 117): its date and time, its offset, and its
    /// zone's name in brackets, `2026-10-25T01:30Z[Europe/London]`; none for a fixed offset,
    /// `2026-01-01T00:00+05:30`. jiff calls a fixed offset of zero `UTC`, so that one is
    /// `2026-01-01T00:00Z[UTC]` (R48). A zone that's neither, which no domain draws, as jiff writes
    /// it.
    fn shown(&self) -> Form {
        let at = format!(
            "{}{}",
            local(self.datetime()),
            offset_text(self.offset().seconds())
        );
        let zone = self.time_zone();
        Form::text(match (zone.iana_name(), zone.to_fixed_offset()) {
            (Some(name), _) => format!("{at}[{name}]"),
            (None, Ok(_)) => at,
            (None, Err(_)) => self.to_string(),
        })
    }
}

/// Whether a zoned value in `zone` is pinned through the bundled tz database: one in a named zone,
/// with the `zones` feature, which brings it (decision 168).
#[cfg(feature = "zones")]
fn pinned_through_the_bundled_copy(zone: &jiff::tz::TimeZone) -> bool {
    zone.iana_name().is_some()
}

/// Without the `zones` feature there's no bundled copy to pin through.
#[cfg(not(feature = "zones"))]
fn pinned_through_the_bundled_copy(_zone: &jiff::tz::TimeZone) -> bool {
    false
}

impl super::Instant for Timestamp {}

/// jiff's instants, the whole days between its first, 2 January of -9999 at 01:59:59 UTC, and its
/// last, 30 December 9999 at 22:00 UTC, which any offset turns into a date and time.
impl Stamped for Timestamp {
    const DAYS: (i64, i64) = (Day::of(-9_999, 1, 3).0, Day::of(9_999, 12, 29).0);

    fn day_and_nanos(self) -> (i64, u64) {
        day_and_nanos_of(self.as_nanosecond())
    }

    fn of_day_and_nanos(day: i64, nanos: u64) -> Self {
        #[expect(
            clippy::expect_used,
            reason = "a day within DAYS is a timestamp jiff holds"
        )]
        Timestamp::from_nanosecond(nanos_from_1970(day, nanos)).expect("within jiff's range")
    }
}

/// As [`instants`](crate::instants) draws them: from 1900 to 2100, in UTC.
impl Arbitrary for Timestamp {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        crate::instants::<Timestamp>().draw(source)
    }
}

/// `"2001-01-01T00:00:00Z".parse::<Timestamp>().unwrap()`, shown as Java's `Instant` writes it,
/// `2001-01-01T09:30:15.500Z`, never jiff's `09:30:15.5Z` (decision 117).
impl SourceForm for Timestamp {
    fn source_form(&self) -> Option<Form> {
        Some(Form::text(format!(
            "\"{self}\".parse::<Timestamp>().unwrap()"
        )))
    }

    fn shown(&self) -> Form {
        Form::text(instant_text(self.day_and_nanos()))
    }
}

/// jiff's signed lengths, either way, as Java's `Duration` is.
impl super::Length for SignedDuration {}

impl Parted for SignedDuration {
    const LEAST: Parts = Parts::of(i64::MIN as i128 - 1, 1);
    const MOST: Parts = Parts::of(i64::MAX as i128, NANOS as u32 - 1);

    fn parts(self) -> Parts {
        let (seconds, nanos) = (i128::from(self.as_secs()), self.subsec_nanos());
        if nanos < 0 {
            Parts::of(seconds - 1, (nanos + NANOS as i32) as u32)
        } else {
            Parts::of(seconds, nanos as u32)
        }
    }

    fn from_parts(parts: Parts) -> Self {
        SignedDuration::from_nanos_i128(parts.nanos_in())
    }
}

/// As [`durations`](crate::durations) draws them: up to 73,414 days either way.
impl Arbitrary for SignedDuration {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        crate::durations::<SignedDuration>().draw(source)
    }
}

/// `SignedDuration::from_secs(-5)`, `SignedDuration::from_nanos(1)` or
/// `SignedDuration::new(5, 300)`, the shortest that says it; shown as Java's `Duration` writes it,
/// `PT5.0000003S`, never jiff's `5s 300ns` (decision 117).
impl SourceForm for SignedDuration {
    fn source_form(&self) -> Option<Form> {
        let (seconds, nanos) = (self.as_secs(), self.subsec_nanos());
        Some(Form::text(match (seconds, nanos) {
            (seconds, 0) => format!("SignedDuration::from_secs({seconds})"),
            (0, nanos) => format!("SignedDuration::from_nanos({nanos})"),
            (seconds, nanos) => format!("SignedDuration::new({seconds}, {nanos})"),
        }))
    }

    fn shown(&self) -> Form {
        Form::text(self.parts().shown())
    }
}

#[cfg(test)]
mod tests;
