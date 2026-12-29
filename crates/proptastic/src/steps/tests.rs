use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use proptastic_files::choices::{Choice, Choices};
use proptastic_files::events::{self, Event};

use super::*;
use crate::attempt::{Outcome, caught};
use crate::settings::Settings;
use crate::{Property, assume, for_all, integers, one_of};

mod built;
mod every_state;
mod handles;
mod once;
mod swarm;
mod tries;
mod waiting;

/// A purse: what's in it, and what was paid in.
#[derive(Debug, Default)]
struct Purse {
    cents: i64,
    paid_in: i64,
}

/// What a step pays or spends.
fn cents() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(100)
}

/// A purse that pays in and spends, its spending unchecked, so it can go into debt.
fn purse() -> Steps<Purse> {
    steps(Purse::default)
        .step("pay", cents(), |purse: &mut Purse, cents| {
            purse.cents += cents;
            purse.paid_in += cents;
        })
        .step("spend", cents(), |purse: &mut Purse, cents| {
            purse.cents -= cents;
        })
        .invariant("never in debt", |purse| purse.cents >= 0)
}

/// A fresh directory for one test's files.
fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-steps-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The settings for a run whose files go under `dir`, with no corpus and nothing replayed.
fn settings(dir: &Path) -> Result<Settings, String> {
    let map: HashMap<String, String> = HashMap::from([
        (
            "PROPTASTIC_DIR".into(),
            dir.join("out").display().to_string(),
        ),
        ("PROPTASTIC_CORPUS".into(), "off".into()),
        ("PROPTASTIC_REPLAY".into(), "false".into()),
    ]);
    Settings::read(&|name| map.get(name).cloned())
}

/// The id the properties in these tests have: the test binary's id and their test's thread's
/// name.
fn id() -> String {
    let binary = crate::binary::binary_id(&crate::binary::Seen::here(), file!()).unwrap();
    format!("{binary} {}", std::thread::current().name().unwrap())
}

/// A stateful property, as a chain makes it.
type Chain<S> = Property<Run<S>, Steps<S>>;

/// How the stateful test of `steps`, seeded 0x5eed, made as `chain` says, ended.
fn played<S: 'static>(
    steps: Steps<S>,
    chain: impl FnOnce(Chain<S>) -> Chain<S>,
) -> Result<(), String> {
    let dir = scratch();
    let ended = chain(for_all(steps).seed(0x5eed)).played(settings(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    ended
}

/// The failure of the stateful test of `steps`, made as `chain` says.
fn failure<S: 'static>(steps: Steps<S>, chain: impl FnOnce(Chain<S>) -> Chain<S>) -> String {
    played(steps, chain).unwrap_err()
}

/// The event the stateful test of `steps`, seeded 0x5eed with `tries`, wrote.
fn event<S: 'static>(steps: Steps<S>, tries: u32) -> Event {
    let dir = scratch();
    let _ = for_all(steps)
        .seed(0x5eed)
        .tries(tries)
        .played(settings(&dir));
    let event = events::read(&dir.join("out"), &id()).unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    event
}

/// The message a panic in `run` says.
fn refused(run: impl FnOnce()) -> String {
    match caught(run) {
        Err(Outcome::Failed(failure)) => failure.message,
        other => panic!("refused: {other:?}"),
    }
}

#[test]
fn a_broken_invariant_shrinks_to_the_fewest_steps_and_pins_them() {
    let message = failure(purse(), |property| property);
    let (lead, report) = message.split_once("\n\n").unwrap();
    assert_eq!(
        lead,
        "invariant \"never in debt\" broke after step 1: spend(1)"
    );
    let lines: Vec<&str> = report.lines().collect();
    assert!(
        lines[0].starts_with(
            "a_broken_invariant_shrinks_to_the_fewest_steps_and_pins_them failed after "
        ),
        "{report}"
    );
    assert_eq!(lines[1], "  shrunk steps: 1. spend(1)");
    assert_eq!(
        lines[2],
        "        pin it: .example([proptastic::step(\"spend\", 1_i64)])  // typed pins come from \
         #[step_builder]"
    );
    assert!(
        lines[3].starts_with(&format!("     failed at: {}:", file!())),
        "{report}"
    );
}

#[test]
fn a_bug_that_needs_two_steps_keeps_both() {
    let steps = steps(Purse::default)
        .step(
            "pay",
            integers::<i64>().at_least(1).at_most(60),
            |purse: &mut Purse, cents| purse.cents += cents,
        )
        .step("spend", cents(), |purse: &mut Purse, cents| {
            assume(cents <= purse.cents);
            purse.cents -= cents;
        })
        .invariant("at most a dollar", |purse| purse.cents <= 100);
    let message = failure(steps, |property| property);
    let (lead, report) = message.split_once("\n\n").unwrap();
    assert_eq!(
        lead,
        "invariant \"at most a dollar\" broke after step 2: pay(60)"
    );
    assert!(
        report.contains("  shrunk steps:\n    1. pay(41)\n    2. pay(60)\n"),
        "{report}"
    );
}

/// A purse whose spending is taken only when it holds `at_least`, counting the spending taken.
fn spending_from(at_least: i64, taken: &Rc<Cell<u32>>) -> Steps<Purse> {
    let counted = Rc::clone(taken);
    steps(Purse::default)
        .step("pay", cents(), |purse: &mut Purse, cents| {
            purse.cents += cents
        })
        .step("spend", cents(), move |purse: &mut Purse, cents| {
            counted.set(counted.get() + 1);
            purse.cents -= cents;
        })
        .when(move |purse| purse.cents >= at_least)
        .invariant("never in debt", |purse| purse.cents >= 0)
}

#[test]
fn a_step_whose_precondition_doesn_t_hold_is_skipped_and_isn_t_listed() {
    let taken = Rc::new(Cell::new(0));
    let steps = spending_from(100, &taken);
    assert_eq!(played(steps, |property| property.tries(50)), Ok(()));
    assert!(taken.get() > 0, "some spending was taken");
    // Pinned: each spending while the purse holds under 5 is skipped, so it isn't listed.
    let message = failure(spending_from(5, &taken), |mut property| {
        property
            .example([
                step("spend", 5_i64),
                step("pay", 5_i64),
                step("spend", 5_i64),
                step("spend", 1_i64),
                step("pay", 5_i64),
                step("spend", 6_i64),
            ])
            .tries(0)
    });
    assert!(
        message.starts_with("invariant \"never in debt\" broke after step 4: spend(6)\n"),
        "{message}"
    );
    assert!(
        message
            .contains("  steps:\n    1. pay(5)\n    2. spend(5)\n    3. pay(5)\n    4. spend(6)\n"),
        "{message}"
    );
}

#[test]
fn a_step_that_assumes_what_doesn_t_hold_is_skipped() {
    let steps = steps(Purse::default)
        .step("pay", cents(), |purse: &mut Purse, cents| {
            purse.cents += cents
        })
        .step("spend", cents(), |purse: &mut Purse, cents| {
            assume(purse.cents >= cents);
            purse.cents -= cents;
        })
        .invariant("never in debt", |purse| purse.cents >= 0);
    assert_eq!(played(steps, |property| property), Ok(()));
}

#[test]
fn every_invariant_is_checked_at_the_start() {
    let steps = steps(|| Purse {
        cents: -1,
        paid_in: 0,
    })
    .step("pay", cents(), |purse: &mut Purse, cents| {
        purse.cents += cents
    })
    .invariant("paid in", |purse| purse.paid_in >= 0)
    .invariant("never in debt", |purse| purse.cents >= 0)
    .show();
    // A pin of no steps names none by its name, so it has no note.
    let message = failure(steps, |property| property);
    assert!(
        message.starts_with(
            "invariant \"never in debt\" broke at the start\n\n\
             every_invariant_is_checked_at_the_start failed after 1 try (seed 0x5eed)\n  shrunk \
             steps: (none: it failed at the start)\n        pin it: .example([])\n"
        ),
        "{message}"
    );
}

#[test]
fn a_panic_in_a_step_fails_it_and_an_err_it_returns_threw() {
    let panics = steps(Purse::default).step("spend", cents(), |purse: &mut Purse, cents| {
        assert!(cents <= purse.cents, "spent {cents} of {}", purse.cents);
    });
    let message = failure(panics, |property| property);
    assert!(
        message.starts_with("spent 1 of 0\nstep 1 failed: spend(1)\n\n"),
        "{message}"
    );
    let returns = steps(Purse::default).step("spend", cents(), |purse: &mut Purse, cents| {
        if cents > purse.cents {
            return Err(format!("{cents} is too much"));
        }
        Ok(())
    });
    let message = failure(returns, |property| property);
    assert!(
        message.starts_with("\"1 is too much\"\nstep 1 threw: spend(1)\n\n"),
        "{message}"
    );
    // A step that says nothing leads with the line alone.
    let silent = steps(Purse::default).step("stop", (), |_: &mut Purse, ()| -> () { panic!("") });
    let message = failure(silent, |property| property);
    assert!(
        message.starts_with("step 1 failed: stop()\n\n"),
        "{message}"
    );
}

#[test]
fn shown_steps_print_the_state_after_the_last() {
    let message = failure(purse().show(), |property| property);
    assert!(
        message.contains("  shrunk steps: 1. spend(1)    ← Purse { cents: -1, paid_in: 0 }\n"),
        "{message}"
    );
    let unshown = failure(purse(), |property| property);
    assert!(!unshown.contains('←'), "{unshown}");
}

#[test]
fn a_failing_example_says_which_and_pins_nothing() {
    let message = failure(purse(), |mut property| {
        property
            .example([step("pay", 1_i64)])
            .example([step("pay", 2_i64), step("spend", 3_i64)])
            .via("issue 9")
            .tries(0)
    });
    let report = message.split_once("\n\n").unwrap().1;
    assert!(
        report.starts_with(
            "a_failing_example_says_which_and_pins_nothing failed on example 2 of 2 (via \"issue \
             9\")\n  steps:\n    1. pay(2)\n    2. spend(3)\n  failed at:\n"
        ),
        "{report}"
    );
    assert!(!report.contains("pin it"), "{report}");
}

#[test]
fn a_failure_s_event_says_the_step_that_failed_and_pins_the_steps() {
    let steps = steps(Purse::default).step("spend", cents(), |purse: &mut Purse, cents| {
        assert!(cents <= purse.cents, "too much");
    });
    let Event::Failed(failed) = event(steps, 100) else {
        panic!("a failure");
    };
    assert_eq!(failed.assertion.as_deref(), Some("step 1 failed: spend(1)"));
    assert_eq!(
        failed.pin.as_deref(),
        Some(".example([proptastic::step(\"spend\", 1_i64)])")
    );
    assert_eq!(failed.counterexample.text, "1. spend(1)");
    assert_eq!(failed.fails_for_any, Some(Vec::new()));
}

#[test]
fn a_pass_counts_runs() {
    let Event::Passed(passed) = event(purse().when(|_| false), 5) else {
        panic!("a pass");
    };
    let sure = passed.how_sure.unwrap();
    assert_eq!((sure.passed, sure.unit.as_str()), (5, "runs"));
}

#[test]
fn an_enum_s_steps_are_shown_and_pinned_as_its_values() {
    #[derive(Debug, SourceForm)]
    enum Op {
        Pay(i64),
        Spend(i64),
    }
    let ops = steps_of(
        Purse::default,
        one_of((cents().map(Op::Pay), cents().map(Op::Spend))),
        |purse: &mut Purse, op| match op {
            Op::Pay(cents) => purse.cents += cents,
            Op::Spend(cents) => purse.cents -= cents,
        },
    )
    .invariant("never in debt", |purse| purse.cents >= 0);
    let message = failure(ops.clone(), |property| property);
    assert!(
        message.contains(
            "  shrunk steps: 1. Op::Spend(1)\n        pin it: .example([Op::Spend(1_i64)])\n"
        ),
        "{message}"
    );
    let pinned = failure(ops, |mut property| {
        property
            .example([Op::Pay(3), Op::Spend(2), Op::Spend(2)])
            .tries(0)
    });
    assert!(
        pinned.starts_with("invariant \"never in debt\" broke after step 3: Op::Spend(2)\n"),
        "{pinned}"
    );
}

#[test]
fn a_pin_names_a_step_that_exists_with_arguments_of_its_types() {
    let mut property = for_all(purse());
    assert_eq!(
        refused(|| {
            let _ = property.example([step("borrow", 1_i64)]);
        }),
        "proptastic: there's no step called \"borrow\""
    );
    let mut property = for_all(purse());
    assert_eq!(
        refused(|| {
            let _ = property.example([step("pay", 1)]);
        }),
        "proptastic: step \"pay\" takes i64, and the example gives i32: write each argument as \
         its type, such as 1_i64"
    );
    let mut property = for_all(purse());
    assert_eq!(
        refused(|| {
            let _ = property.example([("pay", 1_i64)]);
        }),
        "proptastic: an example of these steps is step(name, arguments), such as \
         step(\"deposit\", (\"alice\".to_string(), 1_i64)), and the example gives (&str, i64)"
    );
    let mut records = for_all(steps_of(Purse::default, cents(), |_: &mut Purse, _| ()));
    assert_eq!(
        refused(|| {
            let _ = records.example([step("pay", 1_i64)]);
        }),
        "proptastic: an example of these steps is a value of i64, as their domain draws, and the \
         example gives Step"
    );
}

#[test]
fn steps_are_refused_where_they_can_t_run() {
    assert_eq!(
        refused(|| {
            let _ = purse().step("pay", cents(), |_: &mut Purse, _| ());
        }),
        "proptastic: there's a step called \"pay\" already: a pin names a step by its name"
    );
    assert_eq!(
        refused(|| {
            let _ = steps(Purse::default).when(|_| true);
        }),
        "proptastic: .when(…) is the precondition of the step before it: put it after a .step(…)"
    );
    let records = || steps_of(Purse::default, cents(), |_: &mut Purse, _| ());
    assert_eq!(
        refused(|| {
            let _ = records().step("pay", cents(), |_: &mut Purse, _| ());
        }),
        "proptastic: a step of steps_of(…) is the enum's own: add a variant, and skip it with \
         assume(…) in the function that takes it"
    );
    assert_eq!(
        refused(|| {
            let _ = records().when(|_| true);
        }),
        "proptastic: a precondition of steps_of(…) is the enum's own: add a variant, and skip it \
         with assume(…) in the function that takes it"
    );
    assert_eq!(
        played(steps(Purse::default), |property| property),
        Err("proptastic: steps(…) needs at least one .step(…) to take".to_string())
    );
}

#[test]
fn a_run_draws_each_step_as_a_span_of_its_flag_pick_and_arguments() {
    let choices: Vec<Choice> = [(1, 1), (1, 1), (4, 99), (1, 1), (0, 1), (2, 99), (0, 1)]
        .into_iter()
        .map(|(value, bound)| Choice { value, bound })
        .collect();
    let mut source = Source::spanned(&choices);
    let run = source.draw_in(Label::Draw, &purse());
    assert_eq!((run.len(), run.is_empty()), (2, false));
    assert_eq!(
        source.drawn().spans.text(),
        "draw[0,7){steps[0,7){step[0,3){argument[2,3)} step[3,6){argument[5,6)}}}"
    );
    let said: Vec<String> = run
        .steps
        .iter()
        .map(|step| step.told.said().shown.flat())
        .collect();
    assert_eq!(said, ["spend(5)", "pay(3)"]);
    // Drawn as a part of a domain of one's own, the steps' span ends where they do.
    let mut source = Source::spanned(&choices);
    source.draw(purse());
    source.draw_in(Label::Field, &cents());
    assert_eq!(
        source.drawn().spans.text(),
        "steps[0,7){step[0,3){argument[2,3)} step[3,6){argument[5,6)}} field[7,8)"
    );
}

#[test]
fn a_run_takes_at_most_fifty_steps() {
    let always: Vec<Choice> = (0..200).map(|_| Choice { value: 1, bound: 1 }).collect();
    let mut source = Source::replay(&Choices::from(always));
    let stops = steps(Purse::default).step("stop", (), |_: &mut Purse, ()| ());
    let run = source.draw(&stops);
    assert_eq!(run.len(), LONGEST);
    let none = Source::replay(&Choices::from(Vec::new())).draw(&stops);
    assert!(none.is_empty());
}

#[test]
fn a_run_with_nothing_to_show_says_how_many_steps_it_drew() {
    let run = Source::random(3).draw(purse());
    let shown = run.showing(false);
    assert_eq!(shown.text(100), format!("{} steps", run.len()));
    assert_eq!(shown.pin(100), None);
}

#[test]
fn a_type_s_name_is_written_without_its_paths() {
    assert_eq!(
        plain("(alloc::string::String, core::option::Option<i64>)"),
        "(String, Option<i64>)"
    );
    assert_eq!(plain("my_crate::bank::Purse_2"), "Purse_2");
    assert_eq!(plain("i64"), "i64");
    assert_eq!(plain("&str"), "&str");
}

#[test]
fn a_bare_range_still_finds_a_plain_property_s_example_and_check() {
    // Its domain's type isn't known when `.example` is looked up, so the stateful one mustn't be
    // found beside it.
    let dir = scratch();
    let ended = for_all(1..=6)
        .example(3)
        .tries(3)
        .run(settings(&dir), |die| assert!((1..=6).contains(&die)));
    assert_eq!(ended, Ok(()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_stateful_property_kept_to_run_later_keeps_its_chain() {
    let mut property = for_all(purse()).seed(0x5eed).tries(0);
    let dir = scratch();
    let ended = property
        .example([step("spend", 1_i64)])
        .played(settings(&dir));
    assert!(
        ended
            .unwrap_err()
            .contains("failed on example 1 of 1\n      steps: 1. spend(1)\n"),
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn steps_have_a_state_s_text_only_once_shown() {
    let counting = || crate::steps(|| 3_u8).step("increment", (), |count, ()| *count += 1);
    assert!(counting().text().is_none());
    let text = counting().show().text().unwrap();
    assert_eq!(text(&4), "4");
}

thread_local! {
    /// How many times a [`Coin`] was written out on this test's thread.
    static WRITTEN: Cell<u32> = const { Cell::new(0) };
}

/// A coin that counts each time it's written out.
#[derive(Clone)]
struct Coin(i64);

impl Debug for Coin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        WRITTEN.set(WRITTEN.get() + 1);
        write!(f, "Coin({})", self.0)
    }
}

impl SourceForm for Coin {
    fn source_form(&self) -> Option<Form> {
        Some(Form::text(format!("{self:?}")))
    }
}

/// A purse of coins, that breaks once it holds more than `most`.
fn coins(most: i64) -> Steps<i64> {
    steps(|| 0_i64)
        .step("pay", cents().map(Coin), |held: &mut i64, coin: Coin| {
            *held += coin.0
        })
        .invariant("not too heavy", move |held| *held <= most)
}

#[test]
fn a_passing_run_writes_out_none_of_its_steps() {
    let dir = scratch();
    let passed = for_all(coins(i64::MAX)).tries(50).played(settings(&dir));
    let every = for_all(coins(i64::MAX).step("empty", (), |held: &mut i64, ()| *held = 0))
        .in_every_state(|held| *held > 0)
        .played(settings(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(passed, Ok(()));
    assert_eq!(every, Ok(()));
    assert_eq!(WRITTEN.get(), 0);
}

#[test]
fn a_failing_run_writes_its_steps_from_their_choices() {
    let message = failure(coins(100), |property| property);
    assert!(
        message.starts_with("invariant \"not too heavy\" broke after step 2: pay(Coin("),
        "{message}"
    );
    assert!(WRITTEN.get() > 0);
}

#[test]
fn a_step_whose_second_draw_is_rejected_is_named_alone() {
    // Not a function of its choices: each draw after the first is rejected.
    let drawn = Cell::new(0);
    let once = cents().map(move |cents| {
        drawn.set(drawn.get() + 1);
        assume(drawn.get() == 1);
        cents
    });
    let steps = steps(|| 0_i64).step("pay", once, |held: &mut i64, cents| *held += cents);
    let choices = [1, 0, 4, 0].map(|value| Choice { value, bound: 100 });
    let run = Source::replay(&Choices::from(choices.to_vec())).draw(&steps);
    assert_eq!(run.steps[0].told.said().shown.flat(), "pay(…)");
}
