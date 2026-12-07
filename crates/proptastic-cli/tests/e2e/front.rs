//! The `proptastic` binary as a person runs it: what it prints where, and how it exits.
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::PathBuf;
use std::process::{Command, Output};

fn proptastic(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROPTASTIC_")) {
        command.env_remove(name);
    }
    command.envs(env.iter().copied());
    command.output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A directory of its own for `name`, holding `files`, each empty.
fn project(name: &str, files: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-front-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for file in files {
        std::fs::write(dir.join(file), "").unwrap();
    }
    std::fs::canonicalize(dir).unwrap()
}

#[test]
fn the_version_and_the_help_are_on_stdout() {
    let version = proptastic(&["--version"], &[]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        text(&version.stdout),
        format!("proptastic {}\n", env!("CARGO_PKG_VERSION"))
    );
    let help = proptastic(&["--help"], &[]);
    assert_eq!(help.status.code(), Some(0));
    assert!(text(&help.stdout).contains("\nExit codes:\n"));
    assert_eq!(text(&help.stderr), "");
}

#[test]
fn fuzz_before_any_run_says_to_run_first_with_its_edition() {
    let gradle = project("gradle", &["settings.gradle.kts", "gradlew"]);
    let fuzz = proptastic(
        &["fuzz", &gradle.display().to_string()],
        &[("PROPTASTIC_FORMAT", "jsonl")],
    );
    assert_eq!(fuzz.status.code(), Some(2));
    assert!(
        text(&fuzz.stderr).starts_with(
            "proptastic: fuzz searches the properties a run has registered, and none has here yet."
        ),
        "{}",
        text(&fuzz.stderr)
    );
    let event: serde_json::Value = serde_json::from_str(text(&fuzz.stdout).trim()).unwrap();
    assert_eq!(event["code"], "other");
    assert_eq!(event["edition"], "java");
    std::fs::remove_dir_all(gradle).ok();
}

#[cfg(unix)]
#[test]
fn a_panic_is_said_as_proptastics_bug_with_where_to_report_it_and_exits_4() {
    use std::os::unix::ffi::OsStrExt as _;
    // An argument that isn't UTF-8 panics as the words are read, a panic no input should reach:
    // the hook says it as proptastic's bug.
    let bytes = std::ffi::OsStr::from_bytes(b"run \xff");
    let panicked = Command::new(env!("CARGO_BIN_EXE_proptastic"))
        .arg(bytes)
        .output()
        .unwrap();
    let said = text(&panicked.stderr);
    assert_eq!(panicked.status.code(), Some(4), "{said}");
    assert!(said.starts_with("proptastic: "), "{said}");
    assert!(
        said.contains("https://github.com/proptastic/proptastic-rs/issues"),
        "{said}"
    );
}
