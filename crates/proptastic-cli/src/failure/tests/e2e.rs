//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_panic_is_said_as_a_bug_and_exits_4() {
    if std::env::var_os(PANICKING).is_some() {
        panics_said_as_bugs();
        panic!("a bug of proptastic's");
    }
    // In a process of its own, as the hook ends the process that panicked.
    let test = "failure::tests::e2e::a_panic_is_said_as_a_bug_and_exits_4";
    let ran = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(PANICKING, "1")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(4), "{stderr}");
    assert!(stderr.contains("a bug of proptastic's"), "{stderr}");
    assert!(
        stderr.contains("https://github.com/proptastic/proptastic-rs/issues"),
        "{stderr}"
    );
}
