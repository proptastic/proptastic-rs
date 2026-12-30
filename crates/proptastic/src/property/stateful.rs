//! A stateful test, `for_all(steps)`: `.tries`, `.seed`, `.id` and `.via` as on any property, its
//! own `.example([…])` of steps, and `.check()`, whose check is the invariants and the steps' own
//! assertions (decision 32). Unless it says, it makes 500 tries for each step it can take, and at
//! least 1,000 (decision 185).

use std::any::Any;
use std::fmt::Debug;
use std::hash::Hash;

use super::{Begun, Chain, Property, checked};
use crate::checker::{Asynchronous, now};
use crate::exhaustive::MOST;
use crate::how_sure;
use crate::report::ByValue;
use crate::run::Example;
use crate::run::replayed::say;
use crate::search::armed::Armed;
use crate::settings::{Settings, stateful_tries};
use crate::steps::{EveryStepReturns, Run, Steps};
use crate::tla::Spec;
use crate::visiting::Keys;

// These take `&mut self`, so that method lookup, which tries `self` first, finds a plain property's
// `.example(value)` and `.check(|value| …)` before them wherever they apply; a run of steps isn't a
// `SourceForm`, so for steps those don't, and these are found. A property kept in a variable to
// run later is `let mut`.
impl<S: 'static, W> Property<Run<S>, Steps<S, W>> {
    /// Steps to take, in order, before the random tries: each `step("deposit",
    /// ("alice".to_string(), 1_i64))`, its arguments typed exactly as the step takes them, or for
    /// steps of an enum its values, as a failure's `pin it:` line gives them:
    /// `.example([step("open", ()), step("deposit", 5_i64)])`.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers, step, steps};
    ///
    /// let purse = steps(|| 0_i64)
    ///     .step("pay", integers::<i64>().at_least(1).at_most(100), |cents: &mut i64, paid| {
    ///         *cents += paid;
    ///     })
    ///     .step("spend", integers::<i64>().at_least(1).at_most(100), |cents: &mut i64, spent| {
    ///         *cents -= spent;
    ///     })
    ///     .when(|cents| *cents >= 100)
    ///     .invariant("never in debt", |cents| *cents >= 0);
    /// for_all(purse)
    ///     .id("a_purse_spends_only_what_it_holds")
    ///     .example([step("pay", 100_i64), step("spend", 100_i64)])
    ///     .check();
    /// ```
    #[track_caller]
    pub fn example<P: Any>(&mut self, steps: impl IntoIterator<Item = P>) -> Self {
        let run = self.domain.pinned(steps);
        self.examples.push(Example {
            value: run,
            via: None,
        });
        self.taken()
    }

    /// Runs the steps to every state they can reach, in place of random tries, so a pass has
    /// checked them all: `for_all(desk).in_every_state(|desk| desk.snapshot())`. `state` gives all
    /// that the next step depends on, and tells one state from another. From each state it takes
    /// every step there is to take, the states fewest steps in first, so the first failure is in as
    /// few steps as any. The seed draws nothing.
    ///
    /// It's for a small model: one with more states than 100,000 runs visit, or as many as
    /// [`limit`](Self::limit) says, or with states past 50 steps in, fails, saying how far it got.
    /// So does one whose `state` leaves out something the next step depends on, where two runs to a
    /// state are seen to go on differently.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers, steps};
    ///
    /// // Three lamps, each on or off, and never all on: seven states.
    /// let lamps = steps(|| [false; 3])
    ///     .step("press", integers::<usize>().at_most(2), |lamps: &mut [bool; 3], lamp| {
    ///         let on = lamps.iter().filter(|on| **on).count();
    ///         lamps[lamp] = !lamps[lamp] && on < 2;
    ///     })
    ///     .invariant("never all on", |lamps| lamps.contains(&false));
    /// for_all(lamps)
    ///     .id("three_lamps_are_never_all_on")
    ///     .in_every_state(|lamps| *lamps)
    ///     .check();
    /// ```
    pub fn in_every_state<K: Eq + Hash + Debug + 'static>(
        mut self,
        state: impl Fn(&S) -> K + 'static,
    ) -> Self {
        self.domain = self.domain.clone().ending_at(Keys::new(state));
        self
    }

    /// The most runs [`in_every_state`](Self::in_every_state) may take to visit every state, in
    /// place of 100,000: `.in_every_state(…).limit(1_000_000)`. It may take as many again, up to
    /// 100,000, to check that runs to one state go on alike. Each run is taken from the start, so a
    /// model of more states takes longer: a failure that ran out says how many states it reached.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers, steps};
    ///
    /// let dial = steps(|| 0_u32)
    ///     .step("turn", integers::<u32>().at_most(9), |at: &mut u32, by| *at = (*at + by) % 40)
    ///     .invariant("stays on the dial", |at| *at < 40);
    /// for_all(dial)
    ///     .id("a_dial_turns")
    ///     .in_every_state(|at| *at)
    ///     .limit(400_000)
    ///     .check();
    /// ```
    pub fn limit(mut self, runs: u32) -> Self {
        self.limit = Some(runs);
        self
    }

    /// [`in_every_state`](Self::in_every_state) by another name: for all desks, omnistatewise.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, steps};
    ///
    /// let lamp = steps(|| false)
    ///     .step("press", (), |on: &mut bool, ()| *on = !*on);
    /// for_all(lamp).id("a_lamp_is_pressed").omnistatewise(|on| *on).check();
    /// ```
    pub fn omnistatewise<K: Eq + Hash + Debug + 'static>(
        self,
        state: impl Fn(&S) -> K + 'static,
    ) -> Self {
        self.in_every_state(state)
    }

    /// Runs it now: the examples, then the random tries, each a run of steps on a new state. It
    /// panics with the shrunk steps if an invariant breaks or a step fails. Steps with an async
    /// step don't compile here: they're [`Awaits`](crate::Awaits), run by `.check_async().await`.
    ///
    /// ```compile_fail
    /// use proptastic::{for_all, steps};
    ///
    /// let waits = steps(|| 0_u8).step_async("wait", (), async |_: &mut u8, ()| ());
    /// for_all(waits).check();
    /// ```
    ///
    /// # Panics
    ///
    /// When an invariant breaks or a step fails, with the shrunk steps.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers, steps};
    ///
    /// let tally = steps(Vec::<u32>::new)
    ///     .step("push", integers::<u32>().at_most(9), |tally: &mut Vec<u32>, n| tally.push(n))
    ///     .step("clear", (), |tally: &mut Vec<u32>, ()| tally.clear())
    ///     .invariant("never longer than the steps taken", |tally| tally.len() <= 1_000);
    /// for_all(tally).id("a_tally_clears").check();
    /// ```
    #[track_caller]
    pub fn check(&mut self)
    where
        W: EveryStepReturns,
    {
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        if let Err(failure) = self.taken().played(settings) {
            panic!("{failure}");
        }
    }

    /// Runs it as `.check()` does, as a future for the test's runtime to await, which panics with
    /// the same report when it fails: `for_all(steps).check_async().await`.
    #[track_caller]
    pub fn check_async(&mut self) -> impl Future<Output = ()> {
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        // On the heap: a run's future holds every part of the run, and is moved into the
        // runtime's `block_on`, on a test's thread, which may be small.
        Box::pin(checked(self.taken().awaited(settings)))
    }

    /// The stateful test run under `settings` as a future, begun here, its async steps awaited:
    /// how many random tries passed, or what it failed with.
    pub(crate) fn awaited(
        self,
        settings: Result<Settings, String>,
    ) -> impl Future<Output = Result<u32, String>> {
        let mut chain = self.0;
        chain.statefully();
        let steps = chain.domain.ready();
        let begun = chain.begun_visiting(settings);
        let check = steps.map(|steps| Asynchronous::new(async move |run| steps.play(run).await));
        async move {
            chain
                .running::<ByValue>(begun, Armed::taken, check?, None)
                .await
        }
    }

    /// Runs it now against `spec`, in place of `.check()`: after every step, the step taken must be
    /// one the spec allows from the state before it, `does not follow spec Counter sha256:989bea44
    /// (TLA+)`, then `step 4 is not one spec Counter allows: increment()`, what the spec allowed,
    /// what the code did, what differs, and which of the invariants the spec's config names the
    /// state keeps, as TLC says (`PROPTASTIC_TLC`). Then the floor: every action of the spec came
    /// up, or `.unreachable(action, reason)` says why it can't. A pass prints what it followed.
    ///
    /// # Panics
    ///
    /// When a step isn't one the spec allows, an invariant breaks or a step fails, with the shrunk
    /// steps, and when an action of the spec never came up and `.unreachable` doesn't say why.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, spec, steps};
    /// use serde::Serialize;
    ///
    /// #[derive(Serialize)]
    /// struct Counted {
    ///     i: u32,
    /// }
    ///
    /// // Spec Counter counts to 8, so a count past it has left the model.
    /// let counted = spec(
    ///     ("Counter", "tests/models/tla/Counter.dot"),
    ///     |count: &u32| Counted { i: *count },
    ///     |count| *count <= 8,
    /// );
    /// let counter = steps(|| 0_u32)
    ///     .step("increment", (), |count, ()| *count += 1)
    ///     .step("reset", (), |count, ()| *count = 0);
    /// for_all(counter).id("a_counter_follows_its_spec").follows(counted);
    /// ```
    #[track_caller]
    pub fn follows(&mut self, spec: Spec<S>)
    where
        W: EveryStepReturns,
    {
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        match self.taken().spec_followed(settings, &spec) {
            Ok(claim) => say(&claim),
            Err(failure) => panic!("{failure}"),
        }
    }

    /// The stateful test run under `settings` against `spec`: what a pass claims, or what it
    /// failed with.
    pub(crate) fn spec_followed(
        mut self,
        settings: Result<Settings, String>,
        spec: &Spec<S>,
    ) -> Result<String, String> {
        let settings = settings?;
        let (colours, explain) = (settings.colours, settings.explain);
        let replays = settings.token.is_some();
        let steps = self.domain.ready()?;
        if steps.of_values() {
            return Err(
                "proptastic: a spec's actions are steps by name: follow it with \
                        steps(…) and .step(…), not steps_of(…)"
                    .to_string(),
            );
        }
        let unreachable = std::mem::take(&mut self.unreachable);
        let route = spec.route(&settings, unreachable, steps.text())?;
        let steps = steps.watched_by(route.watch());
        self.statefully();
        let check = Asynchronous::new(async |run| steps.play(run).await);
        let begun = self.begun_visiting(Ok(settings));
        let random = now(self.running::<ByValue>(begun, Armed::taken, check, Some(route.floor())))?;
        if replays {
            return Ok(String::new());
        }
        Ok(crate::colour::painted_if(
            colours,
            route.claim(random, explain, &how_sure::POINTED),
        ))
    }

    /// The stateful test run under `settings`: what it failed with, if it did.
    pub(crate) fn played(mut self, settings: Result<Settings, String>) -> Result<(), String> {
        let steps = self.domain.ready()?;
        self.statefully();
        let check = Asynchronous::new(async |run| steps.play(run).await);
        let begun = self.begun_visiting(settings);
        now(self.running::<ByValue>(begun, Armed::taken, check, None)).map(|_| ())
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

impl<S: 'static, W> Chain<Run<S>, Steps<S, W>> {
    /// Marks it a stateful test's, whose tries, unless it says, are 500 for each step it can take,
    /// and at least 1,000 (decision 185): a bug needs its steps in an order, and the tries that
    /// takes grow with the steps there are to pick from.
    fn statefully(&mut self) {
        self.stateful = true;
        let by_default = stateful_tries(self.domain.to_pick_from());
        self.tries.get_or_insert(by_default);
    }

    /// The run begun, visiting every state its steps end at when `.in_every_state(…)` was said.
    fn begun_visiting(&self, settings: Result<Settings, String>) -> Begun {
        let (settings, run) = self.begun(settings)?;
        let places = self.domain.places();
        if self.limit == Some(0) {
            return Err(format!(
                "proptastic: {}: .limit(n) takes at least 1 run: 0",
                run.identity.name
            ));
        }
        if places.is_none() && self.limit.is_some() {
            return Err(format!(
                "proptastic: {}: .limit(…) is how many runs .in_every_state(…) may take to \
                 visit every state: add that, or say how many random runs to make with .tries(…)",
                run.identity.name
            ));
        }
        let most = self.limit.unwrap_or(MOST as u32);
        Ok((settings, run.visiting(places.map(|places| (places, most)))))
    }
}
