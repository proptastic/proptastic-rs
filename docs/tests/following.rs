//! "Follow a model": a batched counter and the one line it should do.

use docs::counter::BatchedCounter;
use proptastic::{Steps, for_all, step, steps};
use std::fmt;

// snippet: following-examples
#[test]
fn counts_up_to_three() {
    let mut counter = BatchedCounter::default();
    counter.increment();
    counter.increment();
    counter.increment();
    assert_eq!(counter.get(), 3);
}
// end snippet

// snippet: following-counting
/// The counter and its model, side by side.
#[derive(Default)]
struct Counting {
    counter: BatchedCounter,
    i: u64, // the model: how many increments since the last reset
}

impl Counting {
    fn agree(&self) -> bool {
        self.counter.get() == self.i
    }
}

impl fmt::Debug for Counting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "get() = {}, model i = {}", self.counter.get(), self.i)
    }
}
// end snippet

// snippet: following-steps
fn counting() -> Steps<Counting> {
    steps(Counting::default)
        .step("increment", (), |counting: &mut Counting, ()| {
            counting.counter.increment();
            counting.i += 1;
        })
        .step("reset", (), |counting: &mut Counting, ()| {
            counting.counter.reset();
            counting.i = 0;
        })
        .invariant("get() is the model's i", Counting::agree)
        .show()
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: following-check
#[test]
fn the_counter_follows_its_model() {
    for_all(counting()).check();
}
// end snippet

#[ignore = "fails on purpose: its pin is the bug"]
// snippet: following-pinned
#[test]
fn the_counter_follows_its_model_pinned() {
    let increment = || step("increment", ());
    let found = [increment(), increment(), increment(), increment()];
    for_all(counting())
        .example(found) // the run it found
        .check();
}
// end snippet

/// The fixed counter passes the same steps, its pin kept.
mod fixed {
    use docs::counter::fixed::BatchedCounter;
    use proptastic::{for_all, step, steps};

    #[derive(Debug, Default)]
    struct Counting {
        counter: BatchedCounter,
        i: u64,
    }

    #[test]
    fn the_counter_follows_its_model() {
        let increment = || step("increment", ());
        let counting = steps(Counting::default)
            .step("increment", (), |counting: &mut Counting, ()| {
                counting.counter.increment();
                counting.i += 1;
            })
            .step("reset", (), |counting: &mut Counting, ()| {
                counting.counter.reset();
                counting.i = 0;
            })
            .invariant("get() is the model's i", |c| c.counter.get() == c.i);
        for_all(counting)
            .example([increment(), increment(), increment(), increment()])
            .check();
    }
}

mod support;

#[test]
fn the_failures_are_the_pages() {
    use support::Failing;
    support::failures(
        "following",
        &[
            Failing {
                name: "first",
                test: "the_counter_follows_its_model",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "pinned",
                test: "the_counter_follows_its_model_pinned",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}
