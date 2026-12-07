//! A run of steps taken on a new state (decision 32): every invariant checked at the start and
//! after each step taken; a step whose precondition doesn't hold, that rejects its arguments
//! with `assume`, or that drew a handle that isn't live, skipped; and the first invariant to
//! break, or step to fail, ending the run with its [`Trace`]. The run keeps its own handles, so
//! a step's handles are its own run's values (decision 105).

use std::future::Future;
use std::panic::{self, Location};
use std::pin::Pin;

use super::trace::{self, Ending, Said, Trace};
use super::{Left, Played, Steps, Watch};
use crate::attempt::{Failure, Outcome, Place, Traced, caught_polls};
use crate::checker::within;
use crate::handles::{Kept, Pool};
use crate::threads::Recording;

/// A try's steps, as drawn before any is taken, or as `.example([…])` pins them: what a stateful
/// property's check plays on a new state. Its steps are taken once, as they take their arguments.
pub struct Run<S> {
    pub(super) steps: Vec<Drawn<S>>,
}

impl<S> Run<S> {
    /// How many steps were drawn, those that will be skipped among them.
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// Whether no step was drawn.
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

/// One step as drawn: which step, how a failure shows it, and the step itself with its arguments,
/// taken at most once.
pub(crate) struct Drawn<S> {
    pub kind: usize,
    pub said: Said,
    pub take: Take<S>,
}

/// A step with its arguments, taken once, each handle its value from the run's pool.
pub(crate) type Take<S> = Box<dyn for<'a> FnOnce(&'a mut S, &'a Pool) -> Taking<'a>>;

/// A step being taken, borrowing the state: what its `Err` said, if it returned one; none when it
/// isn't taken, as a handle it drew isn't live. A step that returns is taken when it's called, and
/// the future is ready; an async step is taken as the future is polled.
pub(crate) type Taking<'a> = Pin<Box<dyn Future<Output = Option<Option<String>>> + 'a>>;

/// `take`, as a [`Take`]: a closure whose future borrows what it's given.
pub(crate) fn take<S>(
    take: impl for<'a> FnOnce(&'a mut S, &'a Pool) -> Taking<'a> + 'static,
) -> Take<S> {
    Box::new(take)
}

/// Takes `take` on `state`, each handle its value from `pool`: how it went, its panic caught, and
/// the handles it kept. The pool, and a closed slot for `record`, are the thread's for each poll
/// of the step and no longer, as the runtime may run other tasks between two polls (decision 138).
pub(crate) async fn take_on<S>(
    take: Take<S>,
    state: &mut S,
    pool: &Pool,
) -> (Result<Option<Option<String>>, Outcome>, Vec<Kept>) {
    let mut taking = pool.taking_polls();
    let mut slot = Recording::closed();
    let step = caught_polls(async { take(state, pool).await });
    let outcome = within(&mut taking, within(&mut slot, step)).await;
    (outcome, taking.kept())
}

/// How taking one step went.
enum Took {
    Done,
    /// Skipped by an `assume` in it.
    Skipped,
    /// Failed, as the step's own failure.
    Failed(Failure, Ending),
}

impl<S: 'static, W> Steps<S, W> {
    /// Takes `run`'s steps on a new state, checking every invariant at the start and after each
    /// step taken. A failure unwinds with its steps ([`Traced`]), which the try catches. It's the
    /// check of a stateful test's property, a future, so a step that waits can be awaited here.
    pub(crate) async fn play(&self, run: Run<S>) {
        let mut state = (self.start)();
        let pool = Pool::default();
        let mut taken = Vec::new();
        self.watched(&state, &taken, |watch| watch.start(&state));
        self.holds(&state, &taken);
        for drawn in run.steps {
            if !self.kinds[drawn.kind].allows(&state) {
                continue;
            }
            let (outcome, kept) = take_on(drawn.take, &mut state, &pool).await;
            let said = drawn.said.keeping(&kept);
            match took(outcome) {
                Took::Done => {}
                Took::Skipped => continue,
                Took::Failed(failure, ending) => {
                    taken.push(said);
                    let steps = self.trace(taken, &state, ending);
                    unwind(Failure {
                        steps: Some(Box::new(Played::Alone(steps))),
                        ..failure
                    });
                }
            }
            taken.push(said);
            self.watched(&state, &taken, |watch| watch.step(&state, &taken));
            self.holds(&state, &taken);
        }
    }

    /// What watches the steps, as a spec they follow does, says of the run so far, `taken`
    /// reaching `state`: when it left the spec, the run ends.
    fn watched(
        &self,
        state: &S,
        taken: &[Said],
        check: impl FnOnce(&dyn Watch<S>) -> Result<(), Left>,
    ) {
        let Some(watch) = &self.watch else {
            return;
        };
        if let Err(left) = check(watch.as_ref()) {
            let ending = Ending::Spec {
                key: left.key,
                more: left.more,
            };
            let steps = self.trace(taken.to_vec(), state, ending);
            unwind(Failure {
                message: left.message,
                at: None,
                steps: Some(Box::new(Played::Alone(steps))),
            });
        }
    }

    /// Each invariant, after `taken`: the first that doesn't hold ends the run, failing where it
    /// was given.
    fn holds(&self, state: &S, taken: &[Said]) {
        let Some(broken) = self
            .invariants
            .iter()
            .find(|invariant| !(invariant.holds)(state))
        else {
            return;
        };
        let failure = Failure {
            message: trace::broke(&broken.name, taken),
            at: Some(place(broken.at)),
            steps: None,
        };
        let ending = Ending::Broke(broken.name.clone());
        let steps = self.trace(taken.to_vec(), state, ending);
        unwind(Failure {
            steps: Some(Box::new(Played::Alone(steps))),
            ..failure
        });
    }

    /// What the run did, `taken` and how it ended, with the state's text when the steps have one.
    fn trace(&self, taken: Vec<Said>, state: &S, ending: Ending) -> Trace {
        Trace {
            taken,
            state: self.state.as_ref().map(|text| text(state)),
            ending,
        }
    }
}

/// How a step went, from what taking it returned or how it unwound: a returned `Err` is `threw`,
/// a panic is `failed`, as a failed `assert!` can't be told from an `unwrap()` (the `threw`
/// binding).
fn took(taken: Result<Option<Option<String>>, Outcome>) -> Took {
    match taken {
        Ok(Some(None)) => Took::Done,
        Ok(Some(Some(error))) => Took::Failed(Failure::said(error), Ending::Threw),
        Err(Outcome::Failed(failure)) => Took::Failed(failure, Ending::Failed),
        Ok(None) | Err(_) => Took::Skipped,
    }
}

/// Ends the run with `failure`, its steps with it.
pub(super) fn unwind(failure: Failure) -> ! {
    panic::panic_any(Traced(failure))
}

/// Where an invariant was given, as a failure names its place.
fn place(at: &Location<'_>) -> Place {
    Place {
        file: at.file().to_string(),
        line: at.line(),
        column: at.column(),
    }
}
