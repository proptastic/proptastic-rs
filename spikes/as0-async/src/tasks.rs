//! AS3's prototype: tasks interleaved by proptastic's own executor, which picks the ready task
//! that's polled next.
//!
//! Each task is a future, polled only by this executor, one poll at a time; its waker marks it
//! ready. Every poll that returns `Pending` is a point where another ready task may run instead,
//! so a schedule is the task picked at each point where more than one was ready. Nothing here
//! knows tokio: `tokio::sync`'s mutexes, channels and `Notify` wake through the waker they're
//! handed, so they work unchanged, as does any runtime-agnostic primitive.
//!
//! Played `Alone`, every wake comes from the tasks themselves, so a point where none is ready and
//! some haven't finished is a deadlock, or a lost wakeup, found exactly. Played `Within` a
//! runtime, the executor is itself a future on it: a task may wait on the runtime's timers, IO,
//! tasks or actors, so with none ready it waits for the runtime to wake one, and only a timeout
//! can call it stuck.
//!
//! `explore` plays every schedule within a preemption bound, fewest preemptions first, as the
//! library's `threads::explorer` does for threads (CHESS's bounded search); `Schedule::Picks`
//! plays one schedule from drawn choices instead, so the library's shrinker can shrink it.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};
use std::fmt::Write as _;
use std::future::Future;
use std::panic::{self, AssertUnwindSafe};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};

/// A task: any future, `Send` or not.
type Task<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

/// Tasks to play, each with a name for the interleaving.
#[derive(Default)]
pub struct Tasks<'a> {
    names: Vec<String>,
    futures: Vec<Option<Task<'a>>>,
}

/// Where the executor's wakes come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Only from the tasks: none ready means none ever will be.
    Alone,
    /// From a runtime too: none ready means wait for it.
    Within,
}

/// Which task runs at each point where more than one is ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Schedule {
    /// The task's index at each point, then the task that ran last while it's ready, else the
    /// first ready: no preemption past the prefix.
    Prefix(Vec<usize>),
    /// At each point, a drawn pick among the ready tasks, the one that ran last first, so a pick
    /// of 0 never preempts, and past the picks, 0: shrinking a pick toward 0 removes a preemption.
    Picks(Vec<u64>),
}

/// One point where more than one task was ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub ready: Vec<usize>,
    pub chose: usize,
    /// The task that ran before, if any.
    pub last: Option<usize>,
}

impl Point {
    /// Whether choosing `task` here stops a task that could have gone on.
    fn preempts(&self, task: usize) -> bool {
        self.last
            .is_some_and(|last| last != task && self.ready.contains(&last))
    }
}

/// How a play ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    Finished,
    /// No task ready and some not finished, played alone: each waits for a wake no task will
    /// give. Names the tasks waiting.
    Deadlock(Vec<String>),
    Panicked {
        task: String,
        message: String,
    },
}

/// What one play did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Played {
    pub names: Vec<String>,
    pub points: Vec<Point>,
    /// Each poll: the task, and whether it finished.
    pub polls: Vec<(usize, bool)>,
    pub end: End,
    /// Whether a prefix's task wasn't ready where the schedule said: the code under test isn't
    /// deterministic, so the schedule can't be replayed.
    pub diverged: bool,
}

impl<'a> Tasks<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spawn(&mut self, name: &str, task: impl Future<Output = ()> + 'a) {
        self.names.push(name.to_string());
        self.futures.push(Some(Box::pin(task)));
    }

    /// Plays the tasks under `schedule`.
    pub fn play(self, schedule: &Schedule, mode: Mode) -> Playing<'a> {
        let count = self.futures.len();
        let wakes = Arc::new(Wakes {
            inner: Mutex::new(Woken {
                ready: (0..count).collect(),
                outer: None,
            }),
        });
        let wakers = (0..count)
            .map(|task| {
                Waker::from(Arc::new(TaskWaker {
                    task,
                    wakes: Arc::clone(&wakes),
                }))
            })
            .collect();
        Playing {
            futures: self.futures,
            wakers,
            wakes,
            schedule: schedule.clone(),
            mode,
            last: None,
            played: Played::new(self.names),
        }
    }

    /// Plays them alone, here and now: no runtime, every wake from the tasks.
    pub fn play_alone(self, schedule: &Schedule) -> Played {
        crate::engine::now(self.play(schedule, Mode::Alone))
    }
}

struct Wakes {
    inner: Mutex<Woken>,
}

struct Woken {
    ready: BTreeSet<usize>,
    /// The runtime's waker for the executor itself, when it waits within one.
    outer: Option<Waker>,
}

struct TaskWaker {
    task: usize,
    wakes: Arc<Wakes>,
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        let outer = self.wakes.inner.lock().ok().and_then(|mut woken| {
            woken.ready.insert(self.task);
            woken.outer.take()
        });
        if let Some(outer) = outer {
            outer.wake();
        }
    }
}

/// A play in progress: a future, so it can wait within a runtime.
pub struct Playing<'a> {
    futures: Vec<Option<Task<'a>>>,
    wakers: Vec<Waker>,
    wakes: Arc<Wakes>,
    schedule: Schedule,
    mode: Mode,
    last: Option<usize>,
    played: Played,
}

impl Future for Playing<'_> {
    type Output = Played;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Played> {
        let this = &mut *self;
        loop {
            let ready = this.ready(cx);
            if ready.is_empty() {
                return this.none_ready();
            }
            let task = this.pick(&ready);
            if let Some(end) = this.step(task) {
                return Poll::Ready(this.ended(end));
            }
        }
    }
}

impl Playing<'_> {
    /// With no task ready: finished, deadlocked when alone, else waiting for the runtime.
    fn none_ready(&mut self) -> Poll<Played> {
        if self.futures.iter().all(Option::is_none) {
            return Poll::Ready(self.ended(End::Finished));
        }
        if self.mode == Mode::Alone {
            let waiting = self.waiting();
            return Poll::Ready(self.ended(End::Deadlock(waiting)));
        }
        Poll::Pending
    }

    /// The ready tasks, unfinished, taken from the wakes; when none, the runtime's waker is left
    /// there under the same lock, so a wake between the two isn't lost.
    fn ready(&mut self, cx: &Context<'_>) -> Vec<usize> {
        let Ok(mut woken) = self.wakes.inner.lock() else {
            return Vec::new();
        };
        let ready: Vec<usize> = woken
            .ready
            .iter()
            .copied()
            .filter(|&task| self.futures[task].is_some())
            .collect();
        if ready.is_empty() {
            woken.outer = Some(cx.waker().clone());
        }
        ready
    }

    fn pick(&mut self, ready: &[usize]) -> usize {
        if let [only] = ready {
            return *only;
        }
        let at = self.played.points.len();
        let staying = self.last.filter(|last| ready.contains(last));
        let default = staying.unwrap_or(ready[0]);
        let chose = match &self.schedule {
            Schedule::Prefix(prefix) => match prefix.get(at) {
                Some(task) if ready.contains(task) => *task,
                Some(_) => {
                    self.played.diverged = true;
                    default
                }
                None => default,
            },
            Schedule::Picks(picks) => {
                // The task that ran last first, then the others in order.
                let mut order: Vec<usize> = staying.into_iter().collect();
                order.extend(ready.iter().copied().filter(|&t| Some(t) != staying));
                let pick = picks.get(at).copied().unwrap_or(0);
                let index = usize::try_from(pick).unwrap_or(usize::MAX);
                order[index.min(order.len() - 1)]
            }
        };
        self.played.points.push(Point {
            ready: ready.to_vec(),
            chose,
            last: self.last,
        });
        chose
    }

    /// Polls `task` once: how the play ends, if this ends it.
    fn step(&mut self, task: usize) -> Option<End> {
        if let Ok(mut woken) = self.wakes.inner.lock() {
            woken.ready.remove(&task);
        }
        self.last = Some(task);
        let future = self.futures[task].as_mut()?;
        let mut cx = Context::from_waker(&self.wakers[task]);
        let polled = panic::catch_unwind(AssertUnwindSafe(|| future.as_mut().poll(&mut cx)));
        match polled {
            Ok(Poll::Pending) => {
                self.played.polls.push((task, false));
                None
            }
            Ok(Poll::Ready(())) => {
                self.played.polls.push((task, true));
                self.futures[task] = None;
                None
            }
            Err(payload) => Some(End::Panicked {
                task: self.played.names[task].clone(),
                message: payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default(),
            }),
        }
    }

    fn waiting(&self) -> Vec<String> {
        (0..self.futures.len())
            .filter(|&task| self.futures[task].is_some())
            .map(|task| self.played.names[task].clone())
            .collect()
    }

    fn ended(&mut self, end: End) -> Played {
        // Dropped here: a task holding a guard lets it go before the state is checked.
        self.futures.clear();
        let mut played = std::mem::replace(&mut self.played, Played::new(Vec::new()));
        played.end = end;
        played
    }
}

impl Played {
    fn new(names: Vec<String>) -> Self {
        Self {
            names,
            points: Vec::new(),
            polls: Vec::new(),
            end: End::Finished,
            diverged: false,
        }
    }

    /// How many points chose a task other than the one that could have gone on.
    pub fn preemptions(&self) -> usize {
        self.points
            .iter()
            .filter(|point| point.preempts(point.chose))
            .count()
    }

    /// The schedule that replays this play.
    pub fn schedule(&self) -> Schedule {
        Schedule::Prefix(self.points.iter().map(|point| point.chose).collect())
    }

    /// The pin, by the tasks' names at each point: `["a", "b", "a"]`.
    pub fn pin(&self) -> String {
        let names: Vec<String> = self
            .points
            .iter()
            .map(|point| format!("{:?}", self.names[point.chose]))
            .collect();
        format!("[{}]", names.join(", "))
    }

    /// A column per task, a line per poll: what ran, and whether it waited or finished.
    pub fn interleaving(&self) -> String {
        let width = 14;
        let mut text = String::new();
        for name in &self.names {
            let _ = write!(text, "{name:<width$}");
        }
        text.push('\n');
        for (task, finished) in &self.polls {
            for column in 0..self.names.len() {
                let cell = match (column == *task, finished) {
                    (true, true) => "ran, finished",
                    (true, false) => "ran, waits",
                    (false, _) => "",
                };
                let _ = write!(text, "{cell:<width$}");
            }
            text.truncate(text.trim_end().len());
            text.push('\n');
        }
        text
    }
}

/// What a play's check said.
pub struct Verdict {
    pub played: Played,
    /// What the state said was wrong, if anything.
    pub wrong: Option<String>,
}

impl Verdict {
    /// What went wrong: a deadlock, a task's panic, or what the state said.
    pub fn failure(&self) -> Option<String> {
        match &self.played.end {
            End::Finished => self.wrong.clone(),
            End::Deadlock(waiting) => Some(format!(
                "every task left waits for a wake no task will give: {}",
                waiting.join(", ")
            )),
            End::Panicked { task, message } => Some(format!("{task} panicked: {message}")),
        }
    }
}

/// What `explore` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explored {
    pub schedules: usize,
    pub failed: Option<Found>,
    pub diverged: bool,
}

/// A schedule that went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub failure: String,
    pub played: Played,
    /// Which schedule it was, counting from 1.
    pub at: usize,
}

/// Plays every schedule within `bound` preemptions, fewest first, up to `limit`, until one goes
/// wrong. `play` sets up fresh tasks, plays them under the schedule it's given, and says whether
/// the state they left is right.
pub async fn explore(
    bound: usize,
    limit: usize,
    mut play: impl AsyncFnMut(Schedule) -> Verdict,
) -> Explored {
    // (preemptions, order found, prefix): fewest first, then in the order found.
    let mut queue = BinaryHeap::new();
    let mut found = 0_usize;
    queue.push(Reverse((0_usize, found, Vec::<usize>::new())));
    let mut explored = Explored {
        schedules: 0,
        failed: None,
        diverged: false,
    };
    while let Some(Reverse((_, _, prefix))) = queue.pop() {
        if explored.schedules == limit {
            break;
        }
        explored.schedules += 1;
        let verdict = play(Schedule::Prefix(prefix.clone())).await;
        explored.diverged |= verdict.played.diverged;
        if let Some(failure) = verdict.failure() {
            explored.failed = Some(Found {
                failure,
                played: verdict.played,
                at: explored.schedules,
            });
            return explored;
        }
        for (preemptions, next) in alternatives(&verdict.played.points, prefix.len(), bound) {
            found += 1;
            queue.push(Reverse((preemptions, found, next)));
        }
    }
    explored
}

/// Each schedule that differs from `points` first at a point past `from`, within `bound`
/// preemptions: its prefix, and how many preemptions it makes.
fn alternatives(points: &[Point], from: usize, bound: usize) -> Vec<(usize, Vec<usize>)> {
    let mut found = Vec::new();
    for at in from..points.len() {
        let before = points[..at]
            .iter()
            .filter(|point| point.preempts(point.chose))
            .count();
        let others = points[at].ready.iter().filter(|&&t| t != points[at].chose);
        for &other in others {
            let preemptions = before + usize::from(points[at].preempts(other));
            let mut next: Vec<usize> = points[..at].iter().map(|p| p.chose).collect();
            next.push(other);
            found.push((preemptions, next));
        }
    }
    found.retain(|(preemptions, _)| *preemptions <= bound);
    found
}

/// `explore`, alone and here and now, for tasks that need no runtime.
pub fn explore_alone(
    bound: usize,
    limit: usize,
    mut play: impl FnMut(Schedule) -> Verdict,
) -> Explored {
    crate::engine::now(explore(bound, limit, async |schedule| play(schedule)))
}
