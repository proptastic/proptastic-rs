//! "Async code": a shelf of stock that orders take from, written as anyone writes it over tokio's
//! lock, which takes `proptastic::tokio`'s in its place by `cfg(proptastic)` (on for this crate, by
//! its build script), so steps on tasks can switch at each `lock().await`. Its take checks, lets
//! go of the lock, then takes; [`HeldStock`] holds it from the check to the take, the fix; and
//! [`PlainStock`] is the first with tokio's own lock, which steps on tasks can't switch inside.

// snippet: async-cfg
#[cfg(proptastic)]
use proptastic::tokio::sync::Mutex;
#[cfg(not(proptastic))]
use tokio::sync::Mutex;
// end snippet

use std::future::Future;

/// What the orders' steps need of a shelf: [`Stock`], [`HeldStock`] or [`PlainStock`].
pub trait Shelf: 'static {
    /// A shelf holding `held` items.
    fn holding(held: u32) -> Self;

    /// Takes `n` if the shelf holds that many, saying whether it did.
    fn take(&self, n: u32) -> impl Future<Output = bool>;
}

/// Items on a shelf, behind tokio's lock: every read and write holds it.
#[derive(Debug, Default)]
pub struct Stock {
    held: Mutex<u32>,
}

impl Stock {
    /// Puts `n` more on the shelf.
    pub async fn put(&self, n: u32) {
        *self.held.lock().await += n;
    }

    /// How many the shelf holds.
    pub async fn held(&self) -> u32 {
        *self.held.lock().await
    }
}

impl Shelf for Stock {
    fn holding(held: u32) -> Self {
        Self {
            held: Mutex::new(held),
        }
    }

    // snippet: async-take
    async fn take(&self, n: u32) -> bool {
        let held = *self.held.lock().await;
        if held < n {
            return false;
        }
        *self.held.lock().await = held - n;
        true
    }
    // end snippet
}

/// The fix: a shelf whose take holds the lock from the check to the take.
#[derive(Debug, Default)]
pub struct HeldStock {
    held: Mutex<u32>,
}

impl Shelf for HeldStock {
    fn holding(held: u32) -> Self {
        Self {
            held: Mutex::new(held),
        }
    }

    // snippet: async-take-fixed
    async fn take(&self, n: u32) -> bool {
        let mut held = self.held.lock().await;
        if *held < n {
            return false;
        }
        *held -= n;
        true
    }
    // end snippet
}

/// [`Stock`] over tokio's own lock, not taken by the cfg: a `lock().await` nothing else holds is
/// ready at once, so steps on tasks never switch inside its take.
#[derive(Debug, Default)]
pub struct PlainStock {
    held: tokio::sync::Mutex<u32>,
}

impl Shelf for PlainStock {
    fn holding(held: u32) -> Self {
        Self {
            held: tokio::sync::Mutex::new(held),
        }
    }

    async fn take(&self, n: u32) -> bool {
        let held = *self.held.lock().await;
        if held < n {
            return false;
        }
        *self.held.lock().await = held - n;
        true
    }
}
