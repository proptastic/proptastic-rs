//! Draws named by `.named(…)` and by the names `#[proptastic::property]` reads, which it passes
//! as `.draw_names(&[…])`: a failure says them, and nothing else changes (decisions 12 and 141).

use super::settings;
use crate::property::Property;
use crate::{Domain, booleans, for_all, integers, lists, steps};

type Cents = (u32, Vec<bool>);

/// What a property over cents and flags seeded `0x5eed`, on this test's thread, fails with.
fn failed<D: Domain<Cents>>(property: Property<Cents, D>) -> String {
    property
        .seed(0x5eed)
        .run(settings(&[]), |(cents, _)| {
            assert!(cents < 100, "{cents} cents is too dear");
        })
        .unwrap_err()
}

fn cents() -> impl Domain<u32> {
    integers::<u32>().at_most(1_000)
}

fn plain() -> Property<Cents, impl Domain<Cents>> {
    for_all((cents(), lists(booleans())))
}

/// `failure` with its names taken out, as one with none says it.
fn unnamed(failure: &str, names: &[&str]) -> String {
    let mut out = failure.to_string();
    for name in names {
        out = out
            .replace(&format!("{name} = "), "")
            .replace(&format!("/* {name} */ "), "");
    }
    let out = out.replace("fails for any: flags", "fails for any: value 2 of 2");
    format!("{out}\n  ! value 2 of 2{NO_NAME}")
}

/// What follows a draw's place in the `!` line a failure with a draw with no name ends with.
const NO_NAME: &str = " has no name: put #[proptastic::property] beside #[test] to name each by \
                       the check's parameters, or name its domain with .named(\"…\")";

/// What follows it where the attribute read a part of the check's parameters for each draw, and
/// this draw's isn't a name (decision 190).
const NO_NAME_READ: &str =
    " has no name: name it in the check's parameters, or name its domain with .named(\"…\")";

#[test]
fn the_attribute_s_names_and_labels_change_only_what_a_failure_says() {
    let plain = failed(plain());
    assert!(plain.contains("counterexample: 100, []\n"), "{plain}");
    let read = failed(plain_named(&[Some("cents"), Some("flags")]));
    assert!(
        read.contains("counterexample: cents = 100, flags = []\n"),
        "{read}"
    );
    assert!(read.contains("fails for any: flags\n"), "{read}");
    assert!(!read.contains("has no name"), "{read}");
    assert!(
        read.contains(".example((/* cents */ 100_u32, /* flags */ vec![]))"),
        "{read}"
    );
    assert_eq!(unnamed(&read, &["cents", "flags"]), plain);
    let labelled = failed(for_all((
        cents().named("cents"),
        lists(booleans()).named("flags"),
    )));
    assert_eq!(labelled, read);
}

fn plain_named(names: &[Option<&'static str>]) -> Property<Cents, impl Domain<Cents>> {
    plain().draw_names(names)
}

#[test]
fn a_label_wins_over_the_attribute_s_name_and_a_draw_with_neither_is_bare() {
    let both = failed(
        for_all((cents().named("amount"), lists(booleans()))).draw_names(&[Some("cents"), None]),
    );
    assert!(
        both.contains("counterexample: amount = 100, []\n"),
        "{both}"
    );
    assert!(both.contains("fails for any: value 2 of 2\n"), "{both}");
    assert!(
        both.contains(".example((/* amount */ 100_u32, vec![]))"),
        "{both}"
    );
    assert!(
        both.ends_with(&format!("\n  ! value 2 of 2{NO_NAME_READ}")),
        "{both}"
    );
}

#[test]
fn a_draw_the_attribute_read_no_name_for_is_named_in_the_parameters() {
    let read = failed(plain_named(&[Some("cents"), None]));
    assert!(read.contains("fails for any: value 2 of 2\n"), "{read}");
    assert!(
        read.ends_with(&format!("\n  ! value 2 of 2{NO_NAME_READ}")),
        "{read}"
    );
    let whole = failed(plain_named(&[Some("pair")]));
    assert!(
        whole.ends_with(&format!("\n  ! value 2 of 2{NO_NAME}")),
        "{whole}"
    );
}

#[test]
fn names_that_aren_t_one_for_each_draw_name_none() {
    let plain = failed(plain());
    assert_eq!(failed(plain_named(&[Some("pair")])), plain);
    assert_eq!(failed(plain_named(&[])), plain);
    let three = [Some("a"), Some("b"), Some("c")];
    assert_eq!(failed(plain_named(&three)), plain);
}

#[test]
fn one_draw_is_named_on_its_line_but_not_in_its_pin() {
    let failure = for_all(cents())
        .draw_names(&[Some("cents")])
        .seed(0x5eed)
        .run(settings(&[]), |cents| assert!(cents < 100))
        .unwrap_err();
    assert!(
        failure.contains("counterexample: cents = 100\n"),
        "{failure}"
    );
    assert!(failure.contains("fails for any: cents") || !failure.contains("fails for any"));
    assert!(failure.contains("pin it: .example(100_u32)\n"), "{failure}");
}

#[test]
fn a_failing_example_names_its_draws_too() {
    let failure = plain_named(&[Some("cents"), Some("flags")])
        .example((500, vec![true]))
        .run(settings(&[]), |(cents, _)| assert!(cents < 100))
        .unwrap_err();
    assert!(failure.contains("cents = 500, flags = [true]"), "{failure}");
}

#[test]
fn a_stateful_test_s_steps_take_no_draw_names() {
    let counter = steps(|| 0_u32).step("add", integers::<u32>().at_most(9), |count, n| {
        *count += n;
        assert!(*count < 5, "too many");
    });
    let mut property = for_all(counter).draw_names(&[Some("count")]).seed(0x5eed);
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        property.check();
    }));
    let message = failure.unwrap_err();
    let text = message
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default();
    assert!(!text.contains("count = "), "{text}");
    assert!(text.contains("add("), "{text}");
}
