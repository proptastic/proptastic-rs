//! One schedule of steps on tasks (R38): the first steps one at a time, then each task's steps on
//! the state they share, played by the [`executor`](super::executor) as the schedule picks, and
//! what it did, as threads' schedules say it, so threads' judge judges it.

use std::cell::RefCell;
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use super::super::schedule::{Ended, Scheduled};
use super::super::script::Waiting;
use super::super::script::{Drawn, SharedSteps, Took};
use super::super::{Parts, Threaded, drawn_taking};
use super::executor::{Choosing, Log, Playing, Task, named};
use super::hooks::Accompanied;
use super::{Mode, Tasks, on_its_own};
use crate::argument::Drawing;
use crate::checker::within;
use crate::handles::{Kept, Pool};
use crate::source::Lent;
use crate::stuck;

/// The first steps a schedule took, by their place among the first steps drawn, and the handles
/// each kept.
#[derive(Default)]
struct First {
    taken: Vec<usize>,
    kept: Vec<Vec<Kept>>,
}

/// A schedule begun as `mode` says: within a runtime, once it has let the runtime run, so each
/// schedule starts alike, as a runtime that counts what a task does between two of its polls, as
/// tokio's budget does, would make a point of its own once the count runs out. Then a new state
/// of `steps`, no handles kept, nothing logged, and no first step taken.
async fn begun<S>(steps: &SharedSteps<S>, mode: Mode) -> (Arc<S>, Pool, RefCell<Log>, First) {
    match mode {
        Mode::Alone => super::alone::scheduled(),
        Mode::Within(_) => yielded().await,
    }
    let state = Arc::new((steps.start)());
    (state, Pool::default(), RefCell::default(), First::default())
}

/// Plays `run` on the schedule `choosing` picks, as `mode` says: what it did, and the picks, for
/// the next schedule.
pub(super) async fn played<S: 'static>(
    steps: &SharedSteps<S>,
    run: &Threaded<S>,
    mut choosing: Choosing,
    mode: Mode,
) -> (Scheduled<S>, Choosing) {
    let (state, pool, log, mut first) = begun(steps, mode).await;
    let play = Play {
        steps,
        state: &state,
        pool: &pool,
        log: &log,
    };
    let playing = Box::pin(play.ended(run, &mut first, &mut choosing, mode == Mode::Alone));
    let ended = within_its_wait(playing, mode)
        .await
        .unwrap_or_else(|wait| stuck_after(&choosing, wait));
    let scheduled = scheduled(state, log, first, ended);
    (scheduled, choosing)
}

/// Plays a try's first schedule of `tasks`' steps, the one `choosing` picks, as `mode` says,
/// drawing its run from `lent`'s source as it goes (decision 167): each first step taken as it's
/// drawn, so the steps after it draw from what it left, then the tasks'. Gives the run as drawn,
/// what the schedule did, and the picks, for the next schedule.
pub(super) async fn drawn_played<S: 'static>(
    tasks: &Tasks<S>,
    lent: &Lent,
    mut choosing: Choosing,
    mode: Mode,
) -> (Threaded<S>, Scheduled<S>, Choosing) {
    let steps = &tasks.steps;
    let (state, pool, log, mut first) = begun(steps, mode).await;
    let mut parts = Parts::new(tasks.count);
    let play = Play {
        steps,
        state: &state,
        pool: &pool,
        log: &log,
    };
    let alone = mode == Mode::Alone;
    let playing = Box::pin(async {
        let drawing = Drawing {
            state: &*state,
            pool: &pool,
        };
        let mut ended = None;
        let take = async |index, drawn: &Drawn<S>| {
            ended = play.taken(index, drawn, &mut first, alone).await;
            ended.is_none()
        };
        drawn_taking(&mut parts, steps, lent, Some(&drawing), take).await;
        if ended.is_some() {
            return ended;
        }
        let run = parts.run();
        Playing::new(play.tasks(&run), alone, &log, &mut choosing).await
    });
    let ended = within_its_wait(playing, mode)
        .await
        .unwrap_or_else(|wait| stuck_after(&choosing, wait));
    let scheduled = scheduled(state, log, first, ended);
    (parts.run(), scheduled, choosing)
}

/// How `playing` ended, as `mode` says: alone, as it ends; within a runtime, as it ends unless
/// it's still waiting after its wait, which it gives. The play is on the heap, as it holds every
/// part of the schedule.
async fn within_its_wait(
    playing: Pin<Box<dyn Future<Output = Option<Ended>> + '_>>,
    mode: Mode,
) -> Result<Option<Ended>, Duration> {
    match mode {
        Mode::Alone => Ok(playing.await),
        Mode::Within(wait) => crate::checker::deadline::unless_stuck(wait, playing)
            .await
            .ok_or(wait),
    }
}

/// How a play that was still waiting after `wait` ended: stuck, the tasks `choosing` says were
/// waiting named.
fn stuck_after(choosing: &Choosing, wait: Duration) -> Option<Ended> {
    Some(Ended::Stuck(stuck(
        &choosing.waiting(),
        choosing.steps,
        wait,
    )))
}

/// What a schedule did, as threads' schedules say it: the steps the tasks took and their events,
/// from `log`, the state they left, how it `ended`, and the `first` steps it took.
fn scheduled<S>(
    state: Arc<S>,
    log: RefCell<Log>,
    first: First,
    ended: Option<Ended>,
) -> Scheduled<S> {
    let log = log.into_inner();
    Scheduled {
        calls: log.calls,
        events: log.events,
        state,
        ended,
        first: first.taken,
        kept: first.kept,
        locks: 0,
    }
}

/// Lets the runtime polling this run other tasks, and this one again: a poll that wakes itself
/// and waits, once.
async fn yielded() {
    let mut once = false;
    poll_fn(|cx| {
        if once {
            return Poll::Ready(());
        }
        once = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// `tasks 1 and 2 were still waiting after 10 seconds…`: a play within a runtime that was still
/// waiting after `wait`, the tasks `waiting` not done, the first `steps` the steps' own, or none
/// when it was still taking the first steps.
pub(super) fn stuck(waiting: &[usize], steps: usize, wait: Duration) -> String {
    let who = if waiting.is_empty() {
        "the first steps".to_string()
    } else {
        named(waiting, steps)
    };
    format!(
        "the tasks were still waiting after {}, so they're stuck: {who} waited for a wake that \
         never came, from another task or from outside the tasks, such as a timer, IO, a task \
         started with tokio::spawn or an actor. The play was dropped, which stopped each task at \
         the .await it was waiting on",
        stuck::shown(wait)
    )
}

/// One schedule's play: its steps, the state and the first steps' handles, and the log the tasks
/// share with the executor.
struct Play<'a, S> {
    steps: &'a SharedSteps<S>,
    state: &'a S,
    pool: &'a Pool,
    log: &'a RefCell<Log>,
}

impl<'a, S: 'static> Play<'a, S> {
    /// Takes `run`'s first steps, then plays its tasks, `alone` or within a runtime: how the
    /// schedule ended, if not with every task done.
    async fn ended(
        &self,
        run: &Threaded<S>,
        first: &mut First,
        choosing: &mut Choosing,
        alone: bool,
    ) -> Option<Ended> {
        for (index, drawn) in run.first.iter().enumerate() {
            if let Some(ended) = self.taken(index, drawn, first, alone).await {
                return Some(ended);
            }
        }
        Playing::new(self.tasks(run), alone, self.log, choosing).await
    }

    /// Takes the first step `drawn`, at `index` among the first steps, keeping its handles in the
    /// pool, and notes it in `first` unless it was skipped: how the schedule ended if it failed,
    /// broke an invariant, or, played `alone`, waited for a wake no step gives.
    async fn taken(
        &self,
        index: usize,
        drawn: &Drawn<S>,
        first: &mut First,
        alone: bool,
    ) -> Option<Ended> {
        let mut taking = self.pool.taking_polls();
        let job = self.steps.waiting(drawn, self.pool);
        let step = within(&mut taking, job(self.state));
        let took = if alone {
            on_its_own(step)
        } else {
            Some(Accompanied::new(step).await)
        };
        let kept = taking.kept();
        let number = first.taken.len() + 1;
        let took = match took {
            Some(Took::Skipped) => return None,
            Some(took) => took,
            None => {
                return Some(Ended::Deadlock(format!(
                    "step {number} of the first steps waits for a wake no step will give"
                )));
            }
        };
        first.taken.push(index);
        first.kept.push(kept);
        if let Took::Failed(failure) = took {
            return Some(Ended::FirstFailed { number, failure });
        }
        let invariant = self
            .steps
            .invariants
            .iter()
            .position(|invariant| !(invariant.holds)(self.state))?;
        Some(Ended::FirstBroke { number, invariant })
    }

    /// Each of `run`'s tasks' steps, ready to take, each handle its value as the first steps left
    /// it.
    fn tasks(&self, run: &Threaded<S>) -> Vec<Task<'a>> {
        let (state, log) = (self.state, self.log);
        run.threads
            .iter()
            .enumerate()
            .map(|(index, drawn)| {
                let jobs = drawn
                    .iter()
                    .map(|drawn| self.steps.waiting(drawn, self.pool))
                    .collect();
                task(index, jobs, state, log)
            })
            .collect()
    }
}

/// Task `index`, taking `jobs` on `state` one after another, a point between each two, noting what
/// it does in `log`, where a step's own failure ends the schedule.
fn task<'a, S: 'static>(
    index: usize,
    jobs: Vec<Waiting<S>>,
    state: &'a S,
    log: &'a RefCell<Log>,
) -> Task<'a> {
    Box::pin(async move {
        for (at, job) in jobs.into_iter().enumerate() {
            if at > 0 {
                paused(index, log).await;
            }
            let number = at + 1;
            let start = log.borrow_mut().started(index, number);
            let took = job(state).await;
            log.borrow_mut().took(index, number, start, took);
        }
    })
}

/// A point between two of task `task`'s steps, as threads have one before each step but a
/// thread's first: it waits once, woken at once, so another ready task may go on, which `log`
/// hears is no `.await` of a step's.
async fn paused(task: usize, log: &RefCell<Log>) {
    let mut once = false;
    poll_fn(|cx| {
        if once {
            return Poll::Ready(());
        }
        once = true;
        log.borrow_mut().pauses(task);
        cx.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}
