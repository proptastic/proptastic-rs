//! [`RwLock`]: std's, whose read and write locks steps on threads see taken and let go.

use std::fmt::{self, Debug};
use std::ops::{Deref, DerefMut};
use std::panic::Location;
use std::sync::{LockResult, PoisonError, TryLockError, TryLockResult};

use crate::threads::locks::View;
use crate::threads::points::{self, Ident};

/// std's `RwLock`, which steps on threads see: taking its read or write lock is a point where
/// another thread may go on; any number of threads hold its read lock at once, and one its write
/// lock, alone; a thread asking for what it can't have yet waits while another runs. A thread that
/// panics holding its write lock poisons it, as std's does. Anywhere but on a schedule it's std's,
/// at std's cost.
pub struct RwLock<T: ?Sized> {
    ident: Ident,
    data: std::sync::RwLock<T>,
}

impl<T> RwLock<T> {
    /// A lock guarding `value`, named where it's made: `RwLock made at books.rs:9`.
    #[track_caller]
    pub const fn new(value: T) -> Self {
        Self {
            ident: Ident::made("RwLock", Location::caller()),
            data: std::sync::RwLock::new(value),
        }
    }

    /// What it guards, poisoned or not, as std's gives it.
    ///
    /// # Errors
    ///
    /// As std's: when a thread panicked holding it to write, the lock is poisoned, and the `Err`
    /// holds the value.
    pub fn into_inner(self) -> LockResult<T> {
        self.data.into_inner()
    }
}

impl<T: ?Sized> RwLock<T> {
    /// Takes its read lock, waiting while a thread holds its write lock. On a schedule, a point
    /// first, and the wait is the schedule's.
    ///
    /// # Errors
    ///
    /// As std's: when a thread panicked holding it to write, the lock is poisoned, and the `Err`
    /// holds the guard.
    pub fn read(&self) -> LockResult<RwLockReadGuard<'_, T>> {
        points::lock(&self.ident, View::Read);
        let held = self.held(View::Read);
        match self.data.read() {
            Ok(guard) => Ok(RwLockReadGuard { guard, held }),
            Err(poisoned) => Err(PoisonError::new(RwLockReadGuard {
                guard: poisoned.into_inner(),
                held,
            })),
        }
    }

    /// Takes its write lock, waiting while any thread holds it. On a schedule, a point first, and
    /// the wait is the schedule's.
    ///
    /// # Errors
    ///
    /// As std's: when a thread panicked holding it to write, the lock is poisoned, and the `Err`
    /// holds the guard.
    pub fn write(&self) -> LockResult<RwLockWriteGuard<'_, T>> {
        points::lock(&self.ident, View::Write);
        let held = self.held(View::Write);
        match self.data.write() {
            Ok(guard) => Ok(RwLockWriteGuard { guard, held }),
            Err(poisoned) => Err(PoisonError::new(RwLockWriteGuard {
                guard: poisoned.into_inner(),
                held,
            })),
        }
    }

    /// Takes its read lock if no thread holds its write lock, without waiting. On a schedule, a
    /// point first.
    ///
    /// # Errors
    ///
    /// As std's: `WouldBlock` when a thread holds it to write, and `Poisoned`, holding the guard,
    /// when a thread panicked holding it to write.
    pub fn try_read(&self) -> TryLockResult<RwLockReadGuard<'_, T>> {
        if points::try_lock(&self.ident, View::Read) == Some(false) {
            return Err(TryLockError::WouldBlock);
        }
        let held = self.held(View::Read);
        match self.data.try_read() {
            Ok(guard) => Ok(RwLockReadGuard { guard, held }),
            Err(TryLockError::Poisoned(poisoned)) => {
                Err(TryLockError::Poisoned(PoisonError::new(RwLockReadGuard {
                    guard: poisoned.into_inner(),
                    held,
                })))
            }
            Err(TryLockError::WouldBlock) => Err(TryLockError::WouldBlock),
        }
    }

    /// Takes its write lock if no thread holds it, without waiting. On a schedule, a point first.
    ///
    /// # Errors
    ///
    /// As std's: `WouldBlock` when another thread holds it, and `Poisoned`, holding the guard, when
    /// a thread panicked holding it to write.
    pub fn try_write(&self) -> TryLockResult<RwLockWriteGuard<'_, T>> {
        if points::try_lock(&self.ident, View::Write) == Some(false) {
            return Err(TryLockError::WouldBlock);
        }
        let held = self.held(View::Write);
        match self.data.try_write() {
            Ok(guard) => Ok(RwLockWriteGuard { guard, held }),
            Err(TryLockError::Poisoned(poisoned)) => {
                Err(TryLockError::Poisoned(PoisonError::new(RwLockWriteGuard {
                    guard: poisoned.into_inner(),
                    held,
                })))
            }
            Err(TryLockError::WouldBlock) => Err(TryLockError::WouldBlock),
        }
    }

    /// Whether a thread panicked holding its write lock.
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
    /// As std's: when a thread panicked holding it to write, the lock is poisoned, and the `Err`
    /// holds the reference.
    pub fn get_mut(&mut self) -> LockResult<&mut T> {
        self.data.get_mut()
    }

    /// Its `view` held, which the schedule hears is let go when dropped. A try std refuses drops
    /// it at once, letting go of what the schedule gave.
    fn held(&self, view: View) -> Held<'_> {
        Held {
            ident: &self.ident,
            view,
        }
    }
}

impl<T: Default> Default for RwLock<T> {
    #[track_caller]
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T> From<T> for RwLock<T> {
    #[track_caller]
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

/// As std's: `RwLock { data: 5, poisoned: false, .. }`.
impl<T: ?Sized + Debug> Debug for RwLock<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.data.fmt(f)
    }
}

/// A read or write lock held, which the schedule hears is let go when this is dropped.
struct Held<'a> {
    ident: &'a Ident,
    view: View,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        points::unlock(self.ident, self.view);
    }
}

/// What a taken read lock of an [`RwLock`] guards, until it's dropped and the lock let go.
pub struct RwLockReadGuard<'a, T: ?Sized> {
    // Dropped first, so the lock is free before the schedule hears it was let go.
    guard: std::sync::RwLockReadGuard<'a, T>,
    #[expect(dead_code, reason = "held for its drop, which lets the lock go")]
    held: Held<'a>,
}

/// What a taken write lock of an [`RwLock`] guards, until it's dropped and the lock let go.
pub struct RwLockWriteGuard<'a, T: ?Sized> {
    // Dropped first, so the lock is free, or poisoned, before the schedule hears it was let go.
    guard: std::sync::RwLockWriteGuard<'a, T>,
    #[expect(dead_code, reason = "held for its drop, which lets the lock go")]
    held: Held<'a>,
}

impl<T: ?Sized> Deref for RwLockReadGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.guard
    }
}

impl<T: ?Sized> Deref for RwLockWriteGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.guard
    }
}

impl<T: ?Sized> DerefMut for RwLockWriteGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.guard
    }
}

/// As std's: what it guards.
impl<T: ?Sized + Debug> Debug for RwLockReadGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.guard.fmt(f)
    }
}

/// As std's: what it guards.
impl<T: ?Sized + Debug> Debug for RwLockWriteGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.guard.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::threads::schedule::alone;

    #[test]
    fn off_a_schedule_an_rwlock_is_std_s() {
        let mut books = RwLock::new(5);
        {
            let first = books.read().unwrap();
            let second = books.try_read().unwrap();
            assert_eq!((*first, *second), (5, 5));
            assert_eq!(format!("{first:?}"), "5");
            assert!(matches!(books.try_write(), Err(TryLockError::WouldBlock)));
        }
        {
            let mut written = books.write().unwrap();
            *written += 1;
            assert_eq!(format!("{written:?}"), "6");
            assert!(matches!(books.try_read(), Err(TryLockError::WouldBlock)));
            assert!(matches!(books.try_write(), Err(TryLockError::WouldBlock)));
        }
        *books.try_write().unwrap() += 1;
        *books.get_mut().unwrap() += 1;
        assert_eq!(
            format!("{books:?}"),
            "RwLock { data: 8, poisoned: false, .. }"
        );
        assert_eq!(books.into_inner().unwrap(), 8);
        assert_eq!(*RwLock::<u8>::default().read().unwrap(), 0);
        assert_eq!(*RwLock::from(7).read().unwrap(), 7);
    }

    #[test]
    fn an_rwlock_is_named_where_it_s_made() {
        let at = Location::caller();
        let made = RwLock::new(0);
        let default: RwLock<u8> = RwLock::default();
        let from = RwLock::from(0);
        for (lock, line) in [(&made, 1), (&default, 2), (&from, 3)] {
            let name = format!("RwLock made at rwlock.rs:{}", at.line() + line);
            assert_eq!(lock.ident.name(), name);
        }
    }

    #[test]
    fn a_write_lock_a_thread_panicked_holding_is_poisoned_as_std_s_is() {
        let mut books = RwLock::new(5);
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _read = books.read().unwrap();
            panic!("while reading");
        }));
        assert!(!books.is_poisoned());
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _written = books.write().unwrap();
            panic!("while writing");
        }));
        assert!(books.is_poisoned());
        assert_eq!(*books.read().unwrap_err().into_inner(), 5);
        assert_eq!(*books.write().unwrap_err().into_inner(), 5);
        let Err(TryLockError::Poisoned(read)) = books.try_read() else {
            panic!("poisoned");
        };
        assert_eq!(*read.into_inner(), 5);
        let Err(TryLockError::Poisoned(written)) = books.try_write() else {
            panic!("poisoned");
        };
        assert_eq!(*written.into_inner(), 5);
        assert!(books.get_mut().is_err());
        books.clear_poison();
        assert!(!books.is_poisoned());
        assert!(books.into_inner().is_ok());
    }

    #[test]
    fn on_a_schedule_its_read_and_write_locks_are_points_held_until_let_go() {
        let books = RwLock::new(0);
        let name = books.ident.name();
        let (ran, said, events) = alone(|| {
            let read = books.read().unwrap();
            let also = books.try_read().is_ok();
            let refused = matches!(books.try_write(), Err(TryLockError::WouldBlock));
            drop(read);
            drop(books.write().unwrap());
            let written = books.try_write().is_ok();
            let read_refused = {
                let _written = books.write().unwrap();
                matches!(books.try_read(), Err(TryLockError::WouldBlock))
            };
            (also, refused, written, read_refused)
        });
        assert_eq!(ran.ok(), Some((true, true, true, true)));
        let read = format!("the read lock of {name}");
        let write = format!("the write lock of {name}");
        assert_eq!(
            said,
            [
                format!("takes {read}"),
                format!("tries to take {read}"),
                format!("tries to take {write}"),
                format!("takes {write}"),
                format!("tries to take {write}"),
                format!("takes {write}"),
                format!("tries to take {read}"),
            ]
        );
        assert_eq!(
            events,
            [
                format!("locks {read}"),
                format!("locks {read}"),
                format!("unlocks {read}"),
                format!("unlocks {read}"),
                format!("locks {write}"),
                format!("unlocks {write}"),
                format!("locks {write}"),
                format!("unlocks {write}"),
                format!("locks {write}"),
                format!("unlocks {write}"),
            ]
        );
    }

    #[test]
    fn on_a_schedule_only_a_write_lock_let_go_as_a_panic_unwinds_is_said_poisoned() {
        let books = RwLock::new(0);
        let name = books.ident.name();
        let (_, _, read) = alone(|| {
            let _read = books.read().unwrap();
            panic!("while reading");
        });
        assert_eq!(read[1], format!("unlocks the read lock of {name}"));
        let (_, _, written) = alone(|| {
            let _written = books.write().unwrap();
            panic!("while writing");
        });
        assert_eq!(written[1], format!("poisons the write lock of {name}"));
    }

    #[test]
    fn on_a_schedule_a_try_std_refuses_lets_go_of_what_the_schedule_gave() {
        let books = RwLock::new(0);
        let name = books.ident.name();
        let outside = books.write().unwrap();
        let (ran, _, events) = alone(|| {
            let read = matches!(books.try_read(), Err(TryLockError::WouldBlock));
            let written = matches!(books.try_write(), Err(TryLockError::WouldBlock));
            (read, written)
        });
        drop(outside);
        assert_eq!(ran.ok(), Some((true, true)));
        let (read, write) = (
            format!("the read lock of {name}"),
            format!("the write lock of {name}"),
        );
        assert_eq!(
            events,
            [
                format!("locks {read}"),
                format!("unlocks {read}"),
                format!("locks {write}"),
                format!("unlocks {write}"),
            ]
        );
    }
}
