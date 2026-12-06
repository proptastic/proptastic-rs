//! A domain says how to write its values, `.written_as(…)`, so a type proptastic can't write
//! itself still pins as source, not by seed (decision 95).

use std::cell::Cell;
use std::rc::Rc;

use super::settings;
use crate::property::Property;
use crate::steps::{Run, Steps};
use crate::{Domain, IntoDomain, SourceForm, elements, for_all, integers, lists, steps};

/// A type whose `Debug` isn't source, and which says it has no source form.
#[derive(Debug, Clone, PartialEq)]
struct Cents(u64);

impl SourceForm for Cents {}

/// A basket of prices, written as its literal.
#[derive(Debug, SourceForm)]
struct Basket {
    owner: String,
    prices: Vec<Cents>,
}

fn cents() -> impl Domain<Cents> {
    integers::<u64>().at_most(1_000).map(Cents)
}

fn parsed(amount: &Cents) -> String {
    format!("Cents::parse(\"{}\")", amount.0)
}

fn written_cents() -> impl Domain<Cents> {
    cents().written_as(parsed)
}

/// The failure a property over `domain` seeded 1 gives when `fails` holds.
fn failure<T: SourceForm>(domain: impl Domain<T>, fails: impl Fn(&T) -> bool) -> String {
    for_all(domain)
        .seed(1)
        .run(settings(&[]), |value| assert!(!fails(&value), "failed"))
        .unwrap_err()
}

/// The failure's pin line, after `pin it: `; the whole failure when it has none on one line.
fn pin(failure: &str) -> &str {
    let line = failure.lines().find(|line| line.contains("pin it: "));
    line.and_then(|line| line.split_once("pin it: "))
        .map_or(failure, |(_, pin)| pin)
}

#[test]
fn without_a_form_the_seed_is_the_pin() {
    let failed = failure(cents(), |amount| amount.0 >= 7);
    assert_eq!(pin(&failed), ".seed(0x1)  // no source form for this input");
}

#[test]
fn a_form_writes_the_pin_and_the_counterexample_shows_the_value_as_before() {
    let failed = failure(written_cents(), |amount| amount.0 >= 7);
    assert_eq!(pin(&failed), ".example(Cents::parse(\"7\"))");
    assert!(failed.contains("counterexample: Cents(7)\n"), "{failed}");
}

#[test]
fn a_value_keeps_its_form_inside_a_struct_and_a_list() {
    let baskets = (elements(["ann", "bob"]), lists(written_cents())).into_domain();
    let baskets = baskets.map(|(owner, prices)| Basket {
        owner: owner.to_string(),
        prices,
    });
    let failed = failure(baskets, |basket| !basket.prices.is_empty());
    // stacked, a fact's value under its key, as the pin passes the width
    let pinned = "\n    .example(Basket { owner: \"ann\".to_string(), prices: vec![Cents::parse(\"0\")] })\n";
    assert!(failed.contains(pinned), "{failed}");
}

#[test]
fn map_keeps_a_form_when_it_returns_the_value_and_loses_it_for_a_new_one() {
    let same = written_cents().map(|amount| amount);
    let kept = failure(same, |amount| amount.0 >= 7);
    assert_eq!(pin(&kept), ".example(Cents::parse(\"7\"))");
    let doubled = written_cents().map(|amount| Cents(amount.0 * 2));
    let lost = failure(doubled, |amount| amount.0 >= 7);
    assert_eq!(pin(&lost), ".seed(0x1)  // no source form for this input");
    let rewritten = written_cents()
        .map(|amount| Cents(amount.0 * 2))
        .written_as(|amount| format!("Cents::doubled({})", amount.0 / 2));
    let said = failure(rewritten, |amount| amount.0 >= 7);
    assert_eq!(pin(&said), ".example(Cents::doubled(4))");
}

#[test]
fn a_form_that_panics_leaves_no_source_form() {
    let broken = cents().written_as(|amount| -> String { panic!("can't write {amount:?}") });
    let failed = failure(broken, |amount| amount.0 >= 7);
    assert_eq!(pin(&failed), ".seed(0x1)  // no source form for this input");
    assert!(failed.contains("counterexample: Cents(7)\n"), "{failed}");
}

#[test]
fn a_form_writes_even_a_value_proptastic_can_write() {
    let ids = integers::<u8>().at_most(9).filter(|number| *number > 1);
    let written = ids.written_as(|number| format!("Ids::of({number})"));
    let failed = failure(written, |number| (2..=4).contains(number));
    assert_eq!(pin(&failed), ".example(Ids::of(2))");
}

#[test]
fn a_form_after_edges_writes_the_edges_too() {
    let edged = integers::<u8>().at_least(10).at_most(20).edges([3, 4]);
    let written = edged.written_as(|number| format!("Ids::of({number})"));
    let failed = failure(written, |number| *number < 5);
    assert_eq!(pin(&failed), ".example(Ids::of(3))");
}

#[test]
fn a_passing_property_never_asks_a_form() {
    let asked = Rc::new(Cell::new(0));
    let counted = Rc::clone(&asked);
    let written = cents().written_as(move |amount| {
        counted.set(counted.get() + 1);
        parsed(amount)
    });
    let ended = for_all(written).seed(1).run(settings(&[]), |_| ());
    assert_eq!(ended, Ok(()));
    assert_eq!(asked.get(), 0);
}

/// A stateful test that adds a step's written cents to a total until it passes a dollar.
fn adding() -> Property<Run<u64>, Steps<u64>> {
    for_all(
        steps(|| 0_u64)
            .step("add", written_cents(), |total, amount: Cents| {
                *total += amount.0;
            })
            .invariant("under a dollar", |total| *total < 100),
    )
    .seed(1)
}

#[test]
fn a_step_s_argument_keeps_its_form_shrunk_or_not() {
    let shrunk = adding().played(settings(&[])).unwrap_err();
    assert!(
        pin(&shrunk).starts_with(".example([proptastic::step(\"add\", Cents::parse(\"100\"))])"),
        "{shrunk}"
    );
    let unshrunk = adding()
        .played(settings(&[("PROPTASTIC_SHRINK", "false")]))
        .unwrap_err();
    assert!(
        unshrunk.contains(
            "\n    .example([\n        proptastic::step(\"add\", Cents::parse(\"0\")),\n        \
             proptastic::step(\"add\", Cents::parse(\"609\")),\n    ])\n"
        ),
        "{unshrunk}"
    );
}

#[test]
fn written_draws_as_its_domain_does() {
    let plain = integers::<u64>().at_most(1_000);
    let written = integers::<u64>().at_most(1_000).written_as(u64::to_string);
    let plain_values = crate::domains::sampled(&plain, 7, 20);
    assert_eq!(crate::domains::sampled(&written, 7, 20), plain_values);
    assert_eq!(written.plain_choices(&5), plain.plain_choices(&5));
    let weighted = crate::weighted(3, plain).written_as(u64::to_string);
    assert_eq!(weighted.weight(), 3);
    assert!(!weighted.several());
    assert_eq!(weighted.draws(), 1);
    let pairs = (integers::<u8>(), integers::<u8>())
        .into_domain()
        .written_as(|pair| format!("{pair:?}"));
    assert!(pairs.several());
    assert_eq!(pairs.draws(), 2);
}

#[test]
fn a_written_tuple_is_shown_and_explained_as_its_draws_and_pinned_whole() {
    let pairs = (integers::<u8>(), integers::<u8>())
        .into_domain()
        .written_as(|(a, b)| format!("pair({a}, {b})"));
    let failed = failure(pairs, |(a, _)| *a >= 3);
    assert!(failed.contains("counterexample: 3, 0\n"), "{failed}");
    assert!(failed.contains("fails for any: value 2\n"), "{failed}");
    assert_eq!(pin(&failed), ".example(pair(3, 0))");
}

#[test]
fn unshrunk_steps_that_fail_otherwise_when_written_keep_the_try_s_failure() {
    let runs = Rc::new(Cell::new(0));
    let counted = Rc::clone(&runs);
    let changing = for_all(
        steps(move || {
            counted.set(counted.get() + 1);
            counted.get()
        })
        .step("add", written_cents(), |run, _: Cents| {
            assert!(*run < 2, "written run");
        })
        .invariant("the first run only", |run| *run >= 2),
    )
    .seed(1);
    let failed = changing
        .played(settings(&[("PROPTASTIC_SHRINK", "false")]))
        .unwrap_err();
    assert!(
        failed.starts_with("invariant \"the first run only\""),
        "{failed}"
    );
}
