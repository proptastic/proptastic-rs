//! Code under test for the showcase: trades and their codec, positions,
//! a bank, medians, portfolios and text. Each bug the showcase finds on
//! purpose lives next to the code it breaks.

use std::collections::BTreeMap;

use proptastic::{Arbitrary, SourceForm};

// ------------------------------------------------------------------ trades

#[derive(Debug, Clone, Copy, PartialEq, Eq, Arbitrary)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, PartialEq, Eq, SourceForm)]
pub struct Trade {
    pub symbol: String,
    pub quantity: u64,
    pub side: Side,
}

/// `AAPL,100,B`.
pub fn encode(trade: &Trade) -> String {
    let side = match trade.side {
        Side::Buy => 'B',
        Side::Sell => 'S',
    };
    format!("{},{},{side}", trade.symbol, trade.quantity)
}

pub fn decode(line: &str) -> Option<Trade> {
    let mut parts = line.split(',');
    let symbol = parts.next()?.to_string();
    let quantity = parts.next()?.parse().ok()?;
    let side = match parts.next()? {
        "B" => Side::Buy,
        "S" => Side::Sell,
        _ => return None,
    };
    Some(Trade {
        symbol,
        quantity,
        side,
    })
}

/// The bug: a fixed-width quantity field that keeps three digits.
pub fn encode_narrow(trade: &Trade) -> String {
    let side = match trade.side {
        Side::Buy => 'B',
        Side::Sell => 'S',
    };
    format!("{},{},{side}", trade.symbol, trade.quantity % 1000)
}

/// Net position per symbol: buys add, sells subtract.
pub fn positions(trades: &[Trade]) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for t in trades {
        let signed = match t.side {
            Side::Buy => t.quantity as i64,
            Side::Sell => -(t.quantity as i64),
        };
        *out.entry(t.symbol.clone()).or_insert(0) += signed;
    }
    out
}

// -------------------------------------------------------------------- bank

#[derive(Debug, Clone, PartialEq, Eq, SourceForm)]
pub enum Op {
    Deposit { to: usize, amount: i64 },
    Withdraw { from: usize, amount: i64 },
    Transfer { from: usize, to: usize, amount: i64 },
}

impl Op {
    /// How much the bank's total changes when it accepts this.
    pub fn change(&self) -> i64 {
        match self {
            Op::Deposit { amount, .. } => *amount,
            Op::Withdraw { amount, .. } => -amount,
            Op::Transfer { .. } => 0,
        }
    }
}

pub struct Bank {
    balances: [i64; 2],
}

impl Bank {
    pub fn new(a: i64, b: i64) -> Self {
        Self { balances: [a, b] }
    }

    /// Applies `op` unless it would overdraw; says whether it did.
    pub fn apply(&mut self, op: &Op) -> bool {
        match *op {
            Op::Deposit { to, amount } => {
                self.balances[to] += amount;
                true
            }
            Op::Withdraw { from, amount } => {
                if self.balances[from] < amount {
                    return false;
                }
                self.balances[from] -= amount;
                true
            }
            Op::Transfer { from, to, amount } => {
                if self.balances[from] < amount {
                    return false;
                }
                self.balances[from] -= amount;
                self.balances[to] += amount;
                true
            }
        }
    }

    pub fn total(&self) -> i64 {
        self.balances.iter().sum()
    }

    pub fn balance(&self, account: usize) -> i64 {
        self.balances[account]
    }
}

// ----------------------------------------------------------------- sorting

pub fn sorted(xs: &[i32]) -> Vec<i32> {
    let mut out = xs.to_vec();
    out.sort();
    out
}

/// The bug: sorts through a set, which drops duplicates.
pub fn sorted_via_set(xs: &[i32]) -> Vec<i32> {
    xs.iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

// ----------------------------------------------------------------- medians

/// The lower median, by sorting: the reference.
pub fn median_reference(xs: &[i64]) -> i64 {
    let mut s = xs.to_vec();
    s.sort();
    s[(s.len() - 1) / 2]
}

/// The lower median, by selection: the fast one.
pub fn median_fast(xs: &[i64]) -> i64 {
    let mut s = xs.to_vec();
    let mid = (s.len() - 1) / 2;
    *s.select_nth_unstable(mid).1
}

// -------------------------------------------------------------- portfolios

#[derive(Debug, Clone, PartialEq, Eq, SourceForm)]
pub struct Portfolio {
    pub positions: Vec<i64>,
}

impl Portfolio {
    pub fn scaled_by(&self, k: i64) -> Portfolio {
        Portfolio {
            positions: self.positions.iter().map(|p| p * k).collect(),
        }
    }
}

pub fn gross_exposure(p: &Portfolio) -> i64 {
    p.positions.iter().map(|x| x.abs()).sum()
}

// -------------------------------------------------------------------- text

/// Collapses runs of whitespace to one space and trims the ends.
pub fn normalize_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
