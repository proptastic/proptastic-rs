//! The shrinking page: a failure as found and shrunk, everyday characters first, and a failure
//! that doesn't come back.

mod support;

use std::cell::RefCell;
use std::collections::HashMap;

use proptastic::{at_most, for_all, integers, lists, strings};
use support::Failing;

fn total(prices: &[u32]) -> u32 {
    prices.iter().sum()
}

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: a-small-basket
#[test]
#[proptastic::property]
fn a_small_basket_costs_under_a_hundred() {
    let prices = integers::<u32>().at_most(1_000);
    for_all(lists(prices).of_size(at_most(5))).check(|prices| {
        let total = total(&prices);
        assert!(total < 100, "the basket costs {total}");
    });
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: a-short-name
#[test]
#[proptastic::property]
fn a_name_fits_the_field() {
    for_all(strings()).check(|name| {
        let length = name.chars().count();
        assert!(length <= 5, "{length} characters");
    });
}
// end snippet

/// A cache with a bug: a miss answers 0, and only then loads the price.
#[derive(Default)]
struct PriceCache {
    prices: HashMap<u32, u32>,
}

impl PriceCache {
    fn price(&mut self, sku: u32) -> u32 {
        let known = self.prices.get(&sku).copied();
        self.prices.insert(sku, list_price(sku));
        known.unwrap_or(0)
    }
}

fn list_price(sku: u32) -> u32 {
    100 + sku % 50
}

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: a-cache-property
#[test]
#[proptastic::property]
fn the_cache_answers_the_list_price() {
    // One cache for every try, kept between them.
    let cache = RefCell::new(PriceCache::default());
    for_all(integers::<u32>().at_least(1).at_most(1_000)).check(|sku| {
        assert_eq!(cache.borrow_mut().price(sku), list_price(sku));
    });
}
// end snippet

#[test]
fn the_failures_are_the_shrinking_pages() {
    support::failures(
        "shrinking",
        &[
            Failing {
                name: "as-found",
                test: "a_small_basket_costs_under_a_hundred",
                seed: "0x5eed",
                under: &[("PROPTASTIC_SHRINK", "false")],
            },
            Failing {
                name: "shrunk",
                test: "a_small_basket_costs_under_a_hundred",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "a-short-name",
                test: "a_name_fits_the_field",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "flaky",
                test: "the_cache_answers_the_list_price",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}
