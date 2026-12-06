//! The properties fuzz searches, each in a process of its own.

use proptastic::{for_all, integers, lists};

#[test]
fn a_header_never_breaks_the_reader() {
    for_all(lists(integers::<u8>())).check(|bytes| {
        magic::blocks(&bytes);
    });
}

#[test]
fn a_header_is_read_the_same_twice() {
    for_all(lists(integers::<u8>())).check(|bytes| {
        assert_eq!(magic::is_header(&bytes), magic::is_header(&bytes));
    });
}
