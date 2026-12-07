//! One schedule of steps on tasks (R38): the first steps one at a time, then each task's steps on
//! the state they share, played by the [`executor`](super::executor) as the schedule picks, and
//! what it did, as threads' schedules say it, so threads' judge judges it.

use std::cell::RefCell;
use std::future::poll_fn;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use super::super::Threaded;
use super::super::schedule::{Ended, Scheduled};
use super::super::script::Waiting;
use super::super::script::{SharedSteps, Took};
use super::executor::{Choosing, Log, Playing, Task, named};
use super::hooks::Accompanied;
use super::{Mode, on_its_own};
use crate::checker::within;
use crate::handles::{Kept, Pool};
use crate::stuck;

/// The first steps a schedule took, by their place among the first steps drawn, and the handles
/// each kept.
#[derive(Default)]
struct First {
    taken: Vec<usize>,
    kept: Vec<Vec<Kept>>,
}

/// Plays `run` on the schedule `choosing` picks, as `mode` says: what it did, and the picks, for
/// the next schedule. Within a runtime, it first lets the runtime run, so each schedule starts
/// alike, as a runtime that counts what a task does between two of its polls, as tokio's budget
/// does, would make a point of its own once the count runs out.
pub(super) async fn played<S: 'static>(
    steps: &SharedSteps<S>,
    run: &Threaded<S>,
    mut choosing: Choosing,
    mode: Mode,
) -> (Scheduled<S>, Choosing) {
    match mode {
        Mode::Alone => super::alone::scheduled(),
        Mode::Within(_) => yielded().await,
    }
    let state = Arc::new((steps.start)());
    let pool = Pool::default();
    let log = RefCell::new(Log::default());
    let mut first = First::default();
    let play = Play {
        steps,
        run,
        state: &state,
        pool: &pool,
        log: &log,
    };
    let ended = match mode {
        Mode::Alone => play.ended(&mut first, &mut choosing, true).await,
        Mode::Within(wait) => {
            let playing = play.ended(&mut first, &mut choosing, false);
            match crate::checker::deadline::unless_stuck(wait, playing).await {
                Some(ended) => ended,
                None => Some(Ended::Stuck(stuck(
                    &choosing.waiting(),
                    choosing.steps,
                    wait,
                ))),
            }
        }
    };
    let log = log.into_inner();
    let scheduled = Scheduled {
        calls: log.calls,
        events: log.events,
        state,
        ended,
        first: first.taken,
        kept: first.kept,
        locks: 0,
    };
    (scheduled, choosing)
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

/// One schedule's play: its steps and run, the state and the first steps' handles, and the log
/// the tasks share with the executor.
struct Play<'a, S> {
    steps: &'a SharedSteps<S>,
    run: &'a Threaded<S>,
    state: &'a S,
    pool: &'a Pool,
    log: &'a RefCell<Log>,
}

impl<'a, S: 'static> Play<'a, S> {
    /// Takes the first steps, then plays the tasks, `alone` or within a runtime: how the schedule
    /// ended, if not with every task done.
    async fn ended(
        &self,
        first: &mut First,
        choosing: &mut Choosing,
        alone: bool,
    ) -> Option<Ended> {
        if let Some(ended) = self.taken_first(first, alone).await {
            return Some(ended);
        }
        let tasks = self.tasks();
        Playing::new(tasks, alone, self.log, choosing).await
    }

    /// The first steps, one at a time, keeping their handles in the pool, each invariant checked
    /// after each taken: how the schedule ended if one failed, broke an invariant, or, played
    /// alone, waited for a wake no step gives.
    async fn taken_first(&self, first: &mut First, alone: bool) -> Option<Ended> {
        for (index, drawn) in self.run.first.iter().enumerate() {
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
                Some(Took::Skipped) => continue,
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
            let broken = self
                .steps
                .invariants
                .iter()
                .position(|invariant| !(invariant.holds)(self.state));
            if let Some(invariant) = broken {
                return Some(Ended::FirstBroke { number, invariant });
            }
        }
        None
    }

    /// Each task's steps, ready to take, each handle its value as the first steps left it.
    fn tasks(&self) -> Vec<Task<'a>> {
        let (state, log) = (self.state, self.log);
        self.run
            .threads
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
