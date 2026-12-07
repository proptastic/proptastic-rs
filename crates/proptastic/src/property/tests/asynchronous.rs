//! `.check_async(async |x| …)`: the run's future awaited on the test's runtime (R36), each try's
//! scope entered for each poll (decision 138), a try that never finishes failing as stuck (R39),
//! and the same counterexample as `.check` from the same seed (decision 140).

use std::cell::Cell;
use std::future::pending;
use std::panic::{self, AssertUnwindSafe};
use std::time::{Duration, Instant};

use tokio::runtime::{Builder, Runtime};

use super::{Numbers, headed, settings};
use crate::checker::Asynchronous;
use crate::property::Property;
use crate::report::ByValue;
use crate::search::armed::Armed;
use crate::statistics::classify;
use crate::stuck::stuck_after;
use crate::{CheckResult, Domain, for_all, lists};

/// A runtime of tokio's on this thread alone, as `#[tokio::test]`'s default.
fn one_thread() -> Runtime {
    Builder::new_current_thread().enable_time().build().unwrap()
}

/// A runtime of tokio's with two workers, as `#[tokio::test(flavor = "multi_thread")]`'s.
fn workers() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(2)
        .enable_time()
        .build()
        .unwrap()
}

/// `property` run on `runtime` with the async `check`, under `variables`: how many random tries
/// passed, or what it failed with.
fn ran_async<T, D: Domain<T>, R: CheckResult>(
    runtime: &Runtime,
    property: Property<T, D>,
    variables: &[(&str, &str)],
    check: impl AsyncFnMut(T) -> R,
) -> Result<u32, String>
where
    T: crate::report::Shows,
{
    let mut chain = property.0;
    let begun = chain.begun(settings(variables));
    let check = Asynchronous::new(check);
    runtime.block_on(chain.running::<ByValue>(begun, Armed::taken, check, None))
}

/// Fails when the total of `values` is 100 or more.
fn small(values: &[u64], total: u64) {
    assert!(total < 100, "{values:?} add up to {total}");
}

#[test]
fn an_async_check_awaits_the_runtime_s_own_timers_and_tasks() {
    let tries = Cell::new(0);
    let passed = ran_async(&one_thread(), for_all(Numbers).tries(20), &[], async |n| {
        tokio::time::sleep(Duration::from_millis(1)).await;
        let doubled = tokio::spawn(async move { n.wrapping_mul(2) })
            .await
            .unwrap();
        tries.set(tries.get() + 1);
        assert_eq!(doubled, n.wrapping_mul(2));
    });
    assert_eq!(passed, Ok(20));
    assert_eq!(tries.get(), 20);
}

#[test]
fn the_same_seed_gives_the_same_counterexample_sync_and_async() {
    let property = || for_all(lists(Numbers.map(|n| n % 64))).seed(0x5eed);
    let sync = property().run(settings(&[]), |values| small(&values, values.iter().sum()));
    let sync = sync.unwrap_err();
    for runtime in [one_thread(), workers()] {
        // Each try's sum taken on a task of the runtime's, a worker's when it has them.
        let in_flight = Cell::new(0);
        let calls = Cell::new(0);
        let failed = ran_async(&runtime, property(), &[], async |values: Vec<u64>| {
            in_flight.set(in_flight.get() + 1);
            calls.set(calls.get() + 1);
            assert_eq!(
                in_flight.get(),
                1,
                "a candidate's future ends before the next starts"
            );
            let summed = values.clone();
            let total = tokio::spawn(async move { summed.iter().sum() })
                .await
                .unwrap();
            in_flight.set(in_flight.get() - 1);
            small(&values, total);
        });
        assert_eq!(failed.unwrap_err(), sync);
        assert!(
            calls.get() > 10,
            "shrinking called the check for each candidate"
        );
    }
}

#[test]
fn classify_in_a_task_the_check_spawned_isn_t_the_try_s() {
    for runtime in [one_thread(), workers()] {
        let failed = ran_async(
            &runtime,
            for_all(Numbers).seed(7).tries(5),
            &[],
            async |n| {
                classify(true, "in the try");
                tokio::spawn(async { classify(true, "in a task it spawned") })
                    .await
                    .unwrap();
                tokio::task::yield_now().await;
                classify(true, "after it waited");
                assert!(n < 10, "too big");
            },
        );
        let failure = failed.unwrap_err();
        assert!(failure.contains("in the try"), "{failure}");
        assert!(failure.contains("after it waited"), "{failure}");
        assert!(!failure.contains("in a task it spawned"), "{failure}");
    }
}

#[test]
fn a_try_still_waiting_when_its_time_is_up_fails_as_stuck_and_shrinks() {
    let wait = Duration::from_millis(50);
    let property = for_all(Numbers.map(|n| n % 1_000)).seed(3).tries(20);
    let mut chain = property.0;
    let begun = chain.begun(settings(&[]));
    let check = stuck_after(wait, || {
        Asynchronous::new(async |n: u64| {
            if n >= 7 {
                pending::<()>().await;
            }
        })
    });
    let start = Instant::now();
    let run = chain.running::<ByValue>(begun, Armed::taken, check, None);
    let failure = one_thread().block_on(run).unwrap_err();
    assert!(
        failure.starts_with("the check was still waiting after 50 ms, so it's stuck"),
        "{failure}"
    );
    assert!(failure.contains("counterexample: 7\n"), "{failure}");
    assert!(start.elapsed() >= wait);
}

#[test]
fn check_async_reads_the_test_and_how_long_a_try_may_wait_where_it_s_called() {
    let future = stuck_after(Duration::from_millis(50), || {
        for_all(Numbers)
            .seed(0x5eed)
            .check_async(async |_| pending::<()>().await)
    });
    let failed = panic::catch_unwind(AssertUnwindSafe(|| one_thread().block_on(future)));
    let payload = failed.err().unwrap();
    let plain = crate::colour::stripped(payload.downcast_ref::<String>().unwrap());
    let said = headed(&plain);
    let name = "check_async_reads_the_test_and_how_long_a_try_may_wait_where_it_s_called";
    // After 1 try, or on the counterexample an earlier run of this test saved, as the settings in
    // the tests' own environment say.
    let stuck = ["after 1 try", "on its saved counterexample"].map(|how| {
        format!(
            "{}\n\n{name} failed {how} (seed 0x5eed)",
            crate::attempt::Failure::stuck(Duration::from_millis(50)).message
        )
    });
    assert!(
        stuck.contains(&said) || said.starts_with("proptastic: PROPTASTIC_"),
        "{said}"
    );
}

#[test]
fn check_async_passes_quietly_when_every_try_does() {
    let tries = Cell::new(0);
    one_thread().block_on(for_all(Numbers).tries(7).check_async(async |_| {
        tokio::task::yield_now().await;
        tries.set(tries.get() + 1);
    }));
    assert!(tries.get() >= 1);
}
