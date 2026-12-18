//! The quickstart's tests: an example, the failing property, its pin, and the fixed sort.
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
#[proptastic::property]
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
    #[proptastic::property]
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
    #[proptastic::property]
    fn sort_keeps_size() {
        let ints = lists(integers::<i32>());
        for_all(ints)
            .example(vec![0_i32, 0_i32])
            .check(|xs| assert_eq!(xs.len(), sort(&xs).len()));
    }
}

#[path = "../../tests/support/mod.rs"]
mod support;

/// The tests that start a process or wait on the clock: the end-to-end tier.
#[path = "sort/e2e.rs"]
mod e2e;
