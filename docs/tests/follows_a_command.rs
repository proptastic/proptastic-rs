//! An example to copy: a property that follows a model in any language, `command(…)`. The model
//! here is the leap-year rule, a binary of this crate's (`src/bin/leap-model.rs`) that speaks
//! proptastic's model protocol; in a project of yours it might be `command(["python3",
//! "models/leap.py"])`, run from the package's directory. The model starts as a process of its own,
//! so this runs as an integration test, not as a doctest: `cargo test -p docs --test
//! follows_a_command`.

use proptastic::{Domain, Model, command, for_all, integers};

/// The code under test: whether `year` is a leap year.
fn is_leap(year: u32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// The model, which answers each try's year with `leap` or `common` and whether it's a leap year.
/// Cargo builds a package's binaries for its integration tests and names each one's path.
fn leap_model() -> Model {
    command([env!("CARGO_BIN_EXE_leap-model")])
}

/// Years from 1 to 3,000, with the rule's edges drawn often.
fn years() -> impl Domain<u32> {
    integers::<u32>()
        .at_least(1)
        .at_most(3_000)
        .named("year")
        .edges([100, 400, 1900, 2000])
}

/// Each try's year goes to the model and to `is_leap`, whose answers must agree; the property
/// fails when they don't, or when the model's `leap` or `common` never comes up.
#[test]
fn the_calendar_follows_the_leap_year_rule() {
    for_all(years()).follows(leap_model(), is_leap);
}
