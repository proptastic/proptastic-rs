//! proptastic for Rust: properties checked over drawn inputs, a failure shrunk to the smallest
//! input that fails, and a seed to replay it, held to the same contract as the Java edition.
//!
//! A property is a chain inside a plain `#[test]`: [`for_all`] over a [`Domain`], settings, and
//! `.check(…)`, which runs it there and then.
//!
//! ```
//! use proptastic::{domain, elements, for_all, integers, lists};
//!
//! /// An order line: a product, and how many, drawn in the order written.
//! let lines = domain(|source| {
//!     let product = source.draw(elements(["tea", "cake"]));
//!     let quantity = source.draw(1..=9_u32);
//!     (product, quantity)
//! });
//!
//! // A doctest runs where no test's name can be seen, so the property names itself.
//! for_all((lists(lines), integers::<u32>().at_most(100)))
//!     .id("a_discount_never_raises_the_total")
//!     .tries(50)
//!     .check(|(order, discount)| {
//!         let total: u32 = order.iter().map(|(_, quantity)| quantity).sum();
//!         assert!(total.saturating_sub(discount) <= total);
//!     });
//! ```
//!
//! Domains draw from choices, whole numbers each with a bound, so a smaller choice draws a simpler
//! value: a [`Domain`] of your own draws from a [`Source`] as these do.
//!
//! A failing property panics with the check's own message, then which property failed and how,
//! the input that failed, the line that pins it as an example, in Rust source, and the command
//! that runs the test again from its seed:
//!
//! ```text
//! sort_keeps_size failed after 2 tries (seed 0x1ba2e4772f7cf8cc)
//!   counterexample: [0, -2147483648]
//!           pin it: .example(vec![0_i32, i32::MIN])
//!        failed at: tests/sort.rs:19:9
//!            rerun: PROPTASTIC_SEED=0x1ba2e4772f7cf8cc cargo test -p shop --test sort -- --exact sort_keeps_size
//!            saved: target/proptastic/events/sort_keeps_size-1a2b3c4d.json
//! ```
//!
//! On the test's own terminal it's in colour, and plain anywhere else (`PROPTASTIC_COLOR`);
//! `PROPTASTIC_AGENT=1` fences it as data under a verdict and rules for a coding agent.
//!
//! So every value a property checks is a [`SourceForm`](trait@SourceForm): proptastic's own are,
//! and `#[derive(SourceForm)]` makes a struct or an enum of yours one.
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

// The derives name the library as `::proptastic`, which its own tests use them by too.
extern crate self as proptastic;

mod agent;
mod arbitrary;
mod attempt;
mod binary;
mod bug;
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
mod health;
mod identity;
pub mod json;
mod log;
mod model;
mod mutations;
mod place;
mod property;
mod report;
mod rerun;
mod run;
mod settings;
mod shares;
mod shrink;
mod shrinking;
mod source;
mod source_form;
mod spans;
mod splittable;
mod statistics;
mod steps;
pub mod sync;
mod targeting;
mod threads;
mod typed;

#[doc(hidden)]
pub use arbitrary::Variant;
pub use arbitrary::{Arbitrary, ByType, Field, Parts, any};
pub use attempt::{CheckResult, assume};
pub use domain::{Domain, IntoDomain};
pub use domains::{
    alphabets, at_least, at_most, booleans, domain, domain_of, doubles, elements, floats,
    greater_than, integers, less_than, lists, maps, one_of, optionals, sets, strings, weighted,
};
#[doc(hidden)]
pub use explain::Apart;
pub use form::Form;
pub use json::Set;
pub use model::{LeanModel, Model, command, lean};
pub use property::{Property, for_all};
pub use proptastic_files::choices::{Choice, Choices};
/// Derives [`Arbitrary`](trait@Arbitrary) for a struct or an enum, and a field token for each of a
/// struct's fields, `Trade::QUANTITY`, for [`Any::with`](domains::Any::with).
pub use proptastic_macros::Arbitrary;
/// Derives [`SourceForm`](trait@SourceForm) for a struct or an enum: written as its literal.
pub use proptastic_macros::SourceForm;
pub use source::Source;
pub use source_form::SourceForm;
#[doc(hidden)]
pub use source_form::unnamed_shape;
pub use statistics::{classify, require};
pub use steps::{Run, Step, Steps, step, steps, steps_of};
pub use sync::lock;
pub use targeting::{Score, target};
pub use threads::{Part, SharedSteps, Threaded, Threads, first, record, shared_steps, thread};
