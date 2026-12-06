//! An account threads share, as proptastic.io's threads example has it: every read and write of
//! the balance holds the lock, yet a withdrawal checks, lets go, then takes. It takes its lock from
//! the test, as proptastic's, so the test can name it; code of your own would take
//! `proptastic::sync` by a cfg, as "Races in plain code" says.

use std::sync::atomic::{AtomicI64, Ordering};

use proptastic::sync::Mutex;

/// An account guarded by one lock, its balance in cents, read and written under the lock.
#[derive(Debug)]
pub struct SharedAccount {
    lock: Mutex<()>,
    balance: AtomicI64,
}

impl SharedAccount {
    /// An account opened with `balance`, guarded by `lock`.
    pub fn new(balance: i64, lock: Mutex<()>) -> Self {
        Self {
            lock,
            balance: AtomicI64::new(balance),
        }
    }

    /// Takes `amount` if the balance covers it, and says whether it did.
    pub fn withdraw(&self, amount: i64) -> bool {
        if !self.covers(amount) {
            return false;
        }
        self.take(amount);
        true
    }

    fn covers(&self, amount: i64) -> bool {
        let _held = self.lock.lock();
        self.balance.load(Ordering::SeqCst) >= amount
    }

    fn take(&self, amount: i64) {
        let _held = self.lock.lock();
        self.balance.fetch_sub(amount, Ordering::SeqCst);
    }

    /// Adds `amount`.
    pub fn deposit(&self, amount: i64) {
        let _held = self.lock.lock();
        self.balance.fetch_add(amount, Ordering::SeqCst);
    }

    /// The balance.
    pub fn balance(&self) -> i64 {
        let _held = self.lock.lock();
        self.balance.load(Ordering::SeqCst)
    }
}
