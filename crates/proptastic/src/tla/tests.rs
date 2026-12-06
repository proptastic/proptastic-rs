use std::collections::BTreeMap;

use super::*;
use crate::how_sure::Pointed;
use crate::steps::{Pins, named_said};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/models/tla/{name}"))
}

fn settings() -> Settings {
    let mut settings = Settings::from_env().unwrap();
    settings.tlc = None;
    settings.mutant = None;
    settings
}

/// Spec Counter, its state a count, within the model up to `most`.
fn counter(most: u32) -> Following<u32> {
    let spec = spec(
        ("Counter", fixture("Counter.dot")),
        |count: &u32| BTreeMap::from([("i", *count)]),
        move |count| *count <= most,
    );
    spec.following(&settings(), Vec::new()).unwrap()
}

/// The steps taken, each by its name, with nothing to draw.
fn taken(names: &[&str]) -> Vec<Said> {
    names
        .iter()
        .map(|name| named_said(name, &(), Pins::default()))
        .collect()
}

/// Why the run left the spec, and what it says once it's shown.
fn left(result: Result<(), Left>) -> (String, String, String) {
    let left = result.err().unwrap();
    (left.message, left.key, (left.more.0)())
}

fn again() -> Again {
    Again {
        seed: " (seed 0x5eed)".into(),
        rerun: "\n  rerun: PROPTASTIC_SEED=0x5eed cargo test".into(),
    }
}

#[test]
fn a_run_starts_from_one_of_the_spec_s_initial_states() {
    let following = counter(8);
    assert!(following.start(&0).is_ok());
    let (message, key, more) = left(following.start(&3));
    assert_eq!(
        message,
        "the state steps start from, {i=3}, isn't one of spec Counter's initial states"
    );
    assert_eq!((key.as_str(), more.as_str()), ("spec Counter", ""));
    // A state outside the model starts a run that's counted, not checked.
    assert!(following.start(&9).is_ok());
    assert!(following.step(&10, &taken(&["increment"])).is_ok());
    assert!(following.step(&0, &taken(&["increment", "reset"])).is_ok());
    let progress = following.progress.borrow();
    assert_eq!((progress.runs, progress.left, progress.changed), (3, 2, 0));
}

#[test]
fn each_step_must_reach_a_state_the_spec_s_step_for_it_reaches() {
    let following = counter(8);
    following.start(&0).unwrap();
    following.step(&1, &taken(&["increment"])).unwrap();
    following.step(&0, &taken(&["increment", "reset"])).unwrap();
    {
        let progress = following.progress.borrow();
        assert_eq!(progress.taken["Increment"], 1);
        assert_eq!(progress.taken["Reset"], 1);
        assert_eq!((progress.changed, progress.reached.len()), (2, 2));
    }
    let (message, key, more) =
        left(following.step(&0, &taken(&["increment", "reset", "increment"])));
    assert_eq!(
        message,
        "does not follow spec Counter sha256:989bea44 (TLA+)\nstep 3 is not one spec Counter \
         allows: increment()\n  allowed i = 1\n  did     i = 0\n  differs i 1 → 0"
    );
    assert_eq!(key, "spec Counter");
    assert_eq!(more, "");
}

#[test]
fn a_step_that_does_nothing_passes_only_where_the_spec_has_no_such_step() {
    let following = counter(100);
    following.start(&0).unwrap();
    let mut steps = Vec::new();
    for count in 1..=8 {
        steps.push("increment");
        following.step(&count, &taken(&steps)).unwrap();
    }
    steps.push("increment");
    // At the spec's Max, it has no Increment: doing nothing is allowed.
    assert!(following.step(&8, &taken(&steps)).is_ok());
    let (message, _, _) = left(following.step(&9, &taken(&steps)));
    assert!(
        message.ends_with(
            "  allowed nothing: the spec has no such step here\n  did     i = 9\n  changed i 8 → 9"
        ),
        "{message}"
    );
    // A step the spec has no action of is never allowed, unless it does nothing.
    assert!(following.step(&8, &taken(&["audit"])).is_ok());
    assert!(following.step(&7, &taken(&["audit"])).is_err());
    assert!(following.step(&0, &[]).is_err());
}

#[test]
fn variables_that_aren_t_an_object_end_the_run() {
    let plain = spec(
        ("Counter", fixture("Counter.dot")),
        |count: &u32| *count,
        |_| true,
    );
    let following = plain.following(&settings(), Vec::new()).unwrap();
    let (message, key, _) = left(following.start(&0));
    assert_eq!(
        message,
        "proptastic: spec(…)'s variables are a struct or a map of each variable's value, and \
         they gave 0"
    );
    assert_eq!(key, "spec Counter");
    let unwritten = state_of(&BTreeMap::from([((1, 2), 3)])).unwrap_err();
    assert!(
        unwritten.starts_with("proptastic: spec(…)'s variables couldn't be written: "),
        "{unwritten}"
    );
    following.progress.borrow_mut().at = vec!["0".into()];
    assert!(following.step(&0, &taken(&["reset"])).is_err());
}

#[test]
fn every_action_must_come_up_unless_said_to_be_unreachable() {
    let following = counter(8);
    following.start(&0).unwrap();
    following.step(&1, &taken(&["increment"])).unwrap();
    assert_eq!(
        following.floor(&again()).err().unwrap(),
        "spec Counter's action Reset never came up in 1 run (seed 0x5eed), so following it said \
         nothing of that step: widen the steps, or say why it can't with .unreachable(\"Reset\", \
         \"…\")\n  rerun: PROPTASTIC_SEED=0x5eed cargo test"
    );
    let unreachable = vec![
        ("Increment".to_string(), "it never counts".to_string()),
        ("Reset".to_string(), "nothing resets it".to_string()),
    ];
    let counted = spec(
        ("Counter", fixture("Counter.dot")),
        |count: &u32| BTreeMap::from([("i", *count)]),
        |_| true,
    );
    let said = counted.following(&settings(), unreachable).unwrap();
    said.start(&0).unwrap();
    said.step(&1, &taken(&["increment"])).unwrap();
    assert_eq!(
        said.floor(&again()).err().unwrap(),
        "spec Counter's action Increment came up 1 time (seed 0x5eed), but .unreachable said: it \
         never counts\n  rerun: PROPTASTIC_SEED=0x5eed cargo test"
    );
    let refused = counted
        .following(&settings(), vec![("Expire".into(), "no clock".into())])
        .err()
        .unwrap();
    assert_eq!(
        refused,
        "proptastic: spec Counter has no action Expire: it has Increment, Reset"
    );
}

#[test]
fn a_pass_says_what_it_followed_and_its_event_names_the_spec() {
    let following = counter(8);
    following.start(&0).unwrap();
    following.step(&1, &taken(&["increment"])).unwrap();
    following.step(&0, &taken(&["increment", "reset"])).unwrap();
    let followed = following.floor(&again()).unwrap();
    assert_eq!(followed.model.name, "Counter");
    assert_eq!(followed.model.version.as_deref(), Some("sha256:989bea44"));
    assert_eq!(followed.model.kind, "TLA+");
    assert!(followed.model.proved.is_empty());
    let outcomes: Vec<(&str, u64)> = followed
        .outcomes
        .iter()
        .map(|outcome| (outcome.name.as_str(), outcome.count))
        .collect();
    assert_eq!(outcomes, [("Increment", 1), ("Reset", 1)]);
    assert!(
        followed
            .outcomes
            .iter()
            .all(|outcome| outcome.about.is_none())
    );
    assert!(
        followed
            .outcomes
            .iter()
            .all(|outcome| outcome.smallest.is_none())
    );
    let pointed = Pointed::new();
    assert_eq!(
        following.claim(0, false, &pointed),
        "followed spec Counter sha256:989bea44 on 1 run (TLC: 10 states, 2 of 19 edges reached) \
         · actions Increment 1 · Reset 1 · left the model 0%"
    );
    let sure = following.claim(100, false, &pointed);
    assert!(
        sure.contains("left the model 0%\n  how sure: 0 of 100 runs failed"),
        "{sure}"
    );
}

#[test]
fn a_pass_where_most_steps_left_the_model_warns() {
    let unreachable = vec![("Reset".to_string(), "nothing resets it".to_string())];
    let spec = spec(
        ("Counter", fixture("Counter.dot")),
        |count: &u32| BTreeMap::from([("i", *count)]),
        |count| *count <= 1,
    );
    let following = spec.following(&settings(), unreachable).unwrap();
    following.start(&0).unwrap();
    following.step(&1, &taken(&["increment"])).unwrap();
    following.step(&2, &taken(&["increment"])).unwrap();
    following.step(&3, &taken(&["increment"])).unwrap();
    assert!(following.floor(&again()).is_ok());
    assert_eq!(
        following.claim(0, false, &Pointed::new()),
        "followed spec Counter sha256:989bea44 on 1 run (TLC: 10 states, 1 of 19 edges reached) \
         · actions Increment 1 · Reset unreachable (nothing resets it) · left the model 67%\n! \
         most steps left the model: widen the constants TLC checked, or draw steps within them"
    );
    assert_eq!(share(0, 0), 0);
    assert_eq!(share(1, 2), 50);
    assert_eq!(share(1, 3), 33);
    assert_eq!(share(1, 200), 1);
    assert_eq!(share(1, 201), 0);
}

#[test]
fn a_spec_is_read_where_the_settings_say_models_are() {
    let mut settings = settings();
    settings.models = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models");
    let named = spec(
        "Counter",
        |count: &u32| BTreeMap::from([("i", *count)]),
        |_| true,
    );
    assert_eq!(
        named.following(&settings, Vec::new()).unwrap().named(),
        "spec Counter sha256:989bea44"
    );
    let owned = spec(
        String::from("Reserve"),
        |count: &u32| BTreeMap::from([("i", *count)]),
        |_| true,
    );
    let reserve = owned.following(&settings, Vec::new()).unwrap();
    assert_eq!(reserve.named(), "spec Reserve 1");
    assert_eq!(reserve.invariants.names, ["Within", "Accounted"]);
    settings.models = "nowhere".into();
    let missing = named.following(&settings, Vec::new()).err().unwrap();
    let graph = Path::new("nowhere").join("tla").join("Counter.dot");
    assert!(missing.contains(&graph.display().to_string()), "{missing}");
}

#[test]
fn a_failure_shows_the_invariants_it_keeps_once_shown() {
    let mut settings = settings();
    settings.models = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models");
    let desk = |order: &String| {
        let status = BTreeMap::from([("A", "new"), ("B", "new"), ("C", "new")]);
        let _ = order;
        BTreeMap::from([("status", status)])
    };
    let spec = spec("Reserve", desk, |_| true);
    let following = spec.following(&settings, Vec::new()).unwrap();
    following.start(&String::new()).unwrap();
    let steps = vec![named_said("reserve", &"A".to_string(), Pins::default())];
    let (message, _, more) = left(following.step(&String::new(), &steps));
    assert_eq!(
        message,
        "does not follow spec Reserve 1 (TLA+)\nstep 1 is not one spec Reserve allows: \
         reserve(\"A\")\n  allowed status = {A=approved, B=new, C=new}\n  did     status = \
         {A=new, B=new, C=new}\n  differs status[A] approved → new"
    );
    assert_eq!(
        more,
        "\n  invariants Within, Accounted not checked: the steps don't name position, reserved, \
         which TLC needs"
    );
}

#[test]
fn a_step_is_named_as_the_spec_names_its_action() {
    let step = Step::of(&[named_said(
        "reserve",
        &("A".to_string(), 2_i64),
        Pins::default(),
    )]);
    assert_eq!(step.action, "Reserve");
    assert_eq!(step.shown, ["\"A\"", "2"]);
    let last = value::read("<<\"Reserve\", A, 2>>").unwrap();
    assert!(step.is_last(Some(&last)));
    for other in [
        "<<\"Reserve\", B, 2>>",
        "<<\"Execute\", A, 2>>",
        "<<\"Reserve\", A>>",
        "<<1, A, 2>>",
        "<<>>",
        "7",
    ] {
        assert!(!step.is_last(Some(&value::read(other).unwrap())), "{other}");
    }
    assert!(!step.is_last(None));
    assert_eq!(step.tla(&["A".to_string()]), "<<\"Reserve\", A, 2>>");
    assert_eq!(step.tla(&[]), "<<\"Reserve\", \"A\", 2>>");
    let none = Step::of(&[]);
    assert_eq!((none.action.as_str(), none.shown.len()), ("", 0));
    assert!(!none.is_last(Some(&value::read("<<\"\">>").unwrap())));
    // An argument of no plain kind is no step of the spec's, and is written as it's shown.
    let float = Step::of(&[named_said("reserve", &1.5_f64, Pins::default())]);
    assert!(!float.is_last(Some(&value::read("<<\"Reserve\", 1>>").unwrap())));
    assert_eq!(float.tla(&[]), "<<\"Reserve\", 1.5>>");
    let alone = Step::of(&taken(&["é"]));
    assert_eq!(alone.action, "É");
}

#[test]
fn what_s_allowed_did_and_differs_is_said_nearest_first() {
    let state =
        |count: &str| -> State { [("i".to_string(), Value::Number(count.to_string()))].into() };
    assert_eq!(
        detail(&[state("2"), state("5")], &[], &state("4")),
        "  allowed i = 2 or i = 5\n  did     i = 4\n  differs i 2 → 4"
    );
    assert_eq!(
        detail(&[], &[state("3")], &state("4")),
        "  allowed nothing: the spec has no such step here\n  did     i = 4\n  changed i 3 → 4"
    );
    assert_eq!(
        detail(&[], &[state("4")], &state("4")),
        "  allowed nothing: the spec has no such step here\n  did     i = 4"
    );
    let two: State = [
        ("i".to_string(), Value::Number("1".into())),
        ("j".to_string(), Value::Number("1".into())),
    ]
    .into();
    let one: State = [
        ("i".to_string(), Value::Number("0".into())),
        ("j".to_string(), Value::Number("0".into())),
    ]
    .into();
    let near: State = [
        ("i".to_string(), Value::Number("1".into())),
        ("j".to_string(), Value::Number("0".into())),
    ]
    .into();
    assert!(detail(&[one.clone(), near.clone()], &[], &two).ends_with("differs j 0 → 1"));
    assert!(detail(&[near, one], &[], &two).ends_with("differs j 0 → 1"));
}

#[test]
fn a_spec_is_followed_by_named_steps_under_settings_that_hold() {
    let counted = || {
        spec(
            ("Counter", fixture("Counter.dot")),
            |count: &u32| BTreeMap::from([("i", *count)]),
            |_| true,
        )
    };
    let values = crate::steps_of(|| 0_u32, 0..=1_u8, |count, step| *count += u32::from(step));
    let refused = crate::for_all(values).spec_followed(Ok(settings()), &counted());
    assert_eq!(
        refused.unwrap_err(),
        "proptastic: a spec's actions are steps by name: follow it with steps(…) and .step(…), \
         not steps_of(…)"
    );
    let named = || crate::steps(|| 0_u32).step("increment", (), |count, ()| *count += 1);
    let unsettled = crate::for_all(named()).spec_followed(Err("refused".into()), &counted());
    assert_eq!(unsettled.unwrap_err(), "refused");
    let missing = spec(
        "Missing",
        |count: &u32| BTreeMap::from([("i", *count)]),
        |_| true,
    );
    let unread = crate::for_all(named()).spec_followed(Ok(settings()), &missing);
    assert!(unread.unwrap_err().contains("Missing.dot"));
    let none = crate::steps(|| 0_u32);
    let empty = crate::for_all(none).spec_followed(Ok(settings()), &counted());
    assert_eq!(
        empty.unwrap_err(),
        "proptastic: steps(…) needs at least one .step(…) to take"
    );
}

#[test]
fn half_the_steps_leaving_the_model_isn_t_most() {
    let unreachable = vec![("Reset".to_string(), "nothing resets it".to_string())];
    let spec = spec(
        ("Counter", fixture("Counter.dot")),
        |count: &u32| BTreeMap::from([("i", *count)]),
        |count| *count <= 1,
    );
    let following = spec.following(&settings(), unreachable).unwrap();
    following.start(&0).unwrap();
    following.step(&1, &taken(&["increment"])).unwrap();
    following.step(&2, &taken(&["increment"])).unwrap();
    assert!(
        following
            .claim(0, false, &Pointed::new())
            .ends_with("left the model 50%")
    );
    let step = Step::of(&[named_said("reserve", &"A".to_string(), Pins::default())]);
    assert_eq!(step.tla(&["B".to_string()]), "<<\"Reserve\", \"A\">>");
}

#[test]
fn a_state_two_of_the_spec_s_reach_is_allowed_once() {
    let work = crate::tla::tlc::Work::new().unwrap();
    let node = |id: &str, j: u8, last: &str, filled: bool| {
        let style = if filled { ",style = filled" } else { "" };
        format!("{id} [label=\"/\\\\ i = 0\\n/\\\\ j = {j}\\n/\\\\ last = {last}\"{style}]")
    };
    let graph = [
        node("1", 0, "<<\\\"Init\\\">>", true),
        node("2", 1, "<<\\\"Init\\\">>", true),
        node("3", 2, "<<\\\"Go\\\">>", false),
        "1 -> 3 [label=\"Next\"];".to_string(),
        "2 -> 3 [label=\"Next\"];".to_string(),
    ]
    .join("\n");
    work.write("Two.dot", &graph).unwrap();
    let two = spec(
        ("Two", work.path.join("Two.dot")),
        |count: &u32| BTreeMap::from([("i", *count)]),
        |_| true,
    );
    let following = two.following(&settings(), Vec::new()).unwrap();
    following.start(&0).unwrap();
    let (message, _, _) = left(following.step(&5, &taken(&["go"])));
    assert!(
        message.ends_with("  allowed i = 0\n  did     i = 5\n  differs i 0 → 5"),
        "{message}"
    );
}

#[test]
fn a_run_that_leaves_the_spec_fails_the_property() {
    let counted = spec(
        ("Counter", fixture("Counter.dot")),
        |count: &u32| BTreeMap::from([("i", *count)]),
        |_| true,
    );
    let stuck = crate::steps(|| 0_u32)
        .step("increment", (), |_, ()| {})
        .step("reset", (), |count, ()| *count = 0);
    let failed = crate::for_all(stuck)
        .id("a_stuck_counter")
        .seed(0x5eed)
        .spec_followed(Ok(settings()), &counted);
    let failure = failed.unwrap_err();
    assert!(
        failure.contains("does not follow spec Counter sha256:989bea44 (TLA+)"),
        "{failure}"
    );
}

/// A spec whose one step out of its start, `Go`, has `last` each of `lasts`.
fn going(lasts: &[&str]) -> (crate::tla::tlc::Work, PathBuf) {
    let work = crate::tla::tlc::Work::new().unwrap();
    let node = |id: usize, i: u8, last: &str, filled: bool| {
        let style = if filled { ",style = filled" } else { "" };
        let last = last.replace('"', "\\\"");
        format!("{id} [label=\"/\\\\ i = {i}\\n/\\\\ last = {last}\"{style}]")
    };
    let mut graph = vec![node(0, 0, "<<\"Init\">>", true)];
    for (at, last) in lasts.iter().enumerate() {
        graph.push(node(at + 1, 1, last, false));
        graph.push(format!("0 -> {} [label=\"Next\"];", at + 1));
    }
    work.write("Go.dot", &graph.join("\n")).unwrap();
    let path = work.path.join("Go.dot");
    (work, path)
}

/// Whether the step `go(argument)`, which moves the count from 0 to 1, is one spec Go allows when
/// its step out has `last`, or what the follow fails with.
fn goes<T: crate::SourceForm>(last: &str, argument: &T) -> Result<(), String> {
    let (_work, path) = going(&[last]);
    let spec = spec(
        ("Go", path),
        |count: &u32| BTreeMap::from([("i", *count)]),
        |_| true,
    );
    let following = spec.following(&settings(), Vec::new()).unwrap();
    following.start(&0).unwrap();
    let step = named_said("go", argument, Pins::default());
    following.step(&1, &[step]).map_err(|left| left.message)
}

#[test]
fn a_step_whose_argument_is_another_kind_isn_t_the_spec_s() {
    #[derive(Debug, crate::SourceForm)]
    struct A;
    let refused = goes("<<\"Go\", \"1\">>", &1_i64).unwrap_err();
    assert!(
        refused.ends_with(
            "step 1 is not one spec Go allows: go(1)\n  allowed nothing: the spec has no such \
             step here\n  did     i = 1\n  changed i 0 → 1"
        ),
        "{refused}"
    );
    assert!(goes("<<\"Go\", \"true\">>", &true).is_err());
    assert!(goes("<<\"Go\", \"A\">>", &A).is_err());
    assert!(goes("<<\"Go\", 1>>", &1.0_f64).is_err());
    assert!(goes("<<\"Go\", <<1, 2>>>>", &vec![2_u8, 1]).is_err());
}

#[test]
fn a_step_whose_argument_is_the_spec_s_own_kind_is_allowed() {
    #[derive(Debug, crate::SourceForm)]
    enum Order {
        A,
    }
    assert_eq!(goes("<<\"Go\", A>>", &"A".to_string()), Ok(()));
    assert_eq!(goes("<<\"Go\", A>>", &Order::A), Ok(()));
    assert_eq!(goes("<<\"Go\", 1>>", &1_u8), Ok(()));
    assert_eq!(goes("<<\"Go\", 1>>", &1_i64), Ok(()));
    let set = std::collections::BTreeSet::from([2_u8, 1]);
    assert_eq!(goes("<<\"Go\", {2, 1}>>", &set), Ok(()));
}
