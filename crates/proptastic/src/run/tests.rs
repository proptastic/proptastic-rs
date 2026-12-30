use crate::source_line::after_line;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use proptastic_files::choices::Choices;
use proptastic_files::corpus;
use proptastic_files::counterexamples;
use proptastic_files::events::{self, Event};
use proptastic_files::id::compute;
use proptastic_files::manifest;

use super::*;
use crate::{assume, for_all};

/// A digit, one choice up to 9.
struct Digits;

impl Domain<u64> for Digits {
    fn draw(&self, source: &mut Source) -> u64 {
        source.choice(9)
    }
}

/// A fresh directory for one test's files: proptastic's at `dir/out`, the corpus at `dir/corpus`.
fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-files-run-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The settings `variables` give, the files going under `dir`.
fn settings(dir: &Path, variables: &[(&str, &str)]) -> Result<Settings, String> {
    let mut map: HashMap<String, String> = HashMap::from([
        (
            "PROPTASTIC_DIR".into(),
            dir.join("out").display().to_string(),
        ),
        (
            "PROPTASTIC_CORPUS".into(),
            dir.join("corpus").display().to_string(),
        ),
    ]);
    map.extend(
        variables
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string())),
    );
    Settings::read(&|name| map.get(name).cloned())
}

/// The id the properties in these tests have: the test binary's id and their test's thread's
/// name.
fn id() -> String {
    let binary = crate::binary::binary_id(&crate::binary::Seen::here(), file!()).unwrap();
    format!("{binary} {}", std::thread::current().name().unwrap())
}

/// The digits a property seeded 1 checks, under `variables`, failing on those `fails` says, and
/// how it ended.
fn checked(
    dir: &Path,
    variables: &[(&str, &str)],
    fails: impl Fn(u64) -> bool,
) -> (Vec<u64>, Result<(), String>) {
    let mut seen = Vec::new();
    let property = for_all(Digits)
        .seed(1)
        .tries(5)
        .allow("nondeterministic", "counts its checks");
    let ended = property.run(settings(dir, variables), |digit| {
        seen.push(digit);
        assert!(!fails(digit), "digit {digit}");
    });
    (seen, ended)
}

/// Where `checked`'s check fails: its `assert!`.
const CHECKED_AT: u32 = 78;

fn event(dir: &Path) -> Event {
    events::read(&dir.join("out"), &id()).unwrap().unwrap()
}

fn passed(dir: &Path) -> events::Passed {
    match event(dir) {
        Event::Passed(passed) => *passed,
        other => panic!("a pass: {other:?}"),
    }
}

fn failed(dir: &Path) -> events::Failed {
    match event(dir) {
        Event::Failed(failed) => *failed,
        other => panic!("a failure: {other:?}"),
    }
}

fn saved(dir: &Path) -> Option<counterexamples::Counterexample> {
    counterexamples::read(&dir.join("out"), &id()).unwrap()
}

/// The property's corpus directory under `dir`.
fn kept(dir: &Path) -> PathBuf {
    corpus::dir(&dir.join("corpus"), &id())
}

fn entries(dir: &Path) -> Vec<corpus::Entry> {
    corpus::read_kept(&kept(dir)).unwrap().entries
}

/// Puts entries with `choices` in the property's corpus, found under domains of `shape`.
fn keep(dir: &Path, shape: &str, choices: &[&str]) {
    for each in choices {
        let choices = Choices::parse(each).unwrap();
        corpus::add(&kept(dir), &choices, "", &corpus::fingerprint(shape)).unwrap();
    }
}

fn digits_shape() -> String {
    std::any::type_name::<Digits>().to_string()
}

/// A test in a module below another (decision 180): its events name it from its outermost module,
/// and its id, the stream's key, its corpus's key and its files' names are what they were.
mod inner {
    use super::*;

    #[test]
    fn keeps_size_deep() {
        let dir = scratch();
        let (seen, ended) = checked(&dir, &[], |digit| digit == 3);
        assert!(ended.is_err(), "{seen:?}");
        let binary = crate::binary::binary_id(&crate::binary::Seen::here(), file!()).unwrap();
        let id = format!("{binary} run::tests::inner::keeps_size_deep");
        assert_eq!(id, super::id());
        let failed = failed(&dir);
        assert_eq!(failed.stamp.property, "run::tests::inner::keeps_size_deep");
        let out = dir.join("out");
        assert_eq!(events::read_display_name(&out, &id).unwrap(), None);
        assert!(manifest::read_display_names(&out).unwrap().is_empty());
        let manifest = manifest::read(&dir.join("out")).unwrap().unwrap();
        let line = manifest.property(&id).unwrap();
        assert_eq!(line.class, format!("{binary} run::tests::inner"));
        assert_eq!(
            (line.method.as_str(), line.signature.as_str()),
            ("keeps_size_deep", "keeps_size_deep")
        );
        assert_eq!(line.key, id);
        let named = proptastic_files::name(&id);
        let event = events::file(&dir.join("out"), &id);
        assert_eq!(event.file_stem().unwrap().to_str(), Some(named.as_str()));
        assert!(event.is_file(), "{}", event.display());
        let saved = counterexamples::file(&dir.join("out"), &id);
        assert_eq!(saved.file_stem().unwrap().to_str(), Some(named.as_str()));
        assert!(saved.is_file(), "{}", saved.display());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_pass_writes_its_event() {
    let dir = scratch();
    let (seen, ended) = checked(&dir, &[], |_| false);
    assert_eq!((seen.len(), ended), (5, Ok(())));
    let passed = passed(&dir);
    assert_eq!(passed.stamp.edition, Edition::Rust);
    assert_eq!(passed.stamp.property, "run::tests::a_pass_writes_its_event");
    assert_eq!(passed.stamp.run, run_stamp());
    assert_eq!(passed.stamp.run.len(), 16);
    assert!(passed.stamp.started().is_some(), "{}", passed.stamp.started);
    assert_eq!((passed.tries, passed.discarded, passed.corpus), (5, 0, 0));
    assert_eq!(passed.seed, "0x1");
    assert_eq!(passed.profile, manifest::Profile::Local);
    let sure = passed.how_sure.unwrap();
    assert_eq!((sure.passed, sure.unit.as_str()), (5, "tries"));
    assert!((sure.bound - (1.0 - 0.05_f64.powf(0.2))).abs() < 1e-12);
    assert!(kept(&dir).join(corpus::DESCRIPTION).is_file());
}

#[test]
fn a_property_s_line_in_the_manifest_says_who_and_where_it_is() {
    let dir = scratch();
    checked(&dir, &[], |_| false).1.unwrap();
    let manifest = manifest::read(&dir.join("out")).unwrap().unwrap();
    assert_eq!(manifest.edition, Edition::Rust);
    let line = manifest.property(&id()).unwrap();
    assert_eq!(line.class, "proptastic run::tests");
    assert!(
        line.id.starts_with("proptastic run::tests::"),
        "{}",
        line.id
    );
    assert_eq!(
        line.method,
        "a_property_s_line_in_the_manifest_says_who_and_where_it_is"
    );
    assert_eq!(line.signature, line.method);
    assert_eq!(line.key, id());
    assert_eq!(line.domains, digits_shape());
    assert_eq!((line.seed.as_str(), line.seeded), ("0x1", Seeded::Chain));
    assert_eq!((line.tries, line.budget.as_deref()), (5, None));
    assert_eq!(line.at.as_ref().unwrap().path, file!());
    assert_eq!(line.task, None);
}

#[test]
fn the_manifest_says_the_seed_s_source_the_tries_and_the_budget() {
    let dir = scratch();
    let ran = |variables: &[(&str, &str)]| {
        let property = for_all(Digits).tries(7);
        property.run(settings(&dir, variables), |_| ()).unwrap();
        let manifest = manifest::read(&dir.join("out")).unwrap().unwrap();
        manifest.property(&id()).unwrap().clone()
    };
    let line = ran(&[("PROPTASTIC_SEED", "0xabc"), ("PROPTASTIC_BUDGET", "2s")]);
    assert_eq!(
        (line.seed.as_str(), line.seeded),
        ("0xabc", Seeded::Setting)
    );
    assert_eq!(line.budget.as_deref(), Some("2s"));
    let nightly = [
        ("PROPTASTIC_PROFILE", "nightly"),
        ("PROPTASTIC_BUDGET", "1500ms"),
    ];
    let line = ran(&nightly);
    assert_eq!(line.seeded, Seeded::Random);
    assert_eq!((line.tries, line.profile), (70, manifest::Profile::Nightly));
    assert_eq!(line.budget.as_deref(), Some("1500ms"));
    let line = ran(&[("PROPTASTIC_PROFILE", "pr")]);
    assert_eq!((line.tries, line.profile), (7, manifest::Profile::Pr));
}

#[test]
fn with_events_off_no_event_or_manifest_line_is_written() {
    let dir = scratch();
    let off = [("PROPTASTIC_EVENTS", "false")];
    assert!(checked(&dir, &off, |digit| digit >= 3).1.is_err());
    assert!(!dir.join("out").join(manifest::FILE).exists());
    assert!(!dir.join("out").join(events::DIR).exists());
    assert!(saved(&dir).is_some());
}

#[test]
fn with_events_off_a_failure_with_no_counterexample_writes_none() {
    let dir = scratch();
    let off = [("PROPTASTIC_EVENTS", "false")];
    let ended = for_all(crate::integers::<u32>())
        .tries(3)
        .allow("filter", "this is the run that gives up")
        .run(settings(&dir, &off), |_| crate::assume(false));
    assert!(ended.unwrap_err().contains("gave up"));
    assert!(!dir.join("out").join(events::DIR).exists());
}

#[test]
fn a_failure_whose_event_can_t_be_written_doesn_t_say_it_was_saved() {
    let dir = scratch();
    let events = dir.join("out").join(events::DIR);
    std::fs::create_dir_all(dir.join("out")).unwrap();
    std::fs::write(&events, "a file where the events' directory goes").unwrap();
    let failure = checked(&dir, &[], |digit| digit >= 3).1.unwrap_err();
    assert!(failure.contains("failed at: "), "{failure}");
    assert!(!failure.contains("saved: "), "{failure}");
    assert!(saved(&dir).is_some());
}

#[test]
fn a_failure_saves_its_input_with_an_id_and_writes_its_event() {
    let dir = scratch();
    let (seen, ended) = checked(&dir, &[], |digit| digit >= 3);
    let failure = ended.unwrap_err();
    let saved = saved(&dir).unwrap();
    // Shrunk from the digit found to the least that fails.
    assert_eq!(saved.choices.text(), "3/9");
    assert_eq!(saved.seed, 1);
    let id = saved.id.unwrap();
    assert_eq!(id, compute(&self::id(), "3/9"));
    let failed = failed(&dir);
    assert_eq!(failed.id.as_deref(), Some(id.as_str()));
    let found = seen.iter().position(|&digit| digit >= 3).unwrap();
    assert_eq!(seen[found], 8);
    let tries = found as u64 + 1;
    assert_eq!((failed.tries, failed.discarded), (Some(tries), Some(0)));
    assert_eq!(failed.shrink_steps, Some(2));
    assert_eq!(failed.from_corpus, Some(false));
    assert_eq!(failed.seed.as_deref(), Some("0x1"));
    assert_eq!((failed.shrunk, failed.flaky), (true, false));
    assert_eq!(failed.example, None);
    let message = "digit 3";
    let digit = 3;
    assert_eq!(failed.assertion.as_deref(), Some(message));
    assert_eq!(
        after_line(&failure, "tests.rs"),
        format!("{message}\n\n{}", failed.rendered)
    );
    let events = events::file(&dir.join("out"), &self::id());
    assert_eq!(
        failed.rendered,
        format!(
            "{name} failed after {} (seed 0x1)\n  shrunk counterexample: {digit}\n                 pin \
             it: .example({digit}_u64)\n              failed at: {}:{CHECKED_AT}:9\n                  \
             saved: {}",
            counted(tries, "try", "tries"),
            file!(),
            events.display(),
            name = std::thread::current()
                .name()
                .unwrap()
                .rsplit("::")
                .next()
                .unwrap(),
        )
    );
    assert_eq!(failed.counterexample.text, digit.to_string());
    let value = events::Drawn {
        name: None,
        text: digit.to_string(),
    };
    assert_eq!(failed.counterexample.values, [value]);
    assert_eq!(failed.pin, Some(format!(".example({digit}_u64)")));
    let at = manifest::At {
        path: file!().into(),
        line: CHECKED_AT,
    };
    assert_eq!(failed.location, Some(at));
    assert_eq!(failed.statistics, Some(BTreeMap::new()));
    assert!(failed.duration_ms.is_some());
    // Not recorded unless asked.
    assert_eq!(entries(&dir), []);
}

#[test]
fn the_saved_counterexample_runs_first_then_goes_once_it_passes() {
    let dir = scratch();
    let (_, ended) = checked(&dir, &[], |digit| digit >= 3);
    assert!(ended.is_err());
    let id = failed(&dir).id;
    let (again, ended) = checked(&dir, &[], |digit| digit >= 3);
    // The shrunk digit, first, then replayed and shrunk again.
    assert_eq!(again[..2], [3, 3]);
    assert!(ended.unwrap_err().contains(
        "\n\nthe_saved_counterexample_runs_first_then_goes_once_it_passes failed on its saved \
         counterexample (seed 0x1)\n  shrunk counterexample: "
    ));
    let failed = failed(&dir);
    assert_eq!((failed.id, failed.tries), (id, Some(0)));
    let (fixed, ended) = checked(&dir, &[], |_| false);
    assert_eq!((fixed.len(), fixed[0]), (6, 3));
    assert_eq!(ended, Ok(()));
    assert_eq!(saved(&dir), None);
}

/// The tries the manifest's line for this test's property says.
fn manifest_tries(dir: &Path) -> u64 {
    let manifest = manifest::read(&dir.join("out")).unwrap().unwrap();
    manifest.property(&id()).unwrap().tries
}

#[test]
fn a_saved_counterexample_failing_again_still_writes_the_manifest_line() {
    let below_3 = |digit: u64| assert!(digit < 3, "digit {digit}");
    let dir = scratch();
    let tried = |tries| {
        let property = for_all(Digits).seed(1).tries(tries);
        property.run(settings(&dir, &[]), below_3)
    };
    assert!(tried(5).is_err());
    let again = tried(9).unwrap_err();
    assert!(
        again.contains("failed on its saved counterexample"),
        "{again}"
    );
    assert_eq!(manifest_tries(&dir), 9);
}

#[test]
fn with_replay_off_nothing_is_replayed_or_saved_but_the_id_is_said() {
    let dir = scratch();
    let off = [("PROPTASTIC_REPLAY", "false")];
    let (first, _) = checked(&dir, &[], |digit| digit >= 3);
    let (again, ended) = checked(&dir, &off, |digit| digit >= 3);
    assert_eq!(again, first);
    assert!(ended.is_err());
    let kept = saved(&dir).unwrap();
    assert_eq!(kept.id, failed(&dir).id);
    std::fs::remove_file(&kept.file).unwrap();
    checked(&dir, &off, |digit| digit >= 3).1.unwrap_err();
    assert_eq!(saved(&dir), None);
    let failed = failed(&dir);
    let digit = &failed.counterexample.text;
    assert_eq!(failed.id, Some(compute(&id(), &format!("{digit}/9"))));
}

#[test]
fn a_failing_example_writes_its_event_and_saves_nothing() {
    let dir = scratch();
    let property = for_all(Digits).example(1).example(4).via("issue 12");
    let line = line!() + 1;
    let ended = property.run(settings(&dir, &[]), |digit| assert_ne!(digit, 4, "four"));
    let failure = ended.unwrap_err();
    let failed = failed(&dir);
    assert_eq!(failed.example, Some(2));
    assert_eq!((failed.id, failed.tries), (None, None));
    // The check's line leads, from where it panicked (decision 191).
    let (source, message) = failure
        .split("\n\n")
        .next()
        .unwrap()
        .split_once('\n')
        .unwrap();
    assert_eq!(
        source,
        format!("↳ assert_ne!(digit, 4, \"four\")   tests.rs:{line}")
    );
    assert_eq!(failed.assertion.as_deref(), Some(message));
    let events = events::file(&dir.join("out"), &id());
    assert!(
        failed.rendered.ends_with(&format!(
            "failed on example 2 of 2 (via \"issue 12\")\n  counterexample: 4\n       failed at: \
             {}:{}:59\n           saved: {}",
            file!(),
            line,
            events.display()
        )),
        "{}",
        failed.rendered
    );
    assert_eq!(failed.counterexample.text, "4");
    assert_eq!((failed.pin, failed.location.unwrap().line), (None, line));
    assert_eq!(saved(&dir), None);
    // As in Java, a property that fails on an example isn't recorded in the manifest.
    assert!(manifest::read(&dir.join("out")).unwrap().is_none());
}

#[test]
fn corpus_entries_run_first_and_count_among_the_tries() {
    let dir = scratch();
    keep(&dir, &digits_shape(), &["7/9", "8/9"]);
    let (seen, ended) = checked(&dir, &[], |_| false);
    assert_eq!(ended, Ok(()));
    assert_eq!((seen.len(), &seen[..2]), (5, &[7, 8][..]));
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.corpus), (5, 2));
    assert_eq!(passed.how_sure.unwrap().passed, 3);
}

#[test]
fn in_the_pr_profile_or_a_replay_every_entry_runs_then_the_tries() {
    let dir = scratch();
    keep(&dir, &digits_shape(), &["7/9", "8/9"]);
    let (seen, _) = checked(&dir, &[("PROPTASTIC_PROFILE", "pr")], |_| false);
    assert_eq!((seen.len(), &seen[..2]), (7, &[7, 8][..]));
    let (seen, _) = checked(&dir, &[("PROPTASTIC_TRIES", "0")], |_| false);
    assert_eq!(seen, [7, 8]);
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.corpus), (2, 2));
    assert_eq!(passed.how_sure, None);
}

#[test]
fn a_random_draw_an_entry_ran_isn_t_run_again() {
    let dir = scratch();
    let every: Vec<String> = (0..=9).map(|digit| format!("{digit}/9")).collect();
    let every: Vec<&str> = every.iter().map(String::as_str).collect();
    keep(&dir, &digits_shape(), &every);
    let (seen, ended) = checked(&dir, &[("PROPTASTIC_TRIES", "20")], |_| false);
    assert_eq!(ended, Ok(()));
    assert_eq!(seen, (0..=9).collect::<Vec<_>>());
    assert_eq!(passed(&dir).tries, 10);
}

/// A digit, counting how many it draws.
struct Counted(std::cell::Cell<u32>);

impl Domain<u64> for Counted {
    fn draw(&self, source: &mut Source) -> u64 {
        self.0.set(self.0.get() + 1);
        source.choice(9)
    }
}

#[test]
fn draws_that_find_nothing_new_stop_ten_times_the_tries_over() {
    let dir = scratch();
    let every: Vec<String> = (0..=9).map(|digit| format!("{digit}/9")).collect();
    let every: Vec<&str> = every.iter().map(String::as_str).collect();
    keep(&dir, std::any::type_name::<Counted>(), &every);
    let counted = Counted(std::cell::Cell::new(0));
    let property = for_all(&counted).seed(1);
    let pr = [("PROPTASTIC_PROFILE", "pr"), ("PROPTASTIC_TRIES", "3")];
    property.run(settings(&dir, &pr), |_| ()).unwrap();
    // The 10 entries, then 131 draws an entry ran: one more than ten times the 13 tries; then the
    // 10 values the pass counts to say it could check them all.
    assert_eq!(counted.0.get(), 10 + 131 + 10);
    assert_eq!(passed(&dir).tries, 10);
}

#[test]
fn an_entry_that_fails_is_said_to_be_from_the_corpus() {
    let dir = scratch();
    keep(&dir, &digits_shape(), &["7/9"]);
    let (seen, ended) = checked(&dir, &[], |digit| digit == 7);
    assert_eq!(seen[0], 7);
    assert!(
        ended
            .unwrap_err()
            .contains("failed after 1 try (seed 0x1)\n  shrunk counterexample: 7\n")
    );
    let failed = failed(&dir);
    assert_eq!((failed.from_corpus, failed.tries), (Some(true), Some(1)));
}

#[test]
fn a_recorded_failure_is_added_to_the_corpus() {
    let dir = scratch();
    let record = [("PROPTASTIC_CORPUS_RECORD", "true")];
    checked(&dir, &record, |digit| digit >= 3).1.unwrap_err();
    let found = entries(&dir);
    // The input as shrunk.
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].choices.text(), "3/9");
    assert_eq!(found[0].input, "3");
    assert!(!found[0].stale_under(&corpus::fingerprint(&digits_shape())));
    // A saved counterexample failing again isn't added again.
    std::fs::remove_file(kept(&dir).join(format!("{}.txt", found[0].hash))).unwrap();
    checked(&dir, &record, |digit| digit >= 3).1.unwrap_err();
    assert_eq!(entries(&dir), []);
    // Nor is anything kept with no corpus.
    let off = [
        ("PROPTASTIC_CORPUS_RECORD", "true"),
        ("PROPTASTIC_CORPUS", "off"),
        ("PROPTASTIC_REPLAY", "false"),
    ];
    checked(&dir, &off, |digit| digit >= 3).1.unwrap_err();
    assert_eq!(entries(&dir), []);
}

#[test]
fn a_stale_entry_that_still_decodes_is_rekeyed_when_asked() {
    let dir = scratch();
    keep(&dir, "older domains", &["7/9", "7/5", "7/9 1/9"]);
    let fresh = |variables: &[(&str, &str)]| -> Vec<String> {
        checked(&dir, variables, |_| false).1.unwrap();
        let fingerprint = corpus::fingerprint(&digits_shape());
        let found = entries(&dir);
        let fresh = found
            .iter()
            .filter(|entry| !entry.stale_under(&fingerprint));
        fresh
            .map(|entry| entry.choices.text().to_string())
            .collect()
    };
    assert_eq!(fresh(&[]), [] as [String; 0]);
    assert_eq!(fresh(&[("PROPTASTIC_CORPUS_REKEY", "true")]), ["7/9"]);
}

/// A digit that isn't 5: a 5 is discarded.
struct NotFive;

impl Domain<u64> for NotFive {
    fn draw(&self, source: &mut Source) -> u64 {
        let digit = source.choice(9);
        assume(digit != 5);
        digit
    }
}

#[test]
fn choices_decode_when_they_draw_the_same_and_nothing_discards_them() {
    let choices = |text| Choices::parse(text).unwrap();
    assert!(decodes(&NotFive, &choices("4/9")));
    assert!(!decodes(&NotFive, &choices("5/9")));
    assert!(!decodes(&NotFive, &choices("4/8")));
    assert!(!decodes(&NotFive, &choices("")));
    assert!(!decodes(&NotFive, &choices("4/9 1/9")));
}

#[test]
fn a_mutant_s_run_records_what_each_entry_caught() {
    let dir = scratch();
    keep(&dir, &digits_shape(), &["2/9", "7/9"]);
    keep(&dir, "older domains", &["9/9"]);
    let record = dir.join("matrix.tsv");
    let mutant = [
        ("PROPTASTIC_CORPUS_MATRIX", record.to_str().unwrap()),
        ("PROPTASTIC_MUTANT", "m1234abcd"),
    ];
    let (seen, ended) = checked(&dir, &mutant, |digit| digit == 7);
    assert_eq!(seen[..5], [2, 7, 9, 2, 7]);
    assert!(ended.is_err());
    let key = id();
    let line = |text, against, stale| {
        let hash = corpus::hash(&Choices::parse(text).unwrap());
        format!("{key}\t{hash}\tm1234abcd\t{against}\t{stale}\n")
    };
    assert_eq!(
        std::fs::read_to_string(&record).unwrap(),
        line("2/9", "passed", "fresh")
            + &line("7/9", "caught", "fresh")
            + &line("9/9", "passed", "stale")
    );
}

#[test]
fn a_discarded_entry_is_recorded_as_discarded() {
    let dir = scratch();
    keep(&dir, std::any::type_name::<NotFive>(), &["5/9"]);
    let record = dir.join("matrix.tsv");
    let mutant = [
        ("PROPTASTIC_CORPUS_MATRIX", record.to_str().unwrap()),
        ("PROPTASTIC_MUTANT", "m1"),
    ];
    let property = for_all(NotFive).seed(1).tries(2);
    property.run(settings(&dir, &mutant), |_| ()).unwrap();
    let written = std::fs::read_to_string(&record).unwrap();
    assert!(written.ends_with("\tm1\tdiscarded\tfresh\n"), "{written}");
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.corpus), (2, 1));
    assert!(passed.discarded >= 1, "{}", passed.discarded);
    assert_eq!(passed.how_sure.unwrap().passed, 1);
}

#[test]
fn a_mutant_s_record_needs_its_file_its_mutant_and_entries() {
    let dir = scratch();
    let record = dir.join("matrix.tsv");
    let file = record.to_str().unwrap();
    let both = [
        ("PROPTASTIC_CORPUS_MATRIX", file),
        ("PROPTASTIC_MUTANT", "m1"),
    ];
    checked(&dir, &both, |_| false).1.unwrap();
    assert!(!record.exists());
    keep(&dir, &digits_shape(), &["2/9"]);
    checked(&dir, &both[..1], |_| false).1.unwrap();
    checked(&dir, &both[1..], |_| false).1.unwrap();
    let off = [both[0], both[1], ("PROPTASTIC_CORPUS", "off")];
    checked(&dir, &off, |_| false).1.unwrap();
    assert!(!record.exists());
}

#[test]
fn a_seed_is_the_chain_s_then_the_setting_s_then_fresh() {
    let chain = Seeding::of(Some(1), Some(2));
    assert_eq!((chain.seed, chain.seeded), (1, Seeded::Chain));
    let setting = Seeding::of(None, Some(2));
    assert_eq!((setting.seed, setting.seeded), (2, Seeded::Setting));
    assert_eq!(Seeding::of(None, None).seeded, Seeded::Random);
    assert_ne!(Seeding::of(None, None).seed, Seeding::of(None, None).seed);
}

#[test]
fn a_budget_is_said_as_java_says_it() {
    assert_eq!(said(Duration::from_secs(2)), "2s");
    assert_eq!(said(Duration::from_secs(120)), "120s");
    assert_eq!(said(Duration::from_millis(1_500)), "1500ms");
    assert_eq!(said(Duration::ZERO), "0s");
}

#[test]
fn how_sure_is_bounded_at_95_percent_confidence() {
    assert!((how_sure(1, Unit::Tries).bound - 0.95).abs() < 1e-12);
    assert!((how_sure(100, Unit::Runs).bound - 0.029_513_9).abs() < 1e-6);
    assert_eq!(how_sure(100, Unit::ThreadedRuns).unit, "threadedRuns");
}

#[test]
fn the_profiles_are_written_as_the_files_say_them() {
    assert_eq!(profile(Profile::Local), manifest::Profile::Local);
    assert_eq!(profile(Profile::Pr), manifest::Profile::Pr);
    assert_eq!(profile(Profile::Nightly), manifest::Profile::Nightly);
}

#[test]
fn with_shrinking_off_the_input_found_is_saved_and_said() {
    let dir = scratch();
    let off = [("PROPTASTIC_SHRINK", "false")];
    let (seen, ended) = checked(&dir, &off, |digit| digit >= 3);
    let found = seen.iter().position(|&digit| digit >= 3).unwrap();
    // The try, then its replay, and nothing after.
    assert_eq!((seen.len(), seen[found]), (found + 2, 5));
    assert_eq!(saved(&dir).unwrap().choices.text(), "5/9");
    let failed = failed(&dir);
    assert_eq!((failed.shrunk, failed.flaky), (false, false));
    assert_eq!(failed.shrink_steps, Some(0));
    let failure = ended.unwrap_err();
    assert!(after_line(&failure, "tests.rs").starts_with("digit 5\n\n"));
}

/// The line a flaky failure warns with.
const FLAKY_LINE: &str = "\n  ! flaky: the same input passed and failed, so the result depends on \
                          more than the input:\n    time, shared state, threads or iteration \
                          order. A pinned example will be flaky too.";

/// A property over digits seeded 1 whose check fails only on its first call, under `variables`.
fn fails_once(dir: &Path, variables: &[(&str, &str)]) -> Result<(), String> {
    let mut calls = 0;
    for_all(Digits)
        .seed(1)
        .tries(5)
        .run(settings(dir, variables), |digit| {
            calls += 1;
            assert!(calls > 1, "digit {digit}");
        })
}

#[test]
fn a_flaky_failure_is_said_saved_as_found_and_not_shrunk() {
    let dir = scratch();
    let failure = fails_once(&dir, &[]).unwrap_err();
    let name = "a_flaky_failure_is_said_saved_as_found_and_not_shrunk";
    let header = format!(
        "digit 2\n\n{name} failed on try 1, then passed when that input ran again (seed 0x1)\n  \
         counterexample: 2\n"
    );
    assert!(
        after_line(&failure, "tests.rs").starts_with(&header),
        "{failure}"
    );
    assert!(failure.contains(FLAKY_LINE), "{failure}");
    assert_eq!(saved(&dir).unwrap().choices.text(), "2/9");
    let failed = failed(&dir);
    assert_eq!((failed.shrunk, failed.flaky), (false, true));
    assert_eq!((failed.shrink_steps, failed.tries), (Some(0), Some(1)));
    // The saved counterexample, run again, fails once more, then passes.
    let failure = fails_once(&dir, &[]).unwrap_err();
    let header = format!(
        "\n\n{name} failed on its saved counterexample, then passed when it ran again (seed 0x1)\n"
    );
    assert!(failure.contains(&header), "{failure}");
    assert!(failure.contains(FLAKY_LINE), "{failure}");
    assert!(
        failed
            .rendered
            .contains("! flaky: the same input passed and failed")
    );
}

#[test]
fn a_shrunk_failure_s_event_counts_its_steps() {
    let dir = scratch();
    let property = for_all(crate::integers::<u32>()).seed(1);
    let ended = property.run(settings(&dir, &[]), |n| assert!(n < 1000, "{n}"));
    let failure = ended.unwrap_err();
    assert!(after_line(&failure, "tests.rs").starts_with("1000\n\n"));
    let failed = failed(&dir);
    assert!(failed.shrunk);
    assert!(failed.shrink_steps > Some(1), "{:?}", failed.shrink_steps);
    assert_eq!(saved(&dir).unwrap().choices.text(), "1000/4294967295");
}

#[test]
fn with_no_tries_a_discarded_entry_draws_nothing_at_random() {
    let dir = scratch();
    keep(&dir, std::any::type_name::<NotFive>(), &["5/9", "7/9"]);
    let mut seen = Vec::new();
    let replay = [("PROPTASTIC_TRIES", "0")];
    let property = for_all(NotFive).seed(1);
    let ended = property.run(settings(&dir, &replay), |digit| seen.push(digit));
    assert_eq!((ended, seen), (Ok(()), vec![7]));
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.discarded, passed.corpus), (1, 1, 2));
}

mod budget;
mod explored;
mod judged;
mod replayed;
mod unnamed;

/// The digits a property with no seed in its chain checks under `variables`, failing on those
/// `fails` says: how it ended.
fn unseeded(dir: &Path, variables: &[(&str, &str)], fails: impl Fn(u64) -> bool) -> String {
    let property = for_all(Digits).tries(5);
    let ended = property.run(settings(dir, variables), |digit| {
        assert!(!fails(digit), "digit {digit}");
    });
    ended.unwrap_err()
}

/// The command that runs this test alone, as the run tells it from where the tests run.
fn this_test() -> String {
    let seen = crate::binary::Seen::here();
    let identity = Identity::of(
        std::thread::current().name(),
        None,
        crate::binary::binary_id(&seen, file!()).as_deref(),
        std::panic::Location::caller(),
    )
    .unwrap();
    crate::rerun::command(&identity, None, seen.nextest.is_some()).unwrap()
}

#[test]
fn a_failure_and_its_event_end_with_the_rerun_line() {
    let dir = scratch();
    let seed = [("PROPTASTIC_SEED", "0x1")];
    let failure = unseeded(&dir, &seed, |digit| digit >= 3);
    let line = format!("PROPTASTIC_SEED=0x1 {}", this_test());
    assert!(failure.contains(&format!(" rerun: {line}\n")), "{failure}");
    assert_eq!(failed(&dir).rerun, Some(line));
    let cli = [
        ("PROPTASTIC_SEED", "0x1"),
        ("PROPTASTIC_COMMANDS", "proptastic"),
    ];
    let failure = unseeded(&dir, &cli, |digit| digit >= 3);
    let line = format!("proptastic run --only='{}' --seed=0x1", id());
    assert!(failure.contains(&format!(" rerun: {line}\n")), "{failure}");
    assert_eq!(failed(&dir).rerun, Some(line));
    // A seed in the chain wins over the line's, so there's none.
    checked(&dir, &cli, |digit| digit >= 3).1.unwrap_err();
    assert_eq!(failed(&dir).rerun, None);
}

#[test]
fn for_an_agent_a_failure_leads_with_its_verdict() {
    let dir = scratch();
    let agent = [("PROPTASTIC_AGENT", "on")];
    let failure = checked(&dir, &agent, |digit| digit >= 3).1.unwrap_err();
    let tries = failed(&dir).tries.unwrap();
    let verdict = format!(
        "proptastic: FAIL · a property failed after {} · seed 0x1\nrules: ",
        counted(tries, "try", "tries")
    );
    assert!(failure.starts_with(&verdict), "{failure}");
    assert!(failure.ends_with(">>"), "{failure}");
    assert!(failure.contains(&failed(&dir).rendered));
    let again = checked(&dir, &agent, |digit| digit >= 3).1.unwrap_err();
    let saved = "proptastic: FAIL · a property failed on its saved counterexample · seed 0x1\n";
    assert!(again.starts_with(saved), "{again}");
    // Plain for an agent, whatever colour is asked for.
    let coloured = [("PROPTASTIC_AGENT", "1"), ("PROPTASTIC_COLOR", "always")];
    let failure = checked(&dir, &coloured, |digit| digit >= 3).1.unwrap_err();
    assert!(!failure.contains('\u{1b}'), "{failure}");
}

#[test]
fn in_colour_the_failure_is_painted_and_its_event_is_not() {
    let dir = scratch();
    let always = [("PROPTASTIC_COLOR", "always")];
    let failure = checked(&dir, &always, |digit| digit >= 3).1.unwrap_err();
    let rendered = failed(&dir).rendered;
    assert!(!rendered.contains('\u{1b}'), "{rendered}");
    let stripped = crate::colour::stripped(&failure);
    assert_eq!(
        after_line(&stripped, "tests.rs"),
        format!("digit 3\n\n{rendered}")
    );
    assert!(failure.contains("\u{1b}[1;31mfailed\u{1b}[0m"), "{failure}");
    let plain = checked(&dir, &[], |digit| digit >= 3).1.unwrap_err();
    assert!(!plain.contains('\u{1b}'), "{plain}");
}

/// The lines `PROPTASTIC_LOG` names, split at their tabs, with the microseconds taken out.
fn logged(file: &Path) -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(file).unwrap();
    text.lines()
        .map(|line| {
            let mut fields: Vec<String> = line.split('\t').map(str::to_string).collect();
            assert!(fields[7].parse::<u64>().is_ok(), "{line}");
            fields[7] = "µs".into();
            fields
        })
        .collect()
}

#[test]
fn each_run_appends_its_line_to_the_log() {
    let dir = scratch();
    let file = dir.join("runs.tsv");
    let log = file.display().to_string();
    let logging = [("PROPTASTIC_LOG", log.as_str())];
    checked(&dir, &logging, |_| false).1.unwrap();
    keep(&dir, "other domains", &["7/9", "2/9"]);
    keep(&dir, &digits_shape(), &["8/9"]);
    let found = checked(&dir, &logging, |digit| digit == 7).1.unwrap_err();
    assert!(found.contains("shrunk counterexample: 7"), "{found}");
    let recorded = [
        ("PROPTASTIC_LOG", log.as_str()),
        ("PROPTASTIC_CORPUS", "off"),
        ("PROPTASTIC_REPLAY", "false"),
        ("PROPTASTIC_CORPUS_RECORD", "true"),
    ];
    let (seen, ended) = checked(&dir, &recorded, |digit| digit >= 3);
    ended.unwrap_err();
    let tries = seen.iter().position(|&digit| digit >= 3).unwrap() + 1;
    let entry = entries(&dir)
        .into_iter()
        .find(|entry| entry.choices.text() == "7/9")
        .unwrap();
    let by = format!("corpus:{}", entry.hash);
    assert_eq!(
        logged(&file),
        [
            log_line(["-", "passed", "5", "0", "-", "0", "0"]),
            // The entries run fewer choices first, then smaller: 2, then 7.
            log_line(["-", "failed", "2", "2", &by, "3", "2"]),
            log_line([
                "recording",
                "failed",
                &tries.to_string(),
                "0",
                "random",
                "0",
                "0"
            ]),
        ]
    );
}

/// A line this test's property logs, its class, signature and key its own, from what's said of
/// it and how it ran: whether it records, how it ended, its tries and corpus entries among them,
/// where a failing one came from, and its corpus's entries and stale ones.
fn log_line(fields: [&str; 7]) -> Vec<String> {
    let [recording, outcome, tries, corpus, by, entries, stale] = fields;
    let thread = std::thread::current();
    let name = thread.name().unwrap().rsplit("::").next().unwrap();
    let class = format!("{} run::tests", id().split_once(' ').unwrap().0);
    let key = id();
    [
        &class, name, recording, outcome, tries, corpus, by, "µs", &key, entries, stale,
    ]
    .map(str::to_string)
    .to_vec()
}

#[test]
fn a_failing_try_is_logged_by_where_it_came_from() {
    let entry = corpus::Entry {
        hash: "0123456789abcdef".into(),
        choices: Choices::parse("1/9").unwrap(),
        domain: String::new(),
        input: String::new(),
    };
    let entries = [
        entry.clone(),
        corpus::Entry {
            hash: "f".repeat(16),
            ..entry
        },
    ];
    assert_eq!(said_by(By::Corpus, &entries, 1), "corpus:0123456789abcdef");
    assert_eq!(
        said_by(By::Corpus, &entries, 2),
        format!("corpus:{}", "f".repeat(16))
    );
    assert_eq!(said_by(By::Every, &entries, 2), "every");
    assert_eq!(said_by(By::Targeted, &[], 0), "targeted");
    assert_eq!(said_by(By::Random, &[], 0), "random");
}

#[cfg(feature = "zones")]
#[test]
fn a_failure_in_a_region_zone_names_the_tzdb_and_a_replay_under_another_says_so() {
    use jiff::civil::DateTime;

    use crate::date_times;
    use crate::domains::is_region;
    use crate::zones::{tzdb, zones};

    let dir = scratch();
    let run = || {
        for_all(date_times::<DateTime>().in_zones(zones()))
            .seed(1)
            .run(settings(&dir, &[]), |at| {
                assert!(!is_region(at.time_zone()), "in a region zone");
            })
    };
    let failure = run().unwrap_err();
    // The pin line is wide, so the facts stack: the tzdb between the counterexample and the pin.
    let facts = format!(
        "  shrunk counterexample:\n    2001-01-01T00:00Z[Europe/London]\n  tzdb:\n    \
         {}\n  pin it:\n",
        tzdb()
    );
    assert!(failure.contains(&facts), "{failure}");
    let file = saved(&dir).unwrap();
    assert_eq!(file.tzdb.as_deref(), Some(tzdb()));
    let text = std::fs::read_to_string(&file.file).unwrap();
    assert!(text.ends_with(&format!("\ntzdb={}\n", tzdb())), "{text}");
    assert!(!run().unwrap_err().contains("! saved under"));
    let older = text.replace(&format!("tzdb={}", tzdb()), "tzdb=1999z");
    std::fs::write(&file.file, older).unwrap();
    let again = run().unwrap_err();
    let warning = format!(
        "\n  ! saved under tzdb 1999z, replayed under {}: a zone's rules may have changed, and \
         with them the value its choices draw",
        tzdb()
    );
    assert!(again.contains(&warning), "{again}");
}

#[cfg(feature = "jiff")]
#[test]
fn a_failure_in_fixed_offsets_names_no_tzdb() {
    use jiff::civil::DateTime;
    use jiff::tz::Offset;

    use crate::{date_times, offsets};

    let dir = scratch();
    let failure = for_all(date_times::<DateTime>().in_zones(offsets::<Offset>()))
        .seed(1)
        .run(settings(&dir, &[]), |_| -> () { panic!("any") })
        .unwrap_err();
    assert!(!failure.contains("tzdb:"), "{failure}");
    assert_eq!(saved(&dir).unwrap().tzdb, None);
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
