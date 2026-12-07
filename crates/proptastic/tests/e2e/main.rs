//! The library's end-to-end tests that don't need to run their own test binary again: each starts
//! cargo or another process, so they're the integration tier, one test crate (`just test-e2e`).
//! Those that run their own binary again, for a test beside them, are in a `mod e2e` beside it;
//! `cargo xtask tiers` holds each test to its tier.
//!
//! The modules are inside `e2e`, so each test's name starts `e2e::`, and `--skip e2e::` leaves
//! them all out of the unit tier.

#[path = "."]
mod e2e {
    mod zones;
}
