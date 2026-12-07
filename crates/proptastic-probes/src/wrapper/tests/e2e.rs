//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn rustc_runs_with_the_flags_after_an_instrumented_crates_arguments() {
    let command = rustc(args("rustc --crate-name parser --crate-type lib")).unwrap();

    assert_eq!(command.get_program(), "rustc");
    let given: Vec<_> = command.get_args().collect();
    assert_eq!(
        given[..4],
        ["--crate-name", "parser", "--crate-type", "lib"]
    );
    assert_eq!(given[4..], FLAGS);
}

#[test]
fn rustc_runs_as_it_was_for_a_crate_left_out() {
    let command = rustc(args("rustc -vV")).unwrap();

    assert_eq!(command.get_args().collect::<Vec<_>>(), ["-vV"]);
}

#[test]
fn without_rustc_there_is_nothing_to_run() {
    assert!(rustc(args("")).is_none());
}
