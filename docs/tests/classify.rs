//! Classify and require: how often each case came up, and a run failed, or told incomplete,
//! when a case that matters comes up too rarely.

mod support;

use proptastic::{Domain, classify, for_all, integers, lists, require};
use support::{Failing, Passing};

fn quantities() -> impl Domain<u32> {
    integers::<u32>().at_least(1).at_most(10_000)
}

fn total(basket: &[u32]) -> u32 {
    basket.iter().sum()
}

fn baskets() -> impl Domain<Vec<u32>> {
    lists(integers::<u32>().at_least(1).at_most(99))
}

// snippet: see-the-draws
#[test]
#[proptastic::property]
fn quantities_reach_both_ends() {
    for_all(quantities()).check(|quantity| {
        classify(quantity == 1, "the least");
        classify(quantity == 10_000, "the most");
        classify(quantity > 1 && quantity < 10_000, "between");
    });
}
// end snippet

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: require-full-baskets
#[test]
#[proptastic::property]
fn full_baskets_come_up() {
    let baskets = lists(integers::<u32>().at_least(1).at_most(99));
    for_all(baskets).check(|basket| {
        require(20, basket.len() >= 20, "twenty items or more");
        assert!(total(&basket) as usize >= basket.len());
    });
}
// end snippet

// snippet: require-longer-baskets
#[test]
#[proptastic::property]
fn full_baskets_come_up_when_baskets_are_longer() {
    let items = integers::<u32>().at_least(1).at_most(99);
    for_all(lists(items).average_size(20.0)).check(|basket| {
        require(10, basket.len() >= 20, "twenty items or more");
        assert!(total(&basket) as usize >= basket.len());
    });
}
// end snippet

#[ignore = "the page shows what it prints"]
// snippet: require-eighteen
#[test]
#[proptastic::property]
fn baskets_of_eighteen_come_up() {
    let baskets = lists(integers::<u32>().at_least(1).at_most(99));
    for_all(baskets).check(|basket| {
        require(10, basket.len() >= 18, "eighteen items or more");
        assert!(total(&basket) as usize >= basket.len());
    });
}
// end snippet

// snippet: require-an-example
#[test]
#[proptastic::property]
fn a_full_basket_is_checked_every_run() {
    for_all(baskets())
        .example(vec![99; 20])
        .check(|basket| assert!(total(&basket) as usize >= basket.len()));
}
// end snippet

#[test]
fn the_pages_runs_print_what_it_shows() {
    support::failures(
        "classify",
        &[Failing {
            name: "full-baskets",
            test: "full_baskets_come_up",
            seed: "0x5eed",
            under: &[],
        }],
    );
    support::passes(
        "classify-passes",
        &[Passing {
            name: "eighteen",
            test: "baskets_of_eighteen_come_up",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
