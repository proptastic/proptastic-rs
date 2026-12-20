//! An example to copy: a property that follows a Lean model, `lean(…)`. The model is the counter
//! in `models/lean/Counter.lean`, whose program Lake builds as `counter`; `lean("Counter")` runs
//! it from `models/lean`, the directory `PROPTASTIC_MODELS` moves. In a project of yours, build it
//! before the tests, `cargo run --example models` (`proptastic::models::build`), and a property
//! whose model isn't built is skipped off CI, saying how to build it.
//!
//! The model starts as a process of its own, so this runs as an integration test, not as a
//! doctest. Lean isn't on every machine: where there's no `lake` on the PATH it says so and runs
//! nothing, and `PROPTASTIC_TEST_LEAN=required`, as CI's Lean job sets, fails instead:
//! `cargo test -p docs --test follows_a_lean_model`.

mod support;

use docs::counter::fixed::BatchedCounter;
use proptastic::{Arbitrary, SourceForm, any, for_all, lean, lists};
use serde::Serialize;

/// What a test does to the counter, as the Lean model's `Op` reads it: `"INCREMENT"` or
/// `"RESET"`.
#[derive(Debug, Clone, Copy, PartialEq, Arbitrary, SourceForm, Serialize)]
#[serde(rename_all = "UPPERCASE")]
enum Op {
    Increment,
    Reset,
}

/// The code under test's answer: the count after each operation.
fn counts(ops: Vec<Op>) -> Vec<u64> {
    let mut counter = BatchedCounter::default();
    let mut counts = Vec::new();
    for op in ops {
        match op {
            Op::Increment => counter.increment(),
            Op::Reset => counter.reset(),
        }
        counts.push(counter.get());
    }
    counts
}

/// Each try's operations go to the model and to `counts`, whose answers must agree; the property
/// fails when they don't, or when one of the model's outcomes never comes up.
#[ignore = "run by the test below, with PROPTASTIC_MODELS where Lake built the model"]
#[test]
fn the_counter_follows_its_lean_model() {
    for_all(lists(any::<Op>())).follows(lean("Counter"), counts);
}

#[test]
fn the_lean_model_is_followed() {
    let Some(models) = support::lean_models("follows-a-lean-model") else {
        eprintln!("skipped: no lake on the PATH");
        return;
    };
    let printed = support::run_alone_with(
        "the_counter_follows_its_lean_model",
        "0x5eed",
        &[("PROPTASTIC_MODELS", models)],
        &["--nocapture"],
    );
    assert!(
        printed.contains("followed model Counter ") && printed.contains("1 passed"),
        "{printed}"
    );
}
