//! A calendar that forgets every 400th year, as proptastic.io's model and how-sure examples have
//! it. `src/bin/leap-model.rs` is the rule it should follow, as a model.

// snippet: calendar
/// Every fourth year is a leap year, but a century isn't.
pub fn is_leap(year: u32) -> bool {
    year % 4 == 0 && year % 100 != 0
}
// end snippet

/// The calendar with the rule written whole.
pub mod fixed {
    // snippet: how-sure-fixed
    /// Every fourth year, but not a century, unless it's every 400th.
    pub fn is_leap(year: u32) -> bool {
        year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
    }
    // end snippet
}
