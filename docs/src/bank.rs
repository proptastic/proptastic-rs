//! The banks the docs' pages test: accounts by name, in cents, and what a customer asks of one.

use std::collections::BTreeMap;

use proptastic::SourceForm;

/// The bank: a transfer moves money only when the payer has it.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Bank {
    balances: BTreeMap<String, i64>,
}

impl Bank {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self, name: &str, balance: i64) {
        self.balances.insert(name.to_string(), balance);
    }

    pub fn balance(&self, name: &str) -> i64 {
        self.balances.get(name).copied().unwrap_or(0)
    }

    // snippet: transfer
    pub fn transfer(&mut self, from: &str, to: &str, amount: i64) {
        if self.balance(from) >= amount {
            *self.balances.entry(from.to_string()).or_default() -= amount;
            *self.balances.entry(to.to_string()).or_default() += amount;
        }
    }
    // end snippet

    pub fn deposit(&mut self, to: &str, amount: i64) {
        *self.balances.entry(to.to_string()).or_default() += amount;
    }

    pub fn withdraw(&mut self, from: &str, amount: i64) {
        if self.balance(from) >= amount {
            *self.balances.entry(from.to_string()).or_default() -= amount;
        }
    }

    pub fn total(&self) -> i64 {
        self.balances.values().sum()
    }
}

// snippet: transfer-record
#[derive(Debug, Clone, SourceForm)]
pub struct Transfer {
    pub from: String,
    pub to: String,
    pub amount: i64,
}

impl Transfer {
    pub fn apply_to(&self, bank: &mut Bank) {
        bank.transfer(&self.from, &self.to, self.amount);
    }
}
// end snippet

// snippet: operation
/// One thing a customer asks the bank to do.
#[derive(Debug, Clone, SourceForm)]
pub enum Operation {
    Deposit { to: String, amount: i64 },
    Withdrawal { from: String, amount: i64 },
    Transfer(Transfer),
}

impl Operation {
    pub fn apply_to(&self, bank: &mut Bank) {
        match self {
            Operation::Deposit { to, amount } => bank.deposit(to, *amount),
            Operation::Withdrawal { from, amount } => {
                bank.withdraw(from, *amount);
            }
            Operation::Transfer(transfer) => transfer.apply_to(bank),
        }
    }
}
// end snippet

/// The bank, keeping one percent of each transfer in an account of its own. Its bug: it charges
/// the fee rounded down and keeps it rounded to the nearest cent.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct BankWithAFee {
    balances: BTreeMap<String, i64>,
}

impl BankWithAFee {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self, name: &str, balance: i64) {
        self.balances.insert(name.to_string(), balance);
    }

    pub fn balance(&self, name: &str) -> i64 {
        self.balances.get(name).copied().unwrap_or(0)
    }

    // snippet: transfer-with-a-fee
    pub fn transfer(&mut self, from: &str, to: &str, amount: i64) {
        let charged = amount + amount / 100;
        if self.balance(from) >= charged {
            *self.balances.entry(from.to_string()).or_default() -= charged;
            *self.balances.entry(to.to_string()).or_default() += amount;
            let fee = (amount as f64 / 100.0).round() as i64;
            *self.balances.entry("fees".to_string()).or_default() += fee;
        }
    }
    // end snippet

    pub fn total(&self) -> i64 {
        self.balances.values().sum()
    }
}
