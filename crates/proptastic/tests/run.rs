//! A property as a test runs it: in a test binary of its own, under libtest, with the settings in
//! its environment. Each case runs one of the ignored tests below in a child process, as `cargo
//! test` would run it, and reads what libtest printed.

use std::process::{Command, Output};

use proptastic::{Domain, Source, for_all};

/// Any 64-bit number, one choice.
struct Numbers;

impl Domain<u64> for Numbers {
    fn draw(&self, source: &mut Source) -> u64 {
        source.choice(u64::MAX)
    }
}

/// Runs the ignored test `name` alone in a child process, under `variables` and no other
/// `PROPTASTIC_*` setting, and gives what it printed, both streams together.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn child(name: &str, variables: &[(&str, &str)]) -> (bool, String) {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args([name, "--exact", "--ignored", "--test-threads=1"]);
    // No setting but the case's, and no colour, so what it prints reads as plain text.
    let colour = [
        "NO_COLOR",
        "FORCE_COLOR",
        "CLICOLOR_FORCE",
        "CARGO_TERM_COLOR",
    ];
    for (key, _) in std::env::vars_os() {
        let name = key.to_string_lossy();
        if name.starts_with("PROPTASTIC_") || colour.contains(&&*name) {
            command.env_remove(key);
        }
    }
    // The files go where the tests' own do, no corpus is kept beside the sources, and no case
    // replays another's counterexample, unless the case says.
    let dir = std::env::temp_dir().join(format!("proptastic-run-{}", std::process::id()));
    command.env("PROPTASTIC_DIR", dir);
    command
        .env("PROPTASTIC_CORPUS", "off")
        .env("PROPTASTIC_REPLAY", "false");
    command.envs(variables.iter().copied());
    let Output {
        status,
        stdout,
        stderr,
    } = command.output().unwrap();
    let printed = String::from_utf8_lossy(&stdout).into_owned() + &String::from_utf8_lossy(&stderr);
    (status.success(), printed)
}

#[test]
#[ignore = "run by fails_quietly_until_the_property_fails, in a child process"]
fn fails_on_the_third_try() {
    let mut calls = 0;
    for_all(Numbers).seed(0x5eed).check(|_| {
        calls += 1;
        assert!(calls < 3, "call {calls}");
    });
}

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
        printed.contains(&format!("panicked at {}:", file!())),
        "{printed}"
    );
}

#[test]
#[ignore = "run by a_flaky_failure_says_so_and_isn_t_shrunk, in a child process"]
fn fails_once() {
    let mut calls = 0;
    for_all(Numbers).seed(0x5eed).check(|_| {
        calls += 1;
        assert!(calls != 3, "call {calls}");
    });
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
#[ignore = "run by the settings come from the environment, in a child process"]
fn fails_at_once() {
    for_all(Numbers).check(|_| fail("at once"));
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
#[ignore = "run by the tries come from the environment, in a child process"]
fn counts_its_tries() {
    let mut calls = 0;
    for_all(Numbers).tries(1_000).check(|_| calls += 1);
    assert_eq!(calls, 1_000, "calls");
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
#[ignore = "run by a blank setting counts as not set, in a child process"]
fn counts_its_tries_blank() {
    let mut calls = 0;
    for_all(Numbers).tries(6).check(|_| calls += 1);
    assert_eq!(calls, 6);
}

#[test]
fn a_blank_setting_counts_as_not_set() {
    let (passed, printed) = child(
        "counts_its_tries_blank",
        &[("PROPTASTIC_TRIES", " "), ("PROPTASTIC_SEED", "")],
    );
    assert!(passed, "{printed}");
}

/// Fails the try with `message`: a check that says it returns nothing, as a closure whose body is
/// only a `panic!` doesn't, its type falling back to `!` in edition 2024.
fn fail(message: &str) {
    panic!("{message}");
}
