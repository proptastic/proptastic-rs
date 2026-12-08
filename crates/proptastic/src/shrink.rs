//! The shrinker: a failing try's choices made as small as they go while the property still fails
//! the same way, knowing nothing of the domains that read them but each choice's bound and each
//! draw's span. A port of Java's `Shrinker`, pass for pass, so both editions shrink a failure to
//! the same input.
//!
//! A candidate is kept when the property still fails on it and the choices it drew are simpler
//! ([`simpler`]): fewer characters past printable ASCII, then fewer choices, then lower ones, each
//! draw ordered by its plain choices, so an edge is no simpler than its value. The passes repeat until none makes progress or the budget is
//! spent:
//!
//! 1. delete a run of choices, of each length from 8 to 1 (a list's element goes as its flag and its
//!    own choices), then each draw's span longer than that;
//! 2. set a run to 0, then each draw's span longer than 8;
//! 3. lower each choice: to 0, by binary search, then by halving it again while that still fails,
//!    as a failure can come and go along the way;
//! 4. lower two equal choices of one bound together, as `[x, x]` needs both to stay equal;
//! 5. swap two nearby choices of one bound when the later is lower, `[1, 0]` to `[0, 1]`;
//! 6. spread a choice's value over the room the others of its bound have, deleting the element or
//!    entry that holds it: a sum of items up to a bound shrinks to the fewest full ones;
//! 7. once those are stuck, step each choice down a few at a time, past values a filter rejects,
//!    swap each character past printable ASCII for as many `a`s as its bytes, and lower a wide value as one number,
//!    where lowering one choice can't borrow from the one before;
//! 8. once even those are stuck, draw each edge by its domain's plain path, the same values;
//! 9. and last, draw each plain value that is an edge as that edge, and shrink again from there,
//!    keeping what that finds if it's simpler.

mod delete;
mod everyday;
mod gather;
mod lower;
mod wide;

use std::future::Future;

use proptastic_files::choices::Choice;

use crate::typed::{Typed, simpler};

/// The most runs shrinking spends on one failure, as Java's.
pub(crate) const BUDGET: u32 = 2_000;

/// The longest run of choices deleted or zeroed as a run: an element of up to 8 choices goes in
/// one deletion. A draw's span longer than this goes as a span.
const LONGEST: usize = 8;

/// How far below a choice stepping down looks for a value that fails.
const STEPS: u64 = 8;

/// Runs the property on a candidate's choices: what it drew if it failed the same way, none if it
/// passed or failed otherwise. Its run is a future, as the property's check may wait.
pub(crate) trait Test {
    /// The run on `candidate`.
    fn run(&mut self, candidate: &[Choice]) -> impl Future<Output = Option<Typed>>;
}

impl<F: AsyncFnMut(&[Choice]) -> Option<Typed>> Test for F {
    fn run(&mut self, candidate: &[Choice]) -> impl Future<Output = Option<Typed>> {
        self(candidate)
    }
}

/// What shrinking found, and how many steps it took.
#[derive(Debug)]
pub(crate) struct Shrunk {
    pub choices: Typed,
    /// How many times a candidate was kept.
    pub steps: u32,
}

/// The smallest failing choices found from `start`, which fail the property, within `budget`
/// runs of `test`.
pub(crate) async fn shrink(start: Typed, test: &mut impl Test, budget: u32) -> Shrunk {
    let mut shrinker = Shrinker {
        test,
        budget,
        current: start,
        nested: false,
        runs: 0,
        steps: 0,
    };
    shrinker.run().await;
    Shrunk {
        choices: shrinker.current,
        steps: shrinker.steps,
    }
}

/// One shrink: the test, the budget, the best so far, and what it has cost.
struct Shrinker<'t, T> {
    test: &'t mut T,
    budget: u32,
    current: Typed,
    /// Whether this shrinks from another's edges, so it doesn't do so again.
    nested: bool,
    runs: u32,
    steps: u32,
}

impl<T: Test> Shrinker<'_, T> {
    /// Every pass, round after round, until a round makes no progress or the budget is spent.
    async fn run(&mut self) {
        let mut progress = true;
        while progress && !self.spent() {
            // Every pass runs each round, whether or not one before it made progress.
            progress = self.delete_spans().await;
            progress |= self.delete_long_spans().await;
            progress |= self.zero_spans().await;
            progress |= self.zero_long_spans().await;
            progress |= self.lower_each().await;
            progress |= self.lower_together().await;
            progress |= self.swap_closer().await;
            progress |= self.gather_each().await;
            // The dearest passes, and rarely needed: only once the others are stuck.
            if !progress {
                progress = self.step_each_down().await;
                progress |= self.everyday_each().await;
                progress |= self.lower_wide_each().await;
            }
            if !progress {
                progress = self.plainer().await;
            }
            if !progress {
                progress = self.among_edges().await;
            }
        }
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
    /// pass tries a character two ways, never runs past it.
    async fn try_it(&mut self, candidate: Vec<Choice>) -> bool {
        if self.spent() {
            return false;
        }
        self.runs += 1;
        match self.test.run(&candidate).await {
            Some(drawn) if simpler(&drawn, &self.current) => {
                self.current = drawn;
                self.steps += 1;
                true
            }
            _ => false,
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
            Some(plain) if !self.spent() => self.try_it(plain).await,
            _ => false,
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
        let Some(start) = self.test.run(&as_edges).await else {
            return false;
        };
        let mut inner = Shrinker {
            test: &mut *self.test,
            budget: self.budget - self.runs,
            current: start,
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
