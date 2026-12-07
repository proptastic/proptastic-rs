use std::time::Duration;

use jiff::civil::Time;

use super::*;
use crate::any;
use crate::attempt::{Outcome, caught};
use crate::domains::replayed;

const MAX: &str = "18446744073709551615";

/// What each golden's choices draw from `domain`, `max` for the largest choice, as Java's edition
/// printed them from `LocalTime`s, which jiff reads, each after the edge's choice, 0, as every
/// domain here has an edge in range (decision 146).
fn draws(domain: &Times<Time>, goldens: &[(&str, &str)]) {
    for (choices, wanted) in goldens {
        let choices = format!("0 {}", choices.replace("max", MAX))
            .trim_end()
            .to_string();
        let wanted: Time = wanted.parse().unwrap();
        assert_eq!(replayed(domain, &choices).0, wanted, "{choices}");
    }
}

fn half_past_nine() -> Time {
    Time::constant(9, 30, 15, 500_000_000)
}

/// The message a domain built by `build` is refused with.
fn refused(build: impl FnOnce() -> Times<Time>) -> String {
    match caught(build) {
        Err(Outcome::Failed(failure)) => failure.message,
        _ => panic!("not refused"),
    }
}

/// What Java's `times()` draws from each text's choices, printed by Java's edition: the second,
/// then whether there's a fraction, and its nanoseconds; on a grid, the point.
#[test]
fn a_time_draws_from_its_choices_as_java_s_edition_does() {
    draws(
        &times(),
        &[
            ("", "00:00"),
            ("1", "00:00:01"),
            ("0 1 5", "00:00:00.000000005"),
            ("max", "23:59:59"),
            ("max 1 max", "23:59:59.999999999"),
            ("3600 1 250000000", "01:00:00.250"),
        ],
    );
    draws(
        &times().every(Duration::from_secs(15 * 60)),
        &[
            ("", "00:00"),
            ("1", "00:15"),
            ("2", "00:30"),
            ("max", "23:45"),
        ],
    );
    draws(
        &times().at_least(half_past_nine()),
        &[
            ("", "09:30:15.500"),
            ("0 1 3", "09:30:15.500000003"),
            ("1", "09:30:16"),
            ("max", "23:59:59"),
        ],
    );
    draws(
        &times().at_most(half_past_nine()),
        &[
            ("", "00:00"),
            ("max", "09:30:15"),
            ("max 1 max", "09:30:15.500"),
        ],
    );
}

/// A strict bound is a nanosecond in, and none is past either end of the day.
#[test]
fn a_strict_bound_is_a_nanosecond_in_and_none_is_past_the_day() {
    let after = times().greater_than(half_past_nine());
    assert_eq!(
        replayed(&after, "0").0,
        Time::constant(9, 30, 15, 500_000_001)
    );
    let before = times().less_than(half_past_nine());
    assert_eq!(
        replayed(&before, &format!("0 {MAX} 1 {MAX}")).0,
        Time::constant(9, 30, 15, 499_999_999)
    );
    assert_eq!(
        refused(|| times().greater_than(Time::MAX)),
        "proptastic: times::<Time>().greater_than(23:59:59.999999999) has no values, because no \
         time of day is later than 23:59:59.999999999."
    );
    assert_eq!(
        refused(|| times().less_than(Time::MIN)),
        "proptastic: times::<Time>().less_than(00:00:00) has no values, because no time of day is \
         sooner than 00:00:00."
    );
    assert_eq!(
        replayed(times().greater_than(Time::MIN), "0").0,
        Time::constant(0, 0, 0, 1)
    );
    assert_eq!(
        replayed(times().less_than(Time::MAX), &format!("0 {MAX} 1 {MAX}")).0,
        Time::constant(23, 59, 59, 999_999_998)
    );
}

/// A step that doesn't divide a day is refused, as a negative one is, saying how it was written.
#[test]
fn a_step_must_divide_a_day() {
    assert_eq!(
        refused(|| times().every(Duration::from_secs(7 * 60))),
        "proptastic: times::<Time>().every(420s) takes a step that divides a day, so its grid is \
         the same every day: 420s doesn't"
    );
    assert_eq!(
        refused(|| times().every(Duration::from_secs(u64::MAX))),
        format!(
            "proptastic: times::<Time>().every({0:?}) takes a step that divides a day, so its \
             grid is the same every day: {0:?} doesn't",
            Duration::from_secs(u64::MAX)
        )
    );
    let day = times::<Time>().every(Duration::from_secs(86_400));
    assert_eq!(replayed(&day, "").0, Time::MIN);
    let half_seconds = times::<Time>().every(Duration::from_millis(1_500));
    assert_eq!(
        replayed(&half_seconds, "0 1").0,
        Time::constant(0, 0, 1, 500_000_000)
    );
}

#[test]
fn a_time_by_type_is_drawn_as_times_draws_it_and_says_its_plain_choices() {
    for choices in ["", "0 5 1 7", "0 3600", "1 3"] {
        assert_eq!(
            replayed(any::<Time>(), choices),
            replayed(times::<Time>(), choices)
        );
    }
    let time = Time::constant(1, 0, 0, 250_000_000);
    assert_eq!(
        times::<Time>().plain_choices(&time),
        Some(vec![0, 3_600, 1, 250_000_000])
    );
}

/// Decision 146: the edges, the earliest first, each a choice after the edge's flag; drawn as the
/// clock draws them, so lowering the flag gives a plain time.
#[test]
fn the_edges_are_the_times_where_clocks_and_rounding_break() {
    let edges: Vec<String> = (0..12)
        .map(|index| {
            replayed(times::<Time>(), &format!("1 {index}"))
                .0
                .to_string()
        })
        .collect();
    assert_eq!(
        edges,
        [
            "00:00:00",
            "00:00:00.0000005",
            "00:00:00.0005",
            "00:59:59",
            "11:59:59",
            "12:00:00",
            "12:59:59",
            "13:00:00",
            "23:59:59",
            "23:59:59.9995",
            "23:59:59.9999995",
            "23:59:59.999999999",
        ]
    );
    assert_eq!(replayed(times::<Time>(), "1 11").1, "1/1 11/11");
    let noon = times::<Time>().plain_choices(&Time::constant(12, 0, 0, 0));
    assert_eq!(noon, Some(vec![0, 43_200, 0]));
    // An edge says the plain choices it's drawn from, so it shrinks on from them.
    let mut source = Source::replay(&proptastic_files::choices::Choices::parse("1 5").unwrap());
    source.draw(times::<Time>());
    let plain = source
        .drawn()
        .plain
        .map(proptastic_files::choices::Choices::from);
    assert_eq!(
        plain.map(|choices| choices.text().to_string()).as_deref(),
        Some("0/0 43200/86399 0/1")
    );
    let afternoon = times::<Time>().at_least(Time::constant(12, 0, 0, 0));
    assert_eq!(afternoon.plain_choices(&Time::constant(1, 0, 0, 0)), None);
}

/// A bound keeps the edges inside it and a grid those on it; with none, no flag is drawn.
#[test]
fn a_bound_or_a_grid_keeps_the_edges_on_it() {
    let afternoon = times::<Time>().at_least(Time::constant(12, 0, 0, 0));
    assert_eq!(replayed(&afternoon, "1 0").0, Time::constant(12, 0, 0, 0));
    assert_eq!(replayed(&afternoon, "1 99").1, "1/1 6/6");
    let hours = times::<Time>().every(Duration::from_secs(3_600));
    let on_the_hour: Vec<Time> = (0..3)
        .map(|index| replayed(&hours, &format!("1 {index}")).0)
        .collect();
    assert_eq!(
        on_the_hour,
        [
            Time::MIN,
            Time::constant(12, 0, 0, 0),
            Time::constant(13, 0, 0, 0)
        ]
    );
    let none = times::<Time>()
        .at_least(Time::constant(1, 0, 0, 0))
        .at_most(Time::constant(11, 0, 0, 0));
    assert_eq!(replayed(&none, "5").1, "5/36000 0/1");
    let quarter_past = times::<Time>().every(Duration::from_secs(15 * 60));
    assert_eq!(
        replayed(&quarter_past, "1 2").0,
        Time::constant(13, 0, 0, 0)
    );
}

/// At random, about one time in five is an edge.
#[test]
fn at_random_about_one_time_in_five_is_an_edge() {
    let drawn = crate::domains::sampled(times::<Time>(), 0x5eed, 10_000);
    let edges = drawn
        .iter()
        .filter(|time| EDGES.contains(&time_of(**time).0))
        .count();
    assert!((1_850..2_250).contains(&edges), "{edges}");
}

/// A time is pinned as source that compiles and makes it again, and shown as Java's `LocalTime`
/// writes it (decision 117).
#[test]
fn a_time_is_pinned_as_the_constant_that_makes_it() {
    let time = Time::constant(9, 30, 15, 500_000_000);
    assert_eq!(
        times::<Time>().source(&time).unwrap().flat(),
        "Time::constant(9, 30, 15, 500000000)"
    );
    assert_eq!(times::<Time>().shown(&time).flat(), "09:30:15.500");
}
