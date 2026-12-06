//! How many days a month has.

/// The days in `month`, 1 to 12, of a year that's a leap year when `leap` says.
pub fn days_in(month: u32, leap: bool) -> u32 {
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
