//! The cases `report.rs` runs in child processes for what steps on threads say (decisions 39, 40
//! and 109): kept in a file of their own, so the lines their failures name move only when a case
//! does.

use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use proptastic::sync::Mutex;
use proptastic::{
    Domain, SharedSteps, assume, elements, first, for_all, handles, integers, lock, record,
    shared_steps, step, thread,
};

/// This file, as the failures name it.
pub const FILE: &str = file!();

/// Two books, each with a lock; a move holds both, taking the one it moves from first.
struct Books {
    london: Mutex<()>,
    new_york: Mutex<()>,
}

impl Books {
    fn book(&self, name: &str) -> &Mutex<()> {
        if name == "London" {
            &self.london
        } else {
            &self.new_york
        }
    }
}

fn books() -> impl Domain<String> {
    elements(["London", "NewYork"]).map(str::to_string)
}

// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn moves() -> SharedSteps<Books> {
    shared_steps(|| Books {
        london: lock("London"),
        new_york: lock("NewYork"),
    })
    .step("move", (books(), books()), |books: &Books, (from, to)| {
        assume(from != to);
        let _from = books.book(&from).lock().unwrap();
        let _to = books.book(&to).lock().unwrap();
    })
}

/// An account shared by the threads that pay out of it.
struct Account {
    lock: Mutex<()>,
    balance: AtomicI64,
}

#[cfg(test)]
impl Account {
    fn new(balance: i64) -> Self {
        Self {
            lock: lock("account"),
            balance: AtomicI64::new(balance),
        }
    }

    fn balance(&self) -> i64 {
        self.balance.load(Ordering::SeqCst)
    }

    fn deposit(&self, amount: i64) {
        let _held = self.lock.lock().unwrap();
        self.balance.fetch_add(amount, Ordering::SeqCst);
    }

    /// Checks the balance covers `amount` under the lock, then takes it under the lock again.
    fn withdraw(&self, amount: i64) -> bool {
        let covered = {
            let _held = self.lock.lock().unwrap();
            self.balance() >= amount
        };
        if !covered {
            return false;
        }
        let _held = self.lock.lock().unwrap();
        self.balance.fetch_sub(amount, Ordering::SeqCst);
        true
    }

    /// Withdraws `amount` holding the lock from the check to the take.
    fn withdraw_held(&self, amount: i64) -> bool {
        let _held = self.lock.lock().unwrap();
        if self.balance() < amount {
            return false;
        }
        self.balance.fetch_sub(amount, Ordering::SeqCst);
        true
    }
}

fn amounts() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(100)
}

/// Deposits and withdrawals on an account opened with `balance`, which mustn't be overdrawn.
fn an_account(balance: i64, withdraw: fn(&Account, i64) -> bool) -> SharedSteps<Account> {
    shared_steps(move || Account::new(balance))
        .step("deposit", amounts(), |account: &Account, amount| {
            account.deposit(amount);
        })
        .step("withdraw", amounts(), move |account: &Account, amount| {
            withdraw(account, amount);
        })
        .invariant("never overdrawn", |account| account.balance() >= 0)
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn deadlock() {
    for_all(moves()).threads(2).seed(0x2).check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn overdrawn() {
    for_all(an_account(100, Account::withdraw))
        .threads(2)
        .seed(0x5eed)
        .check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn overdrawn_after_first() {
    for_all(an_account(0, Account::withdraw))
        .threads(2)
        .seed(0x5eed)
        .check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn threads_pinned() {
    for_all(an_account(0, Account::withdraw))
        .threads(2)
        .example([
            first([step("deposit", 100_i64)]),
            thread([step("withdraw", 60_i64)]),
            thread([step("withdraw", 60_i64)]),
        ])
        .tries(0)
        .check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn threads_pass() {
    for_all(an_account(100, Account::withdraw_held))
        .threads(2)
        .example([
            thread([step("withdraw", 60_i64)]),
            thread([step("withdraw", 60_i64)]),
        ])
        .seed(0x5eed)
        .check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn race() {
    let withdrawals = shared_steps(|| Account::new(100)).step(
        "withdraw",
        amounts(),
        |account: &Account, amount| record(account.withdraw(amount)),
    );
    for_all(withdrawals).threads(2).seed(0x90).check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn threads_pass_twice() {
    for seed in [0x5eed, 0x5eee] {
        for_all(an_account(100, Account::withdraw_held))
            .threads(2)
            .seed(seed)
            .tries(20)
            .check();
    }
}

#[test]
#[ignore = "run beside alongside_second by its test, in one child process"]
fn alongside_first() {
    for_all(an_account(100, Account::withdraw_held))
        .threads(2)
        .tries(5)
        .check();
}

#[test]
#[ignore = "run beside alongside_first by its test, in one child process"]
fn alongside_second() {
    for_all(an_account(100, Account::withdraw_held))
        .threads(2)
        .tries(5)
        .check();
}

/// Three accounts of 100, opened in turn, paid out of by withdrawals that check, then take.
struct Branch {
    opened: AtomicUsize,
    accounts: Vec<Account>,
}

#[cfg(test)]
fn branch() -> SharedSteps<Branch> {
    let accounts = handles::<usize>("account");
    let opened = accounts.clone();
    let branch = || Branch {
        opened: AtomicUsize::new(0),
        accounts: (0..3).map(|_| Account::new(100)).collect(),
    };
    shared_steps(branch)
        .step("open", (), move |branch: &Branch, ()| {
            opened.keep(branch.opened.fetch_add(1, Ordering::SeqCst) % 3);
        })
        .step(
            "withdraw",
            (accounts, amounts()),
            |branch: &Branch, (account, amount)| {
                branch.accounts[account].withdraw(amount);
            },
        )
        .invariant("never overdrawn", |branch| {
            branch.accounts.iter().all(|account| account.balance() >= 0)
        })
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn handles_on_threads() {
    for_all(branch()).threads(2).seed(0x5eed).check();
}
