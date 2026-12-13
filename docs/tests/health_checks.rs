//! The health checks page: a property whose check gives another outcome from the same choices,
//! which `nondeterministic` warns of.

mod support;

use docs::patterns::orders;
use proptastic::{for_all, strings};
use support::Passing;

#[ignore = "the page shows what it warns of, run by its test"]
// snippet: nondeterministic
#[test]
#[proptastic::property]
fn an_order_is_priced_below_its_total() {
    for_all((strings().of_length(12), 10..=10_000_u32)).check(|(order, total)| {
        assert!(orders::priced(&order, total) < total);
    });
}
// end snippet

#[test]
fn the_warning_is_the_pages() {
    support::warns(
        "health-checks",
        &[Passing {
            name: "nondeterministic",
            test: "an_order_is_priced_below_its_total",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
