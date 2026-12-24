//! Steps on tasks (R38): `for_all(steps).tasks(n)` over [`shared_steps`](super::shared_steps), the
//! async counterpart of `.threads(n)`. Each try's steps are drawn as threads' are, some to take
//! first and the rest for each task, then played on every schedule with at most 2 preemptions,
//! fewest first, up to 1,000 a try, by proptastic's own executor ([`executor`]).
//!
//! The executor polls each task itself, one poll at a time, on the thread that plays the try, so
//! the state is shared by `&S` and needs neither `Send` nor `Sync`. A point is wherever a task's
//! poll returns `Pending`, and between two of its steps: there the [`Explorer`] picks which ready
//! task is polled next, the one polled last first, so a pick of another is a preemption when it
//! could have gone on. A task's waker marks it ready, so `tokio::sync`'s locks, channels and
//! `Notify` work unchanged. The steps are shrunk as threads' are, and a failure pins them,
//! `[proptastic::first([…]), proptastic::task([…]), proptastic::task([…])]`, a pin holding no
//! schedule: a pinned example plays every schedule too, and the same picks replay the same one.
//!
//! Under `.check()` the tasks are played alone, with no runtime: every wake is the tasks' own, so a
//! point where none is ready and some haven't finished is a deadlock, named task by task (R40),
//! once a second look, one more poll of each, finds none goes on. Inside a runtime, tokio defers
//! some wakes past anything `.check()` sees, and [`alone`] says what it noticed of that.
//! Under `.check_async().await` they're played within the runtime that awaits the property, so a
//! task may wait on its timers, IO or actors: none ready means wait for the runtime, and a play
//! still waiting after 10 seconds is dropped and fails as stuck (R39). A schedule replayed is
//! checked point by point: where a task is ready that wasn't, or isn't that was, the schedule
//! can't be replayed, and the failure says so (R40).
//!
//! Only the tasks proptastic plays are scheduled: a task the code under test starts with
//! `tokio::spawn` runs on tokio's scheduler, in tokio's order, and a race between two operations
//! that never wait has no point between them. Code that takes `proptastic::tokio`'s shims of
//! `tokio::sync` and `spawn` under `cfg(proptastic)` (R41) has both: [`hooks`] is how a shim tells
//! the executor of a point before what it does, and hands it a task to play beside the steps'.

pub(crate) mod alone;
pub(crate) mod executor;
pub(crate) mod hooks;
mod play;

use std::collections::HashSet;
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use super::explorer::Explorer;
use super::schedule::Scheduled;
use super::searched::Bound;
use super::{BOUND, Judge, MOST, MOST_SCHEDULES, On, Part, Searched, SharedSteps, Threaded};
use super::{claim, cut, pinned};
use crate::checker::deadline::unless_stuck;
use crate::report::WIDTH_BY_DEFAULT;
use crate::steps::Step;
use executor::Choosing;
use hooks::Accompanied;

/// How tasks are played, and a step taken one at a time: alone, every wake the tasks' own, under
/// `.check()`; or within the runtime that awaits `.check_async()`, waiting for it, until stuck
/// after the wait given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Alone,
    Within(Duration),
}

/// `future`, driven as `mode` says: alone, polled here and now, again each time it wakes itself,
/// and none once it waits for a wake nothing here gives; within a runtime, awaited until it's
/// done, or none once it has waited as long as it may.
pub(crate) async fn driven<F: Future>(future: F, mode: Mode) -> Option<F::Output> {
    match mode {
        Mode::Alone => on_its_own(future),
        Mode::Within(wait) => unless_stuck(wait, Accompanied::new(future)).await,
    }
}

/// `future`, polled here and now under a waker that notes it was woken, again each time it was:
/// none once a poll, and a second look, leave it waiting with no wake, or once it has woken itself
/// and waited [`alone::MOST_SPINS`] times in a row. A second look that goes on, and a spin, are
/// what a runtime does to a wake, and [`alone`] hears of them.
pub(crate) fn on_its_own<F: Future>(future: F) -> Option<F::Output> {
    let mut future = pin!(Accompanied::new(future));
    let woken = Arc::new(Woken(AtomicBool::new(false)));
    let waker = Waker::from(Arc::clone(&woken));
    let mut cx = Context::from_waker(&waker);
    let mut spins = 0;
    let mut second_look = false;
    loop {
        woken.0.store(false, Ordering::SeqCst);
        let polled = future.as_mut().poll(&mut cx);
        let went_on = polled.is_ready() || woken.0.load(Ordering::SeqCst);
        if second_look && went_on {
            alone::saw_late();
        }
        if let Poll::Ready(output) = polled {
            return Some(output);
        }
        if went_on {
            second_look = false;
            spins += 1;
            if spins >= alone::MOST_SPINS {
                alone::saw_late();
                return None;
            }
        } else if second_look {
            alone::saw_unwoken();
            return None;
        } else {
            second_look = true;
            spins = 0;
        }
    }
}

/// Whether a future played alone has been woken since its last poll.
struct Woken(AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// A stateful test's steps on tasks, `for_all(steps).tasks(n)`: the domain of its tries' runs.
pub struct Tasks<S> {
    steps: SharedSteps<S>,
    /// The steps on the model they follow, when they follow one (decision 209).
    model: Option<SharedSteps<S>>,
    count: usize,
    /// How wide the lines saying why no order fits may be.
    width: usize,
}

impl<S> Clone for Tasks<S> {
    fn clone(&self) -> Self {
        Self {
            steps: self.steps.clone(),
            model: self.model.clone(),
            count: self.count,
            width: self.width,
        }
    }
}

/// One task's steps, in order, for `.example([…])` on steps run on tasks, a `task(…)` for each
/// task: `proptastic::task([proptastic::step("add", ())])`, as a failure's `pin it:` line gives
/// them, after a [`first`](super::first) of the steps taken before the tasks, if any.
pub fn task(steps: impl IntoIterator<Item = Step>) -> Part {
    Part {
        first: false,
        on: On::Tasks,
        steps: steps.into_iter().collect(),
    }
}

impl<S: 'static> Tasks<S> {
    /// `steps` on `count` tasks, refused past 1 to 8.
    pub(crate) fn new(steps: SharedSteps<S>, count: usize) -> Result<Self, String> {
        if !(1..=MOST).contains(&count) {
            return Err(format!(
                "proptastic: .tasks(n) takes 1 to {MOST} tasks: {count}"
            ));
        }
        Ok(Self {
            steps,
            model: None,
            count,
            width: WIDTH_BY_DEFAULT,
        })
    }

    /// These steps, whose answers some order of them on `model`'s state must give too.
    pub(crate) fn following(self, model: impl Fn() -> S + 'static) -> Self {
        Self {
            model: Some(self.steps.on(model)),
            ..self
        }
    }

    /// These steps, saying why no order fits in lines no wider than `width`.
    pub(crate) fn wide(self, width: usize) -> Self {
        Self { width, ..self }
    }

    /// These steps, refused when there's no step to take.
    pub(crate) fn ready(&self) -> Result<Self, String> {
        if self.steps.kinds.is_empty() {
            return Err(
                "proptastic: shared_steps(…) needs at least one .step(…) to take".to_string(),
            );
        }
        Ok(self.clone())
    }

    /// The run `.example([…])` pins: perhaps a `first(…)`, then a `task(…)` for each task.
    #[track_caller]
    pub(crate) fn pinned(&self, parts: Vec<Part>) -> Threaded<S> {
        pinned(&self.steps, On::Tasks, self.count, parts)
    }

    /// Plays `run` on every schedule within the bound, fewest preemptions first, as `mode` says,
    /// failing on the first that goes wrong: what it searched, as threads' search says it.
    pub(crate) async fn play(&self, run: Threaded<S>, mode: Mode) -> Bound {
        let (run, mut drawing) = match &run.lent {
            Some(lent) => {
                let choosing = Choosing::new(Explorer::new(0), Vec::new());
                // On the heap: the play holds every part of the schedule, beside the others'.
                let playing = Box::pin(play::drawn_played(self, lent, choosing, mode));
                let (run, first, chose) = playing.await;
                (run, Some((first, chose)))
            }
            None => (run, None),
        };
        let mut schedules = 0;
        let mut checked = HashSet::new();
        let judge = Judge {
            steps: &self.steps,
            model: self.model.as_ref(),
            run: &run,
            width: self.width,
            on: On::Tasks,
            mode,
        };
        let mut full = Bound {
            bound: None,
            schedules: 0,
        };
        for bound in 0..=BOUND {
            let first = drawing.take();
            match self
                .within(&judge, bound, (&mut schedules, &mut checked), first)
                .await
            {
                Ok(within) => {
                    full = Bound {
                        bound: Some(bound),
                        schedules: within,
                    };
                }
                Err(within) => return cut(full, within),
            }
        }
        full
    }

    /// Plays the run `judge` judges on every schedule with up to `bound` preemptions, each counted
    /// in `schedules`, each history `checked` once, the first of them `first` when it was played
    /// already, as it drew the run: how many there were, or, once the count passes the cap, how
    /// many ran. Each schedule after the first replays the points of the one before up to the pick
    /// it changes.
    async fn within(
        &self,
        judge: &Judge<'_, S>,
        bound: usize,
        (schedules, checked): (&mut usize, &mut HashSet<String>),
        mut first: Option<(Scheduled<S>, Choosing)>,
    ) -> Result<u64, u64> {
        let mut choosing = Choosing::new(Explorer::new(bound), Vec::new());
        let mut within = 0;
        loop {
            *schedules += 1;
            if *schedules > MOST_SCHEDULES {
                return Err(within);
            }
            let (result, chose) = match first.take() {
                Some(played) => played,
                None => play::played(&self.steps, judge.run, choosing, judge.mode).await,
            };
            judge.judged(result, checked).await;
            within += 1;
            let (mut explorer, before) = chose.next();
            if !explorer.next() {
                return Ok(within);
            }
            choosing = Choosing::new(explorer, before);
        }
    }

    /// `passed on 2 tasks, 100 runs (every schedule with up to 2 preemptions: 4,812) · no
    /// deadlock · held "…"`: what a pass searched and checked, as threads' says it.
    pub(crate) fn claim(&self, searched: &Searched) -> String {
        claim(
            &self.steps,
            On::Tasks,
            self.count,
            searched,
            self.model.is_some(),
        )
    }
}

impl<S: 'static> crate::Domain<Threaded<S>> for Tasks<S> {
    fn draw(&self, source: &mut crate::Source) -> Threaded<S> {
        super::drawn(&self.steps, self.count, source)
    }

    fn draw_for_check(&self, source: &mut crate::Source) -> Threaded<S> {
        super::drawn_for_check(&self.steps, self.count, source)
    }
}

#[cfg(test)]
mod tests;
