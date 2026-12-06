//! The `proptastic` binary as a person runs it: what it prints where, and how it exits.
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::{Path, PathBuf};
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

#[test]
fn this_repository_has_proptastic_whose_example_runs_on_cargo_later() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let said = proptastic(
        &[
            "example",
            "c0123abcd",
            &here.display().to_string(),
            "--format=agent",
        ],
        &[],
    );
    assert_eq!(said.status.code(), Some(2));
    let event: serde_json::Value = serde_json::from_str(text(&said.stdout).trim()).unwrap();
    assert_eq!(event["code"], "edition-not-released");
    assert_eq!(event["edition"], "rust");
    assert_eq!(
        event["message"],
        format!(
            "{} is a Rust project that depends on proptastic, and proptastic example doesn't run \
             on cargo yet: of proptastic's commands, run, explain, corpus and fuzz do. To run its properties:",
            here.display()
        )
    );
    let command = event["help"][0]["command"].as_str().unwrap_or_default();
    assert_eq!(command, format!("proptastic run {}", here.display()));
}
