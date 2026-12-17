//! AS1 on tokio: one engine, awaited in `#[tokio::test]` of both flavours, with tokio's timers,
//! channels and tasks inside the check, and the same engine run by a plain `#[test]`.

use std::sync::Arc;
use std::time::Duration;

use as0_async::engine::for_all;
use as0_async::tried::classify;
use proptastic::{integers, lists};
use tokio::sync::{Mutex, mpsc};

/// What seed 7's failure shrinks to, sync or async.
const SHRUNK: &str = "[12, 28, 60]";

/// The bug every failing property here plants: a sum that wraps at 100.
fn buggy_sum(values: &[u32]) -> u32 {
    values.iter().sum::<u32>() % 100
}

/// Adds `value` to `total`, as a spawned task.
async fn add(total: Arc<Mutex<u32>>, value: u32) {
    *total.lock().await += value;
}

#[test]
fn a_sync_check_runs_on_the_same_engine_with_no_runtime() {
    let ran = for_all(lists(integers::<u32>().at_most(60)))
        .seed(7)
        .ran(|values: Vec<u32>| assert_eq!(buggy_sum(&values), values.iter().sum::<u32>()));
    let failed = ran.failed.expect("the wrap is found");
    // Shrunk by the spike's few passes: a list that sums to just 100. The library's shrinker
    // would go further; what matters is that the async run below finds the same one.
    assert_eq!(failed.counterexample, SHRUNK);
    assert!(failed.at.expect("a place").file.ends_with("as1_tokio.rs"));
}

#[tokio::test]
async fn an_async_check_awaits_tokio_timers_on_a_current_thread_runtime() {
    // The default flavour: one thread, which a blocking bridge would deadlock, as the timer
    // driver runs only when the thread is free. Here the engine yields to it.
    let ran = for_all(integers::<u64>().at_most(3))
        .tries(20)
        .ran_async(async |millis: u64| {
            tokio::time::sleep(Duration::from_millis(millis)).await;
            classify(if millis == 0 { "no wait" } else { "waited" });
        })
        .await;
    assert_eq!(ran.failed, None);
    assert_eq!(ran.tries, 20);
    assert_eq!(ran.labels.values().sum::<u32>(), 20);
    // RL29: the test's name is libtest's thread's, read where the chain was called.
    assert_eq!(
        ran.identity.thread.as_deref(),
        Some("an_async_check_awaits_tokio_timers_on_a_current_thread_runtime")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failure_shrinks_on_a_multi_thread_runtime_through_spawned_tasks() {
    // The check spawns onto the runtime's workers and awaits them; every shrink candidate is a
    // fresh future from the closure, as a future can't run twice.
    let ran = for_all(lists(integers::<u32>().at_most(60)))
        .seed(7)
        .ran_async(async |values: Vec<u32>| {
            let total = Arc::new(Mutex::new(0_u32));
            let handles: Vec<_> = values
                .iter()
                .map(|&value| tokio::spawn(add(Arc::clone(&total), value)))
                .collect();
            for handle in handles {
                handle.await.expect("joined");
            }
            let total = *total.lock().await;
            assert_eq!(buggy_sum(&values), total);
        })
        .await;
    let failed = ran.failed.expect("the wrap is found");
    // The same seed and the same engine: the same counterexample as the sync run's.
    assert_eq!(failed.counterexample, SHRUNK);
    assert!(failed.shrinks > 0);
    // The assertion's own place, noted by the quiet hook inside the try's poll.
    let at = failed.at.expect("a place");
    assert!(at.file.ends_with("as1_tokio.rs"), "{at:?}");
    assert_eq!(
        ran.identity.thread.as_deref(),
        Some("a_failure_shrinks_on_a_multi_thread_runtime_through_spawned_tasks")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_property_spawned_onto_a_worker_keeps_its_labels_per_try() {
    // The whole property on a worker, its polls hopping threads: labels travel with the try's
    // future, not the thread, and the identity was read at the call, on the test's thread.
    let property = for_all(integers::<u32>().at_most(9))
        .tries(50)
        .ran_async(async |n: u32| {
            tokio::task::yield_now().await;
            classify(if n.is_multiple_of(2) { "even" } else { "odd" });
            tokio::task::yield_now().await;
        });
    let ran = tokio::spawn(property).await.expect("joined");
    assert_eq!(ran.labels.values().sum::<u32>(), 50);
    assert_eq!(
        ran.identity.thread.as_deref(),
        Some("a_property_spawned_onto_a_worker_keeps_its_labels_per_try")
    );
}

#[tokio::test]
async fn a_try_that_never_finishes_times_out_and_is_dropped() {
    let (_keep, mut never) = mpsc::channel::<()>(1);
    let ran = for_all(integers::<u32>().at_most(9))
        .tries(5)
        .timeout(Duration::from_millis(200))
        .ran_async(async |_n: u32| {
            never.recv().await;
        })
        .await;
    let failed = ran.failed.expect("stuck");
    assert!(failed.timed_out);
    // A timed-out try shrinks as any failure does: every value times out, so 0.
    assert_eq!(failed.counterexample, "0");
}

#[tokio::test(start_paused = true)]
async fn paused_time_runs_a_long_sleep_at_once_and_the_deadline_is_real_time() {
    // test-util's paused clock: an hour's sleep passes at once, as the runtime is idle; the
    // deadline is the wall clock's, so it doesn't fire.
    let started = std::time::Instant::now();
    let ran = for_all(integers::<u32>().at_most(9))
        .tries(10)
        .timeout(Duration::from_secs(5))
        .ran_async(async |_n: u32| tokio::time::sleep(Duration::from_secs(3600)).await)
        .await;
    assert_eq!(ran.failed, None);
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failing_check_panics_the_test_with_the_report() {
    let failed = tokio::spawn(async {
        for_all(lists(integers::<u32>().at_most(60)))
            .seed(7)
            .check_async(async |values: Vec<u32>| {
                tokio::task::yield_now().await;
                assert_eq!(buggy_sum(&values), values.iter().sum::<u32>(), "wrapped");
            })
            .await;
    })
    .await
    .expect_err("the property fails");
    let message = failed
        .into_panic()
        .downcast::<String>()
        .map(|text| *text)
        .unwrap_or_default();
    assert!(
        message.contains(&format!("counterexample: {SHRUNK}")),
        "{message}"
    );
    assert!(
        message.contains("failed at: tests/as1_tokio.rs:"),
        "{message}"
    );
    // Spawned, the chain was called on a worker, whose name isn't the test's: a property there
    // needs its own `.id(…)`, as one on a thread the test started does today.
    assert!(message.contains("worker failed after"), "{message}");
}

#[tokio::test]
async fn a_panic_in_a_task_the_check_spawned_stays_the_runtime_s() {
    // The hook is quiet only inside a try's poll: a spawned task's panic is the runtime's to
    // report, and reaches the check as a JoinError, which it may assert on.
    let ran = for_all(integers::<u32>().at_most(9))
        .tries(3)
        .ran_async(async |n: u32| {
            let joined = tokio::spawn(async move { assert!(n > 100, "a task's own panic") }).await;
            assert!(joined.is_err());
        })
        .await;
    assert_eq!(ran.failed, None);
}

/// What a panic said.
fn panic_text(payload: Box<dyn std::any::Any + Send>) -> String {
    payload
        .downcast::<String>()
        .map(|text| *text)
        .or_else(|payload| payload.downcast::<&str>().map(|text| text.to_string()))
        .unwrap_or_default()
}

#[tokio::test]
async fn fact_a_sync_check_that_blocks_on_its_future_panics_inside_a_runtime() {
    // Why `.check` can't simply take a closure returning a future and block on it: the obvious
    // bridges are refused by tokio, on the default flavour, inside every `#[tokio::test]`.
    let nested = std::panic::catch_unwind(|| {
        tokio::runtime::Handle::current().block_on(async {});
    });
    let said = panic_text(nested.expect_err("refused"));
    assert!(
        said.contains("Cannot start a runtime from within a runtime"),
        "{said}"
    );
    let in_place = std::panic::catch_unwind(|| tokio::task::block_in_place(|| ()));
    let said = panic_text(in_place.expect_err("refused"));
    assert!(said.contains("multi-threaded runtime"), "{said}");
}
