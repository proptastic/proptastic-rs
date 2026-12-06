//! The cases `report.rs` runs in child processes for what `.exhaustively()` and the explain phase
//! say (decisions 47 and 60): kept in a file of their own, so the lines their failures name move
//! only when a case does.

use proptastic::{assume, booleans, for_all, integers, lists, require};

/// This file, as the failures name it.
pub const FILE: &str = file!();

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn fails_for_any() {
    for_all((integers::<u32>().at_most(1_000), lists(booleans())))
        .seed(0x5eed)
        .check(|(cents, _)| assert!(cents < 100, "{cents} cents is too dear"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn fails_whatever_its_input() {
    for_all((integers::<u8>(), booleans()))
        .seed(0x5eed)
        .check(|_| -> () { panic!("never ready") });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn every_value_fails() {
    // The seed draws nothing, but the header says it, as every failure's does.
    for_all(integers::<u8>().at_least(1).at_most(10))
        .seed(0x5eed)
        .exhaustively()
        .check(|number| assert!(number < 7, "{number} is too many"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn too_many_values() {
    for_all(integers::<u32>()).exhaustively().check(|_| ());
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn every_value_passes() {
    for_all((booleans(), integers::<u8>().at_most(2)))
        .exhaustively()
        .check(|(_, number)| assume(number != 2));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn exact_share() {
    for_all(integers::<u8>().at_least(1).at_most(20))
        .seed(0x5eed)
        .exhaustively()
        .check(|number| require(10, number == 1, "one"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn few_values() {
    for_all(integers::<u8>().at_most(39))
        .seed(0x5eed)
        .check(|number| assert!(number < 40));
}
