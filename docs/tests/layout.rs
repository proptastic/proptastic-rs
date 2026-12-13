//! Failure output: a value too wide for its line, and a character shown by its escape.

mod support;

use proptastic::{Domain, at_least, for_all, integers, lists, strings};
use support::Failing;

fn total(prices: &[u32]) -> u32 {
    prices.iter().sum()
}

/// The character that turns the text after it right to left.
const RIGHT_TO_LEFT: char = '\u{202e}';

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: a-long-order
#[test]
#[proptastic::property]
fn a_long_order_stays_under_a_million() {
    for_all(lists(big_prices()).of_size(at_least(10))).check(|prices| {
        let total = total(&prices);
        assert!(total < 1_000_000, "{total}");
    });
}

fn big_prices() -> impl Domain<u32> {
    integers::<u32>().at_least(50_000).at_most(999_999)
}
// end snippet

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: a-name-shown-safely
#[test]
#[proptastic::property]
fn a_name_has_no_control_characters() {
    let names = strings().from(format!("ab{RIGHT_TO_LEFT}").as_str());
    for_all(names).check(|name| assert!(!name.contains(RIGHT_TO_LEFT)));
}
// end snippet

#[test]
fn the_failures_are_the_pages() {
    let failing = |name, test| Failing {
        name,
        test,
        seed: "0x5eed",
        under: &[],
    };
    support::failures(
        "layout",
        &[
            failing("a-long-order", "a_long_order_stays_under_a_million"),
            failing("a-name", "a_name_has_no_control_characters"),
        ],
    );
}
