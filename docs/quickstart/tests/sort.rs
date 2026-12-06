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
    support::failures(
        "quickstart",
        &[
            ("first", "sort_keeps_size", "0x5eed"),
            ("pinned", "pinned::sort_keeps_size", "0x5eed"),
        ],
    );
}
