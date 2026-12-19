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

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;

/// A stateful test following a spec makes the stateful default, 500 tries for each step and at
/// least 1,000, unless it says (decision 185).
#[test]
fn a_spec_is_followed_on_the_stateful_default_unless_the_test_says() {
    let counted = || {
        spec(
            ("Counter", fixture("Counter.dot")),
            |count: &u32| BTreeMap::from([("i", *count)]),
            |count| *count < 9,
        )
    };
    let mut quiet = settings();
    quiet.tries = None;
    quiet.profile = crate::settings::Profile::Local;
    quiet.colours = false;
    let by_default = crate::for_all(a_counter())
        .seed(0x5eed)
        .spec_followed(Ok(quiet.clone()), &counted());
    let claim = by_default.unwrap();
    assert!(claim.contains(" on 1,000 runs "), "{claim}");
    let said = crate::for_all(a_counter())
        .seed(0x5eed)
        .tries(7)
        .spec_followed(Ok(quiet), &counted());
    let claim = said.unwrap();
    assert!(claim.contains(" on 7 runs "), "{claim}");
}

/// A counter as spec Counter has it: it increments, and resets.
fn a_counter() -> crate::Steps<u32> {
    crate::steps(|| 0_u32)
        .step("increment", (), |count, ()| *count += 1)
        .step("reset", (), |count, ()| *count = 0)
}
