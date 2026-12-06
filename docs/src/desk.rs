//! "Follow a model": a trading desk whose decision is wrong at the edge, and the orders it decides.

use proptastic::SourceForm;
use serde::Serialize;

// snippet: follows-order
/// An order of `quantity` at a desk holding `held`, with its `limit`.
#[derive(Debug, Clone, SourceForm, Serialize)]
pub struct Order {
    pub held: i64,
    pub quantity: i64,
    pub limit: i64,
}
// end snippet

// snippet: follows-desk
/// A trading desk's decision: whether an order fits beside what's held,
/// within the limit.
pub fn can_execute(held: i64, quantity: i64, limit: i64) -> bool {
    held + quantity < limit
}
// end snippet
