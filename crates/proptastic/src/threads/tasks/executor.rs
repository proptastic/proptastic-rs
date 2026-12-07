//! proptastic's own executor for steps on tasks (R38): [`Playing`] polls each task itself, one
//! poll at a time, and at each point asks the schedule's [`Choosing`] which ready task goes on. A
//! task's waker marks it ready, and wakes the executor when it waits for one within a runtime.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Wake, Waker};

use super::super::explorer::Explorer;
use super::super::interleaving::Event;
use super::super::schedule::{Call, Ended};
use super::super::script::Took;
use super::alone::{self, Spins};

/// A task: its steps, one after another, as a future that borrows the state.
pub(super) type Task<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

/// What a preempted task's column says, where it was ready to go on.
const PAUSED: &str = "paused at an .await";

/// What a task's column says where its poll left it waiting for a wake.
const WAITS: &str = "waits";

/// What the tasks and the executor share as a schedule plays: its events, the steps the tasks
/// took, the schedule's clock, how it ended if a step failed, and which task paused between two
/// of its steps, where the point is no `.await` of the step's.
#[derive(Debug, Default)]
pub(super) struct Log {
    pub events: Vec<Event>,
    pub calls: Vec<Call>,
    clock: u32,
    failed: Option<Ended>,
    between: Option<usize>,
}

impl Log {
    /// Task `task` starts its `number`th step: when, on the schedule's clock.
    pub(super) fn started(&mut self, task: usize, number: usize) -> u32 {
        self.events.push(Event::Started {
            thread: task,
            number,
        });
        self.tick()
    }

    /// Task `task`'s `number`th step, started at `start`, went as `took`: its own failure ends
    /// the schedule, at the executor's next turn.
    pub(super) fn took(&mut self, task: usize, number: usize, start: u32, took: Took) {
        if let Took::Failed(failure) = took {
            self.failed = Some(Ended::Failed {
                thread: task,
                number,
                failure,
            });
            return;
        }
        if let Some(text) = took.shown() {
            self.events.push(Event::Ended { thread: task, text });
        }
        let end = self.tick();
        self.calls.push(Call {
            thread: task,
            number,
            start,
            end,
            took,
        });
    }

    /// Task `task` pauses between two of its steps.
    pub(super) fn pauses(&mut self, task: usize) {
        self.between = Some(task);
    }

    /// The clock's time now, which then moves on.
    fn tick(&mut self) -> u32 {
        let now = self.clock;
        self.clock += 1;
        now
    }

    fn detail(&mut self, task: usize, text: &str) {
        self.events.push(Event::Detail {
            thread: task,
            text: text.to_string(),
        });
    }
}

/// The picks of one schedule: the explorer's, the tasks ready at each point of the schedule before,
/// which this one replays up to `replayed`, and of this one, the task polled last, and which are
/// done.
#[derive(Debug)]
pub(super) struct Choosing {
    explorer: Explorer,
    before: Vec<Vec<usize>>,
    replayed: usize,
    now: Vec<Vec<usize>>,
    last: Option<usize>,
    /// Which tasks are done, one for each once they start.
    pub done: Vec<bool>,
}

impl Choosing {
    /// The schedule `explorer` has begun, after one whose points had the tasks `before` ready.
    pub(super) fn new(explorer: Explorer, before: Vec<Vec<usize>>) -> Self {
        Self {
            replayed: explorer.depth(),
            explorer,
            before,
            now: Vec::new(),
            last: None,
            done: Vec::new(),
        }
    }

    /// The explorer, for the next schedule, and the tasks ready at each of this one's points.
    pub(super) fn next(self) -> (Explorer, Vec<Vec<usize>>) {
        (self.explorer, self.now)
    }

    /// The tasks not done.
    pub(super) fn waiting(&self) -> Vec<usize> {
        (0..self.done.len())
            .filter(|&task| !self.done[task])
            .collect()
    }

    /// Which of the tasks `ready`, in order, goes on: the explorer's pick, the task polled last
    /// first when it's ready, so a pick of another preempts it, which `log` notes unless it paused
    /// between two steps. Refused where the schedule replays a point that had other tasks ready.
    fn chosen(&mut self, ready: &[usize], log: &RefCell<Log>) -> Result<usize, String> {
        let at = self.now.len();
        if at < self.replayed {
            if let Some(unlike) = diverged(&self.before[at], ready) {
                return Err(unlike);
            }
        }
        self.now.push(ready.to_vec());
        let from = self.last.filter(|last| ready.contains(last));
        let others = ready.iter().copied().filter(|&task| Some(task) != from);
        let options: Vec<usize> = from.into_iter().chain(others).collect();
        // The options are those of the point replayed, as the ready tasks were.
        let pick = self
            .explorer
            .pick(options.len(), from.is_some())
            .unwrap_or_default();
        let next = options[pick];
        let mut log = log.borrow_mut();
        let between = log.between.take();
        if let Some(from) = from.filter(|&from| from != next && between != Some(from)) {
            log.detail(from, PAUSED);
        }
        Ok(next)
    }
}

/// Why a schedule can't be replayed, where a point it replays had the tasks `before` ready, and
/// has `now`: none when they're the same.
pub(super) fn diverged(before: &[usize], now: &[usize]) -> Option<String> {
    let gone = before
        .iter()
        .find(|task| !now.contains(task))
        .map(|task| (task, "was ready there the first time, and isn't now"));
    let came = now
        .iter()
        .find(|task| !before.contains(task))
        .map(|task| (task, "is ready there now, and wasn't the first time"));
    let (task, how) = gone.or(came)?;
    Some(format!(
        "a schedule of the tasks couldn't be replayed: task {} {how}. A task waits on something \
         outside the tasks, whose wakes come in their own order, such as a timer, IO, a task \
         started with tokio::spawn or an actor; or a step decides by something besides its state \
         and arguments, such as the time or a count kept outside the state",
        task + 1
    ))
}

/// `every task left waits for a wake no task will give: task 1, task 2`: a deadlock of the tasks
/// `waiting`, played alone.
pub(super) fn deadlock(waiting: &[usize]) -> String {
    format!(
        "every task left waits for a wake no task will give: {}",
        named(waiting)
    )
}

/// `task 1 woke itself and waited 10,000 times in a row…`: task `task`, played alone, spinning.
pub(super) fn spins(task: usize) -> String {
    format!(
        "task {} woke itself and waited {} times in a row, starting and ending no step: it spins, \
         waiting for what no poll of its own changes, as a task whose budget ran out does inside a \
         runtime",
        task + 1,
        crate::run::grouped(alone::MOST_SPINS as u64)
    )
}

/// `task 1, task 2`.
pub(super) fn named(tasks: &[usize]) -> String {
    let names: Vec<String> = tasks
        .iter()
        .map(|task| format!("task {}", task + 1))
        .collect();
    names.join(", ")
}

/// The tasks woken since they were last polled, and the waker of the executor itself while it
/// waits for one within a runtime.
#[derive(Default)]
struct Woken {
    ready: BTreeSet<usize>,
    outer: Option<Waker>,
}

/// The wakes, shared with every task's waker, which may be called from any thread.
#[derive(Default)]
struct Wakes(Mutex<Woken>);

impl Wakes {
    /// The wakes, locked. Nothing panics holding them, so none is ever poisoned; if one were, the
    /// wakes in it are still whole.
    fn locked(&self) -> MutexGuard<'_, Woken> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One task's waker: it marks the task ready, and wakes the executor if it waits.
struct TaskWaker {
    task: usize,
    wakes: Arc<Wakes>,
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        let outer = {
            let mut woken = self.wakes.locked();
            woken.ready.insert(self.task);
            woken.outer.take()
        };
        if let Some(outer) = outer {
            outer.wake();
        }
    }
}

/// A schedule of tasks being played: a future, so it can wait within a runtime. It ends with how
/// the schedule ended, if not with every task done; dropped, it drops the tasks, so a task holding
/// a guard lets it go.
pub(super) struct Playing<'a, 'c> {
    tasks: Vec<Option<Task<'a>>>,
    wakers: Vec<Waker>,
    wakes: Arc<Wakes>,
    alone: bool,
    log: &'a RefCell<Log>,
    choosing: &'c mut Choosing,
    spins: Spins,
}

impl<'a, 'c> Playing<'a, 'c> {
    /// `tasks`, every one ready, played as `choosing` picks, `alone` or within a runtime, noting
    /// what they do in `log`.
    pub(super) fn new(
        tasks: Vec<Task<'a>>,
        alone: bool,
        log: &'a RefCell<Log>,
        choosing: &'c mut Choosing,
    ) -> Self {
        let wakes = Arc::new(Wakes::default());
        wakes.locked().ready = (0..tasks.len()).collect();
        let wakers = (0..tasks.len())
            .map(|task| {
                let wakes = Arc::clone(&wakes);
                Waker::from(Arc::new(TaskWaker { task, wakes }))
            })
            .collect();
        choosing.done = vec![false; tasks.len()];
        Self {
            tasks: tasks.into_iter().map(Some).collect(),
            wakers,
            wakes,
            alone,
            log,
            choosing,
            spins: Spins::default(),
        }
    }

    /// The ready tasks not done, taken from the wakes, the runtime's waker left there under the
    /// same lock, so a wake after it, while the executor waits, isn't lost.
    fn ready(&self, cx: &Context<'_>) -> Vec<usize> {
        let mut woken = self.wakes.locked();
        woken.outer = Some(cx.waker().clone());
        woken
            .ready
            .iter()
            .copied()
            .filter(|&task| self.tasks[task].is_some())
            .collect()
    }

    /// Polls `task` once: done, or waiting, which its column says when nothing has woken it.
    fn polled(&mut self, task: usize) {
        self.wakes.locked().ready.remove(&task);
        self.choosing.last = Some(task);
        let Some(future) = self.tasks[task].as_mut() else {
            return;
        };
        let mut cx = Context::from_waker(&self.wakers[task]);
        if future.as_mut().poll(&mut cx).is_ready() {
            self.tasks[task] = None;
            self.choosing.done[task] = true;
        } else if !self.wakes.locked().ready.contains(&task) {
            self.log.borrow_mut().detail(task, WAITS);
        } else if self.alone {
            self.spun(task);
        }
    }

    /// Task `task` woke itself and waited, played alone: when it has done so too many times in a
    /// row, it spins, and the schedule ends there.
    fn spun(&mut self, task: usize) {
        let mut log = self.log.borrow_mut();
        if self.spins.spun(task, log.clock) {
            alone::saw_late();
            log.failed = Some(Ended::Stuck(spins(task)));
        }
    }

    /// Where no task is ready: every task done; waiting, within a runtime, for its wakes; or, played
    /// alone, a deadlock, unless a second look finds a task went on, and the play goes on (none).
    fn none_ready(&mut self) -> Option<Poll<Option<Ended>>> {
        let waiting = self.choosing.waiting();
        if waiting.is_empty() {
            return Some(Poll::Ready(None));
        }
        if !self.alone {
            return Some(Poll::Pending);
        }
        if self.looked_again(&waiting) {
            return None;
        }
        Some(Poll::Ready(Some(Ended::Deadlock(deadlock(&waiting)))))
    }

    /// Polls each of the tasks `waiting` once more, played alone where none is ready: whether one
    /// went on, done or woken, as one whose wake a runtime deferred does, which [`alone`] hears.
    fn looked_again(&mut self, waiting: &[usize]) -> bool {
        let mut done = false;
        for &task in waiting {
            let Some(future) = self.tasks[task].as_mut() else {
                continue;
            };
            let mut cx = Context::from_waker(&self.wakers[task]);
            if future.as_mut().poll(&mut cx).is_ready() {
                self.tasks[task] = None;
                self.choosing.done[task] = true;
                done = true;
            }
        }
        let went_on = done || !self.wakes.locked().ready.is_empty();
        if went_on {
            alone::saw_late();
        } else {
            alone::saw_unwoken();
        }
        went_on
    }
}

impl Future for Playing<'_, '_> {
    type Output = Option<Ended>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Ended>> {
        let this = &mut *self;
        loop {
            if let Some(failed) = this.log.borrow_mut().failed.take() {
                return Poll::Ready(Some(failed));
            }
            let ready = this.ready(cx);
            if ready.is_empty() {
                match this.none_ready() {
                    Some(ended) => return ended,
                    None => continue,
                }
            }
            match this.choosing.chosen(&ready, this.log) {
                Ok(task) => this.polled(task),
                Err(unlike) => return Poll::Ready(Some(Ended::Error(unlike))),
            }
        }
    }
}
