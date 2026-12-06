//! The cases `report.rs` runs in child processes for a property over another crate's type
//! (decision 127): `std`'s `Duration`, which the orphan rule keeps this crate from making a
//! `SourceForm`, written as its domain says, alone, in a list and in a tuple, and pinned from the
//! line the first printed.

use std::time::Duration;

use proptastic::{Domain, Writes, for_all, integers, lists};

/// This file, as the failures name it.
pub const FILE: &str = file!();

/// Durations of up to a second, in whole milliseconds, written as `Duration::from_millis(…)`.
fn durations() -> impl Writes<Duration> {
    integers::<u64>()
        .at_most(1_000)
        .map(Duration::from_millis)
        .written_as(|duration| format!("Duration::from_millis({})", duration.as_millis()))
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn foreign_written_as() {
    for_all(durations())
        .seed(0x5eed)
        .check(|timeout| assert!(timeout < Duration::from_millis(200), "too slow"));
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn foreign_in_a_list_and_a_tuple() {
    for_all((lists(durations()), integers::<u8>()))
        .seed(0x5eed)
        .check(|(waits, retries)| {
            let total: Duration = waits.iter().sum();
            assert!(
                total * u32::from(retries) < Duration::from_secs(1),
                "gave up"
            );
        });
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn foreign_pinned() {
    // `foreign_written_as`'s pin line, pasted.
    for_all(durations())
        .example(Duration::from_millis(200))
        .tries(0)
        .check(|timeout| assert!(timeout < Duration::from_millis(200), "too slow"));
}
