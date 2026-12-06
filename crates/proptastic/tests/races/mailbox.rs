//! One letter at a time: `put` waits while the box is full, `take` while it's empty. Checked
//! once with `if` where it should be `while`, a woken `put` writes over a letter another put in
//! first, and a `take` waits for a notify no thread will give; checked in a loop, it passes.

use crate::sync::{Condvar, Mutex};
use proptastic::{SharedSteps, elements, for_all, record, shared_steps};

pub struct Mailbox {
    letter: Mutex<Option<String>>,
    changed: Condvar,
    checks_once: bool,
}

impl Mailbox {
    fn new(checks_once: bool) -> Self {
        Self {
            letter: Mutex::new(None),
            changed: Condvar::new(),
            checks_once,
        }
    }

    fn put(&self, sent: &str) {
        let mut letter = self.letter.lock().unwrap();
        if self.checks_once {
            if letter.is_some() {
                letter = self.changed.wait(letter).unwrap();
            }
        } else {
            while letter.is_some() {
                letter = self.changed.wait(letter).unwrap();
            }
        }
        *letter = Some(sent.to_string());
        self.changed.notify_all();
    }

    fn take(&self) -> String {
        let letter = self.letter.lock().unwrap();
        let mut letter = self
            .changed
            .wait_while(letter, |letter| letter.is_none())
            .unwrap();
        let taken = letter.take().unwrap_or_default();
        self.changed.notify_all();
        taken
    }

    /// A letter in and the next one out, as a relay passes a baton.
    fn relay(&self, sent: &str) -> String {
        self.put(sent);
        self.take()
    }
}

fn relays(checks_once: bool) -> SharedSteps<Mailbox> {
    shared_steps(move || Mailbox::new(checks_once)).step(
        "relay",
        elements(["a", "b", "c"]),
        |mailbox: &Mailbox, letter| record(mailbox.relay(letter)),
    )
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn wait_once() {
    for_all(relays(true)).threads(2).seed(1).check();
}

#[test]
fn code_that_waits_and_notifies_as_it_should_passes() {
    for_all(relays(false)).threads(2).tries(10).seed(1).check();
}
