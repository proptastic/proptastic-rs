//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_build_that_fails_says_its_last_lines() {
    let failed = asked(
        &["sh".into()],
        &["-c", "echo one; echo two >&2; exit 1"],
        Path::new("."),
    );
    assert_eq!(
        failed,
        Err("the build couldn't say its test class path:\none\ntwo".to_string())
    );
    assert_eq!(
        asked(&["sh".into()], &["-c", "echo ok"], Path::new(".")),
        Ok("ok\n".to_string())
    );
    assert!(asked(&[], &[], Path::new(".")).is_err());
    assert!(asked(&["/no/such/program".into()], &[], Path::new(".")).is_err());
}
