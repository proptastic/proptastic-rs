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

/// Steps checked by `.check()` and by `.check_async().await`, and async steps (R37, decision 140):
/// a ledger whose transfer to oneself makes money, its steps drawn as the run goes, from the
/// accounts opened and from the state. Each in a module of its own, the test's name the same, as
/// the stream is keyed on it.
pub mod stepping {
    use proptastic::{Domain, for_all, from_state, integers, step_builder};

    /// A ledger of numbered accounts whose transfer to oneself adds the amount before taking it
    /// off a copy of the balance, so money is made.
    #[derive(Debug, Default)]
    pub struct Ledger {
        balances: Vec<i64>,
        paid_in: i64,
    }

    impl Ledger {
        fn open(&mut self) -> usize {
            self.balances.push(0);
            self.balances.len() - 1
        }

        fn deposit(&mut self, to: usize, amount: i64) {
            self.balances[to] += amount;
            self.paid_in += amount;
        }

        fn transfer(&mut self, from: usize, to: usize, amount: i64) {
            let held = self.balances[from];
            self.balances[to] += amount;
            if from != to {
                self.balances[from] = held - amount;
            }
        }

        /// What its accounts hold, all told.
        fn total(&self) -> i64 {
            self.balances.iter().sum()
        }
    }

    /// The ledger's steps, each returning.
    #[step_builder]
    pub trait Ledgers {
        #[handle("account")]
        fn open(&mut self) -> usize;
        fn deposit(&mut self, #[handle("account")] to: usize, amount: i64);
        fn transfer(
            &mut self,
            #[handle("account")] from: usize,
            #[handle("account")] to: usize,
            amount: i64,
        );
    }

    impl Ledgers for Ledger {
        fn open(&mut self) -> usize {
            Ledger::open(self)
        }

        fn deposit(&mut self, to: usize, amount: i64) {
            Ledger::deposit(self, to, amount);
        }

        fn transfer(&mut self, from: usize, to: usize, amount: i64) {
            Ledger::transfer(self, from, to, amount);
        }
    }

    /// The ledger's steps as a service's, each awaited: the run waits on each before the next.
    #[step_builder]
    #[expect(
        async_fn_in_trait,
        reason = "its steps are awaited where they're made, never sent"
    )]
    pub trait AsyncLedgers {
        #[handle("account")]
        async fn open(&mut self) -> usize;
        async fn deposit(&mut self, #[handle("account")] to: usize, amount: i64);
        async fn transfer(
            &mut self,
            #[handle("account")] from: usize,
            #[handle("account")] to: usize,
            amount: i64,
        );
    }

    impl AsyncLedgers for Ledger {
        async fn open(&mut self) -> usize {
            tokio::task::yield_now().await;
            Ledger::open(self)
        }

        async fn deposit(&mut self, to: usize, amount: i64) {
            tokio::task::yield_now().await;
            Ledger::deposit(self, to, amount);
        }

        async fn transfer(&mut self, from: usize, to: usize, amount: i64) {
            tokio::task::yield_now().await;
            Ledger::transfer(self, from, to, amount);
        }
    }

    /// An amount to transfer: up to what the ledger holds.
    fn held(ledger: &Ledger) -> impl Domain<i64> + use<> {
        integers::<i64>().at_least(1).at_most(ledger.total())
    }

    /// Whether the money in the ledger is what was paid in.
    fn conserved(ledger: &Ledger) -> bool {
        ledger.total() == ledger.paid_in
    }

    /// The ledger's steps, each returning.
    pub fn returning() -> LedgersSteps<Ledger> {
        LedgersSteps::steps(Ledger::default)
            .open()
            .deposit(integers::<i64>().at_least(1).at_most(100))
            .transfer(from_state(held))
            .when(|ledger| ledger.total() > 0)
            .invariant("money is conserved", conserved)
    }

    /// The ledger checked by `.check()`.
    pub mod returning {
        use super::*;

        #[test]
        #[ignore = "a golden's case, run by its test in a child process"]
        fn ledger() {
            for_all(returning()).check();
        }
    }

    /// The same steps checked by `.check_async().await`, on a runtime of one thread.
    pub mod one_thread {
        use super::*;

        #[tokio::test]
        #[ignore = "a golden's case, run by its test in a child process"]
        async fn ledger() {
            for_all(returning()).check_async().await;
        }
    }

    /// The same steps checked by `.check_async().await`, on a runtime's workers.
    pub mod workers {
        use super::*;

        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        #[ignore = "a golden's case, run by its test in a child process"]
        async fn ledger() {
            for_all(returning()).check_async().await;
        }
    }

    /// The ledger's async steps, each awaited, pinned as the steps that return are.
    pub mod awaiting {
        use super::*;

        #[tokio::test]
        #[ignore = "a golden's case, run by its test in a child process"]
        async fn async_ledger() {
            let ledger = AsyncLedgersSteps::steps(Ledger::default)
                .open()
                .deposit(integers::<i64>().at_least(1).at_most(100))
                .transfer(from_state(held))
                .when(|ledger| ledger.total() > 0)
                .invariant("money is conserved", conserved);
            for_all(ledger).check_async().await;
        }
    }
}
