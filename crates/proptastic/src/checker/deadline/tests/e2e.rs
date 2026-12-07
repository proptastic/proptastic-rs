//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_future_that_finishes_in_time_is_given() {
    let runtime = runtime(false);
    let waits = async {
        sleep(Duration::from_millis(20)).await;
        tokio::task::yield_now().await;
        7
    };
    let given = runtime.block_on(unless_stuck(Duration::from_secs(5), waits));
    assert_eq!(given, Some(7));
}

#[test]
fn the_deadline_is_the_wall_clock_s_never_a_paused_runtime_s() {
    // Paused, the runtime's clock jumps an hour at once, so a try sleeping an hour isn't stuck…
    let runtime = runtime(true);
    let an_hour = async { sleep(Duration::from_secs(3_600)).await };
    let given = runtime.block_on(unless_stuck(Duration::from_secs(5), an_hour));
    assert_eq!(given, Some(()));
    // …and nothing it does to its clock makes a try that never ends anything but stuck.
    let start = Instant::now();
    let never = runtime.block_on(unless_stuck(Duration::from_millis(200), pending::<()>()));
    assert_eq!(never, None);
    assert!(start.elapsed() >= Duration::from_millis(200));
}

#[test]
fn each_try_s_deadline_wakes_it_alone_when_it_passes() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_time()
        .build()
        .unwrap();
    let start = Instant::now();
    let millis = Duration::from_millis;
    // The later deadline first, so the timer is already waiting for it when the nearer comes.
    let (late, early, finishes) = runtime.block_on(async {
        tokio::join!(
            timed(start, millis(600), pending::<()>()),
            timed(start, millis(200), pending::<()>()),
            timed(start, Duration::from_secs(5), sleep(millis(400))),
        )
    });
    assert_eq!((late.0, early.0, finishes.0), (None, None, Some(())));
    assert!(
        early.1 >= millis(200) && early.1 < millis(500),
        "{:?}",
        early.1
    );
    assert!(
        late.1 >= millis(600) && late.1 < Duration::from_secs(5),
        "{:?}",
        late.1
    );
}
