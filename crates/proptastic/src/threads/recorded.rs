//! [`record`]: what a step on threads saw, which the steps one at a time must give too, in some
//! order (decision 39). A step records into a slot open on its thread while it runs; outside a step
//! on threads, or one at a time while a run is checked, nothing hears it.

use std::any::Any;
use std::cell::RefCell;
use std::fmt::{self, Debug};

use crate::SourceForm;
use crate::checker::Scope;

thread_local! {
    /// What the step running on this thread recorded, while one runs: none until it records.
    static SLOT: RefCell<Option<Option<Answer>>> = const { RefCell::new(None) };
}

/// Says what the step running on this thread saw, `record(account.withdraw(60))`: on threads, some
/// order of the steps, taken one at a time, must give every step what it recorded, or the run
/// fails, `no order of the threads' steps, one at a time, gives what they saw`. The last a step
/// records is what it saw. Anywhere else it does nothing.
///
/// # Examples
///
/// ```
/// use proptastic::record;
///
/// // Outside a step on threads, nothing hears it.
/// record(true);
/// ```
pub fn record<T: SourceForm + PartialEq + Send + 'static>(value: T) {
    SLOT.with(|slot| {
        if let Some(given) = slot.borrow_mut().as_mut() {
            *given = Some(Answer::of(value));
        }
    });
}

/// Runs `step` with a slot open for what it records: what it returned, and what it recorded.
pub(crate) fn recording<T>(step: impl FnOnce() -> T) -> (T, Option<Answer>) {
    let outer = SLOT.with(|slot| slot.replace(Some(None)));
    let closed = Closed(Some(outer));
    let returned = step();
    (returned, closed.answer())
}

/// The slot of a step that waits, swapped into the thread for each of its polls by
/// [`within`](crate::checker::within) and out after it, as the runtime may run other tasks on the
/// thread between two polls (decision 138): open, to hear what the step records, or closed, so
/// nothing does, as for a step taken one at a time.
pub(crate) struct Recording(Option<Option<Answer>>);

impl Recording {
    /// A slot that hears nothing, for a step taken one at a time.
    pub(crate) fn closed() -> Self {
        Self(None)
    }

    /// A slot open to hear what a step on a task records (R38).
    pub(crate) fn open() -> Self {
        Self(Some(None))
    }

    /// What the step recorded last, once it's done: none when it recorded nothing, or the slot
    /// was closed.
    pub(crate) fn answer(self) -> Option<Answer> {
        self.0.flatten()
    }
}

impl Scope for Recording {
    fn swap(&mut self) {
        self.0 = SLOT.with(|slot| slot.replace(self.0.take()));
    }
}

/// Puts back the slot that was open before a step's, however the step ended.
struct Closed(Option<Option<Option<Answer>>>);

impl Closed {
    /// What the step recorded, its slot closed.
    fn answer(mut self) -> Option<Answer> {
        let outer = self.0.take().unwrap_or_default();
        SLOT.with(|slot| slot.replace(outer)).flatten()
    }
}

impl Drop for Closed {
    fn drop(&mut self) {
        if let Some(outer) = self.0.take() {
            SLOT.with(|slot| slot.replace(outer));
        }
    }
}

/// A value a step recorded: compared with another by its type's `PartialEq`, and shown as its
/// source form shows it, `true`, `"alice"`.
pub(crate) struct Answer {
    value: Box<dyn Same>,
    shown: String,
}

impl Answer {
    fn of<T: SourceForm + PartialEq + Send + 'static>(value: T) -> Self {
        let shown = value.shown().flat();
        Self {
            value: Box::new(value),
            shown,
        }
    }

    /// `true`: the value as a failure shows it.
    pub(crate) fn shown(&self) -> &str {
        &self.shown
    }
}

impl PartialEq for Answer {
    fn eq(&self, other: &Self) -> bool {
        self.value.same(other.value.any())
    }
}

impl Eq for Answer {}

impl Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.shown)
    }
}

/// A value that can say whether another, of any type, equals it.
trait Same: Send {
    fn same(&self, other: &dyn Any) -> bool;
    fn any(&self) -> &dyn Any;
}

impl<T: PartialEq + Send + 'static> Same for T {
    fn same(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<T>() == Some(self)
    }

    fn any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checker;

    #[test]
    fn a_step_hears_the_last_it_recorded_and_nothing_else_does() {
        record(1_i64);
        let ((), answer) = recording(|| {
            record(1_i64);
            record(2_i64);
        });
        let answer = answer.unwrap();
        assert_eq!(answer.shown(), "2");
        assert_eq!(format!("{answer:?}"), "2");
        let ((), none) = recording(|| ());
        assert!(none.is_none());
        assert!(SLOT.with(|slot| slot.borrow().is_none()));
    }

    #[test]
    fn a_waiting_step_s_slot_is_the_thread_s_only_while_it_s_polled() {
        let mut open = Recording(Some(None));
        let mut yielded = false;
        let step = std::future::poll_fn(|cx| {
            if yielded {
                return std::task::Poll::Ready(());
            }
            record(1_i64);
            yielded = true;
            cx.waker().wake_by_ref();
            std::task::Poll::Pending
        });
        {
            let mut step = std::pin::pin!(checker::within(&mut open, step));
            assert!(checker::polled_once(step.as_mut()).is_pending());
            // Between two polls the step's slot is put away: what another task records goes
            // nowhere.
            assert!(SLOT.with(|slot| slot.borrow().is_none()));
            record(2_i64);
            assert!(checker::polled_once(step.as_mut()).is_ready());
        }
        assert_eq!(open.0.flatten().unwrap().shown(), "1");
        let ((), outer) = recording(|| {
            record(3_i64);
            let mut closed = Recording::closed();
            checker::now(checker::within(&mut closed, async { record(4_i64) }));
        });
        assert_eq!(outer.unwrap().shown(), "3");
        assert!(SLOT.with(|slot| slot.borrow().is_none()));
    }

    #[test]
    fn an_open_slot_hears_its_step_s_last_record_and_a_closed_one_nothing() {
        let mut open = Recording::open();
        checker::now(checker::within(&mut open, async {
            record(1_i64);
            record(2_i64);
        }));
        assert_eq!(open.answer().unwrap().shown(), "2");
        let mut silent = Recording::open();
        checker::now(checker::within(&mut silent, async {}));
        assert!(silent.answer().is_none());
        let mut closed = Recording::closed();
        checker::now(checker::within(&mut closed, async { record(3_i64) }));
        assert!(closed.answer().is_none());
    }

    #[test]
    fn answers_are_equal_by_their_type_s_equality() {
        let answer = |value: &dyn Fn()| recording(value).1.unwrap();
        assert_eq!(answer(&|| record(true)), answer(&|| record(true)));
        assert_ne!(answer(&|| record(true)), answer(&|| record(false)));
        assert_ne!(answer(&|| record(1_i64)), answer(&|| record(1_i32)));
        assert_eq!(answer(&|| record("al".to_string())).shown(), "\"al\"");
    }

    #[test]
    fn a_step_that_panics_closes_its_slot() {
        let unwound = std::panic::catch_unwind(|| {
            recording(|| {
                record(1_i64);
                panic!("in the step");
            })
        });
        assert!(unwound.is_err());
        assert!(SLOT.with(|slot| slot.borrow().is_none()));
        let (inner, outer) = recording(|| {
            let ((), inner) = recording(|| record(1_i64));
            record(2_i64);
            inner
        });
        assert_eq!(inner.unwrap().shown(), "1");
        assert_eq!(outer.unwrap().shown(), "2");
    }
}
