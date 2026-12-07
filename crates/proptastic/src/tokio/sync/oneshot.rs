//! `tokio::sync::oneshot`, seen by steps on tasks: awaiting the [`Receiver`] is a point first,
//! inside a task proptastic plays. Sending never waits, so the sender is tokio's own.

use std::future::Future;
use std::ops::{Deref, DerefMut};
use std::panic::Location;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

pub use ::tokio::sync::oneshot::{Sender, error};

use super::super::Point;

/// A channel for one message, as tokio's `oneshot::channel`: awaiting its receiver is a point
/// named where the channel was made, `receives from the channel made at reply.rs:4`.
#[track_caller]
pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
    let (sender, receiver) = ::tokio::sync::oneshot::channel();
    let point = Point::new("receives from the channel made", Location::caller());
    (
        sender,
        Receiver {
            point,
            inner: receiver,
        },
    )
}

/// tokio's oneshot `Receiver`, a future of the message: a point first. Its other methods are
/// tokio's, through `Deref`.
#[derive(Debug)]
pub struct Receiver<T> {
    point: Point,
    inner: ::tokio::sync::oneshot::Receiver<T>,
}

impl<T> Future for Receiver<T> {
    type Output = Result<T, error::RecvError>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        ready!(Pin::new(&mut self.point).poll(cx));
        Pin::new(&mut self.inner).poll(cx)
    }
}

impl<T> Deref for Receiver<T> {
    type Target = ::tokio::sync::oneshot::Receiver<T>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T> DerefMut for Receiver<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}
