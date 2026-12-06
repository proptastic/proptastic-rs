//! A lock a step panics holding: poisoned, as std's is, and the step's panic is its own failure,
//! the interleaving saying which lock it poisoned (D5).

use crate::sync::Mutex;
use proptastic::{for_all, integers, shared_steps, step, thread};

/// This file, as the failure's `failed at:` names it.
pub const FILE: &str = file!();

pub struct Purse {
    coins: Mutex<u64>,
}

impl Purse {
    fn new() -> Self {
        Self {
            coins: Mutex::new(3),
        }
    }

    /// Spends `amount`, panicking, holding the lock, when there isn't enough.
    fn spend(&self, amount: u64) {
        let mut coins = self.coins.lock().unwrap();
        assert!(*coins >= amount, "only {} coins for {amount}", *coins);
        *coins -= amount;
    }
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn poisoned() {
    let spends = shared_steps(Purse::new).step(
        "spend",
        integers::<u64>().at_least(1).at_most(3),
        |purse: &Purse, amount| purse.spend(amount),
    );
    for_all(spends)
        .threads(2)
        .example([
            thread([step("spend", 2_u64)]),
            thread([step("spend", 2_u64)]),
        ])
        .tries(0)
        .check();
}
