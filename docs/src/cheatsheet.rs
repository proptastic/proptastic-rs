//! The cheatsheet's code: a bank whose withdrawal lets a balance go below zero, as steps from a
//! trait, and a counter whose `next` reads and writes under its lock but not in one hold.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use proptastic::step_builder;
use proptastic::sync::Mutex;

// snippet: cheatsheet-step-builder
#[step_builder]
pub trait Banking {
    #[handle("account")]
    fn open(&mut self) -> u64;

    fn deposit(&mut self, #[handle("account")] account: u64, amount: i64);

    fn withdraw(&mut self, #[handle("account")] account: u64, amount: i64);
}
// end snippet

/// Accounts by number, each a balance in cents, that lets a withdrawal past the balance through.
#[derive(Default)]
pub struct Bank {
    balances: HashMap<u64, i64>,
}

impl Banking for Bank {
    fn open(&mut self) -> u64 {
        let account = self.balances.len() as u64 + 1;
        self.balances.insert(account, 0);
        account
    }

    fn deposit(&mut self, account: u64, amount: i64) {
        *self.balances.entry(account).or_default() += amount;
    }

    fn withdraw(&mut self, account: u64, amount: i64) {
        *self.balances.entry(account).or_default() -= amount;
    }
}

impl Bank {
    /// Whether every balance is zero or more.
    pub fn none_below_zero(&self) -> bool {
        self.balances.values().all(|balance| *balance >= 0)
    }
}

impl std::fmt::Debug for Bank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut accounts: Vec<_> = self.balances.iter().collect();
        accounts.sort();
        let shown: Vec<String> = accounts
            .iter()
            .map(|(account, balance)| format!("account {account} holds {balance}"))
            .collect();
        write!(f, "{}", shown.join(", "))
    }
}

/// A counter threads share, guarded by a lock: `next` reads under it, lets go, then writes.
pub struct Counter {
    lock: Mutex<()>,
    count: AtomicU64,
}

impl Counter {
    /// A counter at zero, guarded by `lock`.
    pub fn new(lock: Mutex<()>) -> Self {
        Self {
            lock,
            count: AtomicU64::new(0),
        }
    }

    /// The next number, one more than the last.
    pub fn next(&self) -> u64 {
        let seen = {
            let _held = self.lock.lock();
            self.count.load(Ordering::SeqCst)
        };
        let _held = self.lock.lock();
        self.count.store(seen + 1, Ordering::SeqCst);
        seen + 1
    }
}
