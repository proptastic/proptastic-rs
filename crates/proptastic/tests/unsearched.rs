//! A search armed in a test binary built without coverage, as plain `cargo test` builds one: the
//! binary has no counters, so it says it can't search and why, and the property runs its tries as
//! a round (decision 56, "say what it isn't").

use std::path::Path;
use std::process::Command;

use proptastic::{for_all, integers};

const TEST: &str = "an_armed_property_without_coverage_says_why_and_runs_a_round";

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
