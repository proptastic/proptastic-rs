//! Ranges as bounds: a number range is a domain, and a size, and draws as the bounds it spells.

mod support;

use std::cell::RefCell;
use std::fmt::Debug;

use proptastic::{Domain, IntoDomain, at_least, at_most, doubles, for_all, integers, lists};
use support::Failing;

// snippet: ranges-as-bounds
#[test]
#[proptastic::property]
fn a_quantity_and_a_price_are_in_range() {
    for_all((1..=10_000, 1..1_000_000)).check(|(quantity, price): (i32, i32)| {
        assert!((1..=10_000).contains(&quantity));
        assert!((1..1_000_000).contains(&price));
    });
}
// end snippet

// snippet: ranges-as-sizes
#[test]
#[proptastic::property]
fn a_basket_holds_one_to_five_prices() {
    for_all(lists(1..=99_u32).of_size(1..=5)).check(|basket| {
        assert!((1..=5).contains(&basket.len()));
    });
}
// end snippet

/// What `domain` draws in 2,000 tries from one seed, in order.
fn drawn<T>(domain: impl IntoDomain<T>) -> Vec<T>
where
    T: Clone + Debug + proptastic::SourceForm + 'static,
{
    let seen = RefCell::new(Vec::new());
    for_all(domain)
        .seed(0x5eed)
        .tries(2_000)
        .check(|value| seen.borrow_mut().push(value));
    seen.into_inner()
}

/// A range draws what its bounds draw: the same values, in the same order, from the same seed.
#[test]
fn a_range_draws_as_its_bounds_draw() {
    let fluent = integers::<i32>().at_least(1).at_most(10_000);
    assert_eq!(drawn(1..=10_000_i32), drawn(fluent));
    let fluent = integers::<u32>().at_least(1).at_most(10_000);
    assert_eq!(drawn(1..=10_000_u32), drawn(fluent));
    let fluent = integers::<i32>().greater_than(0).less_than(1_000_000);
    assert_eq!(drawn(1..1_000_000_i32), drawn(fluent));
    assert_eq!(drawn(1_u64..), drawn(integers::<u64>().at_least(1)));
    assert_eq!(drawn(..=100_i64), drawn(integers::<i64>().at_most(100)));
    let fluent = doubles::<f64>().at_least(0.0).less_than(1.0);
    let (ranged, fluent) = (drawn(0.0..1.0_f64), drawn(fluent));
    assert_eq!(format!("{ranged:?}"), format!("{fluent:?}"));
    let sizes = (at_least(1), at_most(5));
    let fluent = drawn(lists(1..=99_u32).of_size(sizes));
    assert_eq!(drawn(lists(1..=99_u32).of_size(1..=5)), fluent);
}

/// A domain that's a range still takes the others' refinements once it's a domain.
#[test]
#[proptastic::property]
fn a_range_becomes_a_domain_that_maps() {
    let lots = (1..=100_i32).into_domain().map(|lots| lots * 100);
    for_all(lots).check(|shares| assert_eq!(shares % 100, 0));
}

#[ignore = "fails on purpose: its output says what a backward range gets"]
#[test]
#[proptastic::property]
#[expect(
    clippy::reversed_empty_ranges,
    reason = "the range is backward on purpose"
)]
fn a_backward_range() {
    for_all(10..=1_i32).check(|lot| assert!(lot > 0));
}

/// What a backward range says.
#[test]
fn a_backward_range_is_refused() {
    support::failures(
        "ranges",
        &[Failing {
            name: "backward",
            test: "a_backward_range",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
