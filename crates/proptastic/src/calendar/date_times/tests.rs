use super::*;
use crate::attempt::{Outcome, caught};
use crate::calendar::times::NANOS;
use crate::domains::replayed;

const LIMITS: (Day, Day) = (Day(i64::MIN / 2), Day(i64::MAX / 2));

fn at(day: Day, seconds: u64, nanos: u64) -> DateTime {
    DateTime {
        day,
        time: Time(seconds * NANOS + nanos),
    }
}

fn date_times(
    low: Option<DateTime>,
    high: Option<DateTime>,
    step: Option<(u64, &str)>,
) -> DateTimes {
    DateTimes::new("dateTimes()", (low, high), step, LIMITS)
}

/// What `domain` draws from each golden's choices is its date-time.
fn draws(domain: &DateTimes, goldens: &[(&str, &str)]) {
    for (choices, wanted) in goldens {
        let choices = choices.replace("max", &u64::MAX.to_string());
        assert_eq!(
            replayed(domain, &choices).0.to_string(),
            *wanted,
            "{choices}"
        );
    }
}

/// What Java's `DateTimeDomain` draws from each text's choices, printed by Java's edition: the
/// day's choices, then the time's on it.
#[test]
fn a_date_time_draws_from_its_choices_as_java_s_edition_does() {
    draws(
        &date_times(None, None, None),
        &[
            ("", "2001-01-01T00:00"),
            ("0 1 3600", "2001-01-02T01:00"),
            ("0 2 7 1 9", "2000-12-31T00:00:07.000000009"),
            ("1 1 0 5", "2000-02-29T00:00:05"),
            ("0 0 max", "2001-01-01T23:59:59"),
        ],
    );
    let march = Day::of(2026, 3, 1);
    let bounded = date_times(
        Some(at(march, 10 * 3_600, 500_000_000)),
        Some(at(march.plus(1), 9 * 3_600, 0)),
        None,
    );
    draws(
        &bounded,
        &[
            ("", "2026-03-01T10:00:00.500"),
            ("0 0 max", "2026-03-01T23:59:59"),
            ("0 0 1", "2026-03-01T10:00:01"),
            ("0 0 0 1 7", "2026-03-01T10:00:00.500000007"),
            ("0 1 0", "2026-03-02T00:00"),
            ("0 1 max", "2026-03-02T09:00"),
            ("0 1 max 1 max", "2026-03-02T09:00"),
        ],
    );
    let hourly = date_times(
        Some(at(march, 10 * 3_600 + 1_800, 0)),
        None,
        Some((3_600 * NANOS, "1h")),
    );
    draws(
        &hourly,
        &[
            ("", "2026-03-01T11:00"),
            ("0 0 1", "2026-03-01T12:00"),
            ("0 1 0", "2026-03-02T00:00"),
        ],
    );
}

#[test]
fn a_low_bound_off_the_grid_moves_to_its_next_point_or_the_next_midnight() {
    let day = Day::of(2026, 3, 1);
    let late = date_times(
        Some(at(day, 23 * 3_600 + 1, 0)),
        None,
        Some((3_600 * NANOS, "1h")),
    );
    assert_eq!(replayed(&late, "").0, at(day.plus(1), 0, 0));
    assert_eq!(late.days().0, day.plus(1));
    let on_it = date_times(Some(at(day, 3_600, 0)), None, Some((3_600 * NANOS, "1h")));
    assert_eq!(replayed(&on_it, "").0, at(day, 3_600, 0));
    assert_eq!(
        date_times(None, None, None).days(),
        (crate::calendar::EARLIEST, crate::calendar::LATEST)
    );
}

#[test]
fn a_date_time_s_plain_choices_are_its_day_s_then_its_time_s() {
    let all = date_times(None, None, None);
    let anchor = crate::calendar::ANCHOR;
    assert_eq!(all.plain_choices(&at(anchor, 5, 0)), Some(vec![0, 0, 5, 0]));
    assert_eq!(
        all.plain_choices(&at(anchor.plus(1), 5, 7)),
        Some(vec![0, 1, 5, 1, 7])
    );
    assert_eq!(all.plain_choices(&at(Day::of(1800, 1, 1), 0, 0)), None);
    let day = Day::of(2026, 3, 1);
    let bounded = date_times(Some(at(day, 60, 0)), Some(at(day.plus(2), 60, 0)), None);
    assert_eq!(bounded.plain_choices(&at(day, 59, 0)), None);
    assert_eq!(
        bounded.plain_choices(&at(day, 61, 0)),
        Some(vec![0, 0, 1, 0])
    );
    assert_eq!(
        bounded.plain_choices(&at(day.plus(1), 59, 0)),
        Some(vec![0, 1, 59, 0])
    );
    assert_eq!(bounded.plain_choices(&at(day.plus(2), 61, 0)), None);
}

#[test]
fn a_low_bound_after_the_high_is_refused() {
    let day = Day::of(2026, 3, 1);
    let refused = caught(|| date_times(Some(at(day, 61, 0)), Some(at(day, 60, 0)), None));
    let Err(Outcome::Failed(failure)) = refused else {
        panic!("not refused");
    };
    assert_eq!(
        failure.message,
        "proptastic: dateTimes() has no values, because 2026-03-01T00:01:01 is after \
         2026-03-01T00:01.\nSwap the bounds, or drop one."
    );
    let same = date_times(Some(at(day, 60, 0)), Some(at(day, 60, 0)), None);
    assert_eq!(replayed(&same, "").0, at(day, 60, 0));
}

/// The domains catalogue's shares for `dateTimes()`, and for `instants()`, which draws them in UTC.
#[test]
fn the_shares_are_the_catalogue_s() {
    let drawn = crate::domains::sampled(date_times(None, None, None), 0x5eed, 40_000);
    crate::domains::shares_held(
        &drawn,
        &[
            (&|value: &DateTime| value.time.0 == 0, 0.0),
            (&|value: &DateTime| value.day.is_leap_day(), 1.0),
            (&|value: &DateTime| value.day.civil().day >= 29, 18.2),
            (&|_: &DateTime| true, 80.8),
        ],
    );
    let whole = |value: &DateTime| value.time.0 % NANOS == 0;
    crate::domains::shares_held(
        &drawn,
        &[
            (&|value: &DateTime| value.day < Day(0) && whole(value), 31.3),
            (&|value: &DateTime| value.day < Day(0), 3.9),
            (&|value: &DateTime| whole(value), 57.4),
            (&|_: &DateTime| true, 7.4),
        ],
    );
}

#[test]
fn a_step_that_doesn_t_divide_a_day_is_refused_with_no_bound() {
    let refused = caught(|| date_times(None, None, Some((7 * NANOS, "7s"))));
    let Err(Outcome::Failed(failure)) = refused else {
        panic!("not refused");
    };
    assert!(
        failure.message.ends_with("every day: 7s doesn't"),
        "{}",
        failure.message
    );
}
