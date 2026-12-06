//! The counter in Lean: the batched counter follows the Lean model of counting, and its fix does.

mod support;

use docs::counter::BatchedCounter;
use proptastic::{Arbitrary, SourceForm, any, for_all, lean, lists};
use serde::Serialize;

// snippet: counter-lean-ops
/// What a test does to the counter, as the Lean model's `Op` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Arbitrary, SourceForm, Serialize)]
#[serde(rename_all = "UPPERCASE")]
enum Op {
    Increment,
    Reset,
}

/// The count after each operation, as the counter says it.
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
// end snippet

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: counter-lean-follows
#[test]
fn the_counter_follows_its_lean_model() {
    let ops = lists(any::<Op>());
    for_all(ops).follows(lean("Counter"), counts);
}
// end snippet

mod fixed {
    use super::Op;
    use docs::counter::fixed::BatchedCounter;
    use proptastic::{any, for_all, lean, lists};

    /// The count after each operation, as the fixed counter says it.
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

    #[ignore = "the page shows what it prints, run by its test"]
    #[test]
    fn the_counter_follows_its_lean_model() {
        for_all(lists(any::<Op>())).follows(lean("Counter"), counts);
    }
}

#[test]
fn the_pages_follow_the_model() {
    let Some(models) = support::lean_models("counter-lean") else {
        eprintln!("skipped: no lake on the PATH");
        return;
    };
    let under: &'static [(&str, &str)] = Box::leak(Box::new([("PROPTASTIC_MODELS", models)]));
    support::failures(
        "counter-lean",
        &[support::Failing {
            name: "follows",
            test: "the_counter_follows_its_lean_model",
            seed: "0x5eed",
            under,
        }],
    );
    support::passes(
        "counter-lean-passes",
        &[support::Passing {
            name: "fixed",
            test: "fixed::the_counter_follows_its_lean_model",
            seed: "0x5eed",
            under,
        }],
    );
}
