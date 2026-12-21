//! proptastic for Rust: properties checked over drawn inputs, a failure shrunk to the smallest
//! input that fails, and a seed to replay it, held to the same contract as the Java edition.
//!
//! # Quick start
//!
//! Add it to your tests, `cargo add proptastic --dev`. A property is a chain inside a plain
//! `#[test]`: [`for_all`] over a [`Domain`], settings, and `.check(…)`, which runs it there and
//! then, so `cargo test` and nextest run it as they run any other test.
//!
//! ```
//! use proptastic::{for_all, integers, lists};
//!
//! // In a `#[test] fn sorting_keeps_every_element()`, the test's name names the property; a
//! // doctest has none, so it names itself.
//! for_all(lists(integers::<i32>()))
//!     .id("sorting_keeps_every_element")
//!     .check(|list| {
//!         let mut sorted = list.clone();
//!         sorted.sort();
//!         assert_eq!(sorted.len(), list.len());
//!     });
//! ```
//!
//! Several draws are a tuple, and a domain of your own draws its parts from a [`Source`]:
//!
//! ```
//! use proptastic::{domain, elements, for_all, integers, lists};
//!
//! // An order line: a product, and how many, drawn in the order written.
//! let lines = domain(|source| {
//!     let product = source.draw(elements(["tea", "cake"]));
//!     let quantity = source.draw(1..=9_u32);
//!     (product, quantity)
//! });
//!
//! for_all((lists(lines), integers::<u32>().at_most(100)))
//!     .id("a_discount_never_raises_the_total")
//!     .tries(50)
//!     .check(|(order, discount)| {
//!         let total: u32 = order.iter().map(|(_, quantity)| quantity).sum();
//!         assert!(total.saturating_sub(discount) <= total);
//!     });
//! ```
//!
//! # Async checks and steps
//!
//! A check that awaits is an async closure, given to `.check_async(async |x| …)` and awaited in the
//! test's own runtime, `#[tokio::test]` or another: proptastic depends on none
//! ([`Property::check_async`]). A stateful test's step that awaits is `.step_async(…)`, or an
//! `async fn` of a `#[step_builder]` trait, and its steps are awaited with
//! `for_all(steps).check_async().await` ([`Steps::step_async`]). Steps over a shared state race on
//! tasks with `for_all(steps).tasks(2)`, the async counterpart of `.threads(2)`: proptastic's own
//! executor plays every schedule of them, switching wherever a task waits ([`Tasks`]). Only the
//! tasks it plays are scheduled: one the code under test starts with `tokio::spawn` runs in the
//! runtime's own order. The `tokio` feature adds `proptastic::tokio`, shims of `tokio::sync`'s
//! types and of `spawn` that the code under test takes under `cfg(proptastic)`, as it takes
//! [`sync`]'s for std's: each operation that awaits is a point, and a task it spawns is played
//! beside the steps' (R41). It's never on by default, and starts no runtime.
//!
//! # Domains
//!
//! Domains draw from choices, whole numbers each with a bound, so a smaller choice draws a simpler
//! value: a [`Domain`] of your own draws from a [`Source`] as these do.
//!
//! The `num-bigint` feature adds integers of any size: `big_integers()`, and
//! `num_bigint::BigInt` by type, `any::<BigInt>()`.
//!
//! # When a property fails
//!
//! A failing property panics with the line of the test it failed on, where its source can be
//! read, and the check's own message, then which property failed and how, the input that failed,
//! the line that pins it as an example, in Rust source, and the command that runs the test again
//! from its seed:
//!
//! ```text
//! ↳ assert!(xs.windows(2).all(|w| w[0] <= w[1]))   sort.rs:19
//! assertion failed: xs.windows(2).all(|w| w[0] <= w[1])
//!
//! sort_keeps_size failed after 2 tries (seed 0x1ba2e4772f7cf8cc)
//!   counterexample: [0, i32::MIN]
//!           pin it: .example(vec![0_i32, i32::MIN])
//!        failed at: tests/sort.rs:19:9
//!            rerun: PROPTASTIC_SEED=0x1ba2e4772f7cf8cc cargo test -p shop --test sort -- --exact sort_keeps_size
//!            saved: target/proptastic/events/sort_keeps_size-1a2b3c4d.json
//! ```
//!
//! A closure's parameter names can't be read when it runs, so the input is shown bare unless its
//! draws are named: [`#[proptastic::property]`](macro@property) beside `#[test]` reads them from
//! the check's pattern as the test is compiled, `|(sku, quantity)|`, and
//! [`.named("sku")`](Domain::named) on a domain gives one a label, which wins. Then the input
//! reads `sku = "AAA-0000", quantity = 0`, and the pin line names each value in a comment,
//! `.example((/* sku */ "AAA-0000".to_string(), /* quantity */ 0_u32))`.
//!
//! On the test's own terminal it's in colour, and plain anywhere else (`PROPTASTIC_COLOR`);
//! `PROPTASTIC_AGENT=1` fences it as data under a verdict and rules for a coding agent.
//!
//! So every value a property checks is a [`SourceForm`](trait@SourceForm): proptastic's own are,
//! and `#[derive(SourceForm)]` makes a struct or an enum of yours one. Another crate's type, which
//! the orphan rule keeps from being one, is written as its domain says, `.written_as(…)`: then
//! the property asks only that it's `Debug` ([`Writes`]).
//!
//! # Settings and files
//!
//! The environment steers a run, never the code's settings alone: `PROPTASTIC_SEED=0x…` replays
//! one (a `.seed(…)` in the code wins over it), `PROPTASTIC_TRIES` sets every property's tries,
//! and a blank variable counts as not set.
//!
//! Each property leaves files for the `proptastic` command and for its next run, in
//! `target/proptastic` in the workspace's target directory, or `PROPTASTIC_DIR`: its line in
//! `properties.json`, its last event, and the input that failed, replayed first next time. Inputs
//! worth trying first are kept in `.proptastic/corpus/` beside the package, which is meant to be
//! committed.
//!
//! # Features
//!
//! Another crate's types are drawn behind a feature named after that crate, as the orphan rule
//! keeps their [`Arbitrary`] and [`SourceForm`](trait@SourceForm) here (E24): `jiff` for
//! `dates::<Date>()`, `times`, `date_times`, `offsets`, `instants::<Timestamp>()` and
//! `durations::<SignedDuration>()`, and each by type, `any::<Date>()`; `rust_decimal` for
//! `decimals()` and `any::<Decimal>()`; and `uuid` for `uuids()` and `any::<Uuid>()`. None is on
//! by default. With none, `instants::<SystemTime>()` and `durations::<Duration>()` draw std's.
//!
//! The `zones` feature adds the `zones` module, region zones as `jiff::tz::TimeZone`s from the
//! contract's list, `proptastic::zones::zones()`, whose transitions are edges in
//! `date_times::<DateTime>().in_zones(zones())`. It turns on `jiff`, and reads every zone's rules
//! from jiff's bundled copy of the tz database, never the system's, so a failure in a region zone
//! names that copy's version, which `Cargo.lock` pins (decisions 91 and 135). `in_zones` is
//! provisional (decision 83); `.in_zones(offsets::<Offset>())` needs only `jiff`.
//!
//! The `paths` feature adds the `paths` module, path text with the names that broke real tools,
//! `..`, `.Git`, `git~1`, `CON.txt`, trailing dots and NFD among them, under a named profile:
//! `proptastic::paths::paths()` and `paths_under(PathProfile::Windows)`. It's a module's feature,
//! not a crate's, and needs no dependency; its words are provisional (decision 120, E32).

// On docs.rs (`--cfg docsrs`, nightly): an item only some systems or features have says which.
#![cfg_attr(docsrs, feature(doc_cfg))]
// The examples compile without a warning, as a reader copying one would want: an example's
// struct may leave a field unread, and `cfg(proptastic)` is the reader's own.
#![doc(test(attr(deny(warnings), allow(dead_code, unexpected_cfgs))))]

// The derives name the library as `::proptastic`, which its own tests use them by too.
extern crate self as proptastic;

mod agent;
mod arbitrary;
mod argument;
mod attempt;
mod binary;
mod bug;
// The engine the date and time domains draw by; its words come with the date types' features.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the date domains, which draw by it, come in the next slice"
    )
)]
mod calendar;
mod checker;
mod colour;
mod coverage;
mod domain;
pub mod domains;
mod exhaustive;
mod explain;
mod files;
mod following;
mod form;
mod found;
mod handles;
mod health;
mod how_sure;
mod identity;
pub mod internet;
pub mod json;
mod laws;
mod log;
mod model;
pub mod models;
mod mutations;
#[cfg(feature = "paths")]
#[cfg_attr(docsrs, doc(cfg(feature = "paths")))]
pub mod paths;
mod place;
mod property;
mod report;
mod rerun;
mod run;
mod search;
#[cfg(feature = "serials")]
#[cfg_attr(docsrs, doc(cfg(feature = "serials")))]
pub mod serials;
mod settings;
mod shares;
mod shrink;
mod shrinking;
mod source;
mod source_form;
mod source_line;
mod spans;
mod splittable;
mod statistics;
mod steps;
mod stuck;
pub mod sync;
mod targeting;
mod threads;
mod tla;
#[cfg(feature = "tokio")]
#[cfg_attr(docsrs, doc(cfg(feature = "tokio")))]
pub mod tokio;
mod typed;
#[cfg(feature = "zones")]
#[cfg_attr(docsrs, doc(cfg(feature = "zones")))]
pub mod zones;

#[doc(hidden)]
pub use arbitrary::Variant;
pub use arbitrary::{Arbitrary, ByType, Field, Parts, any};
#[doc(hidden)]
pub use argument::Drawing;
pub use argument::{Argument, FromState, from_state};
pub use attempt::{CheckResult, assume};
pub use domain::{Domain, IntoDomain, Writes};
pub use domains::IntoExcluding;
#[cfg(feature = "num-bigint")]
pub use domains::big_integers;
#[cfg(feature = "rust_decimal")]
pub use domains::decimals;
#[cfg(feature = "uuid")]
pub use domains::uuids;
pub use domains::{
    alphabets, at_least, at_most, booleans, bytes, domain, domain_of, doubles, durations, elements,
    floats, greater_than, ibans, instants, integers, isbns, isins, less_than, lists, luhn_numbers,
    maps, numerals, one_of, optionals, sets, strings, weighted,
};
#[cfg(feature = "jiff")]
pub use domains::{date_times, dates, offsets, times};
#[doc(hidden)]
pub use explain::Apart;
pub use form::Form;
#[doc(hidden)]
pub use handles::Pool;
pub use handles::{Handles, Kept, handle, handles};
pub use json::Set;
pub use model::{LeanModel, Model, command, lean};
#[doc(hidden)]
pub use property::DrawNames;
pub use property::{Property, for_all};
pub use proptastic_files::choices::{Choice, Choices};
/// Derives [`Arbitrary`](trait@Arbitrary) for a struct or an enum, and a field token for each of a
/// struct's fields, `Trade::QUANTITY`, for [`Any::with`](domains::Any::with).
pub use proptastic_macros::Arbitrary;
/// Derives [`SourceForm`](trait@SourceForm) for a struct or an enum: written as its literal.
pub use proptastic_macros::SourceForm;
/// Names a test's draws by its check closure's pattern, read as the test is compiled, since a
/// closure's parameter names can't be read when it runs (E8, decision 141). It goes beside
/// `#[test]`. A failure then names each draw where it names one: the counterexample line,
/// `sku = "AAA-0000", quantity = 0`; `fails for any`; the sizes table; the event the CLI reads;
/// and the pin line, `.example((/* sku */ "AAA-0000".to_string(), /* quantity */ 0_u32))`.
///
/// `.check(|sku| …)` names its one draw; `.check(|(sku, quantity)| …)` each part of a tuple of
/// draws; a part that isn't a plain name, `_` or `&x`, names nothing, nor does a pattern whose
/// parts aren't one for each draw. A `.named(…)` label on a draw's domain wins over the
/// attribute's name. It changes nothing but the names: each `.check(…)` is the same call, so ids,
/// streams and seeds are as they were, and a test's other `.check(…)` calls are left alone.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, integers, strings};
///
/// #[proptastic::property]
/// fn a_line_keeps_its_sku() {
///     for_all((strings(), integers::<u32>().at_most(99)))
///         .id("a_line_keeps_its_sku")
///         .check(|(sku, quantity)| assert!(quantity < 100 || sku.is_empty()));
/// }
/// # a_line_keeps_its_sku();
/// ```
///
/// It takes no arguments:
///
/// ```compile_fail
/// #[proptastic::property(sku)]
/// fn named_by_hand() {}
/// ```
///
/// And goes on a function:
///
/// ```compile_fail
/// #[proptastic::property]
/// struct Line;
/// ```
pub use proptastic_macros::property;
/// Makes typed steps of a trait's methods (decisions 38 and 105): on `trait Banking`, it writes
/// `BankingSteps` beside it, the steps, with a method for each of the trait's that takes an
/// [`Argument`] for each of its arguments, a domain or `from_state(…)`, and calls it on the state;
/// and `banking_step`, a function for each step that pins it, as a failure's `pin it:` line writes
/// it, `.example([withdraw(…), …])`, noted with the `use` it needs; `BankingStep` has the same
/// functions, `BankingStep::withdraw(…)`. A step renamed, or whose arguments change, then breaks
/// its test and its pins when they compile, not when they run. Steps written by hand, [`steps`],
/// are as good, and mix with these.
///
/// Each method without a body that takes `&mut self` or `&self` is a step, its arguments drawn and
/// shrunk exactly as the same step written by hand; one that returns `Result<(), E>` threw when it
/// returns an `Err`, as a step by hand does. `BankingSteps` has `.when(…)`, `.invariant(…)`,
/// `.show()`, `.step(…)` and `.step_async(…)` as [`Steps`] has, and `for_all(…)` takes it.
///
/// An `async fn` is a step the run awaits, as [`Steps::step_async`] is: the steps are then
/// `BankingSteps<S, Awaits>`, run by `for_all(…).check_async().await`, and pinned as a step that
/// returns is. Neither the state nor a step's future need be `Send`, so the trait needs no `Send`
/// bound on its futures.
///
/// `#[handle("account")]` marks [`handles`]: on a method, the step keeps what it returns; on an
/// argument, the step draws one the run kept, and its method takes no domain for it. Then
/// `banking_step` and `BankingStep` have a reference for each name, `account(1)`, which their pins
/// take where a step drew one: `.example([open(), deposit(account(1), 1_i64)])`. A name that isn't
/// a word a number can follow, is a keyword or a step's, or has two types, is a compile error.
///
/// # Examples
///
/// ```
/// use proptastic::{elements, for_all, integers, step_builder};
/// use std::collections::BTreeMap;
///
/// #[step_builder]
/// trait Banking {
///     fn deposit(&mut self, to: String, amount: i64);
///     fn withdraw(&mut self, from: String, amount: i64);
/// }
///
/// #[derive(Debug, Default)]
/// struct Accounts {
///     balances: BTreeMap<String, i64>,
/// }
///
/// impl Banking for Accounts {
///     fn deposit(&mut self, to: String, amount: i64) {
///         *self.balances.entry(to).or_default() += amount;
///     }
///
///     fn withdraw(&mut self, from: String, amount: i64) {
///         let balance = self.balances.entry(from).or_default();
///         if *balance >= amount {
///             *balance -= amount;
///         }
///     }
/// }
///
/// use banking_step::*;
///
/// let people = || elements(["alice".to_string(), "bob".to_string()]);
/// let amounts = || integers::<i64>().at_least(1).at_most(100);
/// let bank = BankingSteps::steps(Accounts::default)
///     .deposit(people(), amounts())
///     .withdraw(people(), amounts())
///     .invariant("no balance below zero", |bank| bank.balances.values().all(|b| *b >= 0));
/// for_all(bank)
///     .id("no_balance_goes_below_zero")
///     .example([deposit("alice".to_string(), 5), withdraw("alice".to_string(), 9)])
///     .check();
/// ```
///
/// With handles:
///
/// ```
/// use proptastic::{for_all, integers, step_builder};
///
/// #[step_builder]
/// trait Branching {
///     #[handle("account")]
///     fn open(&mut self) -> usize;
///     fn deposit(&mut self, #[handle("account")] account: usize, amount: i64);
/// }
///
/// #[derive(Debug, Default)]
/// struct Branch {
///     balances: Vec<i64>,
/// }
///
/// impl Branching for Branch {
///     fn open(&mut self) -> usize {
///         self.balances.push(0);
///         self.balances.len() - 1
///     }
///
///     fn deposit(&mut self, account: usize, amount: i64) {
///         self.balances[account] += amount;
///     }
/// }
///
/// use branching_step::*;
///
/// let branch = BranchingSteps::steps(Branch::default)
///     .open()
///     .deposit(integers::<i64>().at_least(1).at_most(100))
///     .invariant("no balance below zero", |branch| branch.balances.iter().all(|b| *b >= 0));
/// for_all(branch)
///     .id("deposits_keep_balances_up")
///     .example([open(), deposit(account(1), 5)])
///     .check();
/// ```
///
/// With async steps, over a service whose methods await:
///
/// ```
/// use proptastic::{for_all, integers, step_builder};
///
/// #[step_builder]
/// trait Counting {
///     async fn add(&mut self, amount: u32);
/// }
///
/// #[derive(Debug, Default)]
/// struct Counter {
///     total: u64,
/// }
///
/// impl Counting for Counter {
///     async fn add(&mut self, amount: u32) {
///         std::future::ready(()).await;
///         self.total += u64::from(amount);
///     }
/// }
///
/// use counting_step::*;
///
/// let counter = CountingSteps::steps(Counter::default)
///     .add(integers::<u32>().at_most(9))
///     .invariant("the total is small", |counter| counter.total < 1_000);
/// # let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
/// # runtime.block_on(async {
/// for_all(counter)
///     .id("a_counter_adds_up")
///     .example([add(5)])
///     .check_async()
///     .await;
/// # });
/// ```
///
/// A method that can't be a step is a compile error at its tokens, saying why: one that's generic,
/// takes more than six arguments or borrows one (`&str`; a step's arguments are drawn, so each is
/// owned), takes `self` by value, is `unsafe`, or is named as one of `BankingSteps`' own methods
/// (`steps`, `step`, `step_async`, `when`, `invariant`, `show`); and a generic trait, or one with
/// no step.
///
/// ```compile_fail
/// # use proptastic::step_builder;
/// #[step_builder]
/// trait Greeting {
///     fn greet(&mut self, name: &str);
/// }
/// ```
///
/// A pin of a step that was renamed doesn't compile:
///
/// ```compile_fail,E0599
/// # use proptastic::step_builder;
/// #[step_builder]
/// trait Banking {
///     fn pay_in(&mut self, amount: i64);
/// }
///
/// let pin = BankingStep::deposit(1);
/// ```
///
/// Nor does a handles' name that isn't a word a number can follow:
///
/// ```compile_fail
/// # use proptastic::step_builder;
/// #[step_builder]
/// trait Branching {
///     #[handle("account1")]
///     fn open(&mut self) -> u64;
/// }
/// ```
pub use proptastic_macros::step_builder;
pub use source::Source;
#[doc(hidden)]
pub use source_form::Plain;
pub use source_form::SourceForm;
#[doc(hidden)]
pub use source_form::unnamed_shape;
pub use statistics::{classify, require};
#[doc(hidden)]
pub use steps::EveryStepReturns;
pub use steps::{Awaits, Returns, Run, Step, Steps, step, steps, steps_of};
pub use sync::{lock, lock_of};
pub use targeting::{Score, target};
pub use threads::{
    Part, SharedSteps, Tasks, Threaded, Threads, first, record, shared_steps, task, thread,
};
pub use tla::{Spec, SpecGraph, spec};
