//! [`Once`]: std's, which steps on threads see run.

use std::fmt::{self, Debug};
use std::panic::Location;
use std::sync::OnceState;

use crate::threads::points::{self, Ident};

/// std's `Once`, which steps on threads see: on a schedule, running it is a point first, and a
/// thread that asks while another runs it waits while another goes on, as std's does, so code that
/// switches inside it is seen there too. Anywhere but on a schedule it's std's, at std's cost.
pub struct Once {
    ident: Ident,
    inner: std::sync::Once,
}

impl Once {
    /// A `Once` not yet run, named where it's made: `Once made at config.rs:9`.
    #[track_caller]
    pub const fn new() -> Self {
        Self {
            ident: Ident::made("Once", Location::caller()),
            inner: std::sync::Once::new(),
        }
    }

    /// Runs `f` if no thread has run it to its end yet, else nothing; a thread that asks while
    /// another runs it waits for it. A run that panics poisons it, as std's does.
    pub fn call_once<F: FnOnce()>(&self, f: F) {
        let _ran = self.running();
        self.inner.call_once(f);
    }

    /// Runs `f`, as [`call_once`](Self::call_once) does, even when an earlier run panicked: `f`
    /// is told whether one did.
    pub fn call_once_force<F: FnOnce(&OnceState)>(&self, f: F) {
        let _ran = self.running();
        self.inner.call_once_force(f);
    }

    /// Whether a run has ended without a panic.
    pub fn is_completed(&self) -> bool {
        self.inner.is_completed()
    }

    /// On a schedule, a point, then waits while another thread runs it: until dropped, this thread
    /// runs it.
    fn running(&self) -> Running<'_> {
        points::call_once(&self.ident);
        Running { once: self }
    }
}

/// A `Once` running on this thread, which the schedule hears is done when this is dropped, a
/// panic and all.
struct Running<'a> {
    once: &'a Once,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        points::ran(&self.once.ident);
    }
}

impl Default for Once {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

/// As std's: `Once { state: .. }`.
impl Debug for Once {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::threads::schedule::alone;

    #[test]
    fn off_a_schedule_a_once_is_std_s() {
        let once = Once::new();
        let mut runs = 0;
        assert!(!once.is_completed());
        once.call_once(|| runs += 1);
        once.call_once(|| runs += 1);
        once.call_once_force(|_| runs += 1);
        assert_eq!(runs, 1);
        assert!(once.is_completed());
        assert!(format!("{once:?}").starts_with("Once"));
    }

    #[test]
    fn a_run_that_panics_poisons_it_and_a_forced_run_is_told() {
        let once = Once::default();
        let _ = std::panic::catch_unwind(|| once.call_once(|| panic!("while running it")));
        assert!(!once.is_completed());
        let mut told = None;
        once.call_once_force(|state| told = Some(state.is_poisoned()));
        assert_eq!(told, Some(true));
        assert!(once.is_completed());
        once.call_once_force(|_| told = None);
        assert_eq!(told, Some(true));
    }

    #[test]
    fn a_once_is_named_where_it_s_made() {
        let at = Location::caller();
        let made = Once::new();
        let default = Once::default();
        for (once, line) in [(&made, 1), (&default, 2)] {
            let name = format!("Once made at once.rs:{}", at.line() + line);
            assert_eq!(once.ident.name(), name);
        }
    }

    #[test]
    fn on_a_schedule_running_it_is_a_point_that_holds_no_lock_a_column_shows() {
        let once = Once::new();
        let name = once.ident.name();
        let (ran, said, events) = alone(|| {
            once.call_once(|| {});
            once.call_once_force(|_| {});
        });
        assert!(ran.is_ok());
        assert_eq!(said, [format!("runs {name}"), format!("runs {name}")]);
        assert!(events.is_empty(), "{events:?}");
    }
}
