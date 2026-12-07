//! What proptastic hears from inside a future it polls (R41): the [`proptastic::tokio`] shims name
//! a point before an operation, and hand over a task the code under test spawns, through a
//! thread-local set for each poll of a future proptastic plays, and only then. Outside one, a shim
//! finds none, and does what tokio does, at the cost of that one look.
//!
//! The executor hears both, for each poll of a task. A step taken one at a time, as a first step
//! is and as the steps are when an order of them is sought, is polled by [`Accompanied`], which
//! hears only the tasks it spawns and plays them beside it: there's no other task to switch to, so
//! a point there would be no point.
//!
//! [`proptastic::tokio`]: crate::tokio

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Wake, Waker};

use super::executor::Task;

/// What a poll said: the point a shim named before it waited, and the tasks it spawned.
#[derive(Default)]
pub(crate) struct Heard {
    pub before: Option<String>,
    pub spawned: Vec<Task<'static>>,
}

/// What a poll being heard has said so far, and whether its points are heard.
struct Hearing {
    #[cfg_attr(
        not(feature = "tokio"),
        expect(dead_code, reason = "only the `tokio` feature's shims make points")
    )]
    points: bool,
    heard: Heard,
}

thread_local! {
    /// What the future being polled has said so far, while proptastic polls one.
    static HEARING: RefCell<Option<Hearing>> = const { RefCell::new(None) };
}

/// Runs `poll`, the executor's poll of a task, hearing its points and its spawns: what it
/// returned, and what it said.
pub(crate) fn heard<R>(poll: impl FnOnce() -> R) -> (R, Heard) {
    hearing(true, poll)
}

/// Runs `poll`, a poll of a future taken one at a time, hearing its spawns.
fn spawns_heard<R>(poll: impl FnOnce() -> R) -> (R, Heard) {
    hearing(false, poll)
}

/// Runs `poll` hearing what it says, its `points` too or not.
fn hearing<R>(points: bool, poll: impl FnOnce() -> R) -> (R, Heard) {
    let hearing = Hearing {
        points,
        heard: Heard::default(),
    };
    let outer = HEARING.with(|cell| cell.replace(Some(hearing)));
    let polled = poll();
    let hearing = HEARING.with(|cell| cell.replace(outer));
    (
        polled,
        hearing.map(|hearing| hearing.heard).unwrap_or_default(),
    )
}

/// Whether a task the executor plays is being polled, on this thread, so a point is heard.
#[cfg(feature = "tokio")]
pub(crate) fn points() -> bool {
    HEARING.with(|cell| cell.borrow().as_ref().is_some_and(|hearing| hearing.points))
}

/// Whether a future proptastic plays is being polled, on this thread, so a task it spawns joins it.
#[cfg(feature = "tokio")]
pub(crate) fn spawns() -> bool {
    HEARING.with(|cell| cell.borrow().is_some())
}

/// The task being polled waits at a point before what `before` says, `locks at counter.rs:12`.
#[cfg(feature = "tokio")]
pub(crate) fn point(before: String) {
    HEARING.with(|cell| {
        if let Some(hearing) = cell.borrow_mut().as_mut() {
            hearing.heard.before = Some(before);
        }
    });
}

/// Hands `task` to what's polling the future being polled, to play beside it.
#[cfg(feature = "tokio")]
pub(crate) fn join(task: Task<'static>) {
    HEARING.with(|cell| {
        if let Some(hearing) = cell.borrow_mut().as_mut() {
            hearing.heard.spawned.push(task);
        }
    });
}

/// A future taken one at a time, polled with the tasks it spawns beside it, each polled when it's
/// woken, until the future is done, when those left are cut off where they are.
pub(crate) struct Accompanied<F> {
    future: Pin<Box<F>>,
    spawned: Vec<Beside>,
}

/// A task spawned beside a future taken one at a time, until it's done, and its waker's flag.
struct Beside {
    task: Option<Task<'static>>,
    woken: Arc<Flag>,
}

/// Whether a task beside a future has been woken since it was last polled, and the waker of what
/// polls the future, woken with it.
#[derive(Default)]
struct Flag {
    woken: AtomicBool,
    outer: Mutex<Option<Waker>>,
}

impl Wake for Flag {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.woken.store(true, Ordering::SeqCst);
        let outer = self
            .outer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(outer) = outer {
            outer.wake();
        }
    }
}

impl<F: Future> Accompanied<F> {
    /// `future`, with no task beside it yet.
    pub(crate) fn new(future: F) -> Self {
        Self {
            future: Box::pin(future),
            spawned: Vec::new(),
        }
    }

    /// `spawned`, each ready, beside the future from now on.
    fn joined(&mut self, spawned: Vec<Task<'static>>) {
        self.spawned.extend(spawned.into_iter().map(|task| Beside {
            task: Some(task),
            woken: Arc::new(Flag {
                woken: AtomicBool::new(true),
                outer: Mutex::default(),
            }),
        }));
    }

    /// Polls the `index`th task beside the future if it has been woken, `cx`'s waker woken with
    /// it from now on.
    fn beside(&mut self, index: usize, cx: &Context<'_>) {
        let beside = &mut self.spawned[index];
        *beside
            .woken
            .outer
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(cx.waker().clone());
        let Some(task) = beside.task.as_mut() else {
            return;
        };
        if !beside.woken.woken.swap(false, Ordering::SeqCst) {
            return;
        }
        let waker = Waker::from(Arc::clone(&beside.woken));
        let mut own = Context::from_waker(&waker);
        let (polled, heard) = spawns_heard(|| task.as_mut().poll(&mut own));
        if polled.is_ready() {
            beside.task = None;
        }
        self.joined(heard.spawned);
    }
}

impl<F: Future> Future for Accompanied<F> {
    type Output = F::Output;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let this = self.get_mut();
        let (polled, heard) = spawns_heard(|| this.future.as_mut().poll(cx));
        this.joined(heard.spawned);
        if polled.is_ready() {
            return polled;
        }
        let mut index = 0;
        while index < this.spawned.len() {
            this.beside(index, cx);
            index += 1;
        }
        Poll::Pending
    }
}
