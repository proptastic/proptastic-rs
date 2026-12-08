use std::collections::HashMap;
use std::str::FromStr;

use super::*;
use crate::attempt::{Outcome, caught};
use crate::domains::{replayed, sampled};
use crate::settings::Settings;
use crate::{any, for_all};

fn decimal(text: &str) -> Decimal {
    Decimal::from_str(text).unwrap()
}

/// What `domain` draws from `choices`, as its text, which shows its places.
fn drawn_from(domain: &Decimals, choices: &str) -> String {
    replayed(domain, choices).0.to_string()
}

/// What a property over `domain` that fails where `fails` says reports, shrunk from `0x5eed`.
fn failure(domain: impl Writes<Decimal>, id: &str, fails: fn(&Decimal) -> bool) -> String {
    let dir = std::env::temp_dir().join(format!("proptastic-decimals-{}-{id}", std::process::id()));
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
        .run(settings, |value: Decimal| {
            assert!(!fails(&value), "fails on {value}")
        });
    let _ = std::fs::remove_dir_all(dir);
    ended.unwrap_err()
}

/// The message a domain built by `build` is refused with.
fn refused(build: impl FnOnce() -> Decimals) -> String {
    match caught(build) {
        Err(Outcome::Failed(failure)) => failure.message,
        _ => panic!("not refused"),
    }
}

/// What Java's `DecimalDomain` draws from each text's choices, printed by Java's edition: the
/// edge flag, an edge's kind, the places, then the unscaled value's index.
#[test]
fn a_decimal_draws_from_its_choices_as_java_s_edition_does() {
    let goldens = [
        ("", "0"),
        ("0 2 1", "0.01"),
        ("0 2 2", "-0.01"),
        ("1 0 0 0", "0.0000000000"),
        ("1 1 1 3", "0.25"),
        ("1 2 1 3", "0.0000000002"),
        ("1 3 0 4", "-2.0"),
        ("0 10 18446744073709551615", "-922337203.6854775808"),
        ("0 0 18446744073709551614", "-9223372036854775807"),
    ];
    for (choices, wanted) in goldens {
        assert_eq!(drawn_from(&decimals(), choices), wanted, "{choices}");
    }
    let cents = decimals().places(2);
    for (choices, wanted) in [("1 1 2 5", "0.03"), ("1 0 1 1", "0.00"), ("0 5 7", "0.04")] {
        assert_eq!(drawn_from(&cents, choices), wanted, "{choices}");
    }
    let bounded = decimals()
        .at_least(Decimal::ZERO)
        .at_most(decimal("1000"))
        .places(2);
    let goldens = [
        ("", "0"),
        ("0 1 3", "0.3"),
        ("0 2 18446744073709551615", "1000.00"),
        ("1 1 0 7", "7.5"),
    ];
    for (choices, wanted) in goldens {
        assert_eq!(drawn_from(&bounded, choices), wanted, "{choices}");
    }
    assert_eq!(
        replayed(decimals(), "").1,
        "0/0 0/10 0/18446744073709551615"
    );
}

#[test]
fn places_bound_the_scale_and_the_bounds_hold() {
    let cents = decimals()
        .at_least(Decimal::ZERO)
        .at_most(decimal("1000"))
        .places(2);
    let amounts = sampled(cents, 0x5eed, 3_000);
    assert!(amounts.iter().all(|amount| amount.scale() <= 2));
    assert!(
        amounts
            .iter()
            .all(|amount| *amount >= Decimal::ZERO && *amount <= decimal("1000"))
    );
    assert!(amounts.iter().any(|amount| amount.scale() == 0));
    assert!(amounts.iter().any(|amount| amount.scale() == 2));
}

#[test]
fn exclusive_bounds_leave_their_value_out() {
    let between = || {
        decimals()
            .greater_than(Decimal::ZERO)
            .less_than(Decimal::ONE)
            .places(1)
    };
    let drawn = sampled(between(), 0x5eed, 1_000);
    assert!(
        drawn
            .iter()
            .all(|amount| *amount > Decimal::ZERO && *amount < Decimal::ONE)
    );
    assert!(failure(between(), "between", |_| true).contains("counterexample: 0.1\n"));
    let above = sampled(decimals().greater_than(decimal("0.05")).places(1), 1, 500);
    assert!(above.iter().all(|amount| *amount >= decimal("0.1")));
    let below = sampled(decimals().less_than(decimal("-0.05")).places(1), 1, 500);
    assert!(below.iter().all(|amount| *amount <= decimal("-0.1")));
    let at_most = sampled(decimals().at_most(decimal("0.15")).places(1), 1, 500);
    assert!(at_most.iter().all(|amount| *amount <= decimal("0.1")));
    assert!(at_most.contains(&decimal("0.1")));
    let at_least = sampled(decimals().at_least(decimal("-0.15")).places(1), 1, 500);
    assert!(at_least.iter().all(|amount| *amount >= decimal("-0.1")));
    assert!(at_least.contains(&decimal("-0.1")));
}

#[test]
fn a_failure_shrinks_to_fewer_places_then_toward_zero() {
    let any_fails = failure(decimals(), "any", |_| true);
    assert!(any_fails.contains("counterexample: 0\n"), "{any_fails}");
    assert!(any_fails.contains(".example(\"0\".parse::<Decimal>().unwrap())"));
    let more_than_two = failure(decimals().places(4), "places", |amount| amount.scale() > 2);
    assert!(
        more_than_two.contains("counterexample: 0.000\n"),
        "{more_than_two}"
    );
    let above = failure(decimals(), "above", |amount| *amount > decimal("2.5"));
    assert!(above.contains("counterexample: 3\n"), "{above}");
}

/// Ties, zero at the most places and one value at two scales: each made from what was drawn.
#[test]
fn the_edges_are_ties_zero_at_the_most_places_and_one_value_at_two_scales() {
    let amounts = sampled(decimals().places(2), 0x5eed, 5_000);
    assert!(
        amounts
            .iter()
            .any(|amount| amount.is_zero() && amount.scale() == 2)
    );
    let last_digit = |amount: &Decimal| amount.mantissa().rem_euclid(10);
    assert!(
        amounts
            .iter()
            .any(|amount| amount.scale() > 0 && last_digit(amount) == 5)
    );
    assert!(
        amounts
            .iter()
            .any(|amount| amount.scale() > 0 && !amount.is_zero() && last_digit(amount) == 0)
    );
    let domain = decimals().places(2);
    assert_eq!(domain.edge(0, decimal("7"), 0).to_string(), "0.00");
    assert_eq!(domain.edge(1, decimal("0.7"), 0).to_string(), "0.75");
    assert_eq!(domain.edge(2, decimal("7"), 0).to_string(), "0.07");
    assert_eq!(domain.edge(3, decimal("0.7"), 0).to_string(), "0.70");
    // At the most places already, a tie or another place is past them: the value drawn.
    assert_eq!(domain.edge(1, decimal("0.07"), 0).to_string(), "0.07");
    assert_eq!(domain.edge(3, decimal("0.07"), 0).to_string(), "0.07");
    // An unscaled value at its 64 bits' end has no room for another digit.
    let widest = Decimal::new(i64::MAX, 0);
    assert_eq!(domain.edge(3, widest, 0), widest);
    let bounded = decimals().at_most(decimal("1")).places(2);
    assert_eq!(bounded.edge(1, decimal("1"), 0).to_string(), "1");
}

/// Decision 158: a tie further along, its place a choice after the value, the nearest first; just
/// below a tie; a negative tie; and the digits a hundred times over at no places, each from `1.2`,
/// whose unscaled 12 is index 23.
#[test]
fn the_later_edges_are_ties_further_along_below_negative_and_a_hundred_times() {
    let four = decimals().places(4);
    let drawn = |choices: &str| drawn_from(&four, choices);
    assert_eq!(drawn("1 4 1 23 0"), "1.205");
    assert_eq!(drawn("1 4 1 23 1"), "1.2005");
    assert_eq!(
        replayed(four.clone(), "1 4 1 23 1").1,
        "1/1 4/7 1/4 23/18446744073709551615 1/1"
    );
    assert_eq!(drawn("1 5 1 23"), "1.2499");
    // Only a tie further along takes a place's choice.
    assert_eq!(
        replayed(four.clone(), "1 5 1 23 1").1,
        "1/1 5/7 1/4 23/18446744073709551615"
    );
    assert_eq!(drawn("1 6 1 23"), "-1.25");
    assert_eq!(drawn("1 7 1 23"), "1200");
    assert_eq!(drawn("1 7 0 1"), "100");
    // With no room past the value's own place but one, there's no place to choose: the value.
    let cents = decimals().places(2);
    assert_eq!(
        replayed(cents.clone(), "1 4 1 23 1").1,
        "1/1 4/7 1/2 23/18446744073709551615"
    );
    assert_eq!(drawn_from(&cents, "1 4 1 23"), "1.2");
    assert_eq!(drawn_from(&cents, "1 5 1 23"), "1.24");
    assert_eq!(drawn_from(&cents, "1 5 2 23"), "0.12");
    // At the most places but two, the place's choice is the one place there is.
    let three = decimals().places(3);
    assert_eq!(
        replayed(three.clone(), "1 4 1 23 5").1,
        "1/1 4/7 1/3 23/18446744073709551615 0/0"
    );
    assert_eq!(drawn_from(&three, "1 4 1 23"), "1.205");
    // Past 128 bits, the value drawn: the widest unscaled value, 28 places along.
    let most = decimals().places(28);
    let widest = format!("1 4 0 {}", u64::MAX - 2);
    assert_eq!(
        drawn_from(&most, &format!("{widest} 26")),
        "9223372036854775807"
    );
    let widest = format!("1 5 0 {}", u64::MAX - 2);
    assert_eq!(drawn_from(&most, &widest), "9223372036854775807");
    // Past the bounds, the value drawn.
    let positive = decimals().at_least(Decimal::ZERO).places(2);
    assert_eq!(drawn_from(&positive, "1 6 1 3"), "0.3");
    let small = decimals().at_most(decimal("10")).places(2);
    assert_eq!(drawn_from(&small, "1 7 1 23"), "1.2");
}

/// An edge drawn is ordered by the value it is, so a failure at one shrinks on from it.
#[test]
fn an_edge_says_the_choices_its_value_is_drawn_from_plainly() {
    let domain = decimals().places(2);
    assert_eq!(domain.plain_choices(&decimal("0.25")), Some(vec![0, 2, 49]));
    assert_eq!(domain.plain_choices(&decimal("0.250")), None);
    assert_eq!(
        decimals()
            .at_least(Decimal::ONE)
            .places(2)
            .plain_choices(&Decimal::ZERO),
        None
    );
    let fewest = decimals()
        .at_least(decimal("0.01"))
        .at_most(decimal("0.02"))
        .places(3);
    assert_eq!(fewest.plain_choices(&decimal("0.01")), Some(vec![0, 0, 0]));
    assert_eq!(fewest.plain_choices(&decimal("0")), None);
    assert_eq!(fewest.plain_choices(&decimal("0.015")), Some(vec![0, 1, 5]));
}

#[test]
fn bounds_past_64_bits_or_with_no_values_are_refused() {
    let past = refused(|| decimals().at_most(decimal("1e27")));
    assert!(past.contains("past 64 bits"), "{past}");
    assert!(past.contains("decimals().at_most(\"1000000000000000000000000000\""));
    let low = refused(|| decimals().at_least(decimal("-1e27")));
    assert!(low.contains("past 64 bits at 0 places"), "{low}");
    let none = refused(|| {
        decimals()
            .at_least(decimal("0.001"))
            .at_most(decimal("0.002"))
            .places(2)
    });
    assert!(
        none.contains("has no values with at most 2 places"),
        "{none}"
    );
    let too_many = refused(|| decimals().places(29));
    assert!(too_many.contains("at most 28"), "{too_many}");
    assert_eq!(decimals().places(28).places, 28);
}

/// The domains catalogue's shares for `decimals().places(2)`, as Java's edition measures them over
/// 40,000 draws from `0x5eed` (its `docs/src/data/drawing.json`): zero 12.0%, another whole number
/// 24.3%, a tie 6.0%, another of 1 place 23.1% and another of 2 places 34.6%, with decision 82's
/// four kinds of edge. With decision 158's eight, each kind is half as likely: zero 9.1%, another
/// whole number 26.0%, a tie 6.5%, another of 1 place 24.5% and another of 2 places 34.0%, which
/// Java's catalogue measures once its half lands. Rust's draws are held to them within a point, the
/// noise of 40,000 draws being under a quarter of one.
#[test]
fn the_shares_are_the_catalogue_s() {
    let drawn = sampled(decimals().places(2), 0x5eed, 40_000);
    let mut counts = [0_u32; 5];
    for amount in &drawn {
        let kind = if amount.is_zero() {
            0
        } else if amount.scale() == 0 {
            1
        } else if amount.mantissa().rem_euclid(10) == 5 || amount.mantissa().rem_euclid(10) == -5 {
            2
        } else if amount.scale() == 1 {
            3
        } else {
            4
        };
        counts[kind] += 1;
    }
    let java = [9.1, 26.0, 6.5, 24.5, 34.0];
    for (count, java) in counts.into_iter().zip(java) {
        let measured = 100.0 * f64::from(count) / drawn.len() as f64;
        assert!((measured - java).abs() < 1.0, "{measured} against {java}");
    }
}

#[test]
fn a_decimal_by_type_is_drawn_as_decimals_draws_it() {
    for choices in ["", "0 2 1", "1 3 0 4"] {
        assert_eq!(
            replayed(any::<Decimal>(), choices).0.to_string(),
            drawn_from(&decimals(), choices)
        );
    }
}

#[test]
fn a_decimal_is_shown_with_its_places_and_written_as_it_parsed() {
    let amount = decimal("1.50");
    assert_eq!(amount.shown().flat(), "1.50");
    assert_eq!(
        amount.source_form().unwrap().flat(),
        "\"1.50\".parse::<Decimal>().unwrap()"
    );
    assert_eq!(decimals().shown(&amount).flat(), "1.50");
    assert_eq!(
        decimals().source(&amount).unwrap().flat(),
        "\"1.50\".parse::<Decimal>().unwrap()"
    );
}

/// A bound with more places than are drawn rounds into the range; one with as many or fewer is
/// on the grid, in the range if it's inclusive.
#[test]
fn a_bound_is_rounded_into_the_range_at_each_number_of_places() {
    let ends = |domain: Decimals| {
        let drawn = sampled(domain, 0x5eed, 2_000);
        let least = drawn.iter().min().copied().unwrap();
        let most = drawn.iter().max().copied().unwrap();
        (least.to_string(), most.to_string())
    };
    let from = |text: &str| {
        decimals()
            .at_least(decimal(text))
            .at_most(decimal("2"))
            .places(1)
    };
    assert_eq!(ends(from("1.50")).0, "1.5");
    assert_eq!(ends(from("1.55")).0, "1.6");
    let above = decimals()
        .greater_than(decimal("1.50"))
        .at_most(decimal("2"))
        .places(1);
    assert_eq!(ends(above).0, "1.6");
    let to = |text: &str| {
        decimals()
            .at_least(decimal("1"))
            .at_most(decimal(text))
            .places(1)
    };
    assert_eq!(ends(to("1.50")).1, "1.5");
    assert_eq!(ends(to("1.55")).1, "1.5");
    let below = decimals()
        .at_least(decimal("1"))
        .less_than(decimal("1.50"))
        .places(1);
    assert_eq!(ends(below).1, "1.4");
    let whole = decimals()
        .greater_than(decimal("1"))
        .less_than(decimal("2"))
        .places(1);
    assert_eq!(ends(whole), ("1.1".to_string(), "1.9".to_string()));
    let one = decimals()
        .at_least(Decimal::ONE)
        .at_most(Decimal::ONE)
        .places(0);
    assert_eq!(replayed(&one, "0 0 7").0, Decimal::ONE);
}

#[test]
fn a_value_is_held_within_its_bounds_inclusive_or_not_and_its_places() {
    let closed = decimals()
        .at_least(decimal("1"))
        .at_most(decimal("2"))
        .places(2);
    assert_eq!(closed.held(decimal("1")), Some(1));
    assert_eq!(closed.held(decimal("2.00")), Some(200));
    assert_eq!(closed.held(decimal("0.99")), None);
    assert_eq!(closed.held(decimal("2.01")), None);
    assert_eq!(closed.held(decimal("1.001")), None);
    let open = decimals()
        .greater_than(decimal("1"))
        .less_than(decimal("2"))
        .places(2);
    assert_eq!(open.held(decimal("1")), None);
    assert_eq!(open.held(decimal("2")), None);
    assert_eq!(open.held(decimal("1.01")), Some(101));
    assert_eq!(decimals().held(Decimal::MAX), None);
}

#[test]
fn a_bound_past_what_128_bits_hold_at_the_most_places_is_refused_as_past_64() {
    let widest = refused(|| decimals().at_most(Decimal::MAX));
    assert!(widest.contains("past 64 bits at 0 places"), "{widest}");
    let narrowest = decimals()
        .places(0)
        .at_least(decimal("-9223372036854775808"));
    assert_eq!(
        replayed(&narrowest, "0 0 18446744073709551615")
            .0
            .to_string(),
        "-9223372036854775808"
    );
    assert_eq!(
        scaled(
            End {
                value: Decimal::MAX,
                inclusive: false
            },
            28,
            true
        ),
        i128::MAX
    );
    assert_eq!(
        scaled(
            End {
                value: Decimal::MIN,
                inclusive: false
            },
            28,
            false
        ),
        i128::MIN
    );
}
