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

use std::cell::RefCell;
use std::collections::HashSet;
use std::panic;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use super::explorer::Explorer;
use super::interleaving::Event;
use super::locks::{Locks, View};
use super::points::Ident;
use super::pool;
use super::script::{Drawn, Job, SharedSteps, Took};
use super::{Parts, Threaded, drawn_taking};
use crate::argument::Drawing;
#[cfg(test)]
use crate::attempt::Outcome;
use crate::attempt::{Failure, caught};
use crate::checker::now;
use crate::handles::{Kept, Pool};
use crate::search::hang;
use crate::source::Lent;
use crate::stuck;

/// What a lock let go as a panic unwinds does: poisons it, as std's does.
pub(crate) const POISONS: &str = "poisons";

thread_local! {
    /// The schedule and thread this thread takes steps for, while it does.
    static CURRENT: RefCell<Option<Worker>> = const { RefCell::new(None) };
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

impl Call {
    /// The `thread` of a step taken before the threads.
    pub(crate) const FIRST: usize = usize::MAX;

    /// The part of the run it's of, as the steps are drawn: 0 for the steps taken first, else its
    /// thread's number.
    pub(crate) fn part(&self) -> usize {
        self.thread.wrapping_add(1)
    }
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
/// if not with every thread done, the first steps it took and the handles each kept, and how many
/// locks its events name.
pub(crate) struct Scheduled<S> {
    pub calls: Vec<Call>,
    pub events: Vec<Event>,
    pub state: Arc<S>,
    pub ended: Option<Ended>,
    pub first: Vec<usize>,
    pub kept: Vec<Vec<Kept>>,
    pub locks: usize,
}

/// The first steps a schedule took, by their place among the first steps drawn, and the handles
/// each kept.
#[derive(Default)]
struct First {
    taken: Vec<usize>,
    kept: Vec<Vec<Kept>>,
}

/// Where each thread is: waiting for a lock, for a notify, done, or running or able to.
#[derive(Debug, Default)]
struct Waits {
    lock: Option<(u64, View)>,
    signal: Option<Signal>,
    /// Whether its last wait for a notify ended as its time ran out.
    timed_out: bool,
    done: bool,
}

/// A wait for a notify on a condition variable, `timed` when its time can run out.
#[derive(Debug, Clone, Copy)]
struct Signal {
    condvar: u64,
    timed: Option<Duration>,
}

/// How a lock is taken: as a lock, said in the interleaving, or as a [`Once`](crate::sync::Once)
/// running, which only its point and its waits say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Taking {
    Lock,
    Once,
}

/// The schedule's state, which only the thread holding its mutex reads or changes.
struct Control {
    running: Option<usize>,
    waits: Vec<Waits>,
    /// The threads waiting for a notify, in the order they began to.
    waiting: Vec<usize>,
    locks: Locks,
    events: Vec<Event>,
    calls: Vec<Call>,
    /// When each step started and returned, in the order things happened.
    clock: u32,
    /// Every pick made, so a thread that reaches no point for long is seen to be stuck.
    moves: u64,
    paused_at: String,
    /// Every point reached, in proptastic's own tests.
    #[cfg(test)]
    said: Vec<String>,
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
    let pool = Pool::default();
    let (first, ended) = taken_first(steps, run, &state, &pool);
    let begun = Begun {
        state,
        pool,
        first,
        ended,
    };
    on_threads(steps, run, begun, explorer)
}

/// Runs a try's first schedule, the one `explorer` picks, drawing its run of `steps` on `count`
/// threads from `lent`'s source as it goes (decision 167): each first step taken on this thread as
/// it's drawn, so the steps after it draw from what it left, then the threads'. Gives the run as
/// drawn, what the schedule did, and the explorer back for the next schedule.
pub(crate) fn scheduled_drawing<S: Send + Sync + 'static>(
    steps: &SharedSteps<S>,
    count: usize,
    lent: &Lent,
    explorer: Explorer,
) -> (Threaded<S>, Scheduled<S>, Explorer) {
    let state = Arc::new((steps.start)());
    let pool = Pool::default();
    let mut first = First::default();
    let mut ended = None;
    let mut parts = Parts::new(count);
    let drawing = Drawing {
        state: &*state,
        pool: &pool,
    };
    let take = async |index, drawn: &Drawn<S>| {
        ended = taken(steps, index, drawn, &drawing, &mut first);
        ended.is_none()
    };
    now(drawn_taking(&mut parts, steps, lent, Some(&drawing), take));
    let run = parts.run();
    let begun = Begun {
        state,
        pool,
        first,
        ended,
    };
    let (scheduled, explorer) = on_threads(steps, &run, begun, explorer);
    (run, scheduled, explorer)
}

/// A schedule once its first steps are taken: its state, the handles they kept, the steps it took,
/// and how it ended if one failed or broke an invariant.
struct Begun<S> {
    state: Arc<S>,
    pool: Pool,
    first: First,
    ended: Option<Ended>,
}

/// Runs the threads' steps of `run` on the schedule `explorer` picks, once `begun` took the first
/// steps, unless one of them ended it. Gives what it did, and the explorer back.
fn on_threads<S: Send + Sync + 'static>(
    steps: &SharedSteps<S>,
    run: &Threaded<S>,
    begun: Begun<S>,
    explorer: Explorer,
) -> (Scheduled<S>, Explorer) {
    let Begun {
        state,
        pool,
        first,
        ended,
    } = begun;
    if ended.is_some() {
        let scheduled = Scheduled {
            calls: Vec::new(),
            events: Vec::new(),
            state,
            ended,
            first: first.taken,
            kept: first.kept,
            locks: 0,
        };
        return (scheduled, explorer);
    }
    let shared = Arc::new(Shared::new(run.threads.len(), explorer));
    let hands = pool::hands(run.threads.len());
    let wait = stuck::wait();
    let mut control = shared.lock();
    for (thread, (hand, drawn)) in hands.iter().zip(&run.threads).enumerate() {
        let jobs = drawn.iter().map(|drawn| steps.job(drawn, &pool)).collect();
        let worker = Worker {
            shared: Arc::clone(&shared),
            thread,
        };
        hand.give(worker.job(jobs, Arc::clone(&state)));
    }
    control = shared.decide(control, None, None);
    let own = hang::own_deadline();
    control = shared.awaited(control, wait);
    drop(own);
    let stuck = matches!(control.ended, Some(Ended::Stuck(_))).then_some(control.running);
    // Taken while the schedule is held, so a stuck thread that comes back later changes nothing.
    let result = control.result(state, first);
    drop(control);
    pool::kept(hands, stuck.flatten(), wait);
    result
}

/// The first steps, one at a time on this thread with no point between, keeping their handles in
/// `pool`, each invariant checked after each taken: the steps taken, and how the schedule ended if
/// one failed or broke an invariant.
fn taken_first<S: 'static>(
    steps: &SharedSteps<S>,
    run: &Threaded<S>,
    state: &S,
    pool: &Pool,
) -> (First, Option<Ended>) {
    let mut first = First::default();
    let on = Drawing { state, pool };
    for (index, drawn) in run.first.iter().enumerate() {
        if let Some(ended) = taken(steps, index, drawn, &on, &mut first) {
            return (first, Some(ended));
        }
    }
    (first, None)
}

/// Takes the first step `drawn`, at `index` among the first steps, on `on`'s state, keeping its
/// handles in `on`'s pool, and notes it in `first` unless it was skipped: how the schedule ended,
/// if it failed or broke an invariant.
fn taken<S: 'static>(
    steps: &SharedSteps<S>,
    index: usize,
    drawn: &Drawn<S>,
    on: &Drawing<'_, S>,
    first: &mut First,
) -> Option<Ended> {
    let (took, kept) = on.pool.taking(|| steps.job(drawn, on.pool)(on.state));
    if took == Took::Skipped {
        return None;
    }
    first.taken.push(index);
    first.kept.push(kept);
    let number = first.taken.len();
    if let Took::Failed(failure) = took {
        return Some(Ended::FirstFailed { number, failure });
    }
    let invariant = steps
        .invariants
        .iter()
        .position(|invariant| !(invariant.holds)(on.state))?;
    Some(Ended::FirstBroke { number, invariant })
}

impl Shared {
    fn new(threads: usize, explorer: Explorer) -> Self {
        let control = Control {
            running: None,
            waits: (0..threads).map(|_| Waits::default()).collect(),
            waiting: Vec::new(),
            locks: Locks::default(),
            events: Vec::new(),
            calls: Vec::new(),
            clock: 0,
            moves: 0,
            paused_at: String::new(),
            #[cfg(test)]
            said: Vec::new(),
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
        let mut options = control.options(from);
        if options.is_empty() && control.time_out() {
            options = control.options(from);
        }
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
        let mut quiet = Quiet::since(control.moves);
        while !control.over {
            let (woken, waited) = self
                .turn
                .wait_timeout(control, wait / 10)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            control = woken;
            if quiet.for_the_whole_wait(control.moves, waited.timed_out()) {
                let stuck = stuck(control.running.unwrap_or_default(), wait);
                control.end(Some(Ended::Stuck(stuck)));
                self.turn.notify_all();
            }
        }
        control
    }
}

/// How long a schedule has gone with no thread reaching a point, in tenths of the wait for one.
/// Only a tenth that timed out counts, as a condition variable may wake with no notify: counting
/// each wake as a tenth, a Windows runner found a thread stuck seconds into a 60-second wait.
struct Quiet {
    moves: u64,
    tenths: u32,
}

impl Quiet {
    /// Quiet since the schedule had made `moves` picks.
    fn since(moves: u64) -> Self {
        Self { moves, tenths: 0 }
    }

    /// Whether, now `moves` picks are made, after a tenth that `timed_out` or was woken, the whole
    /// wait has gone with no point reached.
    fn for_the_whole_wait(&mut self, moves: u64, timed_out: bool) -> bool {
        if moves != self.moves {
            *self = Self::since(moves);
        } else if timed_out {
            self.tenths += 1;
        }
        self.tenths == 10
    }
}

impl Control {
    /// What the schedule did, and its explorer, taken out of it.
    fn result<S>(&mut self, state: Arc<S>, first: First) -> (Scheduled<S>, Explorer) {
        let scheduled = Scheduled {
            locks: named_locks(&self.events),
            calls: std::mem::take(&mut self.calls),
            events: std::mem::take(&mut self.events),
            state,
            ended: self.ended.take(),
            first: first.taken,
            kept: first.kept,
        };
        (scheduled, std::mem::take(&mut self.explorer))
    }

    /// The threads that could go on: `from` first, when it's running and could.
    fn options(&self, from: Option<usize>) -> Vec<usize> {
        let others =
            (0..self.waits.len()).filter(|&thread| Some(thread) != from && self.able(thread));
        from.into_iter().chain(others).collect()
    }

    /// Whether `thread` could go on: not done, nor waiting for a lock or a notify.
    fn able(&self, thread: usize) -> bool {
        let waits = &self.waits[thread];
        !waits.done && waits.lock.is_none() && waits.signal.is_none()
    }

    /// When no thread could go on, the timed wait for a notify that would run out first ends, as
    /// no time passes on a schedule but what the waits say: whether one did. Of those as long, the
    /// one that began first.
    fn time_out(&mut self) -> bool {
        let timed = self.waiting.iter().enumerate().filter_map(|(at, &thread)| {
            let signal = self.waits[thread].signal;
            signal
                .and_then(|signal| signal.timed)
                .map(|timed| (timed, at))
        });
        let Some((_, at)) = timed.min() else {
            return false;
        };
        let thread = self.waiting.remove(at);
        self.waits[thread].signal = None;
        self.waits[thread].timed_out = true;
        true
    }

    /// Ends the waits of the threads waiting for a notify on `condvar`: the first to begin, or
    /// every one.
    fn notified(&mut self, condvar: u64, all: bool) {
        let waits = &mut self.waits;
        let mut woken = false;
        self.waiting.retain(|&thread| {
            let on = waits[thread]
                .signal
                .is_some_and(|signal| signal.condvar == condvar);
            let wakes = on && (all || !woken);
            if wakes {
                waits[thread].signal = None;
                woken = true;
            }
            !wakes
        });
    }

    /// The lock `key` let go: each thread waiting for it can go on to try again.
    fn freed(&mut self, key: u64) {
        for wait in &mut self.waits {
            if wait.lock.is_some_and(|(lock, _)| lock == key) {
                wait.lock = None;
            }
        }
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
                let waits = match (wait.lock, wait.signal) {
                    (Some((key, view)), _) => format!("waits for {}", self.locks.seen(key, view)),
                    (None, Some(signal)) => format!(
                        "awaits a notify on {} no thread will give",
                        self.locks.name(signal.condvar)
                    ),
                    (None, None) => return None,
                };
                Some(format!(
                    "thread {} holds {}, {waits}",
                    thread + 1,
                    self.locks.held(thread)
                ))
            })
            .collect();
        format!("deadlock: {}", stuck.join("; "))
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
        #[cfg(test)]
        control.said.push(at.to_string());
        control.paused_at = at.to_string();
        drop(
            self.shared
                .decide(control, Some(self.thread), Some(self.thread)),
        );
    }

    /// Takes `lock` as `view`, waiting while it isn't free, as a lock isn't reentrant, so a thread
    /// taking one it holds waits for ever: a point first, where another thread may go on.
    pub(crate) fn acquire(&self, lock: &Ident, view: View, taking: Taking) {
        let key = lock.key();
        let mut control = self.shared.lock();
        control.locks.named(key, || lock.name());
        let point = match taking {
            Taking::Lock => format!("takes {}", control.locks.seen(key, view)),
            Taking::Once => format!("runs {}", control.locks.name(key)),
        };
        drop(control);
        self.point(&point);
        let control = self.taken(self.shared.lock(), key, view);
        if taking == Taking::Lock {
            self.held(control, key, view, "locks");
        }
    }

    /// Takes the lock `key` as `view` once it's free, waiting while it isn't.
    fn taken<'a>(
        &'a self,
        mut control: MutexGuard<'a, Control>,
        key: u64,
        view: View,
    ) -> MutexGuard<'a, Control> {
        while !control.locks.free(key, view) {
            let text = format!("waits for {}", control.locks.seen(key, view));
            control.events.push(Event::Detail {
                thread: self.thread,
                text,
            });
            control.waits[self.thread].lock = Some((key, view));
            control = self.shared.decide(control, Some(self.thread), None);
        }
        control.locks.take(key, view, self.thread);
        control
    }

    /// Says this thread `verb` the lock `key`, seen as `view`: `locks`, `unlocks`, `poisons`.
    fn held(&self, mut control: MutexGuard<'_, Control>, key: u64, view: View, verb: &'static str) {
        let lock = control.locks.seen(key, view);
        control.events.push(Event::Held {
            thread: self.thread,
            verb,
            lock,
        });
    }

    /// Tries to take `lock` as `view`, which is taken only if it's free: whether it was. A point
    /// first, where another thread may go on.
    pub(crate) fn try_acquire(&self, lock: &Ident, view: View) -> bool {
        let key = lock.key();
        let mut control = self.shared.lock();
        control.locks.named(key, || lock.name());
        let point = format!("tries to take {}", control.locks.seen(key, view));
        drop(control);
        self.point(&point);
        let mut control = self.shared.lock();
        if !control.locks.free(key, view) {
            return false;
        }
        control.locks.take(key, view, self.thread);
        self.held(control, key, view, "locks");
        true
    }

    /// Lets `lock` go: a thread waiting for it can go on again. One let go as a panic unwinds
    /// poisons it, as std's does, when held alone, which the interleaving says. A thread unwinding
    /// from a schedule that's over lets go of nothing.
    pub(crate) fn release(&self, lock: &Ident, view: View, taking: Taking) {
        let key = lock.key();
        let mut control = self.shared.lock();
        if control.over || !control.locks.let_go(key, self.thread) {
            return;
        }
        control.freed(key);
        let poisons = std::thread::panicking() && view != View::Read;
        let verb = if poisons { POISONS } else { "unlocks" };
        if taking == Taking::Lock {
            self.held(control, key, view, verb);
        }
    }

    /// Waits on `condvar` for a notify, letting `mutex` go until one comes, or, when `timed`, until
    /// no thread could go on, as its time would run out; then takes `mutex` again. Whether its time
    /// ran out.
    pub(crate) fn wait(&self, condvar: &Ident, mutex: &Ident, timed: Option<Duration>) -> bool {
        let (key, waited) = (mutex.key(), condvar.key());
        let mut control = self.shared.lock();
        control.locks.named(waited, || condvar.name());
        control.locks.named(key, || mutex.name());
        if control.locks.let_go(key, self.thread) {
            control.freed(key);
        }
        let text = format!("waits on {}", control.locks.name(waited));
        control.events.push(Event::Detail {
            thread: self.thread,
            text,
        });
        control.waits[self.thread].signal = Some(Signal {
            condvar: waited,
            timed,
        });
        control.waiting.push(self.thread);
        control = self.shared.decide(control, Some(self.thread), None);
        let timed_out = std::mem::take(&mut control.waits[self.thread].timed_out);
        let mut control = self.taken(control, key, View::Whole);
        let text = format!("locks {} again", control.locks.name(key));
        control.events.push(Event::Detail {
            thread: self.thread,
            text,
        });
        timed_out
    }

    /// Notifies `condvar`, waking the thread that began to wait on it first, or each that waits:
    /// a point first, where another thread may go on.
    pub(crate) fn notify(&self, condvar: &Ident, all: bool) {
        let key = condvar.key();
        let mut control = self.shared.lock();
        control.locks.named(key, || condvar.name());
        let verb = if all { "notifies all on" } else { "notifies" };
        let point = format!("{verb} {}", control.locks.name(key));
        drop(control);
        self.point(&point);
        self.shared.lock().notified(key, all);
    }
}

/// How many locks `events` say a thread took or let go: a `Condvar` or a `Once` is no lock there,
/// and an `RwLock`'s read and write locks are two.
fn named_locks(events: &[Event]) -> usize {
    let held: HashSet<&str> = events
        .iter()
        .filter_map(|event| match event {
            Event::Held { lock, .. } => Some(lock.as_str()),
            _ => None,
        })
        .collect();
    held.len()
}

/// Ends this thread's part in a schedule that's over, letting the schedule go as it unwinds.
fn abandon(_control: MutexGuard<'_, Control>) -> ! {
    panic::panic_any(Abandoned)
}

/// The thread at `thread`, which didn't come back to a point in `wait`, said so.
fn stuck(thread: usize, wait: Duration) -> String {
    format!(
        "thread {} didn't come back to proptastic in {}: it's waiting on something proptastic \
         doesn't schedule (a lock not from proptastic::sync, a channel, a sleep, another \
         thread), or it never ends. Take its locks from proptastic::sync. It's left running, \
         holding the state, as a thread can't be stopped from outside",
        thread + 1,
        stuck::shown(wait)
    )
}

/// What `run` did as the one thread of a schedule, as proptastic's own tests see it: what it gave,
/// or how it unwound, and the points it reached and its events, each as a column says it.
#[cfg(test)]
pub(crate) fn alone<T>(run: impl FnOnce() -> T) -> (Result<T, Outcome>, Vec<String>, Vec<String>) {
    let shared = Arc::new(Shared::new(1, Explorer::new(0)));
    shared.lock().running = Some(0);
    let worker = Worker { shared, thread: 0 };
    let before = CURRENT.with(|current| current.replace(Some(worker.clone())));
    let result = caught(run);
    CURRENT.with(|current| current.replace(before));
    let mut control = worker.shared.lock();
    let said = std::mem::take(&mut control.said);
    let events = control.events.iter().map(|event| match event {
        Event::Started { number, .. } => format!("starts {number}"),
        Event::Detail { text, .. } | Event::Ended { text, .. } => text.clone(),
        Event::Held { verb, lock, .. } => format!("{verb} {lock}"),
    });
    (result, said, events.collect())
}

impl Worker {
    /// Wakes every thread waiting on the schedule, as a condition variable may with no notify, and
    /// no thread moving on.
    #[cfg(test)]
    pub(crate) fn woken_for_nothing(&self) {
        let _control = self.shared.lock();
        self.shared.turn.notify_all();
    }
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
        let lock = Ident::given("a");
        let key = lock.key();
        {
            let mut control = worker.shared.lock();
            control.locks.take(key, View::Whole, 0);
            control.waits[1].lock = Some((key, View::Whole));
            control.over = true;
        }
        worker.release(&lock, View::Whole, Taking::Lock);
        let mut control = worker.shared.lock();
        assert!(control.events.is_empty());
        assert!(!control.locks.free(key, View::Whole));
        assert_eq!(control.waits[1].lock, Some((key, View::Whole)));
        assert!(control.locks.let_go(key, 0));
    }

    #[test]
    fn only_ten_tenths_timed_out_in_a_row_with_no_move_are_the_whole_wait() {
        let mut quiet = Quiet::since(3);
        for _ in 0..100 {
            assert!(!quiet.for_the_whole_wait(3, false));
        }
        for _ in 0..9 {
            assert!(!quiet.for_the_whole_wait(3, true));
        }
        assert!(!quiet.for_the_whole_wait(4, true));
        for _ in 0..9 {
            assert!(!quiet.for_the_whole_wait(4, true));
        }
        assert!(quiet.for_the_whole_wait(4, true));
    }

    #[test]
    fn a_stuck_thread_is_named_and_said_to_be_left_running() {
        let said = stuck(1, stuck::STUCK);
        assert!(said.starts_with("thread 2 didn't come back to proptastic in 10 seconds: "));
        assert!(said.ends_with(
            "It's left running, holding the state, as a thread can't be stopped from outside"
        ));
    }

    /// A schedule's state with `threads` threads, each waiting for a notify as `waits` says, in
    /// that order: on which condition, and for how long.
    fn waiting(threads: usize, waits: &[(usize, u64, Option<u64>)]) -> Control {
        let shared = Shared::new(threads, Explorer::new(0));
        let mut control = shared.control.into_inner().unwrap();
        for &(thread, condvar, millis) in waits {
            control.waits[thread].signal = Some(Signal {
                condvar,
                timed: millis.map(Duration::from_millis),
            });
            control.waiting.push(thread);
        }
        control
    }

    #[test]
    fn when_no_thread_can_go_on_the_timed_wait_that_would_end_first_ends() {
        let mut control = waiting(
            4,
            &[
                (0, 1, Some(5)),
                (1, 1, None),
                (2, 2, Some(1)),
                (3, 1, Some(1)),
            ],
        );
        assert!(control.options(None).is_empty());
        assert!(control.time_out());
        assert_eq!(control.options(None), [2]);
        assert!(control.waits[2].timed_out && !control.waits[3].timed_out);
        assert!(control.time_out());
        assert_eq!(control.options(None), [2, 3]);
        assert!(control.time_out());
        assert_eq!(control.options(None), [0, 2, 3]);
        assert!(!control.time_out());
        assert_eq!(control.waiting, [1]);
        assert!(!control.waits[1].timed_out);
    }

    #[test]
    fn a_notify_wakes_the_first_to_wait_on_its_condition_or_every_one() {
        let mut control = waiting(4, &[(2, 1, None), (0, 2, None), (1, 1, None), (3, 1, None)]);
        control.notified(1, false);
        assert_eq!(control.options(None), [2]);
        assert_eq!(control.waiting, [0, 1, 3]);
        control.notified(1, true);
        assert_eq!(control.options(None), [1, 2, 3]);
        assert_eq!(control.waiting, [0]);
        control.notified(3, true);
        assert_eq!(control.waiting, [0]);
        assert!(!control.waits[1].timed_out);
    }

    #[test]
    fn a_wait_lets_its_lock_go_and_ends_on_a_notify_not_timed_out() {
        let worker = worker(2);
        let (mutex, condvar) = (Ident::given("m"), Ident::given("c"));
        {
            let mut control = worker.shared.lock();
            control.locks.take(mutex.key(), View::Whole, 0);
            control.waits[1].lock = Some((mutex.key(), View::Whole));
        }
        std::thread::scope(|scope| {
            let waiter = scope.spawn(|| caught(|| worker.wait(&condvar, &mutex, None)));
            let mut control = worker.shared.lock();
            while control.running != Some(1) {
                control = worker.shared.turn.wait(control).unwrap();
            }
            // The lock it held let go, so thread 2, waiting for it, may go on.
            assert_eq!(control.waits[1].lock, None);
            assert!(control.locks.free(mutex.key(), View::Whole));
            control.notified(condvar.key(), false);
            control.running = Some(0);
            worker.shared.turn.notify_all();
            drop(control);
            assert_eq!(waiter.join().unwrap().ok(), Some(false));
        });
        let control = worker.shared.lock();
        assert_eq!(
            control.events,
            [
                Event::Detail {
                    thread: 0,
                    text: "waits on \"c\"".into()
                },
                Event::Detail {
                    thread: 0,
                    text: "locks \"m\" again".into()
                }
            ]
        );
    }
}
