//! `tokio::sync`, seen by steps on tasks: [`Mutex`], [`RwLock`], [`Notify`] and [`Semaphore`],
//! each tokio's inside, with a point before each operation that awaits; [`mpsc`], [`oneshot`] and
//! [`watch`], whose receiving is a point, as is a bounded channel's sending. The guards, permits
//! and errors are tokio's own.

pub mod mpsc;
pub mod oneshot;
pub mod watch;

use std::future::Future;
use std::ops::{Deref, DerefMut};
use std::panic::Location;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

pub use ::tokio::sync::{
    AcquireError, MappedMutexGuard, MutexGuard, OwnedMutexGuard, OwnedSemaphorePermit,
    RwLockReadGuard, RwLockWriteGuard, SemaphorePermit, TryAcquireError, TryLockError,
};

use super::Point;

/// tokio's `Mutex`: taking it is a point first, inside a task proptastic plays. Its other methods
/// are tokio's, through `Deref`.
#[derive(Debug, Default)]
pub struct Mutex<T: ?Sized> {
    inner: ::tokio::sync::Mutex<T>,
}

impl<T> Mutex<T> {
    /// A lock guarding `value`, as tokio's `Mutex::new`.
    pub fn new(value: T) -> Self {
        Self {
            inner: ::tokio::sync::Mutex::new(value),
        }
    }

    /// What it guards.
    pub fn into_inner(self) -> T {
        self.inner.into_inner()
    }
}

impl<T: ?Sized> Mutex<T> {
    /// Takes the lock, waiting while another task holds it, as tokio's does: a point first, named
    /// where it's called, `locks at counter.rs:12`.
    #[track_caller]
    pub fn lock(&self) -> impl Future<Output = MutexGuard<'_, T>> {
        let point = Point::new("locks", Location::caller());
        async move {
            point.await;
            self.inner.lock().await
        }
    }
}

impl<T: ?Sized> Deref for Mutex<T> {
    type Target = ::tokio::sync::Mutex<T>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T: ?Sized> DerefMut for Mutex<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

/// tokio's `RwLock`: reading and writing are each a point first, inside a task proptastic plays.
/// Its other methods are tokio's, through `Deref`.
#[derive(Debug, Default)]
pub struct RwLock<T: ?Sized> {
    inner: ::tokio::sync::RwLock<T>,
}

impl<T> RwLock<T> {
    /// A lock guarding `value`, as tokio's `RwLock::new`.
    pub fn new(value: T) -> Self {
        Self {
            inner: ::tokio::sync::RwLock::new(value),
        }
    }

    /// What it guards.
    pub fn into_inner(self) -> T {
        self.inner.into_inner()
    }
}

impl<T: ?Sized> RwLock<T> {
    /// Takes the lock to read, beside other readers, as tokio's does: a point first, `reads at
    /// cache.rs:8`.
    #[track_caller]
    pub fn read(&self) -> impl Future<Output = RwLockReadGuard<'_, T>> {
        let point = Point::new("reads", Location::caller());
        async move {
            point.await;
            self.inner.read().await
        }
    }

    /// Takes the lock to write, alone, as tokio's does: a point first, `writes at cache.rs:8`.
    #[track_caller]
    pub fn write(&self) -> impl Future<Output = RwLockWriteGuard<'_, T>> {
        let point = Point::new("writes", Location::caller());
        async move {
            point.await;
            self.inner.write().await
        }
    }
}

impl<T: ?Sized> Deref for RwLock<T> {
    type Target = ::tokio::sync::RwLock<T>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T: ?Sized> DerefMut for RwLock<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

/// tokio's `Notify`: waiting for a notify is a point first, inside a task proptastic plays, before
/// the wait is registered. Notifying never waits, so it's tokio's, through `Deref`.
#[derive(Debug, Default)]
pub struct Notify {
    inner: ::tokio::sync::Notify,
}

impl Notify {
    /// A `Notify` with no permit stored, as tokio's `Notify::new`.
    pub fn new() -> Self {
        Self {
            inner: ::tokio::sync::Notify::new(),
        }
    }

    /// Waits for a notify, as tokio's does: a point first, `waits for a notify at queue.rs:9`.
    #[track_caller]
    pub fn notified(&self) -> Notified<'_> {
        Notified {
            point: Point::new("waits for a notify", Location::caller()),
            inner: Box::pin(self.inner.notified()),
        }
    }
}

impl Deref for Notify {
    type Target = ::tokio::sync::Notify;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

/// A wait for a notify, [`Notify::notified`]'s: a point first, then tokio's `Notified`, on the heap
/// so the point needs no pinning of its own.
#[derive(Debug)]
pub struct Notified<'a> {
    point: Point,
    inner: Pin<Box<::tokio::sync::futures::Notified<'a>>>,
}

impl Notified<'_> {
    /// Registers the wait without waiting, as tokio's `Notified::enable` does: whether a notify
    /// had already come. It isn't a point, as it never waits.
    pub fn enable(self: Pin<&mut Self>) -> bool {
        self.get_mut().inner.as_mut().enable()
    }
}

impl Future for Notified<'_> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        ready!(Pin::new(&mut self.point).poll(cx));
        self.inner.as_mut().poll(cx)
    }
}

/// tokio's `Semaphore`: acquiring is a point first, inside a task proptastic plays. Its other
/// methods are tokio's, through `Deref`.
#[derive(Debug)]
pub struct Semaphore {
    inner: ::tokio::sync::Semaphore,
}

impl Semaphore {
    /// The most permits a semaphore holds, as tokio's.
    pub const MAX_PERMITS: usize = ::tokio::sync::Semaphore::MAX_PERMITS;

    /// A semaphore with `permits` permits, as tokio's `Semaphore::new`.
    pub fn new(permits: usize) -> Self {
        Self {
            inner: ::tokio::sync::Semaphore::new(permits),
        }
    }

    /// Takes a permit, waiting while there's none, as tokio's does: a point first, `acquires a
    /// permit at pool.rs:14`.
    ///
    /// # Errors
    ///
    /// As tokio's: when the semaphore is closed.
    #[track_caller]
    pub fn acquire(&self) -> impl Future<Output = Result<SemaphorePermit<'_>, AcquireError>> {
        let point = Point::new("acquires a permit", Location::caller());
        async move {
            point.await;
            self.inner.acquire().await
        }
    }

    /// Takes `permits` permits, waiting while there aren't as many, as tokio's does: a point
    /// first, `acquires permits at pool.rs:14`.
    ///
    /// # Errors
    ///
    /// As tokio's: when the semaphore is closed.
    #[track_caller]
    pub fn acquire_many(
        &self,
        permits: u32,
    ) -> impl Future<Output = Result<SemaphorePermit<'_>, AcquireError>> {
        let point = Point::new("acquires permits", Location::caller());
        async move {
            point.await;
            self.inner.acquire_many(permits).await
        }
    }
}

impl Deref for Semaphore {
    type Target = ::tokio::sync::Semaphore;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}
