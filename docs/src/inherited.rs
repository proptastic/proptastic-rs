//! "From code to design": the trading desk as the guide inherits it. An order is checked against
//! the position and executed later, so other orders' steps can run between one order's check and
//! its execution.

use std::collections::BTreeMap;

/// An order's state: [`Status::label`] is how the spec spells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    New,
    Approved,
    Rejected,
    Done,
}

impl Status {
    /// How the spec spells it: `"approved"`.
    pub fn label(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Done => "done",
        }
    }
}

/// The inherited desk.
#[derive(Debug)]
pub struct TradingDesk {
    quantity: i64,
    limit: i64,
    position: i64,
    statuses: BTreeMap<String, Status>,
    fills: Vec<String>,
}

impl TradingDesk {
    /// A desk at `start`, ordering `quantity` at a time up to `limit`.
    pub fn new(start: i64, quantity: i64, limit: i64) -> Self {
        Self {
            quantity,
            limit,
            position: start,
            statuses: BTreeMap::new(),
            fills: Vec::new(),
        }
    }

    // snippet: inherited-desk
    /// Approves a new order if it fits beside the position, else rejects it.
    pub fn check(&mut self, order: &str) {
        if self.status(order) == Status::New {
            let fits = self.position + self.quantity <= self.limit;
            let status = if fits {
                Status::Approved
            } else {
                Status::Rejected
            };
            self.statuses.insert(order.to_string(), status);
        }
    }

    /// Executes an approved order: the position takes its quantity.
    pub fn execute(&mut self, order: &str) {
        if self.status(order) == Status::Approved {
            self.position += self.quantity;
            self.statuses.insert(order.to_string(), Status::Done);
            self.fills.push(order.to_string());
        }
    }
    // end snippet

    /// An order's status.
    pub fn status(&self, order: &str) -> Status {
        self.statuses.get(order).copied().unwrap_or(Status::New)
    }

    /// The position.
    pub fn position(&self) -> i64 {
        self.position
    }

    /// The orders executed, in the order they were: the record reports read.
    pub fn fills(&self) -> &[String] {
        &self.fills
    }
}
