//! The counter in TLA+: the batched counter follows spec Counter, step by step, and its fix does.
//! Checked where TLC is given, `PROPTASTIC_TEST_TLC`, as CI's Linux job gives it.

mod support;

use docs::counter::BatchedCounter;
use proptastic::{Spec, Steps, for_all, spec, steps};
use serde::Serialize;

// snippet: counter-spec-steps
fn counting() -> Steps<BatchedCounter> {
    steps(BatchedCounter::default)
        .step("increment", (), |counter: &mut BatchedCounter, ()| {
            counter.increment();
        })
        .step("reset", (), |counter: &mut BatchedCounter, ()| {
            counter.reset()
        })
}

/// The spec's variable, `i`: the counter's `get()`.
#[derive(Serialize)]
struct Count {
    i: u64,
}

/// The spec, checked by TLC up to Max, 8.
fn counter() -> Spec<BatchedCounter> {
    let state = |counter: &BatchedCounter| Count { i: counter.get() };
    spec("Counter", state, |counter| counter.get() <= 8)
}
// end snippet

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: counter-spec-follows
#[test]
fn the_counter_follows_its_spec() {
    for_all(counting()).follows(counter());
}
// end snippet

mod fixed {
    use super::Count;
    use docs::counter::fixed::BatchedCounter;
    use proptastic::{Spec, Steps, for_all, spec, steps};

    fn counting() -> Steps<BatchedCounter> {
        steps(BatchedCounter::default)
            .step("increment", (), |counter: &mut BatchedCounter, ()| {
                counter.increment();
            })
            .step("reset", (), |counter: &mut BatchedCounter, ()| {
                counter.reset()
            })
    }

    fn counter() -> Spec<BatchedCounter> {
        let state = |counter: &BatchedCounter| Count { i: counter.get() };
        spec("Counter", state, |counter| counter.get() <= 8)
    }

    #[ignore = "the page shows what it prints, run by its test"]
    #[test]
    fn the_counter_follows_its_spec() {
        for_all(counting()).follows(counter());
    }
}

#[test]
fn the_pages_follow_the_spec() {
    if support::tlc().is_none() {
        eprintln!("skipped: PROPTASTIC_TEST_TLC doesn't name TLC");
        return;
    }
    support::failures(
        "counter-spec",
        &[support::Failing {
            name: "follows",
            test: "the_counter_follows_its_spec",
            seed: "0x5eed",
            under: &[],
        }],
    );
    support::passes(
        "counter-spec-passes",
        &[support::Passing {
            name: "fixed",
            test: "fixed::the_counter_follows_its_spec",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
