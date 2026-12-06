//! One schedule of steps on threads (decision 39): the first steps on the test's own thread, then
//! each thread's steps on a state they share, only one running at a time, the others waiting at a
//! point proptastic sees. The points are before each step after a thread's first, and before each
//! [`lock`](crate::lock) is taken. At each, the [`Explorer`] says which thread goes on, so the same
//! picks are the same run, every time.
//!
//! The threads are real ones, kept from one schedule to the next ([`pool`](super::pool)), and pass
//! a baton: each waits on one condition until the schedule says it's its turn. A thread asking for
//! a lock another holds waits, and another runs. When none can run and some haven't finished,
//! they're deadlocked. A thread that doesn't come back to a point in 10 seconds is blocked in
//! something proptastic doesn't schedule, or never ends; it can't be stopped from outside, so it's
//! left running, holding the state, and said so.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::panic;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use super::Threaded;
use super::explorer::Explorer;
use super::interleaving::Event;
use super::pool;
use super::script::{Job, SharedSteps, Took};
use crate::attempt::{Failure, caught};

/// How long a running thread may go without reaching a point.
pub(crate) const STUCK: Duration = Duration::from_secs(10);

thread_local! {
    /// The schedule and thread this thread takes steps for, while it does.
    static CURRENT: RefCell<Option<Worker>> = const { RefCell::new(None) };
    /// How long a thread may go without reaching a point: [`STUCK`], or shorter in proptastic's own
    /// tests of a stuck thread, set on the thread that runs the schedules.
    static STUCK_AFTER: Cell<Duration> = const { Cell::new(STUCK) };
}

/// What a thread taking steps unwinds with when its schedule has ended another way: a deadlock, a
/// failure on another thread, a thread stuck elsewhere.
struct Abandoned;

/// One step as a thread took it: which thread, which of its steps, from 1, when it started and
/// returned on the schedule's clock, and how it went.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Call {
    pub thread: usize,
    pub number: usize,
    pub start: u32,
    pub end: u32,
    pub took: Took,
}

/// How a schedule ended before every thread was done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ended {
    /// No thread could go on: what each waits for.
    Deadlock(String),
    /// A thread didn't come back to a point.
    Stuck(String),
    /// proptastic's own: the steps ran differently on the same schedule.
    Error(String),
    /// A thread's step failed: which thread, which of its steps, and how.
    Failed {
        thread: usize,
        number: usize,
        failure: Failure,
    },
    /// The first step taken `number`th failed.
    FirstFailed { number: usize, failure: Failure },
    /// An invariant broke after the `number`th first step taken.
    FirstBroke { number: usize, invariant: usize },
}

/// What a schedule did: the steps the threads took, its events, the state they left, how it ended
/// if not with every thread done, the first steps it took, and how many locks it named.
pub(crate) struct Scheduled<S> {
    pub calls: Vec<Call>,
    pub events: Vec<Event>,
    pub state: Arc<S>,
    pub ended: Option<Ended>,
    pub first: Vec<usize>,
    pub locks: usize,
}

/// Where each thread is: waiting for a lock, done, or running or able to.
#[derive(Debug, Default)]
struct Waits {
    lock: Option<u64>,
    done: bool,
}

/// The schedule's state, which only the thread holding its mutex reads or changes.
struct Control {
    running: Option<usize>,
    waits: Vec<Waits>,
    /// Which thread holds each lock: none holds one twice, as `lock` isn't reentrant.
    holdings: HashMap<u64, usize>,
    names: HashMap<u64, String>,
    /// The locks in the order the schedule met them.
    met: Vec<u64>,
    events: Vec<Event>,
    calls: Vec<Call>,
    /// When each step started and returned, in the order things happened.
    clock: u32,
    /// Every pick made, so a thread that reaches no point for long is seen to be stuck.
    moves: u64,
    paused_at: String,
    over: bool,
    ended: Option<Ended>,
    explorer: Explorer,
}

/// A schedule as its threads share it: its state, and the condition each waits on for its turn.
struct Shared {
    control: Mutex<Control>,
    turn: Condvar,
}

/// A thread taking one schedule's steps: the schedule, and which thread it is, from 0.
#[derive(Clone)]
pub(crate) struct Worker {
    shared: Arc<Shared>,
    thread: usize,
}

/// The worker the calling thread is, while it takes steps on a schedule.
pub(crate) fn current() -> Option<Worker> {
    CURRENT.with(|current| current.borrow().clone())
}

/// Runs `run` on the schedule `explorer` picks: the first steps on this thread, then the threads'.
/// Gives what it did, and the explorer back for the next schedule.
pub(crate) fn scheduled<S: Send + Sync + 'static>(
    steps: &SharedSteps<S>,
    run: &Threaded<S>,
    explorer: Explorer,
) -> (Scheduled<S>, Explorer) {
    let state = Arc::new((steps.start)());
    let (first, ended) = taken_first(steps, run, &state);
    if ended.is_some() {
        let scheduled = Scheduled {
            calls: Vec::new(),
            events: Vec::new(),
            state,
            ended,
            first,
            locks: 0,
        };
        return (scheduled, explorer);
    }
    let shared = Arc::new(Shared::new(run.threads.len(), explorer));
    let hands = pool::hands(run.threads.len());
    let wait = STUCK_AFTER.with(Cell::get);
    let mut control = shared.lock();
    for (thread, (hand, drawn)) in hands.iter().zip(&run.threads).enumerate() {
        let jobs = drawn.iter().map(|drawn| steps.job(drawn)).collect();
        let worker = Worker {
            shared: Arc::clone(&shared),
            thread,
        };
        hand.give(worker.job(jobs, Arc::clone(&state)));
    }
    control = shared.decide(control, None, None);
    control = shared.awaited(control, wait);
    let stuck = matches!(control.ended, Some(Ended::Stuck(_))).then_some(control.running);
    // Taken while the schedule is held, so a stuck thread that comes back later changes nothing.
    let result = control.result(state, first);
    drop(control);
    pool::kept(hands, stuck.flatten(), wait);
    result
}

/// The first steps, one at a time on this thread with no point between, each invariant checked
/// after each taken: the steps taken, and how the schedule ended if one failed or broke an
/// invariant.
fn taken_first<S: 'static>(
    steps: &SharedSteps<S>,
    run: &Threaded<S>,
    state: &S,
) -> (Vec<usize>, Option<Ended>) {
    let mut taken = Vec::new();
    for (index, drawn) in run.first.iter().enumerate() {
        match steps.job(drawn)(state) {
            Took::Skipped => continue,
            Took::Failed(failure) => {
                taken.push(index);
                let number = taken.len();
                return (taken, Some(Ended::FirstFailed { number, failure }));
            }
            Took::Done | Took::Answer(_) | Took::Threw(_) => taken.push(index),
        }
        let broken = steps
            .invariants
            .iter()
            .position(|invariant| !(invariant.holds)(state));
        if let Some(invariant) = broken {
            let number = taken.len();
            return (taken, Some(Ended::FirstBroke { number, invariant }));
        }
    }
    (taken, None)
}

impl Shared {
    fn new(threads: usize, explorer: Explorer) -> Self {
        let control = Control {
            running: None,
            waits: (0..threads).map(|_| Waits::default()).collect(),
            holdings: HashMap::new(),
            names: HashMap::new(),
            met: Vec::new(),
            events: Vec::new(),
            calls: Vec::new(),
            clock: 0,
            moves: 0,
            paused_at: String::new(),
            over: false,
            ended: None,
            explorer,
        };
        Self {
            control: Mutex::new(control),
            turn: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Control> {
        self.control
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Picks the thread to go on, `from` the running one when it could go on too, then, on a
    /// thread taking steps (`me`), waits for its turn, which a thread that's done waits for until
    /// the schedule is over. No thread able to go on, some not done, is a deadlock.
    fn decide<'a>(
        &self,
        mut control: MutexGuard<'a, Control>,
        me: Option<usize>,
        from: Option<usize>,
    ) -> MutexGuard<'a, Control> {
        control.moves += 1;
        let options = control.options(from);
        if options.is_empty() {
            let deadlock = (!control.all_done()).then(|| Ended::Deadlock(control.deadlock()));
            control.end(deadlock);
        } else {
            match control.explorer.pick(options.len(), from.is_some()) {
                Ok(pick) => control.run(options[pick], from),
                Err(differently) => control.end(Some(Ended::Error(differently.to_string()))),
            }
        }
        self.turn.notify_all();
        match me {
            Some(me) => self.turned(control, me),
            None => control,
        }
    }

    /// Waits until it's `me`'s turn, unwinding if the schedule ends first.
    fn turned<'a>(
        &self,
        mut control: MutexGuard<'a, Control>,
        me: usize,
    ) -> MutexGuard<'a, Control> {
        while control.running != Some(me) && !control.over {
            control = self
                .turn
                .wait(control)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        if control.over {
            abandon(control);
        }
        control
    }

    /// Waits for the schedule to end, in tenths of `wait`: ten in a row with no thread reaching a
    /// point is a thread stuck. Counted, not timed by the clock, which nothing that draws may read.
    fn awaited<'a>(
        &self,
        mut control: MutexGuard<'a, Control>,
        wait: Duration,
    ) -> MutexGuard<'a, Control> {
        let mut seen = control.moves;
        let mut left = 10;
        while !control.over {
            control = self
                .turn
                .wait_timeout(control, wait / 10)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
            left = if control.moves == seen { left - 1 } else { 10 };
            seen = control.moves;
            if left == 0 {
                let stuck = stuck(control.running.unwrap_or_default(), wait);
                control.end(Some(Ended::Stuck(stuck)));
                self.turn.notify_all();
            }
        }
        control
    }
}

impl Control {
    /// What the schedule did, and its explorer, taken out of it.
    fn result<S>(&mut self, state: Arc<S>, first: Vec<usize>) -> (Scheduled<S>, Explorer) {
        let scheduled = Scheduled {
            calls: std::mem::take(&mut self.calls),
            events: std::mem::take(&mut self.events),
            state,
            ended: self.ended.take(),
            first,
            locks: self.met.len(),
        };
        (scheduled, std::mem::take(&mut self.explorer))
    }

    /// The threads that could go on: `from` first, when it's running and could.
    fn options(&self, from: Option<usize>) -> Vec<usize> {
        let others = (0..self.waits.len()).filter(|&thread| {
            Some(thread) != from && !self.waits[thread].done && self.waits[thread].lock.is_none()
        });
        from.into_iter().chain(others).collect()
    }

    /// `next` goes on, saying where `from`, the thread that was running, paused, if it could have
    /// gone on.
    fn run(&mut self, next: usize, from: Option<usize>) {
        self.running = Some(next);
        let paused_at = std::mem::take(&mut self.paused_at);
        if let Some(from) = from.filter(|&from| from != next && !paused_at.is_empty()) {
            self.events.push(Event::Detail {
                thread: from,
                text: format!("paused before it {paused_at}"),
            });
        }
    }

    /// The clock's time now, which then moves on.
    fn tick(&mut self) -> u32 {
        let now = self.clock;
        self.clock += 1;
        now
    }

    fn all_done(&self) -> bool {
        self.waits.iter().all(|wait| wait.done)
    }

    /// The schedule is over, `why` if not every thread finished.
    fn end(&mut self, why: Option<Ended>) {
        if !self.over {
            self.ended = why;
            self.over = true;
        }
    }

    /// `deadlock: thread 1 holds "London", waits for "NewYork"; thread 2 holds "NewYork", waits
    /// for "London"`.
    fn deadlock(&self) -> String {
        let stuck: Vec<String> = self
            .waits
            .iter()
            .enumerate()
            .filter_map(|(thread, wait)| {
                let lock = wait.lock?;
                Some(format!(
                    "thread {} holds {}, waits for {}",
                    thread + 1,
                    self.held(thread),
                    self.name(lock)
                ))
            })
            .collect();
        format!("deadlock: {}", stuck.join("; "))
    }

    /// The locks `thread` holds, in the order the schedule met them: `"London" and "Paris"`, or
    /// `nothing`.
    fn held(&self, thread: usize) -> String {
        let held: Vec<&str> = self
            .met
            .iter()
            .filter(|key| self.holdings.get(key) == Some(&thread))
            .map(|key| self.name(*key))
            .collect();
        if held.is_empty() {
            "nothing".to_string()
        } else {
            held.join(" and ")
        }
    }

    fn name(&self, key: u64) -> &str {
        self.names.get(&key).map_or("a lock", String::as_str)
    }

    /// The lock `key`, shown as `shown`, met by this schedule.
    fn named(&mut self, key: u64, shown: &str) {
        if !self.names.contains_key(&key) {
            self.met.push(key);
            self.names.insert(key, shown.to_string());
        }
    }
}

impl Worker {
    /// The job that takes this thread's `jobs` on `state`, its panics kept quiet, as on any try's
    /// thread (RS1: a thread doesn't inherit the flag).
    fn job<S: Send + Sync + 'static>(self, jobs: Vec<Job<S>>, state: Arc<S>) -> pool::Job {
        Box::new(move || {
            // Kept until the thread's next job: off a schedule, it runs nothing else.
            CURRENT.with(|current| current.replace(Some(self.clone())));
            // Abandoned, or a failure the schedule has heard of already.
            let _ = caught(|| self.take_all(jobs, &state));
        })
    }

    /// Its steps, in order, a point before each but the first; then it's done, and waits for the
    /// schedule to be over.
    fn take_all<S>(&self, jobs: Vec<Job<S>>, state: &S) {
        let control = self.shared.lock();
        drop(self.shared.turned(control, self.thread));
        for (index, job) in jobs.into_iter().enumerate() {
            if index > 0 {
                self.point("");
            }
            self.take(index + 1, job, state);
        }
        let mut control = self.shared.lock();
        control.waits[self.thread].done = true;
        drop(self.shared.decide(control, Some(self.thread), None));
    }

    /// Its `number`th step, timed on the schedule's clock; a failure ends the schedule.
    fn take<S>(&self, number: usize, job: Job<S>, state: &S) {
        let start = {
            let mut control = self.shared.lock();
            control.events.push(Event::Started {
                thread: self.thread,
                number,
            });
            control.tick()
        };
        let took = job(state);
        let mut control = self.shared.lock();
        if let Took::Failed(failure) = took {
            control.end(Some(Ended::Failed {
                thread: self.thread,
                number,
                failure,
            }));
            self.shared.turn.notify_all();
            abandon(control);
        }
        if let Some(text) = took.shown() {
            control.events.push(Event::Ended {
                thread: self.thread,
                text,
            });
        }
        let end = control.tick();
        control.calls.push(Call {
            thread: self.thread,
            number,
            start,
            end,
            took,
        });
    }

    /// A point before `at`, which a preemption here names: the schedule says which thread goes on,
    /// perhaps this one.
    pub(crate) fn point(&self, at: &str) {
        let mut control = self.shared.lock();
        control.paused_at = at.to_string();
        drop(
            self.shared
                .decide(control, Some(self.thread), Some(self.thread)),
        );
    }

    /// Takes the lock `key`, shown as `shown`, waiting while any thread holds it, this one too, as
    /// a lock isn't reentrant: a point first, where another thread may go on.
    pub(crate) fn acquire(&self, key: u64, shown: &str) {
        self.point(&format!("takes {shown}"));
        let mut control = self.shared.lock();
        control.named(key, shown);
        while control.holdings.contains_key(&key) {
            control.events.push(Event::Detail {
                thread: self.thread,
                text: format!("waits for {shown}"),
            });
            control.waits[self.thread].lock = Some(key);
            control = self.shared.decide(control, Some(self.thread), None);
        }
        control.holdings.insert(key, self.thread);
        control.events.push(Event::Held {
            thread: self.thread,
            verb: "locks",
            lock: shown.to_string(),
        });
    }

    /// Lets the lock `key` go: a thread waiting for it can go on again. A thread unwinding from a
    /// schedule that's over lets go of nothing.
    pub(crate) fn release(&self, key: u64, shown: &str) {
        let mut control = self.shared.lock();
        if control.over {
            return;
        }
        control.holdings.remove(&key);
        for wait in &mut control.waits {
            if wait.lock == Some(key) {
                wait.lock = None;
            }
        }
        control.events.push(Event::Held {
            thread: self.thread,
            verb: "unlocks",
            lock: shown.to_string(),
        });
    }
}

/// Ends this thread's part in a schedule that's over, letting the schedule go as it unwinds.
fn abandon(_control: MutexGuard<'_, Control>) -> ! {
    panic::panic_any(Abandoned)
}

/// The thread at `thread`, which didn't come back to a point in `wait`, said so.
fn stuck(thread: usize, wait: Duration) -> String {
    format!(
        "thread {} didn't come back to proptastic in {}: it's waiting on something proptastic \
         doesn't schedule (a lock not from lock(…), a sleep, another thread), or it never ends. \
         Take its locks from lock(…). It's left running, holding the state, as a thread can't be \
         stopped from outside",
        thread + 1,
        shown(wait)
    )
}

/// `10 seconds`, or `300 ms` short of a whole second.
fn shown(wait: Duration) -> String {
    let millis = wait.as_millis();
    if millis % 1_000 == 0 {
        format!("{} seconds", millis / 1_000)
    } else {
        format!("{millis} ms")
    }
}

/// Runs `run` with a thread counted stuck after `wait`, as proptastic's own tests of one do.
#[cfg(test)]
pub(crate) fn stuck_after<T>(wait: Duration, run: impl FnOnce() -> T) -> T {
    let before = STUCK_AFTER.with(|stuck| stuck.replace(wait));
    let result = run();
    STUCK_AFTER.with(|stuck| stuck.set(before));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thread 0 of a schedule of `threads` threads, its turn now.
    fn worker(threads: usize) -> Worker {
        let shared = Arc::new(Shared::new(threads, Explorer::new(0)));
        shared.lock().running = Some(0);
        Worker { shared, thread: 0 }
    }

    #[test]
    fn a_step_s_own_failure_ends_the_schedule_and_its_thread() {
        let worker = worker(1);
        let job: Job<()> = Box::new(|_| Took::Failed(Failure::said("too much")));
        assert!(caught(|| worker.take(1, job, &())).is_err());
        let control = worker.shared.lock();
        let failed = Ended::Failed {
            thread: 0,
            number: 1,
            failure: Failure::said("too much"),
        };
        assert_eq!(control.ended, Some(failed));
        assert_eq!(
            control.events,
            [Event::Started {
                thread: 0,
                number: 1
            }]
        );
        assert!(control.calls.is_empty());
    }

    #[test]
    fn a_thread_unwinding_from_a_schedule_that_s_over_lets_go_of_nothing() {
        let worker = worker(2);
        {
            let mut control = worker.shared.lock();
            control.holdings.insert(7, 0);
            control.waits[1].lock = Some(7);
            control.over = true;
        }
        worker.release(7, "\"a\"");
        let control = worker.shared.lock();
        assert!(control.events.is_empty());
        assert_eq!(control.holdings.get(&7), Some(&0));
        assert_eq!(control.waits[1].lock, Some(7));
    }

    #[test]
    fn a_wait_is_said_in_seconds_or_milliseconds() {
        assert_eq!(shown(STUCK), "10 seconds");
        assert_eq!(shown(Duration::from_millis(300)), "300 ms");
        assert_eq!(shown(Duration::from_millis(1_500)), "1500 ms");
    }

    #[test]
    fn a_stuck_thread_is_named_and_said_to_be_left_running() {
        let said = stuck(1, STUCK);
        assert!(said.starts_with("thread 2 didn't come back to proptastic in 10 seconds: "));
        assert!(said.ends_with(
            "It's left running, holding the state, as a thread can't be stopped from outside"
        ));
    }
}
