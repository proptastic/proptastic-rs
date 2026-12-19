//! The steps one property's runs took following a spec with no graph (decision 110), each distinct
//! step once: the state before it, the step as the spec's `last` names it, and the state after.
//! Every spec variable is given, so whether the spec allows a step depends on nothing else, and
//! what TLC said of it is kept: a step is judged once, however often the runs, or a shrink, take
//! it.

use std::collections::HashMap;

use super::value::{State, Value};

/// A step, by the ids of its states and its `last`, from 1; a run's first state is a step with no
/// `last` and no state after, as TLC judges whether the spec starts there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TracedStep {
    pub before: usize,
    pub last: usize,
    pub after: usize,
}

impl TracedStep {
    /// A run's first state, `state`.
    pub(crate) fn start(state: usize) -> Self {
        Self {
            before: state,
            last: 0,
            after: 0,
        }
    }

    /// Whether it's a run's first state.
    pub(crate) fn first(self) -> bool {
        self.last == 0
    }
}

/// What TLC said of a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// The spec's step for it: what the step's action, with its arguments, reaches.
    Taken,
    /// It changed nothing, where the spec has no such step.
    Unchanged,
    /// Not one the spec allows; for a first state, not one it starts from.
    NotAllowed,
}

/// The steps the runs took, each distinct one once, how many times each was taken, and what TLC
/// said of those it judged.
#[derive(Debug, Default)]
pub(crate) struct TracedSteps {
    state_ids: HashMap<State, usize>,
    states: Vec<State>,
    last_ids: HashMap<Value, usize>,
    lasts: Vec<Value>,
    /// Each step, in the order first taken, and how many times it was.
    taken: Vec<(TracedStep, u64)>,
    places: HashMap<TracedStep, usize>,
    verdicts: HashMap<TracedStep, Verdict>,
}

impl TracedSteps {
    /// The id of `state`, each spec variable to its value.
    pub(crate) fn state(&mut self, state: State) -> usize {
        if let Some(id) = self.state_ids.get(&state) {
            return *id;
        }
        self.states.push(state.clone());
        self.state_ids.insert(state, self.states.len());
        self.states.len()
    }

    /// The id of `last`, `<<"Reserve", "B">>`.
    pub(crate) fn last(&mut self, last: Value) -> usize {
        if let Some(id) = self.last_ids.get(&last) {
            return *id;
        }
        self.lasts.push(last.clone());
        self.last_ids.insert(last, self.lasts.len());
        self.lasts.len()
    }

    /// The state of id `id`.
    pub(crate) fn state_of(&self, id: usize) -> &State {
        &self.states[id - 1]
    }

    /// The `last` of id `id`.
    pub(crate) fn last_of(&self, id: usize) -> &Value {
        &self.lasts[id - 1]
    }

    /// A run took `step`, or started from it.
    pub(crate) fn took(&mut self, step: TracedStep) {
        match self.places.get(&step) {
            Some(place) => self.taken[*place].1 += 1,
            None => {
                self.places.insert(step, self.taken.len());
                self.taken.push((step, 1));
            }
        }
    }

    /// What TLC said of `step`, if it has.
    pub(crate) fn verdict(&self, step: TracedStep) -> Option<Verdict> {
        self.verdicts.get(&step).copied()
    }

    /// The steps the runs took that TLC hasn't judged, in the order they were first taken.
    pub(crate) fn unjudged(&self) -> Vec<TracedStep> {
        self.taken
            .iter()
            .map(|(step, _)| *step)
            .filter(|step| !self.verdicts.contains_key(step))
            .collect()
    }

    /// What TLC said of each of some steps.
    pub(crate) fn keep(&mut self, said: HashMap<TracedStep, Verdict>) {
        self.verdicts.extend(said);
    }

    /// Whether TLC said any step the runs took isn't allowed.
    pub(crate) fn any_not_allowed(&self) -> bool {
        self.verdicts
            .values()
            .any(|verdict| *verdict == Verdict::NotAllowed)
    }

    /// How many steps the runs took, first states left out.
    pub(crate) fn steps(&self) -> u64 {
        self.taken
            .iter()
            .filter(|(step, _)| !step.first())
            .map(|(_, times)| times)
            .sum()
    }

    /// How many distinct steps the runs took, first states left out.
    pub(crate) fn distinct(&self) -> u64 {
        self.taken.iter().filter(|(step, _)| !step.first()).count() as u64
    }

    /// How many steps the runs took of each action: those TLC said were the spec's step for them,
    /// or every step when TLC hasn't judged them.
    pub(crate) fn by_action(&self) -> HashMap<String, u64> {
        let mut out: HashMap<String, u64> = HashMap::new();
        for (step, times) in &self.taken {
            let verdict = self.verdict(*step);
            if step.first() || verdict.is_some_and(|verdict| verdict != Verdict::Taken) {
                continue;
            }
            if let Some(action) = action(self.last_of(step.last)) {
                *out.entry(action.to_string()).or_default() += times;
            }
        }
        out
    }
}

/// The action `last` names, `Reserve` of `<<"Reserve", "B">>`.
fn action(last: &Value) -> Option<&str> {
    match last {
        Value::Seq(items) => match items.first() {
            Some(Value::Text(action)) => Some(action),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests;
