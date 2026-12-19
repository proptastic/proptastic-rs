//! `tokio::sync::watch`, seen by steps on tasks: waiting for a change is a point first, inside a
//! task proptastic plays. Sending and borrowing never wait, so they're tokio's, through `Deref`.

use std::future::Future;
use std::ops::{Deref, DerefMut};
use std::panic::Location;

pub use ::tokio::sync::watch::{Ref, error};

use super::super::Point;

/// A channel holding one value, `init` first, as tokio's `watch::channel`.
pub fn channel<T>(init: T) -> (Sender<T>, Receiver<T>) {
    let (sender, receiver) = ::tokio::sync::watch::channel(init);
    (Sender { inner: sender }, Receiver { inner: receiver })
}

/// tokio's watch `Sender`. Its methods are tokio's, through `Deref`, but for `subscribe`, which
/// gives this module's [`Receiver`].
#[derive(Debug)]
pub struct Sender<T> {
    inner: ::tokio::sync::watch::Sender<T>,
}

impl<T> Sender<T> {
    /// A new receiver, which has seen the value there now, as tokio's `subscribe`.
    pub fn subscribe(&self) -> Receiver<T> {
        Receiver {
            inner: self.inner.subscribe(),
        }
    }
}

impl<T> Deref for Sender<T> {
    type Target = ::tokio::sync::watch::Sender<T>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

/// tokio's watch `Receiver`: waiting for a change is a point first. Its other methods are tokio's,
/// through `Deref`.
#[derive(Debug)]
pub struct Receiver<T> {
    inner: ::tokio::sync::watch::Receiver<T>,
}

impl<T> Clone for Receiver<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<T> Receiver<T> {
    /// Waits for a value this receiver hasn't seen, as tokio's does: a point first, `waits for a
    /// change at config.rs:21`.
    ///
    /// # Errors
    ///
    /// As tokio's: when the sender is dropped.
    #[track_caller]
    pub fn changed(&mut self) -> impl Future<Output = Result<(), error::RecvError>> {
        let point = Point::new("waits for a change", Location::caller());
        async move {
            point.await;
            self.inner.changed().await
        }
    }
}

impl<T> Deref for Receiver<T> {
    type Target = ::tokio::sync::watch::Receiver<T>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T> DerefMut for Receiver<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}
