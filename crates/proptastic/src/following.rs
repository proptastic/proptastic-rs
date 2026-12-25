//! What following a model checks on each try, and after them (decisions 33, 37 and 77): the code's
//! answer is the one the model allows, every outcome the model names came up or `.unreachable`
//! says why it can't, and the line a pass prints, which names the model with its version and says
//! how sure the pass is.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::rc::Rc;

use proptastic_files::events;
use serde::Serialize;

use crate::SourceForm;
use crate::attempt::{Failure, Traced};
use crate::how_sure::{self, Pointed, Unit};
use crate::json::{self, Json};
use crate::model::Running;
use crate::report::Shown;
use crate::run::{Run, counted, grouped};
use crate::source_form::quoted;

/// A model being followed: the running model, the outcomes `.unreachable` says the draws can't
/// reach and why, whether the try's value is several draws, and what the tries reached.
pub(crate) struct Following {
    running: RefCell<Running>,
    unreachable: Vec<(String, String)>,
    several: bool,
    reached: RefCell<Reached>,
}

/// What the tries reached: each outcome's count, and the smallest input that reached it.
#[derive(Default)]
struct Reached {
    counts: HashMap<String, u64>,
    smallest: HashMap<String, String>,
}

/// A try that didn't follow the model, or whose model went wrong: its message, which the try
/// fails with, from no place, and for an answer the model doesn't give, the model, which keys the
/// bug in place of the message's shape: every such answer fails from the same place, its message
/// printing both answers, which a shorter input shortens, so shrinking may trade one outcome for
/// another as Java's does.
pub(crate) struct Unfollowed {
    pub message: String,
    pub key: Option<String>,
}

impl Unfollowed {
    /// A model that went wrong, saying `message`: it keys nothing, as a failure of its own.
    fn wrong(message: String) -> Self {
        Self { message, key: None }
    }

    /// The try's failure, unwound so its key goes with it, as a check's `Err` would lose it.
    pub(crate) fn unwind(self) -> ! {
        std::panic::panic_any(Traced(Failure {
            key: self.key,
            ..Failure::said(self.message)
        }))
    }
}

impl Debug for Unfollowed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// How a check made after the tries says how to see it again (decision 77): ` (seed 0x5eed)`, to
/// follow a count, and the rerun line, a line of its own, where the host's command is known.
pub(crate) struct Again {
    pub seed: String,
    pub rerun: String,
}

/// An outcome, or a spec's action, that never came up, or that came up though it was said to be
/// unreachable: its name, and what the run fails with.
#[derive(Debug)]
pub(crate) struct Unmet {
    pub name: String,
    pub message: String,
}

pub(crate) fn unmet(name: &str, message: String) -> Unmet {
    Unmet {
        name: name.to_string(),
        message,
    }
}

/// What a run follows checks after the tries, before a pass says it passed: a model's outcomes, or
/// a spec's actions.
pub(crate) trait Floor {
    /// What the pass's event says of what was followed, or what the run fails with, saying how to
    /// see it `again`.
    fn floor(&self, again: &Again) -> Result<Followed, Unmet>;

    /// Whether the runs are judged once they all ran, as TLC judges a spec's steps where it has
    /// no graph (decision 110), so the tries that ran are kept to run again.
    fn judges_later(&self) -> bool {
        false
    }

    /// Judges each step as it's taken, `on`, or once the runs all ran.
    fn judging(&self, _on: bool) {}

    /// Judges what the runs took: whether a run failed, and from now on each step is judged as
    /// it's taken; or why it couldn't be judged.
    fn failed_later(&self) -> Result<bool, String> {
        Ok(false)
    }
}

/// What a pass's event says of the model it followed and its outcomes.
pub(crate) struct Followed {
    pub model: events::Model,
    pub outcomes: Vec<events::Outcome>,
}

impl Following {
    /// Follows `running`, with the outcomes `unreachable` names left out, each with why; refused
    /// when it names an outcome the model hasn't got. `several` says the try's value is a tuple
    /// of draws.
    pub(crate) fn new(
        running: Running,
        unreachable: Vec<(String, String)>,
        several: bool,
    ) -> Result<Self, String> {
        let named: Vec<&str> = running
            .hello
            .outcomes
            .iter()
            .map(|outcome| outcome.name.as_str())
            .collect();
        if let Some((outcome, _)) = unreachable
            .iter()
            .find(|(outcome, _)| !named.contains(&outcome.as_str()))
        {
            return Err(format!(
                "proptastic: the model {} has no outcome {}: it has {}",
                running.hello.name,
                quoted(outcome),
                named.join(", ")
            ));
        }
        Ok(Self {
            running: RefCell::new(running),
            unreachable,
            several,
            reached: RefCell::default(),
        })
    }

    /// One try: the model's answer for `value`, then the code's, which must be it. The outcome's
    /// count goes up, and its smallest input is kept, as [`smaller`] picks it.
    pub(crate) fn one_try<T: SourceForm + Serialize, A: Serialize>(
        &self,
        value: T,
        answer: &mut impl FnMut(T) -> A,
    ) -> Result<(), Unfollowed> {
        let input = Shown::of(&value, self.several).text(usize::MAX);
        let values = self.values(&value).map_err(Unfollowed::wrong)?;
        let mut running = self.running.borrow_mut();
        let said = running.ask(&values).map_err(Unfollowed::wrong)?;
        let did = json::written(&answer(value)).map_err(|why| {
            Unfollowed::wrong(format!(
                "the code's answer couldn't be written as JSON: {why}"
            ))
        })?;
        // A try run again for `nondeterministic` is no try of the run's: it reaches nothing.
        if !crate::health::running_again() {
            let mut reached = self.reached.borrow_mut();
            *reached.counts.entry(said.outcome.clone()).or_default() += 1;
            let smallest = &mut reached.smallest;
            if smallest
                .get(&said.outcome)
                .is_none_or(|kept| smaller(&input, kept))
            {
                smallest.insert(said.outcome.clone(), input);
            }
        }
        if json::same(&said.answer, &did) {
            return Ok(());
        }
        let message = format!(
            "does not follow {} ({})\nmodel {} said {}, code said {} (outcome {})",
            running.named(),
            running.kind,
            running.hello.name,
            said.answer.shown(),
            did.shown(),
            said.outcome
        );
        Err(Unfollowed {
            message,
            key: Some(format!("follows {}", running.named())),
        })
    }

    /// A try's values as the model reads them: an array of its draws, in order.
    fn values<T: Serialize>(&self, value: &T) -> Result<Json, String> {
        let written = json::written(value)
            .map_err(|why| format!("the try's values couldn't be written as JSON: {why}"))?;
        Ok(match written {
            Json::Array(draws) if self.several => Json::Array(draws),
            one => Json::Array(vec![one]),
        })
    }

    /// Why `.unreachable` says `outcome` can't come up, if it does.
    fn why(&self, outcome: &str) -> Option<&str> {
        self.unreachable
            .iter()
            .find(|(name, _)| name == outcome)
            .map(|(_, why)| why.as_str())
    }

    /// The model and its outcomes, as a pass's event names them.
    fn followed(&self, running: &Running, reached: &Reached) -> Followed {
        let model = events::Model {
            name: running.hello.name.clone(),
            version: running.version.clone(),
            kind: running.kind.to_string(),
            proved: running.hello.proved.clone(),
        };
        let outcomes = running
            .hello
            .outcomes
            .iter()
            .map(|outcome| events::Outcome {
                name: outcome.name.clone(),
                about: outcome.about.clone(),
                count: reached.counts.get(&outcome.name).copied().unwrap_or(0),
                unreachable: self.why(&outcome.name).map(str::to_string),
                smallest: reached.smallest.get(&outcome.name).cloned(),
            })
            .collect();
        Followed { model, outcomes }
    }

    /// `followed model Trading.reserve 0.1.0 on 1,000 tries (Lean; proved reserve_keeps_within) ·
    /// outcomes approved 640 · rejected 360`: what a pass checked, and which version of the model
    /// (decision 37). Then, when any of the tries was drawn at random, how sure it is of inputs
    /// drawn as these were, from the `random` tries it passed, its long form when `explain`, and
    /// the guide the first time `pointed` is asked (decision 41).
    pub(crate) fn claim(&self, random: u32, explain: bool, pointed: &Pointed) -> String {
        let running = self.running.borrow();
        let reached = self.reached.borrow();
        let tries: u64 = reached.counts.values().sum();
        let proved = if running.hello.proved.is_empty() {
            String::new()
        } else {
            format!("; proved {}", running.hello.proved.join(", "))
        };
        let outcomes: Vec<String> = running
            .hello
            .outcomes
            .iter()
            .map(|outcome| match self.why(&outcome.name) {
                Some(why) => format!("{} unreachable ({why})", outcome.name),
                None => {
                    let count = reached.counts.get(&outcome.name).copied().unwrap_or(0);
                    format!("{} {}", outcome.name, grouped(count))
                }
            })
            .collect();
        let claim = format!(
            "followed {} on {} ({}{proved}) · outcomes {}",
            running.named(),
            counted(tries, "try", "tries"),
            running.kind,
            outcomes.join(" · ")
        );
        claim + &how_sure::told(random, Unit::Tries, explain, pointed)
    }
}

impl Floor for Following {
    /// Fails when an outcome the model names never came up and isn't said to be unreachable, or
    /// one said to be unreachable came up: either way the tries said less than a pass would
    /// claim. Else what the pass's event says of the model.
    fn floor(&self, again: &Again) -> Result<Followed, Unmet> {
        let running = self.running.borrow();
        let reached = self.reached.borrow();
        let tries: u64 = reached.counts.values().sum();
        let name = &running.hello.name;
        for outcome in &running.hello.outcomes {
            let count = reached.counts.get(&outcome.name).copied().unwrap_or(0);
            match (self.why(&outcome.name), count) {
                (Some(said), 1..) => {
                    return Err(unmet(
                        &outcome.name,
                        format!(
                            "model {name}'s outcome {} came up {}{}, but .unreachable said: {said}{}",
                            outcome.name,
                            counted(count, "time", "times"),
                            again.seed,
                            again.rerun
                        ),
                    ));
                }
                (None, 0) => {
                    let about = outcome
                        .about
                        .as_ref()
                        .map_or_else(String::new, |about| format!(" ({about})"));
                    return Err(unmet(
                        &outcome.name,
                        format!(
                            "model {name}'s outcome {}{about} never came up in {}{}, so following it \
                         said nothing of that case: widen the domains, or say why it can't with \
                         .unreachable({}, \"…\"){}",
                            outcome.name,
                            counted(tries, "try", "tries"),
                            again.seed,
                            quoted(&outcome.name),
                            again.rerun
                        ),
                    ));
                }
                _ => {}
            }
        }
        Ok(self.followed(&running, &reached))
    }
}

impl Run {
    /// The run, following a model: checked after the tries, before a pass says it passed.
    pub(crate) fn following(mut self, following: Option<Rc<dyn Floor>>) -> Self {
        self.following = following;
        self
    }

    /// What the run follows judges each step as it's taken, `on`, or once the runs all ran.
    pub(crate) fn judging(&self, on: bool) {
        if let Some(following) = &self.following {
            following.judging(on);
        }
    }

    /// Whether what the run follows judges the runs once they all ran (decision 110).
    pub(crate) fn judges_later(&self) -> bool {
        self.following
            .as_ref()
            .is_some_and(|following| following.judges_later())
    }

    /// Whether what the run follows, judging the runs once they all ran, found one that fails it,
    /// from now on judging each run as it runs; or why it couldn't judge them.
    pub(crate) fn failed_later(&self) -> Result<bool, String> {
        match &self.following {
            Some(following) => following.failed_later().map_err(|why| self.painted(why)),
            None => Ok(false),
        }
    }

    /// The floor of the model the run follows, if it follows one: what its pass's event says of
    /// the model, or what the run fails with.
    pub(crate) fn followed(&self) -> Result<Option<Followed>, Unmet> {
        let Some(following) = &self.following else {
            return Ok(None);
        };
        let seed = self.seeding.seed;
        let rerun = self.rerun_line(seed);
        let again = Again {
            seed: format!(" (seed {seed:#x})"),
            rerun: rerun.map_or_else(String::new, |line| format!("\n  rerun: {line}")),
        };
        following.floor(&again).map(Some)
    }
}

/// The smaller of two inputs as shown: the shorter, then the first in order, so the same tries
/// keep the same one on every machine. Whether `one` is smaller than `kept`.
fn smaller(one: &str, kept: &str) -> bool {
    let (ones, keeps) = (one.chars().count(), kept.chars().count());
    ones < keeps || (ones == keeps && one < kept)
}

#[cfg(test)]
mod tests;
