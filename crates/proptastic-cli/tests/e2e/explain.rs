//! `proptastic explain` end to end, on what a real run of a Gradle build left: a calendar whose
//! leap-year rule follows a model, a property that classifies, and one that fails
//! (`tests/fixtures/calendar`). What it prints is held to `docs/explain.md`, captured from that
//! run: `PROPTASTIC_DOCS_WRITE=1` writes it again.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The stand-in for the build's wrapper: it writes the events a real run wrote, stamped now, and
/// records the words it was run with.
const WRAPPER: &str = r#"#!/bin/sh
case "$*" in *-I*) exit 1;; esac
printf '%s\n' "$@" > host-args.txt
printf '%s\n' "$PROPTASTIC_COMMANDS" > host-env.txt
if [ -n "$FAKE_RUN" ]; then
  mkdir -p build/proptastic/events
  cp "$FAKE_RUN"/events/* build/proptastic/events/
fi
exit 0
"#;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/calendar")
}

/// A Gradle build of its own, called `name`, with what the calendar's run left in it.
fn project(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("proptastic-explain-{}-{name}", std::process::id()));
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

/// The output `docs/explain.md` shows under `<!-- output: name -->`; with
/// `PROPTASTIC_DOCS_WRITE=1`, `now` is written there instead.
fn documented(name: &str, now: &str) {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/explain.md");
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
        "docs/explain.md's {name} isn't what proptastic explain prints now (just docs-output):\n{now}"
    );
    std::fs::write(&page, format!("{}{now}{}", &text[..start], &text[end..])).unwrap();
}

/// The corpus key of the property that follows the model.
const FOLLOWS: &str = "calendar.CalendarTest#followsTheLeapYearRule()";

/// Two entries kept for the property that follows the model, one found under its domains as they
/// are and one under others, so stale; and a proposal of the failing property's counterexample.
fn kept_and_proposed(dir: &Path) {
    use proptastic_files::choices::Choices;
    use proptastic_files::corpus;
    let kept = corpus::dir(&dir.join(corpus::DIR), FOLLOWS);
    std::fs::create_dir_all(&kept).unwrap();
    for (choices, domain) in [
        ("3/2999", corpus::fingerprint("integers[1,3000]")),
        ("0/99", "0123456789abcdef".to_string()),
    ] {
        let choices = Choices::parse(choices).unwrap();
        std::fs::write(
            kept.join(format!("{}.txt", corpus::hash(&choices))),
            format!(
                "proptastic.corpus/v1\nchoices={}\ndomain={domain}\ninput=year = 4\n",
                choices.text()
            ),
        )
        .unwrap();
    }
    std::fs::create_dir_all(dir.join(".proptastic")).unwrap();
    std::fs::write(
        dir.join(".proptastic/proposals.yaml"),
        "proposals:\n  - id: c890c8808\n    property: 'calendar.CalendarTest#novemberHas30Days()'\n    \
         at: 'calendar/CalendarTest.java:29'\n    code: 'forAll(integers().atLeast(1).atMost(3_000))'\n    \
         pin: '.example(1)'\n    counterexample: 'year = 1'\n    found: run\n    \
         when: '2026-12-03T07:01:51.147Z'\n    seed: '0x1cf4306b152e2fe5'\n    \
         reason: 'November has 30 days in every year'\n",
    )
    .unwrap();
}

#[test]
fn bare_it_lists_every_property_and_how_its_last_run_went() {
    let dir = project("list");
    let listed = proptastic(&dir, &["explain"], &[]);
    assert_eq!(listed.status.code(), Some(0), "{}", stderr(&listed));
    documented("list", &stdout(&listed));
}

#[test]
fn a_pass_says_how_sure_it_is_in_full_and_what_the_model_said() {
    let dir = project("pass");
    kept_and_proposed(&dir);
    let card = proptastic(&dir, &["explain", "followsTheLeapYearRule"], &[]);
    assert_eq!(card.status.code(), Some(0), "{}", stderr(&card));
    documented("pass", &stdout(&card));
    let colored = proptastic(
        &dir,
        &["explain", "followsTheLeapYearRule", "--color=always"],
        &[],
    );
    let plain = stdout(&colored).replace("\x1b[0m", "");
    assert!(stdout(&colored).contains("\x1b[2mhow sure:\x1b[0m"));
    assert!(
        plain.contains("\x1b[2m    the bound:") || stdout(&colored).contains("\x1b[2mthe bound:")
    );
}

#[test]
fn an_outcome_says_where_it_sits_its_share_and_its_smallest_input() {
    let dir = project("outcome");
    let card = proptastic(&dir, &["explain", "followsTheLeapYearRule", "leap"], &[]);
    assert_eq!(card.status.code(), Some(0), "{}", stderr(&card));
    documented("outcome", &stdout(&card));
    let mistyped = proptastic(&dir, &["explain", "followsTheLeapYearRule", "lep"], &[]);
    assert_eq!(mistyped.status.code(), Some(2));
    assert_eq!(
        stderr(&mistyped),
        "proptastic: CalendarTest#followsTheLeapYearRule's model has no outcome lep. There's one \
         called leap.\n  proptastic explain followsTheLeapYearRule leap\n"
    );
    let far = proptastic(
        &dir,
        &["explain", "followsTheLeapYearRule", "sometimes"],
        &[],
    );
    assert!(
        stderr(&far).contains("Its outcomes: leap and common."),
        "{}",
        stderr(&far)
    );
    let no_model = proptastic(
        &dir,
        &["explain", "everyMonthHasAtLeast28Days", "leap"],
        &[],
    );
    assert_eq!(no_model.status.code(), Some(2));
    assert!(stderr(&no_model).contains("follows no model, so it has no outcomes"));
    let failed = proptastic(&dir, &["explain", "novemberHas30Days", "leap"], &[]);
    assert!(
        stderr(&failed).contains("last run didn't pass"),
        "{}",
        stderr(&failed)
    );
}

#[test]
fn a_failure_says_its_counterexample_and_what_to_run_to_keep_it() {
    let dir = project("failure");
    kept_and_proposed(&dir);
    let card = proptastic(&dir, &["explain", "novemberHas30Days"], &[]);
    assert_eq!(card.status.code(), Some(0), "{}", stderr(&card));
    documented("failure", &stdout(&card));
}

/// The captured failure was its saved counterexample's, replayed before any try. A new one says
/// its tries.
#[test]
fn a_new_failure_says_how_many_tries_found_it() {
    let dir = project("found");
    let name = "calendar.CalendarTest_novemberHas30Days__-873013e2.json";
    let written = dir.join("build/proptastic/events").join(name);
    let replayed = std::fs::read_to_string(&written).unwrap();
    assert!(replayed.contains(r#""tries":0,"#), "{replayed}");
    for (tries, said) in [("1", "after 1 try"), ("1234", "after 1,234 tries")] {
        let found = replayed.replace(r#""tries":0,"#, &format!(r#""tries":{tries},"#));
        std::fs::write(&written, found).unwrap();
        let card = stdout(&proptastic(&dir, &["explain", "novemberHas30Days"], &[]));
        let run = format!(
            "last run: failed · counterexample c890c8808 · {said} · seed 0x1cf4306b152e2fe5\n"
        );
        assert!(card.contains(&run), "{card}");
    }
}

#[test]
fn a_failure_with_no_counterexample_says_its_message() {
    let dir = project("ended");
    let name = "calendar.CalendarTest_everyMonthHasAtLeast28Days__-54d4a378.json";
    let fixture = "../proptastic-files/tests/fixtures/events/failed-a-health-check.json";
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture);
    std::fs::copy(fixture, dir.join("build/proptastic/events").join(name)).unwrap();
    let card = stdout(&proptastic(
        &dir,
        &["explain", "everyMonthHasAtLeast28Days"],
        &[],
    ));
    for said in [
        "✗ FAILED",
        "last run: failed with no counterexample · after 9 tries · seed 0x5eed\n",
        "started: 2026-12-03T03:56:14.945Z\n",
        "it said: evens failed a health check (seed 0x5eed)\n",
        "rerun: PROPTASTIC_SEED=0x5eed ./gradlew test --tests 'SortTest.evens'\n",
    ] {
        assert!(card.contains(said), "{said}\n{card}");
    }
    // The message has the line, so it isn't a fact of its own too.
    assert_eq!(card.matches("PROPTASTIC_SEED").count(), 1, "{card}");
    let written = dir.join("build/proptastic/events").join(name);
    let event = std::fs::read_to_string(&written).unwrap();
    let (before, _) = event.split_once(r#""rendered":"#).unwrap();
    let gave_up = format!(r#"{before}"rendered":"evens gave up"}}"#);
    std::fs::write(&written, gave_up).unwrap();
    let args = ["explain", "everyMonthHasAtLeast28Days"];
    let gave_up = stdout(&proptastic(&dir, &args, &[]));
    assert!(gave_up.contains("it said: evens gave up\n"), "{gave_up}");
    let rerun = "rerun: PROPTASTIC_SEED=0x5eed ./gradlew test --tests 'SortTest.evens'\n";
    assert!(gave_up.contains(rerun), "{gave_up}");
    let line = r#""rerun":"PROPTASTIC_SEED=0x5eed ./gradlew test --tests 'SortTest.evens'","#;
    let no_line = std::fs::read_to_string(&written).unwrap().replace(line, "");
    std::fs::write(&written, no_line).unwrap();
    let no_line = stdout(&proptastic(&dir, &args, &[]));
    assert!(no_line.contains("it said: evens gave up\n"), "{no_line}");
    assert!(!no_line.contains("rerun:"), "{no_line}");
    let failing = "calendar.CalendarTest_novemberHas30Days__-873013e2.json";
    std::fs::remove_file(dir.join("build/proptastic/events").join(failing)).unwrap();
    let all = stdout(&proptastic(&dir, &["explain"], &[]));
    let line = all.lines().find(|line| line.contains("november")).unwrap();
    assert!(line.starts_with(" ○ "), "{line}");
    assert!(line.contains("no last run"), "{line}");
    let line = all
        .lines()
        .find(|line| line.contains("everyMonthHas"))
        .unwrap();
    assert!(line.starts_with(" ✗ "), "{line}");
    assert!(
        line.contains("  failed with no counterexample · "),
        "{line}"
    );
}

#[test]
fn a_property_with_no_last_run_runs_once_alone() {
    let dir = project("unrun");
    let event = dir.join(
        "build/proptastic/events/calendar.CalendarTest_everyMonthHasAtLeast28Days__-54d4a378.json",
    );
    std::fs::remove_file(&event).unwrap();
    let fake = fixture().join("files");
    let card = proptastic(
        &dir,
        &["explain", "everyMonthHasAtLeast28Days"],
        &[("FAKE_RUN", fake.to_str().unwrap())],
    );
    assert_eq!(card.status.code(), Some(0), "{}", stderr(&card));
    assert!(
        stderr(&card).starts_with(
            "proptastic: there's no last run of CalendarTest#everyMonthHasAtLeast28Days, so it \
             runs once: ./gradlew test --rerun --tests calendar.CalendarTest.everyMonthHasAtLeast28Days"
        ),
        "{}",
        stderr(&card)
    );
    assert!(
        stdout(&card).contains("cases: february 16 (16%)"),
        "{}",
        stdout(&card)
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("host-env.txt")).unwrap(),
        "proptastic\n"
    );
    std::fs::remove_file(&event).unwrap();
    let still = proptastic(&dir, &["explain", "everyMonthHasAtLeast28Days"], &[]);
    assert_eq!(still.status.code(), Some(0));
    assert!(stdout(&still).contains("NOT RUN"), "{}", stdout(&still));
    assert!(stdout(&still).contains("last run: none"));
}

#[test]
fn a_tool_reads_each_property_as_a_line_of_json() {
    let dir = project("jsonl");
    kept_and_proposed(&dir);
    let lines = proptastic(
        &dir,
        &[
            "explain",
            "--at=src/test/java/calendar/CalendarTest.java:13",
            "--format=jsonl",
        ],
        &[],
    );
    assert_eq!(lines.status.code(), Some(0), "{}", stderr(&lines));
    let read: serde_json::Value = serde_json::from_str(stdout(&lines).trim_end()).unwrap();
    assert_eq!(read["id"], FOLLOWS);
    assert_eq!(read["source"], "src/test/java/calendar/CalendarTest.java");
    assert_eq!(read["event"]["outcomes"][0]["smallest"], "4");
    assert_eq!(
        read["corpus"],
        serde_json::json!({ "entries": 2, "stale": 1 })
    );
    let all = proptastic(&dir, &["explain", "--format=jsonl"], &[]);
    assert_eq!(stdout(&all).lines().count(), 3);
    let failing: serde_json::Value =
        serde_json::from_str(stdout(&all).lines().nth(2).unwrap()).unwrap();
    assert_eq!(failing["counterexample"]["id"], "c890c8808");
    assert_eq!(failing["proposals"], serde_json::json!(["c890c8808"]));
    let named = dir.display().to_string();
    let elsewhere = proptastic(
        dir.parent().unwrap(),
        &["explain", FOLLOWS, &named, "--format=jsonl"],
        &[],
    );
    let read: serde_json::Value = serde_json::from_str(stdout(&elsewhere).trim_end()).unwrap();
    assert_eq!(read["source"], "src/test/java/calendar/CalendarTest.java");
    assert_eq!(read["corpus"]["entries"], 2);
}

/// The manifest's property that follows the model, given the name its framework shows, as a
/// JUnit `@DisplayName` gives one (decision 180).
fn display_named(dir: &Path) {
    let manifest = dir.join("build/proptastic/properties.json");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let named = text.replace(
        r#""line":13},"task":"test"}"#,
        r#""line":13},"task":"test","displayName":"follows the \"leap\" rule"}"#,
    );
    assert_ne!(named, text);
    std::fs::write(manifest, named).unwrap();
}

#[test]
fn a_display_name_is_shown_after_the_name_and_names_the_property() {
    let dir = project("display");
    display_named(&dir);
    let shown = r#"CalendarTest#followsTheLeapYearRule ("follows the \"leap\" rule")"#;
    let listed = proptastic(&dir, &["explain"], &[]);
    assert_eq!(listed.status.code(), Some(0), "{}", stderr(&listed));
    assert!(stdout(&listed).contains(shown), "{}", stdout(&listed));
    let card = proptastic(&dir, &["explain", r#"follows the "leap" rule"#], &[]);
    assert_eq!(card.status.code(), Some(0), "{}", stderr(&card));
    assert!(
        stdout(&card).lines().next().unwrap().ends_with(shown),
        "{}",
        stdout(&card)
    );
    let lines = proptastic(
        &dir,
        &[
            "explain",
            "CalendarTest#followsTheLeapYearRule",
            "--format=jsonl",
        ],
        &[],
    );
    let read: serde_json::Value = serde_json::from_str(stdout(&lines).trim_end()).unwrap();
    assert_eq!(read["id"], FOLLOWS);
    assert_eq!(read["name"], "CalendarTest#followsTheLeapYearRule");
    assert_eq!(read["displayName"], r#"follows the "leap" rule"#);
    let all = proptastic(&dir, &["explain", "--format=jsonl"], &[]);
    let first: serde_json::Value =
        serde_json::from_str(stdout(&all).lines().next().unwrap()).unwrap();
    assert_eq!(first["displayName"], serde_json::Value::Null);
}

#[test]
fn host_maven_beside_a_gradle_build_reads_what_maven_wrote() {
    let dir = project("hosts");
    std::fs::write(dir.join("pom.xml"), "<project/>\n").unwrap();
    let wrapper = dir.join("mvnw");
    std::fs::write(&wrapper, WRAPPER).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::create_dir_all(dir.join("target")).unwrap();
    std::fs::rename(dir.join("build/proptastic"), dir.join("target/proptastic")).unwrap();
    let none = "proptastic knows no property here yet";
    let on_gradle = proptastic(&dir, &["explain"], &[]);
    assert!(
        stdout(&on_gradle).starts_with(none),
        "{}",
        stdout(&on_gradle)
    );
    let on_maven = proptastic(&dir, &["explain", "--host=maven"], &[]);
    assert_eq!(on_maven.status.code(), Some(0), "{}", stderr(&on_maven));
    assert!(!stdout(&on_maven).contains(none), "{}", stdout(&on_maven));
    let corpus = proptastic(&dir, &["corpus", "--host=maven"], &[]);
    assert_eq!(corpus.status.code(), Some(0), "{}", stderr(&corpus));
    let wrong = proptastic(&dir, &["explain", "--host=cargo"], &[]);
    assert_eq!(wrong.status.code(), Some(2));
    assert!(
        stderr(&wrong).contains("--host=cargo looks for a Cargo.toml"),
        "{}",
        stderr(&wrong)
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_project_with_no_run_yet_says_to_run_one() {
    let dir = project("empty");
    std::fs::remove_dir_all(dir.join("build/proptastic")).unwrap();
    let listed = proptastic(&dir, &["explain"], &[]);
    assert_eq!(listed.status.code(), Some(0));
    assert_eq!(
        stdout(&listed),
        "proptastic knows no property here yet: a first run registers them.\n\n Next: proptastic \
         run\n"
    );
    let named = proptastic(&dir, &["explain", "sorts"], &[]);
    assert_eq!(named.status.code(), Some(2));
    assert!(
        stderr(&named).contains("there's no property sorts yet"),
        "{}",
        stderr(&named)
    );
}

#[test]
fn a_property_it_doesnt_know_is_said_with_the_close_name() {
    let dir = project("unknown");
    let mistyped = proptastic(&dir, &["explain", "followsTheLeapYearRul"], &[]);
    assert_eq!(mistyped.status.code(), Some(2));
    assert!(stderr(&mistyped).contains("There's one called followsTheLeapYearRule."));
    let elsewhere = proptastic(
        &dir.join("src"),
        &["explain", "..", "--format=concise"],
        &[],
    );
    assert_eq!(elsewhere.status.code(), Some(0), "{}", stderr(&elsewhere));
    assert!(
        stdout(&elsewhere)
            .ends_with(" Next: proptastic explain 'CalendarTest#everyMonthHasAtLeast28Days' ..\n"),
        "{}",
        stdout(&elsewhere)
    );
}

/// What a run before `followsTheLeapYearRule` was renamed from `leapYearsFollowTheRule`, at the
/// same line, left: the old name's manifest line, and its pass, started `started`.
fn renamed_from(dir: &Path, started: &str) {
    use proptastic_files::events;
    let files = dir.join("build/proptastic");
    let manifest = files.join("properties.json");
    let lines = std::fs::read_to_string(&manifest).unwrap();
    let now = lines
        .lines()
        .find(|line| line.contains("#followsTheLeapYearRule()\""))
        .unwrap();
    let old = now.replace("followsTheLeapYearRule", "leapYearsFollowTheRule");
    std::fs::write(&manifest, lines.replace(now, &format!("{now}\n{old}"))).unwrap();
    let event = events::file(&files, "calendar.CalendarTest#followsTheLeapYearRule()");
    let passed = std::fs::read_to_string(event)
        .unwrap()
        .replace("followsTheLeapYearRule", "leapYearsFollowTheRule")
        .replace("2026-12-03T07:02:19.397Z", started);
    let old_event = events::file(&files, "calendar.CalendarTest#leapYearsFollowTheRule()");
    std::fs::write(old_event, passed).unwrap();
}

#[test]
fn a_property_renamed_since_its_last_run_is_said_not_to_have_run() {
    let dir = project("renamed");
    renamed_from(&dir, "2026-12-01T09:00:00.000Z");
    let listed = stdout(&proptastic(&dir, &["explain"], &[]));
    assert!(
        listed.contains(
            " CalendarTest#leapYearsFollowTheRule      didn't run: \
             CalendarTest#followsTheLeapYearRule is at its line now · calendar/CalendarTest.java:13\n"
        ),
        "{listed}"
    );
    let card = proptastic(&dir, &["explain", "leapYearsFollowTheRule"], &[]);
    assert_eq!(card.status.code(), Some(0), "{}", stderr(&card));
    let card = stdout(&card);
    assert!(card.contains("NOT RUN"), "{card}");
    assert!(
        card.contains(
            "last run: none since CalendarTest#followsTheLeapYearRule took its line, and this \
             test is named nowhere in its file\n"
        ),
        "{card}"
    );
    assert!(
        card.contains("its last event, from 2026-12-01T09:00:00.000Z, is from before\n"),
        "{card}"
    );
    assert!(
        card.contains(" Next: proptastic explain 'CalendarTest#followsTheLeapYearRule'\n"),
        "{card}"
    );
    assert!(!dir.join("host-args.txt").exists());
    let args = ["explain", "leapYearsFollowTheRule", "--format=jsonl"];
    let line = stdout(&proptastic(&dir, &args, &[]));
    let read: serde_json::Value = serde_json::from_str(line.trim_end()).unwrap();
    assert_eq!(read["event"], serde_json::Value::Null);
    assert_eq!(read["replacedBy"], "CalendarTest#followsTheLeapYearRule");
}

/// Each line is what the contract's schema describes, and has no field the schema doesn't name.
#[test]
fn each_line_of_json_is_the_contract_s_schema() {
    let dir = project("schema");
    kept_and_proposed(&dir);
    renamed_from(&dir, "2026-12-01T09:00:00.000Z");
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../proptastic-files/tests/schema/explain-v1.json"
    ))
    .unwrap();
    let described = jsonschema::validator_for(&schema).unwrap();
    let fields = |object: &serde_json::Value| -> Vec<String> {
        let mut names: Vec<_> = object.as_object().unwrap().keys().cloned().collect();
        names.sort();
        names
    };
    let lines = stdout(&proptastic(&dir, &["explain", "--format=jsonl"], &[]));
    assert_eq!(lines.lines().count(), 4);
    for line in lines.lines() {
        let read: serde_json::Value = serde_json::from_str(line).unwrap();
        let wrong: Vec<String> = described
            .iter_errors(&read)
            .map(|e| e.to_string())
            .collect();
        assert!(wrong.is_empty(), "{line}: {wrong:#?}");
        assert_eq!(fields(&read), fields(&schema["properties"]));
    }
}

#[test]
fn a_property_that_ran_after_the_one_at_its_line_keeps_its_last_run() {
    let dir = project("renamed-back");
    renamed_from(&dir, "2026-12-04T09:00:00.000Z");
    let listed = stdout(&proptastic(&dir, &["explain"], &[]));
    assert!(
        listed.contains(" CalendarTest#leapYearsFollowTheRule      passed 100 tries"),
        "{listed}"
    );
}
