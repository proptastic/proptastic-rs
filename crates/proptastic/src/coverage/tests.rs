use super::*;
use crate::source::SplitMix64;

/// How many runs each simulation makes, a seed each: enough to see a rate of 1 in 20.
const RUNS: u64 = 400;

/// The tries a property asks for unless it says.
const TRIES: u64 = 100;

/// The labels `required` asks for, each with its count.
fn labels(required: &[(&str, f64)], counts: &[(&str, u64)]) -> Labels {
    let mut labels = Labels::default();
    labels.required = required
        .iter()
        .map(|(label, percent)| ((*label).to_string(), *percent))
        .collect();
    for (label, count) in counts {
        labels.add(vec![((*label).to_string(), false)]);
        for _ in 0..*count {
            labels.add(vec![((*label).to_string(), true)]);
        }
    }
    labels
}

#[test]
fn the_threshold_is_nine_tenths_of_the_share_asked() {
    assert_eq!(TOLERANCE, 0.9);
    assert_eq!(MORE, 64);
    assert_eq!(LOOKS, 7);
}

/// The chance of `held` or fewer, or of `held` or more, in `tries` at `share`, summed exactly.
fn tail(held: u64, tries: u64, share: f64, lower: bool) -> f64 {
    let ln_factorial = |n: u64| (2..=n).map(|k| (k as f64).ln()).sum::<f64>();
    let counts: Vec<u64> = if lower {
        (0..=held).collect()
    } else {
        (held..=tries).collect()
    };
    counts
        .into_iter()
        .map(|count| {
            (ln_factorial(tries) - ln_factorial(count) - ln_factorial(tries - count)
                + count as f64 * share.ln()
                + (tries - count) as f64 * (-share).ln_1p())
            .exp()
        })
        .sum()
}

#[test]
fn the_chance_is_never_below_the_exact_tail() {
    let threshold = 0.09;
    for tries in [10, 100, 1_000] {
        for held in (0..=tries).step_by((tries / 50).max(1) as usize) {
            let bound = chance(held, tries, threshold);
            let lower = (held as f64) < threshold * tries as f64;
            let exact = tail(held, tries, threshold, lower);
            assert!(bound >= exact * (1.0 - 1e-9), "{held} of {tries}");
        }
    }
}

#[test]
fn none_held_in_a_hundred_is_the_chance_none_would() {
    // At none held the bound is exact: 0.91^100.
    assert!((chance(0, 100, 0.09) - 0.91_f64.powi(100)).abs() < 1e-15);
    assert_eq!(chance(9, 100, 0.09), 1.0);
    assert!(chance(100, 100, 0.09) < 1e-100);
    assert_eq!(divergence(0.5, 0.5), 0.0);
    assert!((divergence(1.0, 0.5) - 2.0_f64.ln()).abs() < 1e-15);
    assert_eq!(part(0.0, 0.3), 0.0);
}

#[test]
fn a_share_far_above_is_enough_at_once() {
    assert_eq!(standing(50, 100, 0.10, 1e-9), Standing::Enough);
    assert_eq!(standing(9, 100, 0.10, 0.05), Standing::Unsure);
    // A count on the threshold, 9 of 20 for half, is enough once a call can be made at all.
    assert_eq!(standing(9, 20, 0.5, 7.0), Standing::Enough);
}

#[test]
fn none_held_in_a_hundred_is_too_rare_only_at_a_looser_certainty() {
    assert_eq!(standing(0, 100, 0.10, 1e-9), Standing::Unsure);
    assert_eq!(standing(0, 100, 0.10, 1e-3), Standing::TooRare);
    assert_eq!(standing(0, 400, 0.10, 1e-9), Standing::TooRare);
}

#[test]
fn a_call_is_made_at_the_level_and_not_above_it() {
    // 0.91^100 is the chance at none of a hundred: a call needs it at most certainty / 7.
    let at = 0.91_f64.powi(100) * 7.0;
    assert_eq!(standing(0, 100, 0.10, at * 1.000_001), Standing::TooRare);
    assert_eq!(standing(0, 100, 0.10, at * 0.999_999), Standing::Unsure);
    // At the level exactly, the call is made.
    let chance = chance(0, 100, TOLERANCE * 0.10);
    let certainty = chance * f64::from(LOOKS);
    assert_eq!(certainty / f64::from(LOOKS), chance);
    assert_eq!(standing(0, 100, 0.10, certainty), Standing::TooRare);
}

/// How many runs ended each way.
#[derive(Debug, Default)]
struct Outcomes {
    enough: u64,
    too_rare: u64,
    incomplete: u64,
}

/// `RUNS` runs of a label held with chance `share`, `asked` for, judged as a run judges: after
/// `TRIES` tries, then each doubling up to `MORE` times.
fn simulate(share: f64, asked: f64, certainty: f64) -> Outcomes {
    let mut outcomes = Outcomes::default();
    for seed in 0..RUNS {
        let mut random = SplitMix64(seed);
        let mut judge = Judge::new(certainty, false);
        let (mut held, mut tried) = (0, 0);
        let mut limit = TRIES;
        loop {
            while tried < limit {
                let drawn = (random.next() >> 11) as f64 / (1_u64 << 53) as f64;
                held += u64::from(drawn < share);
                tried += 1;
            }
            let verdict = judge.look(
                &labels(&[("label", asked * 100.0)], &[("label", held)]),
                tried,
            );
            if !verdict.too_rare.is_empty() {
                outcomes.too_rare += 1;
                break;
            }
            if verdict.unsure.is_empty() {
                outcomes.enough += 1;
                break;
            }
            if limit == TRIES * u64::from(MORE) {
                outcomes.incomplete += 1;
                break;
            }
            limit *= 2;
        }
    }
    outcomes
}

#[test]
fn a_share_at_the_threshold_is_never_called_too_rare_and_ends_incomplete() {
    let outcomes = simulate(0.09, 0.10, 1e-9);
    assert_eq!(outcomes.too_rare, 0);
    assert_eq!(outcomes.incomplete, RUNS);
}

#[test]
fn wrong_calls_stay_under_the_certainty_asked() {
    assert!(simulate(0.09, 0.10, 0.05).too_rare <= RUNS / 20);
    assert!(simulate(0.089, 0.10, 0.05).enough <= RUNS / 20);
}

#[test]
fn a_clear_shortfall_always_fails_and_a_share_clearly_met_always_passes() {
    assert_eq!(simulate(0.05, 0.10, 1e-9).too_rare, RUNS);
    assert_eq!(simulate(0.20, 0.10, 1e-9).enough, RUNS);
}

#[test]
fn a_label_called_enough_stays_so() {
    let mut judge = Judge::new(1e-9, false);
    let verdict = judge.look(&labels(&[("half", 10.0)], &[("half", 50)]), 100);
    assert_eq!(verdict, Verdict::default());
    // Fewer now than would be enough, but it was called.
    let verdict = judge.look(&labels(&[("half", 10.0)], &[("half", 0)]), 1_000);
    assert_eq!(verdict, Verdict::default());
}

#[test]
fn no_tries_tell_nothing() {
    let mut judge = Judge::new(1e-9, false);
    let verdict = judge.look(&labels(&[("any", 10.0)], &[]), 0);
    assert_eq!(verdict, Verdict::default());
    assert!(judge.enough.is_empty());
    let verdict = judge.look(&labels(&[("any", 10.0)], &[("any", 0)]), 400);
    assert_eq!(verdict.too_rare, ["any"]);
}

#[test]
fn each_label_is_judged_on_its_own_count() {
    let mut judge = Judge::new(1e-9, false);
    let asked = [("rare", 10.0), ("unsure", 10.0), ("common", 10.0)];
    let counts = [("rare", 0), ("unsure", 36), ("common", 200)];
    let verdict = judge.look(&labels(&asked, &counts), 400);
    assert_eq!(verdict.too_rare, ["rare"]);
    let unsure: Vec<&str> = verdict.unsure.iter().map(|u| u.label.as_str()).collect();
    assert_eq!(unsure, ["unsure"]);
    assert_eq!(judge.enough, ["common"]);
}

#[test]
fn an_unsure_label_leans_the_way_its_share_is_and_says_how_sure() {
    let short = unsure("short", 2, 100, 10.0);
    assert!(short.leans_short);
    assert_eq!((short.held, short.tries, short.asked), (2, 100, 10.0));
    assert!((short.chance - 7.0 * chance(2, 100, 0.09)).abs() < 1e-15);
    assert_eq!(short.leans(), Leans::TooRare);
    let over = unsure("over", 18, 100, 10.0);
    assert!(!over.leans_short);
    assert_eq!(over.leans(), Leans::Enough);
    let near = unsure("near", 9, 100, 10.0);
    assert!(!near.leans_short);
    assert_eq!(near.chance, 1.0);
    assert_eq!(near.leans(), Leans::Neither);
    // At exactly even odds it still leans.
    let even = Unsure {
        chance: 0.5,
        ..short.clone()
    };
    assert_eq!(even.leans(), Leans::TooRare);
    let past = Unsure {
        chance: 0.500_001,
        ..short
    };
    assert_eq!(past.leans(), Leans::Neither);
}

#[test]
fn a_label_s_count_is_told_with_its_share_and_what_was_asked() {
    assert_eq!(
        told("one in eleven", 581, 6_400, 10.0),
        "\"one in eleven\" in 581 of 6,400 tries (9.08%), needs 10%"
    );
    assert_eq!(
        told("rare", 1_234, 1_000_000, 2.5),
        "\"rare\" in 1,234 of 1,000,000 tries (0.123%), needs 2.5%"
    );
}

#[test]
fn an_incomplete_label_says_its_count_and_its_lean() {
    let neither = unsure("one in eleven", 581, 6_400, 10.0);
    let facts = incomplete(std::slice::from_ref(&neither), 1e-9);
    let said: Vec<(&str, &str)> = facts
        .iter()
        .map(|fact| (fact.key, fact.value.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            (
                "incomplete",
                "\"one in eleven\" in 581 of 6,400 tries (9.08%), needs 10%"
            ),
            (
                "leaning",
                "neither way yet; a call needs 1 in 1,000,000,000"
            ),
        ]
    );
    assert!(facts.iter().all(|fact| fact.note.is_empty()));
    let recorded = recorded(&[neither], 1e-9);
    assert_eq!(
        recorded,
        [Incomplete {
            label: "one in eleven".into(),
            held: 581,
            tries: 6_400,
            needs: 10.0,
            leans: Leans::Neither,
            chance: 1.0,
            certainty: 1e-9,
        }]
    );
}

#[test]
fn a_lean_says_how_often_it_could_be_wrong() {
    assert_eq!(
        leaning(Leans::TooRare, 1.0 / 2_150.0, 1e-9),
        "too rare, wrong at most 1 time in 2,100; a call needs 1 in 1,000,000,000"
    );
    assert_eq!(
        leaning(Leans::Enough, 0.003, 0.001),
        "enough, wrong at most 1 time in 330; a call needs 1 in 1,000"
    );
    assert_eq!(
        leaning(Leans::Neither, 0.9, 0.05),
        "neither way yet; a call needs 1 in 20"
    );
}
