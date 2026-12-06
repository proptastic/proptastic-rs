//! Two books, each under an `RwLock`: `add` writes one under its write lock and `total` reads
//! both under their read locks, as they should, and passes; `move_one` takes both write locks in
//! the order it's given, so two moves the other way round deadlock.

use crate::sync::RwLock;
use proptastic::{SharedSteps, booleans, for_all, integers, record, shared_steps};

pub struct Books {
    london: RwLock<i64>,
    new_york: RwLock<i64>,
}

impl Books {
    fn new() -> Self {
        Self {
            london: RwLock::new(0),
            new_york: RwLock::new(0),
        }
    }

    fn add(&self, amount: i64) {
        *self.london.write().unwrap() += amount;
    }

    fn total(&self) -> i64 {
        let london = self.london.read().unwrap();
        let new_york = self.new_york.read().unwrap();
        *london + *new_york
    }

    fn move_one(&self, from_london: bool) {
        let (from, to) = if from_london {
            (&self.london, &self.new_york)
        } else {
            (&self.new_york, &self.london)
        };
        let mut from = from.write().unwrap();
        let mut to = to.write().unwrap();
        *from -= 1;
        *to += 1;
    }
}

fn books() -> SharedSteps<Books> {
    shared_steps(Books::new)
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn write_lock_deadlock() {
    let moves = books().step("move_one", booleans(), |books: &Books, from_london| {
        books.move_one(from_london);
    });
    for_all(moves).threads(2).seed(1).check();
}

#[test]
fn reads_and_writes_pass() {
    let adds = books()
        .step(
            "add",
            integers::<i64>().at_least(1).at_most(9),
            |books: &Books, amount| books.add(amount),
        )
        .step("total", (), |books: &Books, ()| record(books.total()));
    for_all(adds).threads(2).tries(10).seed(1).check();
}
