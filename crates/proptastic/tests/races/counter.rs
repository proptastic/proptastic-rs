//! A lost update: a count read, then written, with no lock between. And the count kept as it
//! should be, by a compare-and-swap loop, which passes.

use std::fmt::{self, Debug};

use crate::sync::atomic::{AtomicU64, Ordering};
use proptastic::{SharedSteps, for_all, shared_steps};

pub struct Counter {
    count: AtomicU64,
}

impl Counter {
    fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
        }
    }

    /// Reads the count, then writes it one more: another increment between is lost.
    fn increment(&self) {
        let read = self.count.load(Ordering::SeqCst);
        self.count.store(read + 1, Ordering::SeqCst);
    }

    /// Writes the count one more only if it's still what was read, else reads it again.
    fn increment_by_compare_and_swap(&self) {
        let mut read = self.count.load(Ordering::SeqCst);
        while let Err(now) =
            self.count
                .compare_exchange(read, read + 1, Ordering::SeqCst, Ordering::SeqCst)
        {
            read = now;
        }
    }

    fn count(&self) -> u64 {
        self.count.load(Ordering::SeqCst)
    }
}

impl PartialEq for Counter {
    fn eq(&self, other: &Self) -> bool {
        self.count() == other.count()
    }
}

impl Debug for Counter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "count {}", self.count())
    }
}

fn increments(increment: fn(&Counter)) -> SharedSteps<Counter> {
    shared_steps(Counter::new)
        .step("increment", (), move |counter: &Counter, ()| {
            increment(counter)
        })
        .compared()
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn lost_update() {
    for_all(increments(Counter::increment))
        .threads(2)
        .seed(1)
        .check();
}

#[test]
fn a_compare_and_swap_loop_passes() {
    for_all(increments(Counter::increment_by_compare_and_swap))
        .threads(2)
        .tries(10)
        .seed(1)
        .check();
}
