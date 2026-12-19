//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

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
    assert_eq!(at.path, FILE);
    let saved = counterexamples::read(&dir, &id("fails")).unwrap().unwrap();
    let Some(Event::Failed(failed)) = events::read(&dir, &id("fails")).unwrap() else {
        panic!("a failure");
    };
    assert_eq!(failed.id, saved.id);
    assert_eq!(failed.fails_for_any, Some(vec!["value 2 of 2".to_string()]));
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
