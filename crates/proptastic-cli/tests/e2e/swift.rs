//! `proptastic` on a Swift package, end to end. Two ways:
//!
//! - A stand-in `swift` on the PATH, which writes the files a real run of `tests/fixtures/
//!   swift-ledger` wrote (`tests/fixtures/swift-runs`), its events stamped as started now, and
//!   records the words and variables it was run with: what the CLI asks SwiftPM, and what it reads
//!   back, anywhere these tests run.
//! - The real `swift`, 6.2 or later, on `tests/fixtures/swift-ledger`, which depends on
//!   proptastic's Swift library at one commit: that the words the CLI writes run the properties it
//!   chose, under SwiftPM. They run where `PROPTASTIC_TEST_SWIFT=required` asks, as CI's Swift
//!   job sets, and fail there without such a `swift`; elsewhere they don't run.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The stand-in for `swift`: what a real run wrote, as if it ran now, to `.build/proptastic`.
const SWIFT: &str = r#"#!/bin/sh
printf '%s\n' "$@" > swift-args.txt
printf '%s\n' "$PROPTASTIC_COMMANDS" "${PROPTASTIC_SEED:-}" "${PROPTASTIC_TRIES:-}" > swift-env.txt
echo "Building for debugging..."
if [ -n "$FAKE_RUN" ]; then
  mkdir -p .build/proptastic
  cp -R "$FAKE_RUN"/. .build/proptastic/
  for event in .build/proptastic/events/*.json; do
    [ -f "$event" ] || continue
    sed 's/"started":"[^"]*"/"started":"2999-01-01T00:00:00.000Z"/' "$event" > "$event.new"
    mv "$event.new" "$event"
  done
fi
echo "Test run with 2 tests in 1 suite ${FAKE_SAYS:-passed}." >&2
exit "${FAKE_EXIT:-0}"
"#;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A copy of the fixture's package of its own, called `name`, with a `bin` holding the stand-in
/// `swift`: its directory.
fn package(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-swift-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    copied(&fixtures().join("swift-ledger"), &dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    script(&dir.join("bin/swift"), SWIFT);
    std::fs::canonicalize(dir).unwrap()
}

/// Writes `text` to `file` as an executable script, by way of `sh`, so this process never holds
/// the file open for writing: a thread that writes a script itself has it open while another
/// forks, and the child's copy of the descriptor makes exec'ing it fail with "Text file busy".
fn script(file: &Path, text: &str) {
    use std::io::Write as _;
    let mut writer = Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(file)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = writer.stdin.take().unwrap();
    input.write_all(text.as_bytes()).unwrap();
    drop(input);
    assert!(writer.wait().unwrap().success(), "couldn't write {file:?}");
}

/// `from`'s files copied into `to`, but its `.build`.
fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if entry.file_name() == ".build" {
            continue;
        }
        if source.is_dir() {
            copied(&source, &target);
        } else {
            std::fs::copy(&source, &target).unwrap();
        }
    }
}

/// `proptastic` run in `dir` with `args` and the stand-in first on the PATH, writing the files of
/// `run`, a run's name in `swift-runs`, with `env` beside.
fn stand_in(dir: &Path, args: &[&str], run: Option<&str>, env: &[(&str, &str)]) -> Output {
    let mut command = proptastic(dir, args);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::iter::once(dir.join("bin")).chain(std::env::split_paths(&path));
    command.env("PATH", std::env::join_paths(dirs).unwrap());
    if let Some(run) = run {
        command.env("FAKE_RUN", fixtures().join("swift-runs").join(run));
    }
    command.envs(env.iter().copied());
    command.output().unwrap()
}

/// `proptastic` run in `dir` with `args`, none of this process's `PROPTASTIC_*` variables or
/// colour settings passed on.
fn proptastic(dir: &Path, args: &[&str]) -> Command {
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
        "FAKE_SAYS",
    ] {
        command.env_remove(name);
    }
    command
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

/// Each line of `stdout` as JSON.
fn json_lines(stdout: &[u8]) -> Vec<serde_json::Value> {
    text(stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The failing run's words: SwiftPM exits 1 when a test fails.
const FAILING: [(&str, &str); 2] = [("FAKE_EXIT", "1"), ("FAKE_SAYS", "failed")];

#[test]
fn a_first_run_runs_every_test_and_registers_the_properties() {
    let dir = package("first");
    let first = stand_in(&dir, &["run", "--format=jsonl"], Some("first"), &FAILING);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    assert_eq!(lines(dir.join("swift-args.txt")), ["test"]);
    assert_eq!(lines(dir.join("swift-env.txt")), ["proptastic", "", ""]);
    let events = json_lines(&first.stdout);
    assert_eq!(events[0]["reason"], "run-started");
    assert_eq!(events[0]["edition"], "swift");
    assert_eq!(events[0]["host"], "swiftpm");
    assert_eq!(events[0]["command"], "swift test");
    let last = events.last().unwrap();
    assert_eq!(last["reason"], "run-finished");
    assert_eq!((&last["passed"], &last["failed"]), (&2.into(), &1.into()));
    let failed: Vec<&serde_json::Value> = events
        .iter()
        .filter(|event| event["reason"] == "property-failed")
        .collect();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["pin"], ".example(1, 2)");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_later_run_chooses_each_property_by_its_anchored_filter() {
    let dir = package("later");
    stand_in(&dir, &["run"], Some("first"), &FAILING);
    let only = [
        "run",
        "--only=LedgerTests.Balances/sharesAreFair()",
        "--only=testTotalOfOne",
        "--seed=0x5eed",
        "--tries=7",
    ];
    let again = stand_in(&dir, &only, Some("first"), &FAILING);
    assert_eq!(again.status.code(), Some(1), "{}", text(&again.stderr));
    assert_eq!(
        lines(dir.join("swift-args.txt")),
        [
            "test",
            "--filter",
            r"LedgerTests.Balances/sharesAreFair\(",
            "--filter",
            "LedgerTests.LedgerCase/testTotalOfOne$"
        ]
    );
    assert_eq!(
        lines(dir.join("swift-env.txt")),
        ["proptastic", "0x5eed", "7"]
    );
    let stderr = text(&again.stderr);
    assert!(
        stderr.starts_with(
            "proptastic: running swift test --filter 'LedgerTests.Balances/sharesAreFair\\(' \
             --filter 'LedgerTests.LedgerCase/testTotalOfOne$'\n"
        ),
        "{stderr}"
    );
    let summary = text(&again.stdout);
    assert!(summary.contains("sharesAreFair()"), "{summary}");
    assert!(summary.contains("pin it: .example(1, 2)"), "{summary}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_package_with_no_swift_on_the_path_is_said() {
    let dir = package("no-swift");
    std::fs::remove_file(dir.join("bin/swift")).unwrap();
    let said = proptastic(&dir, &["run"])
        .env("PATH", dir.join("bin"))
        .output()
        .unwrap();
    assert_eq!(said.status.code(), Some(2));
    assert_eq!(
        text(&said.stderr),
        format!(
            "proptastic: {} is a Swift package, by its Package.swift, and there's no swift on the \
             PATH to run its tests with. Put Swift's toolchain on the PATH, as swift.org's \
             installer or Xcode does, and run again.\n",
            dir.display()
        )
    );
    std::fs::remove_dir_all(dir).ok();
}

/// Whether the tests of the real `swift` run here: where `PROPTASTIC_TEST_SWIFT` asks for them,
/// as CI's Swift job does, and then there must be a `swift` 6.2 or later, the oldest the library
/// builds with, on the PATH. Each builds the package and the library, minutes a run, so
/// elsewhere, as under mutastic, where a runner may have a swift, they don't run.
fn swift_here() -> bool {
    if std::env::var_os("PROPTASTIC_TEST_SWIFT").is_none_or(|value| value != "required") {
        return false;
    }
    let said = Command::new("swift").arg("--version").output();
    let version = said.ok().map(|said| text(&said.stdout)).unwrap_or_default();
    let found = version
        .split_once("Swift version ")
        .and_then(|(_, rest)| {
            let mut numbers = rest.split(['.', ' ', '-']).map(str::parse::<u32>);
            Some((numbers.next()?.ok()?, numbers.next()?.ok()?))
        })
        .is_some_and(|release| release >= (6, 2));
    assert!(
        found,
        "PROPTASTIC_TEST_SWIFT=required, and there's no swift 6.2 or later on the PATH: {version}"
    );
    true
}

/// A copy of the fixture's package of its own, called `name`, for the real `swift`, kept between
/// runs so the library builds once: its directory, without the files of a run before.
fn real(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("swift-ledger")
        .join(name);
    copied(&fixtures().join("swift-ledger"), &dir);
    std::fs::remove_dir_all(dir.join(".build/proptastic")).ok();
    std::fs::remove_dir_all(dir.join(".proptastic")).ok();
    std::fs::canonicalize(dir).unwrap()
}

/// `proptastic` run in `dir` with `args`, by the real `swift`.
fn swift(dir: &Path, args: &[&str]) -> Output {
    proptastic(dir, args).output().unwrap()
}

/// Held by each test of the real `swift` while it runs: each builds the package and the library
/// in a copy of its own, and several at once on a small machine fail as they run out of room.
static ONE_BUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The lock that runs the real `swift` one test at a time, whatever an earlier test's failure did.
fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    ONE_BUILD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
fn swiftpm_runs_the_properties_the_cli_chose() {
    if !swift_here() {
        return;
    }
    let _one = one_at_a_time();
    let dir = real("run");
    let first = swift(&dir, &["run", "--format=jsonl"]);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    let events = json_lines(&first.stdout);
    let reasons: Vec<(&str, &str)> = events
        .iter()
        .filter(|event| event["property"].is_string())
        .map(|event| {
            let reason = event["reason"].as_str().unwrap();
            (event["property"].as_str().unwrap(), reason)
        })
        .collect();
    assert_eq!(reasons.len(), 3, "{events:?}");
    assert!(reasons.contains(&("sharesAreFair()", "property-failed")));
    assert!(reasons.contains(&("keepsTheTotal()", "property-passed")));
    assert!(reasons.contains(&("testTotalOfOne", "property-passed")));
    let only = ["run", "--only=testTotalOfOne", "--format=jsonl"];
    let alone = swift(&dir, &only);
    assert_eq!(alone.status.code(), Some(0), "{}", text(&alone.stderr));
    let events = json_lines(&alone.stdout);
    let ran: Vec<&str> = events
        .iter()
        .filter_map(|event| event["property"].as_str())
        .collect();
    assert_eq!(ran, ["testTotalOfOne"]);
    let failing = ["run", "--only=sharesAreFair()", "--format=jsonl"];
    let replayed = swift(&dir, &failing);
    assert_eq!(
        replayed.status.code(),
        Some(1),
        "{}",
        text(&replayed.stderr)
    );
    let events = json_lines(&replayed.stdout);
    let failed: Vec<&serde_json::Value> = events
        .iter()
        .filter(|event| event["reason"] == "property-failed")
        .collect();
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0]["pin"], ".example(1, 2)");
    assert_eq!(
        failed[0]["tries"], 0,
        "the saved counterexample, failing again"
    );
}
