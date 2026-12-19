//! A draw a failure has no name for is said as which of how many, `value 2 of 3`, and the failure
//! ends with a line saying how to name it (decision 187): Java's `DrawsWithNoNameTest`'s cases.

use super::*;
use crate::{classify, integers, lists, strings};

/// The line a failure ends with when the draw at `place` of `draws` is the first with no name.
fn no_name(place: usize, draws: usize) -> String {
    format!(
        "\n  ! value {place} of {draws} has no name: put #[proptastic::property] beside #[test] to \
         name each by the check's parameters, or name its domain with .named(\"…\")"
    )
}

/// Cents named alone, then any string and a digit, failing whenever the cents are 100 or more.
fn cents_named_alone(dir: &Path, variables: &[(&str, &str)]) -> String {
    let draws = (
        integers::<u32>().at_most(1_000).named("cents"),
        strings(),
        integers::<u8>().at_most(9),
    );
    for_all(draws)
        .seed(0x5eed)
        .run(settings(dir, variables), |(cents, _, _)| {
            assert!(cents < 100, "{cents} cents");
        })
        .unwrap_err()
}

#[test]
fn a_draw_with_no_name_is_which_of_how_many() {
    let dir = scratch();
    let said = cents_named_alone(&dir, &[]);
    let name = "a_draw_with_no_name_is_which_of_how_many";
    let lines = [
        format!("{name} failed after 1 try (seed 0x5eed)"),
        "  shrunk counterexample: cents = 100, \"\", 0".to_string(),
        "          fails for any: value 2 of 3, value 3 of 3".to_string(),
        "                 pin it: .example((/* cents */ 100_u32, \"\".to_string(), 0_u8))"
            .to_string(),
    ];
    assert!(said.contains(&lines.join("\n")), "{said}");
    assert!(said.ends_with(&no_name(2, 3)), "{said}");
    assert_eq!(said.matches("has no name").count(), 1, "{said}");
}

#[test]
fn the_event_says_which_of_how_many_too() {
    let dir = scratch();
    cents_named_alone(&dir, &[]);
    let failed = failed(&dir);
    let names = ["value 2 of 3", "value 3 of 3"].map(String::from);
    assert_eq!(failed.fails_for_any, Some(names.to_vec()));
    assert!(
        failed.rendered.ends_with(&no_name(2, 3)),
        "{}",
        failed.rendered
    );
    let names: Vec<Option<String>> = failed
        .counterexample
        .values
        .into_iter()
        .map(|value| value.name)
        .collect();
    assert_eq!(names, [Some("cents".to_string()), None, None]);
}

#[test]
fn the_line_names_the_first_draw_with_no_name_though_each_mattered() {
    let dir = scratch();
    let digits = (integers::<u8>().at_most(9), integers::<u8>().at_most(9));
    let said = for_all(digits)
        .seed(0x5eed)
        .run(settings(&dir, &[]), |(first, second)| {
            assert_ne!(first, second);
        })
        .unwrap_err();
    assert!(!said.contains("fails for any"), "{said}");
    assert!(said.ends_with(&no_name(1, 2)), "{said}");
}

#[test]
fn the_line_prints_with_redraws_off_and_on_a_saved_counterexample() {
    let dir = scratch();
    let said = cents_named_alone(&dir, &[("PROPTASTIC_REDRAWS", "0")]);
    assert!(!said.contains("fails for any"), "{said}");
    assert!(said.ends_with(&no_name(2, 3)), "{said}");
    let again = cents_named_alone(&dir, &[]);
    assert!(
        again.contains("failed on its saved counterexample"),
        "{again}"
    );
    assert!(again.ends_with(&no_name(2, 3)), "{again}");
}

#[test]
fn a_flaky_failure_ends_with_the_line_after_its_own() {
    let dir = scratch();
    let mut calls = 0;
    let said = for_all((Digits, Digits))
        .seed(1)
        .tries(5)
        .run(settings(&dir, &[]), |(digit, _)| {
            calls += 1;
            assert!(calls > 1, "digit {digit}");
        })
        .unwrap_err();
    assert!(said.contains(FLAKY_LINE), "{said}");
    assert!(said.ends_with(&no_name(1, 2)), "{said}");
}

#[test]
fn draws_with_names_need_no_line() {
    let dir = scratch();
    let said = for_all((integers::<u32>().at_most(1_000), strings()))
        .draw_names(&[Some("cents"), Some("note")])
        .seed(0x5eed)
        .run(settings(&dir, &[]), |(cents, _)| {
            assert!(cents < 100, "{cents} cents");
        })
        .unwrap_err();
    assert!(said.contains("fails for any: note\n"), "{said}");
    assert!(!said.contains("has no name"), "{said}");
}

#[test]
fn one_draw_is_the_value_and_needs_no_line() {
    let dir = scratch();
    let said = for_all(integers::<i32>())
        .seed(0x5eed)
        .run(settings(&dir, &[]), |number| {
            Err::<(), _>(format!("always, {number}"))
        })
        .unwrap_err();
    assert!(said.contains("fails for any: the value"), "{said}");
    assert!(!said.contains("has no name"), "{said}");
}

#[test]
fn a_pinned_example_s_failure_needs_no_line() {
    let dir = scratch();
    let said = for_all((Digits, Digits))
        .example((5, 5))
        .run(settings(&dir, &[]), |(first, second)| {
            assert_ne!(first, second);
        })
        .unwrap_err();
    assert!(said.contains("failed on example 1 of 1"), "{said}");
    assert!(!said.contains("has no name"), "{said}");
}

#[test]
fn the_sizes_table_says_which_of_how_many() {
    let dir = scratch();
    let draws = (
        integers::<u32>().at_most(1_000).named("cents"),
        lists(integers::<i32>()),
    );
    let said = for_all(draws)
        .seed(0x5eed)
        .run(settings(&dir, &[]), |(cents, numbers)| {
            classify(numbers.is_empty(), "empty");
            assert!(cents < 100, "{cents} cents");
        })
        .unwrap_err();
    let sizes = &said[said.find("\n\n  sizes").unwrap_or(0)..];
    assert!(sizes.contains("\n  value 2 of 2 "), "{said}");
    let line = no_name(2, 2);
    assert!(said.contains(&line), "{said}");
    assert!(said.find(&line) < said.find("\n\n  sizes"), "{said}");
}

#[test]
fn the_line_names_the_bare_draw_fails_for_any_names_before_one_that_mattered() {
    let dir = scratch();
    let draws = (
        integers::<u32>().at_most(1_000).named("cents"),
        integers::<u8>().at_most(9),
        strings(),
    );
    let said = for_all(draws)
        .seed(0x5eed)
        .run(settings(&dir, &[]), |(cents, digit, _)| {
            assert!(cents < 100 || digit > 0, "{cents} cents, {digit}");
        })
        .unwrap_err();
    assert!(said.contains("fails for any: value 3 of 3\n"), "{said}");
    assert!(said.ends_with(&no_name(3, 3)), "{said}");
}
