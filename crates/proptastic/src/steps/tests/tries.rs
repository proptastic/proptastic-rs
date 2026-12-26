//! How many tries a stateful property makes unless it says (decision 185): 500 for each step it can
//! take, and at least 1,000, as a bug needs its steps in an order. Steps given as values count each
//! case their domain picks between.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashSet};

use proptastic_files::manifest;

use super::*;
use crate::checker::now;
use crate::settings::stateful_tries;
use crate::{elements, one_of, weighted};

/// The settings for a run whose files go under `dir`, with no corpus and nothing replayed, and
/// `variables`.
fn settings_with(dir: &Path, variables: &[(&str, &str)]) -> Result<Settings, String> {
    let mut map: HashMap<String, String> = HashMap::from([
        (
            "PROPTASTIC_DIR".into(),
            dir.join("out").display().to_string(),
        ),
        ("PROPTASTIC_CORPUS".into(), "off".into()),
        ("PROPTASTIC_REPLAY".into(), "false".into()),
    ]);
    for (name, value) in variables {
        map.insert((*name).into(), (*value).into());
    }
    Settings::read(&|name| map.get(name).cloned())
}

/// Steps on a count, `count` of them, each try's start counted in `started`.
fn counting(count: u32, started: &Rc<Cell<u32>>) -> Steps<u32> {
    let starts = Rc::clone(started);
    let mut steps = steps(move || {
        starts.set(starts.get() + 1);
        0_u32
    });
    for by in 1..=count {
        steps = steps.step(&format!("add {by}"), (), move |counter: &mut u32, ()| {
            *counter += by;
        });
    }
    steps
}

/// How many tries the stateful test of `steps`, made as `chain` says, started under `variables`,
/// and how many its line in the manifest says it makes.
fn tried(
    started: &Rc<Cell<u32>>,
    steps: Steps<u32>,
    chain: impl FnOnce(Chain<u32>) -> Chain<u32>,
    variables: &[(&str, &str)],
) -> (u32, u64) {
    let dir = scratch();
    let property = for_all(steps)
        .seed(0x5eed)
        .allow("nondeterministic", "counts its tries");
    chain(property)
        .played(settings_with(&dir, variables))
        .unwrap();
    let in_the_manifest = manifest_tries(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    (started.get(), in_the_manifest)
}

/// The tries the manifest under `dir` says this test's property makes.
fn manifest_tries(dir: &Path) -> u64 {
    let manifest = manifest::read(&dir.join("out")).unwrap().unwrap();
    manifest.property(&id()).unwrap().tries
}

#[test]
fn a_stateful_property_makes_five_hundred_tries_for_each_step() {
    let started = Rc::new(Cell::new(0));
    let made = tried(&started, counting(4, &started), |chain| chain, &[]);
    assert_eq!(made, (2_000, 2_000));
}

#[test]
fn a_stateful_property_makes_a_thousand_tries_at_least() {
    let started = Rc::new(Cell::new(0));
    let made = tried(&started, counting(1, &started), |chain| chain, &[]);
    assert_eq!(made, (1_000, 1_000));
}

/// How many tries a stateful test makes whose steps are the values of `domain`.
fn tries_of<T: SourceForm + 'static>(domain: impl IntoDomain<T, Domain: 'static>) -> u32 {
    let started = Rc::new(Cell::new(0));
    let starts = Rc::clone(&started);
    let values = steps_of(
        move || {
            starts.set(starts.get() + 1);
            0_u32
        },
        domain,
        |counter: &mut u32, _| *counter += 1,
    );
    tried(&started, values, |chain| chain, &[]).0
}

#[test]
fn a_value_that_isnt_one_of_several_cases_is_one_step() {
    assert_eq!(tries_of(0..=3_u32), 1_000);
    assert_eq!(tries_of(elements([1_u32, 2, 3, 4])), 1_000);
}

/// So an enum drawn by hand counts each part it's drawn from.
#[test]
fn a_one_of_adds_up_its_parts() {
    let small = || 0..=3_u32;
    let doubled = integers::<u32>().at_most(3).map(|n| n * 2);
    let parts = one_of((small(), weighted(3, doubled), one_of((small(), small()))));
    assert_eq!(tries_of(parts), 2_000);
}

#[test]
fn elements_count_the_variants_among_them() {
    let results = [Ok(1_u8), Err(1_u8), Ok(2), Err(2)];
    assert_eq!(elements(results).cases(), 2);
    assert_eq!(
        elements([Ordering::Less, Ordering::Equal, Ordering::Greater]).cases(),
        3
    );
}

/// A named step is one, whatever its argument.
#[test]
fn a_named_step_of_several_cases_is_one_step() {
    let started = Rc::new(Cell::new(0));
    let amounts = || 0..=3_u32;
    let any_of_three = one_of((amounts(), amounts(), amounts()));
    let steps = counting(0, &started).step("add", any_of_three, |_: &mut u32, _| {});
    let made = tried(&started, steps, |chain| chain, &[]);
    assert_eq!(made, (1_000, 1_000));
}

#[test]
fn tries_it_says_win() {
    let started = Rc::new(Cell::new(0));
    let made = tried(&started, counting(4, &started), |chain| chain.tries(7), &[]);
    assert_eq!(made, (7, 7));
    let none = Rc::new(Cell::new(0));
    let made = tried(&none, counting(4, &none), |chain| chain.tries(0), &[]);
    assert_eq!(made, (0, 0));
}

#[test]
fn the_tries_setting_wins_over_the_stateful_default() {
    let started = Rc::new(Cell::new(0));
    let tries = [("PROPTASTIC_TRIES", "3")];
    let made = tried(&started, counting(4, &started), |chain| chain, &tries);
    assert_eq!(made, (3, 3));
}

#[test]
fn the_profiles_take_the_stateful_default_as_the_chain_s() {
    let own = Rc::new(Cell::new(0));
    let pr = [("PROPTASTIC_PROFILE", "pr")];
    let made = tried(&own, counting(4, &own), |chain| chain, &pr);
    assert_eq!(made, (2_000, 2_000));
    let many = Rc::new(Cell::new(0));
    let nightly = [("PROPTASTIC_PROFILE", "nightly")];
    let made = tried(&many, counting(1, &many), |chain| chain, &nightly);
    assert_eq!(made, (10_000, 10_000));
}

#[test]
fn a_property_of_values_still_makes_a_hundred() {
    let dir = scratch();
    let mut tried = 0;
    for_all(integers::<i64>())
        .seed(0x5eed)
        .allow("nondeterministic", "counts its tries")
        .run(settings(&dir), |_| tried += 1)
        .unwrap();
    assert_eq!((tried, manifest_tries(&dir)), (100, 100));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_default_is_five_hundred_for_each_step_and_a_thousand_at_least() {
    assert_eq!(stateful_tries(0), 1_000);
    assert_eq!(stateful_tries(1), 1_000);
    assert_eq!(stateful_tries(2), 1_000);
    assert_eq!(stateful_tries(3), 1_500);
    assert_eq!(stateful_tries(4), 2_000);
    assert_eq!(stateful_tries(5), 2_500);
    assert_eq!(stateful_tries(12), 6_000);
    assert_eq!(stateful_tries(usize::MAX), u32::MAX);
}

/// Each run's steps, as taken, in order: `tries` of them, or the default's when none.
fn runs_drawn(tries: Option<u32>) -> Vec<String> {
    let runs = Rc::new(RefCell::new(Vec::<String>::new()));
    let each = || Rc::clone(&runs);
    let (starts, adds, doubles, resets) = (each(), each(), each(), each());
    let steps = steps(move || starts.borrow_mut().push(String::new()))
        .step("add", 0..=9_u8, move |_: &mut (), amount| {
            mark(&adds, amount)
        })
        .step("double", (), move |_: &mut (), ()| mark(&doubles, "double"))
        .step("reset", (), move |_: &mut (), ()| mark(&resets, "reset"));
    let property = for_all(steps)
        .seed(0x5eed)
        .allow("nondeterministic", "records its runs");
    let property = match tries {
        Some(tries) => property.tries(tries),
        None => property,
    };
    let dir = scratch();
    property.played(settings(&dir)).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    runs.take()
}

/// Adds `step` to the run going on, the last of `runs`.
fn mark(runs: &RefCell<Vec<String>>, step: impl std::fmt::Display) {
    let mut runs = runs.borrow_mut();
    let run = runs.last_mut().unwrap();
    run.push_str(&format!(" {step}"));
}

/// A seed draws the same inputs: the first 100 runs of the stateful default are the runs 100 tries
/// drew, so a failure a default run found within 100 tries is found again.
#[test]
fn the_first_hundred_runs_are_the_ones_a_hundred_tries_drew() {
    let hundred = runs_drawn(Some(100));
    let by_default = runs_drawn(None);
    assert_eq!(by_default.len(), 1_500);
    assert_eq!(hundred, by_default[..100]);
}

/// Orders on a desk that checks each against its position alone, and the world around it.
struct RaceDesk {
    position: u32,
    filled: u32,
    placed: HashSet<&'static str>,
    live: BTreeSet<&'static str>,
}

impl RaceDesk {
    fn new() -> Self {
        Self {
            position: 70,
            filled: 0,
            placed: HashSet::new(),
            live: BTreeSet::new(),
        }
    }

    fn reserve(&mut self, order: &'static str) {
        if self.placed.insert(order) && self.position + 15 <= 100 {
            self.live.insert(order);
        }
    }

    fn execute(&mut self, order: &'static str) {
        if self.live.remove(order) {
            self.position += 15;
            self.filled += 15;
        }
    }
}

/// The guides' race, which the spectastic spike's test missed at 100 tries: three orders of 15 can
/// all pass a check that forgets what's reserved, from 70 of a limit of 100.
fn the_race() -> Steps<RaceDesk> {
    let orders = || elements(["A", "B", "C"]);
    steps(RaceDesk::new)
        .step("reserve", orders(), RaceDesk::reserve)
        .step("execute", orders(), RaceDesk::execute)
        .step("crash", orders(), |desk: &mut RaceDesk, order| {
            desk.live.remove(order);
        })
        .step("time passes", (), |_: &mut RaceDesk, ()| {})
        .invariant("within the limit", |desk| 70 + desk.filled <= 100)
}

/// A try finds the race about once in 300, so the default finds it from every seed, and 100 tries
/// from fewer than half.
#[test]
fn the_default_finds_the_race_that_a_hundred_tries_miss() {
    let dir = scratch();
    let unshrunk = || settings_with(&dir, &[("PROPTASTIC_SHRINK", "false")]);
    let mut found_in_a_hundred = 0;
    for seed in 1..=20 {
        let by_default = for_all(the_race()).seed(seed).played(unshrunk());
        assert!(by_default.is_err(), "seed {seed}");
        let hundred = for_all(the_race()).seed(seed).tries(100).played(unshrunk());
        found_in_a_hundred += u32::from(hundred.is_err());
    }
    assert!(found_in_a_hundred < 10, "{found_in_a_hundred}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `.check_async()` makes the same default as `.check()`.
#[test]
fn awaited_steps_make_the_stateful_default() {
    let started = Rc::new(Cell::new(0));
    let dir = scratch();
    let property = for_all(counting(3, &started))
        .seed(0x5eed)
        .allow("nondeterministic", "counts its tries");
    now(property.awaited(settings(&dir))).unwrap();
    assert_eq!((started.get(), manifest_tries(&dir)), (1_500, 1_500));
    let _ = std::fs::remove_dir_all(&dir);
}
