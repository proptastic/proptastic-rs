//! Test first: a worked example, and its refactor. The first property runs against the stub;
//! each module after runs the properties against `pages` as the page has it at that step.

mod support;

use docs::paging::stub::pages;
use proptastic::{Domain, for_all, integers};
use support::Failing;

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: test-first-every-item
#[test]
fn every_item_has_a_place() {
    for_all((items(), per_page())).check(|(items, per_page)| {
        let pages = pages(items, per_page);
        let places = i64::from(pages) * i64::from(per_page);
        assert!(places >= i64::from(items));
    });
}

fn items() -> impl Domain<i32> {
    integers::<i32>().at_least(0).named("items")
}

fn per_page() -> impl Domain<i32> {
    integers::<i32>().at_least(1).named("per_page")
}
// end snippet

/// The first property's check, for the steps after it.
fn every_item(pages: fn(i32, i32) -> i32) -> impl Fn((i32, i32)) {
    move |(items, per_page)| {
        let pages = pages(items, per_page);
        let places = i64::from(pages) * i64::from(per_page);
        assert!(places >= i64::from(items));
    }
}

/// The second property's check, for the steps after it.
fn last_page(pages: fn(i32, i32) -> i32) -> impl Fn((i32, i32)) {
    move |(items, per_page)| {
        let before_the_last = i64::from(pages(items, per_page) - 1) * i64::from(per_page);
        assert!(before_the_last < i64::from(items));
    }
}

mod pinned {
    use super::*;

    #[ignore = "fails on purpose: the page shows its failure"]
    // snippet: test-first-pinned
    #[test]
    fn every_item_has_a_place() {
        for_all((items(), per_page()))
            .example((1_i32, 1_i32))
            .check(|(items, per_page)| {
                let pages = pages(items, per_page);
                let places = i64::from(pages) * i64::from(per_page);
                assert!(places >= i64::from(items));
            });
    }
    // end snippet
}

mod constant {
    use super::*;
    use docs::paging::constant::pages;

    #[ignore = "fails on purpose: the page shows its failure"]
    #[test]
    fn every_item_has_a_place() {
        for_all((items(), per_page()))
            .example((1_i32, 1_i32))
            .check(every_item(pages));
    }
}

mod one_each {
    use super::*;
    use docs::paging::one_each::pages;

    #[test]
    fn every_item_has_a_place() {
        for_all((items(), per_page()))
            .examples([(1_i32, 1_i32), (2, 1)])
            .check(every_item(pages));
    }

    #[ignore = "fails on purpose: the page shows its failure"]
    // snippet: test-first-last-page
    #[test]
    fn the_last_page_is_never_empty() {
        for_all((items(), per_page())).check(|(items, per_page)| {
            let pages = pages(items, per_page);
            let before_the_last = i64::from(pages - 1) * i64::from(per_page);
            assert!(before_the_last < i64::from(items));
        });
    }
    // end snippet
}

mod round_down {
    use super::*;
    use docs::paging::round_down::pages;

    #[ignore = "fails on purpose: the page shows its failure"]
    #[test]
    fn every_item_has_a_place() {
        for_all((items(), per_page()))
            .examples([(1_i32, 1_i32), (2, 1)])
            .check(every_item(pages));
    }

    #[test]
    fn the_last_page_is_never_empty() {
        for_all((items(), per_page()))
            .example((2_i32, 2_i32))
            .check(last_page(pages));
    }
}

mod round_up {
    use super::*;
    use docs::paging::round_up::pages;

    #[ignore = "fails on purpose: the page shows its failure"]
    #[test]
    fn every_item_has_a_place() {
        for_all((items(), per_page()))
            .examples([(1_i32, 1_i32), (2, 1), (1, 2)])
            .check(every_item(pages));
    }
}

mod green {
    use super::*;
    use docs::paging::green::pages;

    // snippet: test-first-green-every-item
    #[test]
    fn every_item_has_a_place() {
        for_all((items(), per_page()))
            .example((1_i32, 1_i32))
            .example((2_i32, 1_i32))
            .example((1_i32, 2_i32))
            .example((2147483647_i32, 1_i32))
            .check(|(items, per_page)| {
                let pages = pages(items, per_page);
                let places = i64::from(pages) * i64::from(per_page);
                assert!(places >= i64::from(items));
            });
    }
    // end snippet

    #[test]
    fn the_last_page_is_never_empty() {
        for_all((items(), per_page()))
            .example((2_i32, 2_i32))
            .check(last_page(pages));
    }
}

/// The refactor that breaks the second property, and the copy of the code it replaces.
mod refactor {
    use super::*;
    use docs::paging::before::pages_before;
    use docs::paging::refactor::pages;

    #[test]
    fn every_item_has_a_place() {
        let pinned = [(1_i32, 1_i32), (2, 1), (1, 2), (2_147_483_647, 1)];
        for_all((items(), per_page()))
            .examples(pinned)
            .check(every_item(pages));
    }

    #[ignore = "fails on purpose: the page shows its failure"]
    #[test]
    fn the_last_page_is_never_empty() {
        for_all((items(), per_page()))
            .example((2_i32, 2_i32))
            .check(last_page(pages));
    }

    #[ignore = "fails on purpose: the page shows its failure"]
    // snippet: test-first-agrees
    #[test]
    fn agrees_with_the_code_it_replaces() {
        for_all((items(), per_page())).check(|(items, per_page)| {
            let before = pages_before(items, per_page);
            assert_eq!(pages(items, per_page), before);
        });
    }
    // end snippet
}

mod refactored {
    use super::*;
    use docs::paging::refactored::pages;

    #[test]
    fn every_item_has_a_place() {
        let pinned = [(1_i32, 1_i32), (2, 1), (1, 2), (2_147_483_647, 1)];
        for_all((items(), per_page()))
            .examples(pinned)
            .check(every_item(pages));
    }

    // snippet: test-first-refactored-last-page
    #[test]
    fn the_last_page_is_never_empty() {
        for_all((items(), per_page()))
            .example((2_i32, 2_i32))
            .example((0_i32, 2_i32))
            .check(|(items, per_page)| {
                let pages = pages(items, per_page);
                let before_the_last = i64::from(pages - 1) * i64::from(per_page);
                assert!(before_the_last < i64::from(items));
            });
    }
    // end snippet
}

#[test]
fn the_failures_are_the_pages() {
    let failing = |name, test| Failing {
        name,
        test,
        seed: "0x5eed",
        under: &[],
    };
    support::failures(
        "test-first",
        &[
            failing("stub", "every_item_has_a_place"),
            failing("pinned", "pinned::every_item_has_a_place"),
            failing("constant", "constant::every_item_has_a_place"),
            failing("last-page", "one_each::the_last_page_is_never_empty"),
            failing("round-down", "round_down::every_item_has_a_place"),
            failing("round-up", "round_up::every_item_has_a_place"),
            failing("refactor", "refactor::the_last_page_is_never_empty"),
            failing("agrees", "refactor::agrees_with_the_code_it_replaces"),
            Failing {
                name: "agent",
                test: "every_item_has_a_place",
                seed: "0x5eed",
                under: &[("PROPTASTIC_AGENT", "1")],
            },
        ],
    );
}
