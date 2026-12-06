//! A calendar that forgets every 400th year, as proptastic.io's model and how-sure examples have
//! it. `src/bin/leap-model.rs` is the rule it should follow, as a model.

// snippet: calendar
/// Every fourth year is a leap year, but a century isn't.
pub fn is_leap(year: u32) -> bool {
    year.is_multiple_of(4) && !year.is_multiple_of(100)
}
// end snippet
