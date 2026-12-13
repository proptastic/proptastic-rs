//! proptastic.io's first example: a bill split that loses a cent. The site pins its snippets and
//! what it prints, in a terminal's colours, from `docs/rust.json`, as proptastic's docs do.

use docs::bill::split;
use proptastic::{for_all, integers};

// snippet: bill-example
#[test]
fn a_bill_of_1000_splits_between_four() {
    let shares = split(1000, 4);

    assert_eq!(shares, [250, 250, 250, 250]);
}
// end snippet

#[ignore = "fails on purpose: the site shows its failure"]
// snippet: bill-property
#[test]
#[proptastic::property]
fn splitting_a_bill_keeps_every_cent() {
    // which inputs: any bill, between any 1 to 12 people
    let bills = integers::<u64>().at_most(100_000);
    let people = integers::<u32>().at_least(1).at_most(12);
    for_all((bills, people)).check(|(total_in_cents, people)| {
        // split it, then add up what everyone paid
        let shares = split(total_in_cents, people);
        let paid: u64 = shares.iter().sum();

        // the rule: together they paid the whole bill
        assert_eq!(paid, total_in_cents);
    });
}
// end snippet

/// The counterexample pinned, as the failure says to.
mod pinned {
    use super::*;

    #[ignore = "fails on purpose: its pin is the counterexample"]
    #[test]
    #[proptastic::property]
    fn splitting_a_bill_keeps_every_cent() {
        let bills = integers::<u64>().at_most(100_000);
        let people = integers::<u32>().at_least(1).at_most(12);
        // snippet: bill-pinned
        for_all((bills, people))
            .example((1_u64, 2_u32))
            .check(|(total_in_cents, people)| {
                let shares = split(total_in_cents, people);
                let paid: u64 = shares.iter().sum();

                assert_eq!(paid, total_in_cents);
            });
        // end snippet
    }
}

mod support;

/// A terminal's colours, as the site shows them.
const COLOURED: (&str, &str) = ("PROPTASTIC_COLOR", "always");

#[test]
fn the_failures_are_the_sites() {
    use support::Failing;
    support::failures(
        "bill",
        &[
            Failing {
                name: "failure",
                test: "splitting_a_bill_keeps_every_cent",
                seed: "0x3a9b3a170143cbac",
                under: &[COLOURED],
            },
            Failing {
                name: "pinned",
                test: "pinned::splitting_a_bill_keeps_every_cent",
                seed: "0x3a9b3a170143cbac",
                under: &[COLOURED],
            },
        ],
    );
}
