// snippet: quickstart-test
use proptastic::{for_all, integers, lists};
use sort::sort;

#[test]
fn sorts_three_numbers() {
    assert_eq!(sort(&[3, 1, 2]), [1, 2, 3]);
}
// end snippet

#[ignore = "fails on purpose: the quickstart shows its failure"]
// snippet: quickstart-property
#[test]
fn sort_keeps_size() {
    let ints = lists(integers::<i32>());
    for_all(ints).check(|xs| assert_eq!(xs.len(), sort(&xs).len()));
}
// end snippet

/// Step 4: the counterexample pinned.
mod pinned {
    use super::*;

    #[ignore = "fails on purpose: the quickstart shows its failure"]
    // snippet: quickstart-pinned
    #[test]
    fn sort_keeps_size() {
        let ints = lists(integers::<i32>());
        for_all(ints)
            .example(vec![0_i32, 0_i32]) // the input proptastic found
            .check(|xs| assert_eq!(xs.len(), sort(&xs).len()));
    }
    // end snippet
}

/// Step 5: the fixed sort passes, its example kept.
mod fixed {
    use proptastic::{for_all, integers, lists};
    use sort::fixed::sort;

    #[test]
    fn sort_keeps_size() {
        let ints = lists(integers::<i32>());
        for_all(ints)
            .example(vec![0_i32, 0_i32])
            .check(|xs| assert_eq!(xs.len(), sort(&xs).len()));
    }
}

#[path = "../../tests/support/mod.rs"]
mod support;

#[test]
fn the_failures_are_the_quickstarts() {
    use support::Failing;
    support::failures(
        "quickstart",
        &[
            Failing {
                name: "first",
                test: "sort_keeps_size",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "pinned",
                test: "pinned::sort_keeps_size",
                seed: "0x5eed",
                under: &[],
            },
            // What nextest sets for this binary, the package then the test target's name,
            // which the rerun line runs it by.
            Failing {
                name: "nextest",
                test: "sort_keeps_size",
                seed: "0x5eed",
                under: &[("NEXTEST_BINARY_ID", "sort::sort")],
            },
            // proptastic.io shows it in a terminal's colours, and as a coding agent reads it.
            Failing {
                name: "coloured",
                test: "sort_keeps_size",
                seed: "0x5eed",
                under: &[("PROPTASTIC_COLOR", "always")],
            },
            Failing {
                name: "agent",
                test: "sort_keeps_size",
                seed: "0x5eed",
                under: &[("PROPTASTIC_AGENT", "1")],
            },
        ],
    );
}
