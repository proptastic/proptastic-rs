//! `proptastic fuzz` end to end, on what a real coverage-guided search of a Gradle build left: a
//! header reader that divides by a count of blocks only the magic bytes `CA FE BA BE` reach,
//! proptastic's `codec.HeaderReader` (`tests/fixtures/magic`), and each line its worker said. The
//! build's wrapper is a stand-in that says the tests' JVM and class
//! path, and runs host rounds by writing the events a real run wrote; the JVM is a stand-in worker
//! that speaks protocol 1 as `FAKE_WORKER` says. What `fuzz` prints is held to `docs/fuzz.md`:
//! `PROPTASTIC_DOCS_WRITE=1` writes it again.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The build's wrapper: the runtime query, else a round.
const WRAPPER: &str = r#"#!/bin/sh
case "$*" in
  *proptasticRuntime*)
    # FAKE_VANISH: the build's wrapper is gone once it's said the runtime, so no round can start.
    [ -n "$FAKE_VANISH" ] && mv "$0" "$0.gone"
    printf 'proptastic-runtime\ttest\t%s\t%s\n' "$PWD/jdk/bin/java" "$PWD/build/classes:$PWD/m2/proptastic-${FAKE_VERSION:-0.1.0}.jar"
    exit 0;;
  *-I*) exit 1;;
esac
printf '%s\n' "$@" > host-args.txt
printf '%s %s %s %s\n' "$PROPTASTIC_TRIES" "$PROPTASTIC_CORPUS_RECORD" "${PROPTASTIC_BUDGET%ms}" "$PROPTASTIC_SEED" >> host-env.txt
if [ -n "$FAKE_RUN" ]; then
  mkdir -p build/proptastic/events
  for event in "$FAKE_RUN"/*.json; do
    sed 's/"started":"[^"]*"/"started":"2999-01-01T00:00:00.000Z"/' "$event" \
      > "build/proptastic/events/$(basename "$event")"
  done
fi
sleep "${FAKE_SLEEP:-0}"
exit "${FAKE_EXIT:-0}"
"#;

/// The worker: protocol 1, as `FAKE_WORKER` says it goes.
const WORKER: &str = r#"#!/bin/sh
printf '%s\n' "$@" > worker-args.txt
for arg in "$@"; do case $arg in --dir=*) dir=${arg#--dir=};; esac; done
case "$FAKE_WORKER" in
  notready) printf 'NOT-READY\tthe agent adds no coverage: put ;coverage after its packages\n'; exit 0;;
  silent) exit 0;;
esac
printf 'READY\t0.1.0\t1\t25\tpoints,coverage%s\n' "${FAKE_TRIES:+$(printf '\t')tries}"
while IFS="$(printf '\t')" read -r command id test seed millis tries; do
  case "$command" in
    FUZZ)
      printf '%s %s %s\n' "$id" "$test" "$millis" >> fuzzed.txt
      printf '%s %s\n' "$seed" "${tries:--}" >> seeds.txt
      printf '%s\n' "${PROPTASTIC_CORPUS_RECORD:-unset}" >> recorded.txt
      printf 'STARTED\t%s\t0\n' "$id"
      # FAKE_SHORT: how the search of the short header goes, where it isn't as the other's does
      went=$FAKE_WORKER
      case "$test" in *aShortHeaderIsNone) went=${FAKE_SHORT:-$FAKE_WORKER};; esac
      # what a real worker said: a search that ends inside a second says no PROGRESS
      case "$went:$test" in
        found:*) ;;
        stop:*) printf 'PROGRESS\t25087\t25087\t1\t3\t3\t43\n';;
        *aShortHeaderIsNone) printf 'PROGRESS\t22447\t22447\t2\t5\t5\t37\n';;
        *) printf 'PROGRESS\t17263\t17263\t6\t20\t11\t43\n';;
      esac
      case "$went" in
        found)
          mkdir -p "$dir/events" "$dir/counterexamples"
          for event in "$FAKE_FILES"/events/*.json; do
            sed 's/"started":"[^"]*"/"started":"2999-01-01T00:00:00.000Z"/' "$event" \
              > "$dir/events/$(basename "$event")"
          done
          cp "$FAKE_FILES"/counterexamples/* "$dir/counterexamples/"
          case "$test" in
            *aShortHeaderIsNone) printf 'FOUND\tcb01dface\t271\n';;
            *) printf 'FOUND\tc657fb13a\t3112\n';;
          esac;;
        hang) mkdir -p "$dir/fuzz"; echo "202/255 254/255" > "$dir/fuzz/hang-1a2b3c4d"; exit 3;;
        crash) mkdir -p "$dir/fuzz"; echo "1/255" > "$dir/fuzz/crash-9f8e7d6c"; exit 1;;
        before) printf 'ERROR\t%s failed before its search: / by zero\n' "$test";;
        notprop) printf 'NOT-A-PROPERTY\t%s\n' "$test";;
        unstarted) printf 'UNSTARTED\tno test %s\n' "$test";;
        broken) printf 'ERROR\tthe search broke: java.lang.OutOfMemoryError\n';;
        stop) ;;
        *) case "$test" in
             *aShortHeaderIsNone) printf 'SEARCHED\t53318\t53318\t2\t5\t37\n';;
             *) printf 'SEARCHED\t30327\t30327\t6\t11\t43\n';;
           esac;;
      esac;;
    STOP) echo STOP >> stops.txt; printf 'SEARCHED\t30123\t30123\t1\t3\t43\n';;
    HALT) exit 0;;
  esac
done
"#;

/// curl, which fetches the worker's jars: no network, or a jar that isn't the one pinned, as
/// `FAKE_CURL` says; either way the URL it was asked for is in `curl-args.txt`.
const CURL: &str = r#"#!/bin/sh
printf '%s\n' "$@" >> curl-args.txt
while [ $# -gt 0 ]; do
  case $1 in --output) output=$2; shift;; esac
  shift
done
case "$FAKE_CURL" in
  offline) echo 'curl: (6) Could not resolve host: repo1.maven.org' >&2; exit 6;;
  *) echo 'not the agent' > "$output";;
esac
"#;

const ANY: &str = "codec.HeaderTest#anyBytesReadAsAHeaderOrNone()";
const SHORT: &str = "codec.HeaderTest#aShortHeaderIsNone()";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/magic")
}

fn executable(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A Gradle build of its own, called `name`, its properties registered, on a JDK of `jdk`, with
/// the worker's jars in its own home's Maven repository.
fn project(name: &str, jdk: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-fuzz-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("build/proptastic")).unwrap();
    std::fs::write(
        dir.join("settings.gradle.kts"),
        "rootProject.name = \"magic\"\n",
    )
    .unwrap();
    executable(&dir.join("gradlew"), WRAPPER);
    executable(&dir.join("jdk/bin/java"), WORKER);
    std::fs::write(dir.join("jdk/release"), format!("JAVA_VERSION=\"{jdk}\"\n")).unwrap();
    std::fs::copy(
        fixture().join("files/properties.json"),
        dir.join("build/proptastic/properties.json"),
    )
    .unwrap();
    for artifact in ["proptastic-agent", "proptastic-fuzz"] {
        let jar = dir.join(format!(
            "home/.m2/repository/io/proptastic/{artifact}/0.1.0/{artifact}-0.1.0.jar"
        ));
        std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
        std::fs::write(jar, "").unwrap();
    }
    std::fs::canonicalize(dir).unwrap()
}

/// `proptastic` with `args` in `dir`, its home the build's own, with `env`.
fn proptastic(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args).current_dir(dir);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROPTASTIC_")) {
        command.env_remove(name);
    }
    for name in [
        "NO_COLOR",
        "FORCE_COLOR",
        "CI",
        "TERM",
        "JAVA_HOME",
        "XDG_CACHE_HOME",
    ] {
        command.env_remove(name);
    }
    let files = fixture().join("files");
    command
        .env("HOME", dir.join("home"))
        .env("FAKE_FILES", files)
        .envs(env.iter().copied());
    command.output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// `text` with how long it searched as `1.0s`, which a real run can't hold still.
fn steady(text: &str) -> String {
    searched(text, "1.0s")
}

/// `text` with how long it searched as `time`.
fn searched(text: &str, time: &str) -> String {
    let re = regex::Regex::new(r"searched [0-9.]+[smh][0-9ms]*").unwrap();
    re.replace_all(text, format!("searched {time}"))
        .into_owned()
}

/// The output `docs/fuzz.md` shows under `<!-- output: name -->`; with `PROPTASTIC_DOCS_WRITE=1`,
/// `now` is written there instead. A search that ended early shows `1.0s`, as [`steady`] has it.
fn documented(name: &str, now: &str) {
    documented_after(name, "1.0s", now);
}

/// [`documented`], for a search that took all of `time`, the `--for` the page's command gives.
fn documented_after(name: &str, time: &str, now: &str) {
    let now = searched(now, time);
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/fuzz.md");
    let text = std::fs::read_to_string(&page).unwrap();
    let marker = format!("<!-- output: {name} -->\n```text\n");
    let start = text.find(&marker).unwrap_or_else(|| panic!("no {marker}")) + marker.len();
    let end = start + text[start..].find("```\n").unwrap();
    if text[start..end] == now {
        return;
    }
    let writing = std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some_and(|value| value == "1");
    assert!(
        writing,
        "docs/fuzz.md's {name} isn't what proptastic fuzz prints now (just docs-output):\n{now}"
    );
    std::fs::write(&page, format!("{}{now}{}", &text[..start], &text[end..])).unwrap();
}

fn lines(file: PathBuf) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

#[test]
fn a_guided_search_finds_the_magic_bytes_and_says_what_to_run() {
    let dir = project("found", "25.0.2");
    let found = proptastic(
        &dir,
        &[
            "fuzz",
            "--seed=0x5eed",
            "--for=20s",
            "--only=anyBytesReadAsAHeaderOrNone",
        ],
        &[("FAKE_WORKER", "found")],
    );
    assert_eq!(found.status.code(), Some(1), "{}", stderr(&found));
    documented("found", &stdout(&found));
    assert_eq!(
        stderr(&found),
        "fuzz: coverage-guided, counting branches in codec/: 1 worker, proptastic-fuzz 0.1.0 on \
         JDK 25 · seed 0x5eed\nfuzz: searching 1 of 2 properties, for 20s\n"
    );
    // Its one search's seed is the first of worker 0's stream, and a worker that doesn't say it
    // takes the tries isn't sent them.
    assert_eq!(lines(dir.join("seeds.txt")), "0x1282c5cd2debcee8 -\n");
    let args = lines(dir.join("worker-args.txt"));
    assert!(args.starts_with("-javaagent:"), "{args}");
    assert!(args.contains("proptastic-agent-0.1.0.jar=codec/;points,coverage\n-cp\n"));
    assert!(args.contains("proptastic-fuzz-0.1.0.jar\nio.proptastic.fuzz.Worker\n--dir="));
    assert_eq!(
        lines(dir.join("fuzzed.txt")),
        format!("{ANY} codec.HeaderTest#anyBytesReadAsAHeaderOrNone 20000\n")
    );
    let report: serde_json::Value =
        serde_json::from_str(&lines(dir.join("build/proptastic/report/report.json"))).unwrap();
    assert_eq!(report["command"], "fuzz");
    assert_eq!(report["fuzz"]["guided"], true);
    assert_eq!(report["fuzz"]["tries"], 3_112);
    assert_eq!(report["fuzz"]["seed"], "0x5eed");
    // it found the bytes inside its first second, before the worker said any PROGRESS
    assert_eq!(report["fuzz"]["branchesReached"], 0);
    assert_eq!(report["properties"][0]["verdict"], "failed");
}

#[test]
fn a_guided_search_that_finds_nothing_counts_branches_never_a_pass() {
    let dir = project("nothing", "25");
    let nothing = proptastic(
        &dir,
        &["fuzz", "--seed=0x5eed", "--for=4s", "--report=none"],
        &[("FAKE_WORKER", "searched")],
    );
    assert_eq!(nothing.status.code(), Some(0), "{}", stderr(&nothing));
    documented_after("nothing", "4.0s", &stdout(&nothing));
    assert_eq!(
        lines(dir.join("fuzzed.txt")),
        format!(
            "{SHORT} codec.HeaderTest#aShortHeaderIsNone 2000\n{ANY} \
             codec.HeaderTest#anyBytesReadAsAHeaderOrNone 2000\n"
        )
    );
    assert_eq!(
        lines(dir.join("seeds.txt")),
        "0x1282c5cd2debcee8 -\n0xbed30645e847c38c -\n"
    );
    // Under --tries alone, a worker that doesn't take the tries is given protocol 1's longest.
    std::fs::remove_file(dir.join("fuzzed.txt")).unwrap();
    let counted = proptastic(
        &dir,
        &["fuzz", "--tries=100000", "--report=none"],
        &[("FAKE_WORKER", "searched")],
    );
    assert_eq!(counted.status.code(), Some(0), "{}", stderr(&counted));
    assert_eq!(
        lines(dir.join("fuzzed.txt")),
        format!(
            "{SHORT} codec.HeaderTest#aShortHeaderIsNone 4294967295\n{ANY} \
             codec.HeaderTest#anyBytesReadAsAHeaderOrNone 4294967295\n"
        )
    );
    let two = proptastic(
        &dir,
        &[
            "fuzz",
            "--for=2s",
            "--workers=2",
            "--cover=codec,codec.io",
            "--report=none",
        ],
        &[("FAKE_WORKER", "searched")],
    );
    assert!(
        stdout(&two).contains("83,645 tries · 11 of 43 branches in codec, codec/io"),
        "{}",
        stdout(&two)
    );
    assert!(stderr(&two).contains("2 workers"));
}

#[test]
fn tries_stop_a_search_early() {
    let dir = project("tries", "25");
    let stopped = proptastic(
        &dir,
        &[
            "fuzz",
            "--for=2s",
            "--tries=50",
            "--seed=0x5eed",
            "--only=aShortHeaderIsNone",
            "--report=none",
        ],
        &[("FAKE_WORKER", "stop")],
    );
    assert_eq!(stopped.status.code(), Some(0), "{}", stderr(&stopped));
    assert!(
        steady(&stdout(&stopped)).ends_with(
            "searched 1.0s · 30,123 tries · 3 of 43 branches in codec · seed 0x5eed · nothing \
             found\n"
        ),
        "{}",
        stdout(&stopped)
    );
}

#[test]
fn without_a_worker_it_runs_host_rounds_and_says_why() {
    let dir = project("rounds", "17.0.9");
    let events = dir.join("passed");
    std::fs::create_dir_all(&events).unwrap();
    std::fs::copy(
        fixture().join("files/events/codec.HeaderTest_aShortHeaderIsNone__-57cc2e7b.json"),
        events.join("codec.HeaderTest_aShortHeaderIsNone__-57cc2e7b.json"),
    )
    .unwrap();
    let rounds = proptastic(
        &dir,
        &[
            "fuzz",
            "--seed=0x5eed",
            "--for=1500ms",
            "--only=aShortHeaderIsNone",
        ],
        &[("FAKE_RUN", events.to_str().unwrap()), ("FAKE_SLEEP", "1")],
    );
    assert_eq!(rounds.status.code(), Some(0), "{}", stderr(&rounds));
    documented_after("rounds", "20.0s", &stdout(&rounds));
    assert_eq!(
        stderr(&rounds),
        "fuzz: host rounds, not coverage-guided: the test JDK is 17, and the agent needs 24 · \
         seed 0x5eed\nfuzz: searching 1 of 2 properties, up to 1.5s\n"
    );
    // One round, its seed the first of worker 0's stream.
    let round = lines(dir.join("host-env.txt"));
    assert!(round.starts_with("1000000000 true "), "{round}");
    assert!(round.ends_with(" 0x1282c5cd2debcee8\n"), "{round}");
    assert!(
        lines(dir.join("host-args.txt")).contains("--tests\ncodec.HeaderTest.aShortHeaderIsNone")
    );
    without_a_worker_tries_alone_run_one_untimed_round(&dir, &events);
    std::fs::write(dir.join("jdk/release"), "JAVA_VERSION=\"25\"\n").unwrap();
    let not_ready = proptastic(
        &dir,
        &["fuzz", "--for=1s", "--only=aShortHeaderIsNone"],
        &[
            ("FAKE_RUN", events.to_str().unwrap()),
            ("FAKE_WORKER", "notready"),
        ],
    );
    assert!(
        stderr(&not_ready).contains("host rounds, not coverage-guided: the agent adds no coverage"),
        "{}",
        stderr(&not_ready)
    );
    std::fs::remove_dir_all(dir.join("home/.m2")).unwrap();
    let no_jar = proptastic(
        &dir,
        &["fuzz", "--for=1s", "--only=aShortHeaderIsNone"],
        &[("FAKE_RUN", events.to_str().unwrap())],
    );
    assert!(
        stderr(&no_jar).contains("proptastic-agent 0.1.0 isn't in"),
        "{}",
        stderr(&no_jar)
    );
}

/// Under `--tries` alone, rounds of the build are one round of that many tries, untimed.
fn without_a_worker_tries_alone_run_one_untimed_round(dir: &Path, events: &Path) {
    std::fs::remove_file(dir.join("host-env.txt")).unwrap();
    let counted = proptastic(
        dir,
        &[
            "fuzz",
            "--seed=0x5eed",
            "--tries=50",
            "--only=aShortHeaderIsNone",
        ],
        &[("FAKE_RUN", events.to_str().unwrap())],
    );
    assert_eq!(counted.status.code(), Some(0), "{}", stderr(&counted));
    assert_eq!(
        lines(dir.join("host-env.txt")),
        "50 true  0x1282c5cd2debcee8\n"
    );
}

/// fuzz of a project on proptastic 1.0.0 and JDK 25, called `name`, with its jars not
/// installed, so fetched from Maven Central by a stand-in curl that does as `curl` says; and the
/// project's directory.
fn unfetched(name: &str, curl: &str) -> (Output, PathBuf) {
    let dir = project(name, "25");
    let events = dir.join("passed");
    std::fs::create_dir_all(&events).unwrap();
    std::fs::copy(
        fixture().join("files/events/codec.HeaderTest_aShortHeaderIsNone__-57cc2e7b.json"),
        events.join("codec.HeaderTest_aShortHeaderIsNone__-57cc2e7b.json"),
    )
    .unwrap();
    executable(&dir.join("bin/curl"), CURL);
    let path = format!(
        "{}:{}",
        dir.join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    let fuzz = proptastic(
        &dir,
        &[
            "fuzz",
            "--seed=0x5eed",
            "--for=1s",
            "--only=aShortHeaderIsNone",
        ],
        &[
            ("FAKE_RUN", events.to_str().unwrap()),
            ("FAKE_VERSION", "1.0.0"),
            ("FAKE_CURL", curl),
            ("PATH", &path),
        ],
    );
    assert_eq!(fuzz.status.code(), Some(0), "{}", stderr(&fuzz));
    (fuzz, dir)
}

#[test]
fn a_worker_it_cant_fetch_from_maven_central_runs_host_rounds_and_says_why() {
    let (offline, dir) = unfetched("offline", "offline");
    assert_eq!(
        stderr(&offline),
        format!(
            "fuzz: host rounds, not coverage-guided: proptastic-agent 1.0.0 isn't in {}, and \
             fetching it from Maven Central failed: curl: (6) Could not resolve host: \
             repo1.maven.org · seed 0x5eed\nfuzz: searching 1 of 2 properties, up to 1s\n",
            dir.join("home/.m2/repository").display()
        )
    );
    assert!(
        lines(dir.join("curl-args.txt")).ends_with(
            "https://repo1.maven.org/maven2/io/proptastic/proptastic-agent/1.0.0/\
             proptastic-agent-1.0.0.jar\n"
        ),
        "{}",
        lines(dir.join("curl-args.txt"))
    );
}

#[test]
fn a_worker_whose_checksum_isnt_the_pinned_one_is_refused() {
    let (other, dir) = unfetched("other-jar", "other");
    assert!(
        stderr(&other).starts_with(&format!(
            "fuzz: host rounds, not coverage-guided: proptastic-agent 1.0.0 isn't in {}, and \
             https://repo1.maven.org/maven2/io/proptastic/proptastic-agent/1.0.0/\
             proptastic-agent-1.0.0.jar isn't the jar this proptastic knows: its SHA-256 is ",
            dir.join("home/.m2/repository").display()
        )),
        "{}",
        stderr(&other)
    );
    assert!(
        stderr(&other).ends_with(
            ", not c84e0958da1179ae3eaf80f2d4278011a188d18773a87c228aea32f9ce4b0dcf · seed \
                 0x5eed\nfuzz: searching 1 of 2 properties, up to 1s\n"
        ),
        "{}",
        stderr(&other)
    );
    assert!(
        !dir.join("home/.cache/proptastic/jars/proptastic-agent-1.0.0.jar")
            .exists(),
        "refused, so not kept"
    );
}

#[test]
fn a_round_that_finds_a_counterexample_ends_the_search() {
    let dir = project("round-found", "17");
    let found = proptastic(
        &dir,
        &[
            "fuzz",
            "--for=5s",
            "--only=anyBytesReadAsAHeaderOrNone",
            "--report=none",
        ],
        &[("FAKE_RUN", fixture().join("files/events").to_str().unwrap())],
    );
    assert_eq!(found.status.code(), Some(1), "{}", stderr(&found));
    assert!(stdout(&found).contains("counterexample c657fb13a"));
    assert!(
        regex::Regex::new(r"searched 1\.0s · 3,112 tries · seed 0x[0-9a-f]+ · found c657fb13a\n$")
            .unwrap()
            .is_match(&steady(&stdout(&found))),
        "{}",
        stdout(&found)
    );
    let jsonl = proptastic(
        &dir,
        &[
            "fuzz",
            "--for=5s",
            "--only=anyBytesReadAsAHeaderOrNone",
            "--format=jsonl",
        ],
        &[("FAKE_RUN", fixture().join("files/events").to_str().unwrap())],
    );
    let last: serde_json::Value =
        serde_json::from_str(stdout(&jsonl).lines().last().unwrap()).unwrap();
    assert_eq!(last["reason"], "run-finished");
    assert_eq!(last["exitCode"], 1);
    let dir = project("round-broken", "17");
    let broken = proptastic(
        &dir,
        &["fuzz", "--for=5s", "--only=aShortHeaderIsNone"],
        &[("FAKE_EXIT", "1")],
    );
    assert_eq!(broken.status.code(), Some(3), "{}", stderr(&broken));
    assert!(stderr(&broken).contains("the build failed in a round, and no property did"));
    // The search ends at the round that failed: the build ran once, not again for its time.
    let rounds = std::fs::read_to_string(dir.join("host-env.txt")).unwrap();
    assert_eq!(rounds.lines().count(), 1, "{rounds}");
}

#[test]
fn a_heartbeat_says_the_round_searching_now() {
    let dir = project("round-heartbeat", "17");
    let beats = proptastic(
        &dir,
        &["fuzz", "--for=2s", "--only=aShortHeaderIsNone"],
        &[("FAKE_SLEEP", "0.3"), ("PROPTASTIC_HEARTBEAT", "1ms")],
    );
    let said = stderr(&beats);
    assert!(
        said.lines()
            .any(|line| line.starts_with("fuzz: searching ") && line.contains(" · a round of ")),
        "{said}"
    );
}

#[test]
fn a_hang_a_crash_and_a_failure_before_the_search_are_said() {
    let dir = project("ends", "25");
    let hang = proptastic(
        &dir,
        &["fuzz", "--for=5s", "--only=anyBytesReadAsAHeaderOrNone"],
        &[("FAKE_WORKER", "hang")],
    );
    assert_eq!(hang.status.code(), Some(3), "{}", stderr(&hang));
    assert!(
        stderr(&hang).contains(
            "ran past its limit, so its search ended there; it's in build/proptastic/fuzz/hang-1a2b3c4d"
        ),
        "{}",
        stderr(&hang)
    );
    let before = proptastic(
        &dir,
        &["fuzz", "--for=5s", "--only=anyBytesReadAsAHeaderOrNone"],
        &[("FAKE_WORKER", "before")],
    );
    assert_eq!(before.status.code(), Some(3));
    assert!(
        stderr(&before).contains(
            "failed before its search began, on a pinned example, its saved counterexample or an \
             input in its corpus: / by zero\nFix that first, then fuzz. To see it:\n"
        ),
        "{}",
        stderr(&before)
    );
    for (worker, said) in [
        (
            "crash",
            "the worker ended in the middle of HeaderTest#aShortHeaderIsNone",
        ),
        ("notprop", "HeaderTest#aShortHeaderIsNone isn't a property"),
        (
            "unstarted",
            "HeaderTest#aShortHeaderIsNone didn't start: no test",
        ),
        (
            "broken",
            "the search of HeaderTest#aShortHeaderIsNone went wrong",
        ),
    ] {
        let noted = proptastic(
            &dir,
            &[
                "fuzz",
                "--for=2s",
                "--only=aShortHeaderIsNone",
                "--report=none",
            ],
            &[("FAKE_WORKER", worker)],
        );
        assert_eq!(noted.status.code(), Some(0), "{worker}: {}", stderr(&noted));
        assert!(
            stdout(&noted).contains(said),
            "{worker}: {}",
            stdout(&noted)
        );
    }
}

#[test]
fn a_seed_fixed_in_a_chain_or_a_bad_option_is_refused() {
    let dir = project("refused", "17");
    let manifest = dir.join("build/proptastic/properties.json");
    let fixed =
        lines(manifest.clone()).replacen("\"seeded\":\"random\"", "\"seeded\":\"chain\"", 1);
    std::fs::write(&manifest, fixed).unwrap();
    let seeded = proptastic(&dir, &["fuzz", "--for=1s"], &[]);
    assert_eq!(seeded.status.code(), Some(2), "{}", stderr(&seeded));
    assert!(
        stderr(&seeded).contains("fixes its seed in its chain"),
        "{}",
        stderr(&seeded)
    );
    assert!(stderr(&seeded).contains("To search the others:\n  proptastic fuzz --only="));
    let workers = proptastic(&dir, &["fuzz", "--workers=0"], &[]);
    assert_eq!(workers.status.code(), Some(2));
    assert!(stderr(&workers).contains("--workers takes how many workers search at once"));
    std::fs::remove_file(dir.join("gradlew")).unwrap();
    let unhosted = proptastic(&dir, &["fuzz"], &[("PATH", "/no/such/dir")]);
    assert_eq!(unhosted.status.code(), Some(2));
    assert!(
        stderr(&unhosted).contains("there's no Gradle wrapper (gradlew) in it or above it"),
        "{}",
        stderr(&unhosted)
    );
}

/// `proptastic` with `args` in `dir`, sent Ctrl-C's signal once `started` is there in `dir`, then
/// `after` more.
fn interrupted(
    dir: &Path,
    (args, env): (&[&str], &[(&str, &str)]),
    started: &str,
    after: std::time::Duration,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args).current_dir(dir);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROPTASTIC_")) {
        command.env_remove(name);
    }
    command
        .env_remove("JAVA_HOME")
        .env("HOME", dir.join("home"))
        .envs(env.iter().copied())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let child = command.spawn().unwrap();
    for _ in 0..400 {
        if dir.join(started).exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    std::thread::sleep(after);
    let sent = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
    child.wait_with_output().unwrap()
}

#[test]
fn ctrl_c_stops_the_search_which_says_what_it_searched() {
    let dir = project("ctrl-c", "25");
    let stopped = interrupted(
        &dir,
        (
            &[
                "fuzz",
                "--seed=0x5eed",
                "--only=aShortHeaderIsNone",
                "--report=none",
            ],
            &[("FAKE_WORKER", "stop")],
        ),
        "fuzzed.txt",
        std::time::Duration::from_millis(500),
    );
    assert_eq!(stopped.status.code(), Some(130), "{}", stderr(&stopped));
    documented("ctrl-c", &stdout(&stopped));
    assert!(
        steady(&stdout(&stopped))
            .ends_with("searched 1.0s · 30,123 tries · 3 of 43 branches in codec · seed 0x5eed · stopped with Ctrl-C, nothing found\n"),
        "{}",
        stdout(&stopped)
    );
}

#[test]
fn ctrl_c_stops_a_run_and_says_how_to_run_it_again() {
    let dir = project("run-ctrl-c", "25");
    let stopped = interrupted(
        &dir,
        (
            &["run", "--only=aShortHeaderIsNone"],
            &[("FAKE_SLEEP", "2")],
        ),
        "host-args.txt",
        std::time::Duration::from_millis(200),
    );
    assert_eq!(stopped.status.code(), Some(130), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).ends_with(
            "proptastic: stopped with Ctrl-C, so the build was stopped and nothing it left is \
             reported. To run it again:\n  proptastic run --only=aShortHeaderIsNone\n"
        ),
        "{}",
        stderr(&stopped)
    );
}

#[test]
fn a_seed_fixes_each_searchs_seed_and_a_worker_that_says_so_takes_the_tries() {
    let dir = project("seeded", "25");
    let seeded = |dir: &Path| {
        std::fs::remove_file(dir.join("seeds.txt")).ok();
        let searched = proptastic(
            dir,
            &[
                "fuzz",
                "--seed=0x5eed",
                "--tries=50",
                "--workers=2",
                "--report=none",
            ],
            &[("FAKE_WORKER", "searched"), ("FAKE_TRIES", "1")],
        );
        assert_eq!(searched.status.code(), Some(0), "{}", stderr(&searched));
        let mut seeds: Vec<String> = lines(dir.join("seeds.txt"))
            .lines()
            .map(str::to_string)
            .collect();
        seeds.sort();
        (seeds, steady(&stdout(&searched)))
    };
    let (seeds, said) = seeded(&dir);
    // Each worker's first search, from its own stream, sent exactly the tries and no time limit.
    assert_eq!(seeds, ["0x1282c5cd2debcee8 50", "0x59fe8d43528bb8ad 50"]);
    let fuzzed = lines(dir.join("fuzzed.txt"));
    assert!(fuzzed.lines().all(|line| line.ends_with(" 0")), "{fuzzed}");
    assert!(said.ends_with(" · seed 0x5eed · nothing found\n"), "{said}");
    assert_eq!(seeded(&dir), (seeds, said), "again");

    let drawn = proptastic(
        &dir,
        &[
            "fuzz",
            "--for=1s",
            "--only=aShortHeaderIsNone",
            "--report=none",
        ],
        &[("FAKE_WORKER", "searched")],
    );
    let first = regex::Regex::new(r"^fuzz: .* · seed (?<seed>0x[0-9a-f]+)\n").unwrap();
    let said = stderr(&drawn);
    let seed = &first.captures(&said).unwrap()["seed"];
    assert!(
        stdout(&drawn).contains(&format!(" · seed {seed} · nothing found")),
        "{}",
        stdout(&drawn)
    );
}

#[test]
fn a_find_says_how_to_search_the_same_way_again() {
    let dir = project("again", "25");
    let found = proptastic(
        &dir,
        &[
            "fuzz",
            "--seed=0x5eed",
            "--tries=100000",
            "--workers=1",
            "--only=anyBytesReadAsAHeaderOrNone",
            "--report=none",
        ],
        &[("FAKE_WORKER", "found")],
    );
    assert_eq!(found.status.code(), Some(1), "{}", stderr(&found));
    assert!(
        stdout(&found).contains(
            " · search again: proptastic fuzz --seed=0x5eed --tries=100000 --workers=1 \
             --only=anyBytesReadAsAHeaderOrNone\n"
        ),
        "{}",
        stdout(&found)
    );
}

#[test]
fn a_host_typed_is_searched_on_and_run_on_again() {
    let dir = project("again-hosted", "25");
    let found = proptastic(
        &dir,
        &[
            "fuzz",
            "--host=gradle",
            "--seed=0x5eed",
            "--tries=100000",
            "--workers=1",
            "--only=anyBytesReadAsAHeaderOrNone",
            "--report=none",
        ],
        &[("FAKE_WORKER", "found")],
    );
    assert_eq!(found.status.code(), Some(1), "{}", stderr(&found));
    assert!(
        stdout(&found).contains(
            " · search again: proptastic fuzz --seed=0x5eed --host=gradle --tries=100000 \
             --workers=1 --only=anyBytesReadAsAHeaderOrNone\n"
        ),
        "{}",
        stdout(&found)
    );
    assert!(
        stdout(&found).contains(
            "rerun: proptastic run --host=gradle \
             --only='codec.HeaderTest#anyBytesReadAsAHeaderOrNone()' --seed=0xcd66f10181a3a6e4\n"
        ),
        "{}",
        stdout(&found)
    );
}

#[test]
fn under_for_host_rounds_go_on_each_from_the_next_seed_and_share_the_round() {
    let dir = project("rounds-on", "17");
    let events = dir.join("passed");
    std::fs::create_dir_all(&events).unwrap();
    std::fs::copy(
        fixture().join("files/events/codec.HeaderTest_aShortHeaderIsNone__-57cc2e7b.json"),
        events.join("codec.HeaderTest_aShortHeaderIsNone__-57cc2e7b.json"),
    )
    .unwrap();
    let rounds = proptastic(
        &dir,
        &["fuzz", "--seed=0x5eed", "--for=2500ms", "--report=none"],
        &[("FAKE_RUN", events.to_str().unwrap())],
    );
    assert_eq!(rounds.status.code(), Some(0), "{}", stderr(&rounds));
    let said = lines(dir.join("host-env.txt"));
    let each: Vec<Vec<&str>> = said.lines().map(|line| line.split(' ').collect()).collect();
    assert!(each.len() >= 2, "round after round: {said}");
    // Each round's seed the next of worker 0's stream.
    assert_eq!(
        (each[0][3], each[1][3]),
        ("0x1282c5cd2debcee8", "0xbed30645e847c38c")
    );
    // The first round is all of --for, shared between the two properties.
    let share: u64 = each[0][2].parse().unwrap();
    assert!((1_000..=1_250).contains(&share), "{said}");
}

#[test]
fn a_round_the_build_cant_start_is_said() {
    let dir = project("vanished", "17");
    let gone = proptastic(
        &dir,
        &[
            "fuzz",
            "--seed=0x5eed",
            "--for=2s",
            "--only=aShortHeaderIsNone",
        ],
        &[("FAKE_VANISH", "1")],
    );
    assert_eq!(gone.status.code(), Some(2), "{}", stderr(&gone));
    assert!(stderr(&gone).contains("couldn't run "), "{}", stderr(&gone));
}

#[test]
fn ctrl_c_stops_host_rounds_with_no_end() {
    let dir = project("rounds-ctrl-c", "17");
    let stopped = interrupted(
        &dir,
        (
            &[
                "fuzz",
                "--seed=0x5eed",
                "--only=aShortHeaderIsNone",
                "--report=none",
            ],
            // The build fails, being stopped: that's no failure of its own to report.
            &[("FAKE_SLEEP", "2"), ("FAKE_EXIT", "1")],
        ),
        "host-args.txt",
        std::time::Duration::from_millis(200),
    );
    assert_eq!(stopped.status.code(), Some(130), "{}", stderr(&stopped));
    assert_eq!(lines(dir.join("host-env.txt")).lines().count(), 1);
    assert_eq!(stderr(&stopped).matches("the build failed").count(), 0);
}

#[test]
fn without_an_end_a_worker_searches_round_and_round_each_from_the_next_seed() {
    let dir = project("round-and-round", "25");
    let stopped = interrupted(
        &dir,
        (
            &["fuzz", "--seed=0x5eed", "--report=none"],
            &[("FAKE_WORKER", "searched")],
        ),
        "fuzzed.txt",
        std::time::Duration::from_millis(500),
    );
    assert_eq!(stopped.status.code(), Some(130), "{}", stderr(&stopped));
    let seeds = lines(dir.join("seeds.txt"));
    let first: Vec<&str> = seeds.lines().take(3).collect();
    assert_eq!(
        first,
        [
            "0x1282c5cd2debcee8 -",
            "0xbed30645e847c38c -",
            "0xa0d2bcf64a59b8c3 -"
        ],
        "{seeds}"
    );
}

#[test]
fn a_worker_that_doesnt_take_the_tries_is_stopped_once_its_progress_reaches_them() {
    let dir = project("stop-at", "25");
    let searched = |tries: &str, worker: &str| {
        std::fs::remove_file(dir.join("stops.txt")).ok();
        let fuzz = proptastic(
            &dir,
            &[
                "fuzz",
                "--for=2s",
                &format!("--tries={tries}"),
                "--only=aShortHeaderIsNone",
                "--report=none",
            ],
            &[("FAKE_WORKER", worker)],
        );
        assert_eq!(fuzz.status.code(), Some(0), "{}", stderr(&fuzz));
        lines(dir.join("stops.txt"))
    };
    // Its PROGRESS says 25,087 tries: exactly the limit is stopped; short of it, it's let end.
    assert_eq!(searched("25087", "stop"), "STOP\n");
    assert_eq!(searched("30000", "searched"), "");
}

/// The files a search of both properties leaves in `dir` when it finds a counterexample for each:
/// the real one of any bytes, and one like it of a short header.
fn two_finds(dir: &Path) -> PathBuf {
    let files = dir.join("two");
    let from = fixture().join("files");
    for folder in ["events", "counterexamples"] {
        std::fs::create_dir_all(files.join(folder)).unwrap();
    }
    let short = |text: &str| {
        text.replace("anyBytesReadAsAHeaderOrNone", "aShortHeaderIsNone")
            .replace("c657fb13a", "cb01dface")
            .replace("3,112", "271")
            .replace("3112", "271")
            .replace("cafebabe0000", "cafebabe")
            .replace(
                "254/255 186/255 190/255 0/255 0/255",
                "254/255 186/255 190/255",
            )
    };
    for file in [
        "events/codec.HeaderTest_anyBytesReadAsAHeaderOrNone__-d2ab149e.json",
        "counterexamples/codec.HeaderTest_anyBytesReadAsAHeaderOrNone__-d2ab149e.txt",
    ] {
        let text = lines(from.join(file));
        std::fs::write(files.join(file), &text).unwrap();
        let other = file.replace(
            "anyBytesReadAsAHeaderOrNone__-d2ab149e",
            "aShortHeaderIsNone__-57cc2e7b",
        );
        std::fs::write(files.join(other), short(&text)).unwrap();
    }
    files
}

fn json(file: PathBuf) -> serde_json::Value {
    serde_json::from_str(&lines(file)).unwrap()
}

#[test]
fn a_find_ends_its_propertys_search_and_the_others_go_on_to_find_theirs() {
    let dir = project("two-finds", "25");
    let files = two_finds(&dir);
    let env = [
        ("FAKE_WORKER", "found"),
        ("FAKE_FILES", files.to_str().unwrap()),
    ];
    let args = ["fuzz", "--seed=0x5eed", "--for=20s"];
    let found = proptastic(&dir, &args, &env);
    assert_eq!(found.status.code(), Some(1), "{}", stderr(&found));
    documented("two-finds", &stdout(&found));
    // The second has all the time the first left it.
    let fuzzed = lines(dir.join("fuzzed.txt"));
    let millis: Vec<u64> = fuzzed
        .lines()
        .map(|line| line.rsplit(' ').next().unwrap().parse().unwrap())
        .collect();
    assert_eq!(millis[0], 10_000);
    assert!((15_000..=20_000).contains(&millis[1]), "{fuzzed}");
    // Its finds go into the corpus, with nothing set.
    assert_eq!(lines(dir.join("recorded.txt")), "true\ntrue\n");
    let report = json(dir.join("build/proptastic/report/report.json"));
    assert_eq!(report["fuzz"]["found"], serde_json::json!([SHORT, ANY]));
    assert_eq!(report["fuzz"]["alreadyFailing"], serde_json::json!([]));
    assert_eq!(report["exitCode"], 1);
    let failed: Vec<&str> = report["properties"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|property| property["verdict"] == "failed")
        .map(|property| property["id"].as_str().unwrap())
        .collect();
    assert_eq!(failed, [SHORT, ANY]);
    let page = lines(dir.join("build/proptastic/report/index.html"));
    assert!(page.contains("c657fb13a") && page.contains("cb01dface"));
    each_format_says_both(&dir, &args, &env);
}

/// jsonl has each find's event, and an agent and a concise reader are told both.
fn each_format_says_both(dir: &Path, args: &[&str], env: &[(&str, &str)]) {
    let said = |format: &str| {
        let args: Vec<&str> = args.iter().copied().chain([format]).collect();
        let answer = proptastic(dir, &args, env);
        assert_eq!(answer.status.code(), Some(1), "{}", stderr(&answer));
        stdout(&answer)
    };
    let events: Vec<serde_json::Value> = said("--format=jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let failed: Vec<&str> = events
        .iter()
        .filter(|event| event["reason"] == "property-failed")
        .map(|event| event["id"].as_str().unwrap())
        .collect();
    assert_eq!(failed, ["cb01dface", "c657fb13a"]);
    let last = events.last().unwrap();
    assert_eq!(last["reason"], "run-finished");
    assert_eq!((&last["failed"], &last["exitCode"]), (&2.into(), &1.into()));
    for format in ["--format=agent", "--format=concise"] {
        let said = said(format);
        assert!(
            said.contains("c657fb13a") && said.contains("cb01dface"),
            "{format}: {said}"
        );
    }
}

#[test]
fn a_property_that_already_fails_is_said_and_the_others_are_searched() {
    let dir = project("known", "25");
    let args = ["fuzz", "--seed=0x5eed", "--for=4s"];
    let known = proptastic(
        &dir,
        &args,
        &[("FAKE_WORKER", "searched"), ("FAKE_SHORT", "before")],
    );
    assert_eq!(known.status.code(), Some(3), "{}", stderr(&known));
    documented_after("known", "4.0s", &stdout(&known));
    let report = json(dir.join("build/proptastic/report/report.json"));
    assert_eq!(report["fuzz"]["alreadyFailing"], serde_json::json!([SHORT]));
    assert_eq!(report["exitCode"], 3);
    // One that finds something new beside it exits 1.
    let new = proptastic(
        &dir,
        &args,
        &[("FAKE_WORKER", "found"), ("FAKE_SHORT", "before")],
    );
    assert_eq!(new.status.code(), Some(1), "{}", stderr(&new));
    assert!(
        steady(&stdout(&new)).ends_with(" · found c657fb13a · 1 property already failing\n"),
        "{}",
        stdout(&new)
    );
    // With neither --for nor --tries, a failure already there doesn't end the search: a find does.
    let watched = proptastic(
        &dir,
        &["fuzz", "--report=none"],
        &[("FAKE_WORKER", "found"), ("FAKE_SHORT", "before")],
    );
    assert_eq!(watched.status.code(), Some(1), "{}", stderr(&watched));
    let all = proptastic(&dir, &args, &[("FAKE_WORKER", "before")]);
    assert_eq!(all.status.code(), Some(3));
    let said = stderr(&all);
    assert!(
        said.contains(
            "HeaderTest#aShortHeaderIsNone failed before its search began, on a pinned example, \
             its saved counterexample or an input in its corpus: / by zero\n"
        ) && said.contains(
            "To see them:\n  proptastic run --only='HeaderTest#aShortHeaderIsNone'\n  proptastic \
             run --only='HeaderTest#anyBytesReadAsAHeaderOrNone'\n"
        ),
        "{said}"
    );
}

/// On a fresh machine an earlier find is in the corpus alone, and a library that doesn't say its
/// input came from there finds it as if it were new: the entry it had says it isn't.
#[test]
fn a_find_the_corpus_had_before_the_search_isnt_new() {
    let dir = project("from-corpus", "25");
    let choices = "0/0 202/255 254/255 186/255 190/255 0/255 0/255 0/1";
    let choices = proptastic_files::choices::Choices::parse(choices).unwrap();
    let corpus = proptastic_files::corpus::dir(&dir.join(".proptastic/corpus"), ANY);
    proptastic_files::corpus::add(&corpus, &choices, "bytes", "any").unwrap();
    let args = [
        "fuzz",
        "--for=2s",
        "--only=anyBytesReadAsAHeaderOrNone",
        "--only=aShortHeaderIsNone",
    ];
    let known = proptastic(
        &dir,
        &args,
        &[("FAKE_WORKER", "found"), ("FAKE_SHORT", "searched")],
    );
    assert_eq!(known.status.code(), Some(3), "{}", stderr(&known));
    assert!(
        steady(&stdout(&known)).ends_with(" · nothing new found · 1 property already failing\n"),
        "{}",
        stdout(&known)
    );
    // Beside a new find, only the new one has a card.
    let files = two_finds(&dir);
    let env = [
        ("FAKE_WORKER", "found"),
        ("FAKE_FILES", files.to_str().unwrap()),
    ];
    let one = stdout(&proptastic(&dir, &args, &env));
    assert!(
        steady(&one).ends_with(" · found cb01dface · 1 property already failing\n"),
        "{one}"
    );
    assert_eq!(one.matches(" Found ").count(), 1, "{one}");
    assert!(!one.contains("counterexample c657fb13a"), "{one}");
    // Each failure's event is said once, whichever it was.
    let args = [&args[..], &["--format=jsonl"]].concat();
    let events = stdout(&proptastic(&dir, &args, &env));
    let failures = events.matches("\"reason\":\"property-failed\"").count();
    assert_eq!(failures, 2, "{events}");
    std::fs::remove_dir_all(corpus).unwrap();
    let new = proptastic(
        &dir,
        &args,
        &[("FAKE_WORKER", "found"), ("FAKE_SHORT", "searched")],
    );
    assert_eq!(new.status.code(), Some(1), "{}", stderr(&new));
}

#[test]
fn a_hang_ends_its_propertys_search_and_the_others_go_on() {
    let dir = project("hang-on", "25");
    let hung = proptastic(
        &dir,
        &["fuzz", "--for=4s", "--report=none"],
        &[("FAKE_WORKER", "searched"), ("FAKE_SHORT", "hang")],
    );
    assert_eq!(hung.status.code(), Some(3), "{}", stderr(&hung));
    assert!(
        stdout(&hung).contains(
            " ! an input of codec.HeaderTest#aShortHeaderIsNone() ran past its limit, so its \
             search ended there; it's in build/proptastic/fuzz/hang-1a2b3c4d, its choices in the \
             corpus's form\n"
        ),
        "{}",
        stdout(&hung)
    );
    let fuzzed = lines(dir.join("fuzzed.txt"));
    assert!(fuzzed.contains(ANY), "{fuzzed}");
}

#[test]
fn without_an_end_the_first_find_ends_the_search() {
    let dir = project("watched", "25");
    let files = two_finds(&dir);
    let found = proptastic(
        &dir,
        &["fuzz", "--report=none"],
        &[
            ("FAKE_WORKER", "found"),
            ("FAKE_FILES", files.to_str().unwrap()),
        ],
    );
    assert_eq!(found.status.code(), Some(1), "{}", stderr(&found));
    assert!(
        steady(&stdout(&found)).ends_with(" · found cb01dface\n"),
        "{}",
        stdout(&found)
    );
    assert_eq!(lines(dir.join("fuzzed.txt")).lines().count(), 1);
}

#[test]
fn whether_to_record_a_find_is_the_environments_to_say() {
    let dir = project("recorded", "25");
    let find = [
        ("FAKE_WORKER", "found"),
        ("PROPTASTIC_CORPUS_RECORD", "false"),
    ];
    let args = ["fuzz", "--for=2s", "--only=anyBytesReadAsAHeaderOrNone"];
    let unrecorded = proptastic(&dir, &args, &find);
    assert_eq!(unrecorded.status.code(), Some(1), "{}", stderr(&unrecorded));
    assert_eq!(lines(dir.join("recorded.txt")), "false\n");
    // Host rounds the same.
    std::fs::write(dir.join("jdk/release"), "JAVA_VERSION=\"17\"\n").unwrap();
    let events = fixture().join("files/events");
    let rounds = proptastic(
        &dir,
        &args,
        &[
            ("FAKE_RUN", events.to_str().unwrap()),
            ("PROPTASTIC_CORPUS_RECORD", "false"),
        ],
    );
    assert_eq!(rounds.status.code(), Some(1), "{}", stderr(&rounds));
    let round = lines(dir.join("host-env.txt"));
    assert!(round.starts_with("1000000000 false "), "{round}");
}

/// The shares of the rounds run in `dir`, in milliseconds, and the tests the last asked for.
fn rounds_run(dir: &Path) -> (Vec<u64>, String) {
    let shares = lines(dir.join("host-env.txt"))
        .lines()
        .map(|line| line.split(' ').nth(2).unwrap().parse().unwrap_or(0))
        .collect();
    (shares, lines(dir.join("host-args.txt")))
}

#[test]
fn rounds_go_on_past_a_find_without_its_property() {
    let dir = project("rounds-on-past", "17");
    // Each round's events: any bytes finds, and the short header passes.
    let events = fixture().join("files/events");
    let env = [("FAKE_RUN", events.to_str().unwrap()), ("FAKE_EXIT", "1")];
    let found = proptastic(&dir, &["fuzz", "--for=2500ms", "--report=none"], &env);
    assert_eq!(found.status.code(), Some(1), "{}", stderr(&found));
    assert!(
        steady(&stdout(&found)).ends_with(" · found c657fb13a\n"),
        "{}",
        stdout(&found)
    );
    let (shares, last) = rounds_run(&dir);
    assert!(shares.len() >= 2, "{shares:?}");
    assert!((1_000..=1_250).contains(&shares[0]), "{shares:?}");
    assert!(
        shares[1] > 1_250,
        "the second has the round to itself: {shares:?}"
    );
    assert!(last.contains("aShortHeaderIsNone"), "{last}");
    assert!(!last.contains("anyBytes"), "{last}");
}

/// Under `--tries` alone a module that depends on the one that failed is left unheard by Maven:
/// they have a round of their own.
#[test]
fn under_tries_alone_those_a_failure_kept_from_running_have_a_round_of_their_own() {
    let dir = project("rounds-cut-short", "17");
    let events = dir.join("cut-short");
    std::fs::create_dir_all(&events).unwrap();
    let find = "codec.HeaderTest_anyBytesReadAsAHeaderOrNone__-d2ab149e.json";
    std::fs::copy(fixture().join("files/events").join(find), events.join(find)).unwrap();
    let env = [("FAKE_RUN", events.to_str().unwrap()), ("FAKE_EXIT", "1")];
    let args = ["fuzz", "--tries=50", "--report=none"];
    let found = proptastic(&dir, &args, &env);
    assert_eq!(found.status.code(), Some(1), "{}", stderr(&found));
    let (rounds, last) = rounds_run(&dir);
    assert_eq!(rounds.len(), 2);
    assert!(last.contains("aShortHeaderIsNone") && !last.contains("anyBytes"));
}

#[test]
fn an_earlier_runs_event_isnt_reported_as_this_searchs() {
    let dir = project("earlier", "25");
    let events = dir.join("build/proptastic/events");
    std::fs::create_dir_all(&events).unwrap();
    for event in std::fs::read_dir(fixture().join("files/events")).unwrap() {
        let event = event.unwrap();
        let text = lines(event.path());
        let (before, rest) = text.split_once(r#""started":""#).unwrap();
        let (_, after) = rest.split_once('"').unwrap();
        let earlier = format!(r#"{before}"started":"2001-01-01T00:00:00.000Z"{after}"#);
        std::fs::write(events.join(event.file_name()), earlier).unwrap();
    }
    let before = proptastic(
        &dir,
        &["fuzz", "--for=5s", "--only=anyBytesReadAsAHeaderOrNone"],
        &[("FAKE_WORKER", "before")],
    );
    assert_eq!(before.status.code(), Some(3), "{}", stderr(&before));
    let report = json(dir.join("build/proptastic/report/report.json"));
    assert_eq!(report["fuzz"]["alreadyFailing"], serde_json::json!([ANY]));
    assert_eq!(report["properties"], serde_json::json!([]));
}
