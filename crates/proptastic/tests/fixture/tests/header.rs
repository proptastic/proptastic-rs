//! The properties the end-to-end test arms a search for, one in a process.

use proptastic::{for_all, integers, lists};

#[test]
fn a_header_never_breaks_the_reader() {
    for_all(lists(integers::<u8>()))
        .check(|bytes| {
            search_fixture::blocks(&bytes);
        });
}

#[test]
fn a_reader_with_no_bug_is_searched_until_it_is_stopped() {
    for_all(lists(integers::<u8>()))
        .check(|bytes| {
            std::hint::black_box(search_fixture::is_header(&bytes));
        });
}
