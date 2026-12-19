//! std's synchronisation, seen by steps on threads (decisions 39 and 65, R13): [`Mutex`],
//! [`RwLock`], [`Condvar`], [`Once`] and the [`atomic`]s read as std's, and behave as std's, at
//! std's cost, anywhere but where proptastic runs steps on threads. There, each is a point where
//! another thread may go on, a thread asking for a lock another holds waits while another runs, a
//! wait on a [`Condvar`] lets its lock go until a notify, and a deadlock is found and named.
//!
//! Rust has no agent to rewrite the code under test, so the code takes these in place of std's by
//! a cfg, as with loom: where it says `use std::sync::Mutex;`, it says
//!
//! ```
//! #[cfg(proptastic)]
//! use proptastic::sync::Mutex;
//! #[cfg(not(proptastic))]
//! use std::sync::Mutex;
//!
//! let count = Mutex::new(0);
//! *count.lock().unwrap() += 1;
//! ```
//!
//! and the same for `RwLock`, `Condvar`, `Once` and `atomic::AtomicU64` and the rest; `Arc`,
//! `Weak` and the lock results are std's own, here too, so `use proptastic::sync;` can stand for
//! `use std::sync;` whole. The cfg is on only for a build that asks for it:
//!
//! ```text
//! RUSTFLAGS="--cfg proptastic" cargo test
//! ```
//!
//! and the package that names it says so in its `Cargo.toml`, so it isn't an unknown cfg:
//!
//! ```toml
//! [lints.rust]
//! unexpected_cfgs = { level = "warn", check-cfg = ["cfg(proptastic)"] }
//! ```
//!
//! Without the cfg, steps on threads still switch before each step and each lock taken from
//! [`lock`] or [`lock_of`], as those are this module's own; with it, inside the code too. A shim
//! can't name the field it guards, so a point is named by its place, `paused before it stores at
//! counter.rs:12`, and a lock by where it was made, `Mutex made at bank.rs:9`, or by its name,
//! given to [`lock`] or [`lock_of`]. A lock a step panics holding is poisoned, as std's is, and the
//! step's panic is its own failure, the interleaving saying which lock it poisoned. What has no
//! shim here, a channel, a `Barrier`, a sleep, isn't seen: a thread blocked in one is said not to
//! come back.

mod atomics;
mod condvar;
mod mutex;
mod once;
mod rwlock;

pub use condvar::{Condvar, WaitTimeoutResult};
pub use mutex::{Mutex, MutexGuard};
pub use once::Once;
pub use rwlock::{RwLock, RwLockReadGuard, RwLockWriteGuard};
pub use std::sync::{Arc, LockResult, PoisonError, TryLockError, TryLockResult, Weak};

/// std's atomics, each operation a point on a schedule, named by its place: `paused before it
/// adds at counter.rs:12`.
pub mod atomic {
    pub use super::atomics::{
        AtomicBool, AtomicI8, AtomicI16, AtomicI32, AtomicI64, AtomicIsize, AtomicU8, AtomicU16,
        AtomicU32, AtomicU64, AtomicUsize, fence,
    };
    pub use std::sync::atomic::{Ordering, compiler_fence};
}

use crate::threads::points::Ident;

/// A lock named `name`, for the state of steps run on threads: `lock("account")`. Taking it is a
/// point where proptastic may run another thread, and a failure names it, `waits for "account"`.
/// Off a schedule it's a plain lock. It guards nothing: it's [`lock_of`]`(name, ())`, and a lock
/// that guards a value is [`lock_of`]'s.
///
/// # Examples
///
/// ```
/// use proptastic::lock;
///
/// let account = lock("account");
/// let held = account.lock().unwrap();
/// drop(held);
/// ```
pub fn lock(name: &str) -> Mutex<()> {
    lock_of(name, ())
}

/// A lock named `name`, guarding `value`, for the state of steps run on threads:
/// `lock_of("balance", 100)`. It's a [`Mutex<T>`](Mutex) as [`Mutex::new`] makes, but a failure
/// names it as [`lock`]'s, `waits for "balance"`, not by where it was made. Off a schedule it's a
/// plain lock, and it's poisoned as std's is.
///
/// # Examples
///
/// ```
/// use proptastic::lock_of;
///
/// let balance = lock_of("balance", 100);
/// *balance.lock().unwrap() -= 60;
/// assert_eq!(balance.into_inner().unwrap(), 40);
/// ```
pub fn lock_of<T>(name: &str, value: T) -> Mutex<T> {
    Mutex::named(Ident::given(name), value)
}
