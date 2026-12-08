use std::panic::catch_unwind;

use super::*;
use crate::domains::{replayed, sampled};
use crate::integers;

const FULL: u64 = u64::MAX;

fn big(text: &str) -> BigInt {
    text.parse().unwrap()
}

/// The panic's message when `make` panics.
fn refused<T>(make: impl FnOnce() -> T + std::panic::UnwindSafe) -> String {
    let payload = catch_unwind(make).err().unwrap();
    payload.downcast_ref::<String>().unwrap().clone()
}

#[test]
fn unbounded_it_draws_as_i128_does_choice_for_choice() {
    for seed in 0..40 {
        let wide: Vec<String> = sampled(big_integers(), seed, 20)
            .iter()
            .map(BigInt::to_string)
            .collect();
        let narrow: Vec<String> = sampled(integers::<i128>(), seed, 20)
            .iter()
            .map(i128::to_string)
            .collect();
        assert_eq!(wide, narrow, "seed {seed}");
    }
}

#[test]
fn choice_zero_is_zero_then_out_the_positive_first() {
    let drawn: Vec<BigInt> = (0..5)
        .map(|index| replayed(big_integers(), &format!("0/{FULL} {index}/{FULL}")).0)
        .collect();
    assert_eq!(drawn, [0, 1, -1, 2, -2].map(BigInt::from));
    let most = replayed(
        big_integers(),
        &format!("{FULL}/{FULL} {}/{FULL}", FULL - 2),
    );
    assert_eq!(most.0, BigInt::from(i128::MAX));
    let least = replayed(big_integers(), &format!("{FULL}/{FULL} {FULL}/{FULL}"));
    assert_eq!(least.0, BigInt::from(i128::MIN));
}

#[test]
fn a_range_takes_a_choice_for_each_64_bits_and_no_more() {
    assert_eq!(
        replayed(big_integers().at_least(0).at_most(9), "4/9"),
        (BigInt::from(4), "4/9".into())
    );
    // 2^200 is 256 in the first of four limbs, then 0s: each choice's bound is the bound's own
    // limb while every one before it is on the bound's, else any.
    let top = BigInt::from(1) << 200_u32;
    let huge = big_integers().at_least(0).at_most(top.clone());
    let index: BigInt = (0..4).fold(BigInt::from(0), |index, _| (index << 64_u32) + 9);
    assert_eq!(
        replayed(huge.clone(), "9 9 9 9"),
        (index, format!("9/256 9/{FULL} 9/{FULL} 9/{FULL}"))
    );
    assert_eq!(
        replayed(huge, "300 9 9 9"),
        (top, "256/256 0/0 0/0 0/0".into())
    );
}

#[test]
fn every_wide_example_of_the_contract_draws_its_value() {
    let examples = [
        ("0/18446744073709551615 0/18446744073709551615", "0", None),
        ("0/18446744073709551615 2/18446744073709551615", "-1", None),
        (
            "18446744073709551615/18446744073709551615 18446744073709551613/18446744073709551615",
            "170141183460469231731687303715884105727",
            None,
        ),
        (
            "18446744073709551615/18446744073709551615 18446744073709551615/18446744073709551615",
            "-170141183460469231731687303715884105728",
            None,
        ),
        (
            "1/18446744073709551615 0/18446744073709551615",
            "18446744073709551616",
            Some("340282366920938463463374607431768211455"),
        ),
        (
            "1/1 5/5",
            "18446744073709551621",
            Some("18446744073709551621"),
        ),
    ];
    for (text, value, at_most) in examples {
        let domain = match at_most {
            Some(most) => big_integers().at_least(0).at_most(big(most)),
            None => big_integers(),
        };
        assert_eq!(replayed(domain, text), (big(value), text.to_string()));
    }
}

#[test]
fn a_bound_past_i128_moves_the_other_end_a_range_s_width_beyond() {
    let width = BigInt::from(i128::MAX) - BigInt::from(i128::MIN);
    let low = BigInt::from(1) << 130_u32;
    let above = big_integers().at_least(low.clone());
    assert_eq!(replayed(above.clone(), "0 0").0, low);
    assert_eq!(replayed(above, &format!("{FULL} {FULL}")).0, &low + &width);
    let high = -(BigInt::from(1) << 130_u32);
    let below = big_integers().at_most(high.clone());
    assert_eq!(replayed(below.clone(), "0 0").0, high);
    assert_eq!(replayed(below, &format!("{FULL} {FULL}")).0, &high - &width);
    // Within i128's ends, the other end stays where it was.
    assert_eq!(
        replayed(big_integers().at_least(5), &format!("{FULL} {FULL}")).0,
        BigInt::from(i128::MAX)
    );
    assert_eq!(
        replayed(big_integers().at_most(-5), &format!("{FULL} {FULL}")).0,
        BigInt::from(i128::MIN)
    );
}

#[test]
fn a_range_without_zero_starts_at_the_end_nearest_it() {
    let above = big_integers().greater_than(9).at_most(12);
    let drawn: Vec<BigInt> = (0..4)
        .map(|index| replayed(above.clone(), &index.to_string()).0)
        .collect();
    assert_eq!(drawn, [10, 11, 12, 12].map(BigInt::from));
    let below = big_integers().at_least(-12).less_than(-9);
    let drawn: Vec<BigInt> = (0..3)
        .map(|index| replayed(below.clone(), &index.to_string()).0)
        .collect();
    assert_eq!(drawn, [-10, -11, -12].map(BigInt::from));
}

#[test]
fn a_range_wider_below_ends_below_and_one_wider_above_ends_above() {
    let below = big_integers().at_least(-6).at_most(2);
    let drawn: Vec<BigInt> = (0..=8)
        .map(|index| replayed(below.clone(), &index.to_string()).0)
        .collect();
    assert_eq!(drawn, [0, 1, -1, 2, -2, -3, -4, -5, -6].map(BigInt::from));
    let above = big_integers().at_least(-2).at_most(6);
    let drawn: Vec<BigInt> = (0..=8)
        .map(|index| replayed(above.clone(), &index.to_string()).0)
        .collect();
    assert_eq!(drawn, [0, 1, -1, 2, -2, 3, 4, 5, 6].map(BigInt::from));
}

#[test]
fn at_random_both_bounds_come_up_often() {
    let top = BigInt::from(1) << 100_u32;
    let domain = big_integers().at_least(-(&top)).at_most(top.clone() * 2);
    let draws = sampled(domain, 5, 3200);
    let lows = draws.iter().filter(|&n| *n == -(&top)).count();
    let highs = draws.iter().filter(|&n| *n == &top * 2).count();
    // Each about one try in 16.
    assert!((120..300).contains(&lows), "{lows}");
    assert!((120..300).contains(&highs), "{highs}");
    assert!(draws.iter().all(|n| *n >= -(&top) && *n <= &top * 2));
}

#[test]
fn an_empty_range_is_refused_in_the_person_s_words() {
    assert_eq!(
        refused(|| big_integers().at_least(5).at_most(4)),
        "proptastic: big_integers().at_least(5).at_most(4) has no values, because 5 is above \
         4.\nSwap the bounds, or drop one:\n  big_integers().at_least(4).at_most(5)"
    );
    assert_eq!(
        refused(|| big_integers().greater_than(4).less_than(5)),
        "proptastic: big_integers().greater_than(4).less_than(5) has no values, because 5 is \
         above 4.\nSwap the bounds, or drop one:\n  big_integers().at_least(4).at_most(5)"
    );
    let one = big_integers().at_least(7).at_most(7);
    assert_eq!(replayed(one, ""), (BigInt::from(7), "0/0".into()));
}

#[test]
fn a_bound_at_i128_s_end_keeps_the_range_at_that_end() {
    let least = BigInt::from(i128::MIN);
    let at_least_end = big_integers().at_most(least.clone());
    assert_eq!(replayed(at_least_end, "5 5"), (least, "0/0".into()));
    let most = BigInt::from(i128::MAX);
    let at_most_end = big_integers().at_least(most.clone());
    assert_eq!(replayed(at_most_end, "5 5"), (most, "0/0".into()));
}

#[test]
fn at_random_a_range_as_wide_each_side_of_zero_reaches_both_ends() {
    let domain = big_integers().at_least(-100).at_most(100);
    let draws = sampled(domain, 9, 3200);
    let lows = draws.iter().filter(|&n| *n == BigInt::from(-100)).count();
    let highs = draws.iter().filter(|&n| *n == BigInt::from(100)).count();
    assert!((120..300).contains(&lows), "{lows}");
    assert!((120..300).contains(&highs), "{highs}");
}

/// Decision 149: every width within its bounds, as many limbs as its bound, none an end; each the
/// index its number always takes.
#[test]
fn its_widths_are_those_within_its_bounds() {
    let drawn = |domain: &BigIntegers| -> Vec<BigInt> {
        let count = limbs(&domain.span).len();
        domain
            .widths(count)
            .iter()
            .map(|limbs| domain.at(index_of(limbs)))
            .collect()
    };
    let all = drawn(&big_integers());
    assert_eq!(all.len(), 24);
    assert_eq!(all[..2], [big("127"), big("128")]);
    assert_eq!(all[23], big("-9007199254740993"));
    let small = big_integers().at_least(0).at_most(300);
    assert_eq!(
        drawn(&small),
        [big("127"), big("128"), big("255"), big("256")]
    );
    let ends = big_integers().at_least(-128).at_most(127);
    assert_eq!(drawn(&ends), Vec::<BigInt>::new());
    let above = big_integers().at_least(-129).at_most(128);
    assert_eq!(drawn(&above), [big("127"), big("-128")]);
}

/// At random, one try in 16 is a width, so 2^53 + 1, which nothing else draws, comes up.
#[test]
fn at_random_a_width_comes_up() {
    let drawn = sampled(big_integers(), 0x5eed, 16_000);
    let past = drawn
        .iter()
        .filter(|value| **value == big("9007199254740993"))
        .count();
    assert!((20..70).contains(&past), "{past}");
}

/// Each number in range has the index `at` draws it from, the origin's 0 and the far end's the
/// span; one outside has none.
#[test]
fn each_number_s_index_draws_it_and_one_outside_has_none() {
    for (low, high) in [(-5, 3), (-2, 6), (10, 13), (-13, -10)] {
        let domain = big_integers().at_least(low).at_most(high);
        let mut indices = Vec::new();
        for number in -20..=20 {
            let index = domain.index_of(&BigInt::from(number));
            assert_eq!(index.is_some(), (low..=high).contains(&number), "{number}");
            if let Some(index) = index {
                assert_eq!(domain.at(index.clone()), BigInt::from(number));
                indices.push(index);
            }
        }
        indices.sort();
        let all: Vec<BigUint> = (0..indices.len() as u32).map(BigUint::from).collect();
        assert_eq!(indices, all, "{low}..={high}");
        assert_eq!(indices.last(), Some(&domain.span));
    }
}
