//! `proptastic example` end to end, on what a real run of a Gradle build left: the calendar whose
//! November has 31 days (`tests/fixtures/calendar`). The wrapper here is a stand-in: it fails to
//! compile when the pinned line has a string in it, else writes the events that run wrote,
//! stamped as started now. What `example` prints is held to `docs/example.md`:
//! `PROPTASTIC_DOCS_WRITE=1` writes it again.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The stand-in for the build's wrapper.
const WRAPPER: &str = r#"#!/bin/sh
case "$*" in *-I*) exit 1;; esac
printf '%s\n' "$@" > host-args.txt
printf '%s\n' "$PROPTASTIC_TRIES" > host-env.txt
if grep -q 'example("' src/test/java/calendar/CalendarTest.java; then
  echo "CalendarTest.java:30: error: incompatible types: String cannot be converted to Integer"
  echo "BUILD FAILED"
  exit 1
fi
if [ -n "$FAKE_RUN" ]; then
  mkdir -p build/proptastic/events
  for event in "$FAKE_RUN"/events/*.json; do
    sed 's/"started":"[^"]*"/"started":"2999-01-01T00:00:00.000Z"/' "$event" \
      > "build/proptastic/events/$(basename "$event")"
  done
fi
exit "${FAKE_EXIT:-0}"
"#;

const ID: &str = "c890c8808";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/calendar")
}

/// A Gradle build of its own, called `name`, with what the calendar's run left in it.
fn project(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("proptastic-example-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("build")).unwrap();
    std::fs::write(
        dir.join("settings.gradle.kts"),
        "rootProject.name = \"calendar\"\n",
    )
    .unwrap();
    let wrapper = dir.join("gradlew");
    std::fs::write(&wrapper, WRAPPER).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    copy(&fixture().join("files"), &dir.join("build/proptastic"));
    copy(&fixture().join("src"), &dir.join("src"));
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

/// `proptastic` with `args` in `dir`, its environment cleared of what would change its answer.
fn proptastic(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args).current_dir(dir);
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

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// The output `docs/example.md` shows under `<!-- output: name -->`; with
/// `PROPTASTIC_DOCS_WRITE=1`, `now` is written there instead.
fn documented(name: &str, now: &str) {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/example.md");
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
        "docs/example.md's {name} isn't what proptastic example prints now (just docs-output):\n{now}"
    );
    std::fs::write(&page, format!("{}{now}{}", &text[..start], &text[end..])).unwrap();
}

fn source(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("src/test/java/calendar/CalendarTest.java")).unwrap()
}

fn proposals(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(".proptastic/proposals.yaml")).ok()
}

const PINNED: &str = "        .example(1).via(\"proptastic: c890c8808\")\n";

#[test]
fn a_counterexample_is_proposed_accepted_and_taken_out_again() {
    let dir = project("flow");
    let fake = fixture().join("files");
    let fake = [("FAKE_RUN", fake.to_str().unwrap())];
    let listed = proptastic(&dir, &["example"], &[]);
    assert_eq!(listed.status.code(), Some(0), "{}", stderr(&listed));
    documented("list", &stdout(&listed));
    let proposed = proptastic(
        &dir,
        &[
            "example",
            ID,
            "--propose",
            "--reason=November has 30 days in every year",
        ],
        &[("CI", "true")],
    );
    assert_eq!(proposed.status.code(), Some(0), "{}", stderr(&proposed));
    documented("propose", &stdout(&proposed));
    let yaml = proposals(&dir).unwrap();
    assert!(
        yaml.contains("    at: 'calendar/CalendarTest.java:29'\n"),
        "{yaml}"
    );
    assert!(yaml.contains("    code: 'forAll(integers().atLeast(1).atMost(3_000))'\n"));
    assert!(yaml.contains("    found: run\n    when: '2026-12-03T07:02:19.420Z'\n"));
    assert!(stdout(&proptastic(&dir, &["example"], &[])).contains(" Proposed ─"));
    let ci = proptastic(&dir, &["example", ID, "--accept"], &[("CI", "true")]);
    assert_eq!(ci.status.code(), Some(1));
    documented("ci", &stderr(&ci));
    let accepted = proptastic(&dir, &["example", ID, "--accept"], &fake);
    assert_eq!(accepted.status.code(), Some(0), "{}", stderr(&accepted));
    documented("accept", &stdout(&accepted));
    assert!(source(&dir).contains(&format!(
        "3_000))\n{PINNED}        .check(year -> assertTrue"
    )));
    assert_eq!(
        std::fs::read_to_string(dir.join("host-env.txt")).unwrap(),
        "0\n"
    );
    assert_eq!(proposals(&dir), None);
    let counterexamples = dir.join("build/proptastic/counterexamples");
    assert_eq!(std::fs::read_dir(&counterexamples).unwrap().count(), 0);
    let removed = proptastic(&dir, &["example", ID, "--remove"], &[]);
    assert_eq!(removed.status.code(), Some(0), "{}", stderr(&removed));
    documented("remove", &stdout(&removed));
    assert!(!source(&dir).contains("proptastic: c890c8808"));
    let again = proptastic(&dir, &["example", ID, "--remove"], &[]);
    assert_eq!(again.status.code(), Some(1));
    assert!(stderr(&again).contains("there's no proposal c890c8808, and no line pinning it"));
    let nothing = proptastic(&dir, &["example"], &[]);
    assert!(stdout(&nothing).starts_with("nothing is waiting"));
}

#[test]
fn a_property_that_fails_with_no_counterexample_once_pinned_is_said() {
    let dir = project("ended");
    let run = dir.join("ended");
    std::fs::create_dir_all(run.join("events")).unwrap();
    let line = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../proptastic-files/tests/fixtures/events/failed-a-health-check.json");
    let line = std::fs::read_to_string(line).unwrap();
    std::fs::write(
        run.join("events/calendar.CalendarTest_novemberHas30Days__-873013e2.json"),
        line.replace("2026-12-03T03:56:14.945Z", "2999-01-01T00:00:00.000Z"),
    )
    .unwrap();
    let env = [("FAKE_RUN", run.to_str().unwrap())];
    let pinned = proptastic(&dir, &["example", ID], &env);
    assert!(
        stdout(&pinned).contains(
            "passes on it, but the property failed with no counterexample: evens failed a health \
             check (seed 0x5eed)"
        ),
        "{}{}",
        stdout(&pinned),
        stderr(&pinned)
    );
}

#[test]
fn a_counterexample_pinned_by_a_person_is_checked_and_its_fix_seen() {
    let dir = project("pin");
    let passes =
        std::env::temp_dir().join(format!("proptastic-example-{}-passes", std::process::id()));
    std::fs::create_dir_all(passes.join("events")).unwrap();
    let passed = std::fs::read_to_string(
        fixture()
            .join("files/events/calendar.CalendarTest_everyMonthHasAtLeast28Days__-54d4a378.json"),
    )
    .unwrap()
    .replace("everyMonthHasAtLeast28Days", "novemberHas30Days");
    std::fs::write(
        passes.join("events/calendar.CalendarTest_novemberHas30Days__-873013e2.json"),
        passed,
    )
    .unwrap();
    let pinned = proptastic(
        &dir,
        &["example", ID],
        &[("FAKE_RUN", passes.to_str().unwrap())],
    );
    assert_eq!(pinned.status.code(), Some(0), "{}", stderr(&pinned));
    assert!(
        stdout(&pinned).contains("passes with it: the fix is in"),
        "{}",
        stdout(&pinned)
    );
    assert!(source(&dir).contains(PINNED));
    let changed = source(&dir).replace(
        ".via(\"proptastic: c890c8808\")\n",
        ".via(\"proptastic: c890c8808\") // the 1st\n",
    );
    std::fs::write(
        dir.join("src/test/java/calendar/CalendarTest.java"),
        changed,
    )
    .unwrap();
    let changed = proptastic(&dir, &["example", ID, "--remove"], &[]);
    assert_eq!(changed.status.code(), Some(1));
    assert!(
        stderr(&changed).contains("has changed since proptastic pinned it"),
        "{}",
        stderr(&changed)
    );
    std::fs::remove_dir_all(passes).ok();
}

#[test]
fn a_pinned_line_that_doesnt_compile_is_taken_out_again() {
    let dir = project("compile");
    proptastic(&dir, &["example", ID, "--propose", "--reason=r"], &[]);
    let yaml = proposals(&dir)
        .unwrap()
        .replace("pin: '.example(1)'", "pin: '.example(\"one\")'");
    std::fs::write(dir.join(".proptastic/proposals.yaml"), yaml).unwrap();
    let before = source(&dir);
    let failed = proptastic(&dir, &["example", ID, "--accept"], &[]);
    assert_eq!(failed.status.code(), Some(1));
    assert!(
        stderr(&failed).starts_with(
            "proptastic: the line pinning c890c8808 in src/test/java/calendar/CalendarTest.java \
         didn't compile, or the build failed before the property ran, so it was taken out again. \
         Its last lines:\n  CalendarTest.java:30: error: incompatible types"
        ),
        "{}",
        stderr(&failed)
    );
    assert_eq!(source(&dir), before);
    assert!(proposals(&dir).is_some(), "the proposal stays");
    let silent = proptastic(&dir, &["example", ID], &[("FAKE_EXIT", "0")]);
    assert_eq!(silent.status.code(), Some(0), "{}", stderr(&silent));
    assert!(stdout(&silent).contains("wrote no event for the property"));
}

#[test]
fn a_chain_or_a_line_it_cant_edit_is_refused_with_the_line_to_paste() {
    let dir = project("refused");
    proptastic(&dir, &["example", ID, "--propose", "--reason=r"], &[]);
    let file = dir.join("src/test/java/calendar/CalendarTest.java");
    let moved = source(&dir).replace(
        "  void novemberHas30Days() {\n",
        "  void novemberHas30Days() {\n    // moved\n",
    );
    std::fs::write(&file, &moved).unwrap();
    let accepted = proptastic(&dir, &["example", ID, "--accept"], &[]);
    assert_eq!(accepted.status.code(), Some(1));
    assert_eq!(
        stderr(&accepted),
        "proptastic: c890c8808 wasn't pinned, as line 29 of src/test/java/calendar/CalendarTest.java \
         isn't what was proposed now, which was `forAll(integers().atLeast(1).atMost(3_000))`: \
         proptastic changed nothing. Paste this line into the chain of \
         CalendarTest#novemberHas30Days yourself:\n  .example(1).via(\"proptastic: c890c8808\")\n"
    );
    let pinned = proptastic(&dir, &["example", ID], &[]);
    assert_eq!(pinned.status.code(), Some(1));
    assert!(
        stderr(&pinned).contains("that line has no forAll( now"),
        "{}",
        stderr(&pinned)
    );
    std::fs::remove_file(&file).unwrap();
    let gone = proptastic(&dir, &["example", ID], &[]);
    assert!(
        stderr(&gone).contains("calendar/CalendarTest.java isn't there now"),
        "{}",
        stderr(&gone)
    );
    assert_eq!(source_or_none(&file), None);
}

/// The manifest has each `forAll`'s line as its last run found it, and a pin put in above moves
/// the ones below down before they run again.
#[test]
fn a_chain_below_one_just_pinned_is_found_where_the_pin_moved_it() {
    let dir = project("below");
    let file = dir.join("src/test/java/calendar/CalendarTest.java");
    let first = "integers().atLeast(1).atMost(12), integers().atLeast(1).atMost(3_000))\n";
    let pinned_above = source(&dir).replace(
        first,
        &format!("{first}        .example(2, 1).via(\"proptastic: c00000001\")\n"),
    );
    assert_ne!(pinned_above, source(&dir));
    let proposed = proptastic(&dir, &["example", ID, "--propose", "--reason=r"], &[]);
    assert_eq!(proposed.status.code(), Some(0), "{}", stderr(&proposed));
    std::fs::write(&file, &pinned_above).unwrap();
    // The proposal's line moved, but its code didn't change, so a prune keeps it.
    let pruned = proptastic(&dir, &["example", "--prune"], &[]);
    assert!(
        stdout(&pruned).contains("and 0 proposals"),
        "{}",
        stdout(&pruned)
    );
    let accepted = proptastic(&dir, &["example", ID, "--accept"], &[]);
    assert_eq!(accepted.status.code(), Some(0), "{}", stderr(&accepted));
    assert!(stdout(&accepted).contains("CalendarTest.java:31, CalendarTest#novemberHas30Days"));
    let expected = pinned_above.replace(
        "    forAll(integers().atLeast(1).atMost(3_000))\n        .check(year",
        &format!("    forAll(integers().atLeast(1).atMost(3_000))\n{PINNED}        .check(year"),
    );
    assert_ne!(expected, pinned_above);
    assert_eq!(source(&dir), expected);
}

/// A counterexample proposed below a pin is proposed on the line its chain is on now, and pinned
/// with no proposal it's found there too.
#[test]
fn a_counterexample_below_a_pin_is_proposed_and_pinned_on_its_line_now() {
    let dir = project("below-saved");
    let file = dir.join("src/test/java/calendar/CalendarTest.java");
    let moved = source(&dir).replace(
        "        .follows(",
        "        .example(4).via(\"proptastic: c00000001\")\n        .follows(",
    );
    std::fs::write(&file, &moved).unwrap();
    let proposed = proptastic(&dir, &["example", ID, "--propose", "--reason=r"], &[]);
    assert_eq!(proposed.status.code(), Some(0), "{}", stderr(&proposed));
    let yaml = proposals(&dir).unwrap();
    assert!(
        yaml.contains("    at: 'calendar/CalendarTest.java:30'\n"),
        "{yaml}"
    );
    assert!(yaml.contains("    code: 'forAll(integers().atLeast(1).atMost(3_000))'\n"));
    let pinned = proptastic(&dir, &["example", ID], &[]);
    assert_eq!(pinned.status.code(), Some(0), "{}", stderr(&pinned));
    assert!(source(&dir).contains(&format!("3_000))\n{PINNED}        .check(year")));
}

fn source_or_none(file: &Path) -> Option<String> {
    std::fs::read_to_string(file).ok()
}

#[test]
fn an_id_it_doesnt_know_or_that_isnt_proposed_is_said() {
    let dir = project("ids");
    let unknown = proptastic(&dir, &["example", "c00000000"], &[]);
    assert_eq!(unknown.status.code(), Some(2));
    assert_eq!(
        stderr(&unknown),
        "proptastic: no counterexample saved has the id c00000000. The ids waiting: c890c8808. \
         To see what's waiting:\n  proptastic example\n"
    );
    let saved = proptastic(&dir, &["example", ID, "--accept"], &[]);
    assert_eq!(saved.status.code(), Some(1));
    assert!(stderr(&saved).contains("c890c8808 isn't proposed: it's a counterexample saved"));
    let none = proptastic(&dir, &["example", "c00000000", "--accept"], &[]);
    assert!(stderr(&none).contains("isn't proposed, so there's nothing to accept"));
    std::fs::remove_dir_all(dir.join("build/proptastic/counterexamples")).unwrap();
    let empty = proptastic(
        &dir,
        &["example", "c00000000", "--propose", "--reason=r"],
        &[],
    );
    assert!(
        stderr(&empty).contains("No counterexample is saved now"),
        "{}",
        stderr(&empty)
    );
}

#[test]
fn a_counterexample_whose_event_is_gone_has_no_pin_line() {
    let dir = project("noevent");
    std::fs::remove_dir_all(dir.join("build/proptastic/events")).unwrap();
    let pinned = proptastic(&dir, &["example", ID], &[]);
    assert_eq!(pinned.status.code(), Some(1));
    assert!(
        stderr(&pinned).contains("has no pin line to insert"),
        "{}",
        stderr(&pinned)
    );
    let proposed = proptastic(&dir, &["example", ID, "--propose", "--reason=r"], &[]);
    assert_eq!(proposed.status.code(), Some(1));
    assert!(
        stderr(&proposed).contains("has no pin line to insert"),
        "{}",
        stderr(&proposed)
    );
    assert_eq!(proposals(&dir), None);
}

#[test]
fn a_proposal_whose_property_has_gone_is_refused_with_the_line_to_paste() {
    let dir = project("gone");
    proptastic(&dir, &["example", ID, "--propose", "--reason=r"], &[]);
    let yaml = proposals(&dir).unwrap();
    let gone = yaml.replace("novemberHas30Days()", "novemberHas31Days()");
    assert_ne!(gone, yaml);
    std::fs::write(dir.join(".proptastic/proposals.yaml"), gone).unwrap();
    let accepted = proptastic(&dir, &["example", ID, "--accept"], &[]);
    assert_eq!(accepted.status.code(), Some(1));
    assert!(
        stderr(&accepted).contains("which the manifests no longer have"),
        "{}",
        stderr(&accepted)
    );
}

#[test]
fn prune_drops_what_no_property_has_and_proposals_whose_line_changed() {
    let dir = project("prune");
    proptastic(&dir, &["example", ID, "--propose", "--reason=r"], &[]);
    let yaml = proposals(&dir).unwrap();
    let gone = yaml.replace("- id: c890c8808", "- id: c11111111").replace(
        "calendar.CalendarTest#novemberHas30Days()",
        "calendar.CalendarTest#gone()",
    );
    let moved = yaml
        .replace("- id: c890c8808", "- id: c22222222")
        .replace("CalendarTest.java:29", "CalendarTest.java:28");
    let both = format!("{yaml}{}{}", body(&gone), body(&moved));
    std::fs::write(dir.join(".proptastic/proposals.yaml"), both).unwrap();
    let orphan =
        dir.join("build/proptastic/counterexamples/calendar.CalendarTest_gone__-e1f448bb.txt");
    std::fs::write(&orphan, "id=c33333333\nseed=1\nchoices=0/1\n").unwrap();
    let pruned = proptastic(&dir, &["example", "--prune"], &[]);
    assert_eq!(pruned.status.code(), Some(0), "{}", stderr(&pruned));
    assert_eq!(
        stdout(&pruned),
        "pruned 1 counterexample whose property has gone, and 2 proposals whose property has \
         gone or whose line changed: c11111111 and c22222222. A prune has no undo: a run saves a \
         counterexample again when its property fails.\n"
    );
    assert!(!orphan.exists());
    assert!(proposals(&dir).unwrap().contains("- id: c890c8808"));
    let nothing = proptastic(&dir, &["example", "--prune"], &[]);
    assert!(stdout(&nothing).starts_with("pruned 0 counterexamples"));
}

/// A proposals file's proposals, without its header.
fn body(yaml: &str) -> String {
    yaml.lines()
        .skip_while(|line| !line.starts_with("  - id:"))
        .map(|line| format!("{line}\n"))
        .collect()
}
