use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use proptastic_files::choices::Choices;
use proptastic_files::corpus;

use super::*;

fn files(variables: &[(&str, &str)]) -> Files {
    let map: HashMap<&str, &str> = variables.iter().copied().collect();
    let settings = Settings::read(&|name| map.get(name).map(|value| (*value).to_string())).unwrap();
    let at = std::panic::Location::caller();
    let identity = Identity::of(Some("cart::total"), None, Some("shop"), at).unwrap();
    Files::of(&settings, &identity, "u64")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn the_files_go_to_proptastic_dir_else_the_target_directory() {
    assert_eq!(
        files(&[("PROPTASTIC_DIR", "/out")]).dir,
        PathBuf::from("/out")
    );
    assert_eq!(files(&[]).dir.file_name().unwrap(), "proptastic");
}

#[test]
fn with_no_corpus_there_are_no_entries_and_nothing_is_kept() {
    let dir = scratch("no-corpus");
    let off = files(&[
        ("PROPTASTIC_CORPUS", "off"),
        ("PROPTASTIC_CORPUS_REKEY", "true"),
    ]);
    assert_eq!(off.entries(), []);
    assert_eq!(off.stale(), []);
    assert!(!off.measures());
    let entry = corpus::entry("e", "choices=0/1\n").unwrap();
    off.rekey(&entry);
    off.add(&Choices::parse("0/1").unwrap(), "0");
    off.measured(&[(&entry, Against::Caught)]);
    assert!(!dir.exists());
}

#[test]
fn only_a_rekeying_run_finds_the_stale_entries() {
    let dir = scratch("stale");
    let root = dir.display().to_string();
    let kept = corpus::dir(&dir, "shop cart::total");
    corpus::add(&kept, &Choices::parse("1/1").unwrap(), "", "older").unwrap();
    corpus::add(
        &kept,
        &Choices::parse("0/1").unwrap(),
        "",
        &corpus::fingerprint("u64"),
    )
    .unwrap();
    let plain = files(&[("PROPTASTIC_CORPUS", &root)]);
    assert_eq!(plain.entries().len(), 2);
    assert_eq!(plain.stale(), []);
    let rekeying = files(&[
        ("PROPTASTIC_CORPUS", &root),
        ("PROPTASTIC_CORPUS_REKEY", "true"),
    ]);
    let stale = rekeying.stale();
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].choices.text(), "1/1");
    rekeying.rekey(&stale[0]);
    assert_eq!(rekeying.stale(), []);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_run_s_stamp_is_drawn_once() {
    assert_eq!(run_stamp(), run_stamp());
    assert_eq!(run_stamp().len(), 16);
    assert!(run_stamp().bytes().all(|b| b.is_ascii_hexdigit()));
}

#[test]
fn a_start_is_written_in_utc_to_the_millisecond() {
    let started = UNIX_EPOCH + Duration::from_millis(1_796_270_175_007);
    assert_eq!(written(started), "2026-12-03T03:56:15.007Z");
    assert_eq!(written(UNIX_EPOCH - Duration::from_secs(1)), "");
}

/// The pinned contract, `contract/v1.json` at the repository's root.
fn contract() -> serde_json::Value {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

fn text(value: &serde_json::Value) -> &str {
    value.as_str().unwrap()
}

/// The files of the property whose id is `id`, as `.id(…)` names one, under `variables`.
fn named(id: &str, variables: &[(&str, &str)]) -> Files {
    let map: HashMap<&str, &str> = variables.iter().copied().collect();
    let settings = Settings::read(&|name| map.get(name).map(|value| (*value).to_string())).unwrap();
    let at = std::panic::Location::caller();
    let identity = Identity::of(None, Some(id), None, at).unwrap();
    Files::of(&settings, &identity, "u64")
}

/// Each golden id is the one the library's store gives the counterexample it saves, and keeps
/// when it saves the same choices again (the `goldenIds` binding, E23; decisions 52 and 67).
#[test]
fn each_golden_id_is_the_one_the_store_saves() {
    let dir = scratch("golden-ids");
    let root = dir.display().to_string();
    for golden in contract()["counterexamples"]["ids"]["golden"]
        .as_array()
        .unwrap()
    {
        let files = named(text(&golden["property"]), &[("PROPTASTIC_DIR", &root)]);
        let choices = Choices::parse(text(&golden["choices"])).unwrap();
        assert_eq!(
            files.save(1, &choices, None),
            golden["id"],
            "{}",
            golden["what"]
        );
        assert_eq!(
            files.save(2, &choices, None),
            golden["id"],
            "kept: {}",
            golden["what"]
        );
        assert_eq!(
            files.saved().unwrap().choices,
            choices,
            "{}",
            golden["what"]
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Each golden corpus entry goes in the file its name says when the library's store adds it
/// (decision 58), so an upgrade, or another edition, renames none.
#[test]
fn each_golden_corpus_name_is_the_file_the_store_adds() {
    let dir = scratch("golden-corpus");
    let root = dir.display().to_string();
    let variables = [
        ("PROPTASTIC_CORPUS", root.as_str()),
        ("PROPTASTIC_CORPUS_RECORD", "true"),
    ];
    let files = named("k", &variables);
    for golden in contract()["counterexamples"]["corpusNames"]["golden"]
        .as_array()
        .unwrap()
    {
        files.add(&Choices::parse(text(&golden["choices"])).unwrap(), "x");
        let added = corpus::dir(&dir, "id.k").join(text(&golden["name"]));
        assert!(added.is_file(), "{}: {}", golden["what"], added.display());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Each golden name is the one every store of the library names its property's file or folder
/// by (decision 90): its saved counterexample's, its event's and its corpus's, each as the
/// contract's `uses` place it. The fourth use, fuzz's, is the CLI's.
#[test]
fn each_golden_name_is_every_stores() {
    let contract = contract();
    let uses: HashMap<&str, &str> = contract["names"]["uses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|used| (text(&used["store"]), text(&used["path"])))
        .collect();
    let dir = scratch("golden-names");
    let corpus = dir.join(".proptastic").join("corpus");
    let (root, kept) = (dir.display().to_string(), corpus.display().to_string());
    let variables = [
        ("PROPTASTIC_DIR", root.as_str()),
        ("PROPTASTIC_CORPUS", &kept),
    ];
    let at = std::panic::Location::caller();
    for golden in contract["names"]["golden"].as_array().unwrap() {
        let property = text(&golden["property"]);
        let placed = |store: &str| dir.join(uses[store].replace("<name>", text(&golden["name"])));
        let map: HashMap<&str, &str> = variables.iter().copied().collect();
        let settings = Settings::read(&|name| map.get(name).map(|v| (*v).to_string())).unwrap();
        let identity = Identity::of(Some(property), None, None, at).unwrap();
        let files = Files::of(&settings, &identity, "u64");
        files.save(1, &Choices::parse("0/1").unwrap(), None);
        assert!(placed("counterexamples").is_file(), "{}", golden["what"]);
        assert_eq!(
            files.event_file(),
            Some(placed("events")),
            "{}",
            golden["what"]
        );
        files.entries();
        assert!(placed("corpus").is_dir(), "{}", golden["what"]);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
