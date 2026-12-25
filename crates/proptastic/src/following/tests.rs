use std::io::Cursor;

use serde::Serialize;

use super::*;

const HELLO: &str = r#"{"model":"LeapYear","outcomes":[{"name":"leap","about":"divisible by 4"},{"name":"common"}],"proved":["leap_iff","century"],"version":"1.2.0"}"#;

/// A model that greets with `hello`, then answers with `answers`, a line each, whatever it's
/// sent; with nothing to say of the outcomes `unreachable` names.
fn following(hello: &str, answers: &[&str], unreachable: &[(&str, &str)]) -> Following {
    let lines = format!("{hello}\n{}\n", answers.join("\n"));
    let from = Box::new(Cursor::new(lines.into_bytes()));
    let running = Running::talking("Lean", Box::new(std::io::sink()), from).unwrap();
    let unreachable = unreachable
        .iter()
        .map(|(outcome, why)| ((*outcome).to_string(), (*why).to_string()))
        .collect();
    Following::new(running, unreachable, false).unwrap()
}

const LEAP: &str = r#"{"outcome":"leap","answer":true}"#;
const COMMON: &str = r#"{"outcome":"common","answer":false}"#;

fn again() -> Again {
    Again {
        seed: " (seed 0x5eed)".into(),
        rerun: "\n  rerun: PROPTASTIC_SEED=0x5eed cargo test".into(),
    }
}

/// Whether `year` is a leap year, as the code says it.
fn leap(year: u32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

#[test]
fn an_outcome_the_model_hasn_t_got_can_t_be_unreachable() {
    let from = Box::new(Cursor::new(format!("{HELLO}\n").into_bytes()));
    let running = Running::talking("Lean", Box::new(std::io::sink()), from).unwrap();
    let unreachable = vec![("century".to_string(), "why".to_string())];
    let refused = Following::new(running, unreachable, false).err().unwrap();
    assert_eq!(
        refused,
        "proptastic: the model LeapYear has no outcome \"century\": it has leap, common"
    );
}

#[test]
fn a_try_the_code_answers_as_the_model_does_follows_it() {
    let following = following(HELLO, &[LEAP, COMMON, COMMON], &[]);
    let mut answer = leap;
    following.one_try(2024_u32, &mut answer).unwrap();
    following.one_try(2023_u32, &mut answer).unwrap();
    following.one_try(1_u32, &mut answer).unwrap();
    let reached = following.reached.borrow();
    assert_eq!(reached.counts.get("leap"), Some(&1));
    assert_eq!(reached.counts.get("common"), Some(&2));
    assert_eq!(reached.smallest.get("leap").unwrap(), "2024");
    assert_eq!(reached.smallest.get("common").unwrap(), "1");
}

#[test]
fn a_try_the_code_answers_otherwise_does_not_follow_it() {
    let following = following(HELLO, &[COMMON], &[]);
    let unfollowed = following.one_try(2024_u32, &mut leap).unwrap_err();
    assert_eq!(
        unfollowed.message,
        "does not follow model LeapYear 1.2.0 (Lean)\nmodel LeapYear said false, code said true \
         (outcome common)"
    );
    assert_eq!(
        unfollowed.key.as_deref(),
        Some("follows model LeapYear 1.2.0")
    );
    assert_eq!(following.reached.borrow().counts.get("common"), Some(&1));
    assert_eq!(format!("{unfollowed:?}"), unfollowed.message);
}

/// An object of one member.
struct ObjectOf(&'static str, Vec<u8>);

impl Serialize for ObjectOf {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        std::collections::BTreeMap::from([(self.0, &self.1)]).serialize(serializer)
    }
}

#[test]
fn a_try_shows_each_side_s_answer_as_json() {
    let hello = r#"{"model":"Holders"}"#;
    let answers = [r#"{"outcome":"some","answer":{"a":[1,2]}}"#];
    let following = following(hello, &answers, &[]);
    let Unfollowed { message, .. } = following
        .one_try(0_u8, &mut |_| ObjectOf("a", vec![1, 3]))
        .unwrap_err();
    assert_eq!(
        message,
        "does not follow model Holders (Lean)\nmodel Holders said {\"a\": [1, 2]}, code said \
         {\"a\": [1, 3]} (outcome some)"
    );
}

#[test]
fn a_model_s_error_fails_the_try() {
    let following = following(HELLO, &[r#"{"error":"no"}"#], &[]);
    let unfollowed = following.one_try(4_u32, &mut leap).unwrap_err();
    assert_eq!(unfollowed.message, "the model LeapYear said: no");
    assert_eq!(unfollowed.key, None);
    assert!(following.reached.borrow().counts.is_empty());
}

/// A value whose `Serialize` fails.
#[derive(Debug)]
struct Broken;

impl Serialize for Broken {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("no JSON"))
    }
}

impl SourceForm for Broken {}

#[test]
fn a_value_or_an_answer_json_can_t_write_fails_the_try() {
    let following = following(HELLO, &[LEAP], &[]);
    let unwritten = following.one_try(Broken, &mut |_| true).unwrap_err();
    assert_eq!(
        unwritten.message,
        "the try's values couldn't be written as JSON: no JSON"
    );
    assert_eq!(unwritten.key, None);
    let unanswered = following.one_try(4_u32, &mut |_| Broken).unwrap_err();
    assert_eq!(
        unanswered.message,
        "the code's answer couldn't be written as JSON: no JSON"
    );
    assert_eq!(unanswered.key, None);
}

#[test]
fn a_try_s_values_are_an_array_of_its_draws() {
    let one = following(HELLO, &[], &[]);
    let four = Json::Array(vec![Json::Whole("4".into())]);
    let pair = Json::Array(vec![Json::Whole("1".into()), Json::Bool(true)]);
    assert_eq!(
        one.values(&(1_u8, true)).unwrap(),
        Json::Array(vec![pair.clone()])
    );
    assert_eq!(one.values(&4_u8).unwrap(), four);
    let several = Following {
        several: true,
        ..following(HELLO, &[], &[])
    };
    assert_eq!(several.values(&(1_u8, true)).unwrap(), pair);
    assert_eq!(several.values(&4_u8).unwrap(), four);
}

#[test]
fn an_outcome_that_never_came_up_fails_the_pass_saying_how_to_see_it_again() {
    let following = following(HELLO, &[LEAP, LEAP], &[]);
    following.one_try(4_u32, &mut leap).unwrap();
    following.one_try(8_u32, &mut leap).unwrap();
    let failed = following.floor(&again()).err().unwrap().message;
    assert_eq!(
        failed,
        "model LeapYear's outcome common never came up in 2 tries (seed 0x5eed), so following it \
         said nothing of that case: widen the domains, or say why it can't with \
         .unreachable(\"common\", \"…\")\n  rerun: PROPTASTIC_SEED=0x5eed cargo test"
    );
}

#[test]
fn an_outcome_that_never_came_up_says_what_it_means() {
    let following = following(HELLO, &[COMMON], &[]);
    following.one_try(1_u32, &mut leap).unwrap();
    let failed = following.floor(&again()).err().unwrap().message;
    let starts =
        "model LeapYear's outcome leap (divisible by 4) never came up in 1 try (seed 0x5eed)";
    assert!(failed.starts_with(starts), "{failed}");
}

#[test]
fn an_unreachable_outcome_that_came_up_fails_the_pass() {
    let unreachable = [("leap", "no years divisible by 4")];
    let following = following(HELLO, &[LEAP, COMMON], &unreachable);
    following.one_try(4_u32, &mut leap).unwrap();
    following.one_try(1_u32, &mut leap).unwrap();
    let failed = following.floor(&again()).err().unwrap().message;
    assert_eq!(
        failed,
        "model LeapYear's outcome leap came up 1 time (seed 0x5eed), but .unreachable said: no \
         years divisible by 4\n  rerun: PROPTASTIC_SEED=0x5eed cargo test"
    );
}

#[test]
fn a_pass_s_event_names_the_model_and_what_each_outcome_reached() {
    let following = following(HELLO, &[COMMON, COMMON], &[("leap", "odd years only")]);
    following.one_try(3_u32, &mut leap).unwrap();
    following.one_try(1_u32, &mut leap).unwrap();
    let followed = following.floor(&again()).unwrap();
    let model = events::Model {
        name: "LeapYear".into(),
        version: Some("1.2.0".into()),
        kind: "Lean".into(),
        proved: vec!["leap_iff".into(), "century".into()],
    };
    assert_eq!(followed.model, model);
    let outcomes = vec![
        events::Outcome {
            name: "leap".into(),
            about: Some("divisible by 4".into()),
            count: 0,
            unreachable: Some("odd years only".into()),
            smallest: None,
        },
        events::Outcome {
            name: "common".into(),
            about: None,
            count: 2,
            unreachable: None,
            smallest: Some("1".into()),
        },
    ];
    assert_eq!(followed.outcomes, outcomes);
}

#[test]
fn a_pass_says_what_it_followed_and_how_sure_it_is() {
    let following = following(HELLO, &[LEAP, COMMON, COMMON], &[]);
    for year in [4_u32, 1, 2] {
        following.one_try(year, &mut leap).unwrap();
    }
    let pointed = Pointed::new();
    let claim = "followed model LeapYear 1.2.0 on 3 tries (Lean; proved leap_iff, century) · \
                 outcomes leap 1 · common 2\n  how sure: 0 of 2 tries failed, so under 78% of \
                 inputs drawn this way fail it (95% confidence)";
    assert_eq!(
        following.claim(2, false, &pointed),
        format!("{claim}\n       why: {}", how_sure::GUIDE)
    );
    assert_eq!(following.claim(2, false, &pointed), claim);
    let explained = following.claim(2, true, &pointed);
    assert_eq!(
        explained,
        format!(
            "{claim}\n{}",
            how_sure::explained(2, Unit::Tries).join("\n")
        )
    );
}

#[test]
fn a_pass_of_examples_alone_says_nothing_of_how_sure() {
    let hello = r#"{"model":"Desk","outcomes":[{"name":"fits"},{"name":"breach"}]}"#;
    let fits = [r#"{"outcome":"fits","answer":true}"#];
    let following = following(hello, &fits, &[("breach", "all far below the limit")]);
    following.one_try(1_u8, &mut |_| true).unwrap();
    assert_eq!(
        following.claim(0, false, &Pointed::new()),
        "followed model Desk on 1 try (Lean) · outcomes fits 1 · breach unreachable (all far \
         below the limit)"
    );
}

#[test]
fn the_smaller_input_is_the_shorter_then_the_first_in_order() {
    assert!(smaller("9", "10"));
    assert!(!smaller("10", "9"));
    assert!(smaller("1", "2"));
    assert!(!smaller("2", "1"));
    assert!(!smaller("1", "1"));
    assert!(smaller("é", "ab"));
}

#[test]
fn a_model_s_floor_judges_its_runs_as_they_run_not_once_they_all_ran() {
    let following = following(HELLO, &[LEAP], &[]);
    following.judging(true);
    assert!(!following.judges_later());
    assert_eq!(following.failed_later(), Ok(false));
}

#[test]
fn an_unfollowed_try_unwinds_with_its_message_and_key() {
    let unfollowed = || Unfollowed {
        message: "model M said 1, code said 2 (outcome a)".into(),
        key: Some("follows model M".into()),
    };
    let outcome = crate::attempt::attempt(|| -> () { unfollowed().unwind() });
    let expected = Failure {
        key: Some("follows model M".into()),
        ..Failure::said("model M said 1, code said 2 (outcome a)")
    };
    assert_eq!(outcome, crate::attempt::Outcome::Failed(expected));
}
