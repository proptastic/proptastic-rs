//! A wall-clock deadline for an async try, which needs no runtime (R39): one thread for the process
//! waits for the nearest deadline and, when it passes, wakes the try, so the try is polled once more
//! and sees the time is up. Real time, never a runtime's paused clock, so tokio's `start_paused`
//! can't hide a try that never finishes.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::task::{Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

/// `future`, unless it's still waiting `wait` after it was first polled: then none, and the future
/// is dropped, stopping it at the `.await` it was waiting on. One ready on its first poll costs no
/// deadline.
pub(crate) async fn unless_stuck<F: Future>(wait: Duration, future: F) -> Option<F::Output> {
    let mut future = pin!(future);
    let mut started = None;
    let mut deadline: Option<Arc<Due>> = None;
    poll_fn(|cx| {
        let start = *started.get_or_insert_with(Instant::now);
        if let Poll::Ready(output) = future.as_mut().poll(cx) {
            return Poll::Ready(Some(output));
        }
        if start.elapsed() >= wait {
            return Poll::Ready(None);
        }
        match &deadline {
            Some(due) => due.wakes(cx.waker()),
            None => deadline = Some(Due::at(start + wait, cx.waker())),
        }
        Poll::Pending
    })
    .await
}

/// One try's deadline: the waker of its last poll, which the timer takes and wakes once it passes.
struct Due(Mutex<Option<Waker>>);

impl Due {
    /// A deadline at `when` that wakes `waker`, kept by the timer for as long as the try keeps it.
    fn at(when: Instant, waker: &Waker) -> Arc<Self> {
        let due = Arc::new(Self(Mutex::new(Some(waker.clone()))));
        timer().add(when, Arc::downgrade(&due));
        due
    }

    /// Wakes `waker` when the deadline passes, in place of the last poll's.
    fn wakes(&self, waker: &Waker) {
        if let Ok(mut kept) = self.0.lock() {
            *kept = Some(waker.clone());
        }
    }

    /// Wakes the try, its deadline passed.
    fn pass(&self) {
        let waker = self.0.lock().ok().and_then(|mut kept| kept.take());
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// The deadlines not yet passed, and the condition the timer waits on for a nearer one. A try that
/// ends first drops its deadline, which the timer then finds gone.
struct Timer {
    deadlines: Mutex<Vec<(Instant, Weak<Due>)>>,
    added: Condvar,
}

/// The process's one timer, its thread started with the first deadline.
fn timer() -> &'static Timer {
    static TIMER: OnceLock<Timer> = OnceLock::new();
    TIMER.get_or_init(|| {
        // A thread that can't be started wakes no try: a stuck one then waits, as a sync one does.
        let _detached = thread::Builder::new()
            .name("proptastic-deadlines".into())
            .spawn(|| timer().run());
        Timer {
            deadlines: Mutex::new(Vec::new()),
            added: Condvar::new(),
        }
    })
}

impl Timer {
    fn add(&self, when: Instant, due: Weak<Due>) {
        self.locked().push((when, due));
        self.added.notify_one();
    }

    /// The deadlines, locked. Nothing panics holding them, so none is ever poisoned; if one were,
    /// the deadlines in it are still whole.
    fn locked(&self) -> MutexGuard<'_, Vec<(Instant, Weak<Due>)>> {
        self.deadlines
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for each deadline in turn, for as long as the process runs, waking each try still
    /// waiting as its deadline passes.
    fn run(&self) {
        loop {
            for due in self.passed().iter().filter_map(Weak::upgrade) {
                due.pass();
            }
        }
    }

    /// The deadlines that have passed, taken out, once one has.
    fn passed(&self) -> Vec<Weak<Due>> {
        let mut deadlines = self.locked();
        loop {
            let now = Instant::now();
            let (passed, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut *deadlines)
                .into_iter()
                .partition(|(when, _)| when.saturating_duration_since(now).is_zero());
            *deadlines = waiting;
            if !passed.is_empty() {
                return passed.into_iter().map(|(_, due)| due).collect();
            }
            deadlines = match deadlines.iter().map(|(when, _)| *when).min() {
                Some(nearest) => {
                    let left = nearest.saturating_duration_since(now);
                    let waited = self.added.wait_timeout(deadlines, left);
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
                None => self
                    .added
                    .wait(deadlines)
                    .unwrap_or_else(PoisonError::into_inner),
            };
        }
    }
}

#[cfg(test)]
mod tests;
