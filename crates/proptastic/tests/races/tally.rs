//! A missing lock: `add` holds the tally's lock while it reads and writes the total,
//! `add_unlocked` forgets it. With `add` alone, it passes.

use std::fmt::{self, Debug};

use crate::sync::Mutex;
use crate::sync::atomic::{AtomicI64, Ordering};
use proptastic::{SharedSteps, for_all, integers, shared_steps};

pub struct Tally {
    lock: Mutex<()>,
    total: AtomicI64,
}

impl Tally {
    fn new() -> Self {
        Self {
            lock: Mutex::new(()),
            total: AtomicI64::new(0),
        }
    }

    fn add(&self, amount: i64) {
        let _held = self.lock.lock().unwrap();
        self.add_unlocked(amount);
    }

    fn add_unlocked(&self, amount: i64) {
        let read = self.total.load(Ordering::SeqCst);
        self.total.store(read + amount, Ordering::SeqCst);
    }

    fn total(&self) -> i64 {
        self.total.load(Ordering::SeqCst)
    }
}

impl PartialEq for Tally {
    fn eq(&self, other: &Self) -> bool {
        self.total() == other.total()
    }
}

impl Debug for Tally {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "total {}", self.total())
    }
}

fn adds() -> SharedSteps<Tally> {
    let amounts = || integers::<i64>().at_least(1).at_most(9);
    shared_steps(Tally::new)
        .step("add", amounts(), |tally: &Tally, amount| tally.add(amount))
        .compared()
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn missing_lock() {
    let adds = adds().step(
        "add_unlocked",
        integers::<i64>().at_least(1).at_most(9),
        |tally: &Tally, amount| tally.add_unlocked(amount),
    );
    for_all(adds).threads(2).seed(1).check();
}

#[test]
fn a_locked_tally_passes() {
    for_all(adds()).threads(2).tries(10).seed(1).check();
}
