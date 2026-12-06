//! A map checked under its read lock, then put to under its write lock: two registrations of one
//! name both succeed.

use std::collections::HashMap;

use crate::sync::RwLock;
use crate::sync::atomic::{AtomicU64, Ordering};
use proptastic::{elements, for_all, record, shared_steps};

pub struct Registry {
    ids: RwLock<HashMap<String, u64>>,
    next: AtomicU64,
}

impl Registry {
    fn new() -> Self {
        Self {
            ids: RwLock::new(HashMap::new()),
            next: AtomicU64::new(0),
        }
    }

    /// Registers `name` if it isn't yet: whether it wasn't.
    fn register(&self, name: &str) -> bool {
        if self.ids.read().unwrap().contains_key(name) {
            return false;
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        self.ids.write().unwrap().insert(name.to_string(), id);
        true
    }
}

#[test]
#[ignore = "a race the kit finds, run by its test in a child process"]
fn check_then_put() {
    let registrations = shared_steps(Registry::new).step(
        "register",
        elements(["ada", "alan"]),
        |registry: &Registry, name| record(registry.register(name)),
    );
    for_all(registrations).threads(2).seed(1).check();
}
