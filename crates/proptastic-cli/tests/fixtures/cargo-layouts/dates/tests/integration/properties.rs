//! Properties of months, in a module of the integration test.

use proptastic::{for_all, integers};

#[test]
fn a_month_has_from_28_to_31_days() {
    for_all(integers::<u32>().at_least(1).at_most(12)).check(|month| {
        assert!((28..=31).contains(&dates::days_in(month, false)));
    });
}

#[test]
fn february_has_a_day_more_in_a_leap_year() {
    for_all(integers::<u32>().at_least(1).at_most(12))
        .id("leap-february")
        .check(|month| {
            let more = dates::days_in(month, true) - dates::days_in(month, false);
            assert_eq!(more, u32::from(month == 2));
        });
}
