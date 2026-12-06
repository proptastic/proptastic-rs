//! What one schedule knows of the locks its threads take: each lock's name, in the order the
//! schedule met it, and who holds it, one thread writing or any number reading. A lock is a
//! [`Mutex`](crate::sync::Mutex), a [`lock`](crate::lock), an [`RwLock`](crate::sync::RwLock) or a
//! [`Once`](crate::sync::Once) running, each told apart by its key, whatever its name; two met by
//! one schedule under one name are numbered, `Mutex made at bank.rs:9 #2`, so a failure tells
//! them apart too.

use std::collections::HashMap;

/// How a thread holds a lock: alone, as a mutex is and an `RwLock`'s write lock, or beside other
/// readers, as an `RwLock`'s read lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    Whole,
    Read,
    Write,
}

impl View {
    fn alone(self) -> bool {
        self != Self::Read
    }
}

/// Who holds a lock.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Holders {
    One(usize, View),
    Readers(Vec<usize>),
}

/// The locks a schedule met: their names, the order met, and who holds each.
#[derive(Debug, Default)]
pub(crate) struct Locks {
    names: HashMap<u64, String>,
    /// How many locks met so far have each name.
    counts: HashMap<String, usize>,
    met: Vec<u64>,
    holders: HashMap<u64, Holders>,
}

impl Locks {
    /// The lock `key`, named `name` unless the schedule met it before, numbered when another lock
    /// it met has that name.
    pub(crate) fn named(&mut self, key: u64, name: impl FnOnce() -> String) {
        if self.names.contains_key(&key) {
            return;
        }
        let name = name();
        let same = self.counts.entry(name.clone()).or_insert(0);
        *same += 1;
        let name = match *same {
            1 => name,
            number => format!("{name} #{number}"),
        };
        self.met.push(key);
        self.names.insert(key, name);
    }

    /// The lock `key` as a failure names it, `"account"`, or `a lock` before the schedule met it.
    pub(crate) fn name(&self, key: u64) -> &str {
        self.names.get(&key).map_or("a lock", String::as_str)
    }

    /// The lock `key` seen as `view`: `the read lock of RwLock made at books.rs:9`.
    pub(crate) fn seen(&self, key: u64, view: View) -> String {
        let name = self.name(key);
        match view {
            View::Whole => name.to_string(),
            View::Read => format!("the read lock of {name}"),
            View::Write => format!("the write lock of {name}"),
        }
    }

    /// Whether `thread` can take the lock `key` as `view` now: no one holds it, or, to read, only
    /// readers do. A lock isn't reentrant: a thread holding it can't take it again alone.
    pub(crate) fn free(&self, key: u64, view: View) -> bool {
        match self.holders.get(&key) {
            None => true,
            Some(Holders::Readers(_)) => !view.alone(),
            Some(Holders::One(..)) => false,
        }
    }

    /// `thread` takes the lock `key` as `view`, which is free.
    pub(crate) fn take(&mut self, key: u64, view: View, thread: usize) {
        if view.alone() {
            self.holders.insert(key, Holders::One(thread, view));
            return;
        }
        match self
            .holders
            .entry(key)
            .or_insert(Holders::Readers(Vec::new()))
        {
            Holders::Readers(readers) => readers.push(thread),
            Holders::One(..) => {}
        }
    }

    /// `thread` lets go of the lock `key`: whether it held it.
    pub(crate) fn let_go(&mut self, key: u64, thread: usize) -> bool {
        let (held, emptied) = match self.holders.get_mut(&key) {
            Some(Holders::One(holder, _)) => (*holder == thread, *holder == thread),
            Some(Holders::Readers(readers)) => match readers.iter().position(|&r| r == thread) {
                Some(at) => {
                    readers.remove(at);
                    (true, readers.is_empty())
                }
                None => (false, false),
            },
            None => (false, false),
        };
        if emptied {
            self.holders.remove(&key);
        }
        held
    }

    /// The locks `thread` holds, in the order the schedule met them: `"London" and "Paris"`, or
    /// `nothing`.
    pub(crate) fn held(&self, thread: usize) -> String {
        let held: Vec<String> = self
            .met
            .iter()
            .filter_map(|&key| Some(self.seen(key, self.holding(key, thread)?)))
            .collect();
        if held.is_empty() {
            "nothing".to_string()
        } else {
            held.join(" and ")
        }
    }

    /// How `thread` holds the lock `key`, if it does.
    fn holding(&self, key: u64, thread: usize) -> Option<View> {
        match self.holders.get(&key)? {
            Holders::One(holder, view) => (*holder == thread).then_some(*view),
            Holders::Readers(readers) => readers.contains(&thread).then_some(View::Read),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks_met_under_one_name_are_numbered_in_the_order_met() {
        let mut locks = Locks::default();
        locks.named(1, || "Mutex made at bank.rs:9".into());
        locks.named(2, || "Mutex made at bank.rs:9".into());
        locks.named(3, || "Mutex made at bank.rs:91".into());
        locks.named(4, || "Mutex made at bank.rs:9".into());
        locks.named(2, || unreachable!("named once"));
        assert_eq!(locks.name(1), "Mutex made at bank.rs:9");
        assert_eq!(locks.name(2), "Mutex made at bank.rs:9 #2");
        assert_eq!(locks.name(3), "Mutex made at bank.rs:91");
        assert_eq!(locks.name(4), "Mutex made at bank.rs:9 #3");
        assert_eq!(locks.name(5), "a lock");
    }

    #[test]
    fn a_lock_is_seen_whole_or_as_its_read_or_write_lock() {
        let mut locks = Locks::default();
        locks.named(1, || "RwLock made at books.rs:9".into());
        assert_eq!(locks.seen(1, View::Whole), "RwLock made at books.rs:9");
        assert_eq!(
            locks.seen(1, View::Read),
            "the read lock of RwLock made at books.rs:9"
        );
        assert_eq!(
            locks.seen(1, View::Write),
            "the write lock of RwLock made at books.rs:9"
        );
    }

    #[test]
    fn readers_share_a_lock_a_writer_holds_alone() {
        let mut locks = Locks::default();
        locks.named(1, || "\"books\"".into());
        assert!(locks.free(1, View::Read) && locks.free(1, View::Write));
        locks.take(1, View::Read, 0);
        locks.take(1, View::Read, 1);
        assert!(locks.free(1, View::Read));
        assert!(!locks.free(1, View::Write));
        assert_eq!(locks.held(1), "the read lock of \"books\"");
        assert!(locks.let_go(1, 0));
        assert!(!locks.let_go(1, 0));
        assert!(!locks.free(1, View::Whole));
        assert!(locks.let_go(1, 1));
        assert!(locks.free(1, View::Write));
        locks.take(1, View::Write, 2);
        assert!(!locks.free(1, View::Read));
        assert!(!locks.let_go(1, 1));
        assert!(!locks.free(1, View::Write));
        assert_eq!(locks.held(2), "the write lock of \"books\"");
        assert!(locks.let_go(1, 2));
        assert!(locks.free(1, View::Whole));
    }

    #[test]
    fn what_a_thread_holds_is_said_in_the_order_the_schedule_met_it() {
        let mut locks = Locks::default();
        locks.named(7, || "\"Paris\"".into());
        locks.named(3, || "\"London\"".into());
        locks.take(3, View::Whole, 0);
        locks.take(7, View::Whole, 0);
        assert_eq!(locks.held(0), "\"Paris\" and \"London\"");
        assert_eq!(locks.held(1), "nothing");
        assert!(!locks.let_go(9, 0));
    }
}
