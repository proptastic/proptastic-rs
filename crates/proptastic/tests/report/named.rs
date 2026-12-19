//! The cases `report.rs` runs in child processes for draws named by `#[proptastic::property]` and
//! `.named(…)` (E8, decision 141): kept in a file of their own, so the lines their failures name
//! move only when a case does.

use proptastic::{Domain, booleans, for_all, integers, lists, strings};

/// This file, as the failures name it.
pub const FILE: &str = file!();

/// What the cases over cents check, and the async one in `asynchronous`.
pub fn too_dear(cents: u32) {
    assert!(cents < 100, "{cents} cents is too dear");
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
#[proptastic::property]
fn named_by_the_attribute() {
    for_all((integers::<u32>().at_most(1_000), lists(booleans())))
        .seed(0x5eed)
        .check(|(cents, flags)| {
            let _ = flags;
            too_dear(cents);
        });
}

// The attribute before `#[test]` reads the same.
#[proptastic::property]
#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn labelled_over_the_attribute() {
    for_all((
        integers::<u32>().at_most(1_000).named("amount in cents"),
        lists(booleans()).named("first").named("flags \u{202e}"),
    ))
    .seed(0x5eed)
    .check(|(cents, flags)| {
        let _ = flags;
        too_dear(cents);
    });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn labelled_alone() {
    for_all((
        integers::<u32>()
            .at_most(1_000)
            .written_as(|cents| format!("{cents}_u32"))
            .named("amount"),
        lists(booleans()),
    ))
    .seed(0x5eed)
    .check(|(cents, _)| too_dear(cents));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
#[proptastic::property]
fn one_draw_named() {
    for_all(strings())
        .seed(0x5eed)
        .check(|sku| assert!(sku.is_empty(), "{sku:?} isn't empty"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
#[proptastic::property]
fn a_part_with_no_name() {
    for_all((integers::<u32>().at_most(1_000), lists(booleans())))
        .seed(0x5eed)
        .check(|(cents, _)| too_dear(cents));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
#[proptastic::property]
fn sizes_named() {
    for_all(lists(strings()))
        .seed(0x5eed)
        .tries(20)
        .check(|lines| assert!(lines.len() < 1_000));
}

/// Something with a `.check(…)` of its own, which isn't a property.
struct Checker(u8);

impl Checker {
    fn check(self, holds: impl Fn(u8) -> bool) -> bool {
        holds(self.0)
    }
}

/// The attribute leaves a `.check(…)` that isn't a property's as it was, after the body's inner
/// attributes.
#[test]
#[proptastic::property]
fn another_check_is_left_as_it_was() {
    #![expect(
        unused_variables,
        reason = "an inner attribute, which the fallback goes after"
    )]
    let unused = ();
    assert!(Checker(1).check(|n| n == 1));
    let checked = |n: u8| n > 0;
    assert!(Checker(2).check(checked));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
#[proptastic::property]
fn a_number_at_its_bound_is_named_by_it() {
    for_all(integers::<u32>())
        .seed(0x5eed)
        .check(|count| assert!(count.checked_add(1).is_some(), "overflow"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
#[proptastic::property]
fn a_number_next_to_a_power_of_two_is_in_hex() {
    for_all(integers::<i64>())
        .seed(0x5eed)
        .check(|millis| assert!(i32::try_from(millis).is_ok(), "{millis} ms"));
}
