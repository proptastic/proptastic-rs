//! tokio's synchronisation and `spawn`, seen by steps on tasks (R41): [`sync`]'s `Mutex`,
//! `RwLock`, `Notify`, `Semaphore`, [`mpsc`](sync::mpsc), [`oneshot`](sync::oneshot) and
//! [`watch`](sync::watch), and [`spawn`], read as tokio's, and are tokio's, at tokio's cost but one
//! look at a thread-local, anywhere but inside a task that `for_all(steps).tasks(n)` plays. There,
//! each operation that awaits is a point first, where another task may go on, so a race between
//! two operations that never wait, two uncontended `lock().await`s among them, is found on one
//! thread; and a task the code spawns is one of the executor's: played beside the steps' tasks on
//! every schedule, a column of its own, `spawned 1`, named in a deadlock, and cut off where it is
//! when the steps' tasks are done, its `JoinHandle` then giving a cancelled `JoinError`.
//!
//! Rust has no agent to rewrite the code under test, so the code takes these in place of tokio's
//! by a cfg, as it takes [`proptastic::sync`](crate::sync) for std's: where it says `use
//! tokio::sync::Mutex;` and `use tokio::spawn;`, it says
//!
//! ```
//! #[cfg(proptastic)]
//! use proptastic::tokio::{spawn, sync::Mutex};
//! #[cfg(not(proptastic))]
//! use tokio::{spawn, sync::Mutex};
//!
//! # tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
//! let count = std::sync::Arc::new(Mutex::new(0));
//! let counted = std::sync::Arc::clone(&count);
//! spawn(async move { *counted.lock().await += 1 }).await.unwrap();
//! assert_eq!(*count.lock().await, 1);
//! # });
//! ```
//!
//! The cfg is on only for a build that asks for it, `RUSTFLAGS="--cfg proptastic" cargo test`, so
//! the package takes proptastic, with this module's feature, only then, and says the cfg is known:
//!
//! ```toml
//! [target.'cfg(proptastic)'.dependencies]
//! proptastic = { version = "1.1", features = ["tokio"] }
//!
//! [lints.rust]
//! unexpected_cfgs = { level = "warn", check-cfg = ["cfg(proptastic)"] }
//! ```
//!
//! The feature is never on by default: proptastic depends on no runtime of its own (decision 137).
//! It takes tokio's `sync` and `rt`, as `spawn` outside a play is `tokio::spawn`, and starts none.
//!
//! A shim is tokio's type inside, and derefs to it, so every method of tokio's works: those named
//! here are the points. An operation that never waits, `try_lock`, `notify_one`, a oneshot's
//! `send`, can't be a point, as a task can only switch where it waits; nor can a method taking an
//! `Arc<Self>`, such as `lock_owned`, which is tokio's own. A point is named by its place, `paused
//! before it locks at counter.rs:12`. A step taken one at a time, as a first step is, has no
//! point, as there's no other task to switch to, and plays the tasks it spawns beside it.

pub mod sync;
pub mod task;

#[cfg(test)]
mod tests;

pub use task::spawn;

use std::future::Future;
use std::panic::Location;
use std::pin::Pin;
use std::task::{Context, Poll};

use crate::threads::points::place;
use crate::threads::tasks::hooks;

/// A point before what `verb` says, at `at`: inside a task proptastic plays, it waits once, woken
/// at once, so another task may go on; anywhere else it's ready at once.
#[derive(Debug)]
pub(crate) struct Point {
    verb: &'static str,
    at: &'static Location<'static>,
    passed: bool,
}

impl Point {
    /// A point before what `verb` says, at `at`: `locks`.
    pub(crate) const fn new(verb: &'static str, at: &'static Location<'static>) -> Self {
        Self {
            verb,
            at,
            passed: false,
        }
    }
}

impl Future for Point {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.passed {
            return Poll::Ready(());
        }
        self.passed = true;
        if !hooks::points() {
            return Poll::Ready(());
        }
        hooks::point(format!("{} at {}", self.verb, place(self.at)));
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}
