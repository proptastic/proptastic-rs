//! The binary's tests, in a file of their own that `main.rs` declares, as `hexyl`'s are.

use proptastic::{at_most, for_all, integers, lists};

#[test]
fn a_line_shows_each_byte() {
    for_all(lists(integers::<u8>()).of_size(at_most(16))).check(|bytes| {
        let shown = super::line(&bytes);
        assert_eq!(shown.split_whitespace().count(), bytes.len());
    });
}
