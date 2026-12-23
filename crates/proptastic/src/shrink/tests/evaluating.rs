//! The search tree half of "Evaluating Shrinking" (arXiv 2608.09935): how far from the smallest
//! failure shrinking ends, for each property and planted bug of its binary search trees and
//! red-black trees, their trees drawn three ways. The programs, the bugs and the properties are
//! written here from "How to Specify It!", textbooks and the paper's printed answers alone.
//!
//! `PROPTASTIC_CHALLENGE_SEEDS=20` shrinks a failure from that many seeds for each task, and
//! prints a line for each, tab-separated: the program, the way its trees are drawn, the property, the
//! bug, the seed, then what [`line`] says.

mod bst;
mod distance;
mod draw;
mod program;
mod search;
mod tree;

use std::cell::Cell;

use proptastic_files::choices::Choices;

use self::distance::distance;
use self::draw::{Way, choices_of, inputs, replayed, shortlex};
use self::program::{BST, Program, Task};
use self::search::{Trees, size, smallest};
use self::tree::Input;
use super::challenge::measuring;
use crate::attempt::{Failure, Outcome};
use crate::checker::{Synchronous, now};
use crate::found::Found;
use crate::run::{stream_seed, tried};
use crate::shrinking::shrunk;
use crate::source::SplitMix64;
use crate::{Source, assume};

/// One failure found and shrunk.
struct Ended {
    before: Input,
    after: Input,
    choices: Choices,
    /// How many times shrinking ran the property.
    runs: u32,
}

/// How many tries look for a failure.
const TRIES: u32 = 100_000;

/// The first failure of `task` from `seed`, and what it shrank to: found and shrunk as a run
/// does, but with its choices kept.
fn ended(program: &'static Program, task: &Task, way: Way, seed: u64) -> Option<Ended> {
    let domain = inputs(program, way, task.shape());
    let runs = Cell::new(0);
    let mut check = Synchronous(|input: Input| {
        runs.set(runs.get() + 1);
        assume(input.trees.iter().all(program.valid));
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
    let fails =
        |input: &Input| input.trees.iter().all(program.valid) && !program.holds(task, input);
    let choices = (0..TRIES).find_map(|_| {
        let mut source = Source::random(stream.next());
        fails(&source.draw(&*domain)).then(|| source.choices())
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

fn found_by(choices: Choices, failure: Failure, seed: u64) -> Found {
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

fn scored(program: &'static Program, way: Way, ended: &Ended, smallest: &[Input]) -> Score {
    let nearest = |input: &Input| {
        smallest
            .iter()
            .map(|one| distance(input, one))
            .min()
            .unwrap()
    };
    let both = |far: &dyn Fn(&Input) -> usize| (far(&ended.before), far(&ended.after));
    let drawn = smallest
        .iter()
        .filter_map(|input| choices_of(program, way, input));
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

/// The smallest failures of `task`, the printed one first.
fn answers(program: &Program, task: &Task, trees: &mut Trees) -> Vec<Input> {
    let most = task.printed.as_ref().map_or(MOST, size);
    let mut all = smallest(program, task, most, trees).unwrap_or_default();
    if let Some(printed) = &task.printed {
        all.retain(|input| input != printed);
        all.insert(0, printed.clone());
    }
    all
}

/// How large an input we look for where the paper has no answer.
const MOST: usize = 12;

/// Every how many tasks the everyday run shrinks one, from one seed, to stay quick.
const EVERYDAY: usize = 4;

/// Shrinks `program`'s tasks, their trees drawn by `way`. Where a person asks to measure, every
/// one from as many seeds, each printed; else a few, `least` of which must end at a smallest
/// failure, as they do today.
fn measure(program: &'static Program, way: Way, least: usize) {
    let (seeds, every) = measuring().map_or((1, EVERYDAY), |seeds| (seeds, 1));
    let mut trees = Trees::default();
    let mut reached = 0;
    for task in program.tasks().iter().step_by(every) {
        let smallest = answers(program, task, &mut trees);
        for seed in 1..=seeds {
            let ended = ended(program, task, way, seed);
            let score = ended.as_ref().filter(|_| !smallest.is_empty());
            let score = score.map(|ended| scored(program, way, ended, &smallest));
            let is_smallest = |score: &Score| score.verdict == Verdict::Smallest;
            reached += usize::from(score.as_ref().is_some_and(is_smallest));
            if measuring().is_some() {
                let place = format!("{}\t{way:?}\t{}\t{}", program.name, task.property, task.bug);
                println!("{place}\t{seed}\t{}", line(ended.as_ref(), score.as_ref()));
            }
        }
    }
    assert!(
        reached >= least,
        "{reached} of the tasks ended at a smallest failure, not {least}"
    );
}

/// What a measured task says: the verdict, how far from the printed answer before and after, how
/// far from the nearest smallest before and after, the runs, the input before and after, and the
/// choices it ended at, then the simplest that draw a smallest failure.
fn line(ended: Option<&Ended>, score: Option<&Score>) -> String {
    let Some(ended) = ended else {
        return "Unsolved".to_string();
    };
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
    measure(&BST, Way::Any, 8);
}

#[test]
fn valid_search_trees_shrink() {
    measure(&BST, Way::Valid, 12);
}

#[test]
fn search_trees_built_by_inserts_shrink() {
    measure(&BST, Way::Built, 12);
}

/// Whether the bug planted is the paper's: the printed answer fails, and nothing smaller does.
fn matches(program: &Program, task: &Task, trees: &mut Trees) -> Result<(), String> {
    let Some(printed) = &task.printed else {
        return Ok(());
    };
    let name = format!("{} {}: {printed}", task.property, task.bug);
    if program.holds(task, printed) {
        return Err(format!("{name} passes"));
    }
    let most = size(printed);
    let smallest = smallest(program, task, most, trees).unwrap();
    if size(&smallest[0]) < most {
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
