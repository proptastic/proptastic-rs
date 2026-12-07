//! How the run calls a property's check: one engine, written `async`, over a [`Checker`] whose one
//! method runs a try as a future. A check that returns is a [`Synchronous`] checker, its futures
//! ready on their first poll, so `.check` drives the whole run with one poll under a waker that
//! does nothing ([`now`]): no runtime and no thread. A check that waits is an [`Asynchronous`] one,
//! its futures polled by whatever polls the run's, so the run's own future can be handed to the
//! test's runtime to await.
//!
//! What a try sets on its thread while it runs, `classify`'s labels, `target`'s scores, a pin
//! line's notes, is a [`Scope`], entered for each poll of the part of the run that is the try and
//! left after it ([`within`]): between two polls the runtime may run other tasks on the thread, or
//! poll the try next on another (decision 138).
//!
//! An async try still waiting after 10 seconds is stuck: it's dropped, and fails saying so (R39,
//! [`deadline`]).

use std::future::{Future, poll_fn};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use crate::attempt::{CheckResult, Failure, Outcome, attempt, caught_polls, judged};
use crate::stuck;

pub(crate) mod deadline;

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
/// its panic caught on whichever poll raises it, and dropped, failing as stuck, once it has waited
/// longer than it may.
pub(crate) struct Asynchronous<F> {
    check: F,
    stuck: Duration,
}

impl<F> Asynchronous<F> {
    /// `check`, each try stuck once it has waited as long as one started from this thread may: 10
    /// seconds, but in proptastic's own tests of a stuck one.
    pub(crate) fn new(check: F) -> Self {
        Self {
            check,
            stuck: stuck::wait(),
        }
    }
}

impl<T, R: CheckResult, F: AsyncFnMut(T) -> R> Checker<T> for Asynchronous<F> {
    fn watched(&mut self, value: T, watch: &dyn Fn(bool)) -> impl Future<Output = Outcome> {
        let (check, wait) = (&mut self.check, self.stuck);
        async move {
            let polled = watching(watch, check(value));
            match caught_polls(deadline::unless_stuck(wait, polled)).await {
                Ok(Some(returned)) => judged(Ok(returned)),
                Ok(None) => Outcome::Failed(Failure::stuck(wait)),
                Err(ended) => ended,
            }
        }
    }
}

/// A check that waits and keeps its own deadlines, as steps on tasks keep one for each play of a
/// schedule (R39): as [`Asynchronous`], but a try is never dropped as stuck as a whole, as one try
/// plays many schedules, each its own wait.
pub(crate) struct Deadlined<F>(pub F);

impl<T, R: CheckResult, F: AsyncFnMut(T) -> R> Checker<T> for Deadlined<F> {
    fn watched(&mut self, value: T, watch: &dyn Fn(bool)) -> impl Future<Output = Outcome> {
        let check = &mut self.0;
        async move { judged(caught_polls(watching(watch, check(value))).await) }
    }
}

/// `future`, `watch` told `true` just before each of its polls and `false` after it: a check that
/// waits is watched only while it runs, never between its polls, where the runtime runs other
/// tasks, nor in the try's own futures around it. A poll that panics leaves its comparisons to be
/// taken after, as a check that returns does.
///
/// Not an `async fn`: one keeps its argument and the pinned copy of it both, so each wrapper
/// doubles the future it wraps, and a debug build polls each on the stack. The future is on the
/// heap, and this one holds only where it is.
fn watching<F: Future>(watch: &dyn Fn(bool), future: F) -> impl Future<Output = F::Output> {
    let mut future = Box::pin(future);
    poll_fn(move |cx| {
        watch(true);
        let polled = future.as_mut().poll(cx);
        watch(false);
        polled
    })
}

/// What a try sets on its thread for as long as it runs: a thread-local's value for the try,
/// swapped in, and back out, by [`Scope::swap`].
pub(crate) trait Scope {
    /// Swaps the try's value with the thread's: in, and then, called again, back out.
    fn swap(&mut self);
}

/// `future`, run inside `scope`: the scope entered for each poll of the future and left after it,
/// so what a try sets holds wherever and whenever it's polled, and nowhere between its polls, where
/// a task the check spawned may run.
///
/// On the heap, and not an `async fn`, as [`watching`] is: a try is wrapped twice in it.
pub(crate) fn within<S: Scope, F: Future>(
    scope: &mut S,
    future: F,
) -> impl Future<Output = F::Output> {
    let mut future = Box::pin(future);
    poll_fn(move |cx| {
        scope.swap();
        let polled = future.as_mut().poll(cx);
        scope.swap();
        polled
    })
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

/// `future`, pinned where it is and polled once under a waker that does nothing: whether it's ready
/// yet, as a test looks, or as a step drawn outside a try, where drawing can't wait, is taken.
pub(crate) fn polled_once<F: Future>(future: F) -> Poll<F::Output> {
    let mut future = std::pin::pin!(future);
    future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
}

#[cfg(test)]
mod tests;
