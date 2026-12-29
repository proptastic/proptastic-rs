//! A quarter of the runs leave some steps out, so a buffer only `put` fills comes to be full,
//! however the steps are given: drawn from all five each time, 9 puts before a take come up once
//! in some 20,000 runs.

use super::*;
use crate::{elements, from_state, shared_steps};

/// Runs drawn from `domain` until `full` says one is, from `seed`: at most the 2,500 tries five
/// steps make.
fn runs_to_full<T>(domain: &impl Domain<T>, full: impl Fn(&T) -> bool, seed: u64) -> Option<u64> {
    (1..=2_500).find(|n| full(&domain.draw(&mut Source::random(seed * 10_000 + n))))
}

/// Whether taking `steps` in order puts 9 more than are taken: 0 puts, 1 takes, 4 clears.
fn overflows(steps: impl IntoIterator<Item = usize>) -> bool {
    let mut held = 0_usize;
    steps.into_iter().any(|step| {
        held = match step {
            0 => held + 1,
            1 => held.saturating_sub(1),
            4 => 0,
            _ => held,
        };
        held > 8
    })
}

const NAMES: [&str; 5] = ["put", "take", "peek", "size", "clear"];

#[test]
fn named_steps_fill_a_buffer() {
    let named = NAMES.iter().fold(steps(|| ()), |steps, name| {
        steps.step(name, (), |_: &mut (), ()| ())
    });
    let full = |run: &Run<()>| overflows(run.steps.iter().map(|step| step.kind));
    for seed in 1..=20 {
        assert!(runs_to_full(&named, full, seed).is_some(), "seed {seed}");
    }
}

#[test]
fn steps_drawn_as_the_run_goes_fill_a_buffer() {
    let named = NAMES.iter().fold(steps(|| ()), |steps, name| {
        steps.step(name, from_state(|_: &()| 0..=1_u8), |_: &mut (), _| ())
    });
    let full = |run: &Run<()>| overflows(run.steps.iter().map(|step| step.kind));
    for seed in 1..=20 {
        assert!(runs_to_full(&named, full, seed).is_some(), "seed {seed}");
    }
}

/// Each value is its step's place in `NAMES`, read back from its shown text.
#[test]
fn steps_given_as_values_fill_a_buffer() {
    let shown = |step: &Drawn<()>| {
        let said = step.told.said().shown.flat();
        said.parse::<usize>().unwrap()
    };
    let full = |run: &Run<()>| overflows(run.steps.iter().map(shown));
    let one = |n: usize| elements([n]);
    let values = steps_of(
        || (),
        one_of((one(0), one(1), one(2), one(3), one(4))),
        |_: &mut (), _| (),
    );
    for seed in 1..=20 {
        assert!(runs_to_full(&values, full, seed).is_some(), "seed {seed}");
    }
}

#[test]
fn steps_on_threads_leave_some_out_too() {
    let shared = NAMES.iter().fold(shared_steps(|| ()), |steps, name| {
        steps.step(name, (), |_: &(), ()| ())
    });
    let alone = (0..1_000)
        .filter(|&seed| {
            let mut source = Source::random(seed);
            let _ = shared.draw(&mut source);
            // A step's choices are its flag, its part and its pick, the only ones bounded by 4.
            let choices = source.choices();
            let mut picks = choices.choices().iter().filter(|choice| choice.bound == 4);
            let first = picks.next().map(|choice| choice.value);
            choices.choices().len() > 18 && picks.all(|choice| Some(choice.value) == first)
        })
        .count();
    // With every step in every run, 6 picks alike come up about once in 12,000 runs.
    assert!(alone > 3, "{alone} runs of 6 steps or more took one alone");
}

/// Only steps are left out: a named step's argument is drawn from all its values in every run.
#[test]
fn a_named_steps_arguments_are_drawn_from_all() {
    let named = steps(|| ())
        .step("put", elements(["a", "b"]), |_: &mut (), _| ())
        .step("take", (), |_: &mut (), ()| ());
    let (mut long, mut alike) = (0, 0);
    for seed in 0..20_000 {
        let run = named.draw(&mut Source::random(seed));
        let puts = run.steps.iter().filter(|step| step.kind == 0);
        let items: Vec<String> = puts.map(|step| step.told.said().shown.flat()).collect();
        if items.len() >= 10 {
            long += 1;
            alike += u32::from(items.iter().all(|item| *item == items[0]));
        }
    }
    // Ten draws of two values come out alike once in 512; were one left out, once in six or so.
    assert!(long > 200 && alike * 50 < long, "{alike} of {long}");
}
