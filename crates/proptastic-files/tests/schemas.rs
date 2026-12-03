//! The readers are held to the schemas in proptastic's contract, `proptastic.events/v1` and
//! `proptastic.manifest/v1`. `tests/schema` keeps a copy of each, whose SHA-256 must be the one
//! the pinned contract gives (`contract/v1.json`'s `schemas`), so moving the pin past a schema's
//! change fails here until the copy, and the readers, follow it.
//!
//! The schemas are open, as within v1 events and the manifest only gain fields. Here they're
//! closed: every object schema that lists its properties takes no others, but the events' top
//! level, whose fields are its reasons' (`allOf`), and an event's `reason` must be one of those
//! the schema knows. So a fixture with a field or reason the schema doesn't know fails, and so
//! does one that the readers would read without keeping a field: each fixture is read, written
//! back, and must be what it was.
//!
//! The fixtures are the Java library's own files (`tests/fixtures/java`, made by
//! `SortProperties.java` there at proptastic 292e4a4), and events written by hand for what that
//! run didn't reach: a model followed, threads, a flaky counterexample from the corpus, and the
//! CLI's `run-failed`.
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use proptastic_files::events::{self, Event};
use proptastic_files::manifest;
use serde_json::{Map, Value};
use sha2::Digest;

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

fn contract() -> Value {
    json(&here().join("../../contract/v1.json"))
}

fn schema(name: &str) -> Value {
    json(&here().join(format!("tests/schema/{name}-v1.json")))
}

/// The reasons the events schema knows: those its `allOf` keys a `then` on.
fn reasons(schema: &Value) -> Vec<Value> {
    schema["allOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|branch| branch["if"]["properties"]["reason"]["const"].clone())
        .collect()
}

/// `schema`, closed: each object schema that lists its properties takes no others, unless it
/// already says what others it takes, or is the top level and its fields are its branches'.
fn closed(mut schema: Value) -> Value {
    let reasons = reasons_if_events(&schema);
    close(&mut schema, true);
    if let Some(reasons) = reasons {
        schema["properties"]["reason"]["enum"] = Value::Array(reasons);
    }
    schema
}

fn reasons_if_events(schema: &Value) -> Option<Vec<Value>> {
    schema.get("allOf").map(|_| reasons(schema))
}

fn close(node: &mut Value, top: bool) {
    match node {
        Value::Object(fields) => {
            let object = fields.get("type") == Some(&Value::from("object"));
            let opened = top && fields.contains_key("allOf");
            if object
                && fields.contains_key("properties")
                && !fields.contains_key("additionalProperties")
                && !opened
            {
                fields.insert("additionalProperties".into(), Value::Bool(false));
            }
            fields.values_mut().for_each(|value| close(value, false));
        }
        Value::Array(items) => items.iter_mut().for_each(|item| close(item, false)),
        _ => {}
    }
}

fn validator(name: &str) -> jsonschema::Validator {
    jsonschema::validator_for(&closed(schema(name))).unwrap()
}

fn errors(validator: &jsonschema::Validator, value: &Value) -> Vec<String> {
    validator
        .iter_errors(value)
        .map(|error| format!("{} at {}", error, error.instance_path))
        .collect()
}

fn java() -> PathBuf {
    here().join("tests/fixtures/java/build/proptastic")
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    found.sort();
    found
}

/// Every event fixture: the Java library's, then those written by hand.
fn event_fixtures() -> Vec<PathBuf> {
    let mut all = files(&java().join("events"));
    all.extend(files(&here().join("tests/fixtures/events")));
    all
}

/// `value` without its null fields, at any depth, and its numbers as numbers, not text: an absent
/// optional field and a null one read the same, and so do `1` and `1.0`.
fn without_nulls(value: &Value) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(_, value)| !value.is_null())
                .map(|(key, value)| (key.clone(), without_nulls(value)))
                .collect::<Map<_, _>>(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_nulls).collect()),
        Value::Number(number) => Value::from(number.as_f64()),
        other => other.clone(),
    }
}

/// The event as the reader keeps it, written back with its schema and reason.
fn written_back(event: &Event) -> Value {
    let (reason, mut value) = match event {
        Event::Passed(passed) => ("property-passed", serde_json::to_value(passed).unwrap()),
        Event::Failed(failed) => ("property-failed", serde_json::to_value(failed).unwrap()),
        Event::RunFailed(failed) => ("run-failed", serde_json::to_value(failed).unwrap()),
        Event::Other { reason } => panic!("a fixture's reason is one the reader knows: {reason}"),
    };
    let fields = value.as_object_mut().unwrap();
    fields.insert("schema".into(), events::SCHEMA.into());
    fields.insert("reason".into(), reason.into());
    value
}

#[test]
fn the_schemas_are_the_contracts() {
    let contract = contract();
    for name in ["events", "manifest"] {
        let copy = std::fs::read(here().join(format!("tests/schema/{name}-v1.json"))).unwrap();
        let hash = format!("{:x}", sha2::Sha256::digest(&copy));
        assert_eq!(
            hash,
            contract["schemas"][name]["sha256"].as_str().unwrap(),
            "tests/schema/{name}-v1.json isn't the pinned contract's {name} schema: copy it from \
             proptastic's {} at the pin, and bring the readers to it",
            contract["schemas"][name]["file"].as_str().unwrap()
        );
    }
}

#[test]
fn every_event_fixture_is_the_closed_schemas_and_read_whole() {
    let validator = validator("events");
    let fixtures = event_fixtures();
    assert!(fixtures.len() >= 10, "{fixtures:?}");
    for fixture in fixtures {
        let value = json(&fixture);
        let wrong = errors(&validator, &value);
        assert!(wrong.is_empty(), "{fixture:?}: {wrong:#?}");
        let text = std::fs::read_to_string(&fixture).unwrap();
        let event = events::parse(&text).unwrap();
        assert_eq!(
            without_nulls(&written_back(&event)),
            without_nulls(&value),
            "{fixture:?}: the reader doesn't keep every field"
        );
    }
}

#[test]
fn the_fixtures_reach_every_field_the_schema_has() {
    let schema = schema("events");
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for fixture in event_fixtures() {
        let value = json(&fixture);
        let reason = value["reason"].as_str().unwrap().to_string();
        for key in value.as_object().unwrap().keys() {
            seen.insert((reason.clone(), key.clone()));
        }
    }
    let defs = [
        ("property-passed", "propertyPassed"),
        ("property-failed", "propertyFailed"),
        ("run-failed", "runFailed"),
    ];
    for (reason, def) in defs {
        for key in schema["$defs"][def]["properties"]
            .as_object()
            .unwrap()
            .keys()
        {
            assert!(
                seen.contains(&(reason.to_string(), key.clone())),
                "no {reason} fixture has `{key}`, so nothing checks that the reader keeps it"
            );
        }
    }
}

#[test]
fn closing_the_schema_turns_away_a_field_or_reason_it_doesnt_know() {
    let validator = validator("events");
    let mut extra = json(&java().join("events/com.example.SortProperties#sortKeepsSize__.json"));
    extra["howSure"]["later"] = Value::Bool(true);
    assert!(!errors(&validator, &extra).is_empty());
    let mut extra = json(&java().join("events/com.example.SortProperties#sortKeepsSize__.json"));
    extra["later"] = Value::Bool(true);
    assert!(!errors(&validator, &extra).is_empty());
    let later = here().join("tests/fixtures/unknown/a-later-reason.json");
    assert!(!errors(&validator, &json(&later)).is_empty());
    // Yet the reader reads it, as the schema asks: a later v1 may add a reason.
    let text = std::fs::read_to_string(&later).unwrap();
    assert_eq!(
        events::parse(&text).unwrap(),
        Event::Other {
            reason: "property-skipped".into()
        }
    );
}

#[test]
fn the_java_manifest_is_the_closed_schemas_and_read_whole() {
    let validator = validator("manifest");
    let file = java().join(manifest::FILE);
    let value = json(&file);
    let wrong = errors(&validator, &value);
    assert!(wrong.is_empty(), "{wrong:#?}");
    let mut extra = value.clone();
    extra["properties"][0]["later"] = Value::Bool(true);
    assert!(!errors(&validator, &extra).is_empty());
    let read = manifest::read(&java()).unwrap().unwrap();
    assert_eq!(serde_json::to_value(&read).unwrap(), value);
    let schema = schema("manifest");
    let fields = schema["$defs"]["property"]["properties"]
        .as_object()
        .unwrap();
    let kept: BTreeSet<&String> = value["properties"][0].as_object().unwrap().keys().collect();
    assert_eq!(kept, fields.keys().collect(), "the fixture has every field");
}
