//! The seeds page: a seed written as a plain number, and the rerun line the CLI's runs print.

mod support;

use proptastic::{at_most, for_all, integers, lists};
use support::Failing;

#[ignore = "fails on purpose: its page shows the failure"]
#[test]
#[proptastic::property]
fn a_decimal_seed() {
    for_all(integers::<i32>()).check(|number| assert!(i64::from(number).abs() >= 0));
}

#[ignore = "fails on purpose: its page shows the failure"]
#[test]
#[proptastic::property]
fn a_basket_costs_under_a_thousand() {
    let prices = integers::<u32>().at_most(500);
    for_all(lists(prices).of_size(at_most(5))).check(|prices| {
        let total: u32 = prices.iter().sum();
        assert!(total < 1_000, "the basket costs {total}");
    });
}

#[test]
fn the_failures_are_the_seeds_pages() {
    support::failures(
        "seeds",
        &[
            Failing {
                name: "a-decimal-seed",
                test: "a_decimal_seed",
                seed: "0x5eed",
                under: &[("PROPTASTIC_SEED", "12345")],
            },
            // What the proptastic command sets on every run it starts.
            Failing {
                name: "rerun-with-the-cli",
                test: "a_basket_costs_under_a_thousand",
                seed: "0x5eed",
                under: &[("PROPTASTIC_COMMANDS", "proptastic")],
            },
        ],
    );
}
