//! The cases `report.rs` runs in child processes for what `classify`, `require` and the health
//! checks say: kept in a file of their own, so the lines their failures name move only when a case
//! does.

use std::cell::Cell;

use proptastic::{
    Domain, Source, assume, at_least, booleans, classify, for_all, integers, lists, require,
};

/// This file, as the failures name it.
pub const FILE: &str = file!();

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn classified() {
    for_all(lists(integers::<u8>()))
        .seed(0x5eed)
        .check(|bytes| {
            classify(bytes.is_empty(), "empty");
            classify(bytes.len() > 3, "long");
            assert!(bytes.len() < 5, "{} bytes", bytes.len());
        });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn too_rare() {
    for_all(integers::<u32>().at_least(1).at_most(1_000))
        .seed(0x5eed)
        .check(|number| {
            classify(number < 100, "under a hundred");
            require(10, number == 500, "five hundred");
            require(1, number > 990, "over 990");
        });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn incomplete() {
    // The label comes up one try in 11, a hair above the threshold of 9% for 10%.
    let tries = Cell::new(0);
    for_all(booleans()).seed(0x5eed).check(|_| {
        tries.set(tries.get() + 1);
        require(10, tries.get() % 11 == 0, "one in eleven");
    });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn unhealthy() {
    for_all(integers::<u32>())
        .seed(0x5eed)
        .check(|number| assume(number % 64 == 0));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn statistics_on_a_pass() {
    for_all(lists(integers::<u8>()))
        .seed(0x5eed)
        .check(|bytes| {
            classify(bytes.is_empty(), "empty");
            classify(bytes.len() > 3, "long");
            assume(bytes.len() != 1);
        });
}

/// A digit, drawn slowly: 60 ms each, so the window's twenty draws take over a second.
struct Slow;

impl Domain<u64> for Slow {
    fn draw(&self, source: &mut Source) -> u64 {
        std::thread::sleep(std::time::Duration::from_millis(60));
        source.choice(9)
    }
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn slow() {
    for_all(Slow).seed(0x5eed).tries(20).check(|_| {});
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn ordered_by_length() {
    // An order by length levels strings `==` tells apart: a warning, not a failure.
    proptastic::order_laws(proptastic::strings(), |x: &String, y: &String| {
        x.len().cmp(&y.len())
    })
    .example(("ab".into(), "ba".into(), "ab".into()))
    .check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn comes_and_goes() {
    // Its first 100 calls pass and every call after fails, as code reading a clock might.
    let calls = Cell::new(0);
    for_all(integers::<u32>()).seed(0x5eed).check(|_| {
        calls.set(calls.get() + 1);
        assert!(calls.get() <= 100, "call {} fails", calls.get());
    });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn comes_and_goes_allowed() {
    let calls = Cell::new(0);
    for_all(integers::<u32>())
        .seed(0x5eed)
        .allow(
            "nondeterministic",
            "it reads the clock, and a later run may fail",
        )
        .check(|_| {
            calls.set(calls.get() + 1);
            assert!(calls.get() <= 100, "call {} fails", calls.get());
        });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn shrinks_while_it_comes_and_goes() {
    // Fails when found and when replayed, then, while shrinking, only on every other call, as
    // code racing a thread might.
    let calls = Cell::new(0);
    let found = Cell::new(None);
    let numbers = lists(integers::<u32>()).of_size(at_least(8));
    for_all(numbers).seed(0x5eed).check(|numbers| {
        calls.set(calls.get() + 1);
        let at = *found.get().get_or_insert(calls.get());
        found.set(Some(at));
        let shrinking = calls.get() > at + 1;
        assert!(
            shrinking && calls.get() % 2 == 1,
            "{} numbers are too many",
            numbers.len()
        );
    });
}
