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
//! The environment steers a run, never the code's settings alone: `PROPTASTIC_SEED=0x…` replays
//! one (a `.seed(…)` in the code wins over it), `PROPTASTIC_TRIES` sets every property's tries,
//! and a blank variable counts as not set.
//!
//! Each property leaves files for the `proptastic` command and for its next run, in
//! `target/proptastic` in the workspace's target directory, or `PROPTASTIC_DIR`: its line in
//! `properties.json`, its last event, and the input that failed, replayed first next time. Inputs
//! worth trying first are kept in `.proptastic/corpus/` beside the package, which is meant to be
//! committed.

mod attempt;
mod bug;
mod domain;
pub mod domains;
mod files;
mod found;
mod identity;
mod place;
mod property;
mod run;
mod settings;
mod shrink;
mod source;
mod spans;
mod typed;

pub use attempt::{CheckResult, assume};
pub use domain::{Domain, IntoDomain};
pub use domains::{
    at_least, at_most, booleans, domain, domain_of, doubles, elements, greater_than, integers,
    less_than, lists, maps, one_of, optionals, sets, weighted,
};
pub use property::{Property, for_all};
pub use proptastic_files::choices::{Choice, Choices};
pub use source::Source;
