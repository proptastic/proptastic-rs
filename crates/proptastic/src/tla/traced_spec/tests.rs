use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::tla::value::Value;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models/tla")
}

/// Spec `name` among the fixtures, which has its module and config there.
fn traced(name: &str) -> TracedSpec {
    TracedSpec::beside(name, &fixtures()).unwrap().unwrap()
}

/// A directory of its own under the system's temporary one, holding `files`.
fn holding(files: &[(&str, &str)]) -> PathBuf {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-traced-spec-{}-{}",
        std::process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    dir
}

fn number(digits: &str) -> Value {
    Value::Number(digits.to_string())
}

/// `{i = count}`.
fn count(count: &str) -> State {
    State::from([("i".to_string(), number(count))])
}

#[test]
fn a_spec_and_its_config_beside_where_the_graph_goes_are_followed_by_tlc_traces() {
    let big = traced("BigCounter");
    assert_eq!(big.name(), "BigCounter");
    assert_eq!(big.variables, ["i"]);
    assert_eq!(big.followed.name, "BigCounterFollowed");
    assert_eq!(big.followed.actions, ["Increment", "Reset"]);
    assert_eq!(
        (big.initial.as_str(), big.next.as_str()),
        ("FollowedInit", "FollowedNext")
    );
    assert_eq!(big.config.directory, fixtures());
    // Its variables as its modules declare them, `last` left out where the spec keeps it.
    let reserve = traced("Reserve");
    assert_eq!(reserve.variables, ["reserved", "position", "status"]);
    let kept = holding(&[
        (
            "Kept.tla",
            "---- MODULE Kept ----\nVARIABLES last, n\nInit == n = 0 /\\ last = <<\"Init\">>\nNext \
             == n' = n + 1 /\\ last' = <<\"Up\">>\n====\n",
        ),
        ("Kept.cfg", "INIT Init\nNEXT Next\n"),
    ]);
    let kept = TracedSpec::beside("Kept", &kept).unwrap().unwrap();
    assert_eq!(kept.variables, ["n"]);
    assert_eq!(
        (kept.initial.as_str(), kept.next.as_str()),
        ("Init", "Next")
    );
}

#[test]
fn a_spec_with_no_module_or_no_config_there_isn_t() {
    assert!(TracedSpec::beside("Desk", &fixtures()).unwrap().is_none());
    assert!(
        TracedSpec::beside("Counter", Path::new("nowhere"))
            .unwrap()
            .is_none()
    );
    let lone = holding(&[("Lone.cfg", "INIT Init\nNEXT Next\n")]);
    assert!(TracedSpec::beside("Lone", &lone).unwrap().is_none());
}

#[test]
fn a_spec_that_can_t_be_followed_says_why_naming_its_module() {
    let module = "---- MODULE Whole ----\nVARIABLE n\nInit == n = 0\nNext == n' = n + 1\n====\n";
    let named = holding(&[("Whole.tla", module), ("Whole.cfg", "SPECIFICATION Spec\n")]);
    let refused = TracedSpec::beside("Whole", &named).err().unwrap();
    assert_eq!(
        refused,
        format!(
            "proptastic: {} can't be followed: the config names a SPECIFICATION: name its INIT \
             and NEXT instead, which proptastic can add a history variable to",
            named.join("Whole.tla").display()
        )
    );
    let unnamed = holding(&[("Whole.tla", module), ("Whole.cfg", "INIT Init\n")]);
    let refused = TracedSpec::beside("Whole", &unnamed).err().unwrap();
    assert!(
        refused.ends_with("can't be followed: the config names no NEXT"),
        "{refused}"
    );
    // Where the spec keeps `last` itself, its own config must name both.
    let kept = holding(&[
        (
            "Kept.tla",
            "---- MODULE Kept ----\nVARIABLES last, n\nInit == n = 0\n====\n",
        ),
        ("Kept.cfg", "NEXT Next\n"),
    ]);
    let refused = TracedSpec::beside("Kept", &kept).err().unwrap();
    assert!(
        refused.ends_with("can't be followed: the config names no INIT"),
        "{refused}"
    );
    let kept = holding(&[
        (
            "Kept.tla",
            "---- MODULE Kept ----\nVARIABLES last, n\nInit == n = 0\n====\n",
        ),
        ("Kept.cfg", "INIT Init\n"),
    ]);
    let refused = TracedSpec::beside("Kept", &kept).err().unwrap();
    assert!(
        refused.ends_with("can't be followed: the config names no NEXT"),
        "{refused}"
    );
}

#[test]
fn a_module_proptastic_writes_extends_the_followed_one_declaring_the_model_values() {
    assert_eq!(
        traced("BigCounter").header("BigCounterTraced", "what it's for."),
        "---- MODULE BigCounterTraced ----\n\\* Written by proptastic: what it's for.\nEXTENDS \
         BigCounterFollowed, TLC\n\nVARIABLE traced\n\n"
    );
    assert_eq!(
        traced("Reserve").header("ReserveStep", "why."),
        "---- MODULE ReserveStep ----\n\\* Written by proptastic: why.\nEXTENDS \
         ReserveFollowed, TLC\n\nCONSTANTS A, B, C\n\nVARIABLE traced\n\n"
    );
}

#[test]
fn a_state_is_a_record_of_every_spec_variable_in_the_order_declared() {
    let reserve = traced("Reserve");
    let state = State::from([
        ("position".to_string(), number("80")),
        ("reserved".to_string(), number("15")),
        (
            "status".to_string(),
            Value::map([
                ("A".to_string(), Value::Text("new".into())),
                ("B".to_string(), Value::Text("approved".into())),
            ]),
        ),
        ("last".to_string(), number("0")),
    ]);
    assert_eq!(
        reserve.record(&state).unwrap(),
        "[reserved |-> 15, position |-> 80, status |-> (A :> \"new\" @@ B :> \"approved\")]"
    );
    let floating = State::from([("i".to_string(), Value::Other("1.5".into()))]);
    assert_eq!(
        traced("BigCounter").record(&floating).err().unwrap(),
        "TLA+ has no value 1.5"
    );
}

/// The counter's steps: it starts at 0, increments, then resets from 1, and starts at 2.
fn counted() -> (TracedSteps, Vec<TracedStep>) {
    let mut steps = TracedSteps::default();
    let (zero, one, two) = (
        steps.state(count("0")),
        steps.state(count("1")),
        steps.state(count("2")),
    );
    let named = |action: &str| Value::Seq(vec![Value::Text(action.into())]);
    // Numbered here in another order than the job numbers them.
    let (reset, increment) = (steps.last(named("Reset")), steps.last(named("Increment")));
    let judged = vec![
        TracedStep::start(two),
        TracedStep {
            before: zero,
            last: increment,
            after: one,
        },
        TracedStep {
            before: one,
            last: reset,
            after: zero,
        },
    ];
    (steps, judged)
}

#[test]
fn a_job_holds_its_steps_as_data_numbered_in_the_order_they_re_used() {
    let (steps, judged) = counted();
    let module = traced("BigCounter")
        .module("BigCounterTraced", &steps, &judged)
        .unwrap();
    assert_eq!(
        module,
        r#"---- MODULE BigCounterTraced ----
\* Written by proptastic: steps a property's runs took, each judged by spec BigCounter.
EXTENDS BigCounterFollowed, TLC

VARIABLE traced

TracedStates == <<
  [i |-> 2],
  [i |-> 0],
  [i |-> 1]
>>

TracedLasts == <<<<"Increment">>, <<"Reset">>>>

TracedSteps == <<<<1, 0, 0>>, <<2, 1, 3>>, <<3, 2, 2>>>>

TracedVerdict(step) ==
  LET after == TracedStates[step[3]]
      done == TracedLasts[step[2]]
  IN IF ENABLED (last' = done /\ i' = after.i /\ FollowedNext) THEN "taken"
     ELSE IF TracedStates[step[1]] = after /\ ~ENABLED (last' = done /\ FollowedNext)
          THEN "unchanged"
     ELSE "not"

TracedJudged ==
  LET step == TracedSteps[traced]
      verdict == IF step[2] = 0 THEN IF FollowedInit THEN "taken" ELSE "not"
                 ELSE TracedVerdict(step)
  IN verdict = "taken" \/ PrintT(<<"proptastic", traced, verdict>>)

TracedInit == /\ traced \in DOMAIN TracedSteps
              /\ last = <<"Init">>
              /\ i = TracedStates[TracedSteps[traced][1]].i

TracedNext == UNCHANGED <<traced, last, i>> /\ TracedJudged

====
"#
    );
}

#[test]
fn a_job_with_several_variables_primes_and_starts_each() {
    let reserve = traced("Reserve");
    let mut steps = TracedSteps::default();
    let state = State::from([
        ("position".to_string(), number("80")),
        ("reserved".to_string(), number("0")),
        (
            "status".to_string(),
            Value::map([("A".to_string(), Value::Text("new".into()))]),
        ),
    ]);
    let first = TracedStep::start(steps.state(state));
    let module = reserve.module("ReserveTraced", &steps, &[first]).unwrap();
    assert!(
        module.contains(
            "IN IF ENABLED (last' = done /\\ reserved' = after.reserved /\\ position' = \
             after.position /\\ status' = after.status /\\ FollowedNext) THEN"
        ),
        "{module}"
    );
    assert!(
        module.contains(
            "              /\\ reserved = TracedStates[TracedSteps[traced][1]].reserved\n              \
             /\\ position = TracedStates[TracedSteps[traced][1]].position\n              /\\ status \
             = TracedStates[TracedSteps[traced][1]].status\n\nTracedNext == UNCHANGED <<traced, \
             last, reserved, position, status>> /\\ TracedJudged"
        ),
        "{module}"
    );
    assert!(module.contains("TracedLasts == <<>>\n\nTracedSteps == <<<<1, 0, 0>>>>"));
    assert!(module.contains("CONSTANTS A, B, C\n\n"));
}

#[test]
fn a_job_with_a_value_tla_has_none_of_says_so() {
    let mut steps = TracedSteps::default();
    let zero = steps.state(count("0"));
    let last = steps.last(Value::Seq(vec![
        Value::Text("Increment".into()),
        Value::Other("Order { id: 1 }".into()),
    ]));
    let step = TracedStep {
        before: zero,
        last,
        after: zero,
    };
    let big = traced("BigCounter");
    assert_eq!(
        big.module("BigCounterTraced", &steps, &[step])
            .err()
            .unwrap(),
        "TLA+ has no value Order { id: 1 }"
    );
    let floating = steps.state(State::from([("i".to_string(), Value::Other("0.5".into()))]));
    assert_eq!(
        big.module("BigCounterTraced", &steps, &[TracedStep::start(floating)])
            .err()
            .unwrap(),
        "TLA+ has no value 0.5"
    );
}

#[test]
fn each_step_is_the_spec_s_unless_tlc_printed_otherwise() {
    let (_, judged) = counted();
    let printed = "Starting...\n<<\"proptastic\", 2, \"not\">>\n<<\"proptastic\", 3, \
                   \"unchanged\">>\n<<\"proptastic\", 4, \"not\">>\n<<\"proptastic\", 0, \
                   \"not\">>\n<<\"proptastic\", 1, \"maybe\">>\n<<\"proptastic\", x, \"not\">>\n\
                   <<\"proptastic\", 1, \"not\">> and more\n<<\"other\", 1, \"not\">>\n";
    let said = verdicts(printed, &judged);
    assert_eq!(said.len(), 3);
    assert_eq!(said[&judged[0]], Verdict::Taken);
    assert_eq!(said[&judged[1]], Verdict::NotAllowed);
    assert_eq!(said[&judged[2]], Verdict::Unchanged);
    assert!(verdicts(printed, &[]).is_empty());
    let said = verdicts("<<\"proptastic\", 1 \"not\">>\n", &judged[..1]);
    assert_eq!(said[&judged[0]], Verdict::Taken);
}

#[test]
fn tlc_finished_only_when_it_says_it_found_no_error() {
    assert_eq!(
        finished(
            "Starting\nModel checking completed. No error has been found.\n",
            "nothing"
        ),
        Ok(())
    );
    assert_eq!(
        finished("Starting\nError: the spec broke\n", "nothing"),
        Err("Error: the spec broke".to_string())
    );
    assert_eq!(
        finished("Starting\n", "nothing"),
        Err("nothing".to_string())
    );
}

/// The tests that start TLC: the end-to-end tier.
mod e2e;
