//! Locks for the state of steps run on threads (decision 39, the `lock` binding): where proptastic
//! runs steps on threads, taking one is a point where another thread may go on, a thread asking
//! for it while another holds it waits, and a deadlock is found and named, lock by lock. Anywhere
//! else, it's a plain lock.
//!
//! [`Mutex`] reads as std's, so code written against `std::sync::Mutex` takes it in its place: its
//! `lock` gives a [`LockResult`], poisoned when a thread panicked holding it, as std's is. It isn't
//! reentrant: taking it again on the thread that holds it is, on a schedule, a deadlock.

use std::fmt::{self, Debug};
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LockResult, PoisonError};

use crate::source_form::quoted;
use crate::threads::points;

/// The next lock's key: each lock is itself, whatever its name.
static KEYS: AtomicU64 = AtomicU64::new(0);

/// A lock named `name`, for the state of steps run on threads: `lock("account")`. Taking it is a
/// point where proptastic may run another thread, and a failure names it, `waits for "account"`.
/// Off a schedule it's a plain lock.
///
/// ```
/// use proptastic::lock;
///
/// let account = lock("account");
/// let held = account.lock().unwrap();
/// drop(held);
/// ```
pub fn lock(name: &str) -> Mutex<()> {
    Mutex {
        key: KEYS.fetch_add(1, Ordering::Relaxed),
        shown: quoted(name),
        data: std::sync::Mutex::new(()),
    }
}

/// A lock named `name`, guarding `value`, as proptastic's own tests take one: `Mutex::new` comes
/// with the rest of `proptastic::sync`, named by its place.
#[cfg(test)]
pub(crate) fn lock_of<T>(name: &str, value: T) -> Mutex<T> {
    Mutex {
        key: KEYS.fetch_add(1, Ordering::Relaxed),
        shown: quoted(name),
        data: std::sync::Mutex::new(value),
    }
}

/// A lock proptastic schedules, made by [`lock`], guarding a `T`.
pub struct Mutex<T> {
    key: u64,
    /// Its name as a failure shows it: `"account"`.
    shown: String,
    data: std::sync::Mutex<T>,
}

impl<T> Mutex<T> {
    /// Takes the lock, waiting while another thread holds it, and gives what it guards until the
    /// guard is dropped. On a schedule, it's a point first, and the wait is the schedule's: another
    /// thread goes on.
    pub fn lock(&self) -> LockResult<MutexGuard<'_, T>> {
        let scheduled = points::acquire(self.key, &self.shown);
        let held = Held {
            mutex: self,
            scheduled,
        };
        match self.data.lock() {
            Ok(guard) => Ok(MutexGuard { guard, held }),
            Err(poisoned) => Err(PoisonError::new(MutexGuard {
                guard: poisoned.into_inner(),
                held,
            })),
        }
    }
}

impl<T> Debug for Mutex<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Mutex({})", self.shown)
    }
}

/// What a taken [`Mutex`] guards, until it's dropped and the lock let go.
pub struct MutexGuard<'a, T> {
    // Dropped first, so the lock is free before the schedule hears it was let go.
    guard: std::sync::MutexGuard<'a, T>,
    held: Held<'a, T>,
}

/// A lock held, which the schedule hears is let go when this is dropped, if it was taken on one.
struct Held<'a, T> {
    mutex: &'a Mutex<T>,
    scheduled: bool,
}

impl<T> Drop for Held<'_, T> {
    fn drop(&mut self) {
        if self.scheduled {
            points::release(self.mutex.key, &self.mutex.shown);
        }
    }
}

impl<T> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.guard
    }
}

impl<T> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.guard
    }
}

impl<T: Debug> Debug for MutexGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} held by {:?}", *self.guard, self.held.mutex)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_a_schedule_a_lock_is_a_plain_lock() {
        let account = lock("account");
        assert_eq!(format!("{account:?}"), "Mutex(\"account\")");
        let mut held = account.lock().unwrap();
        *held = ();
        assert_eq!(format!("{held:?}"), "() held by Mutex(\"account\")");
        assert!(account.data.try_lock().is_err());
        drop(held);
        assert!(account.data.try_lock().is_ok());
    }

    #[test]
    fn each_lock_is_itself_whatever_its_name() {
        assert_ne!(lock("a").key, lock("a").key);
    }

    #[test]
    fn a_lock_a_thread_panicked_holding_is_poisoned_as_std_s_is() {
        let account = lock("account");
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = account.lock().unwrap();
            panic!("while holding it");
        }));
        let poisoned = account.lock().unwrap_err();
        assert_eq!(*poisoned.into_inner(), ());
    }
}
