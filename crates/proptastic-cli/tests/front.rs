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
fn run_on_maven_says_its_not_built_and_what_runs_the_properties_today() {
    let maven = project("maven", &["pom.xml"]);
    let shown = maven.display().to_string();
    let said = proptastic(&["run", &shown, "--seed=0x5eed"], &[]);
    assert_eq!(said.status.code(), Some(2));
    assert_eq!(text(&said.stdout), "");
    assert_eq!(
        text(&said.stderr),
        format!(
            "proptastic: proptastic run isn't built yet: it comes with proptastic for Java 1.0, \
             and this proptastic only reads the command line. Until then, run the properties as \
             the build runs its tests, in {shown}:\n  mvn test\n"
        )
    );
    std::fs::write(maven.join("mvnw"), "").unwrap();
    let said = proptastic(&["run", &shown], &[]);
    assert!(text(&said.stderr).ends_with(":\n  ./mvnw test\n"));
    let gradle = project("gradle", &["settings.gradle.kts", "gradlew"]);
    let explain = proptastic(
        &["explain", &gradle.display().to_string()],
        &[("PROPTASTIC_FORMAT", "jsonl")],
    );
    let event: serde_json::Value = serde_json::from_str(text(&explain.stdout).trim()).unwrap();
    assert_eq!(event["code"], "other");
    assert_eq!(event["edition"], "java");
    std::fs::remove_dir_all(gradle).ok();
    std::fs::remove_dir_all(maven).ok();
}

#[test]
fn this_repository_is_a_rust_project_which_waits_for_its_edition() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let said = proptastic(
        &["fuzz", &here.display().to_string(), "--format=agent"],
        &[],
    );
    assert_eq!(said.status.code(), Some(2));
    let event: serde_json::Value = serde_json::from_str(text(&said.stdout).trim()).unwrap();
    assert_eq!(event["code"], "edition-not-released");
    assert!(
        text(&said.stderr).contains("is a Rust project, by its Cargo.toml"),
        "{}",
        text(&said.stderr)
    );
}
