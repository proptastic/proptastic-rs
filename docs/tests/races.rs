//! "Races in plain code": the counter's lost update and the books' deadlock, found inside code
//! that takes `proptastic::sync` by a cfg.

use docs::races::{Counter, Transfers};
use proptastic::{booleans, for_all, shared_steps};

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: plain-counter-property
#[test]
fn a_lost_update_is_found() {
    let increments = shared_steps(Counter::default)
        .step("increment", (), |counter: &Counter, ()| counter.increment())
        .compared();
    for_all(increments).threads(2).check();
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: plain-transfers-property
#[test]
fn a_deadlock_through_two_mutexes_is_found() {
    let moves = shared_steps(Transfers::new).step(
        "move_one",
        booleans(),
        |books: &Transfers, from_london| books.move_one(from_london),
    );
    for_all(moves).threads(2).check();
}
// end snippet

mod support;

#[test]
fn the_failures_are_the_pages() {
    let failing = |name, test| support::Failing {
        name,
        test,
        seed: "0x1",
        under: &[],
    };
    support::failures(
        "races",
        &[
            failing("lost-update", "a_lost_update_is_found"),
            failing("deadlock", "a_deadlock_through_two_mutexes_is_found"),
        ],
    );
}
