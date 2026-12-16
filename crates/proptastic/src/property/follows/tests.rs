use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use proptastic_files::events::{self, Event};

use super::*;
use crate::model::{command, lean};
use crate::{for_all, integers};

/// A fresh directory for one test's files: proptastic's at `dir/out`, models at `dir/models`.
fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-follows-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The settings `variables` give, the files going under `dir` and models found there.
fn settings(dir: &Path, variables: &[(&str, &str)]) -> Result<Settings, String> {
    let mut map: HashMap<String, String> = HashMap::from([
        (
            "PROPTASTIC_DIR".into(),
            dir.join("out").display().to_string(),
        ),
        ("PROPTASTIC_CORPUS".into(), "off".into()),
        ("PROPTASTIC_REPLAY".into(), "false".into()),
        (
            "PROPTASTIC_MODELS".into(),
            dir.join("models").display().to_string(),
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

fn passed(dir: &Path) -> events::Passed {
    match events::read(&dir.join("out"), &id()).unwrap().unwrap() {
        Event::Passed(passed) => *passed,
        other => panic!("a pass: {other:?}"),
    }
}

impl Ending {
    /// What the pass claims: the property ran, and wasn't skipped.
    fn claimed(self) -> String {
        match self {
            Self::Claimed(claim) => claim,
            Self::Skipped(line) => panic!("a claim, not a skip: {line}"),
        }
    }
}

#[test]
fn unreachable_keeps_each_outcome_and_why() {
    let property = for_all(1..=9_u8)
        .unreachable("leap", "odd years only")
        .unreachable("century", "too small");
    assert_eq!(
        property.unreachable,
        vec![
            ("leap".to_string(), "odd years only".to_string()),
            ("century".to_string(), "too small".to_string()),
        ]
    );
}

#[cfg(unix)]
mod processes {
    use super::*;

    const HELLO: &str = r#"{"model":"LeapYear","outcomes":[{"name":"leap","about":"divisible by 4, not by 100 unless by 400"},{"name":"common"}],"version":"1.2.0"}"#;

    /// A leap-year model, as a shell script: it reads each try's year, `[2024]`, and answers.
    fn leap_year() -> Model {
        let script = format!(
            "echo '{HELLO}'\n\
             while read -r line; do\n\
               y=${{line#[}}; y=${{y%]}}\n\
               if [ $((y % 4)) -eq 0 ] && {{ [ $((y % 100)) -ne 0 ] || [ $((y % 400)) -eq 0 ]; }}; then\n\
                 echo '{{\"outcome\":\"leap\",\"answer\":true}}'\n\
               else\n\
                 echo '{{\"outcome\":\"common\",\"answer\":false}}'\n\
               fi\n\
             done"
        );
        command(["sh", "-c", &script])
    }

    /// A model that answers every try with what it was sent.
    fn echo() -> Model {
        let hello = r#"{"model":"Echo","outcomes":[{"name":"same"}]}"#;
        let script = format!(
            "echo '{hello}'; while read -r line; do echo \"{{\\\"outcome\\\":\\\"same\\\",\\\"answer\\\":$line}}\"; done"
        );
        command(["sh", "-c", &script])
    }

    /// The tests that start a process or wait on the clock: the end-to-end tier.
    mod e2e;
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
