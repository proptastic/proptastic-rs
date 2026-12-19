//! `.exhaustively()`, `target` and the explain phase, as a run takes them (decisions 47, 60 and 62).

use super::*;
use crate::{lists, require, target};

/// Any 64-bit number, one choice.
struct Numbers;

impl Domain<u64> for Numbers {
    fn draw(&self, source: &mut Source) -> u64 {
        source.choice(u64::MAX)
    }
}

#[test]
fn every_value_runs_once_simplest_first_after_the_corpus_entries() {
    let dir = scratch();
    keep(&dir, &digits_shape(), &["3/9"]);
    for seed in [1, 2] {
        let mut seen = Vec::new();
        let property = for_all(Digits).seed(seed).exhaustively();
        let ended = property.run(settings(&dir, &[]), |digit| seen.push(digit));
        assert_eq!(ended, Ok(()));
        // The seed draws nothing, and the value the entry ran isn't run again.
        assert_eq!(seen, [3, 0, 1, 2, 4, 5, 6, 7, 8, 9]);
    }
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.corpus), (10, 1));
    assert_eq!(passed.how_sure, None, "nothing was drawn at random");
}

#[test]
fn every_value_runs_whatever_the_tries_and_counts_what_it_discarded() {
    let dir = scratch();
    let mut seen = Vec::new();
    let property = for_all(Digits).tries(3).exhaustively();
    let ended = property.run(settings(&dir, &[("PROPTASTIC_TRIES", "0")]), |digit| {
        seen.push(digit);
        assume(digit % 3 != 0);
    });
    assert_eq!((seen.len(), ended), (10, Ok(())));
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.discarded), (6, 4));
}

#[test]
fn the_first_failing_value_fails_and_shrinks() {
    let dir = scratch();
    let property = for_all(Digits).exhaustively();
    let ended = property.run(settings(&dir, &[]), |digit| assert!(digit < 7, "big"));
    assert!(ended.unwrap_err().contains(" failed after 8 tries (seed "));
    let failed = failed(&dir);
    assert_eq!(failed.counterexample.text, "7");
    assert_eq!(failed.tries, Some(8));
}

#[test]
fn draws_with_too_many_values_are_refused() {
    let dir = scratch();
    let property = for_all(Numbers).exhaustively();
    let refused = property.run(settings(&dir, &[]), |_| ()).unwrap_err();
    assert_eq!(
        refused,
        "proptastic: draws_with_too_many_values_are_refused: .exhaustively() runs every value, \
         but its draws have more than 100,000: bound them, or draw them at random"
    );
}

#[test]
fn a_share_of_every_value_is_exact() {
    let dir = scratch();
    let property = for_all(Digits).exhaustively();
    let enough = property.run(settings(&dir, &[]), |digit| {
        require(10, digit == 0, "zero");
    });
    assert_eq!(enough, Ok(()));
    // 10 tries can't tell 10% from 20% when they're sampled; over every value, they can.
    let property = for_all(Digits).exhaustively();
    let rare = property.run(settings(&dir, &[]), |digit| {
        require(20, digit == 0, "zero");
    });
    assert!(
        rare.unwrap_err()
            .contains("too rare: \"zero\" in 1 of 10 tries (10%), needs 20%"),
    );
    let property = for_all(Digits).seed(1).tries(10);
    let sampled = property.run(settings(&dir, &[]), |digit| {
        require(20, digit == 0, "zero");
    });
    assert_eq!(sampled, Ok(()), "incomplete, not too rare");
}

#[test]
fn every_value_is_no_random_draw_for_the_health_checks() {
    let dir = scratch();
    let hundred = crate::integers::<u8>().at_most(99);
    let check = |n: u8| assume(n < 2);
    let every = for_all(&hundred).exhaustively();
    assert_eq!(every.run(settings(&dir, &[]), check), Ok(()));
    let random = for_all(&hundred).seed(1);
    let unhealthy = random.run(settings(&dir, &[]), check).unwrap_err();
    assert!(unhealthy.contains("failed a health check"), "{unhealthy}");
}

/// The lists of numbers a property seeded 9 checks in 40 tries, scoring each by its length when
/// `aim` says.
fn baskets(dir: &Path, aim: bool) -> Vec<Vec<u64>> {
    let mut seen = Vec::new();
    let property = for_all(lists(Numbers)).seed(9).tries(40);
    let ended = property.run(settings(dir, &[]), |basket| {
        if aim {
            target(basket.len());
        }
        seen.push(basket);
    });
    assert_eq!(ended, Ok(()));
    seen
}

#[test]
fn a_target_leaves_the_first_quarter_as_random_then_climbs() {
    let dir = scratch();
    let plain = baskets(&dir, false);
    assert_eq!(passed(&dir).targets, None);
    let scored = baskets(&dir, true);
    assert_eq!(scored[..10], plain[..10]);
    assert_ne!(scored[10], plain[10]);
    let longest = scored.iter().map(Vec::len).max().unwrap();
    let passed = passed(&dir);
    let targets = BTreeMap::from([(String::new(), longest as f64)]);
    assert_eq!(passed.targets, Some(targets));
    // Only the random tries count toward how sure a pass is.
    assert_eq!((passed.tries, passed.how_sure.unwrap().passed), (40, 10));
}

#[test]
fn a_discarded_try_neither_scores_nor_counts_as_targeted() {
    let dir = scratch();
    let property = for_all(Digits).seed(1).tries(40);
    let ended = property.run(settings(&dir, &[]), |digit| {
        target(digit);
        assume(digit < 5);
    });
    assert_eq!(ended, Ok(()));
    let passed = passed(&dir);
    assert_eq!(passed.targets, Some(BTreeMap::from([(String::new(), 4.0)])));
    // The first quarter, 10 random tries; the 30 counted after it targeted, the discarded ones
    // among them not counted.
    assert_eq!(passed.how_sure.unwrap().passed, 10);
}

#[test]
fn each_label_keeps_its_best_score() {
    let dir = scratch();
    let property = for_all(lists(Numbers)).seed(9).tries(20);
    let ended = property.run(settings(&dir, &[]), |basket| {
        target((basket.len(), "items"));
        target((-(basket.len() as f64), "few"));
    });
    assert_eq!(ended, Ok(()));
    let targets = passed(&dir).targets.unwrap();
    assert_eq!(targets["few"], 0.0);
    assert!(targets["items"] > 0.0, "{targets:?}");
}

/// How many of 40 seeds find a basket of 25,000 or more in 400 tries, scoring each try by its total
/// when `aim` says.
fn found(dir: &Path, aim: bool) -> usize {
    let off = [("PROPTASTIC_REPLAY", "false"), ("PROPTASTIC_CORPUS", "off")];
    (1..=40)
        .filter(|&seed| {
            let property = for_all(lists(0..=1_000_u64)).seed(seed).tries(400);
            let ended = property.run(settings(dir, &off), |basket| {
                let total: u64 = basket.iter().sum();
                if aim {
                    target(total);
                }
                assert!(total < 25_000, "too dear");
            });
            ended.is_err()
        })
        .count()
}

#[test]
fn targeted_tries_find_what_random_ones_miss() {
    let dir = scratch();
    assert_eq!(found(&dir, false), 0);
    let aimed = found(&dir, true);
    assert!(aimed >= 15, "{aimed}");
}

#[test]
fn a_failure_names_the_draws_that_fail_whatever_their_value() {
    let dir = scratch();
    let check = |(digit, _): (u64, u64)| assert!(digit < 3, "digit {digit}");
    let property = for_all((Digits, Digits)).seed(1);
    let said = property.run(settings(&dir, &[]), check).unwrap_err();
    assert!(
        said.contains("\n          fails for any: value 2 of 2\n"),
        "{said}"
    );
    assert_eq!(
        failed(&dir).fails_for_any,
        Some(vec!["value 2 of 2".to_string()])
    );
    for off in [("PROPTASTIC_REDRAWS", "0"), ("PROPTASTIC_SHRINK", "false")] {
        let property = for_all((Digits, Digits)).seed(1);
        let said = property.run(settings(&dir, &[off]), check).unwrap_err();
        assert!(!said.contains("fails for any"), "{said}");
        assert_eq!(failed(&dir).fails_for_any, Some(Vec::new()));
    }
}
