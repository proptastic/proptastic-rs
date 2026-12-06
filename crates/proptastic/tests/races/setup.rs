//! A value set up once, by whichever thread asks first, while the others wait for it: a `Once`
//! whose run reaches points of its own passes.

use crate::sync::Once;
use crate::sync::atomic::{AtomicU64, Ordering};
use proptastic::{for_all, record, shared_steps};

pub struct Setup {
    once: Once,
    rate: AtomicU64,
}

impl Setup {
    fn new() -> Self {
        Self {
            once: Once::new(),
            rate: AtomicU64::new(0),
        }
    }

    /// The rate, set up first if no thread has.
    fn rate(&self) -> u64 {
        self.once.call_once(|| {
            let read = self.rate.load(Ordering::SeqCst);
            self.rate.store(read + 5, Ordering::SeqCst);
        });
        self.rate.load(Ordering::SeqCst)
    }
}

#[test]
fn a_value_set_up_once_passes() {
    let rates = shared_steps(Setup::new).step("rate", (), |setup: &Setup, ()| record(setup.rate()));
    for_all(rates).threads(2).tries(10).seed(1).check();
}
