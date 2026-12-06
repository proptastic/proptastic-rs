//! A balance a named lock guards, from `lock_of`: `deposit` reads and writes the coins under one
//! hold of their lock, `deposit_in_two` reads them under one hold and writes under another, so a
//! deposit between the two is lost. With `deposit` alone, it passes; and the pin the race prints
//! fails the same way when it's replayed, naming the lock by its name.

use std::fmt::{self, Debug};

use crate::sync::Mutex;
use proptastic::{SharedSteps, for_all, integers, lock_of, shared_steps, step, thread};

pub struct Wallet {
    coins: Mutex<i64>,
}

impl Wallet {
    fn new() -> Self {
        Self {
            coins: lock_of("coins", 0),
        }
    }

    fn deposit(&self, amount: i64) {
        *self.coins.lock().unwrap() += amount;
    }

    fn deposit_in_two(&self, amount: i64) {
        let read = *self.coins.lock().unwrap();
        *self.coins.lock().unwrap() = read + amount;
    }

    fn coins(&self) -> i64 {
        *self.coins.lock().unwrap()
    }
}

impl PartialEq for Wallet {
    fn eq(&self, other: &Self) -> bool {
        self.coins() == other.coins()
    }
}

impl Debug for Wallet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} in the wallet", self.coins())
    }
}

fn deposits() -> SharedSteps<Wallet> {
    let amounts = || integers::<i64>().at_least(1).at_most(9);
    shared_steps(Wallet::new)
        .step("deposit", amounts(), |wallet: &Wallet, amount| {
            wallet.deposit(amount);
        })
        .compared()
}

fn split_deposits() -> SharedSteps<Wallet> {
    deposits().step(
        "deposit_in_two",
        integers::<i64>().at_least(1).at_most(9),
        |wallet: &Wallet, amount| wallet.deposit_in_two(amount),
    )
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn split_hold() {
    for_all(split_deposits()).threads(2).seed(1).check();
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn split_hold_pinned() {
    for_all(split_deposits())
        .threads(2)
        .example([
            thread([step("deposit", 1_i64)]),
            thread([step("deposit_in_two", 1_i64)]),
        ])
        .tries(0)
        .check();
}

#[test]
fn a_wallet_held_once_a_deposit_passes() {
    for_all(deposits()).threads(2).tries(10).seed(1).check();
}
