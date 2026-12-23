//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_wake_with_no_move_doesn_t_count_toward_a_stuck_thread() {
    // Off a schedule, as the steps run one at a time to be compared, there's no one to wake.
    let woken = shared_steps(|| ()).step("wake", (), |(): &(), ()| {
        if let Some(worker) = schedule::current() {
            for _ in 0..100 {
                worker.woken_for_nothing();
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    });
    let pinned = pinned(vec![thread([step("wake", ())])]);
    let claim = stuck_after(Duration::from_secs(5), || played(woken, 1, pinned));
    assert!(claim.is_ok(), "{claim:?}");
}

#[test]
fn a_thread_stuck_where_proptastic_can_t_see_fails_saying_so() {
    let sleepy = shared_steps(|| ()).step("sleep", (), |(): &(), ()| {
        std::thread::sleep(Duration::from_millis(1_500));
    });
    let pinned = pinned(vec![thread([step("sleep", ())])]);
    let failure = stuck_after(Duration::from_millis(300), || played(sleepy, 1, pinned));
    let failure = failure.unwrap_err();
    assert!(
        failure.starts_with("thread 1 didn't come back to proptastic in 300 ms: "),
        "{failure}"
    );
    assert!(
        failure.contains("It's left running, holding the state"),
        "{failure}"
    );
}

#[test]
fn a_stuck_thread_is_left_behind_and_the_others_kept_for_the_next_schedule() {
    let sleepy =
        shared_steps(|| ())
            .step("nap", (), |(): &(), ()| ())
            .step("sleep", (), |(): &(), ()| {
                std::thread::sleep(Duration::from_millis(1_500));
            });
    let parts = vec![
        thread([step("nap", ()), step("sleep", ())]),
        thread([step("nap", ())]),
    ];
    let failure = stuck_after(Duration::from_millis(300), || {
        played(sleepy, 2, pinned(parts))
    });
    let failure = failure.unwrap_err();
    assert!(
        failure.starts_with("thread 1 didn't come back to proptastic in 300 ms: "),
        "{failure}"
    );
    assert_eq!(pool::idle(), 1);
    let claim = played(held(), 2, |chain| chain.tries(2)).unwrap();
    assert!(claim.starts_with("passed on 2 threads"), "{claim}");
    assert_eq!(pool::idle(), 2);
}

// These start no process, but `cargo xtask tiers` reads a call by its name, and a property's
// `.follows(model, answer)` starts one. Refused before a try, they run the public methods and write
// no file.

#[test]
#[should_panic(expected = "needs at least one .step(…) to take")]
fn following_a_model_on_threads_runs_now() {
    for_all(shared_steps(plain)).threads(2).follows(plain);
}

#[test]
#[should_panic(expected = "needs at least one .step(…) to take")]
fn following_a_model_on_tasks_runs_now() {
    for_all(shared_steps(plain)).tasks(2).follows(plain);
}
