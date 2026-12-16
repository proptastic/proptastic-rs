//! `proptastic` on an Xcode project, end to end. Two ways:
//!
//! - A stand-in `xcodebuild` on the PATH, which lists the schemes it's told to, writes the files a
//!   real run of `tests/fixtures/xcode-ledger` wrote (`tests/fixtures/xcode-runs`) where
//!   `TEST_RUNNER_PROPTASTIC_DIR` says, its events stamped as started now, and records the words
//!   and the `TEST_RUNNER_` variables it was run with: what the CLI asks xcodebuild, and what it
//!   reads back, anywhere these tests run, Linux too.
//! - The real `xcodebuild`, on macOS, on `tests/fixtures/xcode-ledger`, a project with no
//!   `Package.swift` that depends on proptastic's Swift library at one commit: that the words the
//!   CLI writes run the properties it chose, and the files land where the CLI reads them. They're
//!   ignored, so a run without them says so, but by `just test-xcode`, and fail without Xcode.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The stand-in for `xcodebuild`: the schemes `FAKE_LIST` says, or the fixture's one; else what a
/// real run wrote, as if it ran now, where `TEST_RUNNER_PROPTASTIC_DIR` says.
const XCODEBUILD: &str = r#"#!/bin/sh
echo "$*" >> xcodebuild-calls.txt
if [ "$1" = -list ]; then
  echo 'xcodebuild[1:2] [MT] IDERunDestination: Supported platforms is empty.' >&2
  if [ -n "$FAKE_LIST_EXIT" ]; then
    echo "$FAKE_LIST" >&2
    exit "$FAKE_LIST_EXIT"
  fi
  listing='{"project":{"name":"Ledger","schemes":["Ledger"]}}'
  echo "${FAKE_LIST:-$listing}"
  exit 0
fi
printf '%s\n' "$@" > xcodebuild-args.txt
printf '%s\n' "${TEST_RUNNER_PROPTASTIC_COMMANDS:-}" "${TEST_RUNNER_PROPTASTIC_SEED:-}" \
  "${TEST_RUNNER_PROPTASTIC_TRIES:-}" "${TEST_RUNNER_PROPTASTIC_CORPUS:-}" \
  "${TEST_RUNNER_PROPTASTIC_EVENTS-unset}" "$TEST_RUNNER_PROPTASTIC_DIR" > xcodebuild-env.txt
[ "$1" = build-for-testing ] && exit 0
if [ -n "$FAKE_RUN" ]; then
  mkdir -p "$TEST_RUNNER_PROPTASTIC_DIR"
  cp -R "$FAKE_RUN"/. "$TEST_RUNNER_PROPTASTIC_DIR"/
  for event in "$TEST_RUNNER_PROPTASTIC_DIR"/events/*.json; do
    [ -f "$event" ] || continue
    sed 's/"started":"[^"]*"/"started":"2999-01-01T00:00:00.000Z"/' "$event" > "$event.new"
    mv "$event.new" "$event"
  done
fi
echo "** TEST ${FAKE_SAYS:-SUCCEEDED} **" >&2
exit "${FAKE_EXIT:-0}"
"#;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A copy of the fixture's project of its own, called `name`, with a `bin` holding the stand-in
/// `xcodebuild`: its directory.
fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-xcode-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    copied(&fixtures().join("xcode-ledger"), &dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    script(&dir.join("bin/xcodebuild"), XCODEBUILD);
    std::fs::canonicalize(dir).unwrap()
}

/// Writes `text` to `file` as an executable script, by way of `sh`, so this process never holds
/// the file open for writing, which makes exec'ing it from another thread's fork fail.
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

/// `proptastic` run in `dir` with `args`, none of this process's `PROPTASTIC_*` or `TEST_RUNNER_*`
/// variables, colour settings or stand-in settings passed on.
fn proptastic(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args).current_dir(dir);
    let ours = |name: &str| name.starts_with("PROPTASTIC_") || name.starts_with("TEST_RUNNER_");
    for (name, _) in std::env::vars().filter(|(name, _)| ours(name)) {
        command.env_remove(name);
    }
    let fakes = [
        "FAKE_RUN",
        "FAKE_LIST",
        "FAKE_LIST_EXIT",
        "FAKE_EXIT",
        "FAKE_SAYS",
    ];
    for name in ["NO_COLOR", "FORCE_COLOR", "CI"].iter().chain(&fakes) {
        command.env_remove(name);
    }
    command
}

/// `proptastic` run in `dir` with `args` and the stand-in first on the PATH, writing the files of
/// `run`, a run's name in `xcode-runs`, with `env` beside.
fn stand_in(dir: &Path, args: &[&str], run: Option<&str>, env: &[(&str, &str)]) -> Output {
    let mut command = proptastic(dir, args);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::iter::once(dir.join("bin")).chain(std::env::split_paths(&path));
    command.env("PATH", std::env::join_paths(dirs).unwrap());
    if let Some(run) = run {
        command.env("FAKE_RUN", fixtures().join("xcode-runs").join(run));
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

fn words(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_string).collect()
}

/// Each line of `stdout` as JSON.
fn json_lines(stdout: &[u8]) -> Vec<serde_json::Value> {
    text(stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The failing run's words: xcodebuild exits 65 when a test fails.
const FAILING: [(&str, &str); 2] = [("FAKE_EXIT", "65"), ("FAKE_SAYS", "FAILED")];

/// What xcodebuild is told on every run of the fixture, after its action.
const CHOSEN: &str = "-project Ledger.xcodeproj -scheme Ledger -destination platform=macOS \
                      -derivedDataPath .build/proptastic-xcode";

#[test]
fn a_first_run_tests_the_scheme_on_this_mac_its_files_in_the_project() {
    let dir = project("first");
    let first = stand_in(&dir, &["run", "--format=jsonl"], Some("first"), &FAILING);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    assert_eq!(
        lines(dir.join("xcodebuild-calls.txt")),
        [
            "-list -json -project Ledger.xcodeproj".to_string(),
            format!("test {CHOSEN}")
        ]
    );
    let files = dir.join(".build/proptastic").display().to_string();
    assert_eq!(
        lines(dir.join("xcodebuild-env.txt")),
        ["proptastic", "", "", "", "unset", files.as_str()]
    );
    let events = json_lines(&first.stdout);
    assert_eq!(events[0]["reason"], "run-started");
    assert_eq!(events[0]["edition"], "swift");
    assert_eq!(events[0]["host"], "xcode");
    assert_eq!(
        events[0]["command"],
        format!("env TEST_RUNNER_PROPTASTIC_DIR={files} xcodebuild test {CHOSEN}")
    );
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
fn a_later_run_names_each_property_and_each_setting_as_xcodebuild_takes_them() {
    let dir = project("later");
    stand_in(&dir, &["run"], Some("first"), &FAILING);
    let only = [
        "run",
        "--only=LedgerTests.Balances/sharesAreFair()",
        "--only=testTotalOfOne",
        "--seed=0x5eed",
        "--tries=7",
        "--",
        "-jobs",
        "2",
    ];
    let inherited = [("PROPTASTIC_CORPUS", "off"), FAILING[0], FAILING[1]];
    let again = stand_in(&dir, &only, Some("first"), &inherited);
    assert_eq!(again.status.code(), Some(1), "{}", text(&again.stderr));
    let expected = format!(
        "test {CHOSEN} -only-testing:LedgerTests/Balances/sharesAreFair() \
         -only-testing:LedgerTests/LedgerCase/testTotalOfOne -jobs 2"
    );
    assert_eq!(lines(dir.join("xcodebuild-args.txt")), words(&expected));
    assert_eq!(
        lines(dir.join("xcodebuild-env.txt"))[..5],
        ["proptastic", "0x5eed", "7", "off", "unset"]
    );
    let stderr = text(&again.stderr);
    assert!(
        stderr.contains(" '-only-testing:LedgerTests/Balances/sharesAreFair()' "),
        "{stderr}"
    );
    std::fs::remove_dir_all(dir).ok();
}

/// A package beside the project, which SwiftPM would run, run on Xcode by `--host=xcode`: the
/// rerun line names the host, so it runs on Xcode as printed, and never on `swift test`.
#[test]
fn a_package_beside_the_project_is_run_again_on_xcode() {
    let dir = project("beside-package");
    let manifest =
        ".package(url: \"https://github.com/proptastic/proptastic-swift\", from: \"1.2.0\")";
    std::fs::write(dir.join("Package.swift"), manifest).unwrap();
    let first = stand_in(&dir, &["run", "--host=xcode"], Some("first"), &FAILING);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    let rerun = "proptastic run --host=xcode --only='LedgerTests.Balances/sharesAreFair()' \
                 --seed=0x6c771f13df9d6e5a";
    let said = text(&first.stdout);
    assert!(said.contains(&format!("rerun: {rerun}\n")), "{said}");
    assert!(said.contains(&format!(" Next: {rerun}\n")), "{said}");
    assert!(!said.contains("proptastic run --only"), "{said}");

    let unquoted = rerun.replace('\'', "");
    let again: Vec<&str> = unquoted.split(' ').skip(1).collect();
    let rerun_ran = stand_in(&dir, &again, Some("first"), &FAILING);
    assert_eq!(
        rerun_ran.status.code(),
        Some(1),
        "{}",
        text(&rerun_ran.stderr)
    );
    assert_eq!(
        lines(dir.join("xcodebuild-calls.txt")).last().unwrap(),
        &format!("test {CHOSEN} -only-testing:LedgerTests/Balances/sharesAreFair()")
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_project_of_several_schemes_is_told_which_and_later_commands_keep_it() {
    let dir = project("schemes");
    let list = r#"{"project":{"name":"Ledger","schemes":["LedgerKit","LedgerApp"]}}"#;
    let unchosen = stand_in(&dir, &["run"], Some("first"), &[("FAKE_LIST", list)]);
    assert_eq!(
        unchosen.status.code(),
        Some(2),
        "{}",
        text(&unchosen.stderr)
    );
    assert_eq!(
        text(&unchosen.stderr),
        format!(
            "proptastic: {} has the schemes LedgerKit and LedgerApp, and none is named as the \
             project, so proptastic can't tell which to test: name one after --, and later \
             commands use the scheme it ran:\n  proptastic run -- -scheme LedgerKit\n  \
             proptastic run -- -scheme LedgerApp\n",
            dir.display()
        )
    );
    let told = ["run", "--", "-scheme", "LedgerApp"];
    let chosen = stand_in(&dir, &told, Some("first"), &[("FAKE_LIST", list)]);
    assert_eq!(chosen.status.code(), Some(1), "{}", text(&chosen.stderr));
    let args = lines(dir.join("xcodebuild-args.txt"));
    assert_eq!(args[args.len() - 2..], ["-scheme", "LedgerApp"]);
    std::fs::remove_file(dir.join("xcodebuild-calls.txt")).unwrap();
    let explained = stand_in(&dir, &["explain"], None, &[("FAKE_LIST", list)]);
    assert_eq!(
        explained.status.code(),
        Some(0),
        "{}",
        text(&explained.stderr)
    );
    let again = stand_in(&dir, &["run"], Some("first"), &[("FAKE_LIST", list)]);
    assert_eq!(again.status.code(), Some(1), "{}", text(&again.stderr));
    let calls = lines(dir.join("xcodebuild-calls.txt"));
    assert_eq!(
        calls.len(),
        1,
        "no listing, as the run kept its scheme: {calls:?}"
    );
    assert!(calls[0].contains(" -scheme LedgerApp "), "{calls:?}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_listing_that_fails_is_said_with_its_last_lines() {
    let dir = project("unlisted");
    let failing = [
        ("FAKE_LIST", "xcodebuild: error: no such project"),
        ("FAKE_LIST_EXIT", "66"),
    ];
    let said = stand_in(&dir, &["run"], Some("first"), &failing);
    assert_eq!(said.status.code(), Some(2));
    let stderr = text(&said.stderr);
    assert!(
        stderr.starts_with(&format!(
            "proptastic: xcodebuild couldn't list the schemes of {}. Its last lines:\n",
            dir.display()
        )),
        "{stderr}"
    );
    assert!(
        stderr.contains("  xcodebuild: error: no such project\n"),
        "{stderr}"
    );
    assert!(stderr.ends_with(" && xcodebuild -list\n"), "{stderr}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn an_xcode_project_with_no_xcodebuild_says_how_to_get_it() {
    let dir = project("nobuild");
    let said = proptastic(&dir, &["run"])
        .env("PATH", "/nonexistent")
        .output()
        .unwrap();
    assert_eq!(said.status.code(), Some(2));
    assert_eq!(
        text(&said.stderr),
        format!(
            "proptastic: {} is an Xcode project, and there's no xcodebuild on the PATH to run its \
             tests with: it comes with Xcode, on macOS. Install Xcode, and choose it with:\n  \
             sudo xcode-select --switch /Applications/Xcode.app\n",
            dir.display()
        )
    );
    std::fs::remove_dir_all(dir).ok();
}

/// The real `xcodebuild` on the PATH, for a test that runs it: on macOS with Xcode only. Each
/// builds the project and the library, a minute or more, so they're ignored but by `just
/// test-xcode`, and fail without one.
fn require_xcodebuild() {
    let said = Command::new("xcodebuild").arg("-version").output();
    let version = said.ok().map(|said| text(&said.stdout)).unwrap_or_default();
    assert!(
        version.starts_with("Xcode "),
        "there's no xcodebuild of Xcode's on the PATH: {version}"
    );
}

/// A copy of the fixture's project of its own, called `name`, for the real `xcodebuild`, kept
/// between runs so the library builds once, in its own `.build/proptastic-xcode`: its directory,
/// without the files of a run before.
fn real(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("xcode-ledger")
        .join(name);
    copied(&fixtures().join("xcode-ledger"), &dir);
    std::fs::remove_dir_all(dir.join(".build/proptastic")).ok();
    std::fs::remove_dir_all(dir.join(".proptastic")).ok();
    std::fs::canonicalize(dir).unwrap()
}

/// What each real run adds after `--`: two jobs, so a build leaves a small machine room for the
/// rest of its work.
const JOBS: [&str; 3] = ["--", "-jobs", "2"];

/// `proptastic` run in `dir` with `args`, by the real `xcodebuild`.
fn xcodebuild(dir: &Path, args: &[&str]) -> Output {
    proptastic(dir, args).output().unwrap()
}

/// Held by each test of the real `xcodebuild` while it runs, so one builds at a time.
static ONE_BUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The lock that runs the real `xcodebuild` one test at a time, whatever an earlier test's failure
/// did.
fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    ONE_BUILD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The properties `stdout`'s events say ran, each with its reason.
fn outcomes(stdout: &[u8]) -> Vec<(String, String)> {
    json_lines(stdout)
        .iter()
        .filter_map(|event| {
            let property = event["property"].as_str()?;
            Some((property.to_string(), event["reason"].as_str()?.to_string()))
        })
        .collect()
}

#[test]
#[ignore = "the real xcodebuild, macOS only, a minute or more: just test-xcode"]
fn xcode_runs_the_properties_the_cli_chose_and_pins_one() {
    require_xcodebuild();
    let _one = one_at_a_time();
    let dir = real("run");
    let first = xcodebuild(&dir, &[&["run", "--format=jsonl"][..], &JOBS].concat());
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    let ran = outcomes(&first.stdout);
    assert_eq!(ran.len(), 3, "{ran:?}");
    let failed = ("sharesAreFair()".to_string(), "property-failed".to_string());
    assert!(ran.contains(&failed), "{ran:?}");
    assert!(dir.join(".build/proptastic/properties.json").is_file());
    let only = [
        &["run", "--only=testTotalOfOne", "--format=jsonl"][..],
        &JOBS,
    ]
    .concat();
    let alone = xcodebuild(&dir, &only);
    assert_eq!(alone.status.code(), Some(0), "{}", text(&alone.stderr));
    let passed = ("testTotalOfOne".to_string(), "property-passed".to_string());
    assert_eq!(outcomes(&alone.stdout), [passed]);
    let balances = dir.join("LedgerTests/Balances.swift");
    let before = std::fs::read_to_string(&balances).unwrap();
    let pinned = xcodebuild(&dir, &["example", "ce705ede6"]);
    let said = text(&pinned.stdout);
    assert_eq!(
        pinned.status.code(),
        Some(0),
        "{}{said}",
        text(&pinned.stderr)
    );
    assert!(
        said.starts_with("pinned ce705ede6 in LedgerTests/Balances.swift:13,"),
        "{said}"
    );
    assert!(said.contains("still fails on it"), "{said}");
    let removed = xcodebuild(&dir, &["example", "ce705ede6", "--remove"]);
    assert_eq!(removed.status.code(), Some(0), "{}", text(&removed.stderr));
    assert_eq!(std::fs::read_to_string(&balances).unwrap(), before);
}

#[test]
#[ignore = "the real xcodebuild, macOS only, a minute or more: just test-xcode"]
fn xcode_replays_a_crashed_try_and_reports_it_shrunk() {
    require_xcodebuild();
    let _one = one_at_a_time();
    let dir = real("crash");
    let crashing = proptastic(&dir, &[&["run", "--format=jsonl"][..], &JOBS].concat())
        .env("TEST_RUNNER_LEDGER_CRASH", "1")
        .output()
        .unwrap();
    assert_eq!(
        crashing.status.code(),
        Some(1),
        "{}",
        text(&crashing.stderr)
    );
    let events = json_lines(&crashing.stdout);
    let crashed = events
        .iter()
        .find(|event| event["property"] == "namesEveryDay()")
        .unwrap_or_else(|| panic!("no event of the crashed property: {events:?}"));
    assert_eq!(crashed["reason"], "property-failed");
    assert_eq!(crashed["pin"], ".example(7)");
    let rendered = crashed["rendered"].as_str().unwrap();
    assert!(rendered.contains(" child processes"), "{rendered}");
}
