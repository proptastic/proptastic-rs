//! A search armed in a test binary built without coverage, as plain `cargo test` builds one: the
//! binary has no counters, so it says it can't search and why, and the property runs its tries as
//! a round (decision 56, "say what it isn't").

use std::path::Path;
use std::process::Command;

use proptastic::{for_all, integers};

const TEST: &str = "an_armed_property_without_coverage_says_why_and_runs_a_round";
const SEEDED: &str = "a_search_s_seed_that_isnt_one_is_refused";

#[test]
fn an_armed_property_without_coverage_says_why_and_runs_a_round() {
    if std::env::var_os("PROPTASTIC_FUZZ").is_some() {
        for_all(integers::<u8>()).tries(5).check(|_| ());
        return;
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("unsearched");
    let output = Command::new(std::env::current_exe().unwrap())
        .args([TEST, "--exact", "--nocapture", "--test-threads=1"])
        .env("PROPTASTIC_FUZZ", format!("proptastic::unsearched {TEST}"))
        .env("PROPTASTIC_DIR", dir.join("out"))
        .env("PROPTASTIC_CORPUS", "off")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    let said = "\nNOT-READY\tthe test binary has no coverage counters: it was built without \
                proptastic's coverage wrapper\n";
    assert!(stdout.contains(said), "{stdout}");
    assert!(!stdout.contains("STARTED"), "{stdout}");
}

#[test]
fn a_search_s_seed_that_isnt_one_is_refused() {
    for_all(integers::<u8>()).tries(1).check(|_| ());
    if std::env::var_os("PROPTASTIC_FUZZ").is_some() {
        return;
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("unsearched-seed");
    let output = Command::new(std::env::current_exe().unwrap())
        .args([SEEDED, "--exact", "--nocapture", "--test-threads=1"])
        .env("PROPTASTIC_FUZZ", "elsewhere")
        .env("PROPTASTIC_FUZZ_SEED", "12")
        .env("PROPTASTIC_DIR", dir.join("out"))
        .env("PROPTASTIC_CORPUS", "off")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{said}");
    // The property's own refusal, on a line of its own, not a panic about it.
    let refused = "\nproptastic: PROPTASTIC_FUZZ_SEED is 12, which isn't a seed. Seeds are 0x \
                   and hex digits, as failures print them.\n  PROPTASTIC_FUZZ_SEED=0x5eed\n";
    assert!(said.contains(refused), "{said}");
}
