//! "Async code": a shelf's take awaited in a property, in steps, and in steps on two tasks, where
//! a take that checks, lets go of the lock, then takes sells what isn't there; and its fix.

use docs::stock::{HeldStock, PlainStock, Shelf, Stock};
use proptastic::{SharedSteps, for_all, integers, record, shared_steps, step, step_builder, task};

// snippet: async-property
#[tokio::test]
async fn a_take_takes_only_what_is_there() {
    for_all((integers::<u32>().at_most(10), integers::<u32>().at_most(10)))
        .check_async(async |(held, n)| {
            let stock = Stock::holding(held);
            let took = stock.take(n).await;
            assert_eq!(took, n <= held);
            let left = if took { held - n } else { held };
            assert_eq!(stock.held().await, left);
        })
        .await;
}
// end snippet

// snippet: async-step-builder
#[step_builder]
trait Orders {
    async fn put(&mut self, n: u32);

    async fn take(&mut self, n: u32);
}
// end snippet

// snippet: async-steps-state
/// The shelf, beside a count of what it should hold.
#[derive(Default)]
struct Checked {
    stock: Stock,
    count: u32,
}

impl Orders for Checked {
    async fn put(&mut self, n: u32) {
        self.stock.put(n).await;
        self.count += n;
    }

    async fn take(&mut self, n: u32) {
        let took = self.stock.take(n).await;
        assert_eq!(took, n <= self.count);
        if took {
            self.count -= n;
        }
    }
}
// end snippet

// snippet: async-steps-check
#[tokio::test]
async fn the_shelf_keeps_count() {
    let orders = OrdersSteps::steps(Checked::default)
        .put(1..=50)
        .take(1..=50);
    for_all(orders).check_async().await;
}
// end snippet

// snippet: async-tasks
/// Orders on a shelf of 100, each recording whether it was filled.
fn orders<S: Shelf>() -> SharedSteps<S> {
    let take = async |shelf: &S, n: u32| record(shelf.take(n).await);
    shared_steps(|| S::holding(100)).step_async("take", 1..=100_u32, take)
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: async-tasks-check
#[tokio::test]
async fn orders_at_once_never_oversell() {
    for_all(orders::<Stock>()).tasks(2).check_async().await;
}
// end snippet

#[ignore = "fails on purpose: its pin is the bug"]
// snippet: async-tasks-pinned
#[tokio::test]
async fn orders_at_once_never_oversell_pinned() {
    for_all(orders::<Stock>())
        .tasks(2)
        .example([task([step("take", 60_u32)]), task([step("take", 60_u32)])])
        .tries(0)
        .check_async()
        .await;
}
// end snippet

#[ignore = "the page shows what it prints, run by its test"]
// snippet: async-tasks-fixed
#[tokio::test]
async fn the_fix_never_oversells() {
    for_all(orders::<HeldStock>())
        .tasks(2)
        .example([task([step("take", 60_u32)]), task([step("take", 60_u32)])])
        .check_async()
        .await;
}
// end snippet

#[ignore = "the page shows what it prints, run by its test"]
// snippet: async-tasks-plain
#[tokio::test]
async fn tokio_s_own_lock_hides_the_race() {
    for_all(orders::<PlainStock>()).tasks(2).check_async().await;
}
// end snippet

mod support;

#[test]
fn the_failures_are_the_pages() {
    let failing = |name, test| support::Failing {
        name,
        test,
        seed: "0x5eed",
        under: &[],
    };
    support::failures(
        "async-code",
        &[
            failing("at-once", "orders_at_once_never_oversell"),
            failing("pinned", "orders_at_once_never_oversell_pinned"),
        ],
    );
}

#[test]
fn the_passes_are_the_pages() {
    let passing = |name, test| support::Passing {
        name,
        test,
        seed: "0x5eed",
        under: &[],
    };
    support::passes(
        "async-code-passes",
        &[
            passing("fixed", "the_fix_never_oversells"),
            passing("plain", "tokio_s_own_lock_hides_the_race"),
        ],
    );
}
