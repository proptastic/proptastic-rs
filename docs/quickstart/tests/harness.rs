//! A test with `harness = false`: its own `main`, where no test's name is seen, so the property
//! names itself with `.id(…)`. It checks the fixed sort, so it passes.

use proptastic::{for_all, integers, lists};
use sort::fixed::sort;

// snippet: frameworks-harness
fn main() {
    for_all(lists(integers::<i32>()))
        .id("sort_keeps_size")
        .check(|xs| assert_eq!(xs.len(), sort(&xs).len()));
}
// end snippet
