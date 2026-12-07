//! A search armed in a test binary built without coverage, as plain `cargo test` builds one: the
//! binary has no counters, so it says it can't search and why, and the property runs its tries as
//! a round (decision 56, "say what it isn't").

use std::path::Path;
use std::process::Command;

use proptastic::{for_all, integers};

const TEST: &str = "e2e::an_armed_property_without_coverage_says_why_and_runs_a_round";
const SEEDED: &str = "e2e::a_search_s_seed_that_isnt_one_is_refused";

/// The tests that start a process or wait on the clock: the end-to-end tier.
#[path = "unsearched/e2e.rs"]
mod e2e;
