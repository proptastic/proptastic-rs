//! [`Linearizer`]: whether the steps one schedule's threads took could have happened one at a time
//! (decision 39): some order of them that keeps real time, a step that returned before another
//! started coming first, where, taken one at a time on a new state after the same first steps,
//! every step ends as it did on its thread, every invariant holds, and, when the steps are
//! `.compared()`, the state ends equal to the one the threads left. The search is Wing and Gong's
//! (1993), with Lowe's cache of the steps done and the state they left (2017), keyed by the state's
//! `PartialEq` when it's compared (the `stateEquality` binding).
//!
//! It's written `async`, as a step on tasks taken one at a time may wait on the runtime that awaits
//! the property (R38); steps on threads return, so their search is driven with no runtime.

use std::future::Future;
use std::pin::Pin;

use super::schedule::Call;
use super::script::{SharedSteps, Took};
use super::tasks::{Mode, driven};
use super::{On, Threaded};
use crate::checker::within;
use crate::handles::Pool;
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
    /// The most steps it takes one at a time, [`BUDGET`] but in its own tests.
    pub(super) budget: usize,
    closest: Closest,
    /// Every order tried and where it stopped, while [`Linearizer::tried`] searches.
    collected: Option<Vec<Tried>>,
    /// Whether the steps ran on threads or tasks, as what it says names them.
    pub on: On,
    /// Whether the steps are taken one at a time on a model, not on the code (decision 209): only
    /// how each step ended is compared then, not the state they left.
    pub on_model: bool,
    /// How a step is taken one at a time: alone, or within the runtime.
    mode: Mode,
}

/// The search, as far as it's got: whether some order fits.
type Searching<'s> = Pin<Box<dyn Future<Output = Result<bool, String>> + 's>>;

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
            budget: BUDGET,
            closest: Closest::default(),
            collected: None,
            on: On::Threads,
            on_model: false,
            mode: Mode::Alone,
        }
    }

    /// Whether the order that got furthest stopped at an invariant, its steps ending as they did.
    pub(crate) fn broke_an_invariant(&self) -> bool {
        self.closest.invariant.is_some()
    }

    /// The search over `calls`, the first steps' among them, on the model `steps` start from.
    pub(crate) fn on_model(
        steps: &'a SharedSteps<S>,
        run: &'a Threaded<S>,
        calls: &'a [Call],
        shared: &'a S,
    ) -> Self {
        Self {
            on_model: true,
            ..Self::new(steps, run, &[], calls, shared)
        }
    }

    /// The search over steps that ran `on` threads or tasks, each taken one at a time as `mode`
    /// says.
    pub(crate) fn on(self, on: On, mode: Mode) -> Self {
        Self { on, mode, ..self }
    }

    /// None if some order fits; else the closest the search came.
    pub(crate) async fn check(&mut self) -> Result<Option<Closest>, String> {
        let fits = self.search(0, &mut Vec::new()).await?;
        Ok((!fits).then(|| self.closest.clone()))
    }

    /// Every order the search tried, where none fits, in the order it tried them, each once: the
    /// search again, from the start, keeping each dead end it meets.
    pub(crate) async fn tried(&mut self) -> Result<Vec<Tried>, String> {
        self.collected = Some(Vec::new());
        self.seen.clear();
        self.taken = 0;
        let searched = self.search(0, &mut Vec::new()).await;
        let tried = self.collected.take().unwrap_or_default();
        searched.map(|_| tried)
    }

    /// Whether some order of the steps not `done`, after `order`, fits: boxed, as it calls itself.
    fn search<'s>(&'s mut self, done: u64, order: &'s mut Vec<usize>) -> Searching<'s> {
        Box::pin(self.searched(done, order))
    }

    /// [`search`](Self::search)'s work: with every step placed, whether the state ends the same;
    /// else whether some step placed next leads to an order that fits.
    async fn searched(&mut self, done: u64, order: &mut Vec<usize>) -> Result<bool, String> {
        if order.len() == self.calls.len() {
            return self.ends_the_same(order).await;
        }
        for next in 0..self.calls.len() {
            if self.placed(next, done, order).await? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether some order with step `next` after `order`, and the rest after it, fits.
    async fn placed(
        &mut self,
        next: usize,
        done: u64,
        order: &mut Vec<usize>,
    ) -> Result<bool, String> {
        if done & (1 << next) != 0
            || !self.may_go_next(next, done)
            || !self.fits(next, done, order).await?
        {
            return Ok(false);
        }
        order.push(next);
        let found = self.search(done | (1 << next), order).await?;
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
    async fn fits(&mut self, next: usize, done: u64, order: &[usize]) -> Result<bool, String> {
        let pool = Pool::default();
        let state = self.replay(order, &pool).await?;
        let calls = self.calls;
        let call = &calls[next];
        let took = self.take(call, &state, &pool).await;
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
    /// compared; a model's isn't.
    async fn ends_the_same(&mut self, order: &[usize]) -> Result<bool, String> {
        let compared = self.steps.compared.clone();
        let Some(compared) = compared.filter(|_| !self.on_model) else {
            return Ok(true);
        };
        let ended = self.replay(order, &Pool::default()).await?;
        if (compared.equal)(&ended, self.shared) {
            return Ok(true);
        }
        self.note(order, None, (compared.text)(&ended), None);
        Ok(false)
    }

    /// A new state with the first steps taken on it, keeping their handles in `pool`, then
    /// `order`'s, one at a time.
    async fn replay(&mut self, order: &[usize], pool: &Pool) -> Result<S, String> {
        let state = (self.steps.start)();
        for &index in self.first {
            let mut taking = pool.taking_polls();
            let job = self.steps.waiting(&self.run.first[index], pool);
            within(&mut taking, driven(job(&state), self.mode)).await;
        }
        for &next in order {
            self.taken += 1;
            if self.taken > self.budget {
                return Err(TOO_MANY.to_string());
            }
            let calls = self.calls;
            self.take(&calls[next], &state, pool).await;
        }
        Ok(state)
    }

    /// Takes `call`'s step on `state`, one at a time, its handles from `pool`: `Waits` when it
    /// waits for a wake that never comes. A first step keeps its handles there.
    async fn take(&self, call: &Call, state: &S, pool: &Pool) -> Took {
        let job = self.steps.waiting(self.run.drawn(call), pool);
        let taking = driven(job(state), self.mode);
        let took = if call.thread == Call::FIRST {
            within(&mut pool.taking_polls(), taking).await
        } else {
            taking.await
        };
        took.unwrap_or(Took::Waits)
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
        self.run.drawn(&self.calls[index]).said.shown.flat()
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

#[cfg(test)]
pub(super) mod tests {
    use std::fmt::{self, Debug};

    use super::*;
    use crate::checker::now;
    use crate::sync::{Mutex, lock_of};
    use crate::threads::recorded::recording;
    use crate::threads::{Threads, shared_steps, thread};
    use crate::{record, step};

    /// A count, compared and shown by its value.
    pub(crate) struct Count(Mutex<i64>);

    impl Count {
        pub(crate) fn value(&self) -> i64 {
            *self.0.lock().unwrap()
        }
    }

    impl PartialEq for Count {
        fn eq(&self, other: &Self) -> bool {
            self.value() == other.value()
        }
    }

    impl Debug for Count {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "count {}", self.value())
        }
    }

    /// A count from 0, `add` adding one and recording what it left.
    pub(crate) fn adds() -> SharedSteps<Count> {
        shared_steps(|| Count(lock_of("count", 0))).step("add", (), |count: &Count, ()| {
            let mut value = count.0.lock().unwrap();
            *value += 1;
            record(*value);
        })
    }

    /// `threads` threads of one `add` each.
    pub(crate) fn run(steps: &SharedSteps<Count>, threads: usize) -> Threaded<Count> {
        let parts = (0..threads).map(|_| thread([step("add", ())])).collect();
        Threads::new(steps.clone(), threads).unwrap().pinned(parts)
    }

    /// The first step of `thread`, from `start` to `end`, having recorded `answer`.
    pub(crate) fn call(thread: usize, (start, end): (u32, u32), answer: i64) -> Call {
        let (_, answer) = recording(|| record(answer));
        Call {
            thread,
            number: 1,
            start,
            end,
            took: Took::Answer(answer.unwrap()),
        }
    }

    /// A count left at `value`.
    pub(crate) fn left(value: i64) -> Count {
        Count(lock_of("count", value))
    }

    #[test]
    fn answers_some_order_gives_fit() {
        let steps = adds();
        let run = run(&steps, 2);
        let calls = [call(0, (0, 3), 2), call(1, (1, 2), 1)];
        let state = left(2);
        let mut linearizer = Linearizer::new(&steps, &run, &[], &calls, &state);
        assert_eq!(now(linearizer.check()), Ok(None));
        assert_eq!(linearizer.said(0), "add() → 2");
        assert_eq!(linearizer.shown(1), "add()");
        assert_eq!(linearizer.shared(), "");
        assert_eq!(
            linearizer.history(),
            "0.1:0-3=Answer(2) 1.1:1-2=Answer(1) | "
        );
    }

    #[test]
    fn the_closest_order_is_the_first_that_got_furthest() {
        let steps = adds();
        let run = run(&steps, 2);
        let calls = [call(0, (0, 3), 1), call(1, (1, 2), 1)];
        let state = left(2);
        let mut linearizer = Linearizer::new(&steps, &run, &[], &calls, &state);
        let closest = Closest {
            fitted: vec!["add() → 1".into()],
            call: Some(1),
            got: "2".into(),
            invariant: None,
        };
        assert_eq!(now(linearizer.check()), Ok(Some(closest)));
        let tried = |fitted: &str, stopped: &str| Tried {
            fitted: vec![fitted.into()],
            stopped: stopped.into(),
            ended: false,
        };
        // Both orders stop at the same text, said once.
        let once = vec![tried("add() → 1", "add() → 2")];
        assert_eq!(now(linearizer.tried()), Ok(once));
    }

    #[test]
    fn a_longer_order_found_later_is_closer() {
        let steps = adds();
        let run = run(&steps, 3);
        let calls = [call(0, (0, 5), 5), call(1, (1, 4), 1), call(2, (2, 3), 3)];
        let state = left(3);
        let mut linearizer = Linearizer::new(&steps, &run, &[], &calls, &state);
        let closest = Closest {
            fitted: vec!["add() → 1".into()],
            call: Some(0),
            got: "2".into(),
            invariant: None,
        };
        assert_eq!(now(linearizer.check()), Ok(Some(closest)));
    }

    #[test]
    fn a_step_that_returned_before_another_started_goes_first() {
        let steps = adds();
        let run = run(&steps, 2);
        let state = left(2);
        let overlapping = [call(0, (0, 2), 2), call(1, (1, 3), 1)];
        let mut linearizer = Linearizer::new(&steps, &run, &[], &overlapping, &state);
        assert_eq!(now(linearizer.check()), Ok(None));
        let one_then_the_other = [call(0, (0, 1), 2), call(1, (2, 3), 1)];
        let mut linearizer = Linearizer::new(&steps, &run, &[], &one_then_the_other, &state);
        let closest = now(linearizer.check()).unwrap().unwrap();
        assert_eq!((closest.fitted.len(), closest.call), (0, Some(0)));
    }

    #[test]
    fn compared_states_must_end_alike() {
        let steps = adds().compared();
        let run = run(&steps, 1);
        let calls = [call(0, (0, 1), 1)];
        let lost = left(0);
        let mut linearizer = Linearizer::new(&steps, &run, &[], &calls, &lost);
        let closest = now(linearizer.check()).unwrap().unwrap();
        assert_eq!((closest.call, closest.got), (None, "count 1".to_string()));
        assert_eq!(linearizer.shared(), "count 0");
        assert_eq!(linearizer.history(), "0.1:0-1=Answer(1) | count 0");
        let kept = left(1);
        let mut linearizer = Linearizer::new(&steps, &run, &[], &calls, &kept);
        assert_eq!(now(linearizer.check()), Ok(None));
    }

    #[test]
    fn a_step_one_at_a_time_breaks_an_invariant_ending_as_it_did() {
        let steps = adds().invariant("at most one", |count| count.value() <= 1);
        let run = run(&steps, 2);
        let calls = [call(0, (0, 3), 1), call(1, (1, 2), 2)];
        let state = left(1);
        let mut linearizer = Linearizer::new(&steps, &run, &[], &calls, &state);
        let closest = now(linearizer.check()).unwrap().unwrap();
        assert_eq!(closest.invariant, Some(0));
        assert_eq!(closest.got, "broke invariant \"at most one\"");
    }

    #[test]
    fn a_state_already_searched_from_isn_t_searched_again() {
        let steps =
            shared_steps(|| Count(lock_of("count", 0))).step("add", (), |count: &Count, ()| {
                *count.0.lock().unwrap() += 1;
            });
        let steps = steps.compared();
        let run = run(&steps, 3);
        let done = |thread, (start, end)| Call {
            thread,
            number: 1,
            start,
            end,
            took: Took::Done,
        };
        let calls = [done(0, (0, 5)), done(1, (1, 4)), done(2, (2, 3))];
        let lost = left(1);
        let mut linearizer = Linearizer::new(&steps, &run, &[], &calls, &lost);
        let closest = now(linearizer.check()).unwrap().unwrap();
        assert_eq!(
            (closest.fitted.len(), closest.got),
            (3, "count 3".to_string())
        );
        let taken = linearizer.taken;
        let again = now(linearizer.tried()).unwrap();
        let mut fresh = Linearizer::new(&steps, &run, &[], &calls, &lost);
        assert_eq!(now(fresh.tried()).unwrap(), again);
        assert_eq!(
            (again.len(), taken, fresh.taken, fresh.seen.len()),
            (1, 15, 15, 7)
        );
    }

    #[test]
    fn a_search_past_its_budget_gives_up_saying_so() {
        let steps = adds().compared();
        let two = run(&steps, 2);
        let calls = [call(0, (0, 3), 1), call(1, (1, 2), 1)];
        let state = left(2);
        let budgeted = |budget| {
            let mut linearizer = Linearizer::new(&steps, &two, &[], &calls, &state);
            linearizer.budget = budget;
            (now(linearizer.check()), linearizer.taken)
        };
        let (checked, taken) = budgeted(BUDGET);
        assert!(checked.as_ref().unwrap().is_some());
        assert_eq!(budgeted(taken), (checked.clone(), taken));
        assert_eq!(budgeted(taken - 1).0, Err(TOO_MANY.to_string()));
        assert_eq!(budgeted(0).0, Err(TOO_MANY.to_string()));
        let one = run(&steps, 1);
        let alone = [call(0, (0, 1), 1)];
        let mut linearizer = Linearizer::new(&steps, &one, &[], &alone, &state);
        linearizer.budget = 0;
        assert_eq!(now(linearizer.check()), Err(TOO_MANY.to_string()));
        assert_eq!(now(linearizer.tried()), Err(TOO_MANY.to_string()));
    }
}
