//! A property as a test runs it: in a test binary of its own, under libtest, with the settings in
//! its environment. Each case runs one of the ignored tests below in a child process, as `cargo
//! test` would run it, and reads what libtest printed.

use std::process::{Command, Output};

use proptastic::{Domain, Source, for_all};

/// This file, as libtest names where its properties panicked.
const FILE: &str = file!();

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
#[ignore = "run by a_flaky_failure_says_so_and_isn_t_shrunk, in a child process"]
fn fails_once() {
    let mut calls = 0;
    for_all(Numbers).seed(0x5eed).check(|_| {
        calls += 1;
        assert!(calls != 3, "call {calls}");
    });
}

#[test]
#[ignore = "run by the settings come from the environment, in a child process"]
fn fails_at_once() {
    for_all(Numbers).check(|_| fail("at once"));
}

#[test]
#[ignore = "run by the tries come from the environment, in a child process"]
fn counts_its_tries() {
    let mut calls = 0;
    for_all(Numbers)
        .tries(1_000)
        .allow("nondeterministic", "counts its checks")
        .check(|_| calls += 1);
    assert_eq!(calls, 1_000, "calls");
}

#[test]
#[ignore = "run by a blank setting counts as not set, in a child process"]
fn counts_its_tries_blank() {
    let mut calls = 0;
    for_all(Numbers)
        .tries(6)
        .allow("nondeterministic", "counts its checks")
        .check(|_| calls += 1);
    assert_eq!(calls, 6);
}

/// Fails the try with `message`: a check that says it returns nothing, as a closure whose body is
/// only a `panic!` doesn't, its type falling back to `!` in edition 2024.
fn fail(message: &str) {
    panic!("{message}");
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
#[path = "run/e2e.rs"]
mod e2e;
