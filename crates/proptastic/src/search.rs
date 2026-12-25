//! The coverage-guided search inside `check` (decision 69, D6), in place of a property's random
//! tries when `fuzz` arms it ([`armed`], R15). Each input is a kept one's choices changed
//! ([`changes`]), the newer kept inputs likelier, one in three also taking a value the code
//! compared with ([`dictionary`]); one input in sixteen is drawn afresh, so the search keeps the
//! random tries' reach. An input is kept when it reaches a feature none before it did, an edge of
//! the compiler's coverage at its count's bucket, whether a filter or an assumption let it through
//! or not, of the edges that guide it: not proptastic's own code's, nor core's checks of an
//! address, which branch on where the process's memory falls, so a seed searches the same way
//! wherever that is. Every edge reached that counts is counted. It runs until its time is up,
//! it's stopped, or an input fails.
//!
//! The loop is in this library, a dependency the coverage wrapper never instruments, so every
//! input runs through one call site, between a reset of the counters and a snapshot of them
//! ([`probes`]): what moved is the input's own. The counters are the process's, so the search runs
//! one property in a process of its own (E21).

use std::time::{Duration, Instant};

use proptastic_files::choices::Choices;
use proptastic_probes::Features;

use crate::Source;
use crate::attempt::{Failure, Outcome};
use crate::splittable::Splittable;

pub(crate) mod armed;
mod changes;
mod dictionary;
#[cfg(test)]
pub(crate) mod fake;
pub(crate) mod hang;
mod input;
pub(crate) mod probes;

use armed::Armed;
use dictionary::Dictionary;
use hang::{Held, Noted};
use input::Input;

/// One input in sixteen is drawn afresh, so the search keeps the random tries' reach.
const FRESH: u64 = 16;

/// How often the search says how it's going.
const PROGRESS: Duration = Duration::from_secs(1);

/// How a search is going: tries run, those no filter or assumption rejected, inputs kept, the
/// features they reached (an edge at a count's bucket), the edges reached, and the edges loaded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Progress {
    pub tries: u64,
    pub valid: u64,
    pub kept: u64,
    pub features: u64,
    pub edges: u64,
    pub loaded: u64,
}

impl Progress {
    /// The counts, in the order `PROGRESS` says them.
    pub(crate) fn counts(&self) -> [u64; 6] {
        [
            self.tries,
            self.valid,
            self.kept,
            self.features,
            self.edges,
            self.loaded,
        ]
    }
}

/// How a search ended: the input that failed, if one did, with what it said; its last progress;
/// and the inputs it kept, each with how many features it was the first to reach.
pub(crate) struct Ended {
    pub failed: Option<(Choices, Failure)>,
    pub progress: Progress,
    pub kept: Vec<Choices>,
    pub reached: Vec<usize>,
}

/// One search, as it goes.
pub(crate) struct Search<'a> {
    armed: &'a Armed,
    random: Splittable,
    /// The features of the branches that guide it, which decide what it keeps.
    features: Features,
    /// The features of every branch reached, which count the edges it reached.
    seen: Features,
    dictionary: Dictionary,
    kept: Vec<Input>,
    reached: Vec<usize>,
    tries: u64,
    valid: u64,
    loaded: u64,
    /// The counts after an input, kept from one to the next.
    counts: Vec<u8>,
}

impl<'a> Search<'a> {
    pub(crate) fn new(armed: &'a Armed) -> Self {
        Self {
            armed,
            random: Splittable::new(armed.seed),
            features: Features::new(),
            seen: Features::new(),
            dictionary: Dictionary::default(),
            kept: Vec::new(),
            reached: Vec::new(),
            tries: 0,
            valid: 0,
            loaded: armed.probes.loaded() as u64,
            counts: Vec::new(),
        }
    }

    /// Searches from `seeds`, the inputs kept before and the corpus's entries, running each input
    /// through `run`, until the search ends. `run` draws the input, then tells the watch it's
    /// handed `true` just before the check itself runs and `false` once it returns: the comparisons
    /// are the check's, not those of the draw's generic code or the try's own futures, which are
    /// compiled into the user's crate and instrumented with it.
    pub(crate) async fn run(
        mut self,
        seeds: &[Choices],
        mut run: impl AsyncFnMut(&mut Source, &dyn Fn(bool)) -> Outcome,
    ) -> Ended {
        let started = Instant::now();
        let mut said = started;
        // What was kept before runs even once the search is stopped, but counts toward its tries,
        // as `PROGRESS` counts it, so a search of so many tries makes exactly that many.
        for seed in seeds.iter().take(self.tries_left()) {
            if let Some(failed) = self.one(replayed(seed.clone()), &mut run).await {
                return self.ended(Some(failed));
            }
        }
        while !self.over(started) {
            let next = self.next();
            if let Some(failed) = self.one(next, &mut run).await {
                return self.ended(Some(failed));
            }
            if said.elapsed() >= PROGRESS {
                self.armed.progress(&self.progress());
                said = Instant::now();
            }
        }
        self.ended(None)
    }

    /// Whether the search is over: stopped, out of time, or out of tries.
    fn over(&self, started: Instant) -> bool {
        self.armed.answers.stopping()
            || self
                .armed
                .budget
                .is_some_and(|budget| started.elapsed() >= budget)
            || self.tries_left() == 0
    }

    /// How many more tries `PROPTASTIC_TRIES` lets it make.
    fn tries_left(&self) -> usize {
        self.armed.most.map_or(usize::MAX, |most| {
            usize::try_from(most.saturating_sub(self.tries)).unwrap_or(usize::MAX)
        })
    }

    /// A kept input changed, or every so often, or before any is kept, a fresh one.
    fn next(&mut self) -> (Source, Held) {
        if self.kept.is_empty() || self.tries % FRESH == 0 {
            let noted = Noted::default();
            let source = Source::random(self.random.next_long()).noting(noted.clone());
            return (source, Held::Noted(noted));
        }
        // The newer an input, the likelier: what was kept last is where the search last got
        // further.
        let skew = self.random.next_double();
        let at = self.kept.len() - 1 - (self.kept.len() as f64 * skew * skew) as usize;
        let mut mutated = changes::mutated(&mut self.random, &self.kept[at], &self.kept);
        if !self.dictionary.is_empty() && self.random.below(3) == 0 {
            mutated = self.dictionary.put_into(&mut self.random, mutated);
        }
        replayed(mutated.choices())
    }

    /// Runs one input; what it failed with, if it did, else none, keeping it if it reached a
    /// feature none before it did: its draw's and its check's, as a filter's rejection is kept for
    /// what it reached too.
    async fn one(
        &mut self,
        (mut source, held): (Source, Held),
        run: &mut impl AsyncFnMut(&mut Source, &dyn Fn(bool)) -> Outcome,
    ) -> Option<(Choices, Failure)> {
        let probes = &self.armed.probes;
        let watched = self.armed.watched.as_deref();
        if let Some(watched) = watched {
            watched.starts(held);
        }
        probes.reset();
        // The check's comparisons, taken when it returns, as arming forgets them; nothing is armed
        // before it starts, so there's nothing to take then. A check that panics leaves its own
        // and its unwinding's to be taken after.
        let checks = std::cell::RefCell::new(Vec::new());
        let watch = |checking: bool| {
            checks.borrow_mut().extend(probes.take_compares());
            if let Some(watched) = watched {
                watched.timed(checking);
            }
            probes.arm_compares(checking);
        };
        let outcome = run(&mut source, &watch).await;
        // A check that panicked never said it was done.
        if let Some(watched) = watched {
            watched.timed(false);
        }
        probes.snapshot_into(&mut self.counts);
        let mut compares = checks.take();
        compares.extend(probes.take_compares());
        probes.arm_compares(false);
        self.dictionary.add(&compares);
        self.tries += 1;
        match outcome {
            Outcome::Failed(failure) => return Some((source.choices(), failure)),
            Outcome::Passed => self.valid += 1,
            Outcome::Discarded(_) => {}
        }
        // Every branch reached is counted, but only those that guide it decide what it keeps:
        // proptastic's own code and core's checks of an address branch on where memory falls.
        self.seen.add(&self.counts);
        probes.leave_out_unguiding(&mut self.counts);
        let added = self.features.add(&self.counts);
        if added > 0 {
            self.kept.push(Input::drawn(&source));
            self.reached.push(added);
        }
        None
    }

    fn progress(&self) -> Progress {
        Progress {
            tries: self.tries,
            valid: self.valid,
            kept: self.kept.len() as u64,
            features: self.features.count() as u64,
            edges: self.armed.probes.edges(&self.seen) as u64,
            loaded: self.loaded,
        }
    }

    fn ended(self, failed: Option<(Choices, Failure)>) -> Ended {
        Ended {
            failed,
            progress: self.progress(),
            kept: self.kept.iter().map(Input::choices).collect(),
            reached: self.reached,
        }
    }
}

/// An input read back from `choices`, and them, held for as long as it runs.
fn replayed(choices: Choices) -> (Source, Held) {
    (Source::replay(&choices), Held::Choices(choices))
}

#[cfg(test)]
mod tests;
