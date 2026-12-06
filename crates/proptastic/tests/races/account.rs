//! Locked only inside each method: the balance read under its lock, then taken under it again,
//! so two withdrawals can both be paid from what covers one.

use crate::sync::Mutex;
use proptastic::{for_all, integers, record, shared_steps};

pub struct Account {
    balance: Mutex<i64>,
}

impl Account {
    fn new() -> Self {
        Self {
            balance: Mutex::new(100),
        }
    }

    fn balance(&self) -> i64 {
        *self.balance.lock().unwrap()
    }

    fn take(&self, amount: i64) {
        *self.balance.lock().unwrap() -= amount;
    }

    /// Checks the balance covers `amount`, then takes it.
    fn withdraw(&self, amount: i64) -> bool {
        if self.balance() < amount {
            return false;
        }
        self.take(amount);
        true
    }
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn locked_only_inside() {
    let withdrawals = shared_steps(Account::new).step(
        "withdraw",
        integers::<i64>().at_least(1).at_most(100),
        |account: &Account, amount| record(account.withdraw(amount)),
    );
    for_all(withdrawals).threads(2).seed(1).check();
}
