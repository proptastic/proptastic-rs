//! "Finding a deadlock": two books, London and New York, each under its own lock, and a desk that
//! moves shares between them holding both. The inherited desk takes the locks in the order it's
//! given them, so two moves the opposite way deadlock; the fix takes them in one order, by name.
//! Each book takes its lock from the test, as proptastic's, so the test can name it.

use std::sync::atomic::{AtomicI64, Ordering};

use proptastic::sync::Mutex;

/// One office's book: a position in one stock, and its limit, guarded by a lock.
#[derive(Debug)]
pub struct Book {
    name: String,
    limit: i64,
    lock: Mutex<()>,
    position: AtomicI64,
}

impl Book {
    /// A book named `name` at `position`, which may not pass `limit`, under a lock of its own.
    pub fn new(name: &str, position: i64, limit: i64) -> Self {
        Self::locked_by(name, position, limit, Mutex::new(()))
    }

    /// A book as [`Book::new`] opens it, guarded by `lock`: the seam a test names it by.
    pub fn locked_by(name: &str, position: i64, limit: i64, lock: Mutex<()>) -> Self {
        Self {
            name: name.to_string(),
            limit,
            lock,
            position: AtomicI64::new(position),
        }
    }

    /// The book's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The most it may hold.
    pub fn limit(&self) -> i64 {
        self.limit
    }

    /// What it holds.
    pub fn position(&self) -> i64 {
        self.position.load(Ordering::SeqCst)
    }

    // snippet: deadlock-book
    /// Runs `work` holding this book's lock, waiting for it if need be.
    pub fn while_locked(&self, work: impl FnOnce()) {
        let _held = self.lock.lock();
        work();
    }

    /// Moves `quantity` to `other`, if it fits within its limit.
    pub fn give_to(&self, other: &Book, quantity: i64) {
        if other.position() + quantity <= other.limit {
            self.position.fetch_sub(quantity, Ordering::SeqCst);
            other.position.fetch_add(quantity, Ordering::SeqCst);
        }
    }
    // end snippet
}

/// What moves shares between books: [`TransferDesk`], or [`OrderedTransferDesk`], the fix.
pub trait Transfers {
    /// Moves `quantity` from one book to the other, holding both.
    fn transfer(&self, from: &Book, to: &Book, quantity: i64);
}

/// The desk as inherited: it locks the book it moves from, then the one it moves to.
#[derive(Debug, Default, Clone, Copy)]
pub struct TransferDesk;

// snippet: deadlock-desk
impl Transfers for TransferDesk {
    /// Moves `quantity` from one book to the other, holding both.
    fn transfer(&self, from: &Book, to: &Book, quantity: i64) {
        from.while_locked(|| to.while_locked(|| from.give_to(to, quantity)));
    }
}
// end snippet

/// The fix: whichever way a move goes, the book whose name comes first is locked first.
#[derive(Debug, Default, Clone, Copy)]
pub struct OrderedTransferDesk;

// snippet: deadlock-fix
impl Transfers for OrderedTransferDesk {
    /// Moves `quantity` from one book to the other, holding both, and
    /// always locking the book whose name comes first first.
    fn transfer(&self, from: &Book, to: &Book, quantity: i64) {
        let (first, second) = if from.name() < to.name() {
            (from, to)
        } else {
            (to, from)
        };
        let give = || from.give_to(to, quantity);
        first.while_locked(|| second.while_locked(give));
    }
}
// end snippet
