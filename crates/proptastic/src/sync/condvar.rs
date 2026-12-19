//! [`Condvar`]: std's, whose waits and notifies steps on threads see.

use std::fmt::{self, Debug};
use std::panic::Location;
use std::sync::{LockResult, PoisonError};
use std::time::Duration;

use super::mutex::{Held, MutexGuard};
use crate::threads::points::{self, Ident};

/// std's `Condvar`, for a [`Mutex`](super::Mutex) of `proptastic::sync`'s, which steps on threads
/// see: on a schedule, a wait lets the lock go until a notify wakes it, and a notify is a point
/// first. A timed wait's time runs out only when no thread could go on, as no time passes on a
/// schedule but what the waits say; nothing wakes for no reason. A thread waiting for a notify no
/// thread will give is a deadlock, named. Anywhere but on a schedule it's std's, at std's cost.
pub struct Condvar {
    ident: Ident,
    inner: std::sync::Condvar,
}

/// Whether a timed wait's time ran out: std's, which only std can make, so a [`Condvar`] of
/// `proptastic::sync`'s gives its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitTimeoutResult(bool);

impl WaitTimeoutResult {
    /// Whether the wait ended as its time ran out.
    pub fn timed_out(&self) -> bool {
        self.0
    }
}

impl Condvar {
    /// A condition variable, named where it's made: `Condvar made at mailbox.rs:9`.
    #[track_caller]
    pub const fn new() -> Self {
        Self {
            ident: Ident::made("Condvar", Location::caller()),
            inner: std::sync::Condvar::new(),
        }
    }

    /// Lets `guard`'s lock go and waits for a notify, then takes the lock again.
    ///
    /// # Errors
    ///
    /// As std's: when a thread panicked holding it, the lock is poisoned, and the `Err` holds the
    /// guard.
    pub fn wait<'a, T>(&self, guard: MutexGuard<'a, T>) -> LockResult<MutexGuard<'a, T>> {
        match self.scheduled(guard, None) {
            Scheduled::On(waited) => waited.map(|(guard, _)| guard).map_err(unpaired),
            Scheduled::Off(guard) => {
                let MutexGuard { guard, held } = guard;
                rejoined(self.inner.wait(guard), held)
            }
        }
    }

    /// Waits for a notify while `condition` holds of what `guard` guards.
    ///
    /// # Errors
    ///
    /// As std's: when a thread panicked holding it, the lock is poisoned, and the `Err` holds the
    /// guard.
    pub fn wait_while<'a, T, F>(
        &self,
        mut guard: MutexGuard<'a, T>,
        mut condition: F,
    ) -> LockResult<MutexGuard<'a, T>>
    where
        F: FnMut(&mut T) -> bool,
    {
        while condition(&mut *guard) {
            guard = self.wait(guard)?;
        }
        Ok(guard)
    }

    /// Lets `guard`'s lock go and waits for a notify, or until `timeout` runs out, then takes the
    /// lock again. On a schedule, the time runs out only when no thread could go on.
    ///
    /// # Errors
    ///
    /// As std's: when a thread panicked holding it, the lock is poisoned, and the `Err` holds the
    /// guard.
    pub fn wait_timeout<'a, T>(
        &self,
        guard: MutexGuard<'a, T>,
        timeout: Duration,
    ) -> LockResult<(MutexGuard<'a, T>, WaitTimeoutResult)> {
        match self.scheduled(guard, Some(timeout)) {
            Scheduled::On(waited) => waited,
            Scheduled::Off(guard) => {
                let MutexGuard { guard, held } = guard;
                let (guard, ended) = match self.inner.wait_timeout(guard, timeout) {
                    Ok((guard, ended)) => (Ok(guard), ended),
                    Err(poisoned) => {
                        let (guard, ended) = poisoned.into_inner();
                        (Err(PoisonError::new(guard)), ended)
                    }
                };
                paired(rejoined(guard, held), WaitTimeoutResult(ended.timed_out()))
            }
        }
    }

    /// Waits for a notify while `condition` holds of what `guard` guards, or until `timeout` runs
    /// out: then the time ran out only if `condition` still holds.
    ///
    /// # Errors
    ///
    /// As std's: when a thread panicked holding it, the lock is poisoned, and the `Err` holds the
    /// guard.
    pub fn wait_timeout_while<'a, T, F>(
        &self,
        mut guard: MutexGuard<'a, T>,
        timeout: Duration,
        mut condition: F,
    ) -> LockResult<(MutexGuard<'a, T>, WaitTimeoutResult)>
    where
        F: FnMut(&mut T) -> bool,
    {
        while condition(&mut *guard) {
            let (again, ended) = self.wait_timeout(guard, timeout)?;
            guard = again;
            if ended.timed_out() {
                let timed_out = condition(&mut *guard);
                return Ok((guard, WaitTimeoutResult(timed_out)));
            }
        }
        Ok((guard, WaitTimeoutResult(false)))
    }

    /// Wakes the thread waiting longest, if any. On a schedule, a point first.
    pub fn notify_one(&self) {
        if !points::notify_one(&self.ident) {
            self.inner.notify_one();
        }
    }

    /// Wakes every thread waiting. On a schedule, a point first.
    pub fn notify_all(&self) {
        if !points::notify_all(&self.ident) {
            self.inner.notify_all();
        }
    }

    /// On a schedule, the wait as the schedule takes it: `guard`'s lock let go, std's too, until a
    /// notify or the time running out, then taken again. Off one, `guard` back.
    fn scheduled<'a, T>(
        &self,
        guard: MutexGuard<'a, T>,
        timeout: Option<Duration>,
    ) -> Scheduled<'a, T> {
        if !points::scheduled() {
            return Scheduled::Off(guard);
        }
        let MutexGuard { guard, held } = guard;
        let mutex = held.mutex;
        // The schedule lets the lock go itself, as it waits.
        std::mem::forget(held);
        drop(guard);
        let timed_out = points::wait(&self.ident, &mutex.ident, timeout) == Some(true);
        Scheduled::On(paired(
            mutex.guarded(mutex.data.lock()),
            WaitTimeoutResult(timed_out),
        ))
    }
}

/// A wait on a schedule, done, or a guard to wait with off one.
enum Scheduled<'a, T> {
    On(LockResult<(MutexGuard<'a, T>, WaitTimeoutResult)>),
    Off(MutexGuard<'a, T>),
}

/// std's guard back from a wait, with what says it's held.
fn rejoined<'a, T>(
    waited: LockResult<std::sync::MutexGuard<'a, T>>,
    held: Held<'a, T>,
) -> LockResult<MutexGuard<'a, T>> {
    match waited {
        Ok(guard) => Ok(MutexGuard { guard, held }),
        Err(poisoned) => Err(PoisonError::new(MutexGuard {
            guard: poisoned.into_inner(),
            held,
        })),
    }
}

/// A guard, poisoned or not, beside how its wait ended.
fn paired<G>(guard: LockResult<G>, ended: WaitTimeoutResult) -> LockResult<(G, WaitTimeoutResult)> {
    match guard {
        Ok(guard) => Ok((guard, ended)),
        Err(poisoned) => Err(PoisonError::new((poisoned.into_inner(), ended))),
    }
}

/// A poisoned guard, without how its wait ended.
fn unpaired<G>(poisoned: PoisonError<(G, WaitTimeoutResult)>) -> PoisonError<G> {
    PoisonError::new(poisoned.into_inner().0)
}

impl Default for Condvar {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

/// As std's: `Condvar { .. }`.
impl Debug for Condvar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

#[cfg(test)]
mod tests;
