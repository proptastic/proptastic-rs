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

    // snippet: concurrency-account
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
    // end snippet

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

/// An account the threads share: [`SharedAccount`], or [`HeldAccount`], the fix.
pub trait Account {
    fn deposit(&self, amount: i64);
    fn withdraw(&self, amount: i64) -> bool;
    fn balance(&self) -> i64;
}

impl Account for SharedAccount {
    fn deposit(&self, amount: i64) {
        SharedAccount::deposit(self, amount);
    }

    fn withdraw(&self, amount: i64) -> bool {
        SharedAccount::withdraw(self, amount)
    }

    fn balance(&self) -> i64 {
        SharedAccount::balance(self)
    }
}

/// An account in a box, so a test can open one kind or another.
impl<A: Account + ?Sized> Account for Box<A> {
    fn deposit(&self, amount: i64) {
        (**self).deposit(amount);
    }

    fn withdraw(&self, amount: i64) -> bool {
        (**self).withdraw(amount)
    }

    fn balance(&self) -> i64 {
        (**self).balance()
    }
}

/// The fix: a withdrawal holds the lock from the check to the take.
#[derive(Debug)]
pub struct HeldAccount {
    lock: Mutex<()>,
    balance: AtomicI64,
}

impl HeldAccount {
    pub fn new(balance: i64, lock: Mutex<()>) -> Self {
        Self {
            lock,
            balance: AtomicI64::new(balance),
        }
    }
}

impl Account for HeldAccount {
    fn deposit(&self, amount: i64) {
        let _held = self.lock.lock();
        self.balance.fetch_add(amount, Ordering::SeqCst);
    }

    // snippet: concurrency-fix
    fn withdraw(&self, amount: i64) -> bool {
        let _held = self.lock.lock();
        if self.balance.load(Ordering::SeqCst) < amount {
            return false;
        }
        self.balance.fetch_sub(amount, Ordering::SeqCst);
        true
    }
    // end snippet

    fn balance(&self) -> i64 {
        let _held = self.lock.lock();
        self.balance.load(Ordering::SeqCst)
    }
}

/// An account that never checks: a withdrawal is always paid.
#[derive(Debug)]
pub struct TrustingAccount {
    lock: Mutex<()>,
    balance: AtomicI64,
}

impl TrustingAccount {
    pub fn new(balance: i64, lock: Mutex<()>) -> Self {
        Self {
            lock,
            balance: AtomicI64::new(balance),
        }
    }
}

impl Account for TrustingAccount {
    fn deposit(&self, amount: i64) {
        let _held = self.lock.lock();
        self.balance.fetch_add(amount, Ordering::SeqCst);
    }

    // snippet: concurrency-trusting
    fn withdraw(&self, amount: i64) -> bool {
        let _held = self.lock.lock();
        self.balance.fetch_sub(amount, Ordering::SeqCst);
        true
    }
    // end snippet

    fn balance(&self) -> i64 {
        let _held = self.lock.lock();
        self.balance.load(Ordering::SeqCst)
    }
}
