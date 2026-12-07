//! The calendar the date and time domains draw by (decisions 79 to 81): days as numbers, the
//! proleptic Gregorian calendar's arithmetic on them, the days a domain allows and their edges.
//! It's proptastic's own, so every crate's date type, and none, draws by the one engine: a crate's
//! type is only a conversion to and from a [`Day`].

mod allowed;
mod date_times;
mod dates;
mod edges;
mod offsets;
mod times;

use std::fmt;

pub(crate) use allowed::AllowedDays;
pub(crate) use date_times::{DateTime, DateTimes};
pub(crate) use dates::Days;
#[cfg(feature = "jiff")]
pub(crate) use offsets::{Offsets, offset_text};
#[cfg(feature = "jiff")]
pub(crate) use times::Clock;
pub(crate) use times::{DAY, NANOS, Time};
// What a date domain's refinements leave out, which only a date type's feature draws.
#[cfg(feature = "jiff")]
pub(crate) use dates::Leave;

/// What a counterexample shrinks toward: Monday 1 January 2001, ISO week 2001-W01-1, in no leap
/// year and no century (the contract's `calendar.anchor`).
pub(crate) const ANCHOR: Day = Day::of(2001, 1, 1);

/// The first day of the window an unbounded date is drawn from (`calendar.window.atLeast`).
pub(crate) const EARLIEST: Day = Day::of(1900, 1, 1);

/// The last day of the window (`calendar.window.atMost`): 73,414 days after [`EARLIEST`], counting
/// both.
pub(crate) const LATEST: Day = Day::of(2100, 12, 31);

/// How often a date is one of its calendar edges: about one try in five (`calendar.edgeShare`).
pub(crate) const EDGE_SHARE: f64 = 0.2;

/// Days from 0000-03-01 to 1970-01-01, which the civil arithmetic counts from.
const EPOCH_SHIFT: i64 = 719_468;

/// Days in a 400-year era, which repeats.
const ERA: i64 = 146_097;

/// A day, by how many days it is after 1 January 1970, in the proleptic Gregorian calendar: so any
/// crate's date converts to one and back, and the arithmetic is on whole numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Day(pub(crate) i64);

/// A day's year, month and day of the month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Civil {
    pub(crate) year: i64,
    pub(crate) month: u32,
    pub(crate) day: u32,
}

impl Day {
    /// The day `day` of `month` in `year`, each in its range.
    pub(crate) const fn of(year: i64, month: u32, day: u32) -> Self {
        let year = if month <= 2 { year - 1 } else { year };
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let from_march = (month as i64 + 9) % 12;
        let day_of_year = (153 * from_march + 2) / 5 + day as i64 - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        Self(era * ERA + day_of_era - EPOCH_SHIFT)
    }

    /// Its year, month and day of the month.
    pub(crate) fn civil(self) -> Civil {
        let shifted = self.0 + EPOCH_SHIFT;
        let era = shifted.div_euclid(ERA);
        let day_of_era = shifted.rem_euclid(ERA);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let from_march = (5 * day_of_year + 2) / 153;
        let day = (day_of_year - (153 * from_march + 2) / 5 + 1) as u32;
        let month = if from_march < 10 {
            from_march + 3
        } else {
            from_march - 9
        } as u32;
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Civil { year, month, day }
    }

    /// Its day of the week, Monday 0 to Sunday 6, as ISO 8601 counts from Monday.
    pub(crate) fn weekday(self) -> u32 {
        // 1 January 1970 was a Thursday, day 3.
        (self.0 + 3).rem_euclid(7) as u32
    }

    /// The day `days` after this one, or before it if `days` is negative.
    pub(crate) fn plus(self, days: i64) -> Self {
        Self(self.0 + days)
    }

    /// Whether it's 29 February.
    pub(crate) fn is_leap_day(self) -> bool {
        let civil = self.civil();
        civil.month == 2 && civil.day == 29
    }
}

/// As Java's `LocalDate` writes it (decision 117), `2001-01-01`: the year in at least four digits,
/// after `-` when it's before year 0, `-0001`, and `+` when it's past 9999, `+10000`.
impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Civil { year, month, day } = self.civil();
        let sign = match year {
            ..0 => "-",
            10_000.. => "+",
            _ => "",
        };
        let digits = year.unsigned_abs();
        write!(f, "{sign}{digits:04}-{month:02}-{day:02}")
    }
}

/// Whether `year` has a 29 February: every fourth year, but not a century, unless it's every
/// fourth century.
pub(crate) fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// How many days `month` of `year` has.
pub(crate) fn month_length(year: i64, month: u32) -> u32 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Whether `year`'s ISO week-year has a week 53: its 28 December, always in its last week, is in
/// week 53, as it is when the year starts on a Thursday, or a leap year on a Wednesday.
pub(crate) fn has_week_53(year: i64) -> bool {
    let starts = Day::of(year, 1, 1).weekday();
    starts == 3 || (starts == 2 && is_leap_year(year))
}

#[cfg(test)]
mod tests;
