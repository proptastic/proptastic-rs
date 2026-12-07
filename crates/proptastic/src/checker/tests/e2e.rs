//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_try_still_waiting_when_its_time_is_up_fails_as_stuck() {
    let wait = Duration::from_millis(100);
    let never = async |_: ()| std::future::pending::<()>().await;
    let mut check = stuck_after(wait, || Asynchronous::new(never));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let outcome = runtime.block_on(check.attempt(()));
    assert_eq!(outcome, Outcome::Failed(Failure::stuck(wait)));
    // One that finishes in time passes, on the same checker.
    let mut check = stuck_after(wait, || Asynchronous::new(async |_: ()| ()));
    assert_eq!(runtime.block_on(check.attempt(())), Outcome::Passed);
}
