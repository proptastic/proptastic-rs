//! "Stateful testing": a bank with a bug three steps deep, a purse, and a bank that numbers its
//! accounts as it opens them.

use std::collections::BTreeMap;
use std::fmt;

use proptastic::{SourceForm, step_builder};

use crate::bank::Bank;

// snippet: stateful-leaky-bank
/// A bank whose withdrawal checks what was ever paid in, not what's
/// there: after a transfer out, a withdrawal can pay out money the
/// account no longer has.
#[derive(Debug, Default)]
pub struct LeakyBank {
    balances: BTreeMap<String, i64>,
    paid_in: BTreeMap<String, i64>,
}

impl LeakyBank {
    pub fn deposit(&mut self, to: &str, amount: i64) {
        *self.balances.entry(to.to_string()).or_default() += amount;
        *self.paid_in.entry(to.to_string()).or_default() += amount;
    }

    pub fn withdraw(&mut self, from: &str, amount: i64) {
        if self.paid_in.get(from).copied().unwrap_or(0) >= amount {
            *self.balances.entry(from.to_string()).or_default() -= amount;
            *self.paid_in.entry(from.to_string()).or_default() -= amount;
        }
    }

    pub fn transfer(&mut self, from: &str, to: &str, amount: i64) {
        if self.balance(from) >= amount {
            *self.balances.entry(from.to_string()).or_default() -= amount;
            *self.balances.entry(to.to_string()).or_default() += amount;
        }
    }
    // end snippet

    pub fn balance(&self, name: &str) -> i64 {
        self.balances.get(name).copied().unwrap_or(0)
    }

    pub fn balances(&self) -> &BTreeMap<String, i64> {
        &self.balances
    }

    pub fn total(&self) -> i64 {
        self.balances.values().sum()
    }
}

// snippet: stateful-banking
/// The steps a bank takes: each method is one, named as it is.
#[step_builder]
pub trait Banking {
    fn deposit(&mut self, to: String, amount: i64);
    fn withdraw(&mut self, from: String, amount: i64);
    fn transfer(&mut self, from: String, to: String, amount: i64);
}
// end snippet

// snippet: stateful-accounts
/// The bank under test, and what each balance should be.
#[derive(Default)]
pub struct Accounts {
    pub bank: LeakyBank,
    pub model: Bank,
}

impl Banking for Accounts {
    fn deposit(&mut self, to: String, amount: i64) {
        self.bank.deposit(&to, amount);
        self.model.deposit(&to, amount);
    }

    fn withdraw(&mut self, from: String, amount: i64) {
        self.bank.withdraw(&from, amount);
        self.model.withdraw(&from, amount);
    }

    fn transfer(&mut self, from: String, to: String, amount: i64) {
        self.bank.transfer(&from, &to, amount);
        self.model.transfer(&from, &to, amount);
    }
}

impl Accounts {
    /// Whether the bank holds as much money as the model says.
    pub fn money_is_conserved(&self) -> bool {
        self.bank.total() == self.model.total()
    }

    /// Whether every balance in the bank is zero or more.
    pub fn none_below_zero(&self) -> bool {
        self.bank.balances().values().all(|cents| *cents >= 0)
    }
}

/// The bank's balances, `alice = -1, bob = 1`: what a failure shows
/// after its last step, with `.show()`.
impl fmt::Debug for Accounts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let balances: Vec<String> = (self.bank.balances().iter())
            .map(|(name, cents)| format!("{name} = {cents}"))
            .collect();
        f.write_str(&balances.join(", "))
    }
}
// end snippet

// snippet: stateful-purse
/// A purse that refuses a withdrawal of everything in it: it checks
/// `amount >= balance` where it means `amount > balance`.
#[derive(Debug, Default)]
pub struct Purse {
    balance: i64,
}

impl Purse {
    pub fn deposit(&mut self, amount: i64) {
        self.balance += amount;
    }

    pub fn withdraw(&mut self, amount: i64) -> bool {
        if amount >= self.balance {
            return false;
        }
        self.balance -= amount;
        true
    }

    pub fn balance(&self) -> i64 {
        self.balance
    }
}
// end snippet

// snippet: stateful-operation
/// One thing a customer asks the bank to do, done on the bank and its
/// model alike.
#[derive(Debug, Clone, SourceForm)]
pub enum Operation {
    Deposit {
        to: String,
        amount: i64,
    },
    Withdrawal {
        from: String,
        amount: i64,
    },
    Transfer {
        from: String,
        to: String,
        amount: i64,
    },
}

impl Operation {
    pub fn apply_to(self, accounts: &mut Accounts) {
        match self {
            Operation::Deposit { to, amount } => accounts.deposit(to, amount),
            Operation::Withdrawal { from, amount } => {
                accounts.withdraw(from, amount);
            }
            Operation::Transfer { from, to, amount } => {
                accounts.transfer(from, to, amount);
            }
        }
    }
}
// end snippet

// snippet: stateful-numbered-bank
/// A bank whose accounts are opened as they're needed, each with a
/// number of its own: a transfer reads both balances before it writes
/// either, so a transfer to the same account pays it twice.
#[derive(Debug, Default)]
pub struct NumberedBank {
    balances: BTreeMap<u64, i64>,
    next: u64,
}

impl NumberedBank {
    pub fn open(&mut self) -> u64 {
        self.next += 1;
        self.balances.insert(self.next, 0);
        self.next
    }

    pub fn deposit(&mut self, account: u64, amount: i64) {
        *self.balances.entry(account).or_default() += amount;
    }

    pub fn transfer(&mut self, from: u64, to: u64, amount: i64) {
        let from_balance = self.balances.get(&from).copied().unwrap_or(0);
        let to_balance = self.balances.get(&to).copied().unwrap_or(0);
        if from_balance >= amount {
            self.balances.insert(from, from_balance - amount);
            self.balances.insert(to, to_balance + amount);
        }
    }

    /// Closes the account, paying out what's in it.
    pub fn close(&mut self, account: u64) -> i64 {
        self.balances.remove(&account).unwrap_or(0)
    }
    // end snippet

    pub fn total(&self) -> i64 {
        self.balances.values().sum()
    }
}

// snippet: stateful-branching
/// A branch's steps: open keeps an account, the others draw one.
#[step_builder]
pub trait Branching {
    #[handle("account")]
    fn open(&mut self) -> u64;
    fn deposit(&mut self, #[handle("account")] account: u64, amount: i64);
    fn transfer(
        &mut self,
        #[handle("account")] from: u64,
        #[handle("account")] to: u64, // perhaps the same account
        amount: i64,
    );
}
// end snippet

// snippet: stateful-branch
/// The bank under test, and what it should hold: paid in, less paid out.
#[derive(Default)]
pub struct Branch {
    pub bank: NumberedBank,
    held: i64,
}

impl Branching for Branch {
    fn open(&mut self) -> u64 {
        self.bank.open()
    }

    fn deposit(&mut self, account: u64, amount: i64) {
        self.bank.deposit(account, amount);
        self.held += amount;
    }

    fn transfer(&mut self, from: u64, to: u64, amount: i64) {
        self.bank.transfer(from, to, amount);
    }
}

impl Branch {
    pub fn close(&mut self, account: u64) {
        self.held -= self.bank.close(account);
    }

    pub fn money_is_conserved(&self) -> bool {
        self.bank.total() == self.held
    }
}

impl fmt::Debug for Branch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let holds = self.bank.total();
        write!(f, "holds {holds}, should hold {}", self.held)
    }
}
// end snippet
