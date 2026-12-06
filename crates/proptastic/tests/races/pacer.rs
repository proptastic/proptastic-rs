//! A timed wait nothing ends but its time: it's no deadlock, as its time runs out when no thread
//! could go on.

use std::time::Duration;

use crate::sync::{Condvar, Mutex};
use proptastic::{for_all, shared_steps};

pub struct Pacer {
    beats: Mutex<u32>,
    paused: Condvar,
}

impl Pacer {
    fn new() -> Self {
        Self {
            beats: Mutex::new(0),
            paused: Condvar::new(),
        }
    }

    /// Waits a moment for work that never comes, then beats.
    fn beat(&self) {
        let beats = self.beats.lock().unwrap();
        let (mut beats, _) = self
            .paused
            .wait_timeout(beats, Duration::from_millis(5))
            .unwrap();
        *beats += 1;
    }
}

#[test]
fn a_timed_wait_nothing_ends_but_its_time_is_no_deadlock() {
    let beats = shared_steps(Pacer::new).step("beat", (), |pacer: &Pacer, ()| pacer.beat());
    for_all(beats).threads(2).tries(10).seed(1).check();
}
