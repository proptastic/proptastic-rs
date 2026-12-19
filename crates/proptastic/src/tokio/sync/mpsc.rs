//! `tokio::sync::mpsc`, seen by steps on tasks: receiving is a point first, inside a task
//! proptastic plays, as is sending on a bounded channel, which may wait for room. An unbounded
//! channel's sending never waits, so its sender is tokio's own.

use std::future::Future;
use std::ops::{Deref, DerefMut};
use std::panic::Location;

pub use ::tokio::sync::mpsc::{OwnedPermit, Permit, UnboundedSender, WeakSender, error};

use super::super::Point;

/// A bounded channel holding at most `buffer` messages, as tokio's `mpsc::channel`.
pub fn channel<T>(buffer: usize) -> (Sender<T>, Receiver<T>) {
    let (sender, receiver) = ::tokio::sync::mpsc::channel(buffer);
    (Sender { inner: sender }, Receiver { inner: receiver })
}

/// An unbounded channel, as tokio's `mpsc::unbounded_channel`.
pub fn unbounded_channel<T>() -> (UnboundedSender<T>, UnboundedReceiver<T>) {
    let (sender, receiver) = ::tokio::sync::mpsc::unbounded_channel();
    (sender, UnboundedReceiver { inner: receiver })
}

/// tokio's bounded `Sender`: sending and reserving are each a point first. Its other methods are
/// tokio's, through `Deref`.
#[derive(Debug)]
pub struct Sender<T> {
    inner: ::tokio::sync::mpsc::Sender<T>,
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<T> Sender<T> {
    /// Sends `value`, waiting for room, as tokio's does: a point first, `sends at jobs.rs:7`.
    ///
    /// # Errors
    ///
    /// As tokio's: when the receiver is closed or dropped, with the value.
    #[track_caller]
    pub fn send(&self, value: T) -> impl Future<Output = Result<(), error::SendError<T>>> {
        let point = Point::new("sends", Location::caller());
        async move {
            point.await;
            self.inner.send(value).await
        }
    }

    /// Waits for room for one message, as tokio's does: a point first, `reserves at jobs.rs:7`.
    ///
    /// # Errors
    ///
    /// As tokio's: when the receiver is closed or dropped.
    #[track_caller]
    pub fn reserve(&self) -> impl Future<Output = Result<Permit<'_, T>, error::SendError<()>>> {
        let point = Point::new("reserves", Location::caller());
        async move {
            point.await;
            self.inner.reserve().await
        }
    }
}

impl<T> Deref for Sender<T> {
    type Target = ::tokio::sync::mpsc::Sender<T>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

/// tokio's bounded `Receiver`: receiving is a point first. Its other methods are tokio's, through
/// `Deref`.
#[derive(Debug)]
pub struct Receiver<T> {
    inner: ::tokio::sync::mpsc::Receiver<T>,
}

impl<T> Receiver<T> {
    /// The next message, waiting for one, or none once every sender is gone, as tokio's: a point
    /// first, `receives at jobs.rs:12`.
    #[track_caller]
    pub fn recv(&mut self) -> impl Future<Output = Option<T>> {
        let point = Point::new("receives", Location::caller());
        async move {
            point.await;
            self.inner.recv().await
        }
    }
}

impl<T> Deref for Receiver<T> {
    type Target = ::tokio::sync::mpsc::Receiver<T>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T> DerefMut for Receiver<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

/// tokio's `UnboundedReceiver`: receiving is a point first. Its other methods are tokio's, through
/// `Deref`.
#[derive(Debug)]
pub struct UnboundedReceiver<T> {
    inner: ::tokio::sync::mpsc::UnboundedReceiver<T>,
}

impl<T> UnboundedReceiver<T> {
    /// The next message, waiting for one, or none once every sender is gone, as tokio's: a point
    /// first, `receives at jobs.rs:12`.
    #[track_caller]
    pub fn recv(&mut self) -> impl Future<Output = Option<T>> {
        let point = Point::new("receives", Location::caller());
        async move {
            point.await;
            self.inner.recv().await
        }
    }
}

impl<T> Deref for UnboundedReceiver<T> {
    type Target = ::tokio::sync::mpsc::UnboundedReceiver<T>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T> DerefMut for UnboundedReceiver<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}
