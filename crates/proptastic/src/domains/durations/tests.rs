use std::collections::HashMap;

use super::sealed::Parted;
use super::*;
use crate::attempt::{Outcome, caught};
use crate::domains::{replayed, sampled};
use crate::settings::Settings;
use crate::{any, for_all};

const HOUR: u64 = 3_600;

/// How long a length is, whichever way.
fn magnitude(length: Parts) -> Parts {
    if length.seconds < 0 {
        length.negated()
    } else {
        length
    }
}

/// The longest an unbounded length is: 73,414 days, less a nanosecond.
const LONGEST_STD: Duration = Duration::new(73_414 * 86_400 - 1, 999_999_999);

fn lengths() -> Durations<Duration> {
    durations::<Duration>()
}

/// What a property over `domain` that fails where `fails` says reports, shrunk from `0x5eed`.
fn failure(domain: Durations<Duration>, id: &str, fails: fn(&Duration) -> bool) -> String {
    let dir =
        std::env::temp_dir().join(format!("proptastic-durations-{}-{id}", std::process::id()));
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
        .run(settings, |length: Duration| {
            assert!(!fails(&length), "fails on {length:?}")
        });
    let _ = std::fs::remove_dir_all(dir);
    ended.unwrap_err()
}

/// The message a domain built by `build` is refused with.
fn refused(build: impl FnOnce() -> Durations<Duration>) -> String {
    match caught(build) {
        Err(Outcome::Failed(failure)) => failure.message,
        _ => panic!("not refused"),
    }
}

/// What Java's `DurationDomain` bounded at zero, `durations().atLeast(Duration.ZERO)`, draws from
/// each text's choices, printed by Java's edition: the edge flag, an edge's place or the seconds,
/// then whether there's a fraction, and its nanoseconds.
#[test]
fn a_length_draws_from_its_choices_as_java_s_edition_does_from_zero_up() {
    let max = u64::MAX;
    let goldens = [
        ("", Duration::ZERO),
        ("0 5", Duration::from_secs(5)),
        ("0 5 1 7", Duration::new(5, 7)),
        ("1 0", Duration::ZERO),
        ("1 1", Duration::from_nanos(1)),
        ("1 2", Duration::from_secs(1)),
        ("1 3", Duration::from_secs(23 * HOUR)),
        ("1 4", Duration::from_secs(24 * HOUR)),
        ("1 5", Duration::from_secs(25 * HOUR)),
        (
            &format!("0 {max}"),
            Duration::from_secs(1_761_935 * HOUR + 3_599),
        ),
        (&format!("0 {max} 1 {max}"), LONGEST_STD),
        ("0 3 1 0", Duration::from_secs(3)),
    ];
    for (choices, wanted) in goldens {
        assert_eq!(replayed(lengths(), choices).0, wanted, "{choices}");
    }
    assert_eq!(replayed(lengths(), "").1, "0/0 0/6342969599 0/1");
    assert_eq!(replayed(lengths(), "1 3").1, "1/1 3/5");
}

#[test]
fn every_length_is_within_the_window_and_its_bounds() {
    let drawn = sampled(lengths(), 0x5eed, 3_000);
    assert!(drawn.iter().all(|length| *length <= LONGEST_STD));
    assert!(drawn.iter().any(|length| length.subsec_nanos() != 0));
    assert!(
        drawn
            .iter()
            .any(|length| *length > Duration::from_secs(30 * 86_400))
    );
    let bounded = lengths()
        .at_least(Duration::from_millis(1_500))
        .at_most(Duration::from_secs(2));
    let drawn = sampled(bounded, 0x5eed, 3_000);
    assert!(drawn.iter().all(|length| {
        *length >= Duration::from_millis(1_500) && *length <= Duration::from_secs(2)
    }));
    assert!(drawn.contains(&Duration::from_millis(1_500)));
    assert!(drawn.contains(&Duration::from_secs(2)));
    assert!(drawn.iter().any(|length| length.as_secs() == 1));
    let open = lengths()
        .greater_than(Duration::from_secs(1))
        .less_than(Duration::from_secs(2));
    let drawn = sampled(open, 0x5eed, 3_000);
    assert!(
        drawn
            .iter()
            .all(|length| length.as_secs() == 1 && length.subsec_nanos() > 0)
    );
    assert!(drawn.contains(&Duration::new(1, 1)));
    assert!(drawn.contains(&Duration::new(1, 999_999_999)));
}

/// A bound past the window is taken, as any the type allows is.
#[test]
fn a_bound_past_the_window_is_taken() {
    let past = Duration::from_secs(u64::MAX);
    let far = lengths()
        .at_most(past)
        .at_least(Duration::from_secs(u64::MAX - 1));
    let drawn = sampled(far, 1, 100);
    assert!(drawn.iter().all(|length| length.as_secs() >= u64::MAX - 1));
    assert!(drawn.contains(&past));
    let longest = lengths()
        .at_most(Duration::MAX)
        .greater_than(Duration::new(u64::MAX, 999_999_998));
    assert_eq!(replayed(longest, "").0, Duration::MAX);
}

#[test]
fn the_edges_are_the_ones_within_the_bounds_the_shortest_first() {
    let all = [0, 1, 1_000_000_000, 23 * HOUR, 24 * HOUR, 25 * HOUR].map(|nanos_or_hours| {
        match nanos_or_hours {
            0 => Duration::ZERO,
            1 => Duration::from_nanos(1),
            1_000_000_000 => Duration::from_secs(1),
            seconds => Duration::from_secs(seconds),
        }
    });
    let parts: Vec<Parts> = all.iter().map(|length| length.parts()).collect();
    assert_eq!(lengths().edges, parts);
    let day = lengths()
        .at_least(Duration::from_secs(HOUR))
        .at_most(Duration::from_secs(24 * HOUR));
    assert_eq!(day.edges, parts[3..5]);
    let none = lengths()
        .at_least(Duration::from_secs(2))
        .at_most(Duration::from_secs(3));
    assert!(none.edges.is_empty());
    assert_eq!(replayed(none, "").1, "0/1 0/1");
}

/// Signed lengths, as a feature's type will draw them: each edge either way, the shortest first.
#[test]
fn a_signed_length_s_edges_go_either_way_the_shortest_first() {
    let day = Parts::whole(DAY);
    let edges = Durations::<Duration>::between(String::new(), day.negated(), day).edges;
    let magnitudes: Vec<Parts> = edges.iter().map(|edge| magnitude(*edge)).collect();
    assert_eq!(edges.len(), 9);
    assert!(magnitudes.is_sorted());
    assert_eq!(edges[0], Parts::whole(0));
    assert!(edges.contains(&Parts::whole(-DAY)));
    assert!(edges.contains(&Parts::whole(1).negated()));
    let nanosecond_back = Parts {
        seconds: -1,
        nanos: NANOS - 1,
    };
    assert_eq!(
        edges[1..3],
        [
            Parts {
                seconds: 0,
                nanos: 1
            },
            nanosecond_back
        ]
    );
}

#[test]
fn a_length_s_parts_count_a_nanosecond_on_and_back() {
    let second = Parts::whole(1);
    assert_eq!(
        second.step(true),
        Parts {
            seconds: 1,
            nanos: 1
        }
    );
    assert_eq!(
        second.step(false),
        Parts {
            seconds: 0,
            nanos: NANOS - 1
        }
    );
    assert_eq!(second.step(false).step(true), second);
    assert_eq!(
        Parts {
            seconds: 0,
            nanos: 5
        }
        .step(false),
        Parts {
            seconds: 0,
            nanos: 4
        }
    );
    assert_eq!(
        Parts {
            seconds: 2,
            nanos: 5
        }
        .negated(),
        Parts {
            seconds: -3,
            nanos: NANOS - 5
        }
    );
    let back = Parts {
        seconds: 2,
        nanos: 5,
    };
    assert_eq!(back.negated().negated(), back);
    assert_eq!(second.negated(), Parts::whole(-1));
}

#[test]
fn a_failure_shrinks_toward_zero_or_the_bound_and_off_an_edge() {
    let any_fails = failure(lengths(), "any", |_| true);
    assert!(any_fails.contains("counterexample: PT0S\n"), "{any_fails}");
    assert!(
        any_fails.contains(".example(Duration::from_secs(0))"),
        "{any_fails}"
    );
    let long = failure(lengths(), "long", |length| {
        *length > Duration::from_secs(2 * HOUR)
    });
    assert!(long.contains("counterexample: PT2H1S\n"), "{long}");
    assert!(
        long.contains(".example(Duration::from_secs(7201))"),
        "{long}"
    );
    let at_least = lengths().at_least(Duration::from_millis(250));
    let bounded = failure(at_least, "bounded", |_| true);
    assert!(bounded.contains("counterexample: PT0.25S\n"), "{bounded}");
    assert!(
        bounded.contains(".example(Duration::from_nanos(250000000))"),
        "{bounded}"
    );
}

/// An edge drawn is ordered by the value it is, so a failure found at 23 hours can go on to 2
/// hours and a second, the true minimum.
#[test]
fn an_edge_says_the_choices_its_value_is_drawn_from_plainly() {
    assert_eq!(
        lengths().plain_choices(&Duration::from_secs(23 * HOUR)),
        Some(vec![0, 23 * HOUR, 0])
    );
    assert_eq!(
        lengths().plain_choices(&Duration::new(5, 7)),
        Some(vec![0, 5, 1, 7])
    );
    assert_eq!(
        lengths().plain_choices(&LONGEST_STD.saturating_add(Duration::from_nanos(1))),
        None
    );
    let narrow = lengths()
        .at_least(Duration::new(2, 5))
        .at_most(Duration::new(2, 5));
    assert_eq!(narrow.plain_choices(&Duration::new(2, 5)), Some(vec![0]));
    assert_eq!(replayed(&narrow, "").1, "0/0");
    assert_eq!(narrow.plain_choices(&Duration::new(2, 4)), None);
    let above = lengths()
        .at_least(Duration::new(2, 5))
        .at_most(Duration::from_secs(3));
    assert_eq!(above.plain_choices(&Duration::new(2, 4)), None);
    assert_eq!(above.plain_choices(&Duration::new(2, 5)), Some(vec![0, 0]));
    assert_eq!(
        above.plain_choices(&Duration::new(2, 6)),
        Some(vec![0, 1, 1])
    );
    assert_eq!(above.plain_choices(&Duration::new(3, 1)), None);
}

/// An edge drawn says to the source the choices that draw it plainly, so shrinking can leave it.
#[test]
fn an_edge_drawn_is_said_as_its_plain_choices() {
    let mut source = Source::replay(&proptastic_files::choices::Choices::parse("1 3").unwrap());
    assert_eq!(source.draw(lengths()), Duration::from_secs(23 * HOUR));
    let plain = proptastic_files::choices::Choices::from(source.drawn().plain.unwrap());
    assert_eq!(plain.text(), "0/0 82800/6342969599 0/1");
}

#[test]
fn bounds_with_nothing_between_them_are_refused() {
    let swapped = refused(|| {
        lengths()
            .at_least(Duration::from_secs(2))
            .at_most(Duration::from_secs(1))
    });
    assert_eq!(
        swapped,
        "proptastic: durations::<Duration>().at_least(2s).at_most(1s) has no values, because 2s is \
         after 1s.\nSwap the bounds, or drop one."
    );
    let shorter = refused(|| lengths().less_than(Duration::ZERO));
    assert_eq!(
        shorter,
        "proptastic: durations::<Duration>().less_than(0ns) has no values, because no length is \
         shorter than 0ns."
    );
    let longer = refused(|| lengths().greater_than(Duration::MAX));
    assert!(
        longer.contains("because no length is longer than"),
        "{longer}"
    );
    assert_eq!(
        lengths().less_than(Duration::from_nanos(1)).high,
        Parts::whole(0)
    );
}

/// The domains catalogue's shares. Java's edition measures `durations()`, which is signed, over
/// 40,000 draws from `0x5eed` (its `docs/src/data/drawing.json`): zero 7.0%, 23 hours, a day or 25
/// hours 10.8%, another under a minute 36.9%, and any other 45.3%, half negative. std's lengths
/// can't be negative, so the figures Rust is held to are Java's for the same range,
/// `durations().atLeast(Duration.ZERO)`, measured there over 40,000 draws from `0x5eed`: zero 9.2%,
/// 23 hours, a day or 25 hours 10.1%, another under a minute 32.0%, any other 48.8%. Within a point:
/// the noise of 40,000 draws is under a quarter of one.
#[test]
fn the_shares_are_java_s_for_lengths_from_zero_up() {
    let drawn = sampled(lengths(), 0x5eed, 40_000);
    let days = [23 * HOUR, 24 * HOUR, 25 * HOUR].map(Duration::from_secs);
    let mut counts = [0_u32; 4];
    for length in &drawn {
        let kind = if length.is_zero() {
            0
        } else if days.contains(length) {
            1
        } else if *length < Duration::from_secs(60) {
            2
        } else {
            3
        };
        counts[kind] += 1;
    }
    for (count, java) in counts.into_iter().zip([9.2, 10.1, 32.0, 48.8]) {
        let measured = 100.0 * f64::from(count) / drawn.len() as f64;
        assert!((measured - java).abs() < 1.0, "{measured} against {java}");
    }
}

#[test]
fn a_length_by_type_is_drawn_as_durations_draws_it() {
    for choices in ["", "0 5 1 7", "1 3"] {
        assert_eq!(
            replayed(any::<Duration>(), choices),
            replayed(lengths(), choices)
        );
    }
}

#[test]
fn a_length_is_written_as_the_shortest_constructor_that_says_it() {
    let forms = [
        (Duration::ZERO, "Duration::from_secs(0)"),
        (Duration::from_secs(82_800), "Duration::from_secs(82800)"),
        (Duration::from_nanos(1), "Duration::from_nanos(1)"),
        (Duration::new(5, 300), "Duration::new(5, 300)"),
    ];
    for (length, form) in forms {
        assert_eq!(length.source_form().unwrap().flat(), form);
        assert_eq!(lengths().source(&length).unwrap().flat(), form);
    }
    assert_eq!(Duration::new(5, 300).shown().flat(), "PT5.0000003S");
}

/// A length is shown as Java's `Duration` writes it (decision 117): its hours, minutes and
/// seconds there are, the fraction's trailing zeros left off, each part of a negative one
/// negative.
#[test]
fn a_length_is_shown_as_java_s_duration_writes_it() {
    let shown = [
        ((0, 0), "PT0S"),
        ((0, 1), "PT0.000000001S"),
        ((1, 0), "PT1S"),
        ((0, 500_000_000), "PT0.5S"),
        ((5, 300), "PT5.0000003S"),
        ((60, 0), "PT1M"),
        ((90, 0), "PT1M30S"),
        ((3_600, 0), "PT1H"),
        ((3_660, 0), "PT1H1M"),
        ((3_601, 0), "PT1H1S"),
        ((90_000, 0), "PT25H"),
        ((3_661, 250_000_000), "PT1H1M1.25S"),
        ((-1, 0), "PT-1S"),
        ((-90, 0), "PT-1M-30S"),
        ((-3_600, 0), "PT-1H"),
        ((-1, 500_000_000), "PT-0.5S"),
        ((-2, 500_000_000), "PT-1.5S"),
        ((-1, 999_999_999), "PT-0.000000001S"),
        ((-61, 500_000_000), "PT-1M-0.5S"),
        ((-3_601, 0), "PT-1H-1S"),
    ];
    for ((seconds, nanos), java) in shown {
        assert_eq!(Parts { seconds, nanos }.shown(), java, "{seconds} {nanos}");
    }
}
