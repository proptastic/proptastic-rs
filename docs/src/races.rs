//! "Races in plain code": a counter and two books written as anyone writes them, over std's
//! types, which take `proptastic::sync`'s in their place by `cfg(proptastic)` (on for this crate,
//! by its build script), so steps on threads can switch inside them.
#![allow(
    clippy::unwrap_used,
    reason = "plain code, as it's written: a poisoned lock panics on"
)]

// snippet: plain-cfg
#[cfg(proptastic)]
use proptastic::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};
#[cfg(not(proptastic))]
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};
// end snippet

// snippet: plain-counter
/// A count that threads share, read and then written, with no lock between.
#[derive(Debug, Default)]
pub struct Counter {
    count: AtomicU64,
}

impl Counter {
    /// Adds one.
    pub fn increment(&self) {
        let count = self.count.load(Ordering::SeqCst);
        self.count.store(count + 1, Ordering::SeqCst);
    }
    // end snippet

    /// The count.
    pub fn count(&self) -> u64 {
        self.count.load(Ordering::SeqCst)
    }
}

/// Counters are alike when their counts are.
impl PartialEq for Counter {
    fn eq(&self, other: &Self) -> bool {
        self.count() == other.count()
    }
}

// snippet: plain-transfers
/// Two books, each under its own lock.
#[derive(Debug)]
pub struct Transfers {
    london: Mutex<i64>,
    new_york: Mutex<i64>,
}

impl Transfers {
    /// Two books, at nothing.
    pub fn new() -> Self {
        Self {
            london: Mutex::new(0),
            new_york: Mutex::new(0),
        }
    }

    /// Moves one share between the books, locking them in the order given.
    pub fn move_one(&self, from_london: bool) {
        let (from, to) = if from_london {
            (&self.london, &self.new_york)
        } else {
            (&self.new_york, &self.london)
        };
        let mut from = from.lock().unwrap();
        let mut to = to.lock().unwrap();
        *from -= 1;
        *to += 1;
    }
}
// end snippet

impl Default for Transfers {
    fn default() -> Self {
        Self::new()
    }
}
