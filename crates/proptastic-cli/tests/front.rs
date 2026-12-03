//! The `proptastic` binary as a person runs it: what it prints where, and how it exits.
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::process::{Command, Output};

fn proptastic(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_proptastic"))
        .args(args)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn the_version_and_the_help_are_on_stdout() {
    let version = proptastic(&["--version"]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        text(&version.stdout),
        format!("proptastic {}\n", env!("CARGO_PKG_VERSION"))
    );
    let help = proptastic(&["--help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(text(&help.stdout).contains("\nExit codes:\n"));
    assert_eq!(text(&help.stderr), "");
}

#[test]
fn a_command_it_doesnt_take_yet_exits_2_on_stderr() {
    let refused = proptastic(&["fuzz", "--for=30m"]);
    assert_eq!(refused.status.code(), Some(2));
    assert_eq!(text(&refused.stdout), "");
    assert!(
        text(&refused.stderr).starts_with("proptastic: proptastic has no command fuzz."),
        "{}",
        text(&refused.stderr)
    );
}
