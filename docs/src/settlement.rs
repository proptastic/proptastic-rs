//! "A type from another library": a desk's settlement code, on another crate's dates.

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};

// snippet: foreign-settle
/// The next business day: a day on, and past a Saturday.
pub fn settle(trade: Date) -> Date {
    let mut next = trade + 1.day();
    if next.weekday() == Weekday::Saturday {
        next += 1.day();
    }
    next
}
// end snippet
