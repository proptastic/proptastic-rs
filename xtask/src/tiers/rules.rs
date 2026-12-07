//! This workspace's own rules for the tiers: its helpers that make a test an integration test,
//! and the closed list of exceptions, each with its reason. An exception not written here fails.

/// This workspace's own functions that make a test an integration test, where the walk can't see
/// why, by the name `crate::module::Type::function`.
pub const OWN_HELPERS: &[(&str, &str)] = &[(
    "proptastic::stuck::stuck_after",
    "waits on the clock (it sets how long a stuck try is waited for, and a test that sets it waits)",
)];

/// Waits the walk finds that a unit test's own thread never makes, each with why.
pub const REVIEWED: &[(&str, &str)] = &[(
    "proptastic::checker::deadline::Timer::passed",
    "the deadline thread's wait on its condvar: every try's deadline is kept by it, and a try \
     that ends in time never waits for it. A test that waits for a stuck try sets the wait with \
     stuck_after, which is banned above.",
)];

/// `tokio::time`'s waits are let off in a test that runs on tokio's paused clock,
/// `#[tokio::test(start_paused = true)]`: the clock moves itself on to the next timer, so nothing
/// waits on the wall clock.
pub const PAUSED_CLOCK: (&str, &str) = ("tokio::time", "start_paused = true");

/// Test crates of the end-to-end tier besides `tests/e2e/main.rs`, by `package::target`, each
/// with why it can't be a module of it.
pub const OWN_BINARIES: &[(&str, &str)] = &[
    (
        "proptastic::searched",
        "it is the RUSTC_WORKSPACE_WRAPPER of the build it tests, so it has its own main \
         (harness = false), which a module of tests/e2e can't",
    ),
    (
        "proptastic_probes::instrumented",
        "it is the RUSTC_WORKSPACE_WRAPPER of the build it tests, so it has its own main \
         (harness = false), which a module of tests/e2e can't",
    ),
];

/// Packages whose integration tests keep their names and places, each with why: the tiers'
/// commands run them by name (`cargo xtask tiers --skips`), and no unit test's name may have one
/// of theirs in it.
pub const NAMED_IN_PLACE: &[(&str, &str)] = &[(
    "docs",
    "the docs' pages show what these tests print, their names in it: the rerun command and the \
     files a run leaves are named after the test, so a test moved or renamed changes the pages",
)];
