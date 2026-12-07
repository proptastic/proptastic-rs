//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[tokio::test]
async fn within_a_runtime_a_play_still_waiting_after_its_wait_fails_as_stuck() {
    let pin = pinned(named(&[&["done"], &["hang"]]));
    let started = std::time::Instant::now();
    let ended =
        crate::stuck::stuck_after(Duration::from_millis(300), || awaited(hanging(), 2, pin));
    let failure = ended.await.unwrap_err();
    assert!(started.elapsed() >= Duration::from_millis(300));
    assert!(
        failure.starts_with(
            "the tasks were still waiting after 300 ms, so they're stuck: task 2 waited for a \
             wake that never came"
        ),
        "{failure}"
    );
    assert!(failure.contains("          waits\n"), "{failure}");
    let first = super::super::super::first([step("hang", ())]);
    let pin = pinned(vec![first, task([step("done", ())])]);
    let ended =
        crate::stuck::stuck_after(Duration::from_millis(300), || awaited(hanging(), 1, pin));
    let failure = ended.await.unwrap_err();
    assert!(
        failure.contains("so they're stuck: the first steps waited"),
        "{failure}"
    );
}
