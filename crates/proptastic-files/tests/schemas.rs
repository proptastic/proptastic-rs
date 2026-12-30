//! The readers are held to the schemas in proptastic's contract, `proptastic.events/v1`,
//! `proptastic.manifest/v1` and `proptastic.proposals/v1`, and the proposals' writer too.
//! `tests/schema` keeps a copy of every schema of the contract's, whose SHA-256 must be the one the
//! pinned contract gives (`contract/v1.json`'s `schemas`), so moving the pin past a schema's change
//! fails here until the copy, and the readers, follow it.
//!
//! The schemas are open, as within v1 events and the manifest only gain fields. Here they're
//! closed: every object schema that lists its properties takes no others, but the events' top
//! level, whose fields are its reasons' (`allOf`), and an event's `reason` must be one of those
//! the schema knows. So a fixture with a field or reason the schema doesn't know fails, and so
//! does one that the readers would read without keeping a field: each fixture is read, written
//! back, and must be what it was. The proposals' schema is closed as well, so what the writer
//! writes carries the keys it asks for, in their forms, and no others.
//!
//! The fixtures are the Java library's own files (`tests/fixtures/java`, made by
//! `SortProperties.java` there at proptastic 292e4a4), the C# library's (`tests/fixtures/csharp`,
//! made by `SortTests.cs` there at proptastic-dotnet 39736ae), and events written by hand for what
//! those runs didn't reach: a model followed, threads, a flaky counterexample from the corpus, and
//! the CLI's `run-failed`, once it has chosen an edition and before (decision 68).
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use proptastic_files::events::{self, Event};
use proptastic_files::manifest::{self, At};
use proptastic_files::proposals::{self, Proposal};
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

fn csharp() -> PathBuf {
    here().join("tests/fixtures/csharp/bin/proptastic")
}

/// Every event fixture: the Java library's, the C# library's, then those written by hand.
fn event_fixtures() -> Vec<PathBuf> {
    let mut all = files(&java().join("events"));
    all.extend(files(&csharp().join("events")));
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

/// The event on `line` as its reader keeps it, written back with its schema and reason.
fn written_back(line: &str) -> Value {
    let (reason, mut value) = match &events::parse(line).unwrap() {
        Event::Other { reason } if reason == "property-inconclusive" => {
            let ended = events::inconclusive(line).unwrap().unwrap();
            (
                "property-inconclusive",
                serde_json::to_value(ended).unwrap(),
            )
        }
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
    for name in contract["schemas"].as_object().unwrap().keys() {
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
        let mut back = written_back(&text);
        if let Some(name) = events::display_name(&text).unwrap() {
            back["displayName"] = name.into();
        }
        if let Some(token) = events::token(&text).unwrap() {
            back["token"] = token.into();
        }
        assert_eq!(
            without_nulls(&back),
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
        ("property-inconclusive", "propertyInconclusive"),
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
    let mut extra =
        json(&java().join("events/com.example.SortProperties_sortKeepsSize__-f666ef52.json"));
    extra["howSure"]["later"] = Value::Bool(true);
    assert!(!errors(&validator, &extra).is_empty());
    let mut extra =
        json(&java().join("events/com.example.SortProperties_sortKeepsSize__-f666ef52.json"));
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
    assert_eq!(written_back_with(&read, &java()), value);
}

/// The C# library's manifest, whose fields it writes as null where it has no value: read whole,
/// an absent field and a null one alike.
#[test]
fn the_csharp_manifest_is_the_closed_schemas_and_read_whole() {
    let validator = validator("manifest");
    let value = json(&csharp().join(manifest::FILE));
    let wrong = errors(&validator, &value);
    assert!(wrong.is_empty(), "{wrong:#?}");
    let read = manifest::read(&csharp()).unwrap().unwrap();
    assert_eq!(read.edition, manifest::Edition::Csharp);
    assert_eq!(
        without_nulls(&written_back_with(&read, &csharp())),
        without_nulls(&value)
    );
}

/// The manifest as the readers keep it, `read` and the display names in `dir`'s, written back.
fn written_back_with(read: &manifest::Manifest, dir: &Path) -> Value {
    let names = manifest::read_display_names(dir).unwrap();
    let mut value = serde_json::to_value(read).unwrap();
    for property in value["properties"].as_array_mut().unwrap() {
        if let Some(name) = names.get(property["id"].as_str().unwrap()) {
            property["displayName"] = name.clone().into();
        }
    }
    value
}

/// A manifest a later library wrote, under Gradle's `test` and `docsTest`, which has every field
/// the schema names, `task` (decision 75) and `displayName` (decision 180) among them: read whole,
/// and written back the same.
#[test]
fn a_manifest_with_the_task_is_the_closed_schemas_and_read_whole() {
    let validator = validator("manifest");
    let dir = here().join("tests/fixtures/gradle");
    let value = json(&dir.join(manifest::FILE));
    let wrong = errors(&validator, &value);
    assert!(wrong.is_empty(), "{wrong:#?}");
    let read = manifest::read(&dir).unwrap().unwrap();
    assert_eq!(written_back_with(&read, &dir), value);
    assert_eq!(read.properties[0].task.as_deref(), Some("docsTest"));
    let names = manifest::read_display_names(&dir).unwrap();
    assert_eq!(
        names.get(&read.properties[0].id).map(String::as_str),
        Some("the docs hold")
    );
    assert_eq!(names.get(&read.properties[1].id), None);
    let schema = schema("manifest");
    let fields = schema["$defs"]["property"]["properties"]
        .as_object()
        .unwrap();
    let kept: BTreeSet<&String> = value["properties"][0].as_object().unwrap().keys().collect();
    assert_eq!(kept, fields.keys().collect(), "the fixture has every field");
}

/// One proposal as `example --propose` makes it, with a line break in its counterexample.
fn proposed(at: Option<At>) -> Proposal {
    Proposal {
        id: "c4f1a2b9e".into(),
        property: "com.example.StackTest#popUndoesPush()".into(),
        code: at
            .as_ref()
            .map(|_| "forAll(commands())".into())
            .unwrap_or_default(),
        at,
        pin: ".example(List.of(push(1), pop()))".into(),
        counterexample: "push(1)\npop() = 'one'".into(),
        found: "fuzz".into(),
        when: "2026-12-02T21:24:13.120Z".into(),
        seed: "0x4ccaeb5ee21ede08".into(),
        reason: "a pop after a push, as the bug report had it".into(),
    }
}

/// The proposals file's text as the document it reads as, each proposal's keys as the text has
/// them and the values as the reader reads them; and each proposal's keys in the text's order.
fn as_document(text: &str) -> (Value, Vec<Vec<String>>) {
    let read = proposals::parse(text).unwrap();
    let mut keys: Vec<Vec<String>> = Vec::new();
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let line = line.trim_start();
        if line.starts_with("- ") {
            keys.push(Vec::new());
        }
        let key = line.trim_start_matches("- ").split_once(':').unwrap().0;
        if let Some(last) = keys.last_mut() {
            last.push(key.to_string());
        }
    }
    let items = read.iter().zip(&keys).map(|(proposal, keys)| {
        let at = proposal
            .at
            .as_ref()
            .map(|at| format!("{}:{}", at.path, at.line));
        let fields = keys.iter().map(|key| {
            let value = match key.as_str() {
                "id" => proposal.id.clone(),
                "property" => proposal.property.clone(),
                "at" => at.clone().unwrap(),
                "code" => proposal.code.clone(),
                "pin" => proposal.pin.clone(),
                "counterexample" => proposal.counterexample.clone(),
                "found" => proposal.found.clone(),
                "when" => proposal.when.clone(),
                "seed" => proposal.seed.clone(),
                "reason" => proposal.reason.clone(),
                other => panic!("the writer wrote a key the reader doesn't know: {other}"),
            };
            (key.clone(), Value::from(value))
        });
        Value::Object(fields.collect())
    });
    let document = serde_json::json!({ "proposals": items.collect::<Vec<_>>() });
    (document, keys)
}

/// The proposal's keys in the order the schema's text lists them, which is the order they're
/// written in (decision 68): `serde_json` keeps an object's keys sorted, so it's read from the text.
fn schemas_order() -> Vec<String> {
    let raw = std::fs::read_to_string(here().join("tests/schema/proposals-v1.json")).unwrap();
    let def = &raw[raw.find("\"proposal\": {").unwrap()..];
    let schema = schema("proposals");
    let mut keys: Vec<(usize, String)> = schema["$defs"]["proposal"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(|key| (def.find(&format!("\"{key}\": {{")).unwrap(), key.clone()))
        .collect();
    keys.sort();
    keys.into_iter().map(|(_, key)| key).collect()
}

#[test]
fn what_the_proposals_writer_writes_is_the_closed_schemas() {
    let validator = validator("proposals");
    let at = At {
        path: "com/example/StackTest.java".into(),
        line: 21,
    };
    let written = proposals::write(&[proposed(Some(at)), proposed(None)]).unwrap();
    let (document, keys) = as_document(&written);
    let wrong = errors(&validator, &document);
    assert!(wrong.is_empty(), "{written}\n{wrong:#?}");
    assert_eq!(keys[0], schemas_order(), "every key, in the schema's order");
    let second = &document["proposals"][1];
    assert!(second.get("at").is_none() && second.get("code").is_none());
    let mut wrong_id = document.clone();
    wrong_id["proposals"][0]["id"] = "C4F1A2B9E".into();
    assert!(!errors(&validator, &wrong_id).is_empty());
    let mut no_reason = document;
    no_reason["proposals"][0]
        .as_object_mut()
        .unwrap()
        .remove("reason");
    assert!(!errors(&validator, &no_reason).is_empty());
}

/// A report the CLI wrote on proptastic's `sample-maven` (its project's directory put as
/// `/work/sample-maven`), the second of two runs, so it compares with the first: the closed
/// schema's, each property's event the events schema's.
#[test]
fn the_sample_mavens_report_is_the_closed_schemas() {
    let report = json(&here().join("tests/fixtures/report/report.json"));
    let wrong = errors(&validator("report"), &report);
    assert!(wrong.is_empty(), "{wrong:#?}");
    let events = validator("events");
    for property in report["properties"].as_array().unwrap() {
        let wrong = errors(&events, &property["event"]);
        assert!(wrong.is_empty(), "{}: {wrong:#?}", property["id"]);
    }
    let mut extra = report.clone();
    extra["properties"][0]["coverage"] = Value::from(1);
    assert!(!errors(&validator("report"), &extra).is_empty());
    assert_eq!(report["changes"]["fixed"], Value::Array(Vec::new()));
}
