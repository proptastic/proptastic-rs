//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn the_failures_are_the_quickstarts() {
    use support::{Failing, OnNextest};
    support::failures_and_on_nextest(
        "quickstart",
        &[
            Failing {
                name: "first",
                test: "sort_keeps_size",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "pinned",
                test: "pinned::sort_keeps_size",
                seed: "0x5eed",
                under: &[],
            },
            // proptastic.io shows it in a terminal's colours, and as a coding agent reads it.
            Failing {
                name: "coloured",
                test: "sort_keeps_size",
                seed: "0x5eed",
                under: &[("PROPTASTIC_COLOR", "always")],
            },
            Failing {
                name: "agent",
                test: "sort_keeps_size",
                seed: "0x5eed",
                under: &[("PROPTASTIC_AGENT", "1")],
            },
        ],
        // cargo-nextest itself, whose rerun line runs the test by its binary's id.
        &[OnNextest {
            name: "nextest",
            package: "sort",
            test: "sort_keeps_size",
            seed: "0x5eed",
        }],
    );
}
