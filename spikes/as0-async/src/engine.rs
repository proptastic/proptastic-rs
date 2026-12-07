//! AS1's design, proved small: one engine, written `async`, driven two ways.
//!
//! - `.check(|x| …)` drives it with no runtime at all: each try is a closure that never waits, so
//!   the engine's future is ready on its first poll, under a no-op waker (`now`).
//! - `.check_async(async |x| …).await` is the same future, awaited on the test's own runtime:
//!   `#[tokio::test]` of either flavour, `#[actix_web::test]`, or any other. proptastic starts no
//!   runtime, so there's none to nest, and it depends on none.
//!
//! The engine here is the library's run cut to what the questions need: random tries drawn by the
//! library's own domains from the library's `Source`, a failure shrunk over its choices by
//! replaying them, every candidate a fresh future from the check, and the test's identity read
//! where the chain is called. The library's real run would become this shape: its calls of the
//! check become `.await`s on a `Checker`.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::future::Future;
use std::panic::Location;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use proptastic::{CheckResult, Choices, Domain, IntoDomain, Source};

use crate::tried::{Ended, Outcome, Place, Tried};

/// Starts a property, as the library's `for_all` does.
#[track_caller]
pub fn for_all<T, I: IntoDomain<T>>(domain: I) -> Prop<T, I::Domain> {
    Prop {
        domain: domain.into_domain(),
        tries: 100,
        seed: None,
        timeout: None,
        at: Location::caller(),
        examples: Vec::new(),
    }
}

/// The chain.
pub struct Prop<T, D> {
    domain: D,
    tries: u32,
    seed: Option<u64>,
    timeout: Option<Duration>,
    at: &'static Location<'static>,
    examples: Vec<T>,
}

/// Which test a property runs in, read where the chain is called, on the test's own thread: a
/// future may be polled anywhere, so it's never read inside one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// libtest's name for the test's thread, `as1_tokio::a_property`; `main` in a doctest.
    pub thread: Option<String>,
    pub at: String,
}

/// What a run found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub identity: Identity,
    pub tries: u32,
    pub seed: u64,
    /// How many tries counted each label, as `classify`'s table.
    pub labels: BTreeMap<String, u32>,
    pub failed: Option<Failed>,
}

/// A failure, shrunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    pub counterexample: String,
    pub choices: String,
    pub message: String,
    pub at: Option<Place>,
    pub shrinks: u32,
    pub timed_out: bool,
}

impl<T: Debug, D: Domain<T>> Prop<T, D> {
    pub fn tries(mut self, tries: u32) -> Self {
        self.tries = tries;
        self
    }

    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    pub fn example(mut self, value: T) -> Self {
        self.examples.push(value);
        self
    }

    /// How long a try may take, by the wall clock: one still pending then is dropped, ending at
    /// its last `.await`, and fails the run as stuck.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Runs the property now, as the library's `.check` does: no runtime, no thread.
    #[track_caller]
    pub fn check<R: CheckResult>(self, check: impl FnMut(T) -> R) {
        let ran = self.ran(check);
        if let Some(failed) = &ran.failed {
            panic!("{}", said(&ran, failed));
        }
    }

    /// The run, as `.check` runs it, for tests to look at.
    #[track_caller]
    pub fn ran<R: CheckResult>(self, check: impl FnMut(T) -> R) -> Ran {
        let identity = Identity::here(self.at);
        now(self.run(identity, Synchronous(check)))
    }

    /// Runs the property on the runtime that awaits it. The identity is read here, at the call,
    /// so the future may be polled on any thread.
    #[track_caller]
    pub fn check_async<R: CheckResult>(
        self,
        check: impl AsyncFnMut(T) -> R,
    ) -> impl Future<Output = ()> {
        let ran = self.ran_async(check);
        async move {
            let ran = ran.await;
            if let Some(failed) = &ran.failed {
                panic!("{}", said(&ran, failed));
            }
        }
    }

    /// The run, as `.check_async` runs it, for tests to look at.
    #[track_caller]
    pub fn ran_async<R: CheckResult>(
        self,
        check: impl AsyncFnMut(T) -> R,
    ) -> impl Future<Output = Ran> {
        let identity = Identity::here(self.at);
        let timeout = self.timeout;
        self.run(identity, Asynchronous { check, timeout })
    }

    /// The one engine: examples, random tries, and a failure shrunk.
    async fn run(mut self, identity: Identity, mut checker: impl Checker<T>) -> Ran {
        let seed = self.seed.unwrap_or_else(fresh_seed);
        let mut ran = Ran {
            identity,
            tries: 0,
            seed,
            labels: BTreeMap::new(),
            failed: None,
        };
        for example in std::mem::take(&mut self.examples) {
            let shown = format!("{example:?}");
            let outcome = checker.attempt(example).await;
            if let Some((message, at, timed_out)) = failure(outcome) {
                ran.failed = Some(Failed {
                    counterexample: shown,
                    choices: String::new(),
                    message,
                    at,
                    shrinks: 0,
                    timed_out,
                });
                return ran;
            }
        }
        for attempt in 0..self.tries {
            let mut source = Source::random(mix(seed, attempt));
            let value = self.domain.draw(&mut source);
            let mut outcome = checker.attempt(value).await;
            ran.tries += 1;
            for label in std::mem::take(&mut outcome.labels) {
                *ran.labels.entry(label).or_default() += 1;
            }
            if let Some(failure) = failure(outcome) {
                ran.failed = Some(self.shrunk(&mut checker, source.choices(), failure).await);
                return ran;
            }
        }
        ran
    }

    /// Shrinks a failure over its choices: each candidate replayed, drawn, and checked by a fresh
    /// future from the check, as a future can't be run twice. Greedy passes, simplest first: the
    /// library's shrinker would sit here unchanged but for its `.await`s.
    async fn shrunk(
        &self,
        checker: &mut impl Checker<T>,
        choices: Choices,
        (message, at, timed_out): (String, Option<Place>, bool),
    ) -> Failed {
        let mut best = choices;
        let mut failed = Failed {
            counterexample: String::new(),
            choices: String::new(),
            message,
            at,
            shrinks: 0,
            timed_out,
        };
        while let Some((drawn, (message, at, timed_out))) = self.smaller(checker, &best).await {
            best = drawn;
            failed.message = message;
            failed.at = at;
            failed.timed_out = timed_out;
            failed.shrinks += 1;
        }
        let value = self.domain.draw(&mut Source::replay(&best));
        failed.counterexample = format!("{value:?}");
        failed.choices = best.text().to_string();
        failed
    }
}

impl<T: Debug, D: Domain<T>> Prop<T, D> {
    /// The first candidate simpler than `best` that still fails: its choices, and how it failed.
    async fn smaller(
        &self,
        checker: &mut impl Checker<T>,
        best: &Choices,
    ) -> Option<(Choices, (String, Option<Place>, bool))> {
        for candidate in candidates(best) {
            let mut source = Source::replay(&candidate);
            let value = self.domain.draw(&mut source);
            let drawn = source.choices();
            if !simpler(&drawn, best) {
                continue;
            }
            let failed = failure(checker.attempt(value).await);
            if failed.is_some() {
                return failed.map(|failed| (drawn, failed));
            }
        }
        None
    }
}

impl Identity {
    fn here(at: &'static Location<'static>) -> Self {
        Self {
            thread: std::thread::current().name().map(str::to_string),
            at: format!("{}:{}", at.file(), at.line()),
        }
    }
}

/// How the engine runs one try: the only place sync and async differ.
trait Checker<T> {
    fn attempt(&mut self, value: T) -> impl Future<Output = Outcome<Option<String>>>;
}

struct Synchronous<F>(F);

impl<T, R: CheckResult, F: FnMut(T) -> R> Checker<T> for Synchronous<F> {
    fn attempt(&mut self, value: T) -> impl Future<Output = Outcome<Option<String>>> {
        // Ready on its first poll: a sync check never waits.
        Tried::new(async { (self.0)(value).failure() }, None)
    }
}

struct Asynchronous<F> {
    check: F,
    timeout: Option<Duration>,
}

impl<T, R: CheckResult, F: AsyncFnMut(T) -> R> Checker<T> for Asynchronous<F> {
    fn attempt(&mut self, value: T) -> impl Future<Output = Outcome<Option<String>>> {
        Tried::new(async { (self.check)(value).await.failure() }, self.timeout)
    }
}

/// How a try failed, if it did: its message, its place, and whether its time ran out. A check
/// that returned an `Err` passed as a future, its output the `Err`'s text.
fn failure(outcome: Outcome<Option<String>>) -> Option<(String, Option<Place>, bool)> {
    match outcome.ended {
        Ended::Passed => outcome
            .output
            .flatten()
            .map(|message| (message, None, false)),
        Ended::Failed { message, at } => Some((message, at, false)),
        Ended::TimedOut => Some((
            "the try was still waiting when its time ran out".to_string(),
            None,
            true,
        )),
    }
}

/// Drives a future that never waits: the sync check's engine. Under a no-op waker, as nothing
/// could wake it; one that waits is a bug in proptastic, never the user's.
pub fn now<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    match future.as_mut().poll(&mut cx) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("proptastic: a sync check's run waited, which it never should"),
    }
}

fn said(ran: &Ran, failed: &Failed) -> String {
    let name = ran.identity.thread.as_deref().unwrap_or("a property");
    let at = failed
        .at
        .as_ref()
        .map(|at| format!("\n       failed at: {}:{}:{}", at.file, at.line, at.column))
        .unwrap_or_default();
    format!(
        "{}\n\n{name} failed after {} tries (seed {:#x})\n  counterexample: {}{at}",
        failed.message, ran.tries, ran.seed, failed.counterexample
    )
}

/// Each try's stream, from the run's seed.
fn mix(seed: u64, attempt: u32) -> u64 {
    let mut z = seed ^ (u64::from(attempt) + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn fresh_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

/// Shorter, then smaller choice by choice.
fn simpler(a: &Choices, b: &Choices) -> bool {
    let values = |c: &Choices| c.choices().iter().map(|c| c.value).collect::<Vec<_>>();
    (a.len(), values(a)) < (b.len(), values(b))
}

/// The candidates a pass tries: each choice deleted, then each made 0, halved, and one less.
fn candidates(best: &Choices) -> Vec<Choices> {
    let choices = best.choices();
    let mut out = Vec::new();
    for at in 0..choices.len() {
        let mut fewer = choices.to_vec();
        fewer.remove(at);
        out.push(Choices::from(fewer));
    }
    for at in 0..choices.len() {
        let value = choices[at].value;
        for lower in [0, value / 2, value.saturating_sub(1)] {
            if lower < value {
                let mut changed = choices.to_vec();
                changed[at].value = lower;
                out.push(Choices::from(changed));
            }
        }
    }
    out
}
