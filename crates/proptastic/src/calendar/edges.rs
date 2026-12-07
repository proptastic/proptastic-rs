//! A date domain's edges as rules, not fixed dates (decision 80, the contract's
//! `calendar.edgeClasses`): each class's members among the domain's days, nearest the anchor first,
//! any 29 February before the rest, and a class with none left out.

use std::collections::BTreeSet;

use super::{AllowedDays, Day, has_week_53, is_leap_year, month_length};

/// How many years around the anchor classes 2 to 7 look in, so a huge range stays quick.
const YEARS: i64 = 401;

/// Where 32-bit seconds turn: the epoch, and 2038-01-19T03:14:08Z.
const SECONDS_TURN: [Day; 4] = [
    Day::of(1969, 12, 31),
    Day::of(1970, 1, 1),
    Day::of(2038, 1, 19),
    Day::of(2038, 1, 20),
];

/// Where counters rolled over, or will, after [`SECONDS_TURN`] in class 7 (decision 161): either
/// side of GPS's week number rolling over from 1023 to 0, in 1999 and 2019; the day NTP's 32-bit
/// seconds since 1900 run out; and either side of GPS's third rollover.
const ROLLOVERS: [Day; 7] = [
    Day::of(1999, 8, 21),
    Day::of(1999, 8, 22),
    Day::of(2019, 4, 6),
    Day::of(2019, 4, 7),
    Day::of(2036, 2, 7),
    Day::of(2038, 11, 20),
    Day::of(2038, 11, 21),
];

/// Each class that has a member among `days`, in the contract's order, its members nearest
/// `anchor` first: the range's ends; the days around 29 February; a leap year's 366th day; the
/// 29th to the 31st of a month; the ISO week-year's seam; quarter ends; where 32-bit seconds turn,
/// then where other counters rolled over, each part nearest the anchor first; and for listed days, each month's first and last allowed days, the days either side of a run of
/// left-out days, and those whose next day or the day after is left out or in the next month.
pub(crate) fn of(days: &AllowedDays, anchor: Day) -> Vec<Vec<Day>> {
    let near = days.at(days.nearest(anchor)).civil().year;
    let first = days.first().civil().year.max(near - YEARS / 2);
    let last = days.last().civil().year.min(near + YEARS / 2);
    let years = first..=last;
    let mut classes = vec![
        kept(days, [days.first(), days.last()]),
        kept(days, years.clone().flat_map(leap_days)),
        kept(days, years.clone().filter_map(leap_year_end)),
        kept(days, years.clone().flat_map(month_ends)),
        seams(days, first..=last),
        kept(days, years.flat_map(quarter_ends)),
    ];
    if let AllowedDays::Listed(listed) = days {
        classes.extend(business(listed));
    }
    let mut ordered: Vec<Vec<Day>> = classes
        .into_iter()
        .map(|members| leap_days_first(nearest_first(members, anchor)))
        .collect();
    // The rollovers come after the four days 32-bit seconds turn on, not among them, so a saved
    // choice in class 7 still decodes to the day it did.
    let mut counters = nearest_first(kept(days, SECONDS_TURN), anchor);
    counters.extend(nearest_first(kept(days, ROLLOVERS), anchor));
    ordered.insert(6, counters);
    ordered
        .into_iter()
        .filter(|members| !members.is_empty())
        .collect()
}

/// The days `each` gives that are among `days`, in order, once each.
fn kept(days: &AllowedDays, each: impl IntoIterator<Item = Day>) -> BTreeSet<Day> {
    each.into_iter().filter(|&day| days.has(day)).collect()
}

/// A leap year's 29 February and the days either side, and a century year's 28 February and 1
/// March where it isn't leap, as 1900 and 2100 aren't: the years a leap-year rule gets wrong.
fn leap_days(year: i64) -> Vec<Day> {
    match (is_leap_year(year), year % 100 == 0) {
        (true, _) => vec![
            Day::of(year, 2, 28),
            Day::of(year, 2, 29),
            Day::of(year, 3, 1),
        ],
        (false, true) => vec![Day::of(year, 2, 28), Day::of(year, 3, 1)],
        (false, false) => vec![],
    }
}

/// A leap year's 31 December, its 366th day.
fn leap_year_end(year: i64) -> Option<Day> {
    is_leap_year(year).then(|| Day::of(year, 12, 31))
}

/// The 29th to the 31st of each month that has them, which adding a month clamps.
fn month_ends(year: i64) -> impl Iterator<Item = Day> {
    (1..=12).flat_map(move |month| {
        (29..=month_length(year, month)).map(move |day| Day::of(year, month, day))
    })
}

/// The last day of each quarter.
fn quarter_ends(year: i64) -> impl Iterator<Item = Day> {
    [3, 6, 9, 12]
        .into_iter()
        .map(move |month| Day::of(year, month, month_length(year, month)))
}

/// 28 December to 4 January around each year with an ISO week 53, where 1 January can be in the
/// year before's last week; around every year if none has one.
fn seams(days: &AllowedDays, years: std::ops::RangeInclusive<i64>) -> BTreeSet<Day> {
    let around = |year: i64| (0..8).map(move |day| Day::of(year, 12, 28).plus(day));
    let long = kept(
        days,
        years
            .clone()
            .filter(|&year| has_week_53(year))
            .flat_map(around),
    );
    if long.is_empty() {
        kept(days, years.flat_map(around))
    } else {
        long
    }
}

/// The edges a business calendar adds once days are left out: each month's first and last allowed
/// days, where a roll back keeps the month; the allowed days either side of a run of left-out days;
/// and the allowed days whose next day, or the day after, is left out or in the next month, the
/// shape of settling at T+1 or T+2.
fn business(days: &[Day]) -> [BTreeSet<Day>; 3] {
    let mut month_ends = BTreeSet::new();
    let mut around_gaps = BTreeSet::new();
    let mut settling = BTreeSet::new();
    for (at, &day) in days.iter().enumerate() {
        let month = |other: Day| (other.civil().year, other.civil().month);
        let first_of_month = at == 0 || month(days[at - 1]) != month(day);
        let last_of_month = days
            .get(at + 1)
            .is_none_or(|&next| month(next) != month(day));
        if first_of_month || last_of_month {
            month_ends.insert(day);
        }
        if at > 0 && day.0 - days[at - 1].0 > 1 {
            around_gaps.insert(days[at - 1]);
            around_gaps.insert(day);
        }
        if crosses(days, day) {
            settling.insert(day);
        }
    }
    [month_ends, around_gaps, settling]
}

/// Whether the day after `day`, or the one after that, is left out or in the next month: a day
/// past the last allowed day is neither, as nothing says what it would be.
fn crosses(days: &[Day], day: Day) -> bool {
    let last = days[days.len() - 1];
    for ahead in 1..=2 {
        let next = day.plus(ahead);
        if next > last {
            return false;
        }
        if days.binary_search(&next).is_err() || next.civil().month != day.civil().month {
            return true;
        }
    }
    false
}

/// `members` nearest `anchor` first, the earlier of two as near.
fn nearest_first(members: BTreeSet<Day>, anchor: Day) -> Vec<Day> {
    let mut members: Vec<Day> = members.into_iter().collect();
    members.sort_by_key(|day| (day.0.abs_diff(anchor.0), *day));
    members
}

/// `members` with any 29 February first, each part still nearest the anchor first: a failure only
/// leap days cause shrinks by lowering the member, and every member below a leap day is then one
/// too, so it reaches the leap day nearest the anchor.
fn leap_days_first(mut members: Vec<Day>) -> Vec<Day> {
    members.sort_by_key(|day| !day.is_leap_day());
    members
}
