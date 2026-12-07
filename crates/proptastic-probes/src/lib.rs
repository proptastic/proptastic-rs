//! proptastic's coverage probes: the callbacks the compiler's sanitizer coverage calls from
//! instrumented code, and a safe interface over what they count, for the coverage-guided search
//! (decision 66, E22).
//!
//! A crate built with `-Cpasses=sancov-module` at level 3, with inline 8-bit counters, the PC
//! table and trace-compares ([`wrapper::FLAGS`]), bumps one byte for each edge of its control flow
//! and calls these callbacks: two before `main`, with where its counters and PC table are, and one
//! for each comparison it makes. They are C functions LLVM names, so they need `unsafe`, and this
//! is the family's one crate with it besides `tastic-terminal` (D13), in five places, each for one
//! reason:
//! - `#[unsafe(no_mangle)]` on each callback, as the instrumented code calls them by their C names;
//! - turning the counters' bounds into `'static` slices, which only the compiler can promise are
//!   valid for the program's life;
//! - the same for the PC table's;
//! - reading `__sanitizer_cov_trace_switch`'s case table;
//! - on Windows MSVC, the markers that bound the counters' and the PC table's sections, which
//!   link.exe doesn't make.
//!
//! Everything a caller sees is safe: [`counters`], [`loaded`], [`snapshot`], [`reached`],
//! [`reset`], [`pc_table`], [`arm_compares`] and [`take_compares`], [`Features`] for what a
//! search has reached, and [`edges`] for how many of the branches loaded it has.
//!
//! **Only the person's code counts** (decision 165). The branches loaded and reached leave out
//! proptastic's own, its generic engine compiled into the crate under test and std's code
//! compiled for its types, told apart by the binary's symbol table, read by hand ([`Symbols`],
//! [`is_proptastics`]). Where it can't be read, a Windows binary among them, every probe counts,
//! and [`attributable`] says so. A build without the passes has no counters: [`counters`] is 0, and a search
//! runs rounds.
//!
//! This crate must never be instrumented itself, or each comparison callback would call itself:
//! [`wrapper`] leaves it out by name, with build scripts and proc macros.
//!
//! **Ids.** A probe is its counter's index, valid for one build (R22): sanitizer coverage numbers
//! counters in link order, so any change to the code, the toolchain or the profile renumbers them.
//! On Windows the PC table can run a few entries short of the counters, so entry `i` isn't
//! counter `i`'s there.
//!
//! **Counts wrap.** The instrumented code counts with a plain add, so a counter wraps at 256 where
//! decision 66's saturates at 255 (R22), and a bucket is read from the count modulo 256: an edge
//! taken 256 times reads as never taken.
//!
//! **The counters are the process's,** not a thread's: every thread running instrumented code moves
//! them, so a search runs one property in a process of its own.

// On docs.rs (`--cfg docsrs`, nightly): an item only some systems or features have says which.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod callbacks;
#[cfg(all(windows, target_env = "msvc"))]
mod coff;
mod compares;
mod counters;
mod features;
mod owned;
mod regions;
mod symbols;
pub mod wrapper;

pub use compares::{Compare, arm_compares, take_compares};
pub use counters::{Pc, counters, edges, init_calls, loaded, pc_table, reached, reset};
pub use counters::{leave_out_unguiding, snapshot, snapshot_into};
pub use features::{Features, bucket};
pub use owned::{attributable, checks_addresses, is_proptastics};
pub use symbols::Symbols;
