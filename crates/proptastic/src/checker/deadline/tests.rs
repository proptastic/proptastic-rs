use super::*;
use std::future::pending;

use tokio::time::sleep;

/// A runtime of tokio's on this thread, its clock paused when `paused`, as `start_paused` pauses it.
fn runtime(paused: bool) -> tokio::runtime::Runtime {
    let mut builder = tokio::runtime::Builder::new_current_thread();
    builder.enable_time().start_paused(paused);
    builder.build().unwrap()
}

#[test]
fn a_future_ready_at_once_is_given_whatever_its_wait() {
    let runtime = runtime(false);
    assert_eq!(
        runtime.block_on(unless_stuck(Duration::ZERO, async { 7 })),
        Some(7)
    );
}

#[test]
fn a_future_still_waiting_at_its_deadline_is_dropped() {
    let runtime = runtime(false);
    let dropped = Arc::new(Mutex::new(false));
    let noted = Arc::clone(&dropped);
    let never = async move {
        let _noted = Noted(noted);
        pending::<()>().await;
    };
    let start = Instant::now();
    let given = runtime.block_on(unless_stuck(Duration::from_millis(200), never));
    assert_eq!(given, None);
    assert!(start.elapsed() >= Duration::from_millis(200));
    assert!(*dropped.lock().unwrap(), "the future is dropped");
}

/// Notes that it was dropped.
struct Noted(Arc<Mutex<bool>>);

impl Drop for Noted {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = true;
    }
}

/// `future` unless stuck after `wait`, and when it ended, from `start`.
async fn timed<F: Future>(
    start: Instant,
    wait: Duration,
    future: F,
) -> (Option<F::Output>, Duration) {
    let given = unless_stuck(wait, future).await;
    (given, start.elapsed())
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
