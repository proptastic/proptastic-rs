//! Proptastic, Rust edition of the fluent spike: one chain per property,
//! inside a plain `#[test]`.
//!
//! ```
//! use proptastic::*;
//!
//! # fn sort_keeps_size() {
//! for_all(lists(integers::<i32>()))
//!     .example(vec![0, 0])
//!     .check(|xs| {
//!         let mut sorted = xs.clone();
//!         sorted.sort();
//!         assert_eq!(xs.len(), sorted.len());
//!     });
//! # }
//! # sort_keeps_size();
//! ```
//!
//! The environment steers a run, never the code:
//! - `PROPTASTIC_SEED=<n>` (decimal or `0x…`) replays a run;
//! - `PROPTASTIC_SHRINK=0` reports the first counterexample unshrunk.

extern crate self as proptastic;

mod bounds;
mod domain;
mod domains;
mod names;
mod property;
mod report;
mod shrink;
mod source;
mod source_form;

pub use bounds::{AtLeast, AtMost, SizeRange, at_least, at_most};
pub use domain::{Custom, Domain, Filter, FlatMap, IntoDomain, Map, Tuple, domain, domain_of};
pub use domains::{
    Any, Arbitrary, Booleans, Choices, DEFAULT_MAX_SIZE, Doubles, Elements, Integer, Integers,
    Lists, Maps, OneOf, Optionals, Sets, Strings, any, booleans, doubles, elements, integers,
    lists, maps, one_of, optionals, sets, strings,
};
pub use property::{DEFAULT_TRIES, Property, assume, classify, for_all};
pub use proptastic_derive::{Arbitrary, SourceForm};
pub use shrink::{Shrunk, shrink};
pub use source::{Choice, MAX_CHOICES, Source};
pub use source_form::SourceForm;
