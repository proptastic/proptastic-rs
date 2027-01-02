//! `proptastic run` on a Gradle or Maven build, end to end: the binary runs the build's wrapper,
//! and reads what it left. The wrapper here is a stand-in that writes the files a real run wrote,
//! of proptastic's quickstart on Gradle (`tests/fixtures/quickstart`) or of its `sample-maven`
//! (`tests/fixtures/sample-maven`), its events stamped as started now, and records the words and
//! variables it was run with. What `run` prints is held to `docs/run.md`, whose
//! outputs were captured from that real run: `PROPTASTIC_DOCS_WRITE=1` writes them again.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The stand-in for the build's wrapper: what a real run wrote, as if it ran now, to `FILES`.
const WRAPPER: &str = r#"#!/bin/sh
case "$*" in *-I*) exit 1;; esac
printf '%s\n' "$@" > host-args.txt
printf '%s\n' "$PROPTASTIC_COMMANDS" "${PROPTASTIC_SEED:-}" "${PROPTASTIC_EVENTS:-unset}" \
  "${PROPTASTIC_TRIES:-}" "${PROPTASTIC_REPLAY:-}" "${PROPTASTIC_TOKENS:-}" > host-env.txt
echo "> Task :test"
if [ -n "$FAKE_RUN" ]; then
  mkdir -p FILES
  cp -R "$FAKE_RUN"/. FILES/
  for event in FILES/events/*.json; do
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
    built(
        name,
        "settings.gradle.kts",
        "rootProject.name = \"quickstart\"\n",
        "gradlew",
        "build/proptastic",
    )
}

/// A Maven build of its own for `name`, with `pom` and the stand-in wrapper.
fn maven(name: &str, pom: &str) -> PathBuf {
    built(name, "pom.xml", pom, "mvnw", "target/proptastic")
}

/// A build of its own for `name`: its build file, and the stand-in as its wrapper, writing to
/// `files`.
fn built(name: &str, build: &str, text: &str, wrapper: &str, files: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-run-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(build), text).unwrap();
    let wrapper = dir.join(wrapper);
    std::fs::write(&wrapper, WRAPPER.replace("FILES", files)).unwrap();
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

/// Each line of `stdout` as JSON.
fn json_lines(stdout: &[u8]) -> Vec<serde_json::Value> {
    text(stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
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
    let now = &masked(now);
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

/// `text` with the agent fence's random token as `0badc0de`, so a page can show it.
fn masked(text: &str) -> String {
    let mut out = text.to_string();
    for marker in ["<<proptastic-data ", "<<end proptastic-data "] {
        let mut from = 0;
        while let Some(at) = out[from..].find(marker) {
            let token = from + at + marker.len();
            out.replace_range(token..token + 8, "0badc0de");
            from = token;
        }
    }
    out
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
    assert_eq!(lines(dir.join("host-args.txt")), ["test", "--rerun"]);
    assert_eq!(
        lines(dir.join("host-env.txt")),
        ["proptastic", "", "unset", "", "", ""]
    );
    let stderr = text(&first.stderr);
    assert!(stderr.starts_with(
        "proptastic: asking Gradle for the build's projects and test tasks\nproptastic: running \
         ./gradlew test --rerun\n> Task :test\n"
    ));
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
        lines(dir.join("host-args.txt")),
        ["test", "--rerun", "--tests", "SortTest.sortKeepsSize"]
    );
    assert_eq!(lines(dir.join("host-env.txt"))[1], "0x2fc03457e2e24c2");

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
    let events = json_lines(&jsonl.stdout);
    let reasons: Vec<&str> = events
        .iter()
        .map(|e| e["reason"].as_str().unwrap())
        .collect();
    assert_eq!(reasons, ["run-started", "property-passed", "run-finished"]);
    assert_eq!(
        events[0]["command"],
        "./gradlew test --rerun --tests SortTest.sortKeepsSize"
    );
    assert_eq!(events[0]["host"], "gradle");
    assert_eq!(events[1]["started"], "2999-01-01T00:00:00.000Z");
    assert_eq!(events[2]["passed"], 1);
    assert_eq!(events[2]["exitCode"], 0);
    let colored = proptastic(
        &dir,
        &["run", "--color=always"],
        Some("quickstart/passes"),
        &[],
    );
    assert!(text(&colored.stdout).contains("\x1b[32m✓\x1b[0m"));
    assert_eq!(lines(dir.join("host-env.txt"))[0], "proptastic");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_build_that_fails_before_any_property_is_host_failed() {
    let dir = project("broken");
    let broken = [("FAKE_EXIT", "1"), ("FAKE_SAYS", "FAILED")];
    let said = proptastic(&dir, &["run", "--format=jsonl"], None, &broken);
    assert_eq!(said.status.code(), Some(3));
    let stderr = text(&said.stderr);
    // The build's two streams are read at once, so their lines may come in either order.
    let (head, tail) = stderr.split_once("Its last lines:\n").unwrap();
    assert_eq!(
        head,
        "proptastic: the build failed before any property ran.\nIt exited with 1. "
    );
    let (quoted, after) = tail.split_once("To see why").unwrap();
    let mut quoted: Vec<&str> = quoted.lines().collect();
    quoted.sort_unstable();
    assert_eq!(quoted, ["  > Task :test", "  BUILD FAILED"]);
    assert_eq!(
        after,
        ", run it as proptastic did:\n  ./gradlew test --rerun\n"
    );
    let events = json_lines(&said.stdout);
    assert_eq!(events[0]["reason"], "run-started");
    assert!(events[0]["chosen"].is_null(), "a first run runs every test");
    let event = events.last().unwrap();
    assert_eq!(event["code"], "host-failed");
    assert_eq!(event["exitCode"], 3);
    assert_eq!(event["help"][0]["command"], "./gradlew test --rerun");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_build_that_wants_a_test_runner_named_says_what_to_add() {
    let dir = project("runner");
    let refused = "FAILED: Testing with VSTest target is no longer supported by \
                   Microsoft.Testing.Platform on .NET 10 SDK and later.";
    let broken = [("FAKE_EXIT", "1"), ("FAKE_SAYS", refused)];
    const RUNNER: &str = "say in global.json, beside the solution or above it, that the tests run \
                          on Microsoft.Testing.Platform:\n  { \"test\": { \"runner\": \
                          \"Microsoft.Testing.Platform\" } }\nTo see why, run it as proptastic \
                          did:\n";
    let kept = proptastic(&dir, &["run", "--format=jsonl"], None, &broken);
    assert_eq!(kept.status.code(), Some(3));
    let stderr = text(&kept.stderr);
    assert!(
        stderr.contains(&format!("\nTo fix it, {RUNNER}")),
        "{stderr}"
    );

    // Shown as it comes, the output isn't read: what the project was restored with says it.
    let project = dir.join("tests/Bank.Tests");
    std::fs::create_dir_all(project.join("obj")).unwrap();
    std::fs::write(project.join("Bank.Tests.csproj"), "<Project/>").unwrap();
    std::fs::write(
        project.join("obj/project.assets.json"),
        r#"{"libraries": {"Microsoft.Testing.Platform.MSBuild/2.5.3": {}}}"#,
    )
    .unwrap();
    let shown = proptastic(&dir, &["run", "--edition=java"], None, &broken);
    assert_eq!(shown.status.code(), Some(3));
    let stderr = text(&shown.stderr);
    let said = "It exited with 1.\nIf it says testing with VSTest is no longer supported, ";
    assert!(stderr.contains(&format!("{said}{RUNNER}")), "{stderr}");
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
        text(&said.stderr)
            .split_once("proptastic: ./gradlew")
            .unwrap()
            .1,
        " test --rerun ran every test, and none was a property: no test called forAll, so \
         there's nothing for proptastic to run.\nTo see why: proptastic doctor\n"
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

/// The event of a health check that failed is the property's failure, not a build's.
#[test]
fn a_failed_health_check_is_the_propertys_failure() {
    let dir = project("health-check");
    let run = dir.join("ended");
    std::fs::create_dir_all(run.join("events")).unwrap();
    let passes = fixtures().join("quickstart/passes");
    std::fs::copy(passes.join("properties.json"), run.join("properties.json")).unwrap();
    let name = std::fs::read_dir(passes.join("events"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name();
    let fixture = "../proptastic-files/tests/fixtures/events/failed-a-health-check.json";
    let line =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture)).unwrap();
    std::fs::write(run.join("events").join(name), line).unwrap();
    let env = [("FAKE_RUN", run.to_str().unwrap()), ("FAKE_EXIT", "1")];
    let said = proptastic(&dir, &["run"], None, &env);
    assert_eq!(said.status.code(), Some(1), "{}", text(&said.stderr));
    let card = text(&said.stdout);
    assert!(card.contains("failed with no counterexample"), "{card}");
    assert!(!text(&said.stderr).contains("the build failed"));
    let events = json_lines(
        &proptastic(
            &dir,
            &["run", "--format=jsonl", "--report=json:r.json"],
            None,
            &env,
        )
        .stdout,
    );
    assert!(
        events
            .iter()
            .any(|event| event["reason"] == "property-inconclusive")
    );
    let last = events.last().unwrap();
    assert_eq!(last["exitCode"], 1);
    assert_eq!(last["inconclusive"][0], "SortTest#sortKeepsSize()");
    let report = std::fs::read_to_string(dir.join("r.json")).unwrap();
    assert!(report.contains("property-inconclusive"), "{report}");
    // From before this run, it isn't this run's.
    let stale = [env[0], env[1], ("FAKE_STALE", "1")];
    proptastic(&dir, &["run"], None, &stale);
    let said = proptastic(&dir, &["run"], None, &stale);
    assert_eq!(said.status.code(), Some(3));
    std::fs::remove_dir_all(dir).ok();
}

/// A run that wrote its property's manifest line, as its start does, and no event, as a process
/// killed leaves it, or a library from before a failed health check wrote one.
#[test]
fn a_property_that_ended_before_its_tries_isnt_said_to_be_gone() {
    let dir = project("ended");
    let quiet = dir.join("quiet");
    std::fs::create_dir_all(&quiet).unwrap();
    let manifest =
        std::fs::read_to_string(fixtures().join("quickstart/passes/properties.json")).unwrap();
    std::fs::write(quiet.join("properties.json"), manifest).unwrap();
    let run = quiet.to_str().unwrap();
    let ended = "SortTest#sortKeepsSize() gave no result: it started, but failed a health check, \
                 gave up or was stopped before its tries were done. The build's output says \
                 which.";
    let failing = [("FAKE_RUN", run), ("FAKE_EXIT", "1")];
    let said = proptastic(&dir, &["run"], None, &failing);
    assert_eq!(said.status.code(), Some(3));
    let stderr = text(&said.stderr);
    assert!(
        stderr.contains(&format!(
            "proptastic: the build failed. {ended}\nIt exited with 1"
        )),
        "{stderr}"
    );
    assert!(text(&said.stdout).contains(&format!(" ! {ended}\n")));
    // The same line again: nothing says it started, as with a test that's gone.
    let said = proptastic(&dir, &["run"], None, &[("FAKE_RUN", run)]);
    assert!(text(&said.stderr).contains("none of the properties chosen ran"));
    // Another seed is another start, and this build passed.
    let manifest = std::fs::read_to_string(quiet.join("properties.json")).unwrap();
    let again = manifest.replace("0x5b9d79b7fb51deb1", "0x7");
    std::fs::write(quiet.join("properties.json"), again).unwrap();
    let said = proptastic(&dir, &["run"], None, &[("FAKE_RUN", run)]);
    assert_eq!(said.status.code(), Some(2));
    let stderr = text(&said.stderr);
    assert!(
        stderr.contains(&format!("passed, and no property finished. {ended}")),
        "{stderr}"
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
            .contains(" ! didn't run: SortTest#sortIsOrdered(). The manifest has it, but the build ran no test by that name"),
        "{}",
        text(&said.stdout)
    );
    assert_eq!(
        lines(dir.join("host-args.txt")),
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

/// A build that failed may never have reached a property, so its manifest isn't blamed.
#[test]
fn a_build_that_fails_doesnt_say_a_property_is_gone() {
    let dir = project("failed-partly");
    let manifest =
        std::fs::read_to_string(fixtures().join("quickstart/passes/properties.json")).unwrap();
    let line = manifest.lines().nth(1).unwrap();
    let other = line.replace("sortKeepsSize", "sortIsOrdered");
    let two = manifest.replace(line, &format!("{line},\n{other}"));
    let files = dir.join("build/proptastic");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("properties.json"), two).unwrap();
    let broken = [("FAKE_EXIT", "1")];
    for only in [None, Some("--only=SortTest#sortIsOrdered()")] {
        let args: Vec<&str> = ["run"].into_iter().chain(only).collect();
        let said = proptastic(&dir, &args, None, &broken);
        assert_eq!(said.status.code(), Some(3));
        let stdout = text(&said.stdout);
        assert!(!stdout.contains("didn't run"), "{stdout}");
        assert!(
            text(&said.stderr).contains("the build failed before any property ran."),
            "{}",
            text(&said.stderr)
        );
    }
    let said = proptastic(&dir, &["run"], Some("quickstart/passes"), &broken);
    assert_eq!(said.status.code(), Some(3));
    let stdout = text(&said.stdout);
    assert!(
        stdout.contains("\n ! didn't run, as the build failed: SortTest#sortIsOrdered().\n"),
        "{stdout}"
    );
    assert!(!stdout.contains("manifest"), "{stdout}");
    std::fs::remove_dir_all(dir).ok();
}

/// `--only` naming two properties the manifest has, of which the runner selected a test for one:
/// the one that didn't run blames the filter made from its id, in the summary and to an agent,
/// with deleting the manifest left for a test that's gone or renamed.
#[test]
fn a_property_named_that_didnt_run_beside_one_that_did_blames_the_filter() {
    let dir = project("partly-named");
    let manifest =
        std::fs::read_to_string(fixtures().join("quickstart/passes/properties.json")).unwrap();
    let line = manifest.lines().nth(1).unwrap();
    let other = line.replace("sortKeepsSize", "sortIsOrdered");
    let two = manifest.replace(line, &format!("{line},\n{other}"));
    let files = dir.join("build/proptastic");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("properties.json"), &two).unwrap();
    let both = ["run", "--only=sortKeepsSize", "--only=sortIsOrdered"];
    let blamed = "didn't run: SortTest#sortIsOrdered(). The test runner selected no test for it, \
                  though the manifest has it, so the filter proptastic made from its id names \
                  its test otherwise than the runner does. If it's gone or renamed instead, \
                  delete the manifest, properties.json, and run again to register the \
                  properties afresh.";
    let said = proptastic(&dir, &both, Some("quickstart/passes"), &[]);
    assert_eq!(said.status.code(), Some(0), "{}", text(&said.stderr));
    let summary = text(&said.stdout);
    assert!(summary.contains(&format!("\n ! {blamed}\n")), "{summary}");
    std::fs::write(files.join("properties.json"), &two).unwrap();
    let agent = proptastic(
        &dir,
        &[both.as_slice(), &["--format=agent"]].concat(),
        Some("quickstart/passes"),
        &[],
    );
    assert_eq!(agent.status.code(), Some(0), "{}", text(&agent.stderr));
    let notes = text(&agent.stdout);
    assert!(notes.contains(&format!("\nnote: {blamed}\n")), "{notes}");
    std::fs::remove_dir_all(dir).ok();
}

/// The build is asked for each property a pattern matches by its exact name, never for the pattern;
/// `--skip` takes some away; and a property it leaves out isn't run by its class run whole.
#[test]
fn a_pattern_and_a_skip_reach_the_build_as_each_propertys_exact_name() {
    let dir = project("patterns");
    let manifest =
        std::fs::read_to_string(fixtures().join("quickstart/passes/properties.json")).unwrap();
    let line = manifest.lines().nth(1).unwrap();
    let other = line.replace("sortKeepsSize", "sortIsOrdered");
    let two = manifest.replace(line, &format!("{line},\n{other}"));
    let files = dir.join("build/proptastic");
    std::fs::create_dir_all(&files).unwrap();
    let ran = |choice: &[&str], exit: i32| {
        std::fs::write(files.join("properties.json"), &two).unwrap();
        std::fs::remove_file(dir.join("host-args.txt")).ok();
        let args = [&["run"], choice].concat();
        let said = proptastic(&dir, &args, Some("quickstart/passes"), &[]);
        assert_eq!(said.status.code(), Some(exit), "{}", text(&said.stderr));
        text(&said.stderr)
    };
    let tests = |names: &[&str]| -> Vec<String> {
        let chosen = names.iter().flat_map(|name| ["--tests", name]);
        ["test", "--rerun"]
            .into_iter()
            .chain(chosen)
            .map(String::from)
            .collect()
    };
    let host = || lines(dir.join("host-args.txt"));
    ran(&["--only=SortTest#*"], 0);
    let both = ["SortTest.sortKeepsSize", "SortTest.sortIsOrdered"];
    assert_eq!(host(), tests(&both));
    ran(&["--only=SortTest#*", "--skip=*Ordered*"], 0);
    assert_eq!(host(), tests(&both[..1]));
    ran(&["--skip=sortIsOrdered"], 0);
    assert_eq!(host(), tests(&both[..1]));
    let nothing = ran(&["--skip=*"], 2);
    assert!(
        nothing.starts_with("proptastic: --skip leaves out every property here, "),
        "{nothing}"
    );
    assert!(!dir.join("host-args.txt").exists(), "nothing ran");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn settings_reach_the_build_as_variables() {
    let dir = project("settings");
    let replay = proptastic(&dir, &["run", "--replay"], Some("quickstart/passes"), &[]);
    assert_eq!(replay.status.code(), Some(0));
    assert_eq!(lines(dir.join("host-env.txt"))[3], "0");
    let tries = proptastic(
        &dir,
        &["run", "--tries=7", "--", "--offline"],
        Some("quickstart/passes"),
        &[],
    );
    assert_eq!(tries.status.code(), Some(0));
    assert_eq!(lines(dir.join("host-env.txt"))[3], "7");
    assert_eq!(
        lines(dir.join("host-args.txt")).last().unwrap(),
        "--offline"
    );
    let one = [
        "run",
        "--replay=pt1_50f2b393_1_z3",
        "--only=sortKeepsSize",
        "--tokens",
    ];
    let token = proptastic(&dir, &one, Some("quickstart/passes"), &[]);
    assert_eq!(token.status.code(), Some(0));
    assert_eq!(
        lines(dir.join("host-env.txt"))[3..],
        ["", "pt1_50f2b393_1_z3", "on"]
    );
    let both = proptastic(&dir, &["run", "--replay", "--tries=7"], None, &[]);
    assert_eq!(both.status.code(), Some(2));
    assert!(text(&both.stderr).contains("--replay runs no new tries"));
    let events = [("PROPTASTIC_EVENTS", "false")];
    proptastic(&dir, &["run"], Some("quickstart/passes"), &events);
    assert_eq!(lines(dir.join("host-env.txt"))[2], "unset");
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

/// The sample-maven's three runs, as the docs show them: the first runs every test and registers
/// the five properties, one of which fails as Surefire's sample means it to, its rerun line runs it
/// alone from the same seed, and `--only` runs two by name, joined by `+` in one class.
#[test]
fn the_sample_maven_runs_as_the_docs_show() {
    let dir = maven("sample-maven", "<project/>\n");
    let failing = [("FAKE_EXIT", "1"), ("FAKE_SAYS", "FAILURE")];
    let first = proptastic(
        &dir,
        &["run", "--format=full"],
        Some("sample-maven/first"),
        &failing,
    );
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    documented("maven-first", &text(&first.stdout));
    assert_eq!(lines(dir.join("host-args.txt")), ["test"]);
    assert!(text(&first.stderr).starts_with("proptastic: running ./mvnw test\n"));

    let rerun = [
        "run",
        "--only=com.example.SurefireProperties#aFailurePrintsMavensRerunLine()",
        "--seed=0xaaa2364ca95a90c",
        "--format=full",
    ];
    let again = proptastic(&dir, &rerun, Some("sample-maven/rerun"), &failing);
    assert_eq!(again.status.code(), Some(1), "{}", text(&again.stderr));
    documented("maven-rerun", &text(&again.stdout));
    assert_eq!(
        lines(dir.join("host-args.txt")),
        [
            "test",
            "-Dtest=com.example.SurefireProperties#aFailurePrintsMavensRerunLine",
            "-Dsurefire.failIfNoSpecifiedTests=false"
        ]
    );
    assert_eq!(lines(dir.join("host-env.txt"))[1], "0xaaa2364ca95a90c");

    let only = [
        "run",
        "--only=reversesTwice",
        "--only=sortsAsTheJdkDoes",
        "--format=full",
    ];
    let two = proptastic(&dir, &only, Some("sample-maven/only"), &[]);
    assert_eq!(two.status.code(), Some(0), "{}", text(&two.stderr));
    documented("maven-only", &text(&two.stdout));
    assert_eq!(
        lines(dir.join("host-args.txt"))[1],
        "-Dtest=com.example.ListsProperties#reversesTwice+sortsAsTheJdkDoes"
    );
    std::fs::remove_dir_all(dir).ok();
}

/// `--only` on a property the manifest has, whose test the host's filter then matched none of, as
/// Surefire passes with `failIfNoSpecifiedTests=false`: the runner selected no test, which is
/// said with the command that ran, not that the property is gone.
#[test]
fn a_property_named_whose_filter_selected_no_test_is_said_so() {
    let dir = maven("none-selected", "<project/>\n");
    let first = proptastic(&dir, &["run"], Some("sample-maven/only"), &[]);
    assert_eq!(first.status.code(), Some(0), "{}", text(&first.stderr));
    std::fs::remove_dir_all(dir.join("target/proptastic/events")).unwrap();
    let said = proptastic(&dir, &["run", "--only=reversesTwice"], None, &[]);
    assert_eq!(said.status.code(), Some(2), "{}", text(&said.stderr));
    assert_eq!(
        text(&said.stderr).lines().last().unwrap(),
        "proptastic: ./mvnw test -Dtest='com.example.ListsProperties#reversesTwice' \
         -Dsurefire.failIfNoSpecifiedTests=false passed, and the test runner selected no test \
         for com.example.ListsProperties#reversesTwice(): the host's filter matched no test, \
         though the manifest has it, so the filter proptastic made from its id names its test \
         otherwise than the runner does. If it's gone or renamed instead, delete the manifest, \
         properties.json, and run again to register the properties afresh."
    );
    std::fs::remove_dir_all(dir).ok();
}

/// A class that calls `forAll` and that Surefire doesn't include is named, with the include that
/// runs it: beside the summary, and as the reason when no property ran.
#[test]
fn a_class_surefire_doesnt_include_is_named_with_its_include() {
    let dir = maven("not-included", "<project/>\n");
    let source = dir.join("src/test/java/com/example/ListsProperties.java");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, "class ListsProperties { void p() { forAll(x); } }").unwrap();
    let said = proptastic(&dir, &["run", "--format=jsonl"], None, &[]);
    assert_eq!(said.status.code(), Some(2));
    assert!(
        text(&said.stderr).contains(
            "proptastic: ./mvnw test passed, and no property ran. Surefire didn't run \
             ListsProperties, though it calls forAll: it runs only classes named *Test, Test*, \
             *Tests or *TestCase unless the pom includes others. To run it, add \
             <include>**/*Properties.java</include> to Surefire's <includes> in pom.xml."
        ),
        "{}",
        text(&said.stderr)
    );
    // Once a run registers ListsProperties, only a class no run has registered is named.
    let other = dir.join("src/test/java/com/example/Checks.java");
    std::fs::write(&other, "class Checks { void p() { forAll(x); } }").unwrap();
    let beside = proptastic(&dir, &["run"], Some("sample-maven/only"), &[]);
    assert_eq!(beside.status.code(), Some(0), "{}", text(&beside.stderr));
    assert!(
        text(&beside.stdout).contains(
            " ! Surefire didn't run Checks, though it calls forAll: it runs only classes named \
             *Test, Test*, *Tests or *TestCase unless the pom includes others. To run it, add \
             <include>**/Checks.java</include> to Surefire's <includes> in pom.xml.\n"
        ),
        "{}",
        text(&beside.stdout)
    );
    let warned = proptastic(
        &dir,
        &["run", "--format=jsonl"],
        Some("sample-maven/only"),
        &[],
    );
    let finished = json_lines(&warned.stdout).pop().unwrap();
    assert!(
        finished["warnings"][0]
            .as_str()
            .unwrap()
            .starts_with("Surefire didn't run Checks"),
        "{finished}"
    );
    let agent = proptastic(
        &dir,
        &["run", "--format=agent"],
        Some("sample-maven/only"),
        &[],
    );
    assert!(
        text(&agent.stdout).contains("\nnote: Surefire didn't run Checks"),
        "{}",
        text(&agent.stdout)
    );
    std::fs::remove_dir_all(dir).ok();
}

/// A Maven build beside a Gradle one, run on Maven by `--host=maven`: each failure's rerun line
/// names the host, so it runs on Maven as printed and not on the Gradle the files would choose.
#[test]
fn a_maven_build_beside_gradle_is_run_again_on_maven() {
    let dir = maven("beside-gradle", "<project/>\n");
    std::fs::write(
        dir.join("settings.gradle.kts"),
        "rootProject.name = \"x\"\n",
    )
    .unwrap();
    let failing = [("FAKE_EXIT", "1"), ("FAKE_SAYS", "FAILURE")];
    let id = "com.example.SurefireProperties#aFailurePrintsMavensRerunLine()";
    let rerun = format!("proptastic run --host=maven --only='{id}' --seed=0xaaa2364ca95a90c");
    let full = proptastic(
        &dir,
        &["run", "--host=maven", "--format=full"],
        Some("sample-maven/first"),
        &failing,
    );
    assert_eq!(full.status.code(), Some(1), "{}", text(&full.stderr));
    let said = text(&full.stdout);
    assert!(said.contains(&format!("rerun: {rerun}\n")), "{said}");
    assert!(said.contains(&format!(" Next: {rerun}\n")), "{said}");
    assert!(!said.contains("proptastic run --only"), "{said}");
    let jsonl = proptastic(
        &dir,
        &["run", "--host=maven", "--format=jsonl"],
        Some("sample-maven/first"),
        &failing,
    );
    let failed = json_lines(&jsonl.stdout)
        .into_iter()
        .find(|event| event["reason"] == "property-failed")
        .unwrap();
    assert_eq!(failed["rerun"], rerun.as_str());
    assert!(failed["rendered"].as_str().unwrap().contains(&rerun));
    // The event the library wrote is as it wrote it: only what the CLI prints names the host.
    let written = std::fs::read_dir(dir.join("target/proptastic/events"))
        .unwrap()
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .find(|line| line.contains("aFailurePrintsMavensRerunLine"))
        .unwrap();
    assert!(!written.contains("--host"), "{written}");

    // The line as a shell reads it: its words, the id's quotes taken away.
    let unquoted = rerun.replace('\'', "");
    let again: Vec<&str> = unquoted.split(' ').skip(1).collect();
    let rerun_ran = proptastic(&dir, &again, Some("sample-maven/rerun"), &failing);
    assert_eq!(
        rerun_ran.status.code(),
        Some(1),
        "{}",
        text(&rerun_ran.stderr)
    );
    assert!(text(&rerun_ran.stderr).starts_with("proptastic: running ./mvnw test -Dtest="));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_maven_build_with_no_wrapper_and_no_maven_is_said() {
    let dir = maven("nomvnw", "<project/>\n");
    std::fs::remove_file(dir.join("mvnw")).unwrap();
    let said = proptastic(&dir, &["run"], None, &[("PATH", "")]);
    assert_eq!(said.status.code(), Some(2));
    assert!(
        text(&said.stderr).contains(
            "is a Maven build, and there's no Maven wrapper (mvnw) in it or above it, nor mvn on \
             the PATH"
        ),
        "{}",
        text(&said.stderr)
    );
    std::fs::remove_dir_all(dir).ok();
}

/// The sample-maven's first run, as a coding agent reads it: the verdict, the rules, and the
/// failure fenced as data with what to run.
#[test]
fn an_agent_reads_the_sample_mavens_first_run_as_the_docs_show() {
    let dir = maven("agent", "<project/>\n");
    let failing = [("FAKE_EXIT", "1"), ("FAKE_SAYS", "FAILURE")];
    let said = proptastic(
        &dir,
        &["run", "--format=agent"],
        Some("sample-maven/first"),
        &failing,
    );
    assert_eq!(said.status.code(), Some(1), "{}", text(&said.stderr));
    assert_eq!(text(&said.stderr), "", "the build's output is kept back");
    documented("maven-agent", &text(&said.stdout));
    let by_variable = proptastic(
        &dir,
        &["run"],
        Some("sample-maven/first"),
        &[("PROPTASTIC_AGENT", "1"), ("FAKE_EXIT", "1")],
    );
    assert!(text(&by_variable.stdout).starts_with("proptastic: FAIL · 1 failed, 4 passed"));
    std::fs::remove_dir_all(dir).ok();
}

/// A pom whose Surefire sets `proptastic.tries=1000` beats `--tries=50`, and the run says so, from
/// a real run's manifest.
#[test]
fn the_builds_own_setting_beating_an_option_is_said_as_the_docs_show() {
    let dir = maven("override", "<project/>\n");
    let files = dir.join("target/proptastic");
    std::fs::create_dir_all(&files).unwrap();
    let manifest = fixtures().join("sample-maven/override/properties.json");
    std::fs::copy(manifest, files.join("properties.json")).unwrap();
    let asked = [
        "run",
        "--only=reversesTwice",
        "--only=sortsAsTheJdkDoes",
        "--tries=50",
        "--format=full",
    ];
    let said = proptastic(&dir, &asked, Some("sample-maven/override"), &[]);
    assert_eq!(said.status.code(), Some(0), "{}", text(&said.stderr));
    documented("maven-override", &text(&said.stdout));
    assert_eq!(lines(dir.join("host-env.txt"))[3], "50");
    let jsonl = proptastic(
        &dir,
        &["run", "--only=reversesTwice", "--replay", "--format=jsonl"],
        Some("sample-maven/override"),
        &[],
    );
    let finished = json_lines(&jsonl.stdout).pop().unwrap();
    assert_eq!(finished["overridden"][0]["setting"], "tries");
    assert_eq!(finished["overridden"][0]["option"], "--replay");
    assert_eq!(finished["overridden"][0]["ran"], "1000");
    assert_eq!(finished["overridden"][0]["by"], "build");
    std::fs::remove_dir_all(dir).ok();
}

/// A stand-in for a build of two modules, `:core` with `test` and `docsTest`, and `:app` in
/// `applications/app`: it answers the projects' query as Gradle's init script does, and otherwise
/// writes each module's files from a real run of that build, as if it ran now.
const MULTI: &str = r#"#!/bin/sh
here=$(pwd -P)
case "$*" in *-I*)
  printf 'proptastic-project\t:\t%s\t\n' "$here"
  printf 'proptastic-project\t:app\t%s/applications/app\ttest\n' "$here"
  printf 'proptastic-project\t:core\t%s/core\tdocsTest,test\n' "$here"
  exit 0;;
esac
printf '%s\n' "$@" > host-args.txt
for module in core applications/app; do
  mkdir -p "$module/build"
  cp -R "$FAKE_RUN/$module/proptastic" "$module/build/"
  for event in "$module"/build/proptastic/events/*.json; do
    sed 's/"started":"[^"]*"/"started":"2999-01-01T00:00:00.000Z"/' "$event" > "$event.new"
    mv "$event.new" "$event"
  done
done
"#;

/// A build whose module isn't where its path says, `:app` in `applications/app`, and whose `:core`
/// has a `docsTest` task: each property runs under the task that ran it, by its project's real
/// path, as a real run of that build did.
#[test]
fn each_property_runs_under_its_task_by_its_projects_real_path() {
    let dir = built(
        "multi",
        "settings.gradle.kts",
        "include(\"core\", \"app\")\nproject(\":app\").projectDir = file(\"applications/app\")\n",
        "gradlew",
        "build/proptastic",
    );
    std::fs::write(dir.join("gradlew"), MULTI).unwrap();
    let run = fixtures().join("gradle-multi");
    for module in ["core", "applications/app"] {
        let files = dir.join(module).join("build/proptastic");
        std::fs::create_dir_all(&files).unwrap();
        let manifest = run.join(module).join("proptastic/properties.json");
        std::fs::copy(manifest, files.join("properties.json")).unwrap();
    }
    let said = proptastic(&dir, &["run", "--format=full"], Some("gradle-multi"), &[]);
    assert_eq!(said.status.code(), Some(0), "{}", text(&said.stderr));
    documented("gradle-multi", &text(&said.stdout));
    assert_eq!(
        lines(dir.join("host-args.txt")),
        [
            ":app:test",
            "--rerun",
            "--tests",
            "app.AppTest.appHolds",
            ":core:docsTest",
            "--rerun",
            "--tests",
            "core.DocsProperties.docsHold",
            ":core:test",
            "--rerun",
            "--tests",
            "core.SortTest.holds",
            "--continue"
        ]
    );
    std::fs::remove_dir_all(dir).ok();
}

/// A property added since the manifest was written: a bare run runs the classes whose source
/// changed and calls `forAll` whole, beside the properties it knows, and registers what they add,
/// as a real run of that build did.
#[test]
fn a_property_added_since_the_manifest_runs_and_is_registered() {
    let dir = built(
        "added",
        "settings.gradle.kts",
        "include(\"core\", \"app\")\nproject(\":app\").projectDir = file(\"applications/app\")\n",
        "gradlew",
        "build/proptastic",
    );
    std::fs::write(dir.join("gradlew"), MULTI).unwrap();
    let before = fixtures().join("gradle-multi");
    let an_hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    for module in ["core", "applications/app"] {
        let files = dir.join(module).join("build/proptastic");
        std::fs::create_dir_all(&files).unwrap();
        let manifest = files.join("properties.json");
        std::fs::copy(
            before.join(module).join("proptastic/properties.json"),
            &manifest,
        )
        .unwrap();
        let file = std::fs::File::options()
            .write(true)
            .open(&manifest)
            .unwrap();
        file.set_modified(an_hour_ago).unwrap();
    }
    let sources = dir.join("core/src/test/java/core");
    std::fs::create_dir_all(&sources).unwrap();
    for class in ["SortTest.java", "NewProperties.java"] {
        let source = fixtures().join("gradle-added/sources").join(class);
        std::fs::copy(source, sources.join(class)).unwrap();
        // macOS's copy keeps the fixture's own time, which can be older than the manifest's
        let copied = std::fs::File::options()
            .write(true)
            .open(sources.join(class))
            .unwrap();
        copied.set_modified(std::time::SystemTime::now()).unwrap();
    }
    let said = proptastic(&dir, &["run", "--format=full"], Some("gradle-added"), &[]);
    assert_eq!(said.status.code(), Some(0), "{}", text(&said.stderr));
    documented("gradle-added", &text(&said.stdout));
    let args = lines(dir.join("host-args.txt")).join(" ");
    assert!(
        args.ends_with(
            ":core:test --rerun --tests core.SortTest.holds --tests core.NewProperties --tests \
             core.SortTest --continue"
        ),
        "{args}"
    );
    let only = proptastic(&dir, &["run", "--only=appHolds"], Some("gradle-added"), &[]);
    assert_eq!(only.status.code(), Some(0), "{}", text(&only.stderr));
    assert_eq!(
        lines(dir.join("host-args.txt")).join(" "),
        ":app:test --rerun --tests app.AppTest.appHolds",
        "--only runs only what it names"
    );
    std::fs::remove_dir_all(dir).ok();
}
