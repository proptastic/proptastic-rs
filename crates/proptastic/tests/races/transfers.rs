//! A deadlock through two mutexes: each move locks its two books in the order it's given, so
//! two moves the other way round each hold the book the other waits for.

use crate::sync::Mutex;
use proptastic::{booleans, for_all, shared_steps};

pub struct Transfers {
    london: Mutex<i64>,
    new_york: Mutex<i64>,
}

impl Transfers {
    fn new() -> Self {
        Self {
            london: Mutex::new(100),
            new_york: Mutex::new(100),
        }
    }

    fn move_one(&self, from_london: bool) {
        let (from, to) = if from_london {
            (&self.london, &self.new_york)
        } else {
            (&self.new_york, &self.london)
        };
        let mut from = from.lock().unwrap();
        let mut to = to.lock().unwrap();
        *from -= 1;
        *to += 1;
    }
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn deadlock() {
    let moves = shared_steps(Transfers::new).step(
        "move_one",
        booleans(),
        |transfers: &Transfers, from_london| transfers.move_one(from_london),
    );
    for_all(moves).threads(2).seed(1).check();
}
