use std::collections::{BTreeSet, HashMap, HashSet};

use jiff::civil::{Date, Weekday, date};

use super::*;
use crate::attempt::{Outcome, caught};
use crate::domains::{replayed, sampled};
use crate::settings::Settings;
use crate::{any, for_all};

const FAR: &str = "18446744073709551615";

/// What each golden's choices draw from `domain`, `max` for the largest choice, as Java's edition
/// printed them from `LocalDate`s.
fn draws(domain: &Dates<Date>, goldens: &[(&str, &str)]) {
    for (choices, wanted) in goldens {
        let choices = choices.replace("max", FAR);
        let drawn = replayed(domain, &choices).0;
        assert_eq!(drawn.to_string(), *wanted, "{choices}");
    }
}

fn all() -> Dates<Date> {
    dates::<Date>()
}

fn weekdays() -> Dates<Date> {
    all().excluding([Weekday::Saturday, Weekday::Sunday])
}

/// What a property over `domain` that fails where `fails` says reports, shrunk from `0x5eed`.
fn failure(domain: Dates<Date>, id: &str, fails: fn(&Date) -> bool) -> String {
    let dir = std::env::temp_dir().join(format!("proptastic-dates-{}-{id}", std::process::id()));
    let variables = HashMap::from([
        ("PROPTASTIC_DIR", dir.display().to_string()),
        ("PROPTASTIC_CORPUS", "off".to_string()),
        ("PROPTASTIC_REPLAY", "false".to_string()),
    ]);
    let settings = Settings::read(&|name| variables.get(name).cloned());
    let ended = for_all(domain)
        .id(id)
        .seed(0x5eed)
        .tries(2_000)
        .run(settings, |day: Date| {
            assert!(!fails(&day), "fails on {day}")
        });
    let _ = std::fs::remove_dir_all(dir);
    ended.unwrap_err()
}

/// The message a domain built by `build` is refused with.
fn refused(build: impl FnOnce() -> Dates<Date>) -> String {
    match caught(build) {
        Err(Outcome::Failed(failure)) => failure.message,
        _ => panic!("not refused"),
    }
}

/// What Java's `dates()` draws from each text's choices, printed by Java's edition: the edge flag,
/// then an edge's class and member, or the offset from the anchor.
#[test]
fn a_date_draws_from_its_choices_as_java_s_edition_does() {
    draws(
        &all(),
        &[
            ("", "2001-01-01"),
            ("0 1", "2001-01-02"),
            ("0 2", "2000-12-31"),
            ("0 max", "1900-01-01"),
            ("1 0 0", "2100-12-31"),
            ("1 1 2", "1996-02-29"),
            ("1 6 3", "2038-01-20"),
            ("0 73413", "1900-01-01"),
        ],
    );
    draws(
        &all().at_least(date(2026, 1, 1)).at_most(date(2026, 12, 31)),
        &[
            ("", "2026-01-01"),
            ("0 2", "2026-01-03"),
            ("1 0 1", "2026-12-31"),
        ],
    );
    draws(
        &all().at_most(date(1800, 1, 1)),
        &[
            ("", "1800-01-01"),
            ("0 1", "1799-12-31"),
            ("0 max", "1599-01-02"),
        ],
    );
    draws(
        &all().at_least(date(2200, 1, 1)),
        &[("", "2200-01-01"), ("0 2", "2200-01-03")],
    );
    draws(
        &all()
            .greater_than(date(2001, 1, 1))
            .less_than(date(2001, 2, 1)),
        &[
            ("", "2001-01-02"),
            ("0 1", "2001-01-03"),
            ("1 0 1", "2001-01-31"),
        ],
    );
}

/// The same for each refinement, printed by Java's edition: days of the week left out or kept, a
/// set of dates, a predicate, and one after another.
#[test]
fn a_refined_date_draws_from_its_choices_as_java_s_edition_does() {
    draws(
        &weekdays(),
        &[
            ("", "2001-01-01"),
            ("0 2", "2000-12-29"),
            ("1 7 0", "2000-02-29"),
            ("1 8 3", "1980-02-29"),
            ("1 9 1", "1996-02-29"),
            ("0 max", "1900-01-01"),
        ],
    );
    draws(
        &all().on([Weekday::Monday]),
        &[
            ("", "2001-01-01"),
            ("0 1", "2001-01-08"),
            ("0 2", "2000-12-25"),
            ("1 0 1", "1900-01-01"),
        ],
    );
    draws(
        &all().excluding(HashSet::from([date(2001, 1, 1), date(2000, 12, 31)])),
        &[
            ("", "2001-01-02"),
            ("0 2", "2000-12-30"),
            ("1 7 0", "2000-02-29"),
            ("1 8 0", "2001-01-02"),
        ],
    );
    draws(
        &all().excluding(|day: Date| day.day() == 1),
        &[
            ("", "2000-12-31"),
            ("0 1", "2001-01-02"),
            ("0 2", "2000-12-30"),
            ("1 7 0", "2000-02-29"),
        ],
    );
    draws(
        &weekdays().on([Weekday::Monday, Weekday::Friday]),
        &[
            ("", "2001-01-01"),
            ("0 1", "2001-01-05"),
            ("0 2", "2000-12-29"),
            ("0 3", "2001-01-08"),
        ],
    );
}

/// Each shape `.excluding(…)` takes days of the week in leaves out the same days.
#[test]
fn each_shape_of_weekdays_leaves_out_the_same_days() {
    let out = [Weekday::Saturday, Weekday::Sunday];
    let drawn = |domain: Dates<Date>| sampled(domain, 0x5eed, 300);
    let wanted = drawn(weekdays());
    assert!(
        wanted
            .iter()
            .all(|day| day.weekday().to_monday_zero_offset() < 5)
    );
    assert_eq!(drawn(all().excluding(out.as_slice())), wanted);
    assert_eq!(drawn(all().excluding(out.to_vec())), wanted);
    assert_eq!(drawn(all().excluding(HashSet::from(out))), wanted);
    let closure = all().excluding(move |day: Date| out.contains(&day.weekday()));
    assert_eq!(drawn(closure), wanted);
    let on = all().on(BTreeSet::from([0, 1, 2, 3, 4])
        .into_iter()
        .map(|offset| Weekday::from_monday_zero_offset(offset).unwrap()));
    assert_eq!(drawn(on), wanted);
}

/// A date left out is never drawn, and a failure shrinks to the allowed day nearest the anchor; one
/// only leap days cause, to the leap day nearest it.
#[test]
fn a_failure_shrinks_toward_the_anchor_among_the_allowed_days() {
    let mondays = all().excluding([date(2001, 1, 1)]).on([Weekday::Monday]);
    let any_fails = failure(mondays, "dates_any", |_| true);
    assert!(
        any_fails.contains("counterexample: 2000-12-25\n"),
        "{any_fails}"
    );
    assert!(
        any_fails.contains("pin it: .example(Date::constant(2000, 12, 25))\n"),
        "{any_fails}"
    );
    let leap = failure(all(), "dates_leap", |day| {
        day.month() == 2 && day.day() == 29
    });
    assert!(leap.contains("counterexample: 2000-02-29\n"), "{leap}");
    let late = failure(all(), "dates_late", |day| day.year() >= 2050);
    assert!(late.contains("counterexample: 2050-01-01\n"), "{late}");
}

/// A bound the type holds is taken, past the window either way; one past what it holds is refused.
#[test]
fn every_bound_the_type_holds_is_taken_and_none_past_it() {
    let earliest = replayed(all().at_most(Date::MIN), "").0;
    assert_eq!(earliest, Date::MIN);
    let latest = replayed(all().at_least(Date::MAX), "").0;
    assert_eq!(latest, Date::MAX);
    assert_eq!(
        replayed(all().at_least(Date::MAX.yesterday().unwrap()), "0 1").0,
        Date::MAX
    );
    assert_eq!(
        refused(|| all().greater_than(Date::MAX)),
        "proptastic: dates::<Date>().greater_than(9999-12-31) has no values, because no date is \
         later than 9999-12-31."
    );
    assert_eq!(
        refused(|| all().less_than(Date::MIN)),
        "proptastic: dates::<Date>().less_than(-009999-01-01) has no values, because no date is \
         sooner than -009999-01-01."
    );
    let first_two = all().less_than(Date::MIN.tomorrow().unwrap().tomorrow().unwrap());
    assert_eq!(
        replayed(first_two.at_least(Date::MIN), "").0,
        Date::MIN.tomorrow().unwrap()
    );
    let last_two = all().greater_than(Date::MAX.yesterday().unwrap().yesterday().unwrap());
    assert_eq!(replayed(last_two, "0 1").0, Date::MAX);
}

#[test]
fn bounds_with_no_day_between_or_a_refinement_too_wide_or_leaving_none_are_refused() {
    assert_eq!(
        refused(|| all().at_least(date(2001, 1, 2)).at_most(date(2001, 1, 1))),
        "proptastic: dates::<Date>().at_least(2001-01-02).at_most(2001-01-01) has no values, \
         because 2001-01-02 is after 2001-01-01.\nSwap the bounds, or drop one."
    );
    assert_eq!(
        refused(|| all().at_least(date(1700, 1, 1)).on([Weekday::Monday])),
        "proptastic: dates::<Date>().at_least(1700-01-01).on(…) lists the days it draws from, but \
         its range has more than 100,000: bound it within 100,000 days"
    );
    let saturday = || all().at_least(date(2001, 1, 6)).at_most(date(2001, 1, 6));
    assert_eq!(
        refused(|| saturday().excluding([Weekday::Saturday])),
        "proptastic: dates::<Date>().at_least(2001-01-06).at_most(2001-01-06).excluding(…) leaves \
         no day to draw between 2001-01-06 and 2001-01-06"
    );
    assert_eq!(
        replayed(saturday().on([Weekday::Saturday]), "").0,
        date(2001, 1, 6)
    );
}

#[test]
fn a_date_by_type_is_drawn_as_dates_draws_it() {
    for choices in ["", "0 5", "1 1 2", "1 6 3"] {
        assert_eq!(replayed(any::<Date>(), choices), replayed(all(), choices));
    }
}

/// A plain date says its offset from the anchor; one off the domain says none.
#[test]
fn a_date_s_plain_choices_are_its_offset_from_the_anchor() {
    assert_eq!(all().plain_choices(&date(2001, 1, 2)), Some(vec![0, 1]));
    assert_eq!(weekdays().plain_choices(&date(2001, 1, 6)), None);
}

/// A date is pinned as source that compiles and makes it again, and shown as ISO 8601 writes it.
#[test]
fn a_date_is_pinned_as_the_constant_that_makes_it() {
    let pinned = [
        (Date::constant(2000, 2, 29), "Date::constant(2000, 2, 29)"),
        (Date::constant(-44, 3, 15), "Date::constant(-44, 3, 15)"),
    ];
    for (day, form) in pinned {
        assert_eq!(all().source(&day).unwrap().flat(), form);
    }
    assert_eq!(all().shown(&date(2000, 2, 29)).flat(), "2000-02-29");
}
