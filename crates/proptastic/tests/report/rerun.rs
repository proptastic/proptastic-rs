//! The cases `report.rs` runs in child processes for the rerun line, colour and the agent format
//! (decisions 14, 16, 22 and 63): none fixes its seed in the chain, so each has a rerun line, and
//! `PROPTASTIC_SEED` gives the seed.

use std::cell::Cell;

use proptastic::{assume, booleans, for_all, integers, require};

/// This file, as the failures name it.
pub const FILE: &str = file!();
#[ignore = "a golden's case, run by its test in a child process; the README shows it"]
// snippet: readme-failing
#[test]
fn failing() {
    for_all(integers::<i32>()).check(|n| assert!(n.unsigned_abs() < 1_000, "{n} is too big"));
}
// end snippet

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn unhealthy() {
    for_all(integers::<u32>()).check(|number| assume(number % 64 == 0));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn too_rare() {
    for_all(integers::<u32>().at_least(1).at_most(1_000))
        .check(|number| require(10, number == 500, "five hundred"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn incomplete() {
    // The label comes up one try in 11, a hair above the threshold of 9% for 10%.
    let tries = Cell::new(0);
    for_all(booleans()).check(|_| {
        tries.set(tries.get() + 1);
        require(10, tries.get() % 11 == 0, "one in eleven");
    });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn rare() {
    // About one value in 10,000 fails, so a seed may find it thousands of tries in.
    for_all(integers::<u64>()).check(|n| assert!(n % 10_007 != 1_234, "{n} is the rare one"));
}
