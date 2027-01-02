//! The CLI's end-to-end tests: each starts `proptastic`, a build tool or a host, or waits on the
//! clock, so they're the integration tier, one test crate (`just test-e2e`). The unit tier is
//! every other test, and `cargo xtask tiers` holds each test to its tier.
//!
//! The modules are inside `e2e`, so each test's name starts `e2e::`, as the tests of a `mod e2e`
//! beside private items do, and `--skip e2e::` leaves them all out of the unit tier.

#[path = "."]
mod e2e {
    mod armed;
    mod cargo;
    mod contract;
    mod corpus;
    mod doctor;
    mod dotnet;
    mod dotnet_searches;
    mod example;
    mod explain;
    mod front;
    mod fuzz;
    mod install;
    mod layers;
    mod run;
    mod searches;
    mod swift;
    mod swift_searches;
    mod xcode;
}
