//! Following a model, `.follows(model, answer)` in place of `.check` (decision 33), and
//! `.unreachable(outcome, reason)` for an outcome the draws can't reach.

use std::rc::Rc;

use serde::Serialize;

use super::Property;
use crate::following::{Floor, Following};
use crate::how_sure;
use crate::model::Model;
use crate::search::armed::Armed;
use crate::settings::Settings;
use crate::{Domain, SourceForm};

impl<T, D: Domain<T>> Property<T, D> {
    /// Says an outcome of the model the property follows can't come up for what's drawn, and
    /// why: `.unreachable("breach", "these orders are all far below the limit")`. The run doesn't
    /// ask for it, a pass prints the reason, and it fails if the outcome comes up after all.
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
    /// The model runs once for the property's every try. One that isn't built fails the property,
    /// naming how to build it.
    #[track_caller]
    pub fn follows<A: Serialize>(self, model: Model, answer: impl FnMut(T) -> A) {
        self.one_value(".follows(…)");
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        match self.followed(settings, &model, answer) {
            Ok(claim) => println!("{claim}"),
            Err(failure) => panic!("{failure}"),
        }
    }

    /// The property run under `settings` against `model`: what a pass claims, or what it failed
    /// with.
    pub(crate) fn followed<A: Serialize>(
        mut self,
        settings: Result<Settings, String>,
        model: &Model,
        mut answer: impl FnMut(T) -> A,
    ) -> Result<String, String> {
        let settings = settings?;
        let (colours, explain) = (settings.colours, settings.explain);
        let running = model.start(&settings.models)?;
        let unreachable = std::mem::take(&mut self.unreachable);
        let following = Rc::new(Following::new(running, unreachable, self.domain.several())?);
        let check = |value| following.one_try(value, &mut answer);
        let following_too: Option<Rc<dyn Floor>> = Some(Rc::clone(&following) as Rc<dyn Floor>);
        let random = self.ran_with(Ok(settings), Armed::taken, check, following_too)?;
        Ok(crate::colour::painted_if(
            colours,
            following.claim(random, explain, &how_sure::POINTED),
        ))
    }
}

#[cfg(test)]
mod tests;
