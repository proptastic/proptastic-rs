//! The shrinker: a failing try's choices made as small as they go while the property still fails
//! the same way, knowing nothing of the domains that read them but each choice's bound and each
//! draw's span. A port of Java's `Shrinker`, pass for pass, so both editions shrink a failure to
//! the same input.
//!
//! A candidate is kept when the property still fails on it and the choices it drew are simpler
//! ([`simpler`]): fewer characters past printable ASCII, then fewer choices, then lower ones, each
//! draw ordered by its plain choices, so an edge is no simpler than its value. The passes repeat
//! until none makes progress or the budget is spent, and a candidate tried once isn't run again, as
//! it can't come out simpler than it did:
//!
//! 1. delete a run of choices, of each length from 8 to 1 (a list's element goes as its flag and its
//!    own choices), then each draw's span longer than that;
//! 2. spread a choice's value over the room the others of its bound have, deleting the element or
//!    entry that holds it: a sum of items up to a bound shrinks to the fewest full ones;
//! 3. set a run to 0, then each draw's span longer than 8;
//! 4. put a list's elements, a map's entries or a stateful test's steps in order, the lowest first:
//!    all at once, or, where that passes, each two side by side; and so a tuple's fields
//!    and a property's draws;
//! 5. lower each choice: to 0, by binary search, then by halving it again while that still fails,
//!    as a failure can come and go along the way;
//! 6. move as much of a choice as fits into the next of its bound, `[700, 800]` to `[500, 1000]`:
//!    lowering either alone drops their sum;
//! 7. swap two nearby choices of one bound when the later is lower, `[1, 0]` to `[0, 1]`;
//! 8. swap each character past printable ASCII for as many `a`s as its bytes;
//! 9. once those are stuck, lower two equal choices of one bound together, as `[x, x]` needs both
//!    to stay equal: a list of full items has a pair for every two of them, so this waits until
//!    there are fewest;
//! 10. once that is stuck too, lower each choice a filter drew by a binary search whose every
//!     candidate draws the filter's attempt again after it, the choice one higher each time, up to
//!     99 times, as a value the filter rejects reads as a pass; try each choice divided by 8 down
//!     to 3, the lowest first, then at 1 up to 63, keeping the first that fails, as a binary
//!     search stops short where only a few values fail; step each choice down a few at a time,
//!     past values a filter rejects; lower a
//!     wide value as one number, where lowering one choice can't borrow from the one before; delete
//!     an element's value together with the flag that starts the next element, which moves up into
//!     its place; and lower a list's size, picked just before it, with one of its items deleted;
//! 11. once even those are stuck, draw each edge by its domain's plain path, the same values;
//! 12. and last, draw each plain value that is an edge as that edge, and shrink again from there,
//!     keeping what that finds if it's simpler.

mod delete;
mod everyday;
mod fill;
mod filtered;
mod gather;
mod lower;
mod merge;
mod relate;
mod renumber;
mod reshape;
mod sort;
mod sparse;
mod together;
mod wide;

use std::collections::HashSet;
use std::future::Future;

use proptastic_files::choices::Choice;

use crate::branches::Branches;
use crate::source::Source;
use crate::spans::Label;
use crate::typed::{Typed, simpler};

/// The most runs shrinking spends on one failure, as Java's.
pub(crate) const BUDGET: u32 = 2_000;

/// The longest run of choices deleted or zeroed as a run: an element of up to 8 choices goes in
/// one deletion. A draw's span longer than this goes as a span.
const LONGEST: usize = 8;

/// How far below a choice stepping down looks for a value that fails.
const STEPS: u64 = 8;

/// What an item is, to gather or to sort: an element, an entry or a step, as the spans say.
const ITEMS: [Label; 3] = [Label::Element, Label::Entry, Label::Step];

/// Runs the property on a candidate's choices. Its run is a future, as the property's check may
/// wait.
pub(crate) trait Test {
    /// What `candidate` drew if it failed the same way, none if it passed or failed otherwise.
    fn failing(&mut self, candidate: &[Choice]) -> impl Future<Output = Option<Typed>>;

    /// What `candidate` drew, and whether it failed the same way: a test that says only
    /// [`failing`](Self::failing) drew nothing the shrinker can see when it passed.
    fn run(&mut self, candidate: &[Choice]) -> impl Future<Output = Ran> {
        async move {
            let drawn = self.failing(candidate).await;
            Ran {
                failed: drawn.is_some(),
                drawn,
            }
        }
    }

    /// What the tree `candidate` drew, each branch from its own choices, and whether it failed the
    /// same way: a test that can't replay one says it passed.
    fn run_branches(&mut self, _candidate: &Branches) -> impl Future<Output = Ran> {
        std::future::ready(Ran {
            drawn: None,
            failed: false,
        })
    }
}

impl<F: AsyncFnMut(&[Choice]) -> Option<Typed>> Test for F {
    fn failing(&mut self, candidate: &[Choice]) -> impl Future<Output = Option<Typed>> {
        self(candidate)
    }
}

/// What a candidate drew, if the test can say, and whether it failed the same way: one that
/// failed otherwise passed, as far as the shrinker is concerned.
#[derive(Debug)]
pub(crate) struct Ran {
    pub drawn: Option<Typed>,
    pub failed: bool,
}

/// A test that says what each candidate drew, passing or failing, as its run does.
#[cfg(test)]
pub(crate) struct Seeing<F>(pub F);

#[cfg(test)]
impl<F: AsyncFnMut(&[Choice]) -> Ran> Test for Seeing<F> {
    async fn failing(&mut self, candidate: &[Choice]) -> Option<Typed> {
        let ran = (self.0)(candidate).await;
        ran.drawn.filter(|_| ran.failed)
    }

    fn run(&mut self, candidate: &[Choice]) -> impl Future<Output = Ran> {
        (self.0)(candidate)
    }
}

/// A test that runs what each candidate replays as, a tree of branches too: `replay` gives a source
/// that reads it afresh each time.
pub(crate) struct Replaying<F>(pub F);

impl<F: AsyncFnMut(&dyn Fn() -> Source) -> Ran> Test for Replaying<F> {
    async fn failing(&mut self, candidate: &[Choice]) -> Option<Typed> {
        let ran = self.run(candidate).await;
        ran.drawn.filter(|_| ran.failed)
    }

    async fn run(&mut self, candidate: &[Choice]) -> Ran {
        (self.0)(&|| Source::spanned(candidate)).await
    }

    async fn run_branches(&mut self, candidate: &Branches) -> Ran {
        (self.0)(&|| Source::branched(candidate)).await
    }
}

/// A candidate run: the best from now, or what it drew, if known, and whether it failed.
enum Outcome {
    Taken,
    Ran(Ran),
}

/// What shrinking found, and how many steps it took.
#[derive(Debug)]
pub(crate) struct Shrunk {
    pub choices: Typed,
    /// How many times a candidate was kept.
    pub steps: u32,
    /// How many candidates it ran.
    pub runs: u32,
}

impl Shrunk {
    /// This, found after `runs` runs and `steps` steps before it.
    pub(crate) fn after(self, runs: u32, steps: u32) -> Self {
        Self {
            runs: runs + self.runs,
            steps: steps + self.steps,
            ..self
        }
    }
}

pub(crate) use relate::related;
pub(crate) use reshape::reshaped;
pub(crate) use together::together;

/// How many runs go by between rounds of passes before the property's draws are brought together,
/// an amount moved from a number to the next, and each edge drawn plainly, though the passes aren't
/// stuck: two draws that must stay one apart, or whose sum must stay above some limit, go down a
/// little each round, and spent the whole budget on the way, where these take some 20 runs, or 100.
const RELATED_EVERY: u32 = 500;

/// The smallest failing choices found from `start`, which fail the property, within `budget`
/// runs of `test`.
#[cfg(test)]
pub(crate) async fn shrink(start: Typed, test: &mut impl Test, budget: u32) -> Shrunk {
    let mut shrinker = Shrinker::new(start, test, budget);
    shrinker.run().await;
    shrinker.shrunk()
}

/// [`shrink`], the numbers ranked before the first round and after each (decision 203), and the
/// property's draws brought together (decision 193), then an amount moved between numbers
/// (decision 212), then each edge drawn plainly (decision 215), after the round in which each
/// [`RELATED_EVERY`] runs have gone by.
pub(crate) async fn shrink_relating(start: Typed, test: &mut impl Test, budget: u32) -> Shrunk {
    let mut shrinker = Shrinker::new(start, test, budget);
    let mut next = RELATED_EVERY;
    shrinker.renumber().await;
    while shrinker.round().await {
        shrinker.renumber().await;
        if shrinker.runs >= next {
            while shrinker.relate_draws().await {}
            shrinker.move_amounts().await;
            shrinker.plainer().await;
            next = shrinker.runs + RELATED_EVERY;
        }
    }
    shrinker.shrunk()
}

/// One shrink: the test, the budget, the best so far, and what it has cost.
struct Shrinker<'t, T> {
    test: &'t mut T,
    budget: u32,
    current: Typed,
    /// Every candidate run so far: one that passed, or came out no simpler, would again.
    tried: HashSet<Vec<Choice>>,
    /// Whether this shrinks from another's edges, so it doesn't do so again.
    nested: bool,
    runs: u32,
    steps: u32,
}

impl<'t, T: Test> Shrinker<'t, T> {
    fn new(start: Typed, test: &'t mut T, budget: u32) -> Self {
        Self {
            test,
            budget,
            current: start,
            tried: HashSet::new(),
            nested: false,
            runs: 0,
            steps: 0,
        }
    }

    fn shrunk(self) -> Shrunk {
        Shrunk {
            choices: self.current,
            steps: self.steps,
            runs: self.runs,
        }
    }
}

impl<T: Test> Shrinker<'_, T> {
    /// Round after round, until one makes no progress or the budget is spent.
    async fn run(&mut self) {
        while self.round().await {}
    }

    /// A round of every pass, then, where none made progress, the dearer ones: whether any did.
    async fn round(&mut self) -> bool {
        // Every pass runs each round, whether or not one before it made progress.
        let mut progress = self.delete_spans().await;
        progress |= self.delete_long_spans().await;
        // Before the passes that cost runs for each item, so there are fewest of them.
        progress |= self.gather_each().await;
        progress |= self.zero_spans().await;
        progress |= self.zero_long_spans().await;
        progress |= self.sort_items().await;
        progress |= self.lower_each().await;
        progress |= self.fill_later().await;
        progress |= self.swap_closer().await;
        progress |= self.everyday_each().await;
        // The dearest passes, and rarely needed: only once the others are stuck.
        if !progress {
            progress = self.lower_together().await;
        }
        if !progress {
            progress = self.lower_filtered_each().await;
            progress |= self.divide_each().await;
            progress |= self.scan_each_up().await;
            progress |= self.step_each_down().await;
            progress |= self.lower_wide_each().await;
            progress |= self.merge_elements().await;
            progress |= self.lower_sizes().await;
        }
        if !progress {
            progress = self.plainer().await;
        }
        if !progress {
            progress = self.among_edges().await;
        }
        progress
    }

    fn spent(&self) -> bool {
        self.runs >= self.budget
    }

    /// How many choices the best so far has.
    fn len(&self) -> usize {
        self.current.choices.len()
    }

    fn value(&self, at: usize) -> u64 {
        self.current.choices[at].value
    }

    fn bound(&self, at: usize) -> u64 {
        self.current.choices[at].bound
    }

    /// Whether `candidate` fails, simpler than the best so far: then what it drew is the best. Not
    /// run once the budget is spent, so a pass that tries more than once a step, as the everyday
    /// pass tries a character two ways, never runs past it, and not run if it was tried before.
    async fn try_it(&mut self, candidate: Vec<Choice>) -> bool {
        matches!(self.run_it(candidate).await, Some(Outcome::Taken))
    }

    /// Runs `candidate`, the best from now if it fails and is simpler; none where it ran before or
    /// the budget is spent.
    async fn run_it(&mut self, candidate: Vec<Choice>) -> Option<Outcome> {
        if self.spent() || self.tried.contains(&candidate) {
            return None;
        }
        self.tried.insert(candidate.clone());
        self.runs += 1;
        let ran = self.test.run(&candidate).await;
        Some(self.judged(ran))
    }

    /// Whether the tree `candidate` fails, simpler than the best so far, as
    /// [`try_it`](Self::try_it): not run if it's one of those `tried`, or the budget is spent.
    async fn try_branches(&mut self, candidate: &Branches, tried: &mut HashSet<Branches>) -> bool {
        if self.spent() || !tried.insert(candidate.clone()) {
            return false;
        }
        self.runs += 1;
        let ran = self.test.run_branches(candidate).await;
        matches!(self.judged(ran), Outcome::Taken)
    }

    /// A candidate that `ran`: the best from now if it failed and is simpler.
    fn judged(&mut self, ran: Ran) -> Outcome {
        match ran {
            Ran {
                drawn: Some(drawn),
                failed: true,
            } if simpler(&drawn, &self.current) => {
                self.current = drawn;
                self.steps += 1;
                Outcome::Taken
            }
            ran => Outcome::Ran(ran),
        }
    }

    /// The best with the choice at `at` made `value`.
    async fn try_at(&mut self, at: usize, value: u64) -> bool {
        self.try_values(&[(at, value)]).await
    }

    /// The best with each `(at, value)` written in, if each place is still in it.
    async fn try_values(&mut self, values: &[(usize, u64)]) -> bool {
        if values.iter().any(|&(at, _)| at >= self.len()) {
            return false;
        }
        let mut candidate = self.current.choices.clone();
        for &(at, value) in values {
            candidate[at].value = value;
        }
        self.try_it(candidate).await
    }

    /// The best's edges each drawn by its domain's plain path, the same values: tried once the
    /// other passes are stuck, so an edge has shrunk among its kind, and taken, as no edge is
    /// simpler, so the passes go on from the plain choices to any smaller value that fails.
    async fn plainer(&mut self) -> bool {
        match self.current.plain.clone() {
            Some(plain) => self.try_it(plain).await,
            None => false,
        }
    }

    /// The best's plain values that are edges each drawn as that edge, shrunk again from there
    /// with what's left of the budget, and taken if what that finds is simpler: so a value only
    /// an edge gives shrinks among the edges whether it was found plainly or as an edge.
    async fn among_edges(&mut self) -> bool {
        let Some(as_edges) = self.current.as_edges.clone() else {
            return false;
        };
        if self.nested || self.spent() {
            return false;
        }
        self.runs += 1;
        let Some(start) = self.test.failing(&as_edges).await else {
            return false;
        };
        let mut inner = Shrinker {
            test: &mut *self.test,
            budget: self.budget - self.runs,
            current: start,
            tried: HashSet::new(),
            nested: true,
            runs: 0,
            steps: 0,
        };
        // Boxed, as a shrink that runs a shrink would be a future of endless size.
        Box::pin(inner.run()).await;
        let (found, runs, steps) = (inner.current, inner.runs, inner.steps);
        self.runs += runs;
        if !simpler(&found, &self.current) {
            return false;
        }
        self.current = found;
        self.steps += steps + 1;
        true
    }
}

/// `choices` less the `count` from `at`.
fn without(choices: &[Choice], at: usize, count: usize) -> Vec<Choice> {
    let mut out = choices[..at].to_vec();
    out.extend_from_slice(&choices[at + count..]);
    out
}

#[cfg(test)]
mod tests;
