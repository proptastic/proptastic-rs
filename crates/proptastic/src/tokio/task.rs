//! `tokio::spawn`, seen by steps on tasks: [`spawn`] inside a task proptastic plays hands the
//! future to proptastic's executor, which plays it beside the steps' tasks; anywhere else it's
//! `tokio::spawn`. Either way its [`JoinHandle`] gives its output, or a [`JoinError`] when it
//! panicked or was cancelled, as tokio's does.

use std::any::Any;
use std::error::Error;
use std::fmt::{self, Debug, Display};
use std::future::Future;
use std::panic::{self, AssertUnwindSafe};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use crate::threads::tasks::hooks;

/// Runs `future` as a task of its own, as `tokio::spawn` does: inside a task proptastic plays, as
/// one of the executor's, played beside the steps' tasks on every schedule and cut off where it is
/// once they're done; anywhere else, on the tokio runtime it's called on, which there must be.
pub fn spawn<F>(future: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    if !hooks::spawns() {
        return JoinHandle {
            joined: Joined::Tokio(::tokio::spawn(future)),
        };
    }
    let slot = Arc::new(Slot::default());
    hooks::join(Box::pin(Spawned {
        future: Some(Box::pin(future)),
        slot: Arc::clone(&slot),
    }));
    JoinHandle {
        joined: Joined::Played(slot),
    }
}

/// A spawned task's handle, as tokio's `JoinHandle`: awaited, its output, or a [`JoinError`] when
/// it panicked or was cancelled. Dropped, the task goes on.
#[derive(Debug)]
pub struct JoinHandle<T> {
    joined: Joined<T>,
}

/// Where a spawned task runs: on tokio's runtime, or on proptastic's executor.
#[derive(Debug)]
enum Joined<T> {
    Tokio(::tokio::task::JoinHandle<T>),
    Played(Arc<Slot<T>>),
}

impl<T> JoinHandle<T> {
    /// Cancels the task, as tokio's `abort` does: awaited after, unless it had finished, the handle
    /// gives a cancelled [`JoinError`].
    pub fn abort(&self) {
        match &self.joined {
            Joined::Tokio(handle) => handle.abort(),
            Joined::Played(slot) => {
                let task = {
                    let mut ending = slot.locked();
                    ending.aborted = true;
                    ending.task.take()
                };
                if let Some(task) = task {
                    task.wake();
                }
            }
        }
    }

    /// Whether the task has finished, by ending, panicking or being cancelled.
    pub fn is_finished(&self) -> bool {
        match &self.joined {
            Joined::Tokio(handle) => handle.is_finished(),
            Joined::Played(slot) => slot.locked().finished,
        }
    }
}

impl<T> Future for JoinHandle<T> {
    type Output = Result<T, JoinError>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        match &mut self.joined {
            Joined::Tokio(handle) => Pin::new(handle).poll(cx).map_err(|error| JoinError {
                repr: Repr::Tokio(error),
            }),
            Joined::Played(slot) => {
                let mut ending = slot.locked();
                match ending.output.take() {
                    Some(output) => Poll::Ready(output),
                    None => {
                        ending.joiner = Some(cx.waker().clone());
                        Poll::Pending
                    }
                }
            }
        }
    }
}

/// How a played task ends, shared by the task and its handle.
#[derive(Debug)]
struct Slot<T>(Mutex<Ending<T>>);

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self(Mutex::new(Ending {
            output: None,
            finished: false,
            aborted: false,
            joiner: None,
            task: None,
        }))
    }
}

impl<T> Slot<T> {
    /// How it ends, locked. Nothing panics holding it, so it's never poisoned; if it were, what's
    /// in it is still whole.
    fn locked(&self) -> MutexGuard<'_, Ending<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The task ended with `output`: the handle awaiting it, if one is, is woken.
    fn end(&self, output: Result<T, JoinError>) {
        let joiner = {
            let mut ending = self.locked();
            ending.output = Some(output);
            ending.finished = true;
            ending.joiner.take()
        };
        if let Some(joiner) = joiner {
            joiner.wake();
        }
    }
}

/// A played task's ending: its output until the handle takes it, whether it has finished or been
/// aborted, and the wakers of the handle awaiting it and of the task itself.
#[derive(Debug)]
struct Ending<T> {
    output: Option<Result<T, JoinError>>,
    finished: bool,
    aborted: bool,
    joiner: Option<Waker>,
    task: Option<Waker>,
}

/// A spawned future as the executor plays it: polled until it ends, panics or is aborted, each
/// told to its handle; dropped before then, cut off at the play's end, it's cancelled.
struct Spawned<F: Future> {
    future: Option<Pin<Box<F>>>,
    slot: Arc<Slot<F::Output>>,
}

impl<F: Future> Future for Spawned<F> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let aborted = {
            let mut ending = self.slot.locked();
            ending.task = Some(cx.waker().clone());
            ending.aborted
        };
        let Some(future) = self.future.as_mut() else {
            return Poll::Ready(());
        };
        let output = if aborted {
            Err(JoinError::cancelled())
        } else {
            match panic::catch_unwind(AssertUnwindSafe(|| future.as_mut().poll(cx))) {
                Ok(Poll::Pending) => return Poll::Pending,
                Ok(Poll::Ready(output)) => Ok(output),
                Err(payload) => Err(JoinError {
                    repr: Repr::Panic(Mutex::new(payload)),
                }),
            }
        };
        self.future = None;
        self.slot.end(output);
        Poll::Ready(())
    }
}

impl<F: Future> Drop for Spawned<F> {
    fn drop(&mut self) {
        if self.future.take().is_some() {
            self.slot.end(Err(JoinError::cancelled()));
        }
    }
}

/// Why a spawned task gave no output, as tokio's `JoinError`: it panicked, or it was cancelled, by
/// `abort` or, played, by the play's end.
pub struct JoinError {
    repr: Repr,
}

/// A `JoinError`: tokio's own, or a played task's.
enum Repr {
    Tokio(::tokio::task::JoinError),
    /// The panic's payload, behind a lock so the error is `Sync`, as tokio's is.
    Panic(Mutex<Box<dyn Any + Send>>),
    Cancelled,
}

impl JoinError {
    fn cancelled() -> Self {
        Self {
            repr: Repr::Cancelled,
        }
    }

    /// Whether the task was cancelled.
    pub fn is_cancelled(&self) -> bool {
        match &self.repr {
            Repr::Tokio(error) => error.is_cancelled(),
            Repr::Panic(_) => false,
            Repr::Cancelled => true,
        }
    }

    /// Whether the task panicked.
    pub fn is_panic(&self) -> bool {
        match &self.repr {
            Repr::Tokio(error) => error.is_panic(),
            Repr::Panic(_) => true,
            Repr::Cancelled => false,
        }
    }

    /// The panic's payload, or this error back when the task didn't panic.
    ///
    /// # Errors
    ///
    /// As tokio's: when the task didn't panic, with the error back.
    pub fn try_into_panic(self) -> Result<Box<dyn Any + Send>, Self> {
        match self.repr {
            Repr::Tokio(error) => error.try_into_panic().map_err(|error| Self {
                repr: Repr::Tokio(error),
            }),
            Repr::Panic(payload) => {
                Ok(payload.into_inner().unwrap_or_else(PoisonError::into_inner))
            }
            Repr::Cancelled => Err(self),
        }
    }

    /// The panic's payload, to resume it with `std::panic::resume_unwind`.
    ///
    /// # Panics
    ///
    /// When the task didn't panic, as tokio's does.
    #[track_caller]
    pub fn into_panic(self) -> Box<dyn Any + Send> {
        self.try_into_panic()
            .unwrap_or_else(|error| panic!("`JoinError` reason is not a panic: {error}"))
    }
}

impl Display for JoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.repr {
            Repr::Tokio(error) => Display::fmt(error, f),
            Repr::Panic(_) => f.write_str("task panicked"),
            Repr::Cancelled => f.write_str("task was cancelled"),
        }
    }
}

impl Debug for JoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.repr {
            Repr::Tokio(error) => Debug::fmt(error, f),
            Repr::Panic(_) => f.write_str("JoinError::Panic(..)"),
            Repr::Cancelled => f.write_str("JoinError::Cancelled"),
        }
    }
}

impl Error for JoinError {}
