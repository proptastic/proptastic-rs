//! The trades and orders the domains guide draws.

use proptastic::{Arbitrary, SourceForm};

/// Which way a trade goes.
#[derive(Debug, Clone, Copy, PartialEq, Arbitrary, SourceForm)]
pub enum Side {
    Buy,
    Sell,
}

// snippet: trade-record
#[derive(Debug, Clone, Arbitrary, SourceForm)]
pub struct Trade {
    pub symbol: String,
    pub side: Side,
    pub quantity: i32,
    pub price_in_cents: i32,
}

impl Trade {
    pub fn value_in_cents(&self) -> i32 {
        self.quantity * self.price_in_cents
    }
}
// end snippet

// snippet: order
/// An order to buy: at whatever the market asks, or at a limit or less.
#[derive(Debug, Clone, Arbitrary, SourceForm)]
pub enum Order {
    Market {
        symbol: String,
        quantity: i32,
    },
    Limit {
        symbol: String,      // what to buy
        quantity: i32,       // how many shares
        limit_in_cents: i32, // the most it pays a share
    },
}

impl Order {
    pub fn symbol(&self) -> &str {
        match self {
            Order::Market { symbol, .. } => symbol,
            Order::Limit { symbol, .. } => symbol,
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Order::Market { symbol, quantity } => {
                format!("buy {quantity} {symbol} at market")
            }
            Order::Limit {
                symbol,
                quantity,
                limit_in_cents,
            } => {
                let shares = format!("{quantity} {symbol}");
                format!("buy {shares} at {limit_in_cents} cents or less")
            }
        }
    }
}
// end snippet
