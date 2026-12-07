//! `.check_async(async |x| …).await` inside the test attributes of tokio, which depend on no
//! runtime of proptastic's (R36, decision 137): each awaits the property's future on libtest's own
//! thread, so the check's timers, tasks and paused clock are the runtime's; and async steps, each
//! awaited before the next (R37); and steps on tasks, played by proptastic's own executor alone or
//! within the runtime (R38). What a failure says is held in `report.rs`, `asynchronous`'s cases.

use std::cell::Cell;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::{Duration, Instant};

use proptastic::{
    Domain, SharedSteps, classify, for_all, from_state, handles, integers, lists, shared_steps,
    step, step_builder, steps, task,
};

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

/// What awaiting `run` on a runtime of one thread panicked with, as the stateful test it runs
/// fails, without its colour, which CI's environment turns on.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn failed_awaiting(run: impl Future<Output = ()>) -> String {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let payload = catch_unwind(AssertUnwindSafe(|| runtime.block_on(run))).unwrap_err();
    let said = payload.downcast_ref::<String>().unwrap();
    let mut plain = String::new();
    let mut rest = said.as_str();
    while let Some((before, after)) = rest.split_once('\u{1b}') {
        plain.push_str(before);
        rest = after.split_once('m').unwrap().1;
    }
    plain + rest
}

/// A store of values by key, behind tokio's locks, that counts what it holds, wrongly: a remove of
/// a key it doesn't hold still counts one fewer.
#[derive(Default)]
struct Service {
    entries: tokio::sync::Mutex<HashMap<u8, u32>>,
    count: tokio::sync::Mutex<usize>,
}

impl Service {
    async fn put(&self, key: u8, value: u32) {
        let added = self.entries.lock().await.insert(key, value).is_none();
        tokio::task::yield_now().await;
        if added {
            *self.count.lock().await += 1;
        }
    }

    async fn remove(&self, key: u8) {
        self.entries.lock().await.remove(&key);
        tokio::task::yield_now().await;
        let mut count = self.count.lock().await;
        *count = count.saturating_sub(1);
    }

    async fn len(&self) -> usize {
        *self.count.lock().await
    }
}

/// The service's steps, each awaited.
#[step_builder]
trait Store {
    async fn put(&mut self, key: u8, value: u32);
    async fn remove(&mut self, key: u8);
}

/// The service beside a model of what it should hold. Its log is an `Rc`, held across an
/// `.await`: neither the state nor a step's future need be `Send`.
#[derive(Default)]
struct Checked {
    service: Service,
    model: HashMap<u8, u32>,
    log: Rc<Cell<u32>>,
}

impl Store for Checked {
    async fn put(&mut self, key: u8, value: u32) {
        let log = Rc::clone(&self.log);
        self.service.put(key, value).await;
        log.set(log.get() + 1);
        self.model.insert(key, value);
        assert_eq!(self.service.len().await, self.model.len());
    }

    async fn remove(&mut self, key: u8) {
        self.service.remove(key).await;
        self.model.remove(&key);
        assert_eq!(self.service.len().await, self.model.len());
    }
}

/// The service's steps over a few keys.
fn stored() -> StoreSteps<Checked, proptastic::Awaits> {
    StoreSteps::steps(Checked::default)
        .put(integers::<u8>().at_most(3), integers::<u32>().at_most(9))
        .remove(integers::<u8>().at_most(3))
}

#[test]
fn a_tokio_service_s_miscount_is_found_through_async_steps_and_shrunk() {
    let said = failed_awaiting(for_all(stored()).seed(0x5eed).check_async());
    assert!(said.contains("\n  left: 0\n right: 1\n"), "{said}");
    assert!(
        said.contains("shrunk steps:\n    1. put(0, 0)\n    2. remove(1)\n"),
        "{said}"
    );
    assert!(
        said.contains(".example([put(0_u8, 0_u32), remove(1_u8)])"),
        "{said}"
    );
}

/// A run's future is polled on the stack in a debug build, each of its wrappers a frame of its
/// own: a run that found a failure and shrank it fits in a quarter of the 2 MiB libtest gives a
/// test's thread, so a build that adds to every frame, as a mutation tester's does, has room.
#[test]
fn a_run_that_shrinks_async_steps_fits_a_quarter_of_a_test_thread_s_stack() {
    let said = std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(|| {
            let mut run = for_all(stored()).id("a_run_on_a_small_stack").seed(0x5eed);
            failed_awaiting(run.check_async())
        })
        .unwrap()
        .join()
        .unwrap();
    assert!(
        said.contains("shrunk steps:\n    1. put(0, 0)\n    2. remove(1)\n"),
        "{said}"
    );
}

#[test]
fn an_async_step_s_pin_replays_it() {
    let said = failed_awaiting(
        for_all(stored())
            .tries(0)
            .example([store_step::put(0, 0), store_step::remove(1)])
            .check_async(),
    );
    assert!(said.contains("step 2 failed: remove(1)\n"), "{said}");
    assert!(said.contains("failed on example 1 of 1\n"), "{said}");
}

#[test]
fn steps_that_return_and_steps_that_wait_are_taken_in_one_run() {
    // Spending asks only whether there's anything in the purse, so it can go into debt.
    let purse = steps(|| 0_i64)
        .step("pay", 1..=9_i64, |cents, paid| *cents += paid)
        .step_async("spend", 1..=9_i64, async |cents, spent| {
            let enough = *cents > 0;
            tokio::task::yield_now().await;
            if enough {
                *cents -= spent;
            }
        })
        .invariant("never in debt", |cents| *cents >= 0);
    let said = failed_awaiting(for_all(purse).seed(0x5eed).check_async());
    assert!(
        said.starts_with("invariant \"never in debt\" broke after step 2: spend(2)\n"),
        "{said}"
    );
    assert!(
        said.contains("shrunk steps:\n    1. pay(1)\n    2. spend(2)\n"),
        "{said}"
    );
}

/// A bank of accounts behind tokio's lock, which lets a withdrawal through for up to a cent more
/// than the account holds.
#[derive(Default)]
struct Bank {
    balances: tokio::sync::Mutex<Vec<i64>>,
    shown: Vec<i64>,
}

#[test]
fn an_async_step_drawn_as_the_run_goes_draws_what_the_steps_before_it_kept() {
    let accounts = handles::<usize>("account");
    let opened = accounts.clone();
    let bank = steps(Bank::default)
        .step_async("open", (), async move |bank: &mut Bank, ()| {
            let mut balances = bank.balances.lock().await;
            balances.push(1);
            bank.shown = balances.clone();
            opened.keep(balances.len() - 1);
        })
        .step_async(
            "withdraw",
            (
                accounts,
                from_state(|bank: &Bank| integers::<i64>().at_least(1).at_most(bank.shown[0] + 1)),
            ),
            async |bank: &mut Bank, (account, amount)| {
                let mut balances = bank.balances.lock().await;
                balances[account] -= amount;
                bank.shown = balances.clone();
            },
        )
        .when(|bank| !bank.shown.is_empty())
        .invariant("no account below zero", |bank| {
            bank.shown.iter().all(|balance| *balance >= 0)
        });
    let said = failed_awaiting(for_all(bank).seed(0x5eed).check_async());
    assert!(
        said.contains(
            "shrunk steps:\n    1. let account1 = open()\n    2. withdraw(account1, 2)\n"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "proptastic::step(\"withdraw\", (proptastic::handle(\"account\", 1), 2_i64))"
        ),
        "{said}"
    );
}

/// A count behind tokio's lock, compared by its value.
#[derive(Default)]
struct Count(tokio::sync::Mutex<u32>);

impl PartialEq for Count {
    fn eq(&self, other: &Self) -> bool {
        self.0.try_lock().map(|count| *count).ok() == other.0.try_lock().map(|count| *count).ok()
    }
}

impl std::fmt::Debug for Count {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "count {:?}", self.0.try_lock().map(|count| *count).ok())
    }
}

/// Steps on tasks over a count (R38): `add` holds the lock from the read to the write; with
/// `racy`, `read_then_write` lets it go and awaits between, losing an update.
fn counted(racy: bool) -> SharedSteps<Count> {
    let steps = shared_steps(Count::default).step_async("add", (), async |count: &Count, ()| {
        *count.0.lock().await += 1;
    });
    if !racy {
        return steps.compared();
    }
    steps
        .step_async("read_then_write", (), async |count: &Count, ()| {
            let seen = *count.0.lock().await;
            tokio::task::yield_now().await;
            *count.0.lock().await = seen + 1;
        })
        .compared()
}

#[tokio::test]
#[should_panic(expected = "proptastic::task([proptastic::step(\"read_then_write\", ())]),")]
async fn tasks_on_a_current_thread_runtime_lose_an_update_and_pin_it() {
    for_all(counted(true)).tasks(2).seed(1).check_async().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[should_panic(expected = "no order of the tasks' steps, one at a time, gives what they saw")]
async fn tasks_on_a_multi_thread_runtime_lose_an_update() {
    for_all(counted(true)).tasks(2).seed(1).check_async().await;
}

#[tokio::test]
async fn tasks_that_hold_their_lock_pass_on_a_runtime() {
    for_all(counted(false))
        .tasks(3)
        .tries(10)
        .example([task([step("add", ())]), task([]), task([step("add", ())])])
        .check_async()
        .await;
}

#[test]
#[should_panic(expected = "every task left waits for a wake no task will give: task 1, task 2")]
fn tasks_played_alone_find_two_locks_taken_in_opposite_orders() {
    #[derive(Default)]
    struct Two(tokio::sync::Mutex<()>, tokio::sync::Mutex<()>);
    let two = shared_steps(Two::default)
        .step_async("first_then_second", (), async |two: &Two, ()| {
            let _first = two.0.lock().await;
            tokio::task::yield_now().await;
            let _second = two.1.lock().await;
        })
        .step_async("second_then_first", (), async |two: &Two, ()| {
            let _second = two.1.lock().await;
            tokio::task::yield_now().await;
            let _first = two.0.lock().await;
        });
    for_all(two).tasks(2).seed(1).check();
}

#[test]
fn tasks_that_hold_their_lock_pass_played_alone() {
    for_all(counted(false)).tasks(2).tries(10).check();
}
