//! "Dates and times": the leap day found, what `dates()` draws, and a desk's business calendar
//! checked on business days drawn by construction.

mod support;

use std::collections::HashSet;
use std::sync::LazyLock;
use std::time::Duration;

use docs::business_calendar::BusinessCalendar;
use docs::cells::{DateSystem, export_date, from_serial, import_date, to_serial};
use docs::certificates::valid_to;
use jiff::civil::{Date, DateTime, Time, Weekday, date, datetime};
use jiff::tz::Offset;
use jiff::{SignedDuration, ToSpan, ZonedDateTime};
use proptastic::domains::Dates;
use proptastic::serials::Serial;
use proptastic::zones::zones;
use proptastic::{
    Domain, date_times, dates, durations, elements, for_all, integers, lists, offsets, times,
};
use support::Failing;

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: a-year-on
#[test]
#[proptastic::property]
fn a_certificate_is_valid_for_a_year() {
    for_all(dates::<Date>()).tries(1_000).check(|issued| {
        let expires = valid_to(issued);
        assert_eq!(issued + 1.year(), expires);
    });
}
// end snippet

/// The fix the page gives: jiff's own year on, which gives 28 February.
#[test]
#[proptastic::property]
fn a_year_on_by_the_calendar_is_valid() {
    for_all(dates::<Date>()).tries(1_000).check(|issued| {
        let expires = issued + 1.year();
        assert_eq!(expires.year(), issued.year() + 1);
    });
}

/// jiff's times can't hold second 60, as the page says of a leap second.
#[test]
fn no_time_holds_second_sixty() {
    assert!(Time::new(23, 59, 60, 0).is_err());
}

/// A year on from the leap day, by the calendar, is 28 February, as the page says.
#[test]
fn a_year_on_from_the_leap_day_is_the_28th() {
    assert_eq!(date(2000, 2, 29) + 1.year(), date(2001, 2, 28));
}

/// The page's other words: a bounded date, jiff's other civil types, and a time on a grid.
#[test]
#[proptastic::property]
fn the_other_words_draw_as_the_page_says() {
    for_all(dates::<Date>().at_least(date(2026, 1, 1)))
        .check(|day| assert!(day >= date(2026, 1, 1)));
    for_all(times::<Time>().every(Duration::from_secs(15 * 60)))
        .check(|time| assert_eq!((time.minute() % 15, time.second()), (0, 0)));
    for_all(date_times::<DateTime>()).check(|_| ());
    for_all(offsets::<Offset>()).check(|_| ());
}

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: plus-months
#[test]
#[proptastic::property]
fn a_month_on_and_back_is_the_same_day() {
    for_all(dates::<Date>()).check(|day| {
        let back = day + 1.month() - 1.month();
        assert_eq!(day, back);
    });
}
// end snippet

// snippet: holidays
/// The desk's holidays in 2025: a fixed past year, which can't go stale.
const HOLIDAYS_2025: [Date; 11] = [
    date(2025, 1, 1),
    date(2025, 1, 20),
    date(2025, 2, 17),
    date(2025, 5, 26),
    date(2025, 6, 19),
    date(2025, 7, 4),
    date(2025, 9, 1),
    date(2025, 10, 13),
    date(2025, 11, 11),
    date(2025, 11, 27),
    date(2025, 12, 25),
];

static DESK: LazyLock<BusinessCalendar> = LazyLock::new(|| BusinessCalendar {
    weekend: HashSet::from([Weekday::Saturday, Weekday::Sunday]),
    holidays: HashSet::from(HOLIDAYS_2025),
});
// end snippet

// snippet: days-in-2025
fn days_in_2025() -> Dates<Date> {
    let first = date(2025, 1, 1);
    let last = date(2025, 12, 31);
    dates::<Date>().at_least(first).at_most(last)
}

fn business_days() -> Dates<Date> {
    days_in_2025()
        .excluding([Weekday::Saturday, Weekday::Sunday])
        .excluding(HOLIDAYS_2025)
}
// end snippet

// snippet: adjusting
#[test]
#[proptastic::property]
fn an_adjusted_day_is_a_business_day_in_its_month() {
    for_all(days_in_2025()).check(|day| {
        let adjusted = DESK.modified_following(day);

        assert!(DESK.is_business_day(adjusted));
        assert_eq!(day.month(), adjusted.month());
        assert_eq!(adjusted, DESK.modified_following(adjusted));
    });
}
// end snippet

// snippet: counting
#[test]
#[proptastic::property]
fn counting_and_stepping_agree() {
    let steps = integers::<i32>().at_least(-20).at_most(20);
    for_all((business_days(), steps)).check(|(day, steps)| {
        let later = DESK.plus_business_days(day, steps);

        assert_eq!(steps, DESK.business_days_between(day, later));
        assert_eq!(-steps, DESK.business_days_between(later, day));
    });
}

#[test]
#[proptastic::property]
fn stepping_further_never_lands_sooner() {
    let steps = integers::<i32>().at_least(0).at_most(20);
    for_all((business_days(), steps.clone(), steps)).check(|(day, some, more)| {
        let sooner = DESK.plus_business_days(day, some);
        let later = DESK.plus_business_days(day, some + more);

        assert!(later >= sooner);
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: there-and-back
#[test]
#[proptastic::property]
fn stepping_there_and_back_returns() {
    let weekends = days_in_2025().on([Weekday::Saturday, Weekday::Sunday]);
    let steps = integers::<i32>().at_least(1).at_most(5);
    for_all((weekends, steps)).check(|(day, steps)| {
        let there = DESK.plus_business_days(day, steps);
        assert_eq!(day, DESK.plus_business_days(there, -steps));
    });
}
// end snippet

// snippet: settlement
fn settle(trade: Date) -> Date {
    DESK.plus_business_days(trade, 1)
}

#[test]
#[proptastic::property]
fn a_trade_settles_on_the_next_business_day() {
    for_all(business_days().at_least(date(2025, 5, 28))).check(|trade| {
        let settles = settle(trade);

        assert!(DESK.is_business_day(settles));
        assert_eq!(1, DESK.business_days_between(trade, settles));
    });
}
// end snippet

// snippet: stopwatch
/// Times a run by adding up the clock's ticks.
fn elapsed(ticks: &[SignedDuration]) -> SignedDuration {
    let mut now = SignedDuration::ZERO;
    for tick in ticks {
        now += *tick;
    }
    now
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: clock-backwards
#[test]
#[proptastic::property]
fn a_run_never_takes_less_than_nothing() {
    let second = SignedDuration::from_secs(1);
    let ticks = durations::<SignedDuration>()
        .at_least(-second)
        .at_most(second);
    for_all(lists(ticks).of_size(..=10)).check(|readings| {
        let took = elapsed(&readings);
        assert!(took >= SignedDuration::ZERO, "took {took:?}");
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: importing-cells
#[test]
#[proptastic::property]
fn an_imported_cell_exports_as_it_was() {
    for_all(dates::<Date>().in_serials(Serial::Excel1900))
        .tries(1_000)
        .check(|serial| {
            let day = import_date(serial);
            assert_eq!(serial, export_date(day));
        });
}
// end snippet

// snippet: serial-round-trip
fn to_the_millisecond() -> impl Domain<DateTime> {
    let first = datetime(1904, 1, 1, 0, 0, 0, 0);
    date_times::<DateTime>()
        .at_least(first)
        .every(Duration::from_millis(1))
}

#[test]
#[proptastic::property]
fn a_cells_date_round_trips() {
    let systems = elements([DateSystem::Excel1900, DateSystem::Excel1904]);
    for_all((to_the_millisecond(), systems)).check(|(time, system)| {
        let serial = to_serial(time, system);
        assert_eq!(time, from_serial(serial, system));
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: serial-nanoseconds
#[test]
#[proptastic::property]
fn a_cells_date_round_trips_to_the_nanosecond() {
    let first = datetime(1904, 1, 1, 0, 0, 0, 0);
    for_all(date_times::<DateTime>().at_least(first)).check(|time| {
        let serial = to_serial(time, DateSystem::Excel1900);
        assert_eq!(time, from_serial(serial, DateSystem::Excel1900));
    });
}
// end snippet

/// What the page's failures print.
#[test]
fn the_failures_are_the_pages() {
    support::failures(
        "dates",
        &[
            Failing {
                name: "a-year-on",
                test: "a_certificate_is_valid_for_a_year",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "plus-months",
                test: "a_month_on_and_back_is_the_same_day",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "there-and-back",
                test: "stepping_there_and_back_returns",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "clock-backwards",
                test: "a_run_never_takes_less_than_nothing",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "an-hour-later",
                test: "a_reminder_comes_an_hour_after_the_start",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "importing-cells",
                test: "an_imported_cell_exports_as_it_was",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "serial-nanoseconds",
                test: "a_cells_date_round_trips_to_the_nanosecond",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}

#[expect(
    clippy::expect_used,
    reason = "the page's reminder, as short as the Java one"
)]
// snippet: an-hour-later
/// The reminder for a meeting: an hour after it starts, on the wall clock.
fn an_hour_later(start: &ZonedDateTime) -> ZonedDateTime {
    let wall = start.datetime() + 1.hour();
    wall.to_zoned_datetime(start.time_zone().clone())
        .expect("a time in range")
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: an-hour-later-test
#[test]
#[proptastic::property]
fn a_reminder_comes_an_hour_after_the_start() {
    for_all(date_times::<DateTime>().in_zones(zones())).check(|start| {
        let waited = start.duration_until(&an_hour_later(&start));
        assert_eq!(waited, SignedDuration::from_hours(1));
    });
}
// end snippet

/// The fix the page gives: an hour on the zoned time itself is an hour by the watch.
#[test]
#[proptastic::property]
fn an_hour_on_the_zoned_time_is_an_hour() {
    for_all(date_times::<DateTime>().in_zones(zones())).check(|start| {
        let later = &start + 1.hour();
        assert_eq!(start.duration_until(&later), SignedDuration::from_hours(1));
    });
}
