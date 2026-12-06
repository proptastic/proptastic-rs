//! proptastic.io's models and how-sure examples: a calendar that forgets every 400th year, with
//! the leap-year rule as a model, a binary of this crate's (`src/bin/leap-model.rs`).

use docs::calendar::is_leap;
use proptastic::{Domain, Model, command, for_all, integers};

/// Years from 1 to 3,000.
fn years() -> impl Domain<u32> {
    integers::<u32>().at_least(1).at_most(3_000)
}

/// Years from 1 to 3,000, with the rule's edges drawn often.
fn years_and_centuries() -> impl Domain<u32> {
    years().edges([100, 400, 1900, 2000])
}

/// The leap-year rule as a model with two outcomes, leap and common: `src/bin/leap-model.rs`.
fn leap_model() -> Model {
    command([env!("CARGO_BIN_EXE_leap-model")])
}

/// The model with the rule's four cases as its outcomes.
fn by_rule() -> Model {
    command([env!("CARGO_BIN_EXE_leap-model"), "cases"])
}

/// Run with PROPTASTIC_TRIES=10, then 100: how sure a pass is.
#[ignore = "the site shows what it prints, run by its test with a number of tries"]
#[test]
fn calendar_follows_the_model() {
    for_all(years()).follows(leap_model(), is_leap);
}

#[ignore = "fails on purpose: the site shows its failure"]
#[test]
fn every_case() {
    // snippet: every-case
    let model = by_rule();
    for_all(years_and_centuries())
        .tries(1_000)
        .follows(model, is_leap);
    // end snippet
}

mod support;

/// A terminal's colours, as the site shows them.
const COLOURED: (&str, &str) = ("PROPTASTIC_COLOR", "always");

#[test]
fn the_failure_is_the_sites() {
    support::failures(
        "calendar",
        &[support::Failing {
            name: "every-case",
            test: "every_case",
            seed: "0x5eed",
            under: &[COLOURED],
        }],
    );
}

#[test]
fn the_passes_are_the_sites() {
    use support::Passing;
    support::passes(
        "calendar-passes",
        &[
            Passing {
                name: "ten-tries",
                test: "calendar_follows_the_model",
                seed: "0x5eed",
                under: &[COLOURED, ("PROPTASTIC_TRIES", "10")],
            },
            Passing {
                name: "a-hundred-tries",
                test: "calendar_follows_the_model",
                seed: "0x5eed",
                under: &[COLOURED, ("PROPTASTIC_TRIES", "100")],
            },
        ],
    );
}
