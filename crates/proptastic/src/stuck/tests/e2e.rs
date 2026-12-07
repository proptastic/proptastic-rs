//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn it_is_stuck_after_10_seconds_unless_a_test_sets_its_own() {
    assert_eq!(STUCK, Duration::from_secs(10));
    assert_eq!(wait(), STUCK);
    let short = Duration::from_millis(300);
    assert_eq!(stuck_after(short, wait), short);
    assert_eq!(wait(), STUCK);
}
