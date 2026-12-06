//! Targeted tries: `target` climbs toward the baskets that cost the most.

mod support;

use proptastic::{classify, for_all, integers, lists, target};
use support::Failing;

fn total(basket: &[u32]) -> u32 {
    basket.iter().sum()
}

/// Free delivery is a promise for baskets under 15,000 cents, said to hold for every basket.
fn delivered_free(basket: &[u32]) -> bool {
    total(basket) < 15_000
}

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: target-totals
#[test]
fn delivery_is_free_for_every_basket() {
    let baskets = lists(integers::<u32>().at_least(0).at_most(1_000));
    for_all(baskets).check(|basket| {
        target(total(&basket));
        classify(total(&basket) >= 10_000, "10,000 cents or more");
        assert!(delivered_free(&basket));
    });
}
// end snippet

#[test]
fn the_failure_is_the_pages() {
    support::failures(
        "targeted",
        &[Failing {
            name: "totals",
            test: "delivery_is_free_for_every_basket",
            seed: "0xf",
            // The climb is slower than the Java edition's, which fails in 100 tries from 0xf.
            under: &[("PROPTASTIC_TRIES", "400")],
        }],
    );
}
