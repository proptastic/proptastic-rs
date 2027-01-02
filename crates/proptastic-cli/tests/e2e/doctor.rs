//! `proptastic doctor` end to end, on what a real run of a Gradle build left: the calendar
//! (`tests/fixtures/calendar`), with a few things put wrong. What it prints is held to
//! `docs/doctor.md`: `PROPTASTIC_DOCS_WRITE=1` writes it again. Each check is tested beside its
//! code (`src/doctor/tests.rs`).
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use regex::Regex;
use serde_json::Value;

/// A wrapper that says it ran: `doctor` runs nothing.
const WRAPPER: &str = "#!/bin/sh\ntouch ran.txt\n";

/// A Gradle build of its own, called `name`, with what the calendar's run left in it.
fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-doctor-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("build")).unwrap();
    std::fs::write(dir.join("settings.gradle.kts"), "").unwrap();
    std::fs::write(dir.join("gradlew"), WRAPPER).unwrap();
    let runs = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(dir.join("gradlew"), runs).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/calendar");
    copy(&fixture.join("files"), &dir.join("build/proptastic"));
    copy(&fixture.join("src"), &dir.join("src"));
    std::fs::canonicalize(dir).unwrap()
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// `proptastic doctor` with `args` in `dir`, its environment cleared of what would change its
/// answer.
fn doctor(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.arg("doctor").args(args).current_dir(dir);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROPTASTIC_")) {
        command.env_remove(name);
    }
    for name in ["NO_COLOR", "FORCE_COLOR", "CI", "TERM"] {
        command.env_remove(name);
    }
    command.envs(env.iter().copied());
    command.output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

/// The output `docs/doctor.md` shows; with `PROPTASTIC_DOCS_WRITE=1`, `now` is written there
/// instead.
fn documented(now: &str) {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/doctor.md");
    let text = std::fs::read_to_string(&page).unwrap();
    let marker = "<!-- output: found -->\n```text\n";
    let start = text.find(marker).unwrap() + marker.len();
    let end = start + text[start..].find("```\n").unwrap();
    if &text[start..end] == now {
        return;
    }
    let writing = std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some_and(|value| value == "1");
    assert!(
        writing,
        "docs/doctor.md isn't what proptastic doctor prints now (just docs-output):\n{now}"
    );
    std::fs::write(&page, format!("{}{now}{}", &text[..start], &text[end..])).unwrap();
}

#[test]
fn it_says_whats_wrong_and_runs_nothing() {
    let dir = project("found");
    let call = "class FeeTest { void t() { forAll(integers()); } }";
    std::fs::write(dir.join("src/test/java/calendar/FeeTest.java"), call).unwrap();
    let env = [("PROPTASTIC_TRIES", "1k"), ("PROPTASTIC_SEED", "0x5eed")];
    let found = doctor(&dir, &[], &env);
    assert_eq!(found.status.code(), Some(1), "{found:?}");
    assert!(found.stderr.is_empty(), "{found:?}");
    // the run's day is the same each time, and how long ago it was isn't
    let day = Regex::new(r"(?m)the run on .*$").unwrap();
    let said = stdout(&found);
    assert!(day.is_match(&said), "{said}");
    documented(&day.replace(&said, "the run on 3 December, 2 days ago"));
    assert!(!dir.join("ran.txt").exists(), "doctor ran the build");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn each_event_is_the_schemas() {
    let dir = project("events");
    let call = "class FeeTest { void t() { forAll(integers()).check(); } }";
    std::fs::write(dir.join("src/test/java/calendar/FeeTest.java"), call).unwrap();
    std::fs::create_dir_all(dir.join(".proptastic")).unwrap();
    std::fs::write(dir.join(".proptastic/proposals.yaml"), "proposals:\n  -\n").unwrap();
    let schema = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../proptastic-files/tests/schema/events-v1.json");
    let schema = std::fs::read_to_string(schema).unwrap();
    let schema = jsonschema::validator_for(&serde_json::from_str(&schema).unwrap()).unwrap();
    let said = stdout(&doctor(&dir, &["--format=jsonl"], &[]));
    let reasons: Vec<String> = said
        .lines()
        .map(|line| {
            let event: Value = serde_json::from_str(line).unwrap();
            let wrong: Vec<String> = schema.iter_errors(&event).map(|e| e.to_string()).collect();
            assert!(wrong.is_empty(), "{line}: {wrong:#?}");
            event["reason"].as_str().unwrap().to_string()
        })
        .collect();
    assert_eq!(
        reasons,
        ["doctor-finding", "doctor-finding", "doctor-finished"]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_build_with_nothing_to_run_it_is_refused() {
    let dir = project("unwrapped");
    std::fs::remove_file(dir.join("gradlew")).unwrap();
    let refused = doctor(&dir, &[], &[("PATH", "")]);
    assert_eq!(refused.status.code(), Some(2), "{refused:?}");
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(said.contains("there's no Gradle wrapper"), "{said}");
    std::fs::remove_dir_all(dir).unwrap();
}
