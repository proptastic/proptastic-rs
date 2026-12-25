//! `proptastic` on a Swift package, end to end. Two ways:
//!
//! - A stand-in `swift` on the PATH, which writes the files a real run of `tests/fixtures/
//!   swift-ledger` wrote (`tests/fixtures/swift-runs`), its events stamped as started now, and
//!   records the words and variables it was run with: what the CLI asks SwiftPM, and what it reads
//!   back, anywhere these tests run.
//! - The real `swift`, 6.2 or later, on `tests/fixtures/swift-ledger`, which depends on
//!   proptastic's Swift library at one commit: that the words the CLI writes run the properties it
//!   chose, under SwiftPM. They're ignored, so a run without them says so, but by `just
//!   test-swift`, as CI's Swift job runs them, and fail there without such a `swift`.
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
echo "$*" >> swift-calls.txt
if [ "$1" = build ]; then
  echo "$PROPTASTIC_INSTRUMENTED" > swift-instrumented.txt
  while [ "$#" -gt 0 ]; do
    if [ "$1" = --scratch-path ] && [ -n "$FAKE_BINARY" ]; then
      mkdir -p "$2/debug"
      cp "$FAKE_BINARY" "$2/debug/ledgerPackageTests.xctest"
      chmod 755 "$2/debug/ledgerPackageTests.xctest"
    fi
    shift
  done
  [ -n "$FAKE_BUILD_INTERRUPT" ] && kill -INT "$PPID"
  echo "error: an earlier error" >&2
  echo "error: ${FAKE_BUILD_SAYS:-}" >&2
  exit "${FAKE_BUILD_EXIT:-0}"
fi
printf '%s\n' "$PROPTASTIC_COMMANDS" "${PROPTASTIC_SEED:-}" "${PROPTASTIC_TRIES:-}" > swift-env.txt
echo "Building for debugging..."
run=$FAKE_RUN
again=
[ -f .build/ran-once ] && again=1
if [ -n "$FAKE_AGAIN" ] && [ -n "$again" ]; then run=$FAKE_AGAIN; fi
if [ -n "$run" ]; then
  mkdir -p .build/proptastic
  touch .build/ran-once
  cp -R "$run"/. .build/proptastic/
  for event in .build/proptastic/events/*.json; do
    [ -f "$event" ] || continue
    sed 's/"started":"[^"]*"/"started":"2999-01-01T00:00:00.000Z"/' "$event" > "$event.new"
    mv "$event.new" "$event"
  done
fi
[ -n "$again" ] && [ -n "$FAKE_INTERRUPT_AGAIN" ] && kill -INT "$PPID"
[ -n "$FAKE_BREAK" ] && printf '#!/nonexistent/sh\n' > "$0"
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

/// A directory in `dir` of links to the programs the stand-in runs, found on the PATH, and none
/// other: its directory.
fn tools(dir: &Path) -> PathBuf {
    let tools = dir.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    let path = std::env::var_os("PATH").unwrap_or_default();
    for tool in ["cp", "mkdir", "touch", "sed", "mv", "cat", "chmod", "sh"] {
        let found = std::env::split_paths(&path)
            .map(|dir| dir.join(tool))
            .find(|file| file.is_file())
            .unwrap();
        std::os::unix::fs::symlink(found, tools.join(tool)).unwrap();
    }
    tools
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
    let fakes = [
        "FAKE_RUN",
        "FAKE_AGAIN",
        "FAKE_EXIT",
        "FAKE_SAYS",
        "FAKE_BUILD_EXIT",
        "FAKE_BUILD_SAYS",
        "FAKE_BINARY",
        "FAKE_BUILD_INTERRUPT",
        "LEDGER_CRASH",
    ];
    // CI is set where CI runs these, and `example` pins nothing there.
    for name in ["NO_COLOR", "FORCE_COLOR", "CI"].iter().chain(&fakes) {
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

/// SwiftPM is given each property a pattern matches by its own anchored filter: the library and
/// its host never see the pattern.
#[test]
fn a_pattern_reaches_swiftpm_as_each_propertys_anchored_filter() {
    let dir = package("patterns");
    stand_in(&dir, &["run"], Some("first"), &FAILING);
    let only = ["run", "--only=LedgerTests.*", "--skip=*keeps*"];
    let chosen = stand_in(&dir, &only, Some("first"), &FAILING);
    assert_eq!(chosen.status.code(), Some(1), "{}", text(&chosen.stderr));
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
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_try_that_crashed_its_test_is_replayed_by_running_that_test_once_more() {
    let dir = package("crashed");
    let again = fixtures().join("swift-runs/replayed");
    let env = [
        FAILING[0],
        FAILING[1],
        ("FAKE_AGAIN", again.to_str().unwrap()),
    ];
    let first = stand_in(&dir, &["run", "--format=jsonl"], Some("crashed"), &env);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    assert_eq!(
        lines(dir.join("swift-calls.txt")),
        ["test", r"test --filter LedgerTests.Days/namesEveryDay\("]
    );
    let events = json_lines(&first.stdout);
    let failed: Vec<&serde_json::Value> = events
        .iter()
        .filter(|event| event["reason"] == "property-failed")
        .collect();
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0]["property"], "namesEveryDay()");
    let rendered = failed[0]["rendered"].as_str().unwrap();
    assert!(
        rendered.contains("shrunk in 17 child processes"),
        "{rendered}"
    );
    let finished = events.last().unwrap();
    assert_eq!(
        finished["warnings"][0],
        "A try of the property at LedgerTests/Days.swift:11 crashed its test's process, so \
         proptastic ran swift test --filter 'LedgerTests.Days/namesEveryDay\\(' once more, and \
         the library replayed the crash in child processes."
    );

    let later = stand_in(&dir, &["run", "--format=jsonl"], Some("replayed"), &FAILING);
    assert_eq!(later.status.code(), Some(1), "{}", text(&later.stderr));
    let calls = lines(dir.join("swift-calls.txt"));
    assert_eq!(
        calls.len(),
        3,
        "a crash the library reported isn't replayed again: {calls:?}"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_crash_of_a_property_not_yet_registered_runs_every_test_once_more() {
    let dir = package("unregistered");
    let crashed = dir.join("crashed-run");
    copied(&fixtures().join("swift-runs/crashed"), &crashed);
    // A property the manifest has no place for, and a crash at a place it has no property for.
    let manifest = crashed.join("properties.json");
    let placeless = r#"{"id":"LedgerTests.Days/elsewhere()","class":"LedgerTests.Days","method":"elsewhere()","signature":"elsewhere()","key":"LedgerTests.Days/elsewhere()","domains":"","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":null}"#;
    let written = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(
        &manifest,
        written.replace("\n]}", &format!(",\n{placeless}\n]}}")),
    )
    .unwrap();
    let unknown = "at=LedgerTests/Weeks.swift:4\nexample=1\ncrashed\n";
    std::fs::write(crashed.join("running/LedgerTests.Weeks-0.txt"), unknown).unwrap();
    let again = fixtures().join("swift-runs/replayed");
    let env = [
        FAILING[0],
        FAILING[1],
        ("FAKE_RUN", crashed.to_str().unwrap()),
        ("FAKE_AGAIN", again.to_str().unwrap()),
    ];
    let first = stand_in(&dir, &["run", "--format=jsonl"], None, &env);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    assert_eq!(lines(dir.join("swift-calls.txt")), ["test", "test"]);
    let events = json_lines(&first.stdout);
    assert_eq!(
        events.last().unwrap()["warnings"][0],
        "Tries of the properties at LedgerTests/Days.swift:11 and LedgerTests/Weeks.swift:4 \
         crashed their tests' processes, so proptastic ran swift test once more, and the library \
         replayed the crash in child processes."
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_crash_replay_stopped_or_unrun_is_said() {
    let dir = package("replay-stopped");
    let env = [
        FAILING[0],
        FAILING[1],
        ("FAKE_AGAIN", "/nowhere"),
        ("FAKE_INTERRUPT_AGAIN", "1"),
    ];
    let stopped = stand_in(&dir, &["run"], Some("crashed"), &env);
    assert_eq!(
        stopped.status.code(),
        Some(130),
        "{}",
        text(&stopped.stderr)
    );
    assert_eq!(lines(dir.join("swift-calls.txt")).len(), 2);
    std::fs::remove_dir_all(dir).ok();

    let dir = package("replay-unrun");
    // Only the stand-in and what it runs: a real swift further on the PATH would run instead.
    let path = format!("{}:{}", dir.join("bin").display(), tools(&dir).display());
    let env = [
        FAILING[0],
        FAILING[1],
        ("FAKE_BREAK", "1"),
        ("PATH", path.as_str()),
    ];
    let unrun = stand_in(&dir, &["run"], Some("crashed"), &env);
    let stderr = text(&unrun.stderr);
    assert_eq!(unrun.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("proptastic: couldn't run swift test --filter"),
        "{stderr}"
    );
    std::fs::remove_dir_all(dir).ok();

    let dir = package("replay-unread");
    let broken = dir.join("broken-run");
    copied(&fixtures().join("swift-runs/crashed"), &broken);
    std::fs::write(broken.join("properties.json"), "{").unwrap();
    let env = [
        FAILING[0],
        FAILING[1],
        ("FAKE_RUN", broken.to_str().unwrap()),
    ];
    let unread = stand_in(&dir, &["run"], None, &env);
    let stderr = text(&unread.stderr);
    assert_eq!(unread.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("proptastic: couldn't read the manifest: "),
        "{stderr}"
    );
    assert_eq!(lines(dir.join("swift-calls.txt")), ["test"]);
    std::fs::remove_dir_all(dir).ok();
}

/// The fixture's property that fails, as its source has it.
const BALANCES: &str = "Tests/LedgerTests/Balances.swift";

/// The id of the counterexample the fixture's first run saved.
const SHARES: &str = "ce705ede6";

#[test]
fn a_counterexample_is_pinned_in_its_chain_checked_and_taken_out_again() {
    let dir = package("pinned");
    stand_in(&dir, &["run"], Some("first"), &FAILING);
    let listed = stand_in(&dir, &["example"], None, &[]);
    assert!(
        text(&listed.stdout).contains(SHARES),
        "{}",
        text(&listed.stdout)
    );
    let before = std::fs::read_to_string(dir.join(BALANCES)).unwrap();
    let pinned = stand_in(&dir, &["example", SHARES], Some("pinned"), &FAILING);
    assert_eq!(pinned.status.code(), Some(0), "{}", text(&pinned.stderr));
    let after = std::fs::read_to_string(dir.join(BALANCES)).unwrap();
    assert_eq!(
        after,
        before.replace(
            "      .example(10, 2)\n",
            "      .example(10, 2)\n      .example(1, 2).via(\"proptastic: ce705ede6\")\n"
        )
    );
    let calls = lines(dir.join("swift-calls.txt"));
    assert_eq!(
        calls[1..],
        [
            "build --build-tests",
            r"test --filter LedgerTests.Balances/sharesAreFair\("
        ]
    );
    assert_eq!(
        lines(dir.join("swift-env.txt"))[2],
        "0",
        "the examples alone"
    );
    let said = text(&pinned.stdout);
    assert!(
        said.starts_with("pinned ce705ede6 in Tests/LedgerTests/Balances.swift:14,"),
        "{said}"
    );
    assert!(said.contains("still fails on it"), "{said}");
    let removed = stand_in(&dir, &["example", SHARES, "--remove"], None, &[]);
    assert_eq!(removed.status.code(), Some(0), "{}", text(&removed.stderr));
    assert_eq!(std::fs::read_to_string(dir.join(BALANCES)).unwrap(), before);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_line_that_moved_is_refused_with_the_line_to_paste() {
    let dir = package("moved");
    stand_in(&dir, &["run"], Some("first"), &FAILING);
    let file = dir.join(BALANCES);
    let before = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("// moved down a line\n{before}")).unwrap();
    let refused = stand_in(&dir, &["example", SHARES], None, &[]);
    let stderr = text(&refused.stderr);
    assert_eq!(refused.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("that line has no forAll( now: the code moved"),
        "{stderr}"
    );
    assert!(
        stderr.ends_with("  .example(1, 2).via(\"proptastic: ce705ede6\")\n"),
        "{stderr}"
    );
    assert_eq!(lines(dir.join("swift-calls.txt")), ["test"]);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_pinned_line_swiftpm_cant_build_is_taken_out_again() {
    let dir = package("not-compiling");
    stand_in(&dir, &["run"], Some("first"), &FAILING);
    let before = std::fs::read_to_string(dir.join(BALANCES)).unwrap();
    let broken = [
        ("FAKE_BUILD_EXIT", "1"),
        (
            "FAKE_BUILD_SAYS",
            "value of type 'Property<Int, Int>' has no member 'via'",
        ),
    ];
    let pinned = stand_in(&dir, &["example", SHARES], Some("pinned"), &broken);
    assert_eq!(pinned.status.code(), Some(1), "{}", text(&pinned.stderr));
    let stderr = text(&pinned.stderr);
    assert!(
        stderr.starts_with(
            "proptastic: the line pinning ce705ede6 in Tests/LedgerTests/Balances.swift didn't \
             compile"
        ),
        "{stderr}"
    );
    assert!(stderr.contains("has no member 'via'"), "{stderr}");
    assert!(
        stderr.ends_with("  swift build --build-tests\n"),
        "{stderr}"
    );
    assert_eq!(std::fs::read_to_string(dir.join(BALANCES)).unwrap(), before);
    std::fs::remove_dir_all(dir).ok();
}

/// A stand-in for the package's test binary built with coverage counters: it records how it was
/// armed, and answers as a search of a hundred tries that found nothing.
const ARMED: &str = r#"#!/bin/sh
printf '%s\n' "$@" >> armed-args.txt
printf '%s %s %s\n' "$PROPTASTIC_FUZZ" "$PROPTASTIC_FUZZ_COVER" "${PROPTASTIC_BUDGET:-}" >> armed-env.txt
echo "◇ Test run started."
printf '\nSTARTED\t%s\t140\n' "$PROPTASTIC_FUZZ"
printf 'PROGRESS\t50\t50\t2\t9\t9\t140\n'
printf 'SEARCHED\t100\t100\t3\t9\t140\n'
"#;

#[test]
fn fuzz_searches_each_property_in_the_test_binary_built_with_counters() {
    let dir = package("guided");
    stand_in(&dir, &["run"], Some("first"), &FAILING);
    let binary = dir.join("armed.sh");
    std::fs::write(&binary, ARMED).unwrap();
    let env = [("FAKE_BINARY", binary.to_str().unwrap())];
    let args = [
        "fuzz",
        "--only=keepsTheTotal()",
        "--only=testTotalOfOne",
        "--for=2s",
    ];
    let fuzzed = stand_in(&dir, &args, None, &env);
    let stderr = text(&fuzzed.stderr);
    assert_eq!(fuzzed.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains(
            "fuzz: coverage-guided, counting branches in LedgerTests, Ledger: 1 worker, a test \
             binary built with coverage counters"
        ),
        "{stderr}"
    );
    let build = &lines(dir.join("swift-calls.txt"))[1];
    assert!(
        build.starts_with("build --build-tests --scratch-path "),
        "{build}"
    );
    assert!(build.ends_with("-sanitize-coverage=edge,inline-8bit-counters,pc-table,trace-cmp"));
    assert_eq!(lines(dir.join("swift-instrumented.txt")), ["1"]);
    assert_eq!(
        lines(dir.join("armed-args.txt")),
        [
            "--testing-library",
            "swift-testing",
            "--filter",
            r"LedgerTests.Balances/keepsTheTotal\(",
            "LedgerTests.LedgerCase/testTotalOfOne"
        ]
    );
    let armed = lines(dir.join("armed-env.txt"));
    assert_eq!(armed.len(), 2);
    assert!(
        armed[0].starts_with("LedgerTests.Balances/keepsTheTotal() LedgerTests,Ledger "),
        "{armed:?}"
    );
    let said = text(&fuzzed.stdout);
    assert!(said.contains("200 tries"), "{said}");
    assert!(said.contains("nothing found"), "{said}");
    assert!(
        stderr.contains("proptastic: building swift build --build-tests --scratch-path "),
        "{stderr}"
    );
    let jsonl = [args.as_slice(), &["--format=jsonl"]].concat();
    let streamed = stand_in(&dir, &jsonl, None, &env);
    assert_eq!(streamed.status.code(), Some(0));
    assert_eq!(text(&streamed.stderr), "", "nothing but the events");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn fuzz_stopped_while_building_or_with_no_swift_is_said() {
    let dir = package("fuzz-stopped");
    stand_in(&dir, &["run"], Some("first"), &FAILING);
    let env = [("FAKE_BUILD_INTERRUPT", "1"), ("FAKE_BUILD_EXIT", "1")];
    let stopped = stand_in(&dir, &["fuzz", "--only=keepsTheTotal()"], None, &env);
    assert_eq!(
        stopped.status.code(),
        Some(130),
        "{}",
        text(&stopped.stderr)
    );
    assert_eq!(
        lines(dir.join("swift-calls.txt")).len(),
        2,
        "the build alone"
    );
    let unrun = proptastic(&dir, &["fuzz"])
        .env("PATH", dir.join("nowhere"))
        .output()
        .unwrap();
    let stderr = text(&unrun.stderr);
    assert_eq!(unrun.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("there's no swift on the PATH"), "{stderr}");
    script(&dir.join("bin/swift"), "#!/nonexistent/sh\n");
    // Only the stand-in: a real swift further on the PATH would run in its place.
    let path = format!("{}:{}", dir.join("bin").display(), tools(&dir).display());
    let unstarted = proptastic(&dir, &["fuzz"])
        .env("PATH", path)
        .output()
        .unwrap();
    let stderr = text(&unstarted.stderr);
    assert!(
        stderr.starts_with("proptastic: building swift build"),
        "{stderr}"
    );
    assert!(
        stderr.contains("not coverage-guided: couldn't run swift build --build-tests"),
        "{stderr}"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn fuzz_runs_rounds_where_the_build_with_counters_fails() {
    let dir = package("rounds");
    stand_in(&dir, &["run"], Some("first"), &FAILING);
    let env = [
        ("FAKE_BUILD_EXIT", "1"),
        ("FAKE_BUILD_SAYS", "no such module 'ProptasticMacros'"),
    ];
    let args = [
        "fuzz",
        "--only=keepsTheTotal()",
        "--tries=10",
        "--format=jsonl",
    ];
    let fuzzed = stand_in(&dir, &args, Some("first"), &env);
    let stdout = text(&fuzzed.stdout);
    assert_eq!(
        fuzzed.status.code(),
        Some(0),
        "{}{stdout}",
        text(&fuzzed.stderr)
    );
    assert!(
        stdout.contains(
            "the build with coverage counters failed: error: no such module 'ProptasticMacros'"
        ),
        "{stdout}"
    );
    let calls = lines(dir.join("swift-calls.txt"));
    assert_eq!(
        calls.last().unwrap(),
        r"test --filter LedgerTests.Balances/keepsTheTotal\("
    );
    std::fs::remove_dir_all(dir).ok();
}

/// A trap ends a round's `swift test` with no event (S10): fuzz runs the crashed test once more,
/// and the library's replay of the try is the search's find, not a build that failed.
#[test]
fn a_try_that_crashed_a_round_is_replayed_and_found() {
    let dir = package("round-crashed");
    let files = dir.join(".build/proptastic");
    std::fs::create_dir_all(&files).unwrap();
    let manifest = fixtures().join("swift-runs/crashed/properties.json");
    std::fs::copy(manifest, files.join("properties.json")).unwrap();
    let again = fixtures().join("swift-runs/replayed");
    let env = [
        FAILING[0],
        FAILING[1],
        ("FAKE_AGAIN", again.to_str().unwrap()),
        ("FAKE_BUILD_EXIT", "1"),
    ];
    let args = ["fuzz", "--only=namesEveryDay()", "--tries=10"];
    let fuzzed = stand_in(&dir, &args, Some("crashed"), &env);
    let (stdout, stderr) = (text(&fuzzed.stdout), text(&fuzzed.stderr));
    assert_eq!(fuzzed.status.code(), Some(1), "{stderr}{stdout}");
    assert!(stdout.contains("counterexample c4e0a538c"), "{stdout}");
    assert!(
        stdout.contains(
            "namesEveryDay() crashed its test's process in a round of the search, so proptastic \
             ran swift test --filter 'LedgerTests.Days/namesEveryDay\\(' once more"
        ),
        "{stdout}"
    );
    assert!(!stderr.contains("the build failed in a round"), "{stderr}");
    let calls = lines(dir.join("swift-calls.txt"));
    let filter = r"test --filter LedgerTests.Days/namesEveryDay\(";
    assert_eq!(calls[calls.len() - 2..], [filter, filter], "{calls:?}");
    assert_eq!(
        lines(dir.join("swift-env.txt"))[2],
        "",
        "the replay runs the library's own tries"
    );
    std::fs::remove_dir_all(dir).ok();
}

/// A crash whose replay reports nothing, or can't run, leaves the round's failure as it was.
#[test]
fn a_crashed_round_whose_replay_reports_nothing_is_the_builds_failure() {
    let crashed = fixtures().join("swift-runs/crashed");
    let unreported = [("FAKE_AGAIN", crashed.to_str().unwrap())];
    let unrun = [("FAKE_BREAK", "1")];
    for (name, env) in [("round-unreported", &unreported), ("round-unrun", &unrun)] {
        let dir = package(name);
        let files = dir.join(".build/proptastic");
        std::fs::create_dir_all(&files).unwrap();
        std::fs::copy(
            crashed.join("properties.json"),
            files.join("properties.json"),
        )
        .unwrap();
        let env = [FAILING[0], FAILING[1], ("FAKE_BUILD_EXIT", "1"), env[0]];
        let args = ["fuzz", "--only=namesEveryDay()", "--tries=10"];
        let fuzzed = stand_in(&dir, &args, Some("crashed"), &env);
        let stderr = text(&fuzzed.stderr);
        assert_eq!(fuzzed.status.code(), Some(3), "{name}: {stderr}");
        assert!(
            stderr.contains("the build failed in a round, and no property did"),
            "{name}: {stderr}"
        );
        std::fs::remove_dir_all(dir).ok();
    }
}

#[test]
fn explain_and_corpus_read_a_swift_propertys_last_run_by_its_id_name_or_line() {
    let dir = package("explain");
    stand_in(&dir, &["run"], Some("first"), &FAILING);
    for asked in [
        "sharesAreFair()",
        "Balances/sharesAreFair()",
        "LedgerTests.Balances/sharesAreFair()",
        "--at=Tests/LedgerTests/Balances.swift:12",
        "--at=LedgerTests/Balances.swift:12",
    ] {
        let card = stand_in(&dir, &["explain", asked], None, &[]);
        let said = text(&card.stdout);
        assert_eq!(
            card.status.code(),
            Some(0),
            "{asked}: {}",
            text(&card.stderr)
        );
        assert!(
            said.starts_with("  ✗ FAILED  Balances/sharesAreFair()\n"),
            "{asked}: {said}"
        );
        assert!(
            said.contains("Tests/LedgerTests/Balances.swift:12\n"),
            "{asked}: {said}"
        );
        assert!(said.contains("pin it: .example(1, 2)"), "{said}");
    }
    let passed = text(&stand_in(&dir, &["explain", "testTotalOfOne"], None, &[]).stdout);
    assert!(
        passed.contains(
            "how sure: 0 of 100 tries failed, so under 3% of inputs drawn this way fail it (95% \
             confidence)\n"
        ),
        "{passed}"
    );
    let corpus = stand_in(&dir, &["corpus"], None, &[]);
    let said = text(&corpus.stdout);
    assert_eq!(corpus.status.code(), Some(0), "{}", text(&corpus.stderr));
    assert!(said.contains("  Balances/sharesAreFair()   none"), "{said}");
    assert!(said.contains("Corpus  .proptastic/corpus"), "{said}");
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

/// The real `swift`, 6.2 or later, the oldest the library builds with, on the PATH, for a test
/// that runs it. Each builds the package and the library, minutes a run, so they're ignored but
/// by `just test-swift`, as CI's Swift job runs them, and fail there without one.
fn require_swift() {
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
        "there's no swift 6.2 or later on the PATH: {version}"
    );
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
#[ignore = "the real swift, minutes a test: just test-swift, as CI runs"]
fn swiftpm_runs_the_properties_the_cli_chose() {
    require_swift();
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
    assert!(reasons.contains(&("Balances/sharesAreFair()", "property-failed")));
    assert!(reasons.contains(&("Balances/keepsTheTotal()", "property-passed")));
    assert!(reasons.contains(&("LedgerCase/testTotalOfOne", "property-passed")));
    let only = ["run", "--only=testTotalOfOne", "--format=jsonl"];
    let alone = swift(&dir, &only);
    assert_eq!(alone.status.code(), Some(0), "{}", text(&alone.stderr));
    let events = json_lines(&alone.stdout);
    let ran: Vec<&str> = events
        .iter()
        .filter_map(|event| event["property"].as_str())
        .collect();
    assert_eq!(ran, ["LedgerCase/testTotalOfOne"]);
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

#[test]
#[ignore = "the real swift, minutes a test: just test-swift, as CI runs"]
fn swiftpm_runs_a_crashed_test_once_more_and_the_library_replays_it() {
    require_swift();
    let _one = one_at_a_time();
    let dir = real("crash");
    let crashing = proptastic(&dir, &["run", "--format=jsonl"])
        .env("LEDGER_CRASH", "1")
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
        .find(|event| event["property"] == "Days/namesEveryDay()")
        .unwrap_or_else(|| panic!("no event of the crashed property: {events:?}"));
    assert_eq!(crashed["reason"], "property-failed");
    assert_eq!(crashed["pin"], ".example(7)");
    let rendered = crashed["rendered"].as_str().unwrap();
    assert!(rendered.contains(" child processes"), "{rendered}");
    let warnings = &events.last().unwrap()["warnings"];
    let said = warnings[0].as_str().unwrap_or_default();
    assert!(
        said.starts_with("A try of the property at LedgerTests/Days.swift:11"),
        "{warnings}"
    );
}

#[test]
#[ignore = "the real swift, minutes a test: just test-swift, as CI runs"]
fn swiftpm_builds_and_runs_a_pinned_line() {
    require_swift();
    let _one = one_at_a_time();
    let dir = real("example");
    let first = swift(&dir, &["run"]);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    let before = std::fs::read_to_string(dir.join(BALANCES)).unwrap();
    let pinned = swift(&dir, &["example", SHARES]);
    let said = text(&pinned.stdout);
    assert_eq!(
        pinned.status.code(),
        Some(0),
        "{}{said}",
        text(&pinned.stderr)
    );
    assert!(
        said.starts_with("pinned ce705ede6 in Tests/LedgerTests/Balances.swift:14,"),
        "{said}"
    );
    assert!(said.contains("still fails on it"), "{said}");
    let line = "      .example(1, 2).via(\"proptastic: ce705ede6\")\n";
    assert_eq!(
        std::fs::read_to_string(dir.join(BALANCES)).unwrap(),
        before.replace(
            "      .example(10, 2)\n",
            &format!("      .example(10, 2)\n{line}")
        )
    );
    let removed = swift(&dir, &["example", SHARES, "--remove"]);
    assert_eq!(removed.status.code(), Some(0), "{}", text(&removed.stderr));
    assert_eq!(std::fs::read_to_string(dir.join(BALANCES)).unwrap(), before);
}

/// A copy of `tests/fixtures/swift-concepts` of its own for the real `swift`, kept between runs
/// so the library builds once: its directory, without the files of a run before.
fn concepts() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("swift-concepts");
    copied(&fixtures().join("swift-concepts"), &dir);
    std::fs::remove_dir_all(dir.join(".build/proptastic")).ok();
    std::fs::remove_dir_all(dir.join(".proptastic")).ok();
    std::fs::canonicalize(dir).unwrap()
}

/// The output `docs/run.md` shows under `<!-- output: name -->`; with `PROPTASTIC_DOCS_WRITE=1`,
/// `now` is written there instead.
fn documented(name: &str, now: &str) {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/run.md");
    let text = std::fs::read_to_string(&page).unwrap();
    let marker = format!("<!-- output: {name} -->\n```text\n");
    let start = text.find(&marker).unwrap_or_else(|| panic!("no {marker}")) + marker.len();
    let end = start + text[start..].find("```\n").unwrap();
    if text[start..end] == *now {
        return;
    }
    let writing = std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some_and(|value| value == "1");
    assert!(
        writing,
        "docs/run.md's {name} isn't what proptastic run prints now (PROPTASTIC_DOCS_WRITE=1 just \
         test-swift):\n{now}"
    );
    std::fs::write(&page, format!("{}{now}{}", &text[..start], &text[end..])).unwrap();
}

/// The seeds page's basket fails from the seed 0x5eed, and the rerun line its failure prints, and
/// the `Next:` line, are the command's own: what `docs/run.md` shows of a Swift package.
#[test]
#[ignore = "the real swift, minutes a test: just test-swift, as CI runs"]
fn swiftpm_prints_a_failures_rerun_line_in_the_commands_words() {
    require_swift();
    let _one = one_at_a_time();
    let dir = concepts();
    let first = proptastic(&dir, &["run", "--seed=0x5eed"])
        .env("PROPTASTIC_PROGRESS", "none")
        .output()
        .unwrap();
    let said = text(&first.stdout);
    assert_eq!(
        first.status.code(),
        Some(1),
        "{said}{}",
        text(&first.stderr)
    );
    let rerun = "proptastic run --only='ConceptsTests.ReadingTests/aBasketCostsUnderAThousand()' \
                 --seed=0x5eed";
    assert!(said.contains(&format!("rerun: {rerun}\n")), "{said}");
    assert!(said.contains(&format!(" Next: {rerun}\n")), "{said}");
    documented("swift-first", &said);
}

/// How long a fuzz of the real `swift` may take, its build among it, before the test gives up on
/// it, stops it and fails with what it said: a search that doesn't end fails, never hangs.
const FUZZ_LIMIT: std::time::Duration = std::time::Duration::from_secs(600);

/// `proptastic` run in `dir` with `args`, by the real `swift`, stopped and failed when it runs
/// past `limit`, with what it said.
fn swift_within(dir: &Path, args: &[&str], limit: std::time::Duration) -> Output {
    use std::io::Read as _;
    let mut child = proptastic(dir, args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let read = |stream: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut said = Vec::new();
            stream.unwrap().read_to_end(&mut said).ok();
            said
        })
    };
    let stdout = read(child.stdout.take().map(|s| Box::new(s) as _));
    let stderr = read(child.stderr.take().map(|s| Box::new(s) as _));
    let began = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if began.elapsed() > limit {
            child.kill().ok();
            child.wait().ok();
            panic!(
                "proptastic {} ran past {limit:?}, and was stopped. It said:\n{}{}",
                args.join(" "),
                text(&stdout.join().unwrap()),
                text(&stderr.join().unwrap())
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    };
    Output {
        status,
        stdout: stdout.join().unwrap(),
        stderr: stderr.join().unwrap(),
    }
}

/// The real `swift` searches coverage-guided on Linux; on macOS, where a test target is a bundle
/// fuzz doesn't start yet (S15), it runs rounds of `swift test` and says why. Either finds the
/// fixture's bug.
#[test]
#[ignore = "the real swift, minutes a test: just test-swift, as CI runs"]
fn swiftpm_fuzz_searches_coverage_guided_and_finds_the_bug() {
    require_swift();
    let _one = one_at_a_time();
    let dir = real("fuzz");
    let first = swift(&dir, &["run"]);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    let only = [
        "--only=keepsTheTotal()",
        "--only=testTotalOfOne",
        "--for=4s",
    ];
    let searched = swift_within(&dir, &[&["fuzz"], &only[..]].concat(), FUZZ_LIMIT);
    let stderr = text(&searched.stderr);
    assert_eq!(searched.status.code(), Some(0), "{stderr}");
    let said = if cfg!(target_os = "macos") {
        "fuzz: host rounds, not coverage-guided: swift build --build-tests"
    } else {
        "fuzz: coverage-guided, counting branches in LedgerTests, Ledger"
    };
    assert!(stderr.contains(said), "{stderr}");
    assert!(text(&searched.stdout).contains("nothing found"));
    std::fs::remove_dir_all(dir.join(".build/proptastic/counterexamples")).unwrap();
    let args = [
        "fuzz",
        "--only=sharesAreFair()",
        "--for=20s",
        "--format=jsonl",
    ];
    let found = swift_within(&dir, &args, FUZZ_LIMIT);
    let stdout = text(&found.stdout);
    assert_eq!(
        found.status.code(),
        Some(1),
        "{}{stdout}",
        text(&found.stderr)
    );
    // The library's header for a failure its armed search found, or a round's.
    let header = if cfg!(target_os = "macos") {
        "sharesAreFair() failed after "
    } else {
        " of a search (seed "
    };
    assert!(stdout.contains(header), "{stdout}");
}

/// Where the build with coverage counters fails, fuzz runs rounds of `swift test`, each ended by
/// its share of `--for` through `PROPTASTIC_BUDGET`, which the library honours in an ordinary run:
/// a search of 4 seconds ends in seconds, not when its tries run out. A file where the build's
/// scratch path goes makes it fail on any system.
#[test]
#[ignore = "the real swift, minutes a test: just test-swift, as CI runs"]
fn swiftpm_fuzz_rounds_end_inside_their_budget() {
    require_swift();
    let _one = one_at_a_time();
    let dir = real("rounds");
    let first = swift(&dir, &["run"]);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    std::fs::remove_dir_all(dir.join(".build/proptastic-coverage")).ok();
    std::fs::write(dir.join(".build/proptastic-coverage"), "").unwrap();
    let began = std::time::Instant::now();
    let args = ["fuzz", "--only=keepsTheTotal()", "--for=4s"];
    let searched = swift_within(&dir, &args, FUZZ_LIMIT);
    let took = began.elapsed();
    std::fs::remove_file(dir.join(".build/proptastic-coverage")).ok();
    let stderr = text(&searched.stderr);
    assert_eq!(searched.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains("fuzz: host rounds, not coverage-guided: the build with coverage"),
        "{stderr}"
    );
    assert!(text(&searched.stdout).contains("nothing found"));
    // The rounds' 4 seconds, swift test's build checked each round, and the slack fuzz gives a
    // round past its share; a billion tries would take minutes.
    assert!(
        took < std::time::Duration::from_secs(90),
        "{took:?}: {stderr}"
    );
}
