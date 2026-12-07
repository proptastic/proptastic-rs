//! One try's future, polled inside the try's scope: AS1's answer to the library's thread-locals.
//!
//! The library keeps a try's context in thread-locals: whether the thread is inside a try (so the
//! panic hook stays quiet and notes where it panicked), `classify`'s labels, `target`'s scores,
//! the handles pool. A sync check runs start to finish on one thread, inside that scope. A future
//! doesn't: between two polls the runtime runs other tasks on the same thread (current-thread
//! tokio, actix), and a multi-thread runtime may poll it next on another thread. So the scope is
//! entered for each poll and left after it, and what the try gathered travels with the future,
//! never with the thread. A task the check spawned runs outside every poll of it, so its panic is
//! loud, as it should be: the runtime, not proptastic, owns it.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::panic::{self, AssertUnwindSafe};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::Duration;

/// Where a panic was raised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

/// How a try ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Passed,
    Failed {
        message: String,
        at: Option<Place>,
    },
    /// Still pending when its time ran out; the future was dropped, so it stopped at its last
    /// `.await`, as a thread can't be stopped.
    TimedOut,
}

thread_local! {
    static INSIDE_A_TRY: Cell<bool> = const { Cell::new(false) };
    static PANICKED_AT: RefCell<Option<Place>> = const { RefCell::new(None) };
    /// The labels of the try whose poll is running on this thread: the library's `classify`.
    static LABELS: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// `classify(label)`, as the library's: counted for the try being polled on this thread. Outside
/// every try it's dropped, as the library drops one outside a property.
pub fn classify(label: &str) {
    LABELS.with(|labels| {
        if let Some(labels) = labels.borrow_mut().as_mut() {
            labels.push(label.to_string());
        }
    });
}

/// A try's future, its scope entered for each poll; its deadline, if any, a wall-clock one.
pub struct Tried<F> {
    future: Pin<Box<F>>,
    labels: Option<Vec<String>>,
    deadline: Option<Deadline>,
}

impl<F: Future> Tried<F> {
    pub fn new(future: F, timeout: Option<Duration>) -> Self {
        quiet_hook();
        Self {
            future: Box::pin(future),
            labels: Some(Vec::new()),
            deadline: timeout.map(Deadline::new),
        }
    }
}

/// What a try's future gives: how it ended, its output if it passed, and the labels it counted.
pub struct Outcome<O> {
    pub ended: Ended,
    pub output: Option<O>,
    pub labels: Vec<String>,
}

impl<F: Future> Future for Tried<F> {
    type Output = Outcome<F::Output>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = &mut *self;
        if let Some(deadline) = &this.deadline {
            if deadline.passed() {
                return Poll::Ready(this.ended(Ended::TimedOut, None));
            }
            deadline.wake_with(cx.waker());
        }
        // The scope, entered for this poll alone: an outer try's (a try inside a try) is kept.
        let outer_inside = INSIDE_A_TRY.with(|inside| inside.replace(true));
        let outer_labels = LABELS.with(|labels| labels.replace(this.labels.take()));
        let polled = panic::catch_unwind(AssertUnwindSafe(|| this.future.as_mut().poll(cx)));
        this.labels = LABELS.with(|labels| labels.replace(outer_labels));
        INSIDE_A_TRY.with(|inside| inside.set(outer_inside));
        let at = PANICKED_AT.with(RefCell::take);
        match polled {
            Ok(Poll::Pending) => Poll::Pending,
            Ok(Poll::Ready(output)) => Poll::Ready(this.ended(Ended::Passed, Some(output))),
            Err(payload) => {
                let message = message(payload.as_ref());
                Poll::Ready(this.ended(Ended::Failed { message, at }, None))
            }
        }
    }
}

impl<F> Tried<F> {
    fn ended<O>(&mut self, ended: Ended, output: Option<O>) -> Outcome<O> {
        if let Some(deadline) = &self.deadline {
            deadline.cancel();
        }
        Outcome {
            ended,
            output,
            labels: self.labels.take().unwrap_or_default(),
        }
    }
}

/// A wall-clock deadline that needs no runtime: a thread parked until it, which wakes the try's
/// waker so the try is polled once more and sees it passed. Real time, never a runtime's paused
/// clock, so `start_paused` can't hide a try that never finishes.
struct Deadline {
    shared: Arc<Shared>,
    timer: thread::Thread,
}

struct Shared {
    passed: AtomicBool,
    cancelled: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

impl Shared {
    /// Parks until `timeout` passes, then marks it passed and wakes the try; returns early once
    /// the try has ended.
    fn wait(&self, timeout: Duration) {
        let start = std::time::Instant::now();
        while !self.cancelled.load(Ordering::SeqCst) {
            let left = timeout.saturating_sub(start.elapsed());
            if left.is_zero() {
                self.passed.store(true, Ordering::SeqCst);
                self.wake();
                return;
            }
            thread::park_timeout(left);
        }
    }

    fn wake(&self) {
        if let Some(waker) = self.waker.lock().ok().and_then(|mut slot| slot.take()) {
            waker.wake();
        }
    }
}

impl Deadline {
    fn new(timeout: Duration) -> Self {
        let shared = Arc::new(Shared {
            passed: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            waker: Mutex::new(None),
        });
        let theirs = Arc::clone(&shared);
        let timer = thread::spawn(move || theirs.wait(timeout));
        Self {
            shared,
            timer: timer.thread().clone(),
        }
    }

    fn passed(&self) -> bool {
        self.shared.passed.load(Ordering::SeqCst)
    }

    fn wake_with(&self, waker: &Waker) {
        if let Ok(mut slot) = self.shared.waker.lock() {
            *slot = Some(waker.clone());
        }
    }

    fn cancel(&self) {
        self.shared.cancelled.store(true, Ordering::SeqCst);
        self.timer.unpark();
    }
}

impl Drop for Deadline {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// The library's hook: quiet, noting the place, only on a thread inside a try's poll.
fn quiet_hook() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if INSIDE_A_TRY.with(Cell::get) {
                let at = info.location().map(|location| Place {
                    file: location.file().to_string(),
                    line: location.line(),
                    column: location.column(),
                });
                PANICKED_AT.with(|place| place.replace(at));
            } else {
                previous(info);
            }
        }));
    });
}

fn message(payload: &(dyn Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "the check panicked with a value that isn't text".to_string()
    }
}
