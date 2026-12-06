use super::*;
use crate::attempt::{Outcome, caught};
use crate::domains::replayed;

const MAX: u64 = u64::MAX;

/// A time `seconds` after midnight and `nanos` after that.
fn at(seconds: u64, nanos: u64) -> Time {
    Time(seconds * NANOS + nanos)
}

fn whole_day() -> Clock {
    Clock::new("times()", (Time(0), Time(DAY - 1)), None)
}

/// What `clock` draws from each golden's choices is its time.
fn draws(clock: &Clock, goldens: &[(String, &str)]) {
    for (choices, wanted) in goldens {
        assert_eq!(replayed(clock, choices).0.to_string(), *wanted, "{choices}");
    }
}

fn golden(choices: &str, time: &'static str) -> (String, &'static str) {
    (choices.replace("max", &MAX.to_string()), time)
}

/// What Java's `TimeDomain` draws from each text's choices, printed by Java's edition: the
/// second, each as likely as another, then whether there's a fraction, and its nanoseconds.
#[test]
fn a_time_draws_from_its_choices_as_java_s_edition_does() {
    draws(
        &whole_day(),
        &[
            golden("", "00:00"),
            golden("1", "00:00:01"),
            golden("2", "00:00:02"),
            golden("0 1 5", "00:00:00.000000005"),
            golden("1 1 0", "00:00:01"),
            golden("max", "23:59:59"),
            golden("max 1 max", "23:59:59.999999999"),
            golden("5 1 max", "00:00:05.999999999"),
            golden("3600 1 250000000", "01:00:00.250"),
        ],
    );
    let quarters = Clock::new(
        "times()",
        (Time(0), Time(DAY - 1)),
        Some((900 * NANOS, "15m")),
    );
    draws(
        &quarters,
        &[
            golden("", "00:00"),
            golden("1", "00:15"),
            golden("max", "23:45"),
        ],
    );
    let half_past = at(9 * 3_600 + 30 * 60 + 15, 500_000_000);
    let from = Clock::new("times()", (half_past, Time(DAY - 1)), None);
    draws(
        &from,
        &[
            golden("", "09:30:15.500"),
            golden("0 1 3", "09:30:15.500000003"),
            golden("0 1 max", "09:30:15.999999999"),
            golden("1", "09:30:16"),
            golden("max", "23:59:59"),
        ],
    );
    let to = Clock::new("times()", (Time(0), half_past), None);
    draws(
        &to,
        &[
            golden("", "00:00"),
            golden("max", "09:30:15"),
            golden("max 1 max", "09:30:15.500"),
        ],
    );
    assert_eq!(replayed(whole_day(), "").1, "0/86399 0/1");
    assert_eq!(replayed(&quarters, "").1, "0/95");
}

#[test]
fn a_time_is_written_as_iso_8601_writes_it() {
    assert_eq!(at(0, 0).to_string(), "00:00");
    assert_eq!(at(3_600 + 120, 0).to_string(), "01:02");
    assert_eq!(at(59, 0).to_string(), "00:00:59");
    assert_eq!(at(0, 250_000_000).to_string(), "00:00:00.250");
    assert_eq!(at(0, 250_000).to_string(), "00:00:00.000250");
    assert_eq!(at(0, 250).to_string(), "00:00:00.000000250");
    assert_eq!(Time(DAY - 1).to_string(), "23:59:59.999999999");
}

#[test]
fn a_time_s_plain_choices_are_its_second_and_its_fraction() {
    let clock = whole_day();
    assert_eq!(clock.plain_choices(&at(5, 0)), Some(vec![5, 0]));
    assert_eq!(clock.plain_choices(&at(5, 7)), Some(vec![5, 1, 7]));
    let from = Clock::new("times()", (at(10, 500), at(12, 0)), None);
    assert_eq!(from.plain_choices(&at(10, 499)), None);
    assert_eq!(from.plain_choices(&at(10, 500)), Some(vec![0, 0]));
    assert_eq!(from.plain_choices(&at(10, 501)), Some(vec![0, 1, 1]));
    assert_eq!(from.plain_choices(&at(12, 0)), Some(vec![2]));
    assert_eq!(from.plain_choices(&at(12, 1)), None);
    assert_eq!(from.plain_choices(&at(9, 0)), None);
    assert_eq!(replayed(&from, "2").1, "2/2");
    let quarters = Clock::new(
        "times()",
        (at(600, 0), Time(DAY - 1)),
        Some((900 * NANOS, "15m")),
    );
    assert_eq!(quarters.plain_choices(&at(1_800, 0)), Some(vec![1]));
    assert_eq!(quarters.plain_choices(&at(1_801, 0)), None);
    assert_eq!(quarters.plain_choices(&at(0, 0)), None);
    assert_eq!(replayed(&quarters, "").0, at(900, 0));
    assert_eq!(replayed(&quarters, &u64::MAX.to_string()).0, at(85_500, 0));
}

/// The message `build` is refused with.
fn refused(build: impl FnOnce() -> Clock) -> String {
    match caught(build) {
        Err(Outcome::Failed(failure)) => failure.message,
        _ => panic!("not refused"),
    }
}

#[test]
fn bounds_with_no_time_between_or_a_step_off_the_day_are_refused() {
    assert_eq!(
        refused(|| Clock::new("times()", (at(2, 0), at(1, 0)), None)),
        "proptastic: times() has no values, because 00:00:02 is after 00:00:01.\nSwap the bounds, \
         or drop one."
    );
    assert_eq!(
        refused(|| Clock::new("times()", (Time(0), Time(DAY - 1)), Some((7 * NANOS, "7s")))),
        "proptastic: times() takes a step that divides a day, so its grid is the same every day: \
         7s doesn't"
    );
    assert!(refused(|| Clock::new("t", (Time(0), Time(1)), Some((0, "0s")))).contains("0s"));
    assert_eq!(
        refused(|| Clock::new(
            "times()",
            (at(1, 0), at(899, 0)),
            Some((900 * NANOS, "15m"))
        )),
        "proptastic: times() has no values: no time between its bounds is a whole 15m from midnight"
    );
    let one = Clock::new(
        "times()",
        (at(900, 0), at(900, 0)),
        Some((900 * NANOS, "15m")),
    );
    assert_eq!(replayed(&one, "").0, at(900, 0));
    assert_eq!(divides_a_day("t", DAY, "1d"), DAY);
}

/// A time of one nanosecond's range draws no fraction choice.
#[test]
fn a_single_time_draws_no_fraction() {
    let one = Clock::new("times()", (at(3, 9), at(3, 9)), None);
    assert_eq!(replayed(&one, "").0, at(3, 9));
    assert_eq!(replayed(&one, "").1, "0/0");
    assert_eq!(one.plain_choices(&at(3, 9)), Some(vec![0]));
}

/// The domains catalogue's shares for `times()`.
#[test]
fn the_shares_are_the_catalogue_s() {
    let drawn = crate::domains::sampled(whole_day(), 0x5eed, 40_000);
    crate::domains::shares_held(
        &drawn,
        &[
            (&|time: &Time| time.0 == 0, 0.0),
            (&|time: &Time| time.0 % NANOS != 0, 11.6),
            (&|time: &Time| time.0 < DAY / 2, 44.6),
            (&|_: &Time| true, 43.8),
        ],
    );
}
