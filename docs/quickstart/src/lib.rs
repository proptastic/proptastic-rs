//! The quickstart's sort, and the sort it's fixed to.

// snippet: quickstart-sort
use std::collections::BTreeSet;

/// The numbers, smallest first.
pub fn sort(numbers: &[i32]) -> Vec<i32> {
    let set: BTreeSet<i32> = numbers.iter().copied().collect();
    set.into_iter().collect()
}
// end snippet

/// The sort as the quickstart fixes it.
pub mod fixed {
    // snippet: quickstart-sort-fixed
    /// The numbers, smallest first.
    pub fn sort(numbers: &[i32]) -> Vec<i32> {
        let mut sorted = numbers.to_vec();
        sorted.sort();
        sorted
    }
    // end snippet
}
