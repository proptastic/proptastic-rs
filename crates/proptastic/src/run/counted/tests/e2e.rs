//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn slow_drawing_only_warns() {
    let dir = scratch();
    let ended = for_all(Slow(Cell::new(false)))
        .seed(0x5eed)
        .tries(20)
        .run(settings(&dir, &[]), |_| {});
    assert_eq!(ended, Ok(()));
}
