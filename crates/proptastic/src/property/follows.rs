//! Following a model, `.follows(model, answer)` in place of `.check` (decision 33), and
//! `.unreachable(outcome, reason)` for an outcome the draws can't reach.

use std::io::Write;
use std::rc::Rc;

use serde::Serialize;

use super::Property;
use crate::binary::Seen;
use crate::following::{Floor, Following};
use crate::how_sure;
use crate::model::{Model, Unstarted};
use crate::run::replayed::say;
use crate::search::armed::Armed;
use crate::settings::Settings;
use crate::{Domain, SourceForm};

impl<T, D: Domain<T>> Property<T, D> {
    /// Says an outcome of the model the property follows can't come up for what's drawn, and
    /// why: `.unreachable("breach", "these orders are all far below the limit")`. The run doesn't
    /// ask for it, a pass prints the reason, and it fails if the outcome comes up after all.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, spec, steps};
    /// use serde::Serialize;
    ///
    /// #[derive(Serialize)]
    /// struct Counted {
    ///     i: u32,
    /// }
    ///
    /// // Spec Counter counts to 8, so a count past it has left the model.
    /// let counted = spec(
    ///     ("Counter", "tests/models/tla/Counter.dot"),
    ///     |count: &u32| Counted { i: *count },
    ///     |count| *count <= 8,
    /// );
    /// let counter = steps(|| 0_u32).step("increment", (), |count, ()| *count += 1);
    /// for_all(counter)
    ///     .id("a_counter_that_only_counts_up")
    ///     .unreachable("Reset", "these steps never reset")
    ///     .follows(counted);
    /// ```
    pub fn unreachable(mut self, outcome: &str, reason: impl Into<String>) -> Self {
        self.unreachable.push((outcome.to_string(), reason.into()));
        self
    }
}

impl<T: SourceForm + Serialize, D: Domain<T>> Property<T, D> {
    /// Runs the property against `model`, in place of `.check`: each try's values to the model,
    /// as an array of its draws in a model's JSON ([`crate::json`]), and to `answer`, the code's
    /// answer, which must be the one the model gives. A try where they differ fails, shrinking as
    /// any failure does, `model <name> said <X>, code said <Y> (outcome <o>)`. A pass fails too
    /// when an outcome the model names never came up and `.unreachable` doesn't say why, or one it
    /// names came up; otherwise it prints what it followed, how often each outcome came up, and
    /// how sure it is.
    ///
    /// The model runs once for the property's every try. A [`lean`](crate::lean) model that can't
    /// start, as it isn't built or Lean isn't installed, skips the property: it makes no tries and
    /// passes, as libtest can't skip a test once it has started, and says why on the process's
    /// stderr, past libtest's capture, so `cargo test` shows the line beside the test's `ok`. With
    /// `CI` set, or `PROPTASTIC_MODEL_UNAVAILABLE_SKIP=off`, it fails, naming how to build it, as
    /// any other model that can't start does.
    ///
    /// # Examples
    ///
    /// A model starts a process, which a doctest doesn't, so these are integration tests that run
    /// in CI: [`follows_a_command.rs`] follows a model in any language, [`command`](crate::command),
    /// and [`follows_a_lean_model.rs`] one in Lean, [`lean`](crate::lean). Steps that follow a
    /// spec's state graph, `.follows(spec)` with [`spec`](crate::spec), start none, so their
    /// example runs as a doctest.
    ///
    /// [`follows_a_command.rs`]: https://github.com/proptastic/proptastic-rs/blob/main/docs/tests/follows_a_command.rs
    /// [`follows_a_lean_model.rs`]: https://github.com/proptastic/proptastic-rs/blob/main/docs/tests/follows_a_lean_model.rs
    ///
    /// # Panics
    ///
    /// When a try's answer isn't the model's, with the shrunk input; when the outcomes the model
    /// names don't come up as `.unreachable` says; and when the model can't start, but where a Lean
    /// model skips, as above.
    #[track_caller]
    pub fn follows<A: Serialize>(self, model: Model, answer: impl FnMut(T) -> A) {
        self.one_value(".follows(…)");
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        match self.followed(settings, &model, answer) {
            Ok(Ending::Claimed(claim)) => say(&claim),
            Ok(Ending::Skipped(line)) => skipped(&line),
            Err(failure) => panic!("{failure}"),
        }
    }

    /// The property run under `settings` against `model`: what a pass claims, the line a skip
    /// says, or what it failed with.
    pub(crate) fn followed<A: Serialize>(
        mut self,
        settings: Result<Settings, String>,
        model: &Model,
        mut answer: impl FnMut(T) -> A,
    ) -> Result<Ending, String> {
        let settings = settings?;
        let (colours, explain) = (settings.colours, settings.explain);
        let replays = settings.token.is_some();
        let running = match model.start(&settings.models) {
            Ok(running) => running,
            Err(Unstarted::Unavailable(unavailable)) if settings.model_unavailable_skip => {
                let test = self.identity(&Seen::here())?.name;
                return Ok(Ending::Skipped(unavailable.line(&test)));
            }
            Err(unstarted) => return Err(unstarted.said()),
        };
        let unreachable = std::mem::take(&mut self.unreachable);
        let following = Rc::new(Following::new(running, unreachable, self.domain.several())?);
        let check = |value| {
            if let Err(unfollowed) = following.one_try(value, &mut answer) {
                unfollowed.unwind();
            }
        };
        let following_too: Option<Rc<dyn Floor>> = Some(Rc::clone(&following) as Rc<dyn Floor>);
        let random = self.ran_with(Ok(settings), Armed::taken, check, following_too)?;
        if replays {
            return Ok(Ending::Claimed(String::new()));
        }
        Ok(Ending::Claimed(crate::colour::painted_if(
            colours,
            following.claim(random, explain, &how_sure::POINTED),
        )))
    }
}

/// How a property that follows a model ended, when it didn't fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ending {
    /// It ran, and this is what its pass claims.
    Claimed(String),
    /// Its Lean model couldn't start, and this is the line its skip says (decision 179).
    Skipped(String),
}

/// Says a skip's `line` on the process's own stderr, not through `eprintln!`, which libtest
/// captures and shows only for a test that fails: so `cargo test` shows it beside the test's `ok`.
fn skipped(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}

#[cfg(test)]
mod tests;
