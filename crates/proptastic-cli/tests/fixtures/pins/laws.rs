//! The laws, each ending a `for_all` chain, both broken: an email equal ignoring case but hashed
//! as written, and a priority ordered by a subtraction that wraps. For `tests/cargo.rs` to pin
//! each failure's three values after the `for_all(…)` line, as any pin goes (decision 172).

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

use proptastic::{Domain, SourceForm, for_all, integers, strings};

#[derive(Debug, SourceForm)]
struct Email(String);

impl PartialEq for Email {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for Email {}

impl Hash for Email {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, SourceForm)]
struct Priority(i32);

impl Ord for Priority {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.wrapping_sub(other.0).cmp(&0)
    }
}

#[test]
fn emails_are_equal_as_they_hash() {
    for_all(strings().from("aA@.").map(Email)).check_eq();
}

#[test]
fn priorities_are_ordered() {
    for_all(integers::<i32>().map(Priority)).check_ord();
}
