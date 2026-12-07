//! What tasks played alone, under `.check()`, saw of a runtime they may be inside. Played alone,
//! every wake should be the tasks' own; but inside a runtime, as a `#[tokio::test]`'s body is,
//! tokio defers a wake from `yield_now` or from a task whose budget ran out until the runtime's own
//! task waits, which `.check()` never does, and on a multi-thread runtime's own thread a task whose
//! budget ran out wakes itself and waits, every poll. proptastic depends on no runtime (decision
//! 137), so it can't ask whether it's inside one: it notices what one does instead.
//!
//! A future left waiting with no wake is polled once more, a second look the future's contract
//! allows. One that goes on then had its wake deferred: the play goes on, and the check is refused
//! when it ends, as nothing it found can be trusted. One that wakes itself and waits
//! [`MOST_SPINS`] times in a row, with no step started or ended between, spins, as one whose
//! budget ran out does, and is refused the same way. One still waiting with no wake is a deadlock,
//! or a wake deferred where the second look can't see it, as a budget that ran out defers every
//! poll's: a failure there says both ([`HEDGE`]).

use std::cell::Cell;

/// How many polls in a row a task may wake itself and wait, with no step started or ended
/// between, before it's said to spin.
pub(crate) const MOST_SPINS: usize = 10_000;

/// What a failure of tasks played alone says under its message when a future in its play was left
/// waiting with no wake.
pub(crate) const HEDGE: &str = "  or a wake a runtime deferred: inside one, as a #[tokio::test]'s body is, tokio defers\n  \
                                wakes that .check() never sees, so there, run it with \
                                .check_async().await";

/// The refusal of a `.check()` whose tasks were played inside a runtime that deferred a wake or
/// spun a task.
pub(crate) const REFUSED: &str = "proptastic: .check() played the tasks inside a runtime, which \
                                  deferred a task's wake or left it waking itself with no end, as \
                                  tokio does inside a #[tokio::test]; run it there with \
                                  .check_async().await";

thread_local! {
    /// Whether a future played alone was left waiting with no wake since the schedule began.
    static UNWOKEN: Cell<bool> = const { Cell::new(false) };
    /// Whether a future played alone went on at a second look, or spun, since the check began.
    static LATE: Cell<bool> = const { Cell::new(false) };
}

/// A check of tasks played alone begins: nothing late seen yet.
pub(crate) fn begun() {
    LATE.with(|late| late.set(false));
}

/// Whether a future played alone since the check began went on at a second look, or spun.
pub(crate) fn late() -> bool {
    LATE.with(Cell::get)
}

/// A future played alone went on at a second look, or spun.
pub(crate) fn saw_late() {
    LATE.with(|late| late.set(true));
}

/// A schedule of tasks played alone begins: no future left waiting yet.
pub(crate) fn scheduled() {
    UNWOKEN.with(|unwoken| unwoken.set(false));
}

/// Whether a future played alone was left waiting with no wake since the schedule began.
pub(crate) fn unwoken() -> bool {
    UNWOKEN.with(Cell::get)
}

/// A future played alone was left waiting with no wake.
pub(crate) fn saw_unwoken() {
    UNWOKEN.with(|unwoken| unwoken.set(true));
}

/// Counts the polls in a row of one task that woke itself and waited, with no step between.
#[derive(Debug, Default)]
pub(crate) struct Spins {
    task: usize,
    clock: u32,
    count: usize,
}

impl Spins {
    /// Task `task` woke itself and waited, the schedule's clock at `clock`: whether it spins, as
    /// it has done so [`MOST_SPINS`] times in a row.
    pub(crate) fn spun(&mut self, task: usize, clock: u32) -> bool {
        if (task, clock) != (self.task, self.clock) {
            *self = Self {
                task,
                clock,
                count: 0,
            };
        }
        self.count += 1;
        self.count >= MOST_SPINS
    }
}
