//! The banks the docs' pages test: accounts by name, in cents.

use std::collections::BTreeMap;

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
