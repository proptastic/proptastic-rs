use super::*;
use std::cell::Cell;
use std::pin::Pin;

use crate::attempt::Failure;
use crate::statistics::{Labels, classify};
use crate::stuck::stuck_after;

/// Pending on its first poll and ready on the next: a future that waits once, as one waiting on a
/// timer does.
struct WaitsOnce(bool);

impl Future for WaitsOnce {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            return Poll::Ready(());
        }
        self.0 = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

#[test]
fn a_run_that_never_waits_is_driven_to_its_end_at_once() {
    assert_eq!(now(async { 7 }), 7);
    let mut check = Synchronous(|n: u32| assert!(n < 3, "too big"));
    assert_eq!(now(check.attempt(2)), Outcome::Passed);
    let Outcome::Failed(failure) = now(check.attempt(3)) else {
        panic!("3 is too big");
    };
    assert_eq!(failure.message, "too big");
}

#[test]
fn a_run_that_waits_under_now_is_proptastic_s_bug_and_says_so() {
    let waited = std::panic::catch_unwind(|| now(WaitsOnce(false)));
    let payload = waited.unwrap_err();
    let said = payload.downcast_ref::<&str>().copied().unwrap_or_default();
    assert_eq!(
        said,
        "proptastic: a run whose check returns waited, which it never can: this is a bug in \
         proptastic, please report it"
    );
}

#[test]
fn a_check_that_returns_runs_when_its_try_is_polled_not_when_it_is_made() {
    let calls = Cell::new(0);
    let mut check = Synchronous(|_: ()| calls.set(calls.get() + 1));
    let attempt = check.attempt(());
    assert_eq!(calls.get(), 0);
    assert_eq!(polled_once(attempt), Poll::Ready(Outcome::Passed));
    assert_eq!(calls.get(), 1);
}

#[test]
fn a_check_that_waits_is_caught_on_the_poll_that_fails() {
    let mut check = Asynchronous::new(async |n: u32| {
        WaitsOnce(false).await;
        assert!(n < 3, "too big");
    });
    assert_eq!(now_or_after_one_wait(check.attempt(2)), Outcome::Passed);
    let Outcome::Failed(failure) = now_or_after_one_wait(check.attempt(3)) else {
        panic!("3 is too big");
    };
    let Failure { message, at, .. } = failure;
    assert_eq!(message, "too big");
    assert_eq!(at.map(|at| at.file), Some(file!().to_string()));
    let mut returns = Asynchronous::new(async |n: u32| if n < 3 { Ok(()) } else { Err(n) });
    assert_eq!(now(returns.attempt(1)), Outcome::Passed);
    assert_eq!(now(returns.attempt(4)), Outcome::Failed(Failure::said("4")));
}

#[test]
fn a_watched_try_is_watched_from_just_before_its_check_to_just_after() {
    // What the watch was told, and what the check saw it told, in order.
    let said = std::cell::RefCell::new(Vec::new());
    let watch = |checking: bool| said.borrow_mut().push(format!("watch {checking}"));
    let mut returns = Synchronous(|_: ()| said.borrow_mut().push("check".to_string()));
    assert_eq!(now(returns.watched((), &watch)), Outcome::Passed);
    assert_eq!(said.take(), ["watch true", "check", "watch false"]);
    let mut waits = Asynchronous::new(async |_: ()| {
        said.borrow_mut().push("check".to_string());
        WaitsOnce(false).await;
        said.borrow_mut().push("waited".to_string());
    });
    assert_eq!(
        now_or_after_one_wait(waits.watched((), &watch)),
        Outcome::Passed
    );
    // Watched for each poll, never between them, where other tasks run.
    assert_eq!(
        said.take(),
        [
            "watch true",
            "check",
            "watch false",
            "watch true",
            "waited",
            "watch false"
        ]
    );
    // An unwatched try is the same try.
    assert_eq!(now(returns.attempt(())), Outcome::Passed);
    assert_eq!(said.take(), ["check"]);
}

/// `future` polled until it's ready, which must take at most two polls.
fn now_or_after_one_wait<F: Future>(future: F) -> F::Output {
    let mut future = Box::pin(future);
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..2 {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
    }
    panic!("still waiting after two polls");
}

#[test]
fn a_scope_holds_for_each_poll_of_its_future_and_not_between_them() {
    let mut labels = Labels::default();
    let mut marking = labels.marking();
    {
        let marked = within(&mut marking, async {
            classify(true, "before");
            WaitsOnce(false).await;
            classify(true, "after");
        });
        let mut marked = std::pin::pin!(marked);
        let mut cx = Context::from_waker(Waker::noop());
        assert_eq!(marked.as_mut().poll(&mut cx), Poll::Pending);
        // Between the polls, as a task the check spawned runs: not the try's.
        classify(true, "between");
        assert_eq!(marked.as_mut().poll(&mut cx), Poll::Ready(()));
    }
    classify(true, "outside");
    let held = labels.marked(marking);
    assert_eq!(
        held,
        vec![("before".to_string(), true), ("after".to_string(), true)]
    );
}

#[test]
fn a_try_still_waiting_when_its_time_is_up_fails_as_stuck() {
    let wait = Duration::from_millis(100);
    let never = async |_: ()| std::future::pending::<()>().await;
    let mut check = stuck_after(wait, || Asynchronous::new(never));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let outcome = runtime.block_on(check.attempt(()));
    assert_eq!(outcome, Outcome::Failed(Failure::stuck(wait)));
    // One that finishes in time passes, on the same checker.
    let mut check = stuck_after(wait, || Asynchronous::new(async |_: ()| ()));
    assert_eq!(runtime.block_on(check.attempt(())), Outcome::Passed);
}
