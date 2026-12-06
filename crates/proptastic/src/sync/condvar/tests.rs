use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use super::*;
use crate::sync::Mutex;
use crate::threads::schedule::alone;

/// A flag under a lock, and the condition its changes are notified on.
struct Flag {
    set: Mutex<bool>,
    changed: Condvar,
    waiting: AtomicBool,
}

impl Flag {
    fn new() -> Self {
        Self {
            set: Mutex::new(false),
            changed: Condvar::new(),
            waiting: AtomicBool::new(false),
        }
    }

    /// Sets the flag once a thread waits for it, then notifies, `all` or one.
    fn raise(&self, all: bool) {
        while !self.waiting.load(Ordering::SeqCst) {
            thread::yield_now();
        }
        // Taken only once the waiting thread's wait has let it go.
        *self.set.lock().unwrap_or_else(PoisonError::into_inner) = true;
        if all {
            self.changed.notify_all();
        } else {
            self.changed.notify_one();
        }
    }
}

#[test]
fn off_a_schedule_a_wait_lasts_until_a_notify() {
    for all in [false, true] {
        let flag = Flag::new();
        thread::scope(|scope| {
            scope.spawn(|| flag.raise(all));
            let set = flag.set.lock().unwrap();
            flag.waiting.store(true, Ordering::SeqCst);
            let set = flag.changed.wait(set).unwrap();
            assert!(*set);
        });
    }
}

#[test]
fn off_a_schedule_a_wait_while_a_condition_holds_gives_back_the_poison() {
    let flag = Flag::new();
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _set = flag.set.lock().unwrap();
        panic!("while holding it");
    }));
    thread::scope(|scope| {
        scope.spawn(|| flag.raise(true));
        let set = flag.set.lock().unwrap_err().into_inner();
        flag.waiting.store(true, Ordering::SeqCst);
        let waited = flag.changed.wait_while(set, |set| !*set);
        assert!(*waited.unwrap_err().into_inner());
    });
}

#[test]
fn off_a_schedule_a_timed_wait_runs_out() {
    let flag = Flag::new();
    let set = flag.set.lock().unwrap();
    let (set, ended) = flag
        .changed
        .wait_timeout(set, Duration::from_millis(1))
        .unwrap();
    assert!(ended.timed_out());
    let (set, ended) = flag
        .changed
        .wait_timeout_while(set, Duration::from_millis(1), |set| !*set)
        .unwrap();
    assert!(ended.timed_out());
    let (_, ended) = flag
        .changed
        .wait_timeout_while(set, Duration::from_millis(1), |set| *set)
        .unwrap();
    assert!(!ended.timed_out());
    assert_eq!(format!("{:?}", flag.changed), "Condvar { .. }");
    let _ = Condvar::default();
}

#[test]
fn off_a_schedule_a_timed_wait_gives_back_the_poison() {
    let flag = Flag::new();
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _set = flag.set.lock().unwrap();
        panic!("while holding it");
    }));
    let set = flag.set.lock().unwrap_err().into_inner();
    let poisoned = flag
        .changed
        .wait_timeout(set, Duration::from_millis(1))
        .unwrap_err();
    assert!(poisoned.into_inner().1.timed_out());
}

#[test]
fn on_a_schedule_a_timed_wait_no_thread_ends_runs_out_letting_its_lock_go_till_then() {
    let flag = Flag::new();
    let (mutex, condvar) = (flag.set.ident.name(), flag.changed.ident.name());
    let (ran, said, events) = alone(|| {
        let set = flag.set.lock().unwrap();
        let (set, ended) = flag
            .changed
            .wait_timeout(set, Duration::from_secs(60))
            .unwrap();
        let (_, again) = flag
            .changed
            .wait_timeout_while(set, Duration::from_secs(60), |set| !*set)
            .unwrap();
        (ended.timed_out(), again.timed_out())
    });
    assert_eq!(ran.ok(), Some((true, true)));
    assert_eq!(said, [format!("takes {mutex}")]);
    assert_eq!(
        events,
        [
            format!("locks {mutex}"),
            format!("waits on {condvar}"),
            format!("locks {mutex} again"),
            format!("waits on {condvar}"),
            format!("locks {mutex} again"),
            format!("unlocks {mutex}"),
        ]
    );
}

#[test]
fn on_a_schedule_a_wait_no_thread_will_end_is_a_deadlock() {
    let flag = Flag::new();
    let (ran, _, events) = alone(|| {
        let set = flag.set.lock().unwrap();
        drop(flag.changed.wait(set));
    });
    assert!(ran.is_err());
    assert_eq!(events[1], format!("waits on {}", flag.changed.ident.name()));
}

#[test]
fn on_a_schedule_a_notify_is_a_point() {
    let flag = Flag::new();
    let name = flag.changed.ident.name();
    let (_, said, _) = alone(|| {
        flag.changed.notify_one();
        flag.changed.notify_all();
    });
    assert_eq!(
        said,
        [
            format!("notifies {name}"),
            format!("notifies all on {name}")
        ]
    );
}
