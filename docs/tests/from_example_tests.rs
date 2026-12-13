//! From example tests: a table of cases turned into a property, the cases kept as examples.

mod support;

use docs::money;
use proptastic::{for_all, integers};
use support::Failing;

// snippet: money-examples
#[test]
fn formats_a_price() {
    for (cents, shown) in [(150, "1.50"), (1_099, "10.99"), (99, "0.99")] {
        assert_eq!(money::format(cents), shown, "{cents} cents");
    }
}
// end snippet

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: money-property
#[test]
#[proptastic::property]
fn a_price_reads_back_as_its_cents() {
    for_all(integers::<u64>().at_least(0).at_most(1_000_000))
        .example(150)
        .example(1_099)
        .example(99)
        .check(|cents| assert_eq!(money::parse(&money::format(cents)), cents));
}
// end snippet

/// The cases shared by both kinds of test, against the fixed format.
mod shared {
    use super::*;
    use docs::money::fixed::format;

    // snippet: money-shared
    const AMOUNTS: [u64; 3] = [150, 1_099, 99];

    #[test]
    fn shows_two_decimals() {
        for cents in AMOUNTS {
            let shown = format(cents);
            let (_, decimals) = shown.split_once('.').unwrap();
            assert_eq!(decimals.len(), 2, "{shown}");
        }
    }

    #[test]
    #[proptastic::property]
    fn any_amount_reads_back() {
        for_all(integers::<u64>().at_least(0).at_most(1_000_000))
            .examples(AMOUNTS)
            .check(|cents| assert_eq!(money::parse(&format(cents)), cents));
    }
    // end snippet
}

#[test]
fn the_failure_is_the_pages() {
    support::failures(
        "from-example-tests",
        &[Failing {
            name: "money",
            test: "a_price_reads_back_as_its_cents",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
