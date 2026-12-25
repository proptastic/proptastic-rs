//! A spec's actions as a pass holds them, either way it's followed (decisions 34 and 110): each
//! must come up, unless `.unreachable` says why it can't, and none said to be unreachable may; a
//! pass counts each, and its event names the spec and each action as an outcome.

use std::collections::HashMap;

use proptastic_files::events;

use crate::following::{Again, Followed, Unmet, unmet};
use crate::run::{counted, grouped};

/// A spec's actions, in the order it has them, and those `.unreachable` says can't come up, each
/// with why.
pub(crate) struct Actions<'a> {
    pub name: &'a str,
    pub version: &'a str,
    pub actions: &'a [String],
    pub unreachable: &'a [(String, String)],
}

impl Actions<'_> {
    /// Why `.unreachable` says `action` can't come up, if it does.
    pub(crate) fn why(&self, action: &str) -> Option<&str> {
        self.unreachable
            .iter()
            .find(|(name, _)| name == action)
            .map(|(_, why)| why.as_str())
    }

    /// Refused when `.unreachable` names an action the spec hasn't got.
    pub(crate) fn known(&self) -> Result<(), String> {
        match self
            .unreachable
            .iter()
            .find(|(action, _)| !self.actions.contains(action))
        {
            Some((action, _)) => Err(format!(
                "proptastic: spec {} has no action {action}: it has {}",
                self.name,
                self.actions.join(", ")
            )),
            None => Ok(()),
        }
    }

    /// `Reserve 412 · Expire unreachable (no clock here)`: each action, as a pass says it.
    pub(crate) fn counted(&self, taken: &HashMap<String, u64>) -> String {
        let actions: Vec<String> = self
            .actions
            .iter()
            .map(|action| match self.why(action) {
                Some(why) => format!("{action} unreachable ({why})"),
                None => format!(
                    "{action} {}",
                    grouped(taken.get(action).copied().unwrap_or(0))
                ),
            })
            .collect();
        actions.join(" · ")
    }

    /// Fails when an action never came up in `runs` and isn't said to be unreachable, or came up
    /// though it's said to be, each as `taken` counts them, saying how to see it `again`. Else the
    /// spec as a pass's event names it, a model of the kind `TLA+`, which proves none, and each of
    /// its actions as an outcome, with the steps it took.
    pub(crate) fn floor(
        &self,
        taken: &HashMap<String, u64>,
        runs: u64,
        again: &Again,
    ) -> Result<Followed, Unmet> {
        let name = self.name;
        for action in self.actions {
            let count = taken.get(action).copied().unwrap_or(0);
            match (self.why(action), count) {
                (Some(said), 1..) => {
                    return Err(unmet(
                        action,
                        format!(
                            "spec {name}'s action {action} came up {}{}, but .unreachable said: \
                         {said}{}",
                            counted(count, "time", "times"),
                            again.seed,
                            again.rerun
                        ),
                    ));
                }
                (None, 0) => {
                    return Err(unmet(
                        action,
                        format!(
                            "spec {name}'s action {action} never came up in {}{}, so following it \
                         said nothing of that step: widen the steps, or say why it can't with \
                         .unreachable(\"{action}\", \"…\"){}",
                            counted(runs, "run", "runs"),
                            again.seed,
                            again.rerun
                        ),
                    ));
                }
                _ => {}
            }
        }
        let outcomes = self
            .actions
            .iter()
            .map(|action| events::Outcome {
                name: action.clone(),
                about: None,
                count: taken.get(action).copied().unwrap_or(0),
                unreachable: self.why(action).map(str::to_string),
                smallest: None,
            })
            .collect();
        let model = events::Model {
            name: name.to_string(),
            version: Some(self.version.to_string()),
            kind: "TLA+".to_string(),
            proved: Vec::new(),
        };
        Ok(Followed { model, outcomes })
    }
}

/// The share of `steps` that `left` is, in whole percent, rounded half up.
pub(crate) fn share(left: u64, steps: u64) -> u64 {
    if steps == 0 {
        0
    } else {
        (200 * left + steps) / (2 * steps)
    }
}

/// The warning a pass ends with when over half the changing steps left the model, its `share`.
pub(crate) fn warned(share: u64) -> &'static str {
    if share > 50 {
        "\n! most steps left the model: widen the constants TLC checked, or draw steps within them"
    } else {
        ""
    }
}
