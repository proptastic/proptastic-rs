//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_manifest_whose_turn_never_comes_is_an_error() {
    let dir = scratch("no-turn");
    std::fs::create_dir_all(&dir).unwrap();
    let _held = crate::lock::Lock::take(&dir.join(LOCK)).unwrap();
    let impatient = |file: &Path| {
        let (stale, patience) = (Duration::from_secs(60), Duration::from_millis(10));
        crate::lock::Lock::take_within(file, stale, patience)
    };
    let error = record_taking(&dir, Edition::Rust, &property("a"), impatient).unwrap_err();
    assert_eq!(error.file, dir.join(LOCK));
    assert!(!dir.join(FILE).exists());
    drop(_held);
    std::fs::remove_dir_all(&dir).unwrap();
}
