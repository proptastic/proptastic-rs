use std::cell::Cell;

use super::*;
use crate::attempt::{Outcome, attempt};
use crate::domains::{replayed, sampled};
use crate::{booleans, integers, lists};

#[test]
fn map_passes_each_value_through_its_function() {
    let doubled = integers::<u32>().at_most(10).map(|n| n * 2);
    assert_eq!(replayed(doubled, "4"), (8, "4/10".into()));
}

#[test]
fn filter_draws_again_until_a_value_passes() {
    let odd = integers::<u32>().at_most(10).filter(|n| n % 2 == 1);
    assert_eq!(replayed(odd, "4 6 3"), (3, "4/10 6/10 3/10".into()));
}

#[test]
fn filter_discards_the_try_after_a_hundred_values() {
    let draws = Cell::new(0);
    let never = integers::<u8>().filter(|_| {
        draws.set(draws.get() + 1);
        false
    });
    let outcome = attempt(|| {
        Source::random(1).draw(&never);
    });
    assert_eq!(outcome, Outcome::Discarded);
    assert_eq!(draws.get(), 100);
    let last = Cell::new(0);
    let hundredth = integers::<u8>().filter(|_| {
        last.set(last.get() + 1);
        last.get() == 100
    });
    assert_eq!(
        attempt(|| {
            Source::random(2).draw(&hundredth);
        }),
        Outcome::Passed
    );
}

#[test]
fn flat_map_lets_one_value_decide_the_next_domain() {
    let sized = integers::<usize>()
        .at_most(5)
        .flat_map(|n| lists(booleans()).of_size(n));
    assert_eq!(
        replayed(&sized, "2 1 0"),
        (vec![true, false], "2/5 1/1 0/1".into())
    );
    let below = integers::<u8>().at_most(9).flat_map(|n| 0..=n);
    assert_eq!(replayed(below, "4 4").0, 4);
}

#[test]
fn edges_draw_the_domain_seven_picks_in_eight_then_a_value() {
    let years = integers::<i32>()
        .at_least(1)
        .at_most(3000)
        .edges([1900, 2000, 2100]);
    assert_eq!(replayed(&years, "6 4"), (5, "6/7 4/2999".into()));
    assert_eq!(replayed(&years, "7 2"), (2100, "7/7 2/2".into()));
    let drawn = sampled(&years, 9, 4000);
    let edges = drawn
        .iter()
        .filter(|year| [1900, 2000, 2100].contains(*year))
        .count();
    assert!((400..620).contains(&edges), "{edges}");
}

#[test]
fn edges_need_a_value() {
    let refused = std::panic::catch_unwind(|| booleans().edges([]))
        .err()
        .unwrap();
    let message = refused.downcast_ref::<&str>().unwrap();
    assert_eq!(*message, "proptastic: .edges(…) needs at least one value");
}

#[test]
fn a_named_domain_draws_in_order() {
    let pair = domain(|source| (source.draw(0..=9_u8), source.draw(10..=19_u8)));
    assert_eq!(replayed(pair, "3 4"), ((3, 14), "3/9 4/9".into()));
}

#[test]
fn a_combined_domain_draws_in_order_and_makes_one_value() {
    let sum = domain_of((0..=9_u8, 0..=9_u8), |(a, b)| a + b);
    assert_eq!(replayed(sum, "3 4"), (7, "3/9 4/9".into()));
    let one = domain_of(0..=9_u8, |n| n * 10);
    assert_eq!(replayed(one, "2").0, 20);
}

#[test]
fn both_forms_read_the_same_choices_the_same_way() {
    let named = domain(|source| {
        let digit = source.draw(0..=9_u8);
        let flag = source.draw(booleans());
        let list = source.draw(lists(0..=3_u8));
        (digit, flag, list)
    });
    let combined = domain_of((0..=9_u8, booleans(), lists(0..=3_u8)), |drawn| drawn);
    for seed in 0..100 {
        let mut source = Source::random(seed);
        let value = source.draw(&named);
        let mut again = Source::replay(&source.choices());
        assert_eq!(again.draw(&combined), value);
    }
}
