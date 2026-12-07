//! How the run calls a property's check: one engine, written `async`, over a [`Checker`] whose one
//! method runs a try as a future. A check that returns is a [`Synchronous`] checker, its futures
//! ready on their first poll, so `.check` drives the whole run with one poll under a waker that
//! does nothing ([`now`]): no runtime and no thread. A check that waits is an [`Asynchronous`] one,
//! its futures polled by whatever polls the run's, so the run's own future can be handed to the
//! test's runtime to await.
//!
//! What a try sets on its thread while it runs, `classify`'s labels, `target`'s scores, the pool a
//! step keeps its handles in, is a [`Scope`], entered around the part of the run that is the try
//! ([`within`]).

use std::future::Future;
use std::task::{Context, Poll, Waker};

use crate::attempt::{CheckResult, Outcome, attempt, caught_polls, judged};

/// How the run makes one try of a property's check: the only place a check that returns and one
/// that waits differ.
pub(crate) trait Checker<T> {
    /// One try of the check on `value`, its panic caught and kept quiet: how it went.
    fn attempt(&mut self, value: T) -> impl Future<Output = Outcome> {
        self.watched(value, &unwatched)
    }

    /// [`attempt`](Self::attempt), telling `watch` `true` just before the check itself runs and
    /// `false` once it has returned. A search keeps the comparisons made between the two: the
    /// check's, never those of the try's own futures, whose states are matched every try and
    /// would crowd the values a branch waits for out of the dictionary.
    fn watched(&mut self, value: T, watch: &dyn Fn(bool)) -> impl Future<Output = Outcome>;
}

/// A watch that does nothing, for a try no search watches.
fn unwatched(_: bool) {}

/// A check that returns, `.check(|x| …)`: each try's future runs the check on its first poll, and
/// is ready then.
pub(crate) struct Synchronous<F>(pub F);

impl<T, R: CheckResult, F: FnMut(T) -> R> Checker<T> for Synchronous<F> {
    fn watched(&mut self, value: T, watch: &dyn Fn(bool)) -> impl Future<Output = Outcome> {
        // Run when it's polled, not when it's made, so a scope entered around the await holds.
        let check = &mut self.0;
        async move {
            attempt(|| {
                watch(true);
                let returned = check(value);
                watch(false);
                returned
            })
        }
    }
}

/// A check that waits, `async |x| …`: each try's future is the check's, polled where the run's is,
/// its panic caught on whichever poll raises it.
pub(crate) struct Asynchronous<F>(pub F);

impl<T, R: CheckResult, F: AsyncFnMut(T) -> R> Checker<T> for Asynchronous<F> {
    fn watched(&mut self, value: T, watch: &dyn Fn(bool)) -> impl Future<Output = Outcome> {
        let check = &mut self.0;
        async move {
            watch(true);
            let returned = caught_polls(check(value)).await;
            watch(false);
            judged(returned)
        }
    }
}

/// What a try sets on its thread for as long as it runs: a thread-local's value for the try,
/// swapped in, and back out, by [`Scope::swap`].
pub(crate) trait Scope {
    /// Swaps the try's value with the thread's: in, and then, called again, back out.
    fn swap(&mut self);
}

/// `future`, run inside `scope`: the scope entered before the future is first polled and left once
/// it's ready. Every scope a try sets is entered here, so this is the one place to enter them for
/// each poll instead, which a future that waits, polled between other tasks, needs.
pub(crate) async fn within<S: Scope, F: Future>(scope: &mut S, future: F) -> F::Output {
    scope.swap();
    let output = future.await;
    scope.swap();
    output
}

/// Drives `future`, which never waits, to its end: the run of a property whose check returns. One
/// poll, under a waker that does nothing, as nothing could wake it. One that waits there is a bug in
/// proptastic, never the property's, and panics saying so.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    // On the heap: a run's future holds every part of the run, and a test's thread may be small.
    let mut future = Box::pin(future);
    let mut cx = Context::from_waker(Waker::noop());
    match future.as_mut().poll(&mut cx) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!(
            "proptastic: a run whose check returns waited, which it never can: this is a bug in \
             proptastic, please report it"
        ),
    }
}

/// `future`, pinned where it is and polled once: a test's look at whether it's ready yet.
#[cfg(test)]
pub(crate) fn polled_once<F: Future>(future: F) -> Poll<F::Output> {
    let mut future = std::pin::pin!(future);
    future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
}

#[cfg(test)]
mod tests;
