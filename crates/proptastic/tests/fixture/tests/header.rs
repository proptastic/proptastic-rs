//! The properties the end-to-end test arms a search for, one in a process.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use proptastic::{for_all, integers, lists, shared_steps};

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

/// Stands in for a parser that never moves past its third byte.
#[test]
fn a_reader_that_never_returns_hangs() {
    for_all(lists(integers::<u8>()))
        .check(|bytes| {
            while std::hint::black_box(bytes.len()) >= 3 {
                std::thread::sleep(Duration::from_millis(5));
            }
        });
}

/// A schedule of slow steps takes longer than an input may, and has a deadline of its own. The
/// steps are quick on the test's own thread, where they're taken as they're drawn, with none.
#[test]
fn steps_that_take_a_while_are_no_hang() {
    let test = std::thread::current().id();
    let counted = shared_steps(|| AtomicU32::new(0))
        .step("count", integers::<u32>().at_most(9), move |total: &AtomicU32, by| {
            if std::thread::current().id() != test {
                std::thread::sleep(Duration::from_millis(300));
            }
            total.fetch_add(by, Ordering::SeqCst);
        });
    for_all(counted).threads(2).check();
}
