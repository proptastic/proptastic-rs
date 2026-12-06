//! "A type from another library": a desk's settlement code, on another crate's dates.

use chrono::{Datelike, Days, NaiveDate, Weekday};

// snippet: foreign-settle
/// The next business day: a day on, and past a Saturday.
pub fn settle(trade: NaiveDate) -> NaiveDate {
    let mut next = trade + Days::new(1);
    if next.weekday() == Weekday::Sat {
        next = next + Days::new(1);
    }
    next
}
// end snippet
