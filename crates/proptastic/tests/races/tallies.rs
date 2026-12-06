//! A lost update on an element of an array: the counts are an array of atomics, each read and
//! written as a count is, and the point is at the element's place, as at any other.

use std::fmt::{self, Debug};

use crate::sync::atomic::{AtomicU64, Ordering};
use proptastic::{for_all, shared_steps};

pub struct Tallies {
    counts: [AtomicU64; 2],
}

impl Tallies {
    fn new() -> Self {
        Self {
            counts: [AtomicU64::new(0), AtomicU64::new(0)],
        }
    }

    /// Reads the first count, then writes it one more.
    fn increment(&self) {
        let read = self.counts[0].load(Ordering::SeqCst);
        self.counts[0].store(read + 1, Ordering::SeqCst);
    }

    fn counts(&self) -> [u64; 2] {
        [
            self.counts[0].load(Ordering::SeqCst),
            self.counts[1].load(Ordering::SeqCst),
        ]
    }
}

impl PartialEq for Tallies {
    fn eq(&self, other: &Self) -> bool {
        self.counts() == other.counts()
    }
}

impl Debug for Tallies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "counts {:?}", self.counts())
    }
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn array_element() {
    let increments = shared_steps(Tallies::new)
        .step("increment", (), |tallies: &Tallies, ()| tallies.increment())
        .compared();
    for_all(increments).threads(2).seed(1).check();
}
