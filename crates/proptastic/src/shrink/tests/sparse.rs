//! Failures only a few inputs cause, shrunk from many seeds: each reaches the failing input nearest
//! the domain's simplest, not a failing one a binary search stopped at as the one below it passed.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use crate::settings::Settings;
use crate::{for_all, integers};

/// How many seeds each property is shrunk from, as SW25 measured.
const SEEDS: u64 = 300;

/// Where a test's properties may write, with no corpus and no failure replayed: each seed's
/// shrink starts from what that seed found, never from what one before it saved.
pub(super) struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    pub(super) fn new(id: &str) -> Self {
        let name = format!("proptastic-sparse-{}-{id}", std::process::id());
        Self {
            dir: std::env::temp_dir().join(name),
        }
    }

    pub(super) fn settings(&self) -> Result<Settings, String> {
        let variables = HashMap::from([
            ("PROPTASTIC_DIR", self.dir.display().to_string()),
            ("PROPTASTIC_CORPUS", "off".to_string()),
            ("PROPTASTIC_REPLAY", "false".to_string()),
        ]);
        Settings::read(&|name| variables.get(name).cloned())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The counterexample a failure's message reports.
fn counterexample(message: &str) -> String {
    message
        .lines()
        .find_map(|line| line.split_once("counterexample: "))
        .map(|(_, value)| value)
        .unwrap_or_else(|| panic!("no counterexample in {message}"))
        .to_string()
}

/// How many seeds from 1 shrank to each counterexample, of a property `run` runs from a seed:
/// its failure's message, none if it passed.
pub(super) fn reached(mut run: impl FnMut(u64) -> Option<String>) -> BTreeMap<String, u32> {
    let mut counts = BTreeMap::new();
    for seed in 1..=SEEDS {
        if let Some(message) = run(seed) {
            *counts.entry(counterexample(&message)).or_insert(0) += 1;
        }
    }
    counts
}

/// The years 1 to 3000 that a leap year rule forgetting the 400th fails on, shrunk from each seed.
fn years() -> BTreeMap<String, u32> {
    let scratch = Scratch::new("years");
    reached(|seed| {
        for_all(integers::<i32>().at_least(1).at_most(3000))
            .id("sparse_years")
            .seed(seed)
            .tries(10_000)
            .run(scratch.settings(), |year: i32| {
                let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
                let forgetting = year % 4 == 0 && year % 100 != 0;
                assert_eq!(leap, forgetting);
            })
            .err()
    })
}

#[test]
fn a_year_failing_every_400th_shrinks_to_400_from_every_seed() {
    // Without the probes, 188 of 300 stopped at 1200, 2000 or 2800: halving 2800 reaches 1400
    // and 700, never 400, and dividing it by 7 does.
    let counts = years();
    assert_eq!(counts, BTreeMap::from([("400".to_string(), 300)]));
}

/// The days that a month on and back fails on, a month end it clamps, shrunk from each seed.
#[cfg(feature = "jiff")]
fn dates() -> BTreeMap<String, u32> {
    use jiff::ToSpan;
    use jiff::civil::Date;

    let scratch = Scratch::new("dates");
    reached(|seed| {
        for_all(crate::dates::<Date>())
            .id("sparse_dates")
            .seed(seed)
            .run(scratch.settings(), |day: Date| {
                assert_eq!(day, day + 1.month() - 1.month());
            })
            .err()
    })
}

#[test]
#[cfg(feature = "jiff")]
fn a_date_failing_where_a_month_on_clamps_shrinks_to_2001_01_29_from_every_seed() {
    // Without the probes, 85 of the 281 seeds that fail stopped at a 31 May: 2001-01-29 is
    // choice 55, which no binary search from one probes, and scanning up from 1 reaches it.
    let counts = dates();
    assert_eq!(counts, BTreeMap::from([("2001-01-29".to_string(), 281)]));
}
