//! Steps on threads, `for_all(steps).threads(n)`: `.tries`, `.seed`, `.id` and `.via` as on any
//! property, its own `.example([…])` of a `thread(…)` for each thread, and `.check()`, which prints
//! what a pass searched and how sure it is (decisions 39, 40 and 41). Steps on tasks,
//! `for_all(steps).tasks(n)`, the same, with a `task(…)` for each task, and `.check_async()`
//! besides (R38).

use std::cell::RefCell;

use super::{Chain, Property};
use crate::checker::{Deadlined, now};
use crate::how_sure::{self, Pointed, Unit};
use crate::report::{ByValue, WIDTH_BY_DEFAULT};
use crate::run::Example;
use crate::run::replayed::say;
use crate::search::armed::Armed;
use crate::settings::Settings;
use crate::stuck;
use crate::threads::tasks::alone;
use crate::threads::{Mode, Part, Searched, SharedSteps, Tasks, Threaded, Threads};

impl<S: Send + Sync + 'static> Property<Threaded<S>, SharedSteps<S>> {
    /// Runs the steps on `count` threads sharing one state, from 1 to 8: each try's steps are
    /// drawn for each thread, and some to take first, on one thread, then run on every schedule
    /// with at most 2 preemptions, fewest first, up to 1,000 a try. Only one thread runs at a time,
    /// and proptastic switches only before each step and each [`lock`](crate::lock).
    ///
    /// # Panics
    ///
    /// When `count` isn't 1 to 8, or a step is async, which only `.tasks(n)` awaits.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::atomic::{AtomicU32, Ordering};
    ///
    /// use proptastic::{for_all, shared_steps};
    ///
    /// let counter = shared_steps(|| AtomicU32::new(0))
    ///     .step("add", (), |count, ()| {
    ///         count.fetch_add(1, Ordering::SeqCst);
    ///     })
    ///     .invariant("counts no further than it was asked", |count| {
    ///         count.load(Ordering::SeqCst) < 1_000
    ///     });
    /// for_all(counter).threads(2).id("adds_on_two_threads").tries(10).check();
    /// ```
    #[track_caller]
    pub fn threads(self, count: usize) -> Property<Threaded<S>, Threads<S>> {
        let chain = self.0;
        let threads =
            Threads::new(chain.domain, count).unwrap_or_else(|refused| panic!("{refused}"));
        Property(Chain {
            domain: threads,
            examples: chain.examples,
            abc_examples: Vec::new(),
            abc_last: false,
            tries: chain.tries,
            seed: chain.seed,
            id: chain.id,
            allowed: chain.allowed,
            exhaustively: chain.exhaustively,
            limit: chain.limit,
            stateful: true,
            threaded: true,
            unreachable: chain.unreachable,
            names: Vec::new(),
            at: chain.at,
        })
    }
}

// As a stateful test's, these take `&mut self`, so that method lookup finds a plain property's
// `.example(value)` and `.check(|value| …)` first wherever they apply; a run on threads isn't a
// `SourceForm`, so these are found.
impl<S: Send + Sync + 'static> Property<Threaded<S>, Threads<S>> {
    /// Each thread's steps, before the random tries, as a failure's `pin it:` line gives them: a
    /// `thread(…)` for each thread, after a `first(…)` of the steps taken before the threads, if
    /// any: `.example([thread([step("withdraw", 60_i64)]), thread([step("withdraw", 60_i64)])])`.
    /// Every schedule is tried, as for a drawn try.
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
    ///     .id("withdrawals_on_two_threads")
    ///     .example([
    ///         first([step("deposit", 100_i64)]),
    ///         thread([step("withdraw", 60_i64)]),
    ///         thread([step("withdraw", 60_i64)]),
    ///     ])
    ///     .tries(10)
    ///     .check();
    /// ```
    #[track_caller]
    pub fn example(&mut self, parts: impl IntoIterator<Item = Part>) -> Self {
        let run = self.domain.pinned(parts.into_iter().collect());
        self.examples.push(Example {
            value: run,
            via: None,
        });
        self.taken()
    }

    /// Runs it now: the examples, then the random tries, each on every schedule within the bound.
    /// It panics with the shrunk steps and their interleaving if a schedule goes wrong; a pass
    /// prints what it searched and checked, and how sure it is.
    ///
    /// # Panics
    ///
    /// When a schedule goes wrong, with the shrunk steps and their interleaving.
    #[track_caller]
    pub fn check(&mut self) {
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        match self.taken().played(settings, &how_sure::POINTED) {
            Ok(claim) => say(&claim),
            Err(failure) => panic!("{failure}"),
        }
    }

    /// Runs it now, as [`check`](Self::check) does, and checks each step's answer against a model
    /// too: some order of the steps, one at a time on a state `model` gives, must end every step as
    /// it ended on the code. The model is of the state's own type, plain and with no locks, as only
    /// one thread uses it, so the state is a trait's object, `Box<dyn Tickets>`, that both the code
    /// and the model are. It finds what the threads can't: a step that's wrong on one thread as
    /// well.
    ///
    /// Only the steps' answers are compared with the model's, so a step has to
    /// [`record`](crate::record) what it saw.
    ///
    /// # Panics
    ///
    /// When a schedule goes wrong, or its answers aren't the model's, with the shrunk steps and
    /// their interleaving.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::atomic::{AtomicU64, Ordering};
    ///
    /// use proptastic::{for_all, record, shared_steps};
    ///
    /// trait Tickets: Send + Sync {
    ///     fn sell(&self) -> u64;
    /// }
    ///
    /// struct Booth(std::sync::Mutex<u64>);
    ///
    /// impl Tickets for Booth {
    ///     fn sell(&self) -> u64 {
    ///         let mut sold = self.0.lock().unwrap();
    ///         *sold += 1;
    ///         *sold
    ///     }
    /// }
    ///
    /// /// The model: only one thread uses it, so it needs no lock.
    /// struct Tally(AtomicU64);
    ///
    /// impl Tickets for Tally {
    ///     fn sell(&self) -> u64 {
    ///         self.0.store(self.0.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
    ///         self.0.load(Ordering::Relaxed)
    ///     }
    /// }
    ///
    /// let booth = shared_steps(|| Box::new(Booth(0.into())) as Box<dyn Tickets>)
    ///     .step("sell", (), |tickets, ()| record(tickets.sell()));
    /// for_all(booth)
    ///     .threads(2)
    ///     .id("sells_as_a_tally_does")
    ///     .tries(10)
    ///     .follows(|| Box::new(Tally(0.into())));
    /// ```
    #[track_caller]
    pub fn follows(&mut self, model: impl Fn() -> S + 'static) {
        self.taken().following(model).check();
    }

    /// This property, its steps following `model`.
    pub(crate) fn following(mut self, model: impl Fn() -> S + 'static) -> Self {
        self.domain = self.domain.clone().following(model);
        self
    }

    /// The steps on threads run under `settings`: what a pass claims and how sure it is, pointing
    /// to the guide unless `pointed` says it has been; or what it failed with.
    pub(crate) fn played(
        self,
        settings: Result<Settings, String>,
        pointed: &Pointed,
    ) -> Result<String, String> {
        let width = settings
            .as_ref()
            .map_or(WIDTH_BY_DEFAULT, |settings| settings.width);
        let colours = settings.as_ref().is_ok_and(|settings| settings.colours);
        let explain = settings.as_ref().is_ok_and(|settings| settings.explain);
        let replays = settings
            .as_ref()
            .is_ok_and(|settings| settings.token.is_some());
        let threads = self.domain.ready()?.wide(width);
        let searched = RefCell::new(Searched::default());
        let random = self.ran(settings, |run| {
            threads.play(run, &mut searched.borrow_mut());
        })?;
        if replays {
            return Ok(String::new());
        }
        let claim = threads.claim(&searched.borrow());
        let told = how_sure::told(random, Unit::ThreadedRuns, explain, pointed);
        Ok(crate::colour::painted_if(colours, format!("{claim}{told}")))
    }

    /// This property, moved out of `self`, which keeps its steps and nothing more.
    fn taken(&mut self) -> Self {
        Property(Chain {
            domain: self.domain.clone(),
            examples: std::mem::take(&mut self.examples),
            abc_examples: Vec::new(),
            abc_last: false,
            tries: self.tries,
            seed: self.seed,
            id: self.id.take(),
            allowed: std::mem::take(&mut self.allowed),
            exhaustively: self.exhaustively,
            limit: self.limit,
            stateful: self.stateful,
            threaded: self.threaded,
            unreachable: std::mem::take(&mut self.unreachable),
            names: Vec::new(),
            at: self.at,
        })
    }
}

impl<S: 'static> Property<Threaded<S>, SharedSteps<S>> {
    /// Runs the steps on `count` tasks sharing one state, from 1 to 8, the async counterpart of
    /// [`threads`](Self::threads): each try's steps are drawn for each task, and some to take
    /// first, then played on every schedule with at most 2 preemptions, fewest first, up to 1,000 a
    /// try, by proptastic's own executor. It polls one task at a time, on one thread, so the state
    /// needs neither `Send` nor `Sync`, and switches wherever a task waits, at an `.await` that
    /// isn't ready, and between two of a task's steps. A task the code under test starts with
    /// `tokio::spawn` isn't one of them: it runs in the runtime's own order. Code that takes the
    /// `tokio` feature's shims under `cfg(proptastic)` has a point before each of `tokio::sync`'s
    /// operations that await, and the tasks it spawns played beside the steps'.
    ///
    /// # Panics
    ///
    /// When `count` isn't 1 to 8.
    #[track_caller]
    pub fn tasks(self, count: usize) -> Property<Threaded<S>, Tasks<S>> {
        let chain = self.0;
        let tasks = Tasks::new(chain.domain, count).unwrap_or_else(|refused| panic!("{refused}"));
        Property(Chain {
            domain: tasks,
            examples: chain.examples,
            abc_examples: Vec::new(),
            abc_last: false,
            tries: chain.tries,
            seed: chain.seed,
            id: chain.id,
            allowed: chain.allowed,
            exhaustively: chain.exhaustively,
            limit: chain.limit,
            stateful: true,
            threaded: true,
            unreachable: chain.unreachable,
            names: Vec::new(),
            at: chain.at,
        })
    }
}

impl<S: 'static> Property<Threaded<S>, Tasks<S>> {
    /// Each task's steps, before the random tries, as a failure's `pin it:` line gives them: a
    /// `task(…)` for each task, after a `first(…)` of the steps taken before the tasks, if any:
    /// `.example([task([step("add", ())]), task([step("add", ())])])`. Every schedule is played,
    /// as for a drawn try.
    #[track_caller]
    pub fn example(&mut self, parts: impl IntoIterator<Item = Part>) -> Self {
        let run = self.domain.pinned(parts.into_iter().collect());
        self.examples.push(Example {
            value: run,
            via: None,
        });
        self.taken()
    }

    /// Runs it now, with no runtime: the examples, then the random tries, each on every schedule
    /// within the bound, the tasks played alone, so every wake is their own and a point where none
    /// can go on is a deadlock. A step may await what needs no runtime, as `tokio::sync`'s locks,
    /// channels and `Notify` do; one awaiting a runtime's timers or IO, or a test already inside a
    /// runtime, as a `#[tokio::test]` is, takes [`check_async`](Self::check_async): there tokio
    /// defers wakes past anything `.check()` sees, so it refuses the check when it notices one, a
    /// task left waiting that goes on when polled again, or one waking itself with no end, and a
    /// deadlock it can't tell from one says so. It panics with the shrunk steps and their
    /// interleaving if a schedule goes wrong; a pass prints what it searched and checked, and how
    /// sure it is.
    ///
    /// # Panics
    ///
    /// When a schedule goes wrong, with the shrunk steps and their interleaving, and when it
    /// notices a runtime's deferred wake, as above.
    #[track_caller]
    pub fn check(&mut self) {
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        match self.taken().played(settings, &how_sure::POINTED) {
            Ok(claim) => say(&claim),
            Err(failure) => panic!("{failure}"),
        }
    }

    /// Runs it as [`check`](Self::check) does, as a future for the test's runtime to await: the
    /// tasks played within it, so a step may await its timers, IO and actors, and a play still
    /// waiting after 10 seconds is dropped and fails as stuck.
    ///
    /// # Panics
    ///
    /// The future panics when a schedule goes wrong or a play is stuck, with the shrunk steps and
    /// their interleaving.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// use proptastic::{for_all, shared_steps};
    ///
    /// # let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    /// # runtime.block_on(async {
    /// let counter = shared_steps(|| Rc::new(tokio::sync::Mutex::new(0_u32)))
    ///     .step_async("add", (), async |count: &Rc<tokio::sync::Mutex<u32>>, ()| {
    ///         *count.lock().await += 1;
    ///     });
    /// for_all(counter).tasks(2).id("adds_on_a_runtime").tries(5).check_async().await;
    /// # });
    /// ```
    #[track_caller]
    pub fn check_async(&mut self) -> impl Future<Output = ()> {
        self.taken().checked()
    }

    /// The steps run within the runtime that awaits this, printing what a pass claims.
    fn checked(self) -> impl Future<Output = ()> {
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        let awaited = self.awaited(settings, &how_sure::POINTED);
        // On the heap: a run's future holds every part of the run, and a test's thread may be
        // small.
        Box::pin(async move {
            match awaited.await {
                Ok(claim) => say(&claim),
                Err(failure) => panic!("{failure}"),
            }
        })
    }

    /// Runs it now, as [`check`](Self::check) does, and checks each step's answer against a model
    /// too, as [steps on threads](Property#method.follows) do: some order of the steps, one at a
    /// time on a state `model` gives, must end every step as it ended on the code.
    ///
    /// # Panics
    ///
    /// When [`check`](Self::check) does, and when the steps' answers aren't the model's.
    #[track_caller]
    pub fn follows(&mut self, model: impl Fn() -> S + 'static) {
        self.taken().following(model).check();
    }

    /// Runs it as [`follows`](Self::follows) does, as a future for the test's runtime to await, as
    /// [`check_async`](Self::check_async) is.
    ///
    /// # Panics
    ///
    /// The future panics when [`check_async`](Self::check_async)'s does, and when the steps'
    /// answers aren't the model's.
    #[track_caller]
    pub fn follows_async(&mut self, model: impl Fn() -> S + 'static) -> impl Future<Output = ()> {
        self.taken().following(model).checked()
    }

    /// This property, its steps following `model`.
    pub(crate) fn following(mut self, model: impl Fn() -> S + 'static) -> Self {
        self.domain = self.domain.clone().following(model);
        self
    }

    /// The steps on tasks run under `settings`, played alone: what a pass claims and how sure it
    /// is, pointing to the guide unless `pointed` says it has been; or what it failed with.
    pub(crate) fn played(
        self,
        settings: Result<Settings, String>,
        pointed: &Pointed,
    ) -> Result<String, String> {
        let said = Said::of(&settings);
        let tasks = self.domain.ready()?.wide(said.width);
        let searched = RefCell::new(Searched::default());
        alone::begun();
        let random = self.ran(settings, |run| {
            let bound = now(tasks.play(run, Mode::Alone));
            searched.borrow_mut().add(bound);
        });
        if alone::late() {
            return Err(alone::REFUSED.to_string());
        }
        Ok(said.claimed(tasks.claim(&searched.borrow()), random?, pointed))
    }

    /// The steps on tasks run under `settings` as a future, begun here, played within the runtime
    /// that awaits it: what a pass claims, or what it failed with.
    pub(crate) fn awaited<'p>(
        self,
        settings: Result<Settings, String>,
        pointed: &'p Pointed,
    ) -> impl Future<Output = Result<String, String>> + 'p
    where
        S: 'p,
    {
        let said = Said::of(&settings);
        let mut chain = self.0;
        let tasks = chain.domain.ready().map(|tasks| tasks.wide(said.width));
        let begun = chain.begun(settings);
        let mode = Mode::Within(stuck::wait());
        async move {
            let tasks = tasks?;
            let searched = RefCell::new(Searched::default());
            let check = Deadlined(async |run| {
                // On the heap: a try's play holds every schedule's parts, and the test's thread
                // may be small.
                let bound = Box::pin(tasks.play(run, mode)).await;
                searched.borrow_mut().add(bound);
            });
            let random = chain
                .running::<ByValue>(begun, Armed::taken, check, None)
                .await?;
            Ok(said.claimed(tasks.claim(&searched.borrow()), random, pointed))
        }
    }

    /// This property, moved out of `self`, which keeps its steps and nothing more.
    fn taken(&mut self) -> Self {
        Property(Chain {
            domain: self.domain.clone(),
            examples: std::mem::take(&mut self.examples),
            abc_examples: Vec::new(),
            abc_last: false,
            tries: self.tries,
            seed: self.seed,
            id: self.id.take(),
            allowed: std::mem::take(&mut self.allowed),
            exhaustively: self.exhaustively,
            limit: self.limit,
            stateful: self.stateful,
            threaded: self.threaded,
            unreachable: std::mem::take(&mut self.unreachable),
            names: Vec::new(),
            at: self.at,
        })
    }
}

/// How a pass of steps on tasks is said, as the settings say: how wide, whether in colour, and
/// whether how sure it is is explained.
struct Said {
    width: usize,
    colours: bool,
    explain: bool,
    /// Whether it runs a replay token's one input, which claims nothing.
    replays: bool,
}

impl Said {
    fn of(settings: &Result<Settings, String>) -> Self {
        let settings = settings.as_ref().ok();
        Self {
            width: settings.map_or(WIDTH_BY_DEFAULT, |settings| settings.width),
            colours: settings.is_some_and(|settings| settings.colours),
            explain: settings.is_some_and(|settings| settings.explain),
            replays: settings.is_some_and(|settings| settings.token.is_some()),
        }
    }

    /// `claim`, then how sure `random` passing runs make it; nothing after a replay.
    fn claimed(&self, claim: String, random: u32, pointed: &Pointed) -> String {
        if self.replays {
            return String::new();
        }
        let told = how_sure::told(random, Unit::ThreadedRuns, self.explain, pointed);
        crate::colour::painted_if(self.colours, format!("{claim}{told}"))
    }
}
