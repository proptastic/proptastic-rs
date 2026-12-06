//! [`Linearizer`]: whether the steps one schedule's threads took could have happened one at a time
//! (decision 39): some order of them that keeps real time, a step that returned before another
//! started coming first, where, taken one at a time on a new state after the same first steps,
//! every step ends as it did on its thread, every invariant holds, and, when the steps are
//! `.compared()`, the state ends equal to the one the threads left. The search is Wing and Gong's
//! (1993), with Lowe's cache of the steps done and the state they left (2017), keyed by the state's
//! `PartialEq` when it's compared (the `stateEquality` binding).

use super::Threaded;
use super::schedule::Call;
use super::script::{SharedSteps, Took};
use crate::source_form::quoted;

/// The most steps taken one at a time while searching, before giving up.
const BUDGET: usize = 200_000;

/// What a search past its budget says.
pub(crate) const TOO_MANY: &str =
    "too many orders of the threads' steps to search: fewer threads or steps would do";

/// The search over one schedule's steps.
pub(crate) struct Linearizer<'a, S> {
    steps: &'a SharedSteps<S>,
    run: &'a Threaded<S>,
    /// The first steps the schedule took, which every order takes before its own.
    first: &'a [usize],
    pub calls: &'a [Call],
    /// The state the threads left.
    shared: &'a S,
    /// The states searched from, each after the steps done, when states are compared.
    seen: Vec<(u64, S)>,
    taken: usize,
    closest: Closest,
    /// Every order tried and where it stopped, while [`Linearizer::tried`] searches.
    collected: Option<Vec<Tried>>,
}

/// The furthest the search got: the order that fitted, as each step ended, then the step that
/// didn't fit after it and how it ended one at a time; no step when every one fitted but the state
/// ended otherwise. When the step ended as on its thread but broke an invariant, which.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Closest {
    pub fitted: Vec<String>,
    pub call: Option<usize>,
    pub got: String,
    pub invariant: Option<usize>,
}

/// One order tried one at a time, as far as it went: the steps that fitted, as they ended, then how
/// it stopped: the step that didn't fit and how it ended alone, `withdraw(1) → false`, or, `ended`,
/// the state that order left, unlike the threads'.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tried {
    pub fitted: Vec<String>,
    pub stopped: String,
    pub ended: bool,
}

impl<'a, S: 'static> Linearizer<'a, S> {
    /// The search over `calls`, the steps of `run` the threads took after the `first` it took,
    /// which left `shared`.
    pub(crate) fn new(
        steps: &'a SharedSteps<S>,
        run: &'a Threaded<S>,
        first: &'a [usize],
        calls: &'a [Call],
        shared: &'a S,
    ) -> Self {
        Self {
            steps,
            run,
            first,
            calls,
            shared,
            seen: Vec::new(),
            taken: 0,
            closest: Closest::default(),
            collected: None,
        }
    }

    /// None if some order fits; else the closest the search came.
    pub(crate) fn check(&mut self) -> Result<Option<Closest>, String> {
        let fits = self.search(0, &mut Vec::new())?;
        Ok((!fits).then(|| self.closest.clone()))
    }

    /// Every order the search tried, where none fits, in the order it tried them, each once: the
    /// search again, from the start, keeping each dead end it meets.
    pub(crate) fn tried(&mut self) -> Result<Vec<Tried>, String> {
        self.collected = Some(Vec::new());
        self.seen.clear();
        self.taken = 0;
        let searched = self.search(0, &mut Vec::new());
        let tried = self.collected.take().unwrap_or_default();
        searched.map(|_| tried)
    }

    fn search(&mut self, done: u64, order: &mut Vec<usize>) -> Result<bool, String> {
        if order.len() == self.calls.len() {
            return self.ends_the_same(order);
        }
        for next in 0..self.calls.len() {
            if self.placed(next, done, order)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether some order with step `next` after `order`, and the rest after it, fits.
    fn placed(&mut self, next: usize, done: u64, order: &mut Vec<usize>) -> Result<bool, String> {
        if done & (1 << next) != 0
            || !self.may_go_next(next, done)
            || !self.fits(next, done, order)?
        {
            return Ok(false);
        }
        order.push(next);
        let found = self.search(done | (1 << next), order)?;
        order.pop();
        Ok(found)
    }

    /// Whether no step still to place returned before step `next` started.
    fn may_go_next(&self, next: usize, done: u64) -> bool {
        let start = self.calls[next].start;
        (0..self.calls.len()).all(|other| done & (1 << other) != 0 || self.calls[other].end > start)
    }

    /// Whether step `next`, after `order`, ends one at a time as it did on its thread, with every
    /// invariant holding, and leaves a state not already searched from.
    fn fits(&mut self, next: usize, done: u64, order: &[usize]) -> Result<bool, String> {
        let state = self.replay(order)?;
        let calls = self.calls;
        let call = &calls[next];
        let took = self.take(call, &state);
        let mut invariant = None;
        let got = match took {
            Took::Failed(failure) => Some(format!("failed: {}", failure.message)),
            took if took == call.took => {
                invariant = self.broken(&state);
                invariant.map(|broken| {
                    format!(
                        "broke invariant {}",
                        quoted(&self.steps.invariants[broken].name)
                    )
                })
            }
            took => Some(took.shown().unwrap_or_default()),
        };
        if let Some(got) = got {
            self.note(order, Some(next), got, invariant);
            return Ok(false);
        }
        let Some(compared) = &self.steps.compared else {
            return Ok(true);
        };
        let key = done | (1 << next);
        let seen = self
            .seen
            .iter()
            .any(|(done, seen)| *done == key && (compared.equal)(seen, &state));
        if !seen {
            self.seen.push((key, state));
        }
        Ok(!seen)
    }

    /// The first invariant `state` breaks, if any.
    fn broken(&self, state: &S) -> Option<usize> {
        self.steps
            .invariants
            .iter()
            .position(|invariant| !(invariant.holds)(state))
    }

    /// Whether `order`, every step placed, leaves the state the threads left, when states are
    /// compared.
    fn ends_the_same(&mut self, order: &[usize]) -> Result<bool, String> {
        let Some(compared) = self.steps.compared.clone() else {
            return Ok(true);
        };
        let ended = self.replay(order)?;
        if (compared.equal)(&ended, self.shared) {
            return Ok(true);
        }
        self.note(order, None, (compared.text)(&ended), None);
        Ok(false)
    }

    /// A new state with the first steps taken on it, then `order`'s, one at a time.
    fn replay(&mut self, order: &[usize]) -> Result<S, String> {
        let state = (self.steps.start)();
        for &index in self.first {
            self.steps.job(&self.run.first[index])(&state);
        }
        for &next in order {
            self.taken += 1;
            if self.taken > BUDGET {
                return Err(TOO_MANY.to_string());
            }
            let calls = self.calls;
            self.take(&calls[next], &state);
        }
        Ok(state)
    }

    /// Takes `call`'s step on `state`, one at a time.
    fn take(&self, call: &Call, state: &S) -> Took {
        let drawn = &self.run.threads[call.thread][call.number - 1];
        self.steps.job(drawn)(state)
    }

    /// The order searched as far as `order`, stopped at the step `call`, which got `got`, or with
    /// every step placed, the state ending as `got`.
    fn note(
        &mut self,
        order: &[usize],
        call: Option<usize>,
        got: String,
        invariant: Option<usize>,
    ) {
        let fitted: Vec<String> = order.iter().map(|&index| self.said(index)).collect();
        let stopped = match call {
            Some(call) => format!("{} → {got}", self.shown(call)),
            None => got.clone(),
        };
        if let Some(collected) = &mut self.collected {
            let tried = Tried {
                fitted: fitted.clone(),
                stopped,
                ended: call.is_none(),
            };
            if !collected.contains(&tried) {
                collected.push(tried);
            }
        }
        if self.closest.got.is_empty() || order.len() > self.closest.fitted.len() {
            self.closest = Closest {
                fitted,
                call,
                got,
                invariant,
            };
        }
    }

    /// `withdraw(60) → true`: the step at `index` as it ended on its thread.
    pub(crate) fn said(&self, index: usize) -> String {
        let shown = self.shown(index);
        match self.calls[index].took.shown() {
            Some(took) => format!("{shown} → {took}"),
            None => shown,
        }
    }

    /// `withdraw(60)`: the step at `index`.
    pub(crate) fn shown(&self, index: usize) -> String {
        let call = &self.calls[index];
        self.run.threads[call.thread][call.number - 1]
            .said
            .shown
            .flat()
    }

    /// The state the threads left, as the steps show it when they're compared.
    pub(crate) fn shared(&self) -> String {
        self.steps
            .compared
            .as_ref()
            .map(|compared| (compared.text)(self.shared))
            .unwrap_or_default()
    }

    /// What makes two schedules' checks the same: when each step started and ended, and how, and
    /// the state the threads left, as shown.
    pub(crate) fn history(&self) -> String {
        let calls: Vec<String> = self
            .calls
            .iter()
            .map(|call| {
                format!(
                    "{}.{}:{}-{}={:?}",
                    call.thread, call.number, call.start, call.end, call.took
                )
            })
            .collect();
        format!("{} | {}", calls.join(" "), self.shared())
    }
}
