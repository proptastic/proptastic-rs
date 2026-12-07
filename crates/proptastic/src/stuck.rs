//! How long a thread of steps may go without reaching a point, or an async try may go on waiting,
//! before it's stuck: 10 seconds of the wall clock (decision 39, R39), or shorter in proptastic's
//! own tests of a stuck one.

use std::cell::Cell;
use std::time::Duration;

/// How long a thread or an async try may wait before it's stuck.
pub(crate) const STUCK: Duration = Duration::from_secs(10);

thread_local! {
    /// How long a thread or a try may wait: [`STUCK`], or shorter in proptastic's tests of a stuck
    /// one, set on the thread that runs the schedules or calls `.check_async`.
    static STUCK_AFTER: Cell<Duration> = const { Cell::new(STUCK) };
}

/// How long a thread or a try started from this thread may wait before it's stuck.
pub(crate) fn wait() -> Duration {
    STUCK_AFTER.with(Cell::get)
}

/// `10 seconds`, or `300 ms` short of a whole second.
pub(crate) fn shown(wait: Duration) -> String {
    let millis = wait.as_millis();
    if millis % 1_000 == 0 {
        format!("{} seconds", millis / 1_000)
    } else {
        format!("{millis} ms")
    }
}

/// Runs `run` with a thread or a try counted stuck after `wait`, as proptastic's own tests of one
/// do.
#[cfg(test)]
pub(crate) fn stuck_after<T>(wait: Duration, run: impl FnOnce() -> T) -> T {
    let before = STUCK_AFTER.with(|stuck| stuck.replace(wait));
    let result = run();
    STUCK_AFTER.with(|stuck| stuck.set(before));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_is_said_in_seconds_or_milliseconds() {
        assert_eq!(shown(STUCK), "10 seconds");
        assert_eq!(shown(Duration::from_millis(300)), "300 ms");
        assert_eq!(shown(Duration::from_millis(1_500)), "1500 ms");
    }

    #[test]
    fn it_is_stuck_after_10_seconds_unless_a_test_sets_its_own() {
        assert_eq!(STUCK, Duration::from_secs(10));
        assert_eq!(wait(), STUCK);
        let short = Duration::from_millis(300);
        assert_eq!(stuck_after(short, wait), short);
        assert_eq!(wait(), STUCK);
    }
}
