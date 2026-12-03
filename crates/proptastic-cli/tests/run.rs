//! `proptastic run` on a Gradle build, end to end: the binary runs the build's wrapper, and reads
//! what it left. The wrapper here is a stand-in that writes the files a real run of proptastic's
//! quickstart wrote (`tests/fixtures/quickstart`), its events stamped as started now, and records
//! the words and variables it was run with. What `run` prints is held to `docs/run.md`, whose
//! outputs were captured from that real run: `PROPTASTIC_DOCS_WRITE=1` writes them again.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The stand-in for Gradle: what a real run wrote, as if it ran now.
const WRAPPER: &str = r#"#!/bin/sh
printf '%s\n' "$@" > gradle-args.txt
printf '%s\n' "$PROPTASTIC_COMMANDS" "${PROPTASTIC_SEED:-}" "${PROPTASTIC_EVENTS:-unset}" \
  "${PROPTASTIC_TRIES:-}" > gradle-env.txt
echo "> Task :test"
if [ -n "$FAKE_RUN" ]; then
  mkdir -p build/proptastic
  cp -R "$FAKE_RUN"/. build/proptastic/
  for event in build/proptastic/events/*.json; do
    [ -f "$event" ] || continue
    [ -n "$FAKE_STALE" ] && continue
    sed 's/"started":"[^"]*"/"started":"2999-01-01T00:00:00.000Z"/' "$event" > "$event.new"
    mv "$event.new" "$event"
  done
fi
echo "BUILD ${FAKE_SAYS:-SUCCESSFUL}" >&2
exit "${FAKE_EXIT:-0}"
"#;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A Gradle build of its own for `name`, with the stand-in wrapper.
fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-run-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("settings.gradle.kts"),
        "rootProject.name = \"quickstart\"\n",
    )
    .unwrap();
    let wrapper = dir.join("gradlew");
    std::fs::write(&wrapper, WRAPPER).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

/// `proptastic` run in `dir` with `args`, the stand-in writing the files `run`, a fixture's name,
/// left, and exiting with `exit`.
fn proptastic(dir: &Path, args: &[&str], run: Option<&str>, env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args).current_dir(dir);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROPTASTIC_")) {
        command.env_remove(name);
    }
    for name in [
        "NO_COLOR",
        "FORCE_COLOR",
        "FAKE_RUN",
        "FAKE_EXIT",
        "FAKE_STALE",
        "FAKE_SAYS",
    ] {
        command.env_remove(name);
    }
    if let Some(run) = run {
        command.env("FAKE_RUN", fixtures().join(run));
    }
    command.envs(env.iter().copied());
    command.output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn lines(file: PathBuf) -> Vec<String> {
    std::fs::read_to_string(file)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

/// The output `docs/run.md` shows under `<!-- output: name -->`; with `PROPTASTIC_DOCS_WRITE=1`,
/// `now` is written there instead.
fn documented(name: &str, now: &str) {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/run.md");
    let text = std::fs::read_to_string(&page).unwrap();
    let marker = format!("<!-- output: {name} -->\n```text\n");
    let start = text.find(&marker).unwrap_or_else(|| panic!("no {marker}")) + marker.len();
    let end = start + text[start..].find("```\n").unwrap();
    if &text[start..end] == now {
        return;
    }
    let writing = std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some_and(|value| value == "1");
    assert!(
        writing,
        "docs/run.md's {name} isn't what proptastic run prints now (just docs-output):\n{now}"
    );
    std::fs::write(&page, format!("{}{now}{}", &text[..start], &text[end..])).unwrap();
}

/// The quickstart's three runs, as the docs show them: the first registers the property and
/// finds the counterexample, the rerun line runs it alone from the same seed, and once it's fixed,
/// it passes.
#[test]
fn the_quickstart_runs_as_the_docs_show() {
    let dir = project("quickstart");
    let failing = [("FAKE_EXIT", "1"), ("FAKE_SAYS", "FAILED")];
    let first = proptastic(
        &dir,
        &["run", "--format=full"],
        Some("quickstart/first"),
        &failing,
    );
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    documented("first", &text(&first.stdout));
    assert_eq!(lines(dir.join("gradle-args.txt")), ["test", "--rerun"]);
    assert_eq!(
        lines(dir.join("gradle-env.txt")),
        ["proptastic", "", "unset", ""]
    );
    let stderr = text(&first.stderr);
    assert!(stderr.starts_with("proptastic: running ./gradlew test --rerun\n> Task :test\n"));
    assert!(stderr.ends_with("BUILD FAILED\n"), "{stderr}");

    let rerun = [
        "run",
        "--only=SortTest#sortKeepsSize()",
        "--seed=0x2fc03457e2e24c2",
        "--format=full",
    ];
    let again = proptastic(&dir, &rerun, Some("quickstart/rerun"), &failing);
    assert_eq!(again.status.code(), Some(1), "{}", text(&again.stderr));
    documented("rerun", &text(&again.stdout));
    assert_eq!(
        lines(dir.join("gradle-args.txt")),
        ["test", "--rerun", "--tests", "SortTest.sortKeepsSize"]
    );
    assert_eq!(lines(dir.join("gradle-env.txt"))[1], "0x2fc03457e2e24c2");

    let fixed = proptastic(
        &dir,
        &["run", "--format=full"],
        Some("quickstart/passes"),
        &[],
    );
    assert_eq!(fixed.status.code(), Some(0), "{}", text(&fixed.stderr));
    documented("passes", &text(&fixed.stdout));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn concise_leaves_out_the_passes_and_jsonl_prints_the_events() {
    let dir = project("formats");
    let concise = proptastic(&dir, &["run"], Some("quickstart/passes"), &[]);
    assert_eq!(concise.status.code(), Some(0));
    assert!(text(&concise.stdout).starts_with(" Properties  ✓ 1 passed (1)\n"));
    let jsonl = proptastic(
        &dir,
        &["run", "--format=jsonl"],
        Some("quickstart/passes"),
        &[],
    );
    assert_eq!(jsonl.status.code(), Some(0));
    assert_eq!(text(&jsonl.stderr), "", "the build's output is kept back");
    let event: serde_json::Value = serde_json::from_str(text(&jsonl.stdout).trim()).unwrap();
    assert_eq!(event["reason"], "property-passed");
    assert_eq!(event["started"], "2999-01-01T00:00:00.000Z");
    let colored = proptastic(
        &dir,
        &["run", "--color=always"],
        Some("quickstart/passes"),
        &[],
    );
    assert!(text(&colored.stdout).contains("\x1b[32m✓\x1b[0m"));
    assert_eq!(lines(dir.join("gradle-env.txt"))[0], "proptastic");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_build_that_fails_before_any_property_is_host_failed() {
    let dir = project("broken");
    let broken = [("FAKE_EXIT", "1"), ("FAKE_SAYS", "FAILED")];
    let said = proptastic(&dir, &["run", "--format=jsonl"], None, &broken);
    assert_eq!(said.status.code(), Some(3));
    let stderr = text(&said.stderr);
    assert_eq!(
        stderr,
        "proptastic: the build failed before any property ran.\nIt exited with 1. Its last \
         lines:\n  > Task :test\n  BUILD FAILED\nTo see why, run it as proptastic did:\n  \
         ./gradlew test --rerun\n"
    );
    let event: serde_json::Value = serde_json::from_str(text(&said.stdout).trim()).unwrap();
    assert_eq!(event["code"], "host-failed");
    assert_eq!(event["exitCode"], 3);
    assert_eq!(event["help"][0]["command"], "./gradlew test --rerun");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_plain_test_failing_beside_passing_properties_is_host_failed_with_the_passes_said() {
    let dir = project("plain");
    let broken = [("FAKE_EXIT", "1")];
    let said = proptastic(&dir, &["run"], Some("quickstart/passes"), &broken);
    assert_eq!(said.status.code(), Some(3));
    assert!(text(&said.stdout).contains("✓ 1 passed (1)"));
    assert!(text(&said.stderr).contains(
        "proptastic: the build failed, and no property did: a test that isn't a property \
         failed, or the build did.\nIt exited with 1.\n"
    ));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_run_with_no_property_is_never_a_pass() {
    let dir = project("none");
    let said = proptastic(&dir, &["run"], None, &[]);
    assert_eq!(said.status.code(), Some(2));
    assert_eq!(
        text(&said.stderr).lines().last().unwrap(),
        "proptastic: ./gradlew test --rerun ran every test, and none was a property: no test \
         called forAll, so there's nothing for proptastic to run."
    );
    // Events from before this run aren't this run's.
    let stale = [("FAKE_STALE", "1")];
    proptastic(&dir, &["run"], Some("quickstart/passes"), &stale);
    let said = proptastic(&dir, &["run"], Some("quickstart/passes"), &stale);
    assert_eq!(said.status.code(), Some(2));
    assert!(
        text(&said.stderr)
            .contains("passed, and none of the properties chosen ran: SortTest#sortKeepsSize().")
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_property_that_didnt_run_is_said_beside_those_that_did() {
    let dir = project("partly");
    let manifest =
        std::fs::read_to_string(fixtures().join("quickstart/passes/properties.json")).unwrap();
    let line = manifest.lines().nth(1).unwrap();
    let other = line.replace("sortKeepsSize", "sortIsOrdered");
    let two = manifest.replace(line, &format!("{line},\n{other}"));
    let files = dir.join("build/proptastic");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("properties.json"), two).unwrap();
    let said = proptastic(&dir, &["run"], Some("quickstart/passes"), &[]);
    assert_eq!(said.status.code(), Some(0), "{}", text(&said.stderr));
    assert!(
        text(&said.stdout)
            .contains(" ! 1 property in the manifest didn't run: SortTest#sortIsOrdered()."),
        "{}",
        text(&said.stdout)
    );
    assert_eq!(
        lines(dir.join("gradle-args.txt")),
        [
            "test",
            "--rerun",
            "--tests",
            "SortTest.sortKeepsSize",
            "--tests",
            "SortTest.sortIsOrdered"
        ]
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn settings_reach_the_build_as_variables() {
    let dir = project("settings");
    let replay = proptastic(&dir, &["run", "--replay"], Some("quickstart/passes"), &[]);
    assert_eq!(replay.status.code(), Some(0));
    assert_eq!(lines(dir.join("gradle-env.txt"))[3], "0");
    let tries = proptastic(
        &dir,
        &["run", "--tries=7", "--", "--offline"],
        Some("quickstart/passes"),
        &[],
    );
    assert_eq!(tries.status.code(), Some(0));
    assert_eq!(lines(dir.join("gradle-env.txt"))[3], "7");
    assert_eq!(
        lines(dir.join("gradle-args.txt")).last().unwrap(),
        "--offline"
    );
    let both = proptastic(&dir, &["run", "--replay", "--tries=7"], None, &[]);
    assert_eq!(both.status.code(), Some(2));
    assert!(text(&both.stderr).contains("--replay runs no new tries"));
    let events = [("PROPTASTIC_EVENTS", "false")];
    proptastic(&dir, &["run"], Some("quickstart/passes"), &events);
    assert_eq!(lines(dir.join("gradle-env.txt"))[2], "unset");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_build_with_no_wrapper_and_no_gradle_is_said() {
    let dir = project("nowrapper");
    std::fs::remove_file(dir.join("gradlew")).unwrap();
    let said = proptastic(&dir, &["run"], None, &[("PATH", "")]);
    assert_eq!(said.status.code(), Some(2));
    assert!(
        text(&said.stderr).contains("there's no Gradle wrapper (gradlew) in it or above it"),
        "{}",
        text(&said.stderr)
    );
    std::fs::remove_dir_all(dir).ok();
}
