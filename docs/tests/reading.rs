//! Reading a failure: a pin that fails, and a type with no source form, pinned by its seed.

mod support;

use proptastic::{Domain, SourceForm, for_all, integers, lists};
use std::collections::BTreeSet;
use support::Failing;

fn sort_by_set(xs: &[i32]) -> Vec<i32> {
    xs.iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: a-pin-that-fails
#[test]
#[proptastic::property]
fn sort_by_set_keeps_size() {
    for_all(lists(integers::<i32>()))
        .example(vec![0, 0])
        .check(|xs| assert_eq!(sort_by_set(&xs).len(), xs.len()));
}
// end snippet

// snippet: a-basket-class
/// Its `SourceForm` writes nothing: proptastic can't write it as Rust.
#[derive(Debug)]
struct Basket {
    prices: Vec<u32>,
}

impl SourceForm for Basket {}

impl Basket {
    fn new(prices: Vec<u32>) -> Basket {
        Basket { prices }
    }

    fn total(&self) -> u32 {
        self.prices.iter().sum()
    }
}

#[ignore = "fails on purpose: the page shows its failure"]
#[test]
#[proptastic::property]
fn a_basket_costs_under_a_thousand() {
    let prices = integers::<u32>().at_least(0).at_most(500);
    for_all(lists(prices).map(Basket::new))
        .check(|basket| assert!(basket.total() < 1_000, "{}", basket.total()));
}
// end snippet

#[test]
fn the_failures_are_the_pages() {
    support::failures(
        "reading",
        &[
            Failing {
                name: "a-pin-that-fails",
                test: "sort_by_set_keeps_size",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "a-basket",
                test: "a_basket_costs_under_a_thousand",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}
