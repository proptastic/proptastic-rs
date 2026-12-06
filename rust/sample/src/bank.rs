//! Two accounts; a transfer moves money only if the payer has it.

pub struct Bank {
    a: i64,
    b: i64,
}

impl Bank {
    pub fn new(a: i64, b: i64) -> Self {
        Self { a, b }
    }

    pub fn transfer(&mut self, amount: i64) -> bool {
        if amount <= 0 || self.a < amount {
            return false;
        }
        self.a -= amount;
        self.b += amount;
        true
    }

    pub fn a(&self) -> i64 {
        self.a
    }

    pub fn b(&self) -> i64 {
        self.b
    }
}
