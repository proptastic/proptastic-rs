//! A stateful test, `for_all(steps)`: `.tries`, `.seed`, `.id` and `.via` as on any property, its
//! own `.example([…])` of steps, and `.check()`, whose check is the invariants and the steps' own
//! assertions (decision 32).

use std::any::Any;

use super::Property;
use crate::run::Example;
use crate::settings::Settings;
use crate::steps::{Run, Steps};

// These take `&mut self`, so that method lookup, which tries `self` first, finds a plain property's
// `.example(value)` and `.check(|value| …)` before them wherever they apply; a run of steps isn't a
// `SourceForm`, so for steps those don't, and these are found. A property kept in a variable to
// run later is `let mut`.
impl<S: 'static> Property<Run<S>, Steps<S>> {
    /// Steps to take, in order, before the random tries: each `step("deposit",
    /// ("alice".to_string(), 1_i64))`, its arguments typed exactly as the step takes them, or for
    /// steps of an enum its values, as a failure's `pin it:` line gives them:
    /// `.example([step("open", ()), step("deposit", 5_i64)])`.
    #[track_caller]
    pub fn example<P: Any>(&mut self, steps: impl IntoIterator<Item = P>) -> Self {
        let run = self.domain.pinned(steps);
        self.examples.push(Example {
            value: run,
            via: None,
        });
        self.taken()
    }

    /// Runs it now: the examples, then the random tries, each a run of steps on a new state. It
    /// panics with the shrunk steps if an invariant breaks or a step fails.
    #[track_caller]
    pub fn check(&mut self) {
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        if let Err(failure) = self.taken().played(settings) {
            panic!("{failure}");
        }
    }

    /// The stateful test run under `settings`: what it failed with, if it did.
    pub(crate) fn played(self, settings: Result<Settings, String>) -> Result<(), String> {
        let steps = self.domain.ready()?;
        let property = Self {
            stateful: true,
            ..self
        };
        property.run(settings, |run| steps.play(run))
    }

    /// This property, moved out of `self`, which keeps its steps and nothing more.
    fn taken(&mut self) -> Self {
        Self {
            domain: self.domain.clone(),
            examples: std::mem::take(&mut self.examples),
            tries: self.tries,
            seed: self.seed,
            id: self.id.take(),
            allowed: std::mem::take(&mut self.allowed),
            exhaustively: self.exhaustively,
            stateful: self.stateful,
            threaded: self.threaded,
            unreachable: std::mem::take(&mut self.unreachable),
            at: self.at,
        }
    }
}
