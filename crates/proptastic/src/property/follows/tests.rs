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

#[test]
fn a_model_that_isn_t_built_stops_the_property_naming_how_to_build_it() {
    let dir = scratch();
    let refused = for_all(1..=9_u8)
        .followed(settings(&dir, &[]), &lean("Desk"), |_| true)
        .unwrap_err();
    let lean = dir.join("models").join("lean");
    assert!(
        refused.ends_with(&format!("run `lake build` in {}", lean.display())),
        "{refused}"
    );
}

#[test]
fn a_bad_setting_stops_the_property_before_the_model_starts() {
    let refused = for_all(1..=9_u8)
        .followed(Err("bad".into()), &lean("Desk"), |_| true)
        .unwrap_err();
    assert_eq!(refused, "bad");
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

    #[test]
    fn code_that_follows_the_model_passes_saying_what_it_followed() {
        let dir = scratch();
        let leap = |year: u32| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let claim = for_all(1..=2400_u32)
            .seed(0x5eed)
            .tries(200)
            .followed(settings(&dir, &[]), &leap_year(), leap)
            .unwrap();
        // Then `why:`, if no pass in this process has pointed to the guide yet.
        let mut lines = claim.lines();
        let (first, how_sure) = (lines.next().unwrap(), lines.next().unwrap());
        assert!(
            first.starts_with(
                "followed model LeapYear 1.2.0 on 200 tries (command) · outcomes leap "
            ),
            "{first}"
        );
        assert_eq!(
            how_sure,
            "  how sure: 0 of 200 tries failed, so under 1.5% of inputs drawn this way fail it \
             (95% confidence)"
        );
        let passed = passed(&dir);
        let model = passed.model.unwrap();
        assert_eq!(model.name, "LeapYear");
        assert_eq!(model.version.as_deref(), Some("1.2.0"));
        assert_eq!(model.kind, "command");
        let outcomes = passed.outcomes.unwrap();
        let names: Vec<&str> = outcomes
            .iter()
            .map(|outcome| outcome.name.as_str())
            .collect();
        assert_eq!(names, ["leap", "common"]);
        assert_eq!(
            outcomes.iter().map(|outcome| outcome.count).sum::<u64>(),
            200
        );
        assert_eq!(outcomes[1].smallest.as_deref(), Some("1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn code_that_doesn_t_follow_the_model_fails_shrunk() {
        let dir = scratch();
        let failed = for_all(1..=2400_u32)
            .seed(0x5eed)
            .tries(500)
            .followed(settings(&dir, &[]), &leap_year(), |year: u32| year % 4 == 0)
            .unwrap_err();
        assert!(
            failed.starts_with(
                "does not follow model LeapYear 1.2.0 (command)\nmodel LeapYear said false, code \
                 said true (outcome common)\n\n"
            ),
            "{failed}"
        );
        assert!(failed.contains("shrunk counterexample: "), "{failed}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_outcome_that_never_came_up_fails_with_the_seed() {
        let dir = scratch();
        let failed = for_all(1..=3_u32)
            .seed(0x5eed)
            .tries(10)
            .followed(settings(&dir, &[]), &leap_year(), |_| false)
            .unwrap_err();
        assert!(
            failed.starts_with(
                "model LeapYear's outcome leap (divisible by 4, not by 100 unless by 400) never \
                 came up in 10 tries (seed 0x5eed), so following it"
            ),
            "{failed}"
        );
        assert!(!dir.join("out").join(events::DIR).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreachable_outcome_is_left_out_of_the_floor() {
        let dir = scratch();
        let claim = for_all(1..=3_u32)
            .seed(0x5eed)
            .tries(10)
            .unreachable("leap", "no year here is divisible by 4")
            .followed(settings(&dir, &[]), &leap_year(), |_| false)
            .unwrap();
        assert!(
            claim.starts_with(
                "followed model LeapYear 1.2.0 on 10 tries (command) · outcomes leap unreachable \
                 (no year here is divisible by 4) · common 10\n"
            ),
            "{claim}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreachable_outcome_the_model_hasn_t_got_is_refused() {
        let dir = scratch();
        let refused = for_all(1..=3_u32)
            .unreachable("century", "why")
            .followed(settings(&dir, &[]), &leap_year(), |_| false)
            .unwrap_err();
        assert_eq!(
            refused,
            "proptastic: the model LeapYear has no outcome \"century\": it has leap, common"
        );
    }

    #[test]
    fn several_draws_are_sent_as_an_array_of_each() {
        let dir = scratch();
        let claim = for_all((integers::<i64>(), 0..=1_u8))
            .seed(1)
            .tries(20)
            .followed(settings(&dir, &[]), &echo(), |(number, bit)| (number, bit))
            .unwrap();
        assert!(claim.starts_with("followed model Echo on 20 tries (command) · outcomes same 20"));
        let one = for_all(integers::<u128>())
            .seed(1)
            .tries(20)
            .followed(settings(&dir, &[]), &echo(), |number| [number])
            .unwrap();
        assert!(one.starts_with("followed model Echo on 20 tries"), "{one}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn follows_panics_with_a_failure_and_prints_a_pass() {
        let failed = std::panic::catch_unwind(|| {
            for_all(1..=2400_u32)
                .seed(0x5eed)
                .follows(leap_year(), |_| true);
        });
        let payload = failed.err().unwrap();
        let said = payload.downcast_ref::<String>().unwrap();
        // As the settings in the tests' own environment say.
        assert!(
            said.starts_with("does not follow model LeapYear 1.2.0 (command)")
                || said.starts_with("proptastic: PROPTASTIC_"),
            "{said}"
        );
        let leap = |year: u32| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let passed = std::panic::catch_unwind(|| {
            for_all(1..=2400_u32)
                .seed(0x5eed)
                .follows(leap_year(), leap);
        });
        assert!(passed.is_ok() || std::env::var_os("PROPTASTIC_TRIES").is_some());
    }
}
