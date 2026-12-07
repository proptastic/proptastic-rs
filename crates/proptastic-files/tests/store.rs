//! The library's store held to the contract's golden ids and names, as the CLI's readers are
//! (`goldenIds`, E23): a counterexample saved through it is written with the golden id, and read
//! back with it; a corpus entry added through it is the golden file. The library saves through
//! these writers, so this holds what it saves.
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::PathBuf;

use proptastic_files::choices::Choices;
use proptastic_files::{corpus, counterexamples};
use serde_json::Value;

fn golden(list: &str) -> Vec<Value> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    contract["counterexamples"][list]["golden"]
        .as_array()
        .unwrap()
        .clone()
}

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-store-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_counterexample_saved_has_its_golden_id() {
    let dir = scratch("ids");
    let ids = golden("ids");
    assert!(ids.len() >= 3, "{ids:?}");
    for each in ids {
        let property = text(&each, "property");
        let choices = Choices::parse(text(&each, "choices")).unwrap();
        let saved = counterexamples::save(&dir, property, 0, &choices, None).unwrap();
        assert_eq!(saved.id.as_deref(), Some(text(&each, "id")), "{each}");
        let read = counterexamples::read(&dir, property).unwrap().unwrap();
        assert_eq!(read.id.as_deref(), Some(text(&each, "id")), "{each}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_corpus_entry_added_has_its_golden_name() {
    let dir = scratch("names");
    let names = golden("corpusNames");
    assert!(names.len() >= 3, "{names:?}");
    for each in names {
        let choices = Choices::parse(text(&each, "choices")).unwrap();
        assert!(corpus::add(&dir, &choices, "", "3f1c").unwrap(), "{each}");
        assert!(dir.join(text(&each, "name")).is_file(), "{each}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
