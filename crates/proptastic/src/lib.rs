//! proptastic for Rust: properties checked over drawn inputs, a failure shrunk to the smallest
//! input that fails, and a seed to replay it, held to the same contract as the Java edition.
//!
//! A property is a chain inside a plain `#[test]`: [`for_all`] over a [`Domain`], settings, and
//! `.check(…)`, which runs it there and then.
//!
//! ```
//! use proptastic::{Domain, Source, for_all};
//!
//! /// A digit, drawn as one choice up to 9.
//! struct Digits;
//!
//! impl Domain<u64> for Digits {
//!     fn draw(&self, source: &mut Source) -> u64 {
//!         source.choice(9)
//!     }
//! }
//!
//! // A doctest runs where no test's name can be seen, so the property names itself.
//! for_all((Digits, Digits))
//!     .id("addition_commutes")
//!     .tries(50)
//!     .check(|(a, b)| assert_eq!(a + b, b + a));
//! ```
//!
//! The environment steers a run, never the code's settings alone: `PROPTASTIC_SEED=0x…` replays
//! one (a `.seed(…)` in the code wins over it), `PROPTASTIC_TRIES` sets every property's tries,
//! and a blank variable counts as not set.

mod attempt;
mod domain;
pub mod domains;
mod identity;
mod property;
mod settings;
mod source;

pub use attempt::{CheckResult, assume};
pub use domain::{Domain, IntoDomain};
pub use domains::{
    at_least, at_most, booleans, domain, domain_of, doubles, elements, greater_than, integers,
    less_than, lists, maps, one_of, optionals, sets, weighted,
};
pub use property::{Property, for_all};
pub use proptastic_files::choices::{Choice, Choices};
pub use source::Source;
