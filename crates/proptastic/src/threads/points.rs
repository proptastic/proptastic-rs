//! `Points`, what `proptastic::sync`'s types call so that steps on threads can switch inside the
//! code under test (decisions 39 and 65, R13): Rust has no agent to rewrite code, so the code is
//! compiled against [`sync`](crate::sync)'s `Mutex`, `RwLock`, `Condvar`, `Once` and atomics
//! under `cfg(proptastic)`, and each calls the function here named for what it's about to do.
//!
//! Off a schedule each does nothing, and says so, so the caller does the plain thing, std's, at
//! std's cost: one look at a thread-local. On one, it's a point where another thread may go on,
//! and a lock another thread holds makes this one wait while another runs. A shim can't name the
//! field it guards, so a point is named by its place, `stores at counter.rs:12`, and a lock by
//! where it was made, `Mutex made at bank.rs:9`.

use std::panic::Location;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::locks::View;
use super::schedule::{self, Taking};
use crate::source_form::quoted;

/// The last key given to a lock, a condition variable or a `Once`: each is itself, whatever its
/// name.
static KEYS: AtomicU64 = AtomicU64::new(0);

/// A lock, a condition variable or a `Once`, as a schedule knows it: a key, given the first time
/// a schedule asks for it, and a name.
#[derive(Debug)]
pub(crate) struct Ident {
    /// 0 until a schedule asks.
    key: AtomicU64,
    name: Name,
}

/// What a lock is called.
#[derive(Debug)]
enum Name {
    /// Given by [`lock`](crate::lock): `"account"`.
    Given(String),
    /// Made by a `new` at `at`: `Mutex made at bank.rs:9`.
    Made {
        kind: &'static str,
        at: &'static Location<'static>,
    },
}

impl Ident {
    /// A lock named `name`, shown quoted.
    pub(crate) fn given(name: &str) -> Self {
        Self {
            key: AtomicU64::new(0),
            name: Name::Given(name.to_string()),
        }
    }

    /// A `kind` made at `at`, named by its place.
    pub(crate) const fn made(kind: &'static str, at: &'static Location<'static>) -> Self {
        Self {
            key: AtomicU64::new(0),
            name: Name::Made { kind, at },
        }
    }

    /// Its key: the same each time asked, and no other's. Only a schedule asks, so a key is given
    /// to each try, and only the first kept.
    pub(crate) fn key(&self) -> u64 {
        let new = KEYS.fetch_add(1, Ordering::Relaxed) + 1;
        let _first = self
            .key
            .compare_exchange(0, new, Ordering::AcqRel, Ordering::Acquire);
        self.key.load(Ordering::Acquire)
    }

    /// Its name as a failure shows it: `"account"`, `Mutex made at bank.rs:9`.
    pub(crate) fn name(&self) -> String {
        match &self.name {
            Name::Given(name) => quoted(name),
            Name::Made { kind, at } => format!("{kind} made at {}", place(at)),
        }
    }
}

/// `counter.rs:12`: a place in the code by its file's name and line, short enough for a column.
pub(crate) fn place(at: &Location<'_>) -> String {
    let file = at.file().rsplit(['/', '\\']).next().unwrap_or_default();
    format!("{file}:{}", at.line())
}

/// Whether the calling thread takes steps on a schedule.
pub(crate) fn scheduled() -> bool {
    schedule::current().is_some()
}

/// A point before `at`, where another thread may go on: `reads the balance`, which a preemption
/// here names, `paused before it reads the balance`. Whether the calling thread takes steps on a
/// schedule. proptastic's own tests' points: the shims' say where they are with [`point_at`].
#[cfg(test)]
pub(crate) fn point(at: &str) -> bool {
    schedule::current().map(|worker| worker.point(at)).is_some()
}

/// A point before what `verb` says, at `at`: `paused before it stores at counter.rs:12`. Off a
/// schedule, nothing is said, so nothing is spent saying it.
pub(crate) fn point_at(verb: &str, at: &'static Location<'static>) {
    if let Some(worker) = schedule::current() {
        worker.point(&format!("{verb} at {}", place(at)));
    }
}

/// Takes `lock` as `view` on a schedule: a point first, then a wait while it isn't free, as when
/// this thread holds it, as a lock isn't reentrant, so locking it again is a deadlock. Off one,
/// nothing: the caller takes the lock itself, as it does on one once this returns.
pub(crate) fn lock(lock: &Ident, view: View) {
    if let Some(worker) = schedule::current() {
        worker.acquire(lock, view, Taking::Lock);
    }
}

/// Tries to take `lock` as `view` on a schedule, a point first: whether it was free, and is now
/// held. Off one, nothing: the caller tries it itself.
pub(crate) fn try_lock(lock: &Ident, view: View) -> Option<bool> {
    schedule::current().map(|worker| worker.try_acquire(lock, view))
}

/// Lets `lock` go on a schedule, so a thread waiting for it can go on; off one, nothing.
pub(crate) fn unlock(lock: &Ident, view: View) {
    if let Some(worker) = schedule::current() {
        worker.release(lock, view, Taking::Lock);
    }
}

/// Waits on `condvar` on a schedule, letting `mutex` go until a notify, or, when `timed`, until no
/// thread could go on, then taking it again: whether the time ran out. Off one, nothing: the caller
/// waits itself.
pub(crate) fn wait(condvar: &Ident, mutex: &Ident, timed: Option<Duration>) -> Option<bool> {
    schedule::current().map(|worker| worker.wait(condvar, mutex, timed))
}

/// Notifies `condvar` on a schedule, a point first, waking the thread that began to wait first;
/// whether it was on one.
pub(crate) fn notify_one(condvar: &Ident) -> bool {
    schedule::current()
        .map(|worker| worker.notify(condvar, false))
        .is_some()
}

/// Notifies `condvar` on a schedule, a point first, waking every thread that waits on it; whether
/// it was on one.
pub(crate) fn notify_all(condvar: &Ident) -> bool {
    schedule::current()
        .map(|worker| worker.notify(condvar, true))
        .is_some()
}

/// Before `once` runs, on a schedule: a point, then a wait while another thread runs it, until the
/// caller says with [`ran`] that it's done.
pub(crate) fn call_once(once: &Ident) {
    if let Some(worker) = schedule::current() {
        worker.acquire(once, View::Whole, Taking::Once);
    }
}

/// After `once` ran, or panicked running, on a schedule: a thread waiting to run it goes on.
pub(crate) fn ran(once: &Ident) {
    if let Some(worker) = schedule::current() {
        worker.release(once, View::Whole, Taking::Once);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_given_once_and_to_no_other() {
        let account = Ident::given("account");
        let key = account.key();
        assert_ne!(key, 0);
        assert_eq!(account.key(), key);
        assert_ne!(Ident::given("account").key(), key);
    }

    #[test]
    fn a_lock_is_named_as_given_or_by_where_it_was_made() {
        assert_eq!(Ident::given("a \"b\"").name(), "\"a \\\"b\\\"\"");
        let at = Location::caller();
        let made = Ident::made("Mutex", at);
        assert_eq!(
            made.name(),
            format!("Mutex made at points.rs:{}", at.line())
        );
    }

    #[test]
    fn a_place_is_its_file_s_name_and_line() {
        let at = Location::caller();
        assert_eq!(place(at), format!("points.rs:{}", at.line()));
    }

    #[test]
    fn the_points_do_nothing_off_a_schedule() {
        let lock = Ident::given("x");
        assert!(!scheduled());
        assert!(!point("reads x"));
        point_at("loads", Location::caller());
        super::lock(&lock, View::Whole);
        assert_eq!(try_lock(&lock, View::Whole), None);
        unlock(&lock, View::Whole);
        assert_eq!(wait(&lock, &lock, None), None);
        assert!(!notify_one(&lock));
        assert!(!notify_all(&lock));
        call_once(&lock);
        ran(&lock);
    }
}
