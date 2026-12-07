use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use super::*;
use crate::attempt::{Outcome, caught};
use crate::domains::{replayed, sampled, shares_held};
use crate::settings::Settings;
use crate::{any, for_all};

const MAX: &str = "18446744073709551615";

/// The instant `seconds` and `nanos` after 1970.
fn at(seconds: u64, nanos: u32) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::new(seconds, nanos)
}

/// `nanos` as this system's `SystemTime` holds them: Windows' counts 100 nanoseconds at a time.
#[cfg(windows)]
fn held(nanos: u32) -> u32 {
    nanos - nanos % 100
}

/// `nanos` as this system's `SystemTime` holds them, every one.
#[cfg(not(windows))]
fn held(nanos: u32) -> u32 {
    nanos
}

/// 2001-01-01T00:00:00Z.
const ANCHOR: u64 = 978_307_200;

fn times() -> Instants<SystemTime> {
    instants::<SystemTime>()
}

/// The message a domain built by `build` is refused with.
fn refused(build: impl FnOnce() -> Instants<SystemTime>) -> String {
    match caught(build) {
        Err(Outcome::Failed(failure)) => failure.message,
        _ => panic!("not refused"),
    }
}

/// What Java's `instants()` draws from each text's choices, printed by Java's edition: a date and
/// time in UTC, as `dateTimes()` draws one.
#[test]
fn an_instant_draws_from_its_choices_as_java_s_edition_does() {
    let goldens = [
        ("", "2001-01-01T00:00:00Z"),
        ("0 1 3600", "2001-01-02T01:00:00Z"),
        ("1 6 3 0", "2038-01-20T00:00:00Z"),
        ("0 2 7 1 900", "2000-12-31T00:00:07.000000900Z"),
        ("0 max", "1900-01-01T00:00:00Z"),
    ];
    for (choices, wanted) in goldens {
        let choices = choices.replace("max", MAX);
        let drawn = replayed(times(), &choices).0;
        assert_eq!(drawn.quoted(), wanted, "{choices}");
        assert_eq!(replayed(any::<SystemTime>(), &choices).0, drawn);
        let (day, nanos) = drawn.day_and_nanos();
        assert_eq!(SystemTime::of_day_and_nanos(day, nanos), drawn);
    }
    assert_eq!(replayed(times(), "").0, at(ANCHOR, 0));
}

/// Before 1970 an instant counts back from it, a day and a time on it as after.
#[test]
fn an_instant_before_1970_is_its_day_and_time_as_after() {
    let before = SystemTime::UNIX_EPOCH - Duration::new(1, 500_000_000);
    assert_eq!(before.day_and_nanos(), (-1, 86_398_500_000_000));
    assert_eq!(SystemTime::of_day_and_nanos(-1, 86_398_500_000_000), before);
    assert_eq!(before.quoted(), "1969-12-31T23:59:58.500Z");
    assert_eq!(at(1, 250_000).quoted(), "1970-01-01T00:00:01.000250Z");
    assert_eq!(at(0, 700).quoted(), "1970-01-01T00:00:00.000000700Z");
}

/// Java's shares for `instants()`, over 40,000 draws from `0x5eed`: before 1970 or from it, and a
/// whole second or a fraction. Not on Windows, whose `SystemTime` holds 100 nanoseconds at a time,
/// so a fraction under them is a whole second there, as Java's nanosecond `Instant` never is.
#[cfg(not(windows))]
#[test]
fn the_shares_are_the_catalogue_s() {
    let drawn = sampled(times(), 0x5eed, 40_000);
    let before = |at: &SystemTime| *at < SystemTime::UNIX_EPOCH;
    let whole = |at: &SystemTime| at.day_and_nanos().1 % 1_000_000_000 == 0;
    shares_held(
        &drawn,
        &[
            (&|at| before(at) && whole(at), 31.3),
            (&|at| before(at), 3.9),
            (&|at| whole(at), 57.4),
            (&|_| true, 7.4),
        ],
    );
}

/// A strict bound is a nanosecond in; the bounds' text and a refusal's are RFC 3339's in UTC.
#[test]
fn a_bound_is_quoted_in_utc_and_a_strict_one_is_a_nanosecond_in() {
    let after = times().greater_than(at(ANCHOR, 0));
    assert_eq!(replayed(after, "").0, at(ANCHOR, held(1)));
    let before = times().less_than(at(ANCHOR, 0)).at_least(at(ANCHOR - 1, 0));
    assert_eq!(
        replayed(before, "0 0 0 1 999999999").0,
        at(ANCHOR - 1, held(999_999_999))
    );
    assert_eq!(
        refused(|| times().at_least(at(ANCHOR, 0)).at_most(at(ANCHOR - 1, 0))),
        "proptastic: instants::<SystemTime>().at_least(2001-01-01T00:00:00Z)\
         .at_most(2000-12-31T23:59:59Z) has no values, because 2001-01-01T00:00 is after \
         2000-12-31T23:59:59.\nSwap the bounds, or drop one."
    );
    // Windows' last `SystemTime` of the day is 100 nanoseconds before midnight, and a strict
    // bound a nanosecond past it is still that day, so only a nanosecond system has none later.
    #[cfg(not(windows))]
    {
        let last = SystemTime::of_day_and_nanos(SystemTime::DAYS.1, DAY - 1);
        assert_eq!(
            refused(|| times().greater_than(last)),
            "proptastic: instants::<SystemTime>().greater_than(9999-12-31T23:59:59.999999999Z) has \
             no values, because none is later than 9999-12-31T23:59:59.999999999Z."
        );
    }
    let first = SystemTime::of_day_and_nanos(SystemTime::DAYS.0, 0);
    assert!(
        refused(|| times().less_than(first)).ends_with(
            "because none is sooner than \
         -9999-01-01T00:00:00Z."
        ) || cfg!(windows)
    );
    assert_eq!(replayed(times().at_most(first), "").0, first);
}

#[test]
fn an_instant_on_a_grid_is_a_whole_number_of_steps_from_midnight_utc() {
    let minutes = times()
        .every(Duration::from_secs(60))
        .at_least(at(ANCHOR + 30, 0));
    assert_eq!(replayed(&minutes, "").0, at(ANCHOR + 60, 0));
    assert_eq!(replayed(&minutes, "0 0 1").0, at(ANCHOR + 120, 0));
    assert_eq!(
        minutes.plain_choices(&at(ANCHOR + 120, 0)),
        Some(vec![0, 0, 1])
    );
}

/// What a property over `instants()` that fails where `fails` says reports, shrunk from `0x5eed`.
fn failure(id: &str, fails: fn(&SystemTime) -> bool) -> String {
    let dir = std::env::temp_dir().join(format!("proptastic-instants-{}-{id}", std::process::id()));
    let variables = HashMap::from([
        ("PROPTASTIC_DIR", dir.display().to_string()),
        ("PROPTASTIC_CORPUS", "off".to_string()),
        ("PROPTASTIC_REPLAY", "false".to_string()),
    ]);
    let settings = Settings::read(&|name| variables.get(name).cloned());
    let ended = for_all(times())
        .id(id)
        .seed(0x5eed)
        .tries(2_000)
        .run(settings, |instant: SystemTime| assert!(!fails(&instant)));
    let _ = std::fs::remove_dir_all(dir);
    ended.unwrap_err()
}

/// A failure shrinks toward 2001-01-01T00:00:00Z, shown in UTC and pinned as source that compiles
/// and makes it again, after 1970 or before.
#[test]
fn a_failure_shrinks_toward_2001_and_is_pinned_from_the_epoch() {
    let any_fails = failure("instants_any", |_| true);
    assert!(
        any_fails.contains("counterexample: 2001-01-01T00:00:00Z\n"),
        "{any_fails}"
    );
    assert!(
        any_fails.contains(
            "pin it: .example(SystemTime::UNIX_EPOCH + Duration::from_secs(978307200))\n"
        ),
        "{any_fails}"
    );
    assert_eq!(
        SystemTime::UNIX_EPOCH + Duration::from_secs(978307200),
        at(ANCHOR, 0)
    );
    let early = SystemTime::UNIX_EPOCH - Duration::new(5, 300);
    assert_eq!(
        times().source(&early).unwrap().flat(),
        "SystemTime::UNIX_EPOCH - Duration::new(5, 300)"
    );
    assert_eq!(
        times().shown(&early).flat(),
        "1969-12-31T23:59:54.999999700Z"
    );
}
