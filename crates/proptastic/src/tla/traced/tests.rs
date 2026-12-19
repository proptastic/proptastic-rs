use super::*;

/// `{i = count}`.
fn count(count: u32) -> State {
    State::from([("i".to_string(), Value::Number(count.to_string()))])
}

/// `<<"Action">>`.
fn named(action: &str) -> Value {
    Value::Seq(vec![Value::Text(action.to_string())])
}

#[test]
fn a_state_and_a_last_are_each_numbered_once_from_one() {
    let mut steps = TracedSteps::default();
    assert_eq!(steps.state(count(0)), 1);
    assert_eq!(steps.state(count(1)), 2);
    assert_eq!(steps.state(count(0)), 1);
    assert_eq!(steps.last(named("Increment")), 1);
    assert_eq!(steps.last(named("Reset")), 2);
    assert_eq!(steps.last(named("Increment")), 1);
    assert_eq!(steps.state_of(2), &count(1));
    assert_eq!(steps.last_of(2), &named("Reset"));
}

#[test]
fn a_run_s_first_state_is_a_step_with_no_last() {
    let first = TracedStep::start(3);
    assert_eq!(
        first,
        TracedStep {
            before: 3,
            last: 0,
            after: 0
        }
    );
    assert!(first.first());
    let step = TracedStep {
        before: 1,
        last: 1,
        after: 2,
    };
    assert!(!step.first());
}

/// Steps of a counter: it starts at 0, increments, resets, starts again, increments twice, and
/// takes a step that changes nothing.
fn counted() -> (TracedSteps, [TracedStep; 4]) {
    let mut steps = TracedSteps::default();
    let (zero, one) = (steps.state(count(0)), steps.state(count(1)));
    let (increment, reset) = (steps.last(named("Increment")), steps.last(named("Reset")));
    let first = TracedStep::start(zero);
    let up = TracedStep {
        before: zero,
        last: increment,
        after: one,
    };
    let down = TracedStep {
        before: one,
        last: reset,
        after: zero,
    };
    let still = TracedStep {
        before: zero,
        last: increment,
        after: zero,
    };
    for step in [first, up, down, first, up, up, still] {
        steps.took(step);
    }
    (steps, [first, up, down, still])
}

#[test]
fn each_step_taken_is_counted_and_listed_once_in_the_order_first_taken() {
    let (steps, [first, up, down, still]) = counted();
    assert_eq!(steps.unjudged(), [first, up, down, still]);
    // First states left out: up three times, down once, still once.
    assert_eq!((steps.steps(), steps.distinct()), (5, 3));
    let by_action = steps.by_action();
    assert_eq!(by_action.len(), 2);
    assert_eq!((by_action["Increment"], by_action["Reset"]), (4, 1));
}

#[test]
fn what_tlc_said_of_a_step_is_kept_and_counts_only_the_spec_s_own_steps() {
    let (mut steps, [first, up, down, still]) = counted();
    assert_eq!(steps.verdict(up), None);
    assert!(!steps.any_not_allowed());
    steps.keep(HashMap::from([
        (first, Verdict::Taken),
        (up, Verdict::Taken),
        (still, Verdict::Unchanged),
    ]));
    assert_eq!(steps.verdict(up), Some(Verdict::Taken));
    assert_eq!(steps.verdict(still), Some(Verdict::Unchanged));
    assert_eq!(steps.unjudged(), [down]);
    assert!(!steps.any_not_allowed());
    // An unchanged step isn't the action's; one TLC hasn't judged still counts.
    let by_action = steps.by_action();
    assert_eq!((by_action["Increment"], by_action["Reset"]), (3, 1));
    steps.keep(HashMap::from([(down, Verdict::NotAllowed)]));
    assert!(steps.any_not_allowed());
    assert!(steps.unjudged().is_empty());
    assert!(!steps.by_action().contains_key("Reset"));
}

#[test]
fn a_last_that_names_no_action_counts_for_none() {
    let mut steps = TracedSteps::default();
    let zero = steps.state(count(0));
    for last in [
        Value::Text("Increment".into()),
        Value::Seq(Vec::new()),
        Value::Seq(vec![Value::Number("1".into())]),
    ] {
        let last = steps.last(last);
        steps.took(TracedStep {
            before: zero,
            last,
            after: zero,
        });
    }
    assert!(steps.by_action().is_empty());
    assert_eq!(steps.steps(), 3);
}
