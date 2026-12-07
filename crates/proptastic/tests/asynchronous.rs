//! `.check_async(async |x| …).await` inside the test attributes of tokio, which depend on no
//! runtime of proptastic's (R36, decision 137): each awaits the property's future on libtest's own
//! thread, so the check's timers, tasks and paused clock are the runtime's. What a failure says is
//! held in `report.rs`, `asynchronous`'s cases.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use proptastic::{Domain, classify, for_all, integers, lists, steps};

/// A total kept by a service the check reaches only by awaiting it.
#[derive(Default)]
struct Totals {
    kept: tokio::sync::Mutex<u64>,
}

impl Totals {
    async fn add(&self, values: &[u32]) -> u64 {
        let mut kept = self.kept.lock().await;
        tokio::task::yield_now().await;
        *kept += values.iter().map(|value| u64::from(*value)).sum::<u64>();
        *kept
    }
}

#[tokio::test]
async fn on_one_thread_the_check_awaits_what_it_borrows() {
    let totals = Totals::default();
    let tries = Cell::new(0_u32);
    for_all(lists(integers::<u32>().at_most(99)))
        .tries(50)
        .check_async(async |values| {
            let before = *totals.kept.lock().await;
            tokio::time::sleep(Duration::from_millis(1)).await;
            let after = totals.add(&values).await;
            tries.set(tries.get() + 1);
            assert!(after >= before);
        })
        .await;
    assert!(tries.get() >= 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn on_workers_the_check_awaits_tasks_it_spawned() {
    let shared = Rc::new(Cell::new(0_u32));
    for_all(integers::<u32>().at_most(1_000))
        .tries(50)
        .check_async(async |n| {
            classify(n % 2 == 0, "even");
            let doubled = tokio::spawn(async move { u64::from(n) * 2 }).await.unwrap();
            // Nothing the check holds need be `Send`: the property's future stays on this thread.
            shared.set(shared.get() + 1);
            assert_eq!(doubled % 2, 0);
        })
        .await;
    assert!(shared.get() >= 1);
}

#[tokio::test(start_paused = true)]
async fn a_paused_clock_runs_an_hour_s_sleep_in_each_try_at_once() {
    let start = Instant::now();
    for_all(integers::<u8>())
        .tries(10)
        .check_async(async |_| tokio::time::sleep(Duration::from_secs(3_600)).await)
        .await;
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[tokio::test]
async fn a_stateful_test_is_awaited_as_a_property_is() {
    let taken = Rc::new(Cell::new(0_u32));
    let counted = Rc::clone(&taken);
    let mut counter = for_all(
        steps(Vec::<u8>::new)
            .step("push", integers::<u8>(), move |list: &mut Vec<u8>, n| {
                counted.set(counted.get() + 1);
                list.push(n);
            })
            .invariant("short", |list| list.len() <= 1_000),
    )
    .tries(20);
    counter.check_async().await;
    assert!(taken.get() >= 1);
}

#[tokio::test]
#[should_panic(expected = "after step 2: push(0)")]
async fn a_stateful_test_that_fails_awaited_panics_with_its_report() {
    let mut growing = for_all(
        steps(Vec::<u8>::new)
            .step("push", integers::<u8>(), |list: &mut Vec<u8>, n| {
                list.push(n)
            })
            .invariant("short", |list| list.len() < 2),
    )
    .seed(0x5eed);
    growing.check_async().await;
}

#[test]
fn steps_with_none_to_take_are_refused_awaited_too() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut none = for_all(steps(Vec::<u8>::new));
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        runtime.block_on(none.check_async());
    }));
    let payload = refused.unwrap_err();
    assert_eq!(
        payload.downcast_ref::<String>().map(String::as_str),
        Some("proptastic: steps(…) needs at least one .step(…) to take")
    );
}

/// An amount of another crate's kind: `Debug`, but no `SourceForm` of its own.
#[derive(Debug)]
struct Cents(u32);

#[tokio::test]
#[should_panic(expected = ".example(Cents(100))")]
async fn a_value_its_domain_writes_is_pinned_as_the_domain_writes_it() {
    let cents = integers::<u32>()
        .at_most(1_000)
        .map(Cents)
        .written_as(|cents: &Cents| format!("Cents({})", cents.0));
    for_all(cents)
        .seed(0x5eed)
        .check_async(async |cents| {
            tokio::task::yield_now().await;
            assert!(cents.0 < 100, "too dear");
        })
        .await;
}

#[tokio::test]
async fn a_closure_that_returns_a_future_is_an_async_check_too() {
    let tries = Rc::new(Cell::new(0_u32));
    for_all(integers::<u8>())
        .tries(5)
        .check_async(|_| {
            let tries = Rc::clone(&tries);
            async move {
                tokio::task::yield_now().await;
                tries.set(tries.get() + 1);
            }
        })
        .await;
    assert!(tries.get() >= 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_property_in_a_task_on_a_worker_needs_its_own_id() {
    let unnamed = tokio::spawn(async { for_all(integers::<u8>()).check(|_| ()) });
    let payload = unnamed.await.unwrap_err().into_panic();
    let said = payload.downcast_ref::<String>().unwrap();
    assert!(
        said.starts_with(
            "proptastic: this property runs on a thread the test started, or a runtime's worker"
        ),
        "{said}"
    );
    let named = tokio::spawn(async {
        for_all(integers::<u8>())
            .id("bytes_on_a_worker")
            .check(|_| ())
    });
    named.await.unwrap();
}
