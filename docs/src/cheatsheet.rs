//! The cheatsheet's code: a bank whose withdrawal lets a balance go below zero, as steps from a
//! trait; a counter whose `next` reads and writes under its lock but not in one hold; and a tally
//! that does the same across an `.await`, over tokio's lock.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use proptastic::step_builder;
use proptastic::sync::Mutex;

// snippet: cheatsheet-step-builder
#[step_builder]
pub trait Banking {
    #[handle("account")]
    fn open(&mut self) -> u64;

    fn deposit(&mut self, #[handle("account")] to: u64, n: i64);

    fn withdraw(&mut self, #[handle("account")] from: u64, n: i64);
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

    fn deposit(&mut self, to: u64, n: i64) {
        *self.balances.entry(to).or_default() += n;
    }

    fn withdraw(&mut self, from: u64, n: i64) {
        *self.balances.entry(from).or_default() -= n;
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

/// A tally tasks share, behind tokio's lock, as `proptastic::tokio` has it so each `lock().await`
/// is a point: `next` reads under it, lets go, then writes.
#[derive(Debug, Default)]
pub struct Tally {
    count: proptastic::tokio::sync::Mutex<u64>,
}

impl Tally {
    /// The next number, one more than the last.
    pub async fn next(&self) -> u64 {
        let seen = *self.count.lock().await;
        *self.count.lock().await = seen + 1;
        seen + 1
    }
}
