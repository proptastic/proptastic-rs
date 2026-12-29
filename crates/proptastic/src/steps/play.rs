//! A run of steps taken on a new state (decision 32): every invariant checked at the start and
//! after each step taken; a step whose precondition doesn't hold, that rejects its arguments
//! with `assume`, or that drew a handle that isn't live, skipped; and the first invariant to
//! break, or step to fail, ending the run with its [`Trace`]. The run keeps its own handles, so
//! a step's handles are its own run's values (decision 105). Steps that draw from what the run
//! has done are drawn here, from the try's source, each as the run reaches it, so each is taken
//! once, on the one state the try made (decision 167).

use std::future::{Future, poll_fn};
use std::panic::{self, Location};
use std::pin::Pin;
use std::task::Poll;
use std::vec;

use super::trace::{self, Ending, Said, Taken, Told, Trace};
use super::{ANOTHER, LONGEST, Left, Played, Steps, Watch};
use crate::argument::Drawing;
use crate::attempt::{Failure, Outcome, Place, Traced, caught};
use crate::checker::Scope;
use crate::handles::{Kept, Pool};
use crate::source::{Lent, Opened};
use crate::spans::Label;
use crate::threads::Recording;

/// A try's steps, as drawn before any is taken, or as `.example([…])` pins them: what a stateful
/// property's check plays on a new state. Its steps are taken once, as they take their arguments.
/// Steps that draw from what the run has done are drawn as a try plays them, from the try's own
/// source, lent to its check.
pub struct Run<S> {
    pub(super) steps: Vec<Drawn<S>>,
    /// The try's source, when the steps are drawn as the try plays them.
    pub(super) lent: Option<Lent>,
}

impl<S> Run<S> {
    /// How many steps were drawn before the run is played, those that will be skipped among them:
    /// none, for steps a try draws as it plays them.
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// Whether no step was drawn before the run is played.
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

/// A run's steps as its play reaches them: drawn already, in order, or drawn from the try's source
/// as the play reaches each.
enum Next<S> {
    Drawn(vec::IntoIter<Drawn<S>>),
    AsItGoes(AsItGoes),
}

/// Steps drawn from the try's source as the play reaches each: how many were drawn, and the span
/// of the step being drawn, then of the steps, each ended however the run ends.
struct AsItGoes {
    lent: Lent,
    drawn: usize,
    step: Option<Opened>,
    /// Where the step being drawn began, past its flag.
    from: usize,
    /// Whether a search over every state is told of each step.
    followed: bool,
    /// Whether steps drawn ahead are drawn as they go only to be followed, with their stop still
    /// to read.
    stops: bool,
    _steps: Opened,
}

impl Drop for AsItGoes {
    /// Steps drawn ahead have read the flag that says stop before one fails, so these do too: the
    /// same choices, for the counterexample. Not where a step's own draw ended the run.
    fn drop(&mut self) {
        if self.stops && self.step.is_none() && self.drawn < LONGEST {
            self.lent.drawn(|source| source.flag(ANOTHER));
        }
    }
}

impl AsItGoes {
    /// Steps drawn from `lent`, the span of the steps opened.
    fn new(lent: Lent, ahead: bool) -> Self {
        let (steps, followed) = lent
            .drawn(|source| {
                let steps = source.open(Label::Steps);
                source.swarming();
                (steps, source.followed())
            })
            .unwrap_or_default();
        Self {
            from: 0,
            followed,
            stops: ahead,
            _steps: Opened::new(&lent, steps),
            lent,
            drawn: 0,
            step: None,
        }
    }

    /// The step after the flag that says another, its span opened, and its pick: none once the
    /// flag says stop, or 50 are drawn.
    fn picked<S: 'static, W>(&mut self, steps: &Steps<S, W>) -> Option<usize> {
        if self.drawn == LONGEST {
            return None;
        }
        self.drawn += 1;
        let next = self.lent.drawn(|source| {
            let flag = source.mark();
            if !source.flag(ANOTHER) {
                return None;
            }
            let span = source.open_at(Label::Step, flag);
            let from = source.mark();
            Some((span, steps.picked(source), from))
        })?;
        let Some((span, pick, from)) = next else {
            self.stops = false;
            return None;
        };
        self.from = from;
        self.step = Some(Opened::new(&self.lent, span));
        Some(pick)
    }

    /// The step `pick`'s arguments, drawn from the state and the handles `drawing` has when its
    /// precondition holds, `allowed`, then its span ended: none when it doesn't, as it's skipped.
    /// Steps drawn as they go only to be followed draw them either way, as when drawn ahead.
    fn drawn<S: 'static, W>(
        &mut self,
        steps: &Steps<S, W>,
        pick: usize,
        allowed: bool,
        drawing: &Drawing<'_, S>,
    ) -> Option<Drawn<S>> {
        let kind = &steps.kinds[pick];
        let drawn = (allowed || !steps.as_it_goes())
            .then(|| {
                let drawing = kind.as_it_goes.then_some(drawing);
                self.lent.drawn(|source| (kind.draw)(source, drawing))
            })
            .flatten();
        self.step = None;
        drawn.filter(|_| allowed)
    }
}

impl<S: 'static> Next<S> {
    /// The steps of `run`, as its play reaches them; `ahead` where they'd be drawn before it.
    fn of(run: Run<S>, ahead: bool) -> Self {
        match run.lent {
            Some(lent) => Self::AsItGoes(AsItGoes::new(lent, ahead)),
            None => Self::Drawn(run.steps.into_iter()),
        }
    }

    /// Tells a search over every state that follows the run that a step left it at `state`: it may
    /// have it draw one more.
    fn stepped<W>(&self, steps: &Steps<S, W>, state: &S) {
        if let (Self::AsItGoes(going), Some(ends)) = (self, &steps.ends) {
            if going.followed {
                let from = going.from;
                going.lent.drawn(|source| ends.stepped(state, source, from));
            }
        }
    }

    /// The next step, on `state` and the handles in `pool`: none once the run's steps are done,
    /// and a step whose precondition doesn't hold skipped, `Some(None)`.
    fn next<W>(&mut self, steps: &Steps<S, W>, state: &S, pool: &Pool) -> Option<Option<Drawn<S>>> {
        match self {
            Self::Drawn(drawn) => {
                let drawn = drawn.next()?;
                Some(steps.kinds[drawn.kind].allows(state).then_some(drawn))
            }
            Self::AsItGoes(going) => {
                let pick = going.picked(steps)?;
                let allowed = steps.kinds[pick].allows(state);
                let drawing = Drawing { state, pool };
                Some(going.drawn(steps, pick, allowed, &drawing))
            }
        }
    }
}

/// One step as drawn: which step, what tells how a failure shows it, and the step itself with its arguments,
/// taken at most once.
pub(crate) struct Drawn<S> {
    pub kind: usize,
    pub told: Told,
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
    // One future for both scopes and the panic caught, as a run takes many steps.
    let mut untaken = Some((take, state));
    let mut step: Option<Taking<'_>> = None;
    let outcome = poll_fn(|cx| {
        taking.swap();
        slot.swap();
        let polled = caught(|| {
            if let Some((take, state)) = untaken.take() {
                step = Some(take(state, pool));
            }
            step.as_mut()
                .map_or(Poll::Ready(None), |step| step.as_mut().poll(cx))
        });
        slot.swap();
        taking.swap();
        match polled {
            Ok(polled) => polled.map(Ok),
            Err(ended) => Poll::Ready(Err(ended)),
        }
    })
    .await;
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
    /// step taken, and drawing each as it's reached when the try draws them as it goes. A failure
    /// unwinds with its steps ([`Traced`]), which the try catches. It's the check of a stateful
    /// test's property, a future, so a step that waits can be awaited here.
    pub(crate) async fn play(&self, run: Run<S>) {
        let mut state = (self.start)();
        let pool = Pool::default();
        let mut taken = Vec::new();
        // What the steps follow reads each step taken; nothing else does before the run fails.
        let mut said = Vec::new();
        self.watched(&state, &said, |watch| watch.start(&state));
        self.holds(&state, &taken);
        let mut steps = Next::of(run, !self.as_it_goes());
        while let Some(drawn) = steps.next(self, &state, &pool) {
            let Some(drawn) = drawn else {
                steps.stepped(self, &state);
                continue;
            };
            let (outcome, kept) = take_on(drawn.take, &mut state, &pool).await;
            let told = drawn.told;
            let step = Taken { told, kept };
            match took(outcome) {
                Took::Done => {}
                Took::Skipped => {
                    steps.stepped(self, &state);
                    continue;
                }
                Took::Failed(failure, ending) => {
                    taken.push(step);
                    let steps = self.trace(Taken::all(&taken), &state, ending);
                    unwind(Failure {
                        steps: Some(Box::new(Played::Alone(steps))),
                        ..failure
                    });
                }
            }
            if self.watch.is_some() {
                said.push(step.said());
            }
            taken.push(step);
            self.watched(&state, &said, |watch| watch.step(&state, &said));
            self.holds(&state, &taken);
            steps.stepped(self, &state);
        }
        self.watched(&state, &said, |watch| watch.end());
        if let Some(ends) = &self.ends {
            ends.ended(&state, taken);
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
            let steps = match left.through {
                Some(through) => Trace {
                    taken: through.taken,
                    state: through.state,
                    ending,
                },
                None => self.trace(taken.to_vec(), state, ending),
            };
            unwind(Failure {
                message: left.message,
                at: None,
                steps: Some(Box::new(Played::Alone(steps))),
                key: None,
            });
        }
    }

    /// Each invariant, after `taken`: the first that doesn't hold ends the run, failing where it
    /// was given.
    fn holds(&self, state: &S, taken: &[Taken]) {
        let Some(broken) = self
            .invariants
            .iter()
            .find(|invariant| !(invariant.holds)(state))
        else {
            return;
        };
        let taken = Taken::all(taken);
        let failure = Failure {
            message: trace::broke(&broken.name, &taken),
            at: Some(place(broken.at)),
            steps: None,
            key: None,
        };
        let ending = Ending::Broke(broken.name.clone());
        let steps = self.trace(taken, state, ending);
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
