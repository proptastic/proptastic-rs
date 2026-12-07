use jiff::ToSpan;
use jiff::civil::date;

use super::*;
use crate::domains::Date as _;
use crate::domains::replayed;

/// A date's day counts from 1 January 1970, as jiff's own arithmetic does, and back, to the ends
/// of what the type holds.
#[test]
fn a_date_converts_to_its_day_and_back() {
    let epoch = date(1970, 1, 1);
    for day in [
        Date::MIN,
        date(1900, 3, 1),
        epoch,
        date(2000, 2, 29),
        Date::MAX,
    ] {
        let days = i64::from(epoch.until(day).unwrap().get_days());
        assert_eq!(day.epoch_day(), days, "{day}");
        assert_eq!(Date::of_epoch_day(days), day);
    }
    assert_eq!(Date::FIRST, Date::MIN.epoch_day());
    assert_eq!(Date::LAST, Date::MAX.epoch_day());
    assert_eq!(
        date(2001, 1, 1).checked_add(1.day()).unwrap().epoch_day(),
        11_324
    );
}

/// Monday is 0 and Sunday 6, as the calendar counts them.
#[test]
fn a_weekday_counts_from_monday() {
    assert_eq!(Date::monday_zero(Weekday::Monday), 0);
    assert_eq!(Date::monday_zero(Weekday::Sunday), 6);
}

/// What Java's signed `durations()` draws from each text's choices, printed by Java's edition: the
/// edge flag, an edge's place or the seconds, then whether there's a fraction, and its nanoseconds.
#[test]
fn a_signed_length_draws_from_its_choices_as_java_s_edition_does() {
    let max = u64::MAX;
    let goldens = [
        (String::new(), SignedDuration::ZERO),
        ("0 5".into(), SignedDuration::from_secs(3)),
        ("0 2".into(), SignedDuration::from_secs(-1)),
        ("0 3 1 7".into(), SignedDuration::new(2, 7)),
        ("0 4 1 7".into(), SignedDuration::new(-1, -999_999_993)),
        ("1 1".into(), SignedDuration::from_nanos(1)),
        ("1 2".into(), SignedDuration::from_nanos(-1)),
        ("1 11".into(), SignedDuration::from_hours(-25)),
        (
            format!("0 {max}"),
            SignedDuration::new(-6_342_969_599, -999_999_999),
        ),
        (
            format!("0 {} 1 5", max - 1),
            SignedDuration::new(-6_342_969_599, -999_999_994),
        ),
    ];
    for (choices, wanted) in goldens {
        assert_eq!(
            replayed(crate::durations::<SignedDuration>(), &choices).0,
            wanted,
            "{choices}"
        );
        assert_eq!(replayed(crate::any::<SignedDuration>(), &choices).0, wanted);
    }
}

/// A signed length's parts count toward negative infinity, and back, to the ends of the type.
#[test]
fn a_signed_length_s_parts_count_toward_negative_infinity() {
    let lengths = [
        SignedDuration::MIN,
        SignedDuration::new(-1, -5),
        SignedDuration::from_secs(-1),
        SignedDuration::ZERO,
        SignedDuration::new(1, 5),
        SignedDuration::MAX,
    ];
    for length in lengths {
        assert_eq!(SignedDuration::from_parts(length.parts()), length);
    }
    assert_eq!(
        SignedDuration::new(-1, -5).parts(),
        Parts::of(-2, 999_999_995)
    );
    assert_eq!(SignedDuration::from_secs(-1).parts(), Parts::of(-1, 0));
    assert_eq!(SignedDuration::MIN.parts(), SignedDuration::LEAST);
    assert_eq!(SignedDuration::MAX.parts(), SignedDuration::MOST);
}

/// Java's shares for its signed `durations()`, over 40,000 draws from `0x5eed`.
#[test]
fn the_signed_shares_are_the_catalogue_s() {
    let drawn = crate::domains::sampled(crate::durations::<SignedDuration>(), 0x5eed, 40_000);
    let days = |length: &SignedDuration| {
        [23, 24, 25]
            .iter()
            .any(|hours| length.as_secs().abs() == hours * 3_600)
            && length.subsec_nanos() == 0
    };
    crate::domains::shares_held(
        &drawn,
        &[
            (&|length| length.is_zero(), 7.0),
            (&days, 10.8),
            (&|length| length.as_secs().abs() < 60, 36.9),
            (&|length| length.is_negative(), 22.6),
            (&|_| true, 22.7),
        ],
    );
}

#[test]
fn a_signed_length_is_pinned_as_the_shortest_constructor_that_says_it() {
    let pinned = [
        (
            SignedDuration::from_secs(-5),
            "SignedDuration::from_secs(-5)",
        ),
        (
            SignedDuration::from_nanos(-1),
            "SignedDuration::from_nanos(-1)",
        ),
        (SignedDuration::new(5, 300), "SignedDuration::new(5, 300)"),
        (
            SignedDuration::new(-5, -300),
            "SignedDuration::new(-5, -300)",
        ),
    ];
    for (length, form) in pinned {
        assert_eq!(length.source_form().unwrap().flat(), form);
    }
    assert_eq!(SignedDuration::new(5, 300).shown().flat(), "5s 300ns");
}

/// An instant converts to its day and nanosecond in UTC and back, before 1970 as after, and is
/// drawn as `instants()` draws one, pinned as text that parses back to it.
#[test]
fn a_timestamp_is_its_day_and_time_in_utc() {
    let before: Timestamp = "1969-12-31T23:59:58.5Z".parse().unwrap();
    assert_eq!(before.day_and_nanos(), (-1, 86_398_500_000_000));
    assert_eq!(Timestamp::of_day_and_nanos(-1, 86_398_500_000_000), before);
    for choices in ["", "0 1 3600", "1 6 3 0"] {
        let drawn = replayed(crate::instants::<Timestamp>(), choices).0;
        let system = replayed(crate::instants::<std::time::SystemTime>(), choices).0;
        assert_eq!(drawn.day_and_nanos(), system.day_and_nanos());
        assert_eq!(replayed(crate::any::<Timestamp>(), choices).0, drawn);
    }
    let fraction = replayed(crate::instants::<Timestamp>(), "0 2 7 1 9").0;
    assert_eq!(fraction.to_string(), "2000-12-31T00:00:07.000000009Z");
    let first = Timestamp::of_day_and_nanos(Timestamp::DAYS.0, 0);
    let last = Timestamp::of_day_and_nanos(Timestamp::DAYS.1, 86_399_999_999_999);
    assert!(Timestamp::MIN < first && last < Timestamp::MAX);
    // The day before the first, and the one after the last, are only partly jiff's.
    let hours = SignedDuration::from_hours(23);
    assert!(first.checked_sub(hours).is_err() && last.checked_add(hours).is_err());
    let at: Timestamp = "2001-01-01T00:00:00Z".parse().unwrap();
    assert_eq!(
        at.source_form().unwrap().flat(),
        "\"2001-01-01T00:00:00Z\".parse::<Timestamp>().unwrap()"
    );
    assert_eq!(at.shown().flat(), "2001-01-01T00:00:00Z");
}
