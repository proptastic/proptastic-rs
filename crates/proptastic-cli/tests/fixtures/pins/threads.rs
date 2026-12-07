//! A bank whose withdrawals check the balance, then take, letting go of the lock between, so two
//! threads overdraw an account the first steps opened: for `tests/cargo.rs` to pin its steps,
//! with `first`, `thread`, `step` and `handle`, in a test that has no `use` for them.

use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use proptastic::sync::Mutex;
use proptastic::{for_all, handles, integers, lock, shared_steps};

struct Bank {
    lock: Mutex<()>,
    opened: AtomicUsize,
    balances: [AtomicI64; 4],
}

impl Bank {
    fn new() -> Self {
        Self {
            lock: lock("bank"),
            opened: AtomicUsize::new(0),
            balances: Default::default(),
        }
    }

    fn open(&self) -> usize {
        let account = self.opened.fetch_add(1, Ordering::SeqCst) % 4;
        self.balances[account].store(100, Ordering::SeqCst);
        account
    }

    fn withdraw(&self, account: usize, amount: i64) {
        let balance = &self.balances[account];
        let covered = {
            let _held = self.lock.lock().unwrap();
            balance.load(Ordering::SeqCst) >= amount
        };
        if covered {
            let _held = self.lock.lock().unwrap();
            balance.fetch_sub(amount, Ordering::SeqCst);
        }
    }
}

#[test]
fn withdrawals_never_overdraw() {
    let accounts = handles::<usize>("account");
    let opened = accounts.clone();
    let amounts = integers::<i64>().at_least(1).at_most(100);
    let steps = shared_steps(Bank::new)
        .step("open", (), move |bank: &Bank, ()| {
            opened.keep(bank.open());
        })
        .step(
            "withdraw",
            (accounts, amounts),
            |bank: &Bank, (account, amount)| bank.withdraw(account, amount),
        )
        .invariant("never overdrawn", |bank| {
            let balances = bank.balances.iter();
            balances
                .map(|balance| balance.load(Ordering::SeqCst))
                .all(|cents| cents >= 0)
        });
    for_all(steps).threads(2).seed(0x5eed).tries(200).check();
}
