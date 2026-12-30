//! "Evaluating Shrinking" (arXiv 2608.09935): how far from the smallest failure shrinking ends, for
//! each property and planted bug of its binary search trees and red-black trees, drawn three ways,
//! and its simply typed lambda calculus and System F with subtyping, drawn two. The programs, the bugs and the properties are
//! written here from "How to Specify It!", textbooks and the paper's printed answers alone.
//!
//! `PROPTASTIC_CHALLENGE_SEEDS=20` shrinks a failure from that many seeds for each task, and
//! prints a line for each, tab-separated: the program, the way its inputs are drawn, the property, the
//! bug, the seed, then what [`line`] says; and for a miss a second line, `Further`, with the least
//! change to its choices that would have taken it on, and the choices after it.

mod benchmark;
mod bst;
mod distance;
mod draw;
mod fsub;
mod fsub_drawn;
mod moves;
mod program;
mod rbt;
mod search;
mod stlc;
mod tree;
mod typed;

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Display;

use proptastic_files::choices::Choices;

use self::benchmark::{Benchmark, Task};
use self::distance::distance;
use self::draw::Way;
pub(super) use self::draw::{read_as, replayed, shortlex};
use self::fsub::Fsub;
use self::moves::{Closer, closer};
use self::program::{BST, RBT};
use self::search::Trees;
use self::stlc::Stlc;
use super::challenge::measuring;
use crate::attempt::{Failure, Outcome};
use crate::checker::{Synchronous, now};
use crate::found::Found;
use crate::run::{stream_seed, tried};
use crate::shrinking::shrunk;
use crate::source::SplitMix64;
use crate::{Source, assume};

/// One failure found and shrunk.
struct Ended<I> {
    before: I,
    after: I,
    choices: Choices,
    /// How many times shrinking ran the property.
    runs: u32,
}

/// How many tries look for a failure, measuring: a red-black tree drawn by its type is seldom valid.
const TRIES: u32 = 100_000;

/// How many seeds have to find nothing before a task's other seeds aren't tried.
const HOPELESS: u64 = 3;

/// The first failure of `task` from `seed`, and what it shrank to: found and shrunk as a run
/// does, but with its choices kept.
fn ended<B: Benchmark>(
    program: &'static B,
    task: &Task<B::Input>,
    way: B::Way,
    seed: u64,
) -> Option<Ended<B::Input>> {
    let domain = program.inputs(way, task);
    let runs = Cell::new(0);
    let mut check = Synchronous(|input: B::Input| {
        runs.set(runs.get() + 1);
        assume(program.valid(task, &input));
        if program.holds(task, &input) {
            Ok(())
        } else {
            Err("fails")
        }
    });
    let mut stream = SplitMix64(stream_seed(
        seed,
        &format!("{} {}", task.property, task.bug),
    ));
    // Judged without a panic, unlike a run's tries, as most trees drawn by type aren't valid.
    let tries = measuring().map_or(B::EVERYDAY_TRIES, |_| TRIES);
    let choices = (0..tries).find_map(|_| {
        let mut source = Source::random(stream.next());
        fails(program, task, &source.draw(&*domain)).then(|| source.choices())
    })?;
    let mut again = Source::replay(&choices);
    let Outcome::Failed(failure) = now(tried(&mut again, &domain, &mut check)) else {
        panic!("{choices} passes when it runs again");
    };
    runs.set(0);
    let found = found_by(choices.clone(), failure, seed);
    let shrunk = now(shrunk(found, (true, None), &domain, &mut check));
    let (before, _) = replayed(&domain, &choices)?;
    let (after, choices) = replayed(&domain, &shrunk.choices)?;
    // Two runs aren't shrinking's: they check the failure before it and after.
    let runs = runs.get() - 2;
    Some(Ended {
        before,
        after,
        choices,
        runs,
    })
}

pub(super) fn found_by(choices: Choices, failure: Failure, seed: u64) -> Found {
    Found {
        choices,
        seed,
        tries: 1,
        discarded: 0,
        from_corpus: false,
        corpus: false,
        saved: false,
        failure,
        shrink_steps: 0,
        shrunk: false,
        flaky: false,
        searched: false,
        replayed: false,
        saved_under: None,
    }
}

/// How one failure's shrink compares with the smallest failures, `smallest`.
struct Score {
    /// How far from the printed answer, or the first of the smallest: before and after.
    printed: (usize, usize),
    /// How far from the nearest of the smallest: before and after.
    nearest: (usize, usize),
    verdict: Verdict,
    /// The simplest choices that draw a smallest failure, if any do.
    simplest: Option<Choices>,
}

/// Where a shrink stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Smallest,
    /// Short of choices that are simpler, as the shrinker orders them, and draw a smallest one.
    Early,
    /// At choices simpler than any that draw a smallest one.
    Drawing,
}

fn scored<B: Benchmark>(
    program: &'static B,
    (task, way): (&Task<B::Input>, B::Way),
    ended: &Ended<B::Input>,
    smallest: &[B::Input],
) -> Score {
    let nearest = |input: &B::Input| {
        smallest
            .iter()
            .map(|one| distance(input, one))
            .min()
            .unwrap()
    };
    let both = |far: &dyn Fn(&B::Input) -> usize| (far(&ended.before), far(&ended.after));
    let drawn = smallest
        .iter()
        .filter_map(|input| program.choices_of(way, task, input));
    let simplest = drawn.min_by(shortlex);
    let is_simpler = |choices: &Choices| shortlex(choices, &ended.choices).is_lt();
    let verdict = match () {
        () if smallest.contains(&ended.after) => Verdict::Smallest,
        () if simplest.as_ref().is_some_and(is_simpler) => Verdict::Early,
        () => Verdict::Drawing,
    };
    Score {
        printed: both(&|input| distance(input, &smallest[0])),
        nearest: both(&nearest),
        verdict,
        simplest,
    }
}

/// What would have taken a shrink that stopped at `ended`'s choices further.
fn next_move<B: Benchmark>(
    program: &'static B,
    task: &Task<B::Input>,
    way: B::Way,
    ended: &Ended<B::Input>,
) -> Closer {
    let domain = program.inputs(way, task);
    let values: Vec<u64> = ended
        .choices
        .choices()
        .iter()
        .map(|choice| choice.value)
        .collect();
    closer(&values, |candidate| {
        let drawn = replayed(&domain, &read_as(candidate));
        drawn.is_some_and(|(input, choices)| {
            shortlex(&choices, &ended.choices).is_lt() && fails(program, task, &input)
        })
    })
}

/// Whether the property fails on `input`, which must be valid to be given to it.
fn fails<B: Benchmark>(program: &B, task: &Task<B::Input>, input: &B::Input) -> bool {
    program.valid(task, input) && !program.holds(task, input)
}

/// The smallest failures of `task`, the printed one first; none where neither the paper nor we
/// know one that fails.
fn answers<B: Benchmark>(
    program: &B,
    task: &Task<B::Input>,
    known: &mut B::Known,
) -> Vec<B::Input> {
    let ours = program.ours(task);
    let Some(printed) = task.printed.as_ref().filter(|_| ours.is_empty()) else {
        return ours;
    };
    let most = program.size(printed);
    let mut all = program.smallest(task, most, known).unwrap_or_default();
    if let Some(at) = all.iter().position(|input| input == printed) {
        all.swap(0, at);
    }
    all
}

/// Which of the tasks to measure, the first and how many on the next: every one, or, with
/// `PROPTASTIC_CHALLENGE_PART=2/4`, the second of each four, so four processes share them.
fn part() -> (usize, usize) {
    let Ok(part) = std::env::var("PROPTASTIC_CHALLENGE_PART") else {
        return (0, 1);
    };
    let (first, of) = part.split_once('/').unwrap();
    (first.parse::<usize>().unwrap() - 1, of.parse().unwrap())
}

/// Shrinks `program`'s tasks, their inputs drawn by `way`. Where a person asks to measure, every
/// one from as many seeds, each printed; else a few, `least` of which must end at a smallest
/// failure, as they do today.
fn measure<B: Benchmark>(program: &'static B, way: B::Way, least: usize) {
    let mut known = B::Known::default();
    if let Some(seeds) = measuring() {
        let (first, step) = part();
        for task in program.tasks().iter().skip(first).step_by(step) {
            let smallest = answers(program, task, &mut known);
            printed((program, way), task, seeds, &smallest);
        }
        return;
    }
    let tasks = program.tasks();
    let reached = tasks.iter().step_by(B::EVERYDAY).filter(|task| {
        let smallest = answers(program, task, &mut known);
        ended(program, task, way, 1).is_some_and(|ended| smallest.contains(&ended.after))
    });
    let reached = reached.count();
    assert!(
        reached >= least,
        "{reached} of the tasks ended at a smallest failure, not {least}"
    );
}

/// Prints a line for each seed's shrink of `task`.
fn printed<B: Benchmark>(
    (program, way): (&'static B, B::Way),
    task: &Task<B::Input>,
    seeds: u64,
    smallest: &[B::Input],
) {
    let mut unsolved = 0;
    // What would have taken each end further, the same however it was reached.
    let mut further = HashMap::new();
    for seed in 1..=seeds {
        if seed > HOPELESS && unsolved == seed - 1 {
            return;
        }
        let place = format!(
            "{}\t{way:?}\t{}\t{}\t{seed}",
            program.name(),
            task.property,
            task.bug
        );
        let Some(ended) = ended(program, task, way, seed) else {
            unsolved += 1;
            println!("{place}\tUnsolved");
            continue;
        };
        let score = (!smallest.is_empty()).then(|| scored(program, (task, way), &ended, smallest));
        println!("{place}\t{}", line(&ended, score.as_ref()));
        if score.is_some_and(|score| score.verdict != Verdict::Smallest) {
            let known = further.entry(ended.after.clone());
            let closer = known.or_insert_with(|| next_move(program, task, way, &ended));
            let (kind, choices) = closer.clone().unwrap_or(("none found", vec![]));
            println!("{place}\tFurther\t{kind}\t{choices:?}");
        }
    }
}

/// What a measured task says: the verdict, how far from the printed answer before and after, how
/// far from the nearest smallest before and after, the runs, the input before and after, and the
/// choices it ended at, then the simplest that draw a smallest failure.
fn line<I: Display>(ended: &Ended<I>, score: Option<&Score>) -> String {
    let Ended {
        before,
        after,
        choices,
        runs,
    } = ended;
    let shrink = format!("{runs}\t{before}\t{after}\t{}", choices.text());
    let Some(score) = score else {
        return format!("Unknown\t\t\t\t\t{shrink}\t");
    };
    let ((a, b), (c, d)) = (score.printed, score.nearest);
    let simplest = score
        .simplest
        .as_ref()
        .map(|simplest| simplest.text().to_string());
    let simplest = simplest.unwrap_or_default();
    format!(
        "{:?}\t{a}\t{b}\t{c}\t{d}\t{shrink}\t{simplest}",
        score.verdict
    )
}

#[test]
fn search_trees_of_any_shape_shrink() {
    measure(&BST, Way::Any, 10);
}

#[test]
fn valid_search_trees_shrink() {
    measure(&BST, Way::Valid, 13);
}

#[test]
fn search_trees_built_by_inserts_shrink() {
    measure(&BST, Way::Built, 14);
}

#[test]
fn red_black_trees_of_any_shape_shrink() {
    measure(&RBT, Way::Any, 7);
}

#[test]
fn valid_red_black_trees_shrink() {
    measure(&RBT, Way::Valid, 7);
}

#[test]
fn red_black_trees_built_by_inserts_shrink() {
    measure(&RBT, Way::Built, 7);
}

#[test]
fn lambda_terms_of_any_shape_shrink() {
    measure(&Stlc, typed::Way::Any, 13);
}

#[test]
fn well_typed_lambda_terms_shrink() {
    measure(&Stlc, typed::Way::Valid, 12);
}

/// Only measured, as hardly any term drawn by type has a type: a hundred thousand tries seldom
/// find a failure, so every day it would shrink nothing.
#[test]
fn system_f_terms_of_any_shape_shrink() {
    if measuring().is_some() {
        measure(&Fsub, typed::Way::Any, 0);
    }
}

#[test]
fn well_typed_system_f_terms_shrink() {
    measure(&Fsub, typed::Way::Valid, 6);
}

/// Whether the bug planted is the paper's: the printed answer fails, and nothing smaller does.
fn matches<B: Benchmark>(
    program: &B,
    task: &Task<B::Input>,
    known: &mut B::Known,
) -> Result<(), String> {
    let Some(printed) = &task.printed else {
        return Ok(());
    };
    let name = format!("{} {}: {printed}", task.property, task.bug);
    if program.holds(task, printed) {
        return Err(format!("{name} passes"));
    }
    let most = program.size(printed);
    let smallest = program.smallest(task, most, known).unwrap();
    if program.size(&smallest[0]) < most {
        return Err(format!("{name} isn't the smallest: {}", smallest[0]));
    }
    Ok(())
}

#[test]
fn the_search_trees_bugs_are_the_paper_s() {
    let mut trees = Trees::default();
    let tasks = BST.tasks();
    assert_eq!(tasks.len(), 53);
    let differ: Vec<String> = tasks
        .iter()
        .filter_map(|task| matches(&BST, task, &mut trees).err())
        .collect();
    assert_eq!(differ, Vec::<String>::new());
}

/// One printed answer can't fail: it deletes a key the tree doesn't have, which changes nothing,
/// then says two inserts of one entry into one tree differ. No bug in `insert` alone does that.
const CAN_T_FAIL: &str = "InsertDelete no_balance_insert_2: ((T (B) (E) 0 0 (E)),1,1,0) passes";

#[test]
fn the_red_black_trees_bugs_are_the_paper_s() {
    let mut trees = Trees::default();
    let tasks = RBT.tasks();
    assert_eq!(tasks.len(), 58);
    assert_eq!(
        tasks.iter().filter(|task| task.printed.is_some()).count(),
        34
    );
    let differ: Vec<String> = tasks
        .iter()
        .filter_map(|task| matches(&RBT, task, &mut trees).err())
        .collect();
    assert_eq!(differ, [CAN_T_FAIL]);
}

/// How large the inputs are that the everyday run looks through for a failure smaller than ours,
/// and the most a person's asking to measure does: past it a search takes minutes.
const EVERYDAY_SIZE: usize = 11;
const MEASURED_SIZE: usize = 18;

#[test]
fn the_answers_we_found_fail_and_nothing_smaller_does() {
    let most = if measuring().is_some() {
        MEASURED_SIZE
    } else {
        EVERYDAY_SIZE
    };
    let mut trees = Trees::of_zeroes();
    let mut unknown = Vec::new();
    for task in RBT.tasks().iter().filter(|task| task.printed.is_none()) {
        let ours = RBT.ours(task);
        assert!(ours.iter().all(|input| !RBT.holds(task, input)), "{task:?}");
        assert!(
            ours.iter().all(|input| Benchmark::valid(&RBT, task, input)),
            "{task:?}"
        );
        let least = ours.first().map_or(usize::MAX, |input| RBT.size(input));
        assert!(
            ours.iter().all(|input| RBT.size(input) == least),
            "{task:?}"
        );
        let mut found = RBT.smallest(task, most, &mut trees).unwrap_or_default();
        assert_eq!(found.is_empty(), least > most, "{task:?}: {found:?}");
        found.retain(|input| !ours.contains(input));
        assert_eq!(found, [], "{task:?}");
        if ours.is_empty() {
            unknown.push(format!("{} {}", task.property, task.bug));
        }
    }
    // Its smallest failure is past size 38: this bug shows only where the join is under others.
    assert_eq!(unknown, ["DeleteValid miscolor_join_1"]);
}

/// Whether `program` keeps every property its tasks name with no bug planted, on every input up to
/// `most` in size, so a failure is its bug's.
fn is_sound<B: Benchmark>(program: &B, most: usize) -> bool {
    let mut known = B::Known::default();
    program.tasks().into_iter().all(|task| {
        let sound = Task {
            bug: "",
            printed: None,
            ..task
        };
        program.smallest(&sound, most, &mut known).is_none()
    })
}

#[test]
fn the_programs_with_no_bug_never_fail() {
    assert!(is_sound(&BST, 5));
    assert!(is_sound(&RBT, 5));
    assert!(is_sound(&Stlc, 8));
    assert!(is_sound(&Fsub, 6));
}

#[test]
fn the_lambda_calculus_s_bugs_are_the_paper_s() {
    let mut known = Default::default();
    let tasks = Stlc.tasks();
    assert_eq!(tasks.len(), 20);
    let differ: Vec<String> = tasks
        .iter()
        .filter_map(|task| matches(&Stlc, task, &mut known).err())
        .collect();
    assert_eq!(differ, Vec::<String>::new());
}

#[test]
fn a_well_typed_draw_always_has_a_type() {
    let domain = typed::terms(typed::Way::Valid);
    for seed in 0..1_000 {
        let term = Source::random(seed).draw(&*domain);
        assert!(term.type_in(&mut vec![]).is_some(), "{term}");
    }
}

/// So a miss is the shrinker's or the order of the choices, not a failure that can't be drawn.
#[test]
fn the_lambda_calculus_s_answers_can_be_drawn_both_ways() {
    for task in Stlc.tasks() {
        let printed = task.printed.as_ref().unwrap();
        for way in [typed::Way::Any, typed::Way::Valid] {
            assert!(
                Stlc.choices_of(way, &task, printed).is_some(),
                "{way:?} {task:?}"
            );
        }
    }
}

/// How large the terms are that are looked through for a failure smaller than the paper's, or one
/// tied with it that we don't list, every day and measuring: there are 8 million of size 10, the
/// largest answers', which took a search outside this suite.
const EVERYDAY_TERM: usize = 6;
const MEASURED_TERM: usize = 9;

#[test]
fn system_f_s_bugs_are_the_paper_s() {
    let most = measuring().map_or(EVERYDAY_TERM, |_| MEASURED_TERM);
    let mut known = Default::default();
    let tasks = Fsub.tasks();
    assert_eq!(tasks.len(), 36);
    for task in &tasks {
        let tied = Fsub.ours(task);
        assert_eq!(tied.first(), task.printed.as_ref());
        assert!(tied.iter().all(|term| fails(&Fsub, task, term)), "{task:?}");
        let least = Fsub.size(&tied[0]);
        assert!(tied.iter().all(|term| Fsub.size(term) == least), "{task:?}");
        let found = Fsub.smallest(task, most, &mut known).unwrap_or_default();
        assert_eq!(found.is_empty(), least > most, "{task:?}: {found:?}");
        assert!(found.iter().all(|term| tied.contains(term)), "{found:?}");
        assert!(found.is_empty() || found.len() == tied.len(), "{task:?}");
    }
}

#[test]
fn a_well_typed_draw_of_system_f_always_has_a_type() {
    let domain = fsub_drawn::terms(typed::Way::Valid);
    for seed in 0..1_000 {
        let term = Source::random(seed).draw(&*domain);
        let ty = fsub::Around::nothing("").type_of(&term);
        assert!(ty.is_some(), "{term}");
    }
}

/// Two bugs' answers are six levels deep, where a type that holds itself is drawn five.
#[test]
fn all_but_two_of_system_f_s_answers_can_be_drawn_both_ways() {
    let can_t = |way| {
        let mut tasks = Fsub.tasks();
        tasks.retain(|task| {
            let printed = task.printed.as_ref().unwrap();
            Fsub.choices_of(way, task, printed).is_none()
        });
        tasks.iter().map(|task| task.bug).collect::<Vec<_>>()
    };
    let deep = ["tsubst_all_no_tshift", "subst_typ_tabs_no_shift"];
    assert_eq!(can_t(typed::Way::Any), [deep, deep].concat());
    assert_eq!(can_t(typed::Way::Valid), [""; 0]);
}
