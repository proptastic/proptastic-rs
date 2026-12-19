//! [`Mutex`]: std's, which steps on threads see taken and let go.

use std::fmt::{self, Debug};
use std::ops::{Deref, DerefMut};
use std::panic::Location;
use std::sync::{LockResult, PoisonError, TryLockError, TryLockResult};

use crate::threads::locks::View;
use crate::threads::points::{self, Ident};

/// std's `Mutex`, which steps on threads see: taking it is a point where another thread may go on,
/// and a thread asking for it while another holds it waits while another runs. It isn't reentrant:
/// taking it again on the thread that holds it is, on a schedule, a deadlock. A thread that panics
/// holding it poisons it, as std's does. Anywhere but on a schedule it's std's, at std's cost.
pub struct Mutex<T: ?Sized> {
    pub(super) ident: Ident,
    pub(super) data: std::sync::Mutex<T>,
}

impl<T> Mutex<T> {
    /// A lock guarding `value`, named where it's made: `Mutex made at bank.rs:9`.
    #[track_caller]
    pub const fn new(value: T) -> Self {
        Self {
            ident: Ident::made("Mutex", Location::caller()),
            data: std::sync::Mutex::new(value),
        }
    }

    /// A lock guarding `value`, named as `ident`.
    pub(crate) fn named(ident: Ident, value: T) -> Self {
        Self {
            ident,
            data: std::sync::Mutex::new(value),
        }
    }

    /// What it guards, poisoned or not, as std's gives it.
    ///
    /// # Errors
    ///
    /// As std's: when a thread panicked holding it, the lock is poisoned, and the `Err` holds the
    /// value.
    pub fn into_inner(self) -> LockResult<T> {
        self.data.into_inner()
    }
}

impl<T: ?Sized> Mutex<T> {
    /// Takes the lock, waiting while another thread holds it, and gives what it guards until the
    /// guard is dropped: an `Err` holding the guard when a thread panicked holding it. On a
    /// schedule, it's a point first, and the wait is the schedule's: another thread goes on.
    ///
    /// # Errors
    ///
    /// As std's: when a thread panicked holding it, the lock is poisoned, and the `Err` holds the
    /// guard.
    pub fn lock(&self) -> LockResult<MutexGuard<'_, T>> {
        points::lock(&self.ident, View::Whole);
        self.guarded(self.data.lock())
    }

    /// Takes the lock if no thread holds it, without waiting: `WouldBlock` when one does, and an
    /// `Err` holding the guard when a thread panicked holding it. On a schedule, a point first.
    ///
    /// # Errors
    ///
    /// As std's: `WouldBlock` when another thread holds it, and `Poisoned`, holding the guard, when
    /// a thread panicked holding it.
    pub fn try_lock(&self) -> TryLockResult<MutexGuard<'_, T>> {
        if points::try_lock(&self.ident, View::Whole) == Some(false) {
            return Err(TryLockError::WouldBlock);
        }
        // Made before std is asked, so a try std refuses lets go of what the schedule gave.
        let held = Held { mutex: self };
        match self.data.try_lock() {
            Ok(guard) => Ok(MutexGuard { guard, held }),
            Err(TryLockError::Poisoned(poisoned)) => {
                Err(TryLockError::Poisoned(PoisonError::new(MutexGuard {
                    guard: poisoned.into_inner(),
                    held,
                })))
            }
            Err(TryLockError::WouldBlock) => Err(TryLockError::WouldBlock),
        }
    }

    /// Whether a thread panicked holding it.
    pub fn is_poisoned(&self) -> bool {
        self.data.is_poisoned()
    }

    /// Takes away its poison, as std's `clear_poison` does.
    pub fn clear_poison(&self) {
        self.data.clear_poison();
    }

    /// What it guards, through the only reference to it, so no lock is taken.
    ///
    /// # Errors
    ///
    /// As std's: when a thread panicked holding it, the lock is poisoned, and the `Err` holds the
    /// reference.
    pub fn get_mut(&mut self) -> LockResult<&mut T> {
        self.data.get_mut()
    }

    /// std's guard, or its poison, as this lock's.
    pub(super) fn guarded<'a>(
        &'a self,
        taken: LockResult<std::sync::MutexGuard<'a, T>>,
    ) -> LockResult<MutexGuard<'a, T>> {
        match taken {
            Ok(guard) => Ok(self.guard(guard)),
            Err(poisoned) => Err(PoisonError::new(self.guard(poisoned.into_inner()))),
        }
    }

    fn guard<'a>(&'a self, guard: std::sync::MutexGuard<'a, T>) -> MutexGuard<'a, T> {
        MutexGuard {
            guard,
            held: Held { mutex: self },
        }
    }
}

impl<T: Default> Default for Mutex<T> {
    #[track_caller]
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T> From<T> for Mutex<T> {
    #[track_caller]
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

/// As std's: `Mutex { data: 5, poisoned: false, .. }`.
impl<T: ?Sized + Debug> Debug for Mutex<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.data.fmt(f)
    }
}

/// What a taken [`Mutex`] guards, until it's dropped and the lock let go.
pub struct MutexGuard<'a, T: ?Sized> {
    // Dropped first, so the lock is free, or poisoned, before the schedule hears it was let go.
    pub(super) guard: std::sync::MutexGuard<'a, T>,
    pub(super) held: Held<'a, T>,
}

/// A lock held, which the schedule hears is let go when this is dropped, when it's on one.
pub(super) struct Held<'a, T: ?Sized> {
    pub(super) mutex: &'a Mutex<T>,
}

impl<T: ?Sized> Drop for Held<'_, T> {
    fn drop(&mut self) {
        points::unlock(&self.mutex.ident, View::Whole);
    }
}

impl<T: ?Sized> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.guard
    }
}

impl<T: ?Sized> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.guard
    }
}

/// As std's: what it guards.
impl<T: ?Sized + Debug> Debug for MutexGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.guard.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::lock;
    use crate::threads::schedule::alone;

    #[test]
    fn off_a_schedule_a_lock_is_a_plain_lock() {
        let account = lock("account");
        assert_eq!(
            format!("{account:?}"),
            "Mutex { data: (), poisoned: false, .. }"
        );
        let mut held = account.lock().unwrap();
        *held = ();
        assert_eq!(format!("{held:?}"), "()");
        assert!(matches!(account.try_lock(), Err(TryLockError::WouldBlock)));
        drop(held);
        let mut taken = account.try_lock().unwrap();
        *taken = ();
        assert_eq!(format!("{taken:?}"), "()");
        assert!(matches!(account.try_lock(), Err(TryLockError::WouldBlock)));
        drop(taken);
        assert!(account.try_lock().is_ok());
    }

    #[test]
    fn a_mutex_guards_its_value_as_std_s_does() {
        let mut count = Mutex::new(1);
        *count.lock().unwrap() += 1;
        *count.get_mut().unwrap() += 1;
        assert_eq!(*count.lock().unwrap(), 3);
        assert_eq!(count.into_inner().unwrap(), 3);
        assert_eq!(*Mutex::<u8>::default().lock().unwrap(), 0);
        assert_eq!(*Mutex::from(7).lock().unwrap(), 7);
    }

    #[test]
    fn a_mutex_is_named_where_it_s_made() {
        let at = Location::caller();
        let made = Mutex::new(0);
        let default: Mutex<u8> = Mutex::default();
        let from = Mutex::from(0);
        assert_eq!(
            made.ident.name(),
            format!("Mutex made at mutex.rs:{}", at.line() + 1)
        );
        assert_eq!(
            default.ident.name(),
            format!("Mutex made at mutex.rs:{}", at.line() + 2)
        );
        assert_eq!(
            from.ident.name(),
            format!("Mutex made at mutex.rs:{}", at.line() + 3)
        );
    }

    #[test]
    fn each_lock_is_itself_whatever_its_name() {
        assert_ne!(lock("a").ident.key(), lock("a").ident.key());
    }

    #[test]
    fn a_lock_a_thread_panicked_holding_is_poisoned_as_std_s_is() {
        let mut account = Mutex::new(5);
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = account.lock().unwrap();
            panic!("while holding it");
        }));
        assert!(account.is_poisoned());
        let poisoned = account.lock().unwrap_err();
        assert_eq!(*poisoned.into_inner(), 5);
        let Err(TryLockError::Poisoned(tried)) = account.try_lock() else {
            panic!("poisoned");
        };
        assert_eq!(*tried.into_inner(), 5);
        assert!(account.get_mut().is_err());
        account.clear_poison();
        assert!(!account.is_poisoned());
        assert_eq!(*account.lock().unwrap(), 5);
    }

    #[test]
    fn on_a_schedule_taking_it_is_a_point_and_held_until_let_go() {
        let account = lock("account");
        let (ran, said, events) = alone(|| drop(account.lock().unwrap()));
        assert!(ran.is_ok());
        assert_eq!(said, ["takes \"account\""]);
        assert_eq!(events, ["locks \"account\"", "unlocks \"account\""]);
    }

    #[test]
    fn on_a_schedule_a_lock_let_go_as_a_panic_unwinds_is_said_poisoned() {
        let account = lock("account");
        let (ran, _, events) = alone(|| {
            let _held = account.lock().unwrap();
            panic!("while holding it");
        });
        assert!(ran.is_err());
        assert!(account.is_poisoned());
        assert_eq!(events, ["locks \"account\"", "poisons \"account\""]);
    }

    #[test]
    fn on_a_schedule_trying_it_is_a_point_and_held_until_let_go() {
        let account = lock("account");
        let (ran, said, events) = alone(|| {
            let taken = account.try_lock().is_ok();
            let held = account.lock().unwrap();
            let refused = matches!(account.try_lock(), Err(TryLockError::WouldBlock));
            drop(held);
            (taken, refused)
        });
        assert_eq!(ran.ok(), Some((true, true)));
        assert_eq!(
            said,
            [
                "tries to take \"account\"",
                "takes \"account\"",
                "tries to take \"account\"",
            ]
        );
        assert_eq!(
            events,
            [
                "locks \"account\"",
                "unlocks \"account\"",
                "locks \"account\"",
                "unlocks \"account\"",
            ]
        );
    }

    #[test]
    fn on_a_schedule_a_try_std_refuses_lets_go_of_what_the_schedule_gave() {
        let account = lock("account");
        let outside = account.lock().unwrap();
        let (ran, _, events) =
            alone(|| matches!(account.try_lock(), Err(TryLockError::WouldBlock)));
        drop(outside);
        assert_eq!(ran.ok(), Some(true));
        assert_eq!(events, ["locks \"account\"", "unlocks \"account\""]);
    }

    #[test]
    fn on_a_schedule_a_lock_taken_by_a_try_and_let_go_as_a_panic_unwinds_is_said_poisoned() {
        let account = lock("account");
        let (ran, _, events) = alone(|| {
            let _held = account.try_lock().unwrap();
            panic!("while holding it");
        });
        assert!(ran.is_err());
        assert!(account.is_poisoned());
        assert_eq!(events, ["locks \"account\"", "poisons \"account\""]);
    }
}
