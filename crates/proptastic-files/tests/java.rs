//! What the Java library left after one run, read through the crate as the CLI will: the
//! manifest, each property's event and counterexample, and the corpus. The files are the library's
//! own, made at proptastic 292e4a4 by `tests/fixtures/java/SortProperties.java`, run by Gradle
//! with `PROPTASTIC_COMMANDS=proptastic` and `PROPTASTIC_CORPUS_RECORD=true`: one property
//! passes, one passes on its examples alone, one fails on a pinned example, and two find a
//! counterexample, one of them keeping its corpus under its own `.id`. Each file and folder named
//! after a property was renamed, its contents as they were, to the name the library gives it since
//! the contract's decision 90 ([`proptastic_files::name`]).

use std::path::PathBuf;

use proptastic_files::corpus;
use proptastic_files::counterexamples;
use proptastic_files::events::{self, Event};
use proptastic_files::id;
use proptastic_files::manifest::{self, At, Edition, Profile, Seeded};
use proptastic_files::time::Instant;

fn project() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/java")
}

fn dir() -> PathBuf {
    project().join("build/proptastic")
}

const SMALL: &str = "com.example.SortProperties#smallNumbersOnly()";
const OWN_ID: &str = "com.example.SortProperties#keptUnderItsOwnId()";

#[test]
fn the_manifest_names_each_property_and_where_its_for_all_is() {
    let manifest = manifest::read(&dir()).unwrap().unwrap();
    assert_eq!(manifest.edition, Edition::Java);
    let ids: Vec<&str> = manifest.properties.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            OWN_ID,
            "com.example.SortProperties#passesOnExamplesAlone()",
            SMALL,
            "com.example.SortProperties#sortKeepsSize()",
        ],
        "in order of id; the property that failed on its example never reached its tries"
    );
    let small = manifest.property(SMALL).unwrap();
    assert_eq!(small.method, "smallNumbersOnly");
    assert_eq!(small.seeded, Seeded::Random);
    assert_eq!(small.profile, Profile::Local);
    assert_eq!(
        small.at,
        Some(At {
            path: "com/example/SortProperties.java".into(),
            line: 28
        })
    );
    assert_eq!(manifest.property(OWN_ID).unwrap().key, "id.sum.small");
}

#[test]
fn a_found_counterexample_has_one_id_in_its_file_and_its_event() {
    let manifest = manifest::read(&dir()).unwrap().unwrap();
    for property in [SMALL, OWN_ID] {
        let saved = counterexamples::read(&dir(), property).unwrap().unwrap();
        let Some(Event::Failed(failed)) = events::read(&dir(), property).unwrap() else {
            panic!("{property} failed");
        };
        let written = saved.id.clone().unwrap();
        assert_eq!(failed.id.as_deref(), Some(written.as_str()));
        assert_eq!(id::compute(property, saved.choices.text()), written);
        assert_eq!(saved.id_or_computed("renamed#since()"), written);
        assert_eq!(failed.seed.as_deref(), Some(saved.seed_text().as_str()));
        assert_eq!(
            saved.seed_text(),
            manifest.property(property).unwrap().seed,
            "the run that found it"
        );
        assert!(failed.rerun.unwrap().starts_with("proptastic run --only='"));
    }
    let all = counterexamples::read_all(&dir()).unwrap();
    assert_eq!(all.counterexamples.len(), 2);
    assert_eq!(all.refused, vec![]);
    assert_eq!(
        counterexamples::read(&dir(), "com.example.SortProperties#sortKeepsSize()").unwrap(),
        None
    );
}

#[test]
fn every_event_is_one_runs_and_says_how_it_ended() {
    let all = events::read_all(&dir()).unwrap();
    assert_eq!(all.len(), 5);
    let runs: std::collections::BTreeSet<&str> = all
        .iter()
        .map(|event| event.stamp().unwrap().run.as_str())
        .collect();
    assert_eq!(runs.len(), 1, "one test process");
    let before = Instant::parse("2026-12-03T03:56:14.900Z").unwrap();
    let after = Instant::parse("2026-12-03T03:56:16Z").unwrap();
    assert!(all.iter().all(|event| event.started_since(before)));
    assert!(!all.iter().any(|event| event.started_since(after)));
    let pinned = "com.example.SortProperties#pinnedExampleFails()";
    let Some(Event::Failed(failed)) = events::read(&dir(), pinned).unwrap() else {
        panic!("it failed on its example");
    };
    assert_eq!((failed.example, failed.id), (Some(1), None));
    let sorts = "com.example.SortProperties#sortKeepsSize()";
    let Some(Event::Passed(passed)) = events::read(&dir(), sorts).unwrap() else {
        panic!("it passed");
    };
    assert_eq!(passed.how_sure.unwrap().unit, "tries");
    assert_eq!(passed.targets.unwrap()[""], 28.0);
}

#[test]
fn the_corpus_is_each_propertys_key_with_its_entries_hashed_and_fingerprinted() {
    let manifest = manifest::read(&dir()).unwrap().unwrap();
    let root = project().join(corpus::DIR);
    let kept = corpus::read(&root).unwrap();
    assert_eq!(kept.len(), 4);
    for property in &manifest.properties {
        let dir = corpus::dir(&root, &property.key);
        let Some(found) = kept.iter().find(|kept| kept.dir == dir) else {
            continue;
        };
        let described = found.property.clone().unwrap();
        assert_eq!(described.key, property.key);
        assert_eq!(described.shape, property.domains);
        assert_eq!(described.domain, corpus::fingerprint(&property.domains));
        for entry in &found.entries {
            assert_eq!(entry.hash, corpus::hash(&entry.choices));
            assert!(!entry.stale_under(&described.domain));
        }
    }
    let own = corpus::read_kept(&corpus::dir(&root, "id.sum.small")).unwrap();
    assert_eq!(own.entries[0].input, "xs = [0, 0, 0]");
    let saved = counterexamples::read(&dir(), OWN_ID).unwrap().unwrap();
    assert_eq!(
        own.entries[0].choices, saved.choices,
        "the counterexample, kept"
    );
}
