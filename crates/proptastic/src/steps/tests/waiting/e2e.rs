//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_step_that_never_wakes_fails_the_try_as_stuck() {
    let wait = Duration::from_millis(50);
    let never = steps(|| ()).step_async("wait", (), async |_: &mut (), ()| {
        pending::<()>().await;
    });
    let start = Instant::now();
    let failure = stuck_after(wait, || awaited(never)).unwrap_err();
    assert!(
        failure.starts_with(&Failure::stuck(wait).message),
        "{failure}"
    );
    assert!(failure.contains("counterexample: 1 steps\n"), "{failure}");
    assert!(start.elapsed() >= wait);
}

#[test]
fn a_step_drawn_as_the_run_goes_that_never_wakes_fails_the_try_as_stuck() {
    let wait = Duration::from_millis(50);
    let kept = handles::<u8>("slot");
    let never = steps(|| ()).step_async("open", (), async |_: &mut (), ()| {
        pending::<()>().await;
    });
    let start = Instant::now();
    let failure = stuck_after(wait, || awaited(opening(never, kept))).unwrap_err();
    assert!(
        failure.starts_with(&Failure::stuck(wait).message),
        "{failure}"
    );
    // Drawn again to show it, outside a try, where drawing can't wait, it ends at the step that
    // waits.
    assert!(failure.contains("counterexample: 1 steps\n"), "{failure}");
    assert!(start.elapsed() >= wait);
}
