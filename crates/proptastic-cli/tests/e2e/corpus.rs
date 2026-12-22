//! `proptastic corpus` end to end, on what a real run of a Gradle build left: the calendar
//! (`tests/fixtures/calendar`), with a corpus written here as the library writes one. The wrapper
//! is a stand-in for the library's re-keying: it stamps the entries whose choices are in
//! `FAKE_DECODES` with today's fingerprint. What `corpus` prints is held to `docs/corpus.md`:
//! `PROPTASTIC_DOCS_WRITE=1` writes it again.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use proptastic_files::choices::Choices;
use proptastic_files::corpus;

/// The stand-in for the build's wrapper.
const WRAPPER: &str = r#"#!/bin/sh
case "$*" in *-I*) exit 1;; esac
printf '%s\n' "$@" > host-args.txt
printf '%s %s\n' "$PROPTASTIC_TRIES" "$PROPTASTIC_CORPUS_REKEY" > host-env.txt
for choices in $FAKE_DECODES; do
  for entry in .proptastic/corpus/*/*.txt; do
    if grep -qx "choices=$choices" "$entry"; then
      sed "s/^domain=.*/domain=$FAKE_DOMAIN/" "$entry" > "$entry.new" && mv "$entry.new" "$entry"
    fi
  done
done
exit 1
"#;

const NOVEMBER: &str = "calendar.CalendarTest#novemberHas30Days()";
const LEAP: &str = "calendar.CalendarTest#followsTheLeapYearRule()";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/calendar")
}

/// A Gradle build of its own, called `name`, with what the calendar's run left in it.
fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-corpus-{}-{name}", std::process::id()));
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

/// An entry with `choices`, found under domains whose fingerprint is `domain`, kept for `key`
/// under the corpus `root`, as the library writes one; its name.
fn kept(root: &Path, key: &str, choices: &str, domain: &str) -> String {
    let choices = Choices::parse(choices).unwrap();
    let dir = corpus::dir(root, key);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join(corpus::DESCRIPTION),
        format!("key={key}\ndomain={domain}\nshape=integers[1,3000]\n"),
    )
    .unwrap();
    let name = corpus::hash(&choices);
    std::fs::write(
        dir.join(format!("{name}.txt")),
        format!(
            "{}\nchoices={}\ndomain={domain}\ninput=year = {}\n",
            corpus::HEADER,
            choices.text(),
            choices.choices()[0].value + 1
        ),
    )
    .unwrap();
    name
}

fn today() -> String {
    corpus::fingerprint("integers[1,3000]")
}

/// The calendar's corpus: November's inputs, two of them under an older domain; and two orphans,
/// a test renamed and an id changed.
fn kept_as_run(dir: &Path) {
    let root = dir.join(corpus::DIR);
    for year in ["10/2999", "232/2999", "1999/2999"] {
        kept(&root, NOVEMBER, year, &today());
    }
    for year in ["3/2999", "40/99"] {
        kept(&root, NOVEMBER, year, "0123456789abcdef");
    }
    kept(
        &root,
        "calendar.CalendarTest#novemberHasThirtyDays()",
        "5/2999",
        &today(),
    );
    kept(&root, "id.leap-years", "399/2999", &today());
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

/// The output `docs/corpus.md` shows under `<!-- output: name -->`; with
/// `PROPTASTIC_DOCS_WRITE=1`, `now` is written there instead.
fn documented(name: &str, now: &str) {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/corpus.md");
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
        "docs/corpus.md's {name} isn't what proptastic corpus prints now (just docs-output):\n{now}"
    );
    std::fs::write(&page, format!("{}{now}{}", &text[..start], &text[end..])).unwrap();
}

fn names(dir: &Path, key: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(corpus::dir(&dir.join(corpus::DIR), key))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name != corpus::DESCRIPTION)
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn it_shows_each_propertys_inputs_the_stale_and_the_orphans_with_their_cause() {
    let dir = project("list");
    kept_as_run(&dir);
    let listed = proptastic(&dir, &["corpus"], &[]);
    assert_eq!(listed.status.code(), Some(0), "{}", stderr(&listed));
    documented("list", &stdout(&listed));
    let only = proptastic(&dir, &["corpus", "--only=followsTheLeapYearRule"], &[]);
    assert!(
        stdout(&only).contains("CalendarTest#followsTheLeapYearRule  none"),
        "{}",
        stdout(&only)
    );
    assert!(!stdout(&only).contains("novemberHas30Days"));
    std::fs::remove_dir_all(corpus::dir(&dir.join(corpus::DIR), "id.leap-years")).unwrap();
    let renamed = proptastic(&dir, &["corpus"], &[]);
    assert!(
        stdout(&renamed).contains(" ! 1 orphan: renamed tests? give them .id(…)\n"),
        "{}",
        stdout(&renamed)
    );
}

/// `--skip` and `--only` leave a property's inputs out of what's shown and what's merged; those of
/// a property nothing here knows are copied in, as they may be another branch's.
#[test]
fn a_property_left_out_is_neither_shown_nor_merged() {
    let dir = project("skip");
    kept_as_run(&dir);
    let shown = stdout(&proptastic(&dir, &["corpus", "--skip=november*"], &[]));
    assert!(shown.contains("followsTheLeapYearRule"), "{shown}");
    assert!(!shown.contains("novemberHas30Days"), "{shown}");
    let ci = dir.join("ci-corpus");
    kept(&ci, NOVEMBER, "1234/2999", &today());
    kept(&ci, LEAP, "3/2999", &today());
    kept(&ci, "calendar.Elsewhere#holds()", "1/2999", &today());
    let before = names(&dir, NOVEMBER);
    let args = ["corpus", "--merge=ci-corpus", "--skip=november*"];
    let merged = proptastic(&dir, &args, &[]);
    assert!(
        stdout(&merged).starts_with("merged 2 new inputs from ci-corpus"),
        "{}",
        stdout(&merged)
    );
    assert_eq!(names(&dir, NOVEMBER), before);
    assert_eq!(names(&dir, LEAP).len(), 1);
    let none = proptastic(&dir, &["corpus", "--only=nothingLikeIt*"], &[]);
    assert_eq!(none.status.code(), Some(2));
    assert!(stderr(&none).starts_with("proptastic: no property matches nothingLikeIt*"));
}

#[test]
fn a_corpus_shared_with_a_property_left_out_is_merged() {
    let dir = project("shared");
    let manifest = dir.join("build/proptastic/properties.json");
    let shared = std::fs::read_to_string(&manifest).unwrap().replace(
        &format!("\"key\":\"{NOVEMBER}\""),
        &format!("\"key\":\"{LEAP}\""),
    );
    std::fs::write(&manifest, shared).unwrap();
    kept(&dir.join("ci-corpus"), LEAP, "3/2999", &today());
    let args = ["corpus", "--merge=ci-corpus", "--only=novemberHas30Days"];
    let merged = stdout(&proptastic(&dir, &args, &[]));
    assert!(merged.starts_with("merged 1 new input"), "{merged}");
}

#[test]
fn merge_copies_in_what_isnt_kept_by_name() {
    let dir = project("merge");
    kept_as_run(&dir);
    let ci = dir.join("ci-corpus");
    kept(&ci, NOVEMBER, "10/2999", &today());
    kept(&ci, NOVEMBER, "1234/2999", &today());
    kept(&ci, LEAP, "3/2999", &today());
    kept(&ci, "calendar.Elsewhere#holds()", "1/2999", &today());
    let merged = proptastic(&dir, &["corpus", "--merge=ci-corpus"], &[]);
    assert_eq!(merged.status.code(), Some(0), "{}", stderr(&merged));
    documented("merge", &stdout(&merged));
    assert_eq!(names(&dir, NOVEMBER).len(), 6);
    assert_eq!(names(&dir, LEAP).len(), 1);
    assert_eq!(names(&dir, "calendar.Elsewhere#holds()").len(), 1);
    let again = proptastic(&dir, &["corpus", "--merge=ci-corpus"], &[]);
    assert!(
        stdout(&again).starts_with("merged 0 new inputs from ci-corpus into 0 properties' corpora"),
        "{}",
        stdout(&again)
    );
    let missing = proptastic(&dir, &["corpus", "--merge=nowhere"], &[]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(stderr(&missing).starts_with("proptastic: --merge=nowhere names no directory"));
}

#[test]
fn prune_drops_orphans_rekeys_what_decodes_and_keeps_the_cover() {
    let dir = project("prune");
    kept_as_run(&dir);
    let root = dir.join(corpus::DIR);
    let small = kept(&root, NOVEMBER, "0/2999", &today());
    let matrix = dir.join("matrix.tsv");
    let ten = corpus::hash(&Choices::parse("10/2999").unwrap());
    let big = corpus::hash(&Choices::parse("1999/2999").unwrap());
    std::fs::write(
        &matrix,
        format!(
            "{NOVEMBER}\t{small}\tm1\tcaught\tfresh\n{NOVEMBER}\t{small}\tm2\tpassed\tfresh\n\
             {NOVEMBER}\t{ten}\tm1\tcaught\tfresh\n{NOVEMBER}\t{ten}\tm2\tcaught\tfresh\n\
             {NOVEMBER}\t{big}\tm2\tcaught\tfresh\nshort line\n"
        ),
    )
    .unwrap();
    let pruned = proptastic(
        &dir,
        &["corpus", "--prune"],
        &[
            ("PROPTASTIC_CORPUS_MATRIX", "matrix.tsv"),
            ("FAKE_DECODES", "3/2999"),
            ("FAKE_DOMAIN", &today()),
        ],
    );
    assert_eq!(pruned.status.code(), Some(0), "{}", stderr(&pruned));
    documented("prune", &stdout(&pruned));
    assert_eq!(
        stderr(&pruned),
        "proptastic: running the properties with stale inputs, to keep those that still decode: \
         ./gradlew test --rerun --tests calendar.CalendarTest.novemberHas30Days\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("host-env.txt")).unwrap(),
        "0 true\n"
    );
    let left = names(&dir, NOVEMBER);
    assert_eq!(left.len(), 3, "{left:?}");
    assert!(left.contains(&format!("{ten}.txt")));
    assert!(!left.contains(&format!("{small}.txt")));
    assert!(!root.join("id.leap-years").exists());
    let again = proptastic(&dir, &["corpus", "--prune"], &[]);
    assert!(
        stdout(&again).contains("no entry was stale"),
        "{}",
        stdout(&again)
    );
    assert!(stdout(&again).contains("no minimal cover: it needs a mutastic run"));
    let unread = proptastic(
        &dir,
        &["corpus", "--prune"],
        &[("PROPTASTIC_CORPUS_MATRIX", "gone.tsv")],
    );
    assert_eq!(unread.status.code(), Some(2));
    assert!(stderr(&unread).contains("couldn't read PROPTASTIC_CORPUS_MATRIX, gone.tsv"));
}

#[test]
fn prune_holds_each_property_to_its_cap() {
    let dir = project("cap");
    let root = dir.join(corpus::DIR);
    for year in 0..20 {
        kept(&root, LEAP, &format!("{year}/2999"), &today());
    }
    let pruned = proptastic(&dir, &["corpus", "--prune"], &[]);
    assert_eq!(pruned.status.code(), Some(0), "{}", stderr(&pruned));
    assert!(
        stdout(&pruned).contains("each property holds at most 16; 4 past it dropped"),
        "{}",
        stdout(&pruned)
    );
    let left = names(&dir, LEAP);
    assert_eq!(left.len(), 16);
    assert!(left.contains(&format!(
        "{}.txt",
        corpus::hash(&Choices::parse("0/2999").unwrap())
    )));
    assert!(!left.contains(&format!(
        "{}.txt",
        corpus::hash(&Choices::parse("19/2999").unwrap())
    )));
}

#[test]
fn the_cap_keeps_the_cover_and_the_cover_only_what_the_corpus_has() {
    let dir = project("cover");
    let root = dir.join(corpus::DIR);
    for year in 0..20 {
        kept(&root, LEAP, &format!("{year}/2999"), &today());
    }
    let hash = |year: u32| corpus::hash(&Choices::parse(&format!("{year}/2999")).unwrap());
    let (last, before) = (hash(19), hash(18));
    std::fs::write(
        dir.join("matrix.tsv"),
        format!(
            "{LEAP}\t0000000000000000\tm1\tcaught\tfresh\n{LEAP}\t0000000000000000\tm2\tcaught\tfresh\n\
             {LEAP}\t{last}\tm1\tcaught\tfresh\n{LEAP}\t{last}\tm2\tcaught\tfresh\n\
             {LEAP}\t{before}\tm1\tcaught\tfresh\n"
        ),
    )
    .unwrap();
    let pruned = proptastic(
        &dir,
        &["corpus", "--prune"],
        &[("PROPTASTIC_CORPUS_MATRIX", "matrix.tsv")],
    );
    assert_eq!(pruned.status.code(), Some(0), "{}", stderr(&pruned));
    let said = stdout(&pruned);
    assert!(
        said.contains("keeps 1 input that catches every mutant any entry caught; 1 dropped"),
        "{said}"
    );
    assert!(
        said.contains("each property holds at most 16; 3 past it dropped"),
        "{said}"
    );
    let left = names(&dir, LEAP);
    assert_eq!(left.len(), 16);
    assert!(left.contains(&format!("{last}.txt")), "{left:?}");
    assert!(!left.contains(&format!("{before}.txt")), "{left:?}");
}

#[test]
fn a_corpus_turned_off_or_a_project_never_run_says_so() {
    let dir = project("off");
    let off = proptastic(&dir, &["corpus"], &[("PROPTASTIC_CORPUS", "off")]);
    assert_eq!(off.status.code(), Some(0));
    assert!(stdout(&off).starts_with("the corpus is off here"));
    std::fs::remove_dir_all(dir.join("build/proptastic")).unwrap();
    let never = proptastic(&dir, &["corpus"], &[]);
    assert_eq!(never.status.code(), Some(0));
    assert!(stdout(&never).starts_with("proptastic knows no property here yet"));
    assert!(stdout(&never).ends_with("the corpus is a cache; a fuzz run rebuilds it\n"));
}

#[test]
fn a_corpus_elsewhere_is_read_where_it_is() {
    let dir = project("elsewhere");
    kept(&dir.join("kept"), NOVEMBER, "10/2999", &today());
    let listed = proptastic(&dir, &["corpus"], &[("PROPTASTIC_CORPUS", "kept")]);
    assert!(
        stdout(&listed).contains("CalendarTest#novemberHas30Days           1 input"),
        "{}",
        stdout(&listed)
    );
    assert!(
        stdout(&listed).contains("  Corpus  kept\n"),
        "{}",
        stdout(&listed)
    );
}
