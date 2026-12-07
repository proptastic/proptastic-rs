//! Steps on threads, `for_all(steps).threads(n)`: `.tries`, `.seed`, `.id` and `.via` as on any
//! property, its own `.example([…])` of a `thread(…)` for each thread, and `.check()`, which prints
//! what a pass searched and how sure it is (decisions 39, 40 and 41).

use std::cell::RefCell;

use super::{Chain, Property};
use crate::how_sure::{self, Pointed, Unit};
use crate::report::WIDTH_BY_DEFAULT;
use crate::run::Example;
use crate::settings::Settings;
use crate::threads::{Part, Searched, SharedSteps, Threaded, Threads};

impl<S: Send + Sync + 'static> Property<Threaded<S>, SharedSteps<S>> {
    /// Runs the steps on `count` threads sharing one state, from 1 to 8: each try's steps are
    /// drawn for each thread, and some to take first, on one thread, then run on every schedule
    /// with at most 2 preemptions, fewest first, up to 1,000 a try. Only one thread runs at a time,
    /// and proptastic switches only before each step and each [`lock`](crate::lock).
    #[track_caller]
    pub fn threads(self, count: usize) -> Property<Threaded<S>, Threads<S>> {
        let chain = self.0;
        let threads =
            Threads::new(chain.domain, count).unwrap_or_else(|refused| panic!("{refused}"));
        Property(Chain {
            domain: threads,
            examples: chain.examples,
            tries: chain.tries,
            seed: chain.seed,
            id: chain.id,
            allowed: chain.allowed,
            exhaustively: chain.exhaustively,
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
    #[track_caller]
    pub fn check(&mut self) {
        let settings = Settings::from_env().map_err(|refused| self.reseeded(refused));
        match self.taken().played(settings, &how_sure::POINTED) {
            Ok(claim) => println!("{claim}"),
            Err(failure) => panic!("{failure}"),
        }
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
        let threads = self.domain.ready()?.wide(width);
        let searched = RefCell::new(Searched::default());
        let random = self.ran(settings, |run| {
            threads.play(run, &mut searched.borrow_mut());
        })?;
        let claim = threads.claim(&searched.borrow());
        let told = how_sure::told(random, Unit::ThreadedRuns, explain, pointed);
        Ok(crate::colour::painted_if(colours, format!("{claim}{told}")))
    }

    /// This property, moved out of `self`, which keeps its steps and nothing more.
    fn taken(&mut self) -> Self {
        Property(Chain {
            domain: self.domain.clone(),
            examples: std::mem::take(&mut self.examples),
            tries: self.tries,
            seed: self.seed,
            id: self.id.take(),
            allowed: std::mem::take(&mut self.allowed),
            exhaustively: self.exhaustively,
            stateful: self.stateful,
            threaded: self.threaded,
            unreachable: std::mem::take(&mut self.unreachable),
            names: Vec::new(),
            at: self.at,
        })
    }
}
