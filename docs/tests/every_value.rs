//! Every value: `.exhaustively()` runs each of a small domain's values once, and a random pass
//! says when it could have.

mod support;

use proptastic::{Arbitrary, SourceForm, any, booleans, for_all, integers};
use support::{Failing, Passing};

#[derive(Debug, Clone, Copy, PartialEq, Arbitrary, SourceForm)]
enum Side {
    Buy,
    Sell,
}

/// The fee in cents: 1 a lot, waived for an urgent buy of up to 2 lots.
fn fee(side: Side, lots: u32, urgent: bool) -> u32 {
    if side == Side::Buy && urgent && lots < 2 {
        0
    } else {
        lots
    }
}

#[ignore = "the page shows what it prints"]
// snippet: exhaustively-fee
#[test]
#[proptastic::property]
fn a_fee_is_never_more_than_a_lot_each() {
    let lots = integers::<u32>().at_least(1).at_most(10);
    for_all((any::<Side>(), lots, booleans()))
        .exhaustively()
        .check(|(side, lots, rush)| assert!(fee(side, lots, rush) <= lots));
}
// end snippet

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: exhaustively-waived
#[test]
#[proptastic::property]
fn an_urgent_buy_of_up_to_two_lots_is_free() {
    for_all(integers::<u32>().at_least(1).at_most(10))
        .exhaustively()
        .check(|lots| assert!(lots > 2 || fee(Side::Buy, lots, true) == 0));
}
// end snippet

#[ignore = "the page shows what it prints"]
// snippet: exhaustively-hint
#[test]
#[proptastic::property]
fn a_fee_is_never_more_than_a_lot() {
    let lots = integers::<u32>().at_least(1).at_most(10);
    for_all((lots, booleans())).check(|(lots, rush)| {
        assert!(fee(Side::Sell, lots, rush) <= lots);
    });
}
// end snippet

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: exhaustively-too-many
#[test]
#[proptastic::property]
fn a_fee_is_never_more_than_a_lot_for_any_count() {
    for_all((integers::<u32>().at_least(1), booleans()))
        .exhaustively()
        .check(|(lots, rush)| assert!(fee(Side::Sell, lots, rush) <= lots));
}
// end snippet

#[test]
fn the_pages_runs_print_what_it_shows() {
    support::failures(
        "every-value",
        &[
            Failing {
                name: "waived",
                test: "an_urgent_buy_of_up_to_two_lots_is_free",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "too-many",
                test: "a_fee_is_never_more_than_a_lot_for_any_count",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
    support::passes(
        "every-value-passes",
        &[
            Passing {
                name: "fee",
                test: "a_fee_is_never_more_than_a_lot_each",
                seed: "0x5eed",
                under: &[],
            },
            Passing {
                name: "hint",
                test: "a_fee_is_never_more_than_a_lot",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}
