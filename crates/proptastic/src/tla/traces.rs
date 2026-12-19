//! One property's runs following a spec that has no graph, by TLC traces (decision 110). Each run's
//! steps are kept as it goes; once the runs are done, each distinct step goes to TLC, in one job,
//! at the constants the spec's config sets. If TLC doesn't allow one, the runs are run again, each
//! step judged as it's taken from what TLC said, so the first run that took it fails there and
//! shrinks as any failure does. A step a shrink reaches that TLC hasn't judged goes to TLC when its
//! run ends, with the run's other new steps. A state whose values are past TLC's 32-bit integers
//! left the model, as a state outside the constants does: counted, and the rest of that run isn't
//! checked.
//!
//! TLC judges a step from the whole state, so the state must give every variable the spec
//! declares. It says nothing of behaviours no run reached, and checks the config's invariants only
//! on the state a failure reached.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use super::actions::{self, Actions, share};
use super::invariants::Invariants;
use super::traced::{TracedStep, TracedSteps, Verdict};
use super::traced_spec::TracedSpec;
use super::traced_step::Unallowed;
use super::value::{State, Value};
use super::{Spec, Step, Variables};
use crate::following::{Again, Floor, Followed};
use crate::how_sure::{self, Pointed, Unit};
use crate::run::{counted, grouped};
use crate::steps::{Later, Left, Said, Text, Through, Watch};

/// One property's runs following a spec by TLC traces: the spec, what it judges by, and what the
/// runs took of it.
pub(crate) struct Traces<S> {
    name: String,
    version: String,
    spec: Arc<TracedSpec>,
    invariants: Arc<Invariants>,
    variables: Rc<Variables<S>>,
    within: Rc<dyn Fn(&S) -> bool>,
    /// The state's text, when the steps have one, which a failure at a step before the last shows.
    text: Option<Text<S>>,
    unreachable: Vec<(String, String)>,
    steps: RefCell<TracedSteps>,
    progress: RefCell<Progress>,
    /// What TLC says of the steps judged, by its jar: given by the route that follows the spec by
    /// traces, so only it reaches TLC, not every property whose runs have a floor.
    judge: Judge,
}

/// TLC's verdict, by its jar, on each of the steps judged, of all the steps the runs took.
pub(crate) type Judge =
    Box<dyn Fn(&Path, &TracedSteps, &[TracedStep]) -> Result<HashMap<TracedStep, Verdict>, String>>;

/// Where the runs are: how many ran and how many of their steps left the model, whether this run
/// has, the state it's at, whether each step is judged as it's taken, and the steps this run took,
/// judging, that TLC hasn't judged yet, judged when it ends.
#[derive(Default)]
struct Progress {
    runs: u64,
    left: u64,
    out: bool,
    at: usize,
    judging: bool,
    pending: Vec<Taken>,
}

/// A step a run took, and what its failure names: the steps up to it and the state it reached.
struct Taken {
    step: TracedStep,
    through: Through,
}

impl<S: 'static> Traces<S> {
    /// `spec`'s runs following `traced`, a spec of version `version` whose config names
    /// `invariants`, the actions `unreachable` names left out, each with why; refused when it names
    /// an action the spec hasn't got.
    pub(crate) fn new(
        spec: &Spec<S>,
        traced: TracedSpec,
        version: String,
        invariants: Invariants,
        unreachable: Vec<(String, String)>,
    ) -> Result<Self, String> {
        Actions {
            name: &spec.name,
            version: &version,
            actions: &traced.followed.actions,
            unreachable: &unreachable,
        }
        .known()?;
        let name = spec.name.clone();
        let unjudged = format!("proptastic: nothing judges spec {name}'s steps");
        Ok(Self {
            name,
            version,
            judge: Box::new(move |_, _, _| Err(unjudged.clone())),
            spec: Arc::new(traced),
            invariants: Arc::new(invariants),
            variables: Rc::clone(&spec.variables),
            within: Rc::clone(&spec.within),
            text: None,
            unreachable,
            steps: RefCell::default(),
            progress: RefCell::default(),
        })
    }

    /// These traces, a failure showing the state by `text`.
    pub(crate) fn shown_by(self, text: Option<Text<S>>) -> Self {
        Self { text, ..self }
    }

    /// These traces, their steps judged by `judge`.
    pub(crate) fn judged_by(self, judge: Judge) -> Self {
        Self { judge, ..self }
    }

    /// The spec it follows.
    pub(crate) fn spec(&self) -> Arc<TracedSpec> {
        Arc::clone(&self.spec)
    }
}

impl<S> Traces<S> {
    /// `spec Reserve sha256:1a2b3c4d`: the spec, and which version of it was followed.
    fn named(&self) -> String {
        format!("spec {} {}", self.name, self.version)
    }

    /// TLC's jar: none when `PROPTASTIC_TLC` isn't set, and nothing is judged.
    fn tlc(&self) -> Option<&PathBuf> {
        self.invariants.tlc.as_ref()
    }

    /// The spec's actions, as a pass holds them.
    fn actions(&self) -> Actions<'_> {
        Actions {
            name: &self.name,
            version: &self.version,
            actions: &self.spec.followed.actions,
            unreachable: &self.unreachable,
        }
    }

    /// What the run fails with: `message`, keyed on the spec's name, saying `more` once shown.
    fn left(&self, message: String, more: Option<Later>) -> Left {
        Left {
            message,
            key: format!("spec {}", self.name),
            more: more.unwrap_or_else(|| Later(Arc::new(String::new))),
            through: None,
        }
    }

    /// The state's variables, refused unless they're every variable the spec declares, and only
    /// those.
    fn given(&self, state: &S) -> Result<State, Left> {
        let projected = (self.variables)(state).map_err(|why| self.left(why, None))?;
        let declared = &self.spec.variables;
        if let Some(missing) = declared
            .iter()
            .find(|variable| !projected.contains_key(*variable))
        {
            return Err(self.refused(&format!("the state doesn't give its variable {missing}")));
        }
        if let Some(extra) = projected.keys().find(|key| !declared.contains(key)) {
            return Err(self.refused(&format!("{extra} isn't one of its variables")));
        }
        Ok(projected)
    }

    /// Why the state can't be judged.
    fn refused(&self, why: &str) -> Left {
        self.left(
            format!(
                "proptastic: spec {} has no graph, so TLC judges each step from the whole state, \
                 and {why}",
                self.name
            ),
            None,
        )
    }

    /// Where the run is, after `taken` reached `state`, for a failure at a step before the last.
    fn through(&self, state: &S, taken: &[Said]) -> Through {
        Through {
            taken: taken.to_vec(),
            state: self.text.as_ref().map(|text| text(state)),
        }
    }

    /// The step `taken`, judging: fails at a step TLC didn't allow; one TLC hasn't judged waits
    /// for the run's end.
    fn judged(&self, taken: Taken) -> Result<(), Left> {
        let verdict = self.steps.borrow().verdict(taken.step);
        match verdict {
            None => self.progress.borrow_mut().pending.push(taken),
            Some(Verdict::NotAllowed) => {
                // A step before it TLC hasn't judged fails first, if it's one TLC doesn't allow.
                self.end()?;
                return Err(self.failed(taken));
            }
            Some(Verdict::Taken | Verdict::Unchanged) => {}
        }
        Ok(())
    }

    /// The failure at a step TLC didn't allow, `taken`: a first state as the graph's is, a step as
    /// one, what the spec allowed, which TLC says, said once it's shown.
    fn failed(&self, taken: Taken) -> Left {
        let steps = self.steps.borrow();
        let step = taken.step;
        let before = steps.state_of(step.before).clone();
        let mut left = if step.first() {
            self.left(
                format!(
                    "the state steps start from, {}, isn't one of spec {}'s initial states",
                    Value::Map(before.into_iter().collect()).plainly(),
                    self.name
                ),
                None,
            )
        } else {
            let last = steps.last_of(step.last).clone();
            let did = steps.state_of(step.after).clone();
            let message = format!(
                "does not follow {} (TLA+)\nstep {} is not one spec {} allows: {}",
                self.named(),
                taken.through.taken.len(),
                self.name,
                taken
                    .through
                    .taken
                    .last()
                    .map_or_else(String::new, |said| said.shown.flat())
            );
            let (spec, invariants) = (Arc::clone(&self.spec), Arc::clone(&self.invariants));
            let more = Later(Arc::new(move || {
                let refused = Unallowed {
                    spec: &spec,
                    invariants: &invariants,
                    before: &before,
                    last: &last,
                    did: &did,
                };
                invariants
                    .tlc
                    .as_deref()
                    .map_or_else(String::new, |tlc| refused.detail(tlc))
            }));
            self.left(message, Some(more))
        };
        left.through = Some(taken.through);
        left
    }

    /// TLC's verdict on each of `judged`, kept; or why it couldn't say.
    fn judge(&self, judged: &[TracedStep]) -> Result<(), String> {
        let Some(tlc) = self.tlc() else {
            return Ok(());
        };
        let said = (self.judge)(tlc, &self.steps.borrow(), judged)?;
        self.steps.borrow_mut().keep(said);
        Ok(())
    }
}

impl<S> Watch<S> for Traces<S> {
    fn start(&self, state: &S) -> Result<(), Left> {
        // A try run again for `nondeterministic` is no run of the spec's (decision 160).
        if crate::health::running_again() {
            return Ok(());
        }
        let projected = self.given(state)?;
        let mut progress = self.progress.borrow_mut();
        progress.runs += 1;
        progress.pending.clear();
        progress.out = !(self.within)(state) || projected.values().any(beyond);
        if progress.out {
            return Ok(());
        }
        let first = TracedStep::start(self.steps.borrow_mut().state(projected));
        progress.at = first.before;
        self.steps.borrow_mut().took(first);
        let judging = progress.judging;
        drop(progress);
        if judging {
            let through = self.through(state, &[]);
            return self.judged(Taken {
                step: first,
                through,
            });
        }
        Ok(())
    }

    fn step(&self, state: &S, taken: &[Said]) -> Result<(), Left> {
        if crate::health::running_again() {
            return Ok(());
        }
        if self.progress.borrow().out || !(self.within)(state) {
            self.leave();
            return Ok(());
        }
        let projected = self.given(state)?;
        let last = last_of(&Step::of(taken));
        if projected.values().any(beyond) || beyond(&last) {
            self.leave();
            return Ok(());
        }
        let mut steps = self.steps.borrow_mut();
        let mut progress = self.progress.borrow_mut();
        let edge = TracedStep {
            before: progress.at,
            last: steps.last(last),
            after: steps.state(projected),
        };
        steps.took(edge);
        progress.at = edge.after;
        let judging = progress.judging;
        drop((steps, progress));
        if judging {
            let through = self.through(state, taken);
            return self.judged(Taken {
                step: edge,
                through,
            });
        }
        Ok(())
    }

    /// The run ended: the steps it took, judging, that TLC hasn't judged go to TLC, failing at the
    /// first it doesn't allow.
    fn end(&self) -> Result<(), Left> {
        let waiting = std::mem::take(&mut self.progress.borrow_mut().pending);
        if waiting.is_empty() || self.tlc().is_none() {
            return Ok(());
        }
        let mut distinct: Vec<TracedStep> = Vec::new();
        for taken in &waiting {
            if !distinct.contains(&taken.step) {
                distinct.push(taken.step);
            }
        }
        self.judge(&distinct).map_err(|why| self.left(why, None))?;
        let steps = self.steps.borrow();
        let refused = waiting
            .into_iter()
            .find(|taken| steps.verdict(taken.step) == Some(Verdict::NotAllowed));
        drop(steps);
        match refused {
            Some(taken) => Err(self.failed(taken)),
            None => Ok(()),
        }
    }
}

impl<S> Traces<S> {
    /// The run left the model: counted, and the rest of it isn't checked.
    fn leave(&self) {
        let mut progress = self.progress.borrow_mut();
        progress.out = true;
        progress.left += 1;
    }
}

impl<S> Floor for Traces<S> {
    /// Fails when an action never came up and isn't said to be unreachable, or came up though
    /// it's said to be, each counted as TLC found the steps the spec's for it.
    fn floor(&self, again: &Again) -> Result<Followed, String> {
        let runs = self.progress.borrow().runs;
        self.actions()
            .floor(&self.steps.borrow().by_action(), runs, again)
    }

    fn judges_later(&self) -> bool {
        true
    }

    fn judging(&self, on: bool) {
        self.progress.borrow_mut().judging = on;
    }

    /// Every step the runs took goes to TLC, each distinct one once: whether it allowed them all.
    /// If not, from now on each step is judged as it's taken.
    fn failed_later(&self) -> Result<bool, String> {
        if self.tlc().is_none() {
            return Ok(false);
        }
        let unjudged = self.steps.borrow().unjudged();
        if !unjudged.is_empty() {
            self.judge(&unjudged)?;
        }
        let failed = self.steps.borrow().any_not_allowed();
        self.judging(failed);
        Ok(failed)
    }
}

impl<S> Traces<S> {
    /// `followed spec Reserve sha256:1a2b3c4d on 100 runs (TLC traces: 5,000 steps, 4,302
    /// distinct) · actions Reserve 412 · … · left the model 0%`, the warnings, then how sure it is
    /// of runs drawn as these were, from the `random` runs it passed.
    pub(crate) fn claim(&self, random: u32, explain: bool, pointed: &Pointed) -> String {
        let steps = self.steps.borrow();
        let taken = steps.by_action();
        let left = self.progress.borrow().left;
        let share = share(left, taken.values().sum::<u64>() + left);
        let unchecked = if self.tlc().is_none() {
            "\n! the steps weren't checked: set PROPTASTIC_TLC to TLC's tla2tools.jar"
        } else {
            ""
        };
        let claim = format!(
            "followed {} on {} (TLC traces: {} steps, {} distinct) · actions {} · left the model \
             {share}%",
            self.named(),
            counted(self.progress.borrow().runs, "run", "runs"),
            grouped(steps.steps()),
            grouped(steps.distinct()),
            self.actions().counted(&taken),
        );
        claim
            + &how_sure::told(random, Unit::Runs, explain, pointed)
            + actions::warned(share)
            + unchecked
    }
}

/// The step's `last`, `<<"Reserve", "B">>`: its action and its arguments as TLA+'s values, an
/// argument with no plain kind as a failure shows it, which TLA+ has no value of.
fn last_of(step: &Step) -> Value {
    let mut last = vec![Value::Text(step.action.clone())];
    match &step.plain {
        Some(plain) => last.extend(plain.iter().map(Value::from)),
        None => last.extend(step.shown.iter().map(|shown| Value::Other(shown.clone()))),
    }
    Value::Seq(last)
}

/// Whether a number in `value`, or a key of digits, is past TLC's 32-bit integers.
pub(crate) fn beyond(value: &Value) -> bool {
    match value {
        Value::Number(digits) => digits.parse::<i32>().is_err(),
        Value::Seq(items) | Value::Set(items) => items.iter().any(beyond),
        Value::Map(entries) => entries
            .iter()
            .any(|(key, value)| (whole(key) && key.parse::<i32>().is_err()) || beyond(value)),
        Value::Text(_) | Value::Bool(_) | Value::Other(_) => false,
    }
}

/// Whether `text` is a whole number: digits, perhaps after a `-`.
fn whole(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests;
