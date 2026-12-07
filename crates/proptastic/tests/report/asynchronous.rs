//! The cases `report.rs` runs in child processes for `.check_async` (R36, decisions 139 and 140):
//! the same property checked by a closure that returns and by one that waits, inside
//! `#[tokio::test]` on one thread and on workers, so each failure says what the other does, its id,
//! pin and rerun line the async test's own. None fixes its seed in the chain, so each has a rerun
//! line, and `PROPTASTIC_SEED` gives the seed.

use proptastic::{for_all, integers, lists};

/// This file, as the failures name it.
pub const FILE: &str = file!();

/// The prices a basket holds.
fn baskets() -> impl proptastic::Domain<Vec<u32>> {
    lists(integers::<u32>().at_most(99))
}

/// Fails when a basket's `total` is 100 or more: where every case fails, so each says the same
/// place.
fn under_a_hundred(prices: &[u32], total: u32) {
    assert!(total < 100, "{prices:?} add up to {total}");
}

/// The total of `prices`, summed by a task on one of the runtime's workers.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
async fn summed_on_a_worker(prices: &[u32]) -> u32 {
    let owned = prices.to_vec();
    tokio::spawn(async move { owned.iter().sum() })
        .await
        .unwrap()
}

// Each in a module of its own, the test's name the same, as the stream is keyed on it.

/// The property checked by a closure that returns.
pub mod returning {
    use super::*;

    #[test]
    #[ignore = "a golden's case, run by its test in a child process"]
    fn totals() {
        for_all(baskets()).check(|prices| under_a_hundred(&prices, prices.iter().sum()));
    }
}

/// The property checked by a closure that waits, on a runtime of one thread.
pub mod one_thread {
    use super::*;

    #[tokio::test]
    #[ignore = "a golden's case, run by its test in a child process"]
    async fn totals() {
        for_all(baskets())
            .check_async(async |prices| {
                tokio::task::yield_now().await;
                under_a_hundred(&prices, prices.iter().sum());
            })
            .await;
    }
}

/// The property checked by a closure that waits for a task on a worker.
pub mod workers {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "a golden's case, run by its test in a child process"]
    async fn totals() {
        for_all(baskets())
            .check_async(async |prices| {
                let total = summed_on_a_worker(&prices).await;
                under_a_hundred(&prices, total);
            })
            .await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a golden's case, run by its test in a child process"]
async fn a_task_on_a_worker() {
    // Built and run inside a task on a worker, a sync property sees the worker's name, not the
    // test's, so it names itself.
    let checked = tokio::spawn(async {
        for_all(baskets())
            .id("totals_on_a_worker")
            .check(|prices| under_a_hundred(&prices, prices.iter().sum()));
    });
    if let Err(failed) = checked.await {
        std::panic::resume_unwind(failed.into_panic());
    }
}

/// `named::named_by_the_attribute`, awaited: `#[proptastic::property]` names the draws of an
/// async check as it does a sync one's. The same name, as the stream is keyed on it.
pub mod named {
    use proptastic::{booleans, for_all, integers, lists};

    #[proptastic::property]
    #[tokio::test]
    #[ignore = "a golden's case, run by its test in a child process"]
    async fn named_by_the_attribute() {
        for_all((integers::<u32>().at_most(1_000), lists(booleans())))
            .seed(0x5eed)
            .check_async(async |(cents, flags)| {
                tokio::task::yield_now().await;
                let _ = flags;
                crate::named::too_dear(cents);
            })
            .await;
    }
}
