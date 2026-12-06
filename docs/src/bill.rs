//! A bill split between friends, as proptastic.io's first example has it: each pays a share, in
//! cents.

// snippet: bill
/// Each person's share of the bill, in cents.
pub fn split(total_in_cents: u64, people: u32) -> Vec<u64> {
    (0..people)
        .map(|_| total_in_cents / u64::from(people))
        .collect()
}
// end snippet
