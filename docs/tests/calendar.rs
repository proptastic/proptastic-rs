//! proptastic.io's models and how-sure examples: a calendar that forgets every 400th year, with
//! the leap-year rule as a model, a binary of this crate's (`src/bin/leap-model.rs`).

use docs::calendar::{fixed, is_leap};
use proptastic::{Domain, Model, command, for_all, integers};

// snippet: how-sure-years
/// Years from 1 to 3,000.
fn years() -> impl Domain<u32> {
    integers::<u32>().at_least(1).at_most(3_000).named("year")
}
// end snippet

// snippet: how-sure-edges
/// Years from 1 to 3,000, with the rule's edges drawn often.
fn years_and_centuries() -> impl Domain<u32> {
    years().edges([100, 400, 1900, 2000])
}
// end snippet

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
// snippet: how-sure-follows
#[test]
fn calendar_follows_the_model() {
    for_all(years()).follows(leap_model(), is_leap);
}
// end snippet

// snippet: how-sure-this-century
/// The years the app is used in: this century's.
fn years_this_century() -> impl Domain<u32> {
    integers::<u32>().at_least(2001).at_most(2099).named("year")
}

#[ignore = "its page shows what it prints, run by its test"]
#[test]
fn this_century() {
    let model = leap_model();
    for_all(years_this_century())
        .tries(1_000)
        .follows(model, is_leap);
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: how-sure-by-rule
#[test]
fn this_century_by_rule() {
    let model = by_rule();
    for_all(years_this_century())
        .tries(1_000)
        .follows(model, is_leap);
}
// end snippet

#[ignore = "its page shows what it prints, run by its test"]
#[test]
fn every_case_fixed() {
    for_all(years_and_centuries())
        .tries(1_000)
        .follows(by_rule(), fixed::is_leap);
}

#[ignore = "its page shows what it prints, run by its test"]
// snippet: how-sure-every-year
#[test]
fn every_year() {
    for_all(years())
        .examples(1..=3_000)
        .tries(0)
        .follows(leap_model(), fixed::is_leap);
}
// end snippet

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

/// The seed the how-sure page's runs of `calendar_follows_the_model` take: one whose first 1,000
/// tries draw none of the 7 years in 3,000 the calendar gets wrong, as the page needs, and whose
/// 10,000 find one. Each seed draws its own tries, so a change to what's drawn can move it.
const SEED: &str = "0x2";

#[test]
fn the_failures_are_the_pages() {
    use support::Failing;
    support::failures(
        "calendar",
        &[
            Failing {
                name: "every-case",
                test: "every_case",
                seed: "0x5eed",
                under: &[COLOURED],
            },
            Failing {
                name: "every-case-plain",
                test: "every_case",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "ten-thousand-tries",
                test: "calendar_follows_the_model",
                seed: SEED,
                under: &[("PROPTASTIC_TRIES", "10000")],
            },
            Failing {
                name: "this-century-by-rule",
                test: "this_century_by_rule",
                seed: "0x5eed",
                under: &[],
            },
        ],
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
                seed: SEED,
                under: &[COLOURED, ("PROPTASTIC_TRIES", "10")],
            },
            Passing {
                name: "a-hundred-tries",
                test: "calendar_follows_the_model",
                seed: SEED,
                under: &[COLOURED, ("PROPTASTIC_TRIES", "100")],
            },
            // The docs' pages show them plain.
            Passing {
                name: "ten-tries-plain",
                test: "calendar_follows_the_model",
                seed: SEED,
                under: &[("PROPTASTIC_TRIES", "10")],
            },
            Passing {
                name: "a-hundred-tries-plain",
                test: "calendar_follows_the_model",
                seed: SEED,
                under: &[("PROPTASTIC_TRIES", "100")],
            },
            Passing {
                name: "a-thousand-tries",
                test: "calendar_follows_the_model",
                seed: SEED,
                under: &[("PROPTASTIC_TRIES", "1000")],
            },
            Passing {
                name: "a-thousand-tries-explained",
                test: "calendar_follows_the_model",
                seed: SEED,
                under: &[("PROPTASTIC_TRIES", "1000"), ("PROPTASTIC_EXPLAIN", "1")],
            },
            Passing {
                name: "this-century",
                test: "this_century",
                seed: "0x5eed",
                under: &[],
            },
            Passing {
                name: "every-case-fixed",
                test: "every_case_fixed",
                seed: "0x5eed",
                under: &[],
            },
            Passing {
                name: "every-year",
                test: "every_year",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}
