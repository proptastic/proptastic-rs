//! The points a lock or other synchronisation proptastic hands the code calls, so that steps on
//! threads can switch at it (decision 39, and the `lock` binding): each does nothing off a
//! schedule, and says so, so the caller does the plain thing; on one, it's a point where another
//! thread may go on. [`lock`](crate::lock)'s [`Mutex`](crate::sync::Mutex) calls them now; the
//! rest of `proptastic::sync`, its `RwLock`, `Condvar` and atomics, will call these too, so one
//! scheduler serves them all.

use super::schedule;

/// A point before `at`, where another thread may go on: `takes "account"`, which a preemption here
/// names, `paused before it takes "account"`. Whether the calling thread takes steps on a schedule.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "proptastic::sync's atomics will call it")
)]
pub(crate) fn point(at: &str) -> bool {
    schedule::current().map(|worker| worker.point(at)).is_some()
}

/// Takes the lock `key`, shown as `shown`, on a schedule: a point first, then a wait while any
/// thread holds it, this one too, as a lock isn't reentrant, so locking it again is a deadlock.
/// Whether the calling thread is on a schedule; off one, the caller takes the lock itself.
pub(crate) fn acquire(key: u64, shown: &str) -> bool {
    schedule::current()
        .map(|worker| worker.acquire(key, shown))
        .is_some()
}

/// Lets the lock `key`, shown as `shown`, go on a schedule, so a thread waiting for it can go on;
/// off one, nothing.
pub(crate) fn release(key: u64, shown: &str) {
    if let Some(worker) = schedule::current() {
        worker.release(key, shown);
    }
}
