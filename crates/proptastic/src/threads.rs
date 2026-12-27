//! Steps on threads (decisions 39, 40 and 109): `for_all(steps).threads(n)` over
//! [`shared_steps`], each try's steps drawn for the threads, and some to take first, then run on
//! every schedule with at most 2 preemptions, fewest first, up to 1,000 a try.
//!
//! Each try draws one run of steps, each with its part drawn before it: 0 for the steps taken first
//! on one thread, else its thread's number; each part 2 steps on average and at most 5, a step
//! drawn for a full part not taken. So shrinking deletes steps, simplifies arguments, and moves a
//! step from its thread to before the threads by lowering one choice to 0.
//!
//! Only one thread runs at a time, and proptastic switches only at points it sees: before each
//! step but a thread's first, before each [`lock`](crate::lock) or [`lock_of`](crate::lock_of) is
//! taken, and at each operation on [`proptastic::sync`](crate::sync)'s types, which the code under
//! test takes in place of std's by `cfg(proptastic)`. A schedule fails, in this order: on a
//! deadlock, named lock by lock; on a thread that doesn't come back to a point in 10 seconds; on
//! a step's own failure on its thread; and on an invariant broken on the state the threads left. A
//! failure shows the interleaving, a column per thread ([`Interleaving`]), and pins each thread's
//! steps, `.example([proptastic::thread([proptastic::step("withdraw", 60_i64)]),
//! proptastic::thread([…])])`, a pin holding no schedule: a pinned example runs every schedule
//! too. Nothing but the 10 seconds depends on time, so the same seed gives the same report, byte
//! for byte.
//!
//! Steps that draw handles or from the state (decisions 105, 106 and 109) are drawn as a try's
//! first schedule plays them, from the try's own source (decision 167): the first steps each taken
//! on the schedule's state as they're drawn, so a step drawn after them, first or on a thread,
//! draws from what they left; a thread's steps drawn on it and not taken. Every later schedule
//! begins with `start` and takes the first steps again, as every schedule does, keeping their
//! handles, and each thread's step takes its handles' values as the first steps left them: what a
//! step on a thread keeps or drops, no other step sees.
//!
//! Steps that follow a model, `.follows(|| …)` (decision 209), are judged as they are without one,
//! then once more on the model, the first steps' answers with the threads'. So a race is said as a
//! race, and a step that's wrong on one thread as well, which the threads can't tell, is found too.

mod explorer;
mod interleaving;
mod linearizer;
pub(crate) mod locks;
mod noorder;
pub(crate) mod points;
mod pool;
mod recorded;
pub(crate) mod schedule;
mod script;
mod searched;
pub(crate) mod tasks;

use std::collections::HashSet;
use std::panic;

pub(crate) use interleaving::Interleaving;
pub(crate) use recorded::Recording;
pub use recorded::record;
use schedule::{Call, Ended, Scheduled, scheduled, scheduled_drawing};
pub use script::{SharedSteps, shared_steps};
pub(crate) use searched::Searched;
pub use tasks::{Tasks, task};

use crate::argument::Drawing;
use crate::attempt::{Failure, Place, Traced, caught};
use crate::checker::{now, within};
use crate::handles::Pool;
use crate::report::{Shown, Shows, WIDTH_BY_DEFAULT};
use crate::run::counted;
use crate::source::{Lent, Opened};
use crate::source_form::quoted;
use crate::spans::Label;
use crate::steps::{Played, Step};
use crate::{Domain, Source};
use explorer::Explorer;
use linearizer::Linearizer;
use script::{Drawn, Took};
use searched::Bound;
pub(crate) use tasks::Mode;
use tasks::driven;

/// The most preemptions a schedule makes.
pub(crate) const BOUND: usize = 2;

/// The most schedules a try runs.
pub(crate) const MOST_SCHEDULES: usize = 1_000;

/// The steps a part of a try takes on average: the first steps, and each thread's.
const AVERAGE: f64 = 2.0;

/// The most steps a part takes: the first steps, or a thread.
const LONGEST: usize = 5;

/// The most threads, or tasks.
const MOST: usize = 8;

/// Whether steps run on threads, `.threads(n)`, or on tasks, `.tasks(n)` (R38), as what a failure
/// or a pass says names them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum On {
    #[default]
    Threads,
    Tasks,
}

impl On {
    /// `thread`, or `task`.
    pub(crate) fn one(self) -> &'static str {
        match self {
            Self::Threads => "thread",
            Self::Tasks => "task",
        }
    }

    /// `threads`, or `tasks`.
    pub(crate) fn many(self) -> &'static str {
        match self {
            Self::Threads => "threads",
            Self::Tasks => "tasks",
        }
    }
}

/// A stateful test's steps on threads, `for_all(steps).threads(n)`: the domain of its tries' runs.
pub struct Threads<S> {
    steps: SharedSteps<S>,
    /// The steps on the model they follow, when they follow one (decision 209).
    model: Option<SharedSteps<S>>,
    count: usize,
    /// How wide the lines saying why no order fits may be.
    width: usize,
}

impl<S> Clone for Threads<S> {
    fn clone(&self) -> Self {
        Self {
            steps: self.steps.clone(),
            model: self.model.clone(),
            count: self.count,
            width: self.width,
        }
    }
}

/// A try's steps on threads, as drawn or pinned: those taken first, on one thread, then each
/// thread's. A run is played on every schedule, each time from the same arguments. Steps that draw
/// from what the run has done are drawn as the try's first schedule plays them, from the try's own
/// source, lent to its check.
pub struct Threaded<S> {
    first: Vec<Drawn<S>>,
    threads: Vec<Vec<Drawn<S>>>,
    /// The try's source, when the first schedule draws the steps as it plays them.
    lent: Option<Lent>,
}

impl<S> Threaded<S> {
    /// The step `call` took.
    fn drawn(&self, call: &Call) -> &Drawn<S> {
        let steps = match call.thread {
            Call::FIRST => &self.first,
            thread => &self.threads[thread],
        };
        &steps[call.number - 1]
    }
}

/// A run with no interleaving to show: how many steps it drew, first and on each thread.
impl<S> Shows for Threaded<S> {
    fn showing(&self, _several: bool) -> Shown {
        let threads: Vec<String> = self
            .threads
            .iter()
            .map(|steps| steps.len().to_string())
            .collect();
        Shown::described(format!(
            "{} first, then {} steps",
            self.first.len(),
            threads.join(" and ")
        ))
    }
}

/// One thread's steps, in order, for `.example([…])` on steps run on threads, a `thread(…)` for
/// each thread: `proptastic::thread([proptastic::step("withdraw", 60_i64)])`, as a failure's `pin
/// it:` line gives them.
///
/// # Examples
///
/// ```
/// use std::sync::atomic::{AtomicI64, Ordering};
///
/// use proptastic::{first, for_all, integers, shared_steps, step, thread};
///
/// let account = shared_steps(|| AtomicI64::new(0))
///     .step("deposit", integers::<i64>().at_least(1).at_most(100), |balance, amount| {
///         balance.fetch_add(amount, Ordering::SeqCst);
///     })
///     .step("withdraw", integers::<i64>().at_least(1).at_most(100), |balance, amount| {
///         // proptastic switches threads between steps and at a lock, never inside a step,
///         // so no other thread's step comes between the check and the take.
///         let held = balance.load(Ordering::SeqCst);
///         if held >= amount {
///             balance.store(held - amount, Ordering::SeqCst);
///         }
///     })
///     .invariant("never overdrawn", |balance| balance.load(Ordering::SeqCst) >= 0);
/// for_all(account)
///     .threads(2)
///     .id("two_threads_withdraw_at_once")
///     .example([
///         first([step("deposit", 100_i64)]),
///         thread([step("withdraw", 60_i64)]),
///         thread([step("withdraw", 60_i64)]),
///     ])
///     .tries(10)
///     .check();
/// ```
pub fn thread(steps: impl IntoIterator<Item = Step>) -> Part {
    Part {
        first: false,
        on: On::Threads,
        steps: steps.into_iter().collect(),
    }
}

/// The steps taken on one thread before the threads start, for `.example([…])` on steps run on
/// threads, before the `thread(…)`s: `first([step("deposit", 100_i64)])`.
///
/// # Examples
///
/// ```
/// use std::sync::atomic::{AtomicI64, Ordering};
///
/// use proptastic::{first, for_all, integers, shared_steps, step, thread};
///
/// let account = shared_steps(|| AtomicI64::new(0))
///     .step("deposit", integers::<i64>().at_least(1).at_most(100), |balance, amount| {
///         balance.fetch_add(amount, Ordering::SeqCst);
///     })
///     .step("withdraw", integers::<i64>().at_least(1).at_most(100), |balance, amount| {
///         // proptastic switches threads between steps and at a lock, never inside a step,
///         // so no other thread's step comes between the check and the take.
///         let held = balance.load(Ordering::SeqCst);
///         if held >= amount {
///             balance.store(held - amount, Ordering::SeqCst);
///         }
///     })
///     .invariant("never overdrawn", |balance| balance.load(Ordering::SeqCst) >= 0);
/// for_all(account)
///     .threads(2)
///     .id("a_deposit_first_then_two_withdrawals")
///     .example([
///         first([step("deposit", 50_i64), step("deposit", 50_i64)]),
///         thread([step("withdraw", 100_i64)]),
///         thread([step("withdraw", 1_i64)]),
///     ])
///     .tries(10)
///     .check();
/// ```
pub fn first(steps: impl IntoIterator<Item = Step>) -> Part {
    Part {
        first: true,
        on: On::Threads,
        steps: steps.into_iter().collect(),
    }
}

/// Steps pinned for one part of a run on threads or tasks, made by [`thread`], [`task`] or
/// [`first`].
pub struct Part {
    first: bool,
    /// Whether it's a `thread(…)` or a `task(…)`; a `first(…)` goes before either.
    on: On,
    steps: Vec<Step>,
}

impl<S: 'static> Threads<S> {
    /// `steps` on `count` threads, refused past 1 to 8, or with an async step, which only tasks
    /// take.
    pub(crate) fn new(steps: SharedSteps<S>, count: usize) -> Result<Self, String> {
        if !(1..=MOST).contains(&count) {
            return Err(format!(
                "proptastic: .threads(n) takes 1 to {MOST} threads: {count}"
            ));
        }
        if let Some(name) = steps.awaiting() {
            return Err(format!(
                "proptastic: step {} is async, and a thread can't await it: run the steps on \
                 tasks, for_all(steps).tasks({count})",
                quoted(name)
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

    /// The run `.example([…])` pins: perhaps a `first(…)`, then a `thread(…)` for each thread.
    #[track_caller]
    pub(crate) fn pinned(&self, parts: Vec<Part>) -> Threaded<S> {
        pinned(&self.steps, On::Threads, self.count, parts)
    }
}

/// The run `.example([…])` pins of `steps` on `count` threads or tasks, as `on` says: perhaps a
/// `first(…)`, then a `thread(…)` or `task(…)` for each.
#[track_caller]
fn pinned<S: 'static>(
    steps: &SharedSteps<S>,
    on: On,
    count: usize,
    parts: Vec<Part>,
) -> Threaded<S> {
    let one = on.one();
    let mut parts = parts.into_iter().peekable();
    let first = match parts.next_if(|part| part.first) {
        Some(part) => steps.pinned(part.steps),
        None => Vec::new(),
    };
    let parts: Vec<Part> = parts.collect();
    if parts.iter().any(|part| part.first) {
        panic!("proptastic: first([…]) goes before the {one}([…])s, once");
    }
    if let Some(other) = parts.iter().find(|part| part.on != on) {
        panic!(
            "proptastic: an example of steps on {} is {one}([…])s, not {}([…])s",
            on.many(),
            other.on.one()
        );
    }
    if parts.len() != count {
        panic!(
            "proptastic: an example of steps on {count} {} is {count} {one}([…])s: {} given",
            on.many(),
            parts.len()
        );
    }
    let threads = parts
        .into_iter()
        .map(|part| steps.pinned(part.steps))
        .collect();
    Threaded {
        first,
        threads,
        lent: None,
    }
}

impl<S: Send + Sync + 'static> Threads<S> {
    /// Plays `run` on every schedule within the bound, fewest preemptions first, failing on the
    /// first that goes wrong, and tells `searched` what it searched: each bound's search runs every
    /// schedule within it, the fewer preemptions' among them, so a run that reaches the cap partway
    /// through a bound has searched in full only the bound before it.
    pub(crate) fn play(&self, run: Threaded<S>, searched: &mut Searched) {
        let (run, mut drawing) = match &run.lent {
            Some(lent) => {
                let (run, first, back) =
                    scheduled_drawing(&self.steps, self.count, lent, Explorer::new(0));
                (run, Some((first, back)))
            }
            None => (run, None),
        };
        let mut schedules = 0;
        let mut checked = HashSet::new();
        let mut full = Bound {
            bound: None,
            schedules: 0,
        };
        for bound in 0..=BOUND {
            let first = drawing.take();
            match self.within(&run, bound, (&mut schedules, &mut checked), first) {
                Ok(within) => {
                    full = Bound {
                        bound: Some(bound),
                        schedules: within,
                    };
                }
                Err(within) => {
                    searched.add(cut(full, within));
                    return;
                }
            }
        }
        searched.add(full);
    }

    /// Plays `run` on every schedule with up to `bound` preemptions, each counted in `schedules`,
    /// each history `checked` once, the first of them `first` when it was played already, as it
    /// drew the run: how many there were, or, once the count passes the cap, how many ran.
    fn within(
        &self,
        run: &Threaded<S>,
        bound: usize,
        (schedules, checked): (&mut usize, &mut HashSet<String>),
        mut first: Option<(Scheduled<S>, Explorer)>,
    ) -> Result<u64, u64> {
        let mut explorer = Explorer::new(bound);
        let mut within = 0;
        let judge = self.judge(run);
        loop {
            *schedules += 1;
            if *schedules > MOST_SCHEDULES {
                return Err(within);
            }
            let (result, back) = match first.take() {
                Some(played) => played,
                None => scheduled(&self.steps, run, explorer),
            };
            now(judge.judged(result, checked));
            within += 1;
            explorer = back;
            if !explorer.next() {
                return Ok(within);
            }
        }
    }

    /// How a schedule of `run` is judged: on threads, each step one at a time taken there and then.
    fn judge<'a>(&'a self, run: &'a Threaded<S>) -> Judge<'a, S> {
        Judge {
            steps: &self.steps,
            model: self.model.as_ref(),
            run,
            width: self.width,
            on: On::Threads,
            mode: Mode::Alone,
        }
    }

    /// `passed on 2 threads, 100 runs (every schedule with up to 2 preemptions: 4,812) · no
    /// deadlock · held "…"`: what a pass searched and checked (decision 40), which
    /// [`crate::how_sure`] follows with how sure it is of runs drawn as these were (decision 37).
    pub(crate) fn claim(&self, searched: &Searched) -> String {
        claim(
            &self.steps,
            On::Threads,
            self.count,
            searched,
            self.model.is_some(),
        )
    }
}

/// What a run whose search passed the cap, having run `within` schedules of the bound it was in,
/// searched: in full only the bound before, `full`, or, with none before, the schedules it ran.
fn cut(full: Bound, within: u64) -> Bound {
    let schedules = full.bound.map_or(within, |_| full.schedules);
    Bound { schedules, ..full }
}

/// `passed on 2 threads, 100 runs (…) · no deadlock · held "…" · each fits an order of its steps,
/// one at a time`: what a pass of `steps` on `count` threads or tasks searched and checked, and,
/// where they `followed` a model, that each fits on it too.
fn claim<S>(
    steps: &SharedSteps<S>,
    on: On,
    count: usize,
    searched: &Searched,
    followed: bool,
) -> String {
    let mut checks = vec!["no deadlock".to_string()];
    if !steps.invariants.is_empty() {
        let names: Vec<String> = steps
            .invariants
            .iter()
            .map(|invariant| quoted(&invariant.name))
            .collect();
        checks.push(format!("held {}", names.join(", ")));
    }
    let where_fitted = if followed {
        ", on the code and on the model"
    } else {
        ""
    };
    checks.push(format!(
        "each fits an order of its steps, one at a time{where_fitted}"
    ));
    let (one, many) = (on.one(), on.many());
    format!(
        "passed on {}, {} ({}) · {}",
        counted(count as u64, one, many),
        counted(searched.runs(), "run", "runs"),
        searched.said(),
        checks.join(" · ")
    )
}

/// How a schedule of a run is judged: its steps and run, how wide the lines saying why no order
/// fits may be, whether they ran on threads or tasks, and how each is taken one at a time.
pub(crate) struct Judge<'a, S> {
    steps: &'a SharedSteps<S>,
    /// The steps on the model they follow, when they follow one.
    model: Option<&'a SharedSteps<S>>,
    run: &'a Threaded<S>,
    width: usize,
    on: On,
    mode: Mode,
}

impl<S: 'static> Judge<'_, S> {
    /// Fails, with the interleaving, when the schedule ended before every thread was done, left the
    /// state breaking an invariant, or gave answers no order of its steps, one at a time, gives, on
    /// the code or on the model they follow; a history already `checked` isn't searched again.
    async fn judged(&self, mut result: Scheduled<S>, checked: &mut HashSet<String>) {
        let run = self.run;
        let calls = std::mem::take(&mut result.calls);
        let shown = |line, key| interleaving(run, &result, self.on, line, key);
        if let Some(ended) = result.ended.clone() {
            let (failure, line, key) = self.ended(&result.first, ended);
            unwind(self.hedged(failure), shown(line, key));
        }
        let broken = self
            .steps
            .invariants
            .iter()
            .find(|invariant| !(invariant.holds)(&result.state));
        if let Some(invariant) = broken {
            let failure = Failure {
                message: format!(
                    "invariant {} broke after the {}' steps",
                    quoted(&invariant.name),
                    self.on.many()
                ),
                at: Some(place(invariant.at)),
                steps: None,
                key: None,
            };
            let key = format!("invariant {}", invariant.name);
            unwind(failure, shown(None, Some(key)));
        }
        let state = &*result.state;
        let linearizer = Linearizer::new(self.steps, run, &result.first, &calls, state);
        let mut linearizer = linearizer.on(self.on, self.mode);
        if !checked.insert(linearizer.history()) {
            return;
        }
        if let Some((message, key)) = self.no_order(&mut linearizer).await {
            unwind(self.hedged(Failure::said(message)), shown(None, Some(key)));
        }
        if let Some(model) = self.model {
            let calls = self.with_first(&result.first, calls).await;
            let mut linearizer =
                Linearizer::on_model(model, run, &calls, state).on(self.on, self.mode);
            if let Some((message, _)) = self.no_order(&mut linearizer).await {
                let key = Some("not the model's".to_string());
                unwind(self.hedged(Failure::said(message)), shown(None, key));
            }
        }
    }

    /// `calls`, the threads', after the steps `first` says were taken before them, as calls that
    /// ended before any thread's began: taken again on a new state for how each ended.
    async fn with_first(&self, first: &[usize], calls: Vec<Call>) -> Vec<Call> {
        let state = (self.steps.start)();
        let pool = Pool::default();
        let mut all = Vec::new();
        let mut clock = 0;
        for &index in first {
            let job = self.steps.waiting(&self.run.first[index], &pool);
            let took = within(&mut pool.taking_polls(), driven(job(&state), self.mode)).await;
            all.push(Call {
                thread: Call::FIRST,
                number: index + 1,
                start: clock,
                end: clock + 1,
                took: took.unwrap_or(Took::Waits),
            });
            clock += 2;
        }
        all.extend(calls.into_iter().map(|call| Call {
            start: call.start + clock,
            end: call.end + clock,
            ..call
        }));
        all
    }

    /// `failure`, saying under its message, for tasks played alone where a future was left
    /// waiting with no wake, that inside a runtime that may be a wake the runtime deferred.
    fn hedged(&self, failure: Failure) -> Failure {
        let alone = self.on == On::Tasks && self.mode == Mode::Alone;
        if !alone || !tasks::alone::unwoken() {
            return failure;
        }
        Failure {
            message: format!("{}\n{}", failure.message, tasks::alone::HEDGE),
            ..failure
        }
    }

    /// When no order of the steps, one at a time, gives what the threads saw: why, and the bug's
    /// key, the invariant's when a step that ended as on its thread broke it one at a time, so
    /// shrinking may take away the steps after it that hid it from the end state.
    async fn no_order(&self, linearizer: &mut Linearizer<'_, S>) -> Option<(String, String)> {
        let closest = linearizer
            .check()
            .await
            .unwrap_or_else(|error| panic!("{error}"))?;
        let key = match closest.invariant {
            Some(invariant) => format!("invariant {}", self.steps.invariants[invariant].name),
            None => "no order".to_string(),
        };
        let said = noorder::said(linearizer, closest.call, self.width).await;
        Some((said.unwrap_or_else(|error| panic!("{error}")), key))
    }

    /// What a schedule that ended early fails with: its failure, the line naming the step whose
    /// own failure it was, and what keys the bug when it isn't the step's.
    fn ended(&self, first: &[usize], ended: Ended) -> (Failure, Option<String>, Option<String>) {
        let run = self.run;
        let said = |drawn: &Drawn<S>| drawn.said.shown.flat();
        match ended {
            Ended::Deadlock(message) => (Failure::said(message), None, Some("deadlock".into())),
            Ended::Stuck(message) => (Failure::said(message), None, Some("stuck".into())),
            Ended::Error(message) => (Failure::said(message), None, Some("error".into())),
            Ended::Failed {
                thread,
                number,
                failure,
            } => {
                let step = said(&run.threads[thread][number - 1]);
                let one = self.on.one();
                let line = format!("step {number} of {one} {} failed: {step}", thread + 1);
                (failure, Some(line), None)
            }
            Ended::FirstFailed { number, failure } => {
                let step = said(&run.first[first[number - 1]]);
                let line = format!("step {number} of the first steps failed: {step}");
                (failure, Some(line), None)
            }
            Ended::FirstBroke { number, invariant } => {
                let invariant = &self.steps.invariants[invariant];
                let failure = Failure {
                    message: format!(
                        "invariant {} broke after step {number} of the first steps",
                        quoted(&invariant.name)
                    ),
                    at: Some(place(invariant.at)),
                    steps: None,
                    key: None,
                };
                (failure, None, Some(format!("invariant {}", invariant.name)))
            }
        }
    }
}

/// What `result`, a schedule of `run` on threads or tasks, did, as a failure shows it, leading
/// with `line` under its message and keyed on `key`.
fn interleaving<S>(
    run: &Threaded<S>,
    result: &Scheduled<S>,
    on: On,
    line: Option<String>,
    key: Option<String>,
) -> Interleaving {
    Interleaving {
        events: result.events.clone(),
        first: result
            .first
            .iter()
            .zip(&result.kept)
            .map(|(&index, kept)| run.first[index].said.clone().keeping(kept))
            .collect(),
        threads: run
            .threads
            .iter()
            .map(|steps| steps.iter().map(|drawn| drawn.said.clone()).collect())
            .collect(),
        locks: result.locks,
        line,
        key,
        on,
    }
}

/// Ends the try with `failure` and the interleaving that did it.
fn unwind(failure: Failure, interleaving: Interleaving) -> ! {
    panic::panic_any(Traced(Failure {
        steps: Some(Box::new(Played::Threads(interleaving))),
        ..failure
    }))
}

/// Where an invariant was given, as a failure names its place.
fn place(at: &std::panic::Location<'_>) -> Place {
    Place {
        file: at.file().to_string(),
        line: at.line(),
        column: at.column(),
    }
}

/// A run's parts as they're drawn: steps drawn one after another, as a stateful run's are, each
/// with the part it's in drawn before it, 0 for the first steps, else its thread's number (decision
/// 109); a step drawn for a full part, not kept, nor a thread's step drawn skipped.
struct Parts<S> {
    parts: Vec<Vec<Drawn<S>>>,
    another: f64,
    left: usize,
}

impl<S: 'static> Parts<S> {
    /// No parts drawn yet, of a run on `count` threads or tasks.
    fn new(count: usize) -> Self {
        let average = AVERAGE * (count + 1) as f64;
        Self {
            parts: (0..=count).map(|_| Vec::new()).collect(),
            another: average / (average + 1.0),
            left: LONGEST * (count + 1),
        }
    }

    /// The next step, drawn from `source`, with what the first steps did, `drawing`, when the
    /// steps draw from it: the part it's kept in, or none for a full part or a thread's step drawn
    /// skipped; none at all once the flag says stop.
    fn drawn(
        &mut self,
        steps: &SharedSteps<S>,
        source: &mut Source,
        drawing: Option<&Drawing<'_, S>>,
    ) -> Option<Option<usize>> {
        self.left = self.left.checked_sub(1)?;
        let flag = source.mark();
        if !source.flag(self.another) {
            return None;
        }
        // A step's span is its flag, its part, its pick and its arguments, deleted as one.
        let step = source.open_at(Label::Step, flag);
        let part = source.choice((self.parts.len() - 1) as u64) as usize;
        let drawn = steps.drawn(source, drawing);
        source.close(step);
        if part > 0 && drawn.skipped {
            // A thread's step whose precondition doesn't hold of the drawing state drew nothing,
            // and isn't placed: no schedule takes it, and no failure shows it.
            return Some(None);
        }
        let kept = self.parts[part].len() < LONGEST;
        if kept {
            self.parts[part].push(drawn);
        }
        Some(kept.then_some(part))
    }

    /// The first step drawn last, by its place among the first steps.
    fn last_first(&self) -> Option<(usize, &Drawn<S>)> {
        let first = &self.parts[0];
        first.last().map(|drawn| (first.len() - 1, drawn))
    }

    /// The run these parts are, as drawn so far.
    fn run(&self) -> Threaded<S> {
        let mut parts = self.parts.iter().map(|part| part.to_vec());
        Threaded {
            first: parts.next().unwrap_or_default(),
            threads: parts.collect(),
            lent: None,
        }
    }
}

/// The steps of `run`, drawn into `parts` from the source `lent` has, in the span of the steps:
/// each on `drawing`'s state and handles when the steps draw from what the run has done, and each
/// first step handed to `take` as it's drawn, by its place among the first steps, until `take`
/// says none is taken after it, as when one failed.
async fn drawn_taking<S: 'static>(
    parts: &mut Parts<S>,
    steps: &SharedSteps<S>,
    lent: &Lent,
    drawing: Option<&Drawing<'_, S>>,
    mut take: impl AsyncFnMut(usize, &Drawn<S>) -> bool,
) {
    let _steps = Opened::new(
        lent,
        lent.drawn(|source| {
            let steps = source.open(Label::Steps);
            source.swarming();
            steps
        })
        .flatten(),
    );
    let mut taking = drawing.is_some();
    while let Some(kept) = lent
        .drawn(|source| parts.drawn(steps, source, drawing))
        .flatten()
    {
        if let (true, Some(0), Some((index, drawn))) = (taking, kept, parts.last_first()) {
            taking = take(index, drawn).await;
        }
    }
}

/// The runs, drawn outside a try, as a corpus entry is read again: steps that draw from what the
/// run has done draw on a state the first steps are taken on as they're drawn, on a state of its
/// own, and a thread's are drawn on it too, and not taken. Drawing here can't wait, so an async
/// first step left waiting with no wake ends the taking there, as a failure does, and so does an
/// invariant broken.
fn drawn<S: 'static>(steps: &SharedSteps<S>, count: usize, source: &mut Source) -> Threaded<S> {
    let state = steps.as_it_goes().then(|| (steps.start)());
    let pool = Pool::default();
    let drawing = state.as_ref().map(|state| Drawing { state, pool: &pool });
    let mut parts = Parts::new(count);
    let lent = source.lent_here();
    let take = async |_, drawn: &Drawn<S>| match &drawing {
        Some(drawing) => taken_alone(steps, drawn, drawing),
        None => false,
    };
    now(drawn_taking(
        &mut parts,
        steps,
        &lent,
        drawing.as_ref(),
        take,
    ));
    source.returned(Some(lent));
    parts.run()
}

/// Takes the first step `drawn` on `drawing`'s state outside a try, keeping its handles in its
/// pool: whether a step after it is taken too, as it isn't after one that fails, waits with no
/// wake, or breaks an invariant.
fn taken_alone<S: 'static>(
    steps: &SharedSteps<S>,
    drawn: &Drawn<S>,
    drawing: &Drawing<'_, S>,
) -> bool {
    let mut taking = drawing.pool.taking_polls();
    let job = steps.waiting(drawn, drawing.pool);
    let took = tasks::on_its_own(within(&mut taking, job(drawing.state)));
    let went_on = matches!(took, Some(took) if !matches!(took, Took::Failed(_)));
    went_on
        && caught(|| {
            steps
                .invariants
                .iter()
                .all(|invariant| (invariant.holds)(drawing.state))
        })
        .unwrap_or(false)
}

impl<S: 'static> Domain<Threaded<S>> for Threads<S> {
    fn draw(&self, source: &mut Source) -> Threaded<S> {
        drawn(&self.steps, self.count, source)
    }

    fn draw_for_check(&self, source: &mut Source) -> Threaded<S> {
        drawn_for_check(&self.steps, self.count, source)
    }
}

/// A try's run of `steps` on `count` threads or tasks, for its check: drawn now, or, when a step
/// draws from what the run has done, drawn by the try's first schedule from the try's source.
fn drawn_for_check<S: 'static>(
    steps: &SharedSteps<S>,
    count: usize,
    source: &mut Source,
) -> Threaded<S> {
    if !steps.as_it_goes() {
        return drawn(steps, count, source);
    }
    Threaded {
        first: Vec::new(),
        threads: Vec::new(),
        lent: Some(source.lending()),
    }
}

/// Steps over a shared state, before `.threads(n)` says on how many: on one.
impl<S: 'static> Domain<Threaded<S>> for SharedSteps<S> {
    fn draw(&self, source: &mut Source) -> Threaded<S> {
        drawn(self, 1, source)
    }
}

#[cfg(test)]
mod tests;
