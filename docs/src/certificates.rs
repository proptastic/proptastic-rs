//! "Dates and times": the leap-day bug that took down Microsoft Azure on 29 February 2012.

use jiff::civil::{Date, date};

// snippet: valid-to
/// A year after it's issued: the same day and month, a year on.
pub fn valid_to(issued: Date) -> Date {
    let next_year = issued.year() + 1;
    date(next_year, issued.month(), issued.day())
}
// end snippet
