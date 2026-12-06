//! What a property leaves, as a test binary runs it: in a child process, under libtest, with the
//! settings in its environment. The manifest and the events are held to the contract's schemas,
//! closed, as the readers in `proptastic-files` are; the files go where the `files` binding says;
//! and test processes running at once each keep their line in the manifest.

use std::path::{Path, PathBuf};
use std::process::Command;

use proptastic::{Domain, Source, Steps, for_all, steps, target};
use proptastic_files::counterexamples;
use proptastic_files::events::{self, Event};
use proptastic_files::manifest;
use serde_json::Value;

/// A digit, one choice up to 9.
struct Digits;

impl Domain<u64> for Digits {
    fn draw(&self, source: &mut Source) -> u64 {
        source.choice(9)
    }
}

/// A fresh directory for one case's files.
#[cfg(test)]
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The ignored test `name` run alone in a child process, under `variables` and no other
/// `PROPTASTIC_*` setting, and no `CARGO_TARGET_DIR`, so the binary's path says where the files go.
#[cfg(test)]
fn child(name: &str, variables: &[(&str, &str)]) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args([name, "--exact", "--ignored", "--test-threads=1"]);
    for (key, _) in std::env::vars_os() {
        let key_text = key.to_string_lossy();
        if key_text.starts_with("PROPTASTIC_") || key_text == "CARGO_TARGET_DIR" {
            command.env_remove(key);
        }
    }
    command.env("PROPTASTIC_CORPUS", "off");
    command.envs(variables.iter().copied());
    command
}

#[cfg(test)]
fn ran(name: &str, variables: &[(&str, &str)]) -> bool {
    child(name, variables).output().unwrap().status.success()
}

#[test]
#[ignore = "run by a pass and a failure leave files the schemas take, in a child process"]
fn passes() {
    for_all(Digits)
        .seed(1)
        .tries(5)
        .check(|digit| target((digit, "digit")));
}

#[test]
#[ignore = "run by a pass and a failure leave files the schemas take, in a child process"]
fn fails() {
    for_all((Digits, Digits))
        .seed(1)
        .check(|(digit, _)| assert!(digit < 3, "digit {digit}"));
}

#[test]
#[ignore = "run by a failing example leaves an event the schema takes, in a child process"]
fn fails_on_an_example() {
    for_all(Digits).example(4).check(|digit| assert!(digit < 3));
}

/// A counter's steps: up by a digit, and never past 20.
#[cfg(test)]
fn counting() -> Steps<u64> {
    steps(|| 0_u64)
        .step("up", Digits, |count: &mut u64, digit| *count += digit)
        .invariant("at most 20", |count| *count <= 20)
}

#[test]
#[ignore = "run by stateful tests leave events the schema takes, in a child process"]
fn steps_pass() {
    for_all(counting().when(|count| *count < 10))
        .seed(1)
        .tries(5)
        .check();
}

#[test]
#[ignore = "run by stateful tests leave events the schema takes, in a child process"]
fn steps_fail() {
    for_all(counting()).seed(1).check();
}

/// The schema `name` in the copy `proptastic-files` checks against the pinned contract, closed:
/// each object schema that lists its properties takes no others, but the events' top level.
#[cfg(test)]
fn validator(name: &str) -> jsonschema::Validator {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../proptastic-files/tests/schema/{name}-v1.json"));
    let mut schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    close(&mut schema, true);
    jsonschema::validator_for(&schema).unwrap()
}

#[cfg(test)]
fn close(node: &mut Value, top: bool) {
    match node {
        Value::Object(fields) => {
            let listed = fields.get("type") == Some(&Value::from("object"))
                && fields.contains_key("properties")
                && !fields.contains_key("additionalProperties");
            if listed && !(top && fields.contains_key("allOf")) {
                fields.insert("additionalProperties".into(), Value::Bool(false));
            }
            fields.values_mut().for_each(|value| close(value, false));
        }
        Value::Array(items) => items.iter_mut().for_each(|item| close(item, false)),
        _ => {}
    }
}

#[cfg(test)]
fn valid(validator: &jsonschema::Validator, file: &Path) {
    let value: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let wrong: Vec<String> = validator
        .iter_errors(&value)
        .map(|error| format!("{error} at {}", error.instance_path))
        .collect();
    assert!(wrong.is_empty(), "{file:?}: {wrong:#?}");
}

/// The id of this binary's test `name`: its binary id, as nextest names it, a space and its path.
#[cfg(test)]
fn id(name: &str) -> String {
    format!("proptastic::files {name}")
}

#[test]
fn a_pass_and_a_failure_leave_files_the_schemas_take() {
    let dir = scratch("schemas");
    let out = [("PROPTASTIC_DIR", dir.to_str().unwrap())];
    assert!(ran("passes", &out));
    assert!(!ran("fails", &out));
    assert!(!ran("fails_on_an_example", &out));
    let events = validator("events");
    for name in ["passes", "fails", "fails_on_an_example"] {
        valid(&events, &events::file(&dir, &id(name)));
    }
    valid(&validator("manifest"), &dir.join(manifest::FILE));
    let manifest = manifest::read(&dir).unwrap().unwrap();
    let ids: Vec<&str> = manifest.properties.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, [id("fails"), id("passes")]);
    let passes = manifest.property(&id("passes")).unwrap();
    assert_eq!(passes.class, "proptastic::files");
    let at = passes.at.clone().unwrap();
    assert_eq!(at.path, file!());
    let saved = counterexamples::read(&dir, &id("fails")).unwrap().unwrap();
    let Some(Event::Failed(failed)) = events::read(&dir, &id("fails")).unwrap() else {
        panic!("a failure");
    };
    assert_eq!(failed.id, saved.id);
    assert_eq!(failed.fails_for_any, Some(vec!["value 2".to_string()]));
    let Some(Event::Passed(passed)) = events::read(&dir, &id("passes")).unwrap() else {
        panic!("a pass");
    };
    assert!(passed.targets.unwrap().contains_key("digit"));
}

#[test]
fn stateful_tests_leave_events_the_schema_takes() {
    let dir = scratch("steps");
    let out = [("PROPTASTIC_DIR", dir.to_str().unwrap())];
    assert!(ran("steps_pass", &out));
    assert!(!ran("steps_fail", &out));
    let events = validator("events");
    for name in ["steps_pass", "steps_fail"] {
        valid(&events, &events::file(&dir, &id(name)));
    }
    let Some(Event::Passed(passed)) = events::read(&dir, &id("steps_pass")).unwrap() else {
        panic!("a pass");
    };
    assert_eq!(passed.how_sure.unwrap().unit, "runs");
}

#[test]
#[cfg(unix)]
#[ignore = "run by following a model leaves an event the schema takes, in a child process"]
fn follows() {
    let hello = r#"{"model":"Parity","outcomes":[{"name":"even","about":"divisible by 2"},{"name":"odd"}],"version":"1.0.0"}"#;
    let script = format!(
        "echo '{hello}'; while read -r line; do case $line in \
         *[02468]]) echo '{{\"outcome\":\"even\",\"answer\":true}}';; \
         *) echo '{{\"outcome\":\"odd\",\"answer\":false}}';; esac; done"
    );
    for_all(Digits)
        .seed(1)
        .tries(20)
        .follows(proptastic::command(["sh", "-c", &script]), |digit| {
            digit % 2 == 0
        });
}

#[test]
#[cfg(unix)]
fn following_a_model_leaves_an_event_the_schema_takes() {
    let dir = scratch("follows");
    assert!(ran("follows", &[("PROPTASTIC_DIR", dir.to_str().unwrap())]));
    valid(&validator("events"), &events::file(&dir, &id("follows")));
    let Some(Event::Passed(passed)) = events::read(&dir, &id("follows")).unwrap() else {
        panic!("a pass");
    };
    let model = passed.model.unwrap();
    assert_eq!(
        (model.name.as_str(), model.kind.as_str()),
        ("Parity", "command")
    );
    assert_eq!(model.version.as_deref(), Some("1.0.0"));
    let outcomes = passed.outcomes.unwrap();
    assert_eq!(outcomes[0].about.as_deref(), Some("divisible by 2"));
    assert_eq!(outcomes[0].smallest.as_deref(), Some("0"));
    assert_eq!(outcomes[0].count + outcomes[1].count, 20);
}

#[test]
fn the_files_go_to_the_target_directory_the_binary_is_in() {
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).parent().unwrap();
    let dir = target.join("proptastic");
    let _ = std::fs::remove_file(events::file(&dir, &id("passes")));
    assert!(ran("passes", &[]));
    assert!(events::read(&dir, &id("passes")).unwrap().is_some());
}

#[test]
#[ignore = "run by test processes running at once each keep their line, in child processes"]
fn records_ten_at_once() {
    let part = std::env::var("PART").unwrap();
    let threads: Vec<_> = (0..10)
        .map(|each| {
            let id = format!("part{part}-property{each}");
            std::thread::spawn(move || for_all(Digits).id(&id).tries(1).check(|_| ()))
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}

#[test]
fn test_processes_running_at_once_each_keep_their_line() {
    let dir = scratch("at-once");
    let out = dir.to_str().unwrap();
    let children: Vec<_> = (0..4)
        .map(|part| {
            let mut command = child("records_ten_at_once", &[("PROPTASTIC_DIR", out)]);
            command.env("PART", part.to_string()).spawn().unwrap()
        })
        .collect();
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    let manifest = manifest::read(&dir).unwrap().unwrap();
    assert_eq!(manifest.properties.len(), 40);
    assert!(!dir.join(manifest::LOCK).exists());
}
