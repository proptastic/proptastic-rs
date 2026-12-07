//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn fails_quietly_until_the_property_fails() {
    // Not shrunk, so the message is the third call's, as it was found.
    let (passed, printed) = child("fails_on_the_third_try", &[("PROPTASTIC_SHRINK", "false")]);
    assert!(!passed, "{printed}");
    assert_eq!(printed.matches("panicked at").count(), 1, "{printed}");
    assert!(
        printed.contains("call 3\n\nfails_on_the_third_try failed after 3 tries (seed 0x5eed)"),
        "{printed}"
    );
    // libtest's `panicked at` names the property's `.check(` line, not the library's.
    assert!(
        printed.contains(&format!("panicked at {FILE}:")),
        "{printed}"
    );
}

#[test]
fn a_flaky_failure_says_so_and_isn_t_shrunk() {
    let (passed, printed) = child("fails_once", &[]);
    assert!(!passed, "{printed}");
    assert_eq!(printed.matches("panicked at").count(), 1, "{printed}");
    assert!(
        printed.contains(
            "call 3\n\nfails_once failed on try 3, then passed when that input ran again (seed \
             0x5eed)\n  counterexample: 18\n"
        ),
        "{printed}"
    );
    assert!(
        printed.contains(
            "\n  ! flaky: the same input passed and failed, so the result depends on more than \
             the input:\n    time, shared state, threads or iteration order. A pinned example \
             will be flaky too.\n"
        ),
        "{printed}"
    );
}

#[test]
fn the_seed_comes_from_the_environment() {
    let (_, printed) = child("fails_at_once", &[("PROPTASTIC_SEED", "0xf00d")]);
    assert!(
        printed.contains("at once\n\nfails_at_once failed after 1 try (seed 0xf00d)"),
        "{printed}"
    );
}

#[test]
fn a_bad_setting_in_the_environment_is_said() {
    let (passed, printed) = child("fails_at_once", &[("PROPTASTIC_SEED", "12345")]);
    assert!(!passed);
    assert!(
        printed.contains("proptastic: PROPTASTIC_SEED is 12345, which isn't a seed."),
        "{printed}"
    );
}

#[test]
fn the_tries_come_from_the_environment() {
    let (passed, printed) = child("counts_its_tries", &[("PROPTASTIC_TRIES", "4")]);
    assert!(!passed, "{printed}");
    assert!(
        printed.contains("calls\n  left: 4\n right: 1000"),
        "{printed}"
    );
}

#[test]
fn a_blank_setting_counts_as_not_set() {
    let (passed, printed) = child(
        "counts_its_tries_blank",
        &[("PROPTASTIC_TRIES", " "), ("PROPTASTIC_SEED", "")],
    );
    assert!(passed, "{printed}");
}
