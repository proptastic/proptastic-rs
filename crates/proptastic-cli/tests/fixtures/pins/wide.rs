//! A property whose counterexample is wider than its line: a dozen amounts, for `tests/cargo.rs`
//! to pin as rustfmt lays it out, and to find again once `cargo fmt` has moved it.

use proptastic::{at_least, for_all, lists};

#[test]
fn a_dozen_amounts_are_never_all_paid() {
    for_all(lists(0..1_000_000_i64).of_size(at_least(12))).check(|amounts| {
        assert!(amounts.len() < 12, "{amounts:?}");
    });
}
