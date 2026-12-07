use std::time::Duration;

use jiff::civil::{DateTime, date};

use super::*;
use crate::any;
use crate::attempt::{Outcome, caught};
use crate::domains::replayed;

const MAX: &str = "18446744073709551615";

/// What each golden's choices draw from `domain`, `max` for the largest choice, as Java's edition
/// printed them from `LocalDateTime`s, which jiff reads.
fn draws(domain: &DateTimes<DateTime>, goldens: &[(&str, &str)]) {
    for (choices, wanted) in goldens {
        let choices = choices.replace("max", MAX);
        let wanted: DateTime = wanted.parse().unwrap();
        assert_eq!(replayed(domain, &choices).0, wanted, "{choices}");
    }
}

/// The message a domain built by `build` is refused with.
fn refused(build: impl FnOnce() -> DateTimes<DateTime>) -> String {
    match caught(build) {
        Err(Outcome::Failed(failure)) => failure.message,
        _ => panic!("not refused"),
    }
}

/// What Java's `dateTimes()` draws from each text's choices, printed by Java's edition: the day as
/// `dates()` draws it, then the time on it.
#[test]
fn a_date_time_draws_from_its_choices_as_java_s_edition_does() {
    draws(
        &date_times(),
        &[
            ("", "2001-01-01T00:00"),
            ("0 1 3600", "2001-01-02T01:00"),
            ("0 2 7 1 9", "2000-12-31T00:00:07.000000009"),
            ("1 1 0 5", "2000-02-29T00:00:05"),
            ("0 0 max", "2001-01-01T23:59:59"),
        ],
    );
    let bounded = date_times()
        .at_least(date(2026, 3, 1).at(10, 0, 0, 500_000_000))
        .at_most(date(2026, 3, 2).at(9, 0, 0, 0));
    draws(
        &bounded,
        &[
            ("", "2026-03-01T10:00:00.500"),
            ("0 0 1", "2026-03-01T10:00:01"),
            ("0 0 0 1 7", "2026-03-01T10:00:00.500000007"),
            ("0 1 0", "2026-03-02T00:00"),
            ("0 1 max", "2026-03-02T09:00"),
            ("0 1 max 1 max", "2026-03-02T09:00"),
        ],
    );
    let hourly = date_times()
        .at_least(date(2026, 3, 1).at(10, 30, 0, 0))
        .every(Duration::from_secs(3_600));
    draws(
        &hourly,
        &[
            ("", "2026-03-01T11:00"),
            ("0 0 1", "2026-03-01T12:00"),
            ("0 1 0", "2026-03-02T00:00"),
        ],
    );
}

/// A strict bound is a nanosecond in, across midnight where it falls there, and none is past what
/// the type holds.
#[test]
fn a_strict_bound_is_a_nanosecond_in_across_midnight_and_none_past_the_type() {
    let midnight = date(2026, 3, 2).at(0, 0, 0, 0);
    let last = date(2026, 3, 1).at(23, 59, 59, 999_999_999);
    assert_eq!(replayed(date_times().greater_than(last), "").0, midnight);
    let before = date_times()
        .less_than(midnight)
        .at_least(date(2026, 3, 1).at(23, 0, 0, 0));
    let latest = format!("0 0 {MAX} 1 {MAX}");
    assert_eq!(replayed(before, &latest).0, last);
    let after = date_times().greater_than(date(2026, 3, 2).at(12, 0, 0, 0));
    assert_eq!(replayed(after, "").0, date(2026, 3, 2).at(12, 0, 0, 1));
    let sooner = date_times()
        .less_than(date(2026, 3, 2).at(12, 0, 0, 0))
        .at_least(date(2026, 3, 2).at(11, 0, 0, 0));
    assert_eq!(
        replayed(sooner, &format!("0 0 {MAX} 1 {MAX}")).0,
        date(2026, 3, 2).at(11, 59, 59, 999_999_999)
    );
    assert_eq!(
        refused(|| date_times().greater_than(DateTime::MAX)),
        "proptastic: date_times::<DateTime>().greater_than(9999-12-31T23:59:59.999999999) has no \
         values, because no date and time is later than 9999-12-31T23:59:59.999999999."
    );
    assert_eq!(
        refused(|| date_times().less_than(DateTime::MIN)),
        "proptastic: date_times::<DateTime>().less_than(-009999-01-01T00:00:00) has no values, \
         because no date and time is sooner than -009999-01-01T00:00:00."
    );
    let first = date_times().at_most(DateTime::MIN);
    assert_eq!(replayed(first, "").0, DateTime::MIN);
    let last = date_times().greater_than(date(9999, 12, 31).at(23, 59, 59, 999_999_998));
    assert_eq!(replayed(last, "").0, DateTime::MAX);
}

#[test]
fn bounds_with_nothing_between_or_a_step_off_the_day_are_refused() {
    let at = date(2026, 3, 1).at(10, 0, 0, 0);
    assert_eq!(
        refused(|| date_times()
            .at_least(at)
            .at_most(date(2026, 3, 1).at(9, 0, 0, 0))),
        "proptastic: date_times::<DateTime>().at_least(2026-03-01T10:00:00).at_most(2026-03-01T09:00:00) \
         has no values, because 2026-03-01T10:00 is after 2026-03-01T09:00.\nSwap the bounds, or \
         drop one."
    );
    assert_eq!(
        refused(|| date_times().every(Duration::from_secs(7))),
        "proptastic: date_times::<DateTime>().every(7s) takes a step that divides a day, so its \
         grid is the same every day: 7s doesn't"
    );
}

#[test]
fn a_date_time_by_type_is_drawn_as_date_times_draws_it_and_says_its_plain_choices() {
    for choices in ["", "0 1 3600", "1 1 0 5"] {
        assert_eq!(
            replayed(any::<DateTime>(), choices),
            replayed(date_times::<DateTime>(), choices)
        );
    }
    let at = date(2001, 1, 2).at(1, 0, 0, 0);
    assert_eq!(
        date_times::<DateTime>().plain_choices(&at),
        Some(vec![0, 1, 3_600, 0])
    );
}

/// A date and time is pinned as source that compiles and makes it again, and shown as jiff writes
/// it.
#[test]
fn a_date_time_is_pinned_as_the_constant_that_makes_it() {
    let at = DateTime::constant(2001, 1, 1, 9, 30, 0, 5);
    assert_eq!(
        date_times().source(&at).unwrap().flat(),
        "DateTime::constant(2001, 1, 1, 9, 30, 0, 5)"
    );
    assert_eq!(
        date_times().shown(&at).flat(),
        "2001-01-01T09:30:00.000000005"
    );
}
