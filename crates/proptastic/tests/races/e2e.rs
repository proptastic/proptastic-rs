//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_lost_update_is_found() {
    let said = found("counter::lost_update");
    assert!(
        said.contains("paused before it stores at counter.rs:"),
        "{said}"
    );
}

#[test]
fn a_type_locked_only_inside_each_method_is_found() {
    let said = found("account::locked_only_inside");
    assert!(said.contains("Mutex made at account.rs:"), "{said}");
}

#[test]
fn a_missing_lock_is_found() {
    found("tally::missing_lock");
}

#[test]
fn a_deadlock_through_two_mutexes_names_each_by_where_it_was_made() {
    let said = found("transfers::deadlock");
    assert!(said.starts_with("deadlock: thread"), "{said}");
}

#[test]
fn a_check_then_put_through_an_rwlock_is_found() {
    let said = found("registry::check_then_put");
    assert!(
        said.contains("the write lock of RwLock made at registry.rs:"),
        "{said}"
    );
}

#[test]
fn a_wait_checked_once_instead_of_in_a_loop_is_found() {
    let said = found("mailbox::wait_once");
    assert!(said.contains("no thread will give"), "{said}");
}

#[test]
fn a_lost_update_on_an_element_of_an_array_is_found() {
    let said = found("tallies::array_element");
    assert!(
        said.contains("paused before it stores at tallies.rs:"),
        "{said}"
    );
}

#[test]
fn a_deadlock_through_two_rwlocks_names_their_write_locks() {
    let said = found("books::write_lock_deadlock");
    assert!(
        said.contains("waits for the write lock of RwLock made at books.rs:"),
        "{said}"
    );
}

#[test]
fn a_step_that_panics_holding_a_lock_names_the_lock_it_poisoned() {
    let said = found("poisoned::poisoned");
    assert!(
        said.contains("poisons Mutex made at poisoned.rs:"),
        "{said}"
    );
}

#[test]
fn a_value_a_named_lock_guards_held_twice_is_found_and_names_the_lock() {
    let said = found("wallet::split_hold");
    assert!(said.contains("locks \"coins\""), "{said}");
    assert!(!said.contains("Mutex made at"), "{said}");
}

#[test]
fn the_pin_a_named_lock_s_race_prints_replays_it() {
    let raced = found("wallet::split_hold");
    let pinned = found("wallet::split_hold_pinned");
    assert!(
        raced.contains(
            ".example([\n        proptastic::thread([proptastic::step(\"deposit\", 1_i64)]),\n        \
             proptastic::thread([proptastic::step(\"deposit_in_two\", 1_i64)]),\n    ])"
        ),
        "{raced}"
    );
    assert!(pinned.contains("failed on example 1 of 1"), "{pinned}");
    let steps = |said: &str| {
        let (_, after) = said.split_once("steps:\n").unwrap();
        let till = after
            .find("\n  pin it:")
            .or(after.find("\n  saved:"))
            .unwrap();
        after[..till].to_string()
    };
    assert_eq!(steps(&pinned), steps(&raced));
}
