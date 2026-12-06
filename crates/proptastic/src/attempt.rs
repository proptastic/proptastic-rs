//! One try of a property's check: run with its panic caught and kept quiet, then judged passed,
//! discarded by [`assume`], or failed with the assertion's message.
//!
//! The panic hook is the process's, so it's installed once and never swapped per test: it stays
//! quiet only on a thread that is inside a try, and a test failing beside this one on another
//! thread still has its panic printed (RS1).

use std::any::Any;
use std::cell::Cell;
use std::fmt::Debug;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

/// What `assume` unwinds with: a try the property isn't about, not a failure.
struct Rejected;

/// Discards the try when `condition` is false: the input is outside what the property is about,
/// so it neither passes nor fails, and doesn't count as a try. A property whose tries are nearly
/// all discarded gives up, and says how to draw only the inputs it's about.
///
/// ```
/// use proptastic::assume;
///
/// fn halves(n: u32) -> u32 {
///     assume(n % 2 == 0);
///     n / 2
/// }
/// assert_eq!(halves(4), 2);
/// ```
pub fn assume(condition: bool) {
    if !condition {
        panic::panic_any(Rejected);
    }
}

/// What a property's check returns: nothing, so an assertion's panic is the failure, or a
/// `Result`, so `?` works in the check and an `Err` fails the try with its `Debug` text.
pub trait CheckResult {
    /// The failure's message, if the check said it failed by returning.
    fn failure(self) -> Option<String>;
}

impl CheckResult for () {
    fn failure(self) -> Option<String> {
        None
    }
}

impl<E: Debug> CheckResult for Result<(), E> {
    fn failure(self) -> Option<String> {
        self.err().map(|error| format!("{error:?}"))
    }
}

/// How one try went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Passed,
    Discarded,
    /// Failed, with the assertion's message.
    Failed(String),
}

thread_local! {
    static INSIDE_A_TRY: Cell<bool> = const { Cell::new(false) };
}

/// Runs `check` as one try, its panic caught and not printed.
pub(crate) fn attempt<R: CheckResult>(check: impl FnOnce() -> R) -> Outcome {
    match caught(check) {
        Ok(returned) => returned.failure().map_or(Outcome::Passed, Outcome::Failed),
        Err(outcome) => outcome,
    }
}

/// Runs `run` as part of a try, as drawing its input is: what it returned, or, if it panicked,
/// quietly, how that ends the try.
pub(crate) fn caught<T>(run: impl FnOnce() -> T) -> Result<T, Outcome> {
    quiet_hook();
    let outer = INSIDE_A_TRY.with(|inside| inside.replace(true));
    let result = panic::catch_unwind(AssertUnwindSafe(run));
    INSIDE_A_TRY.with(|inside| inside.set(outer));
    result.map_err(|payload| {
        if payload.is::<Rejected>() {
            Outcome::Discarded
        } else {
            Outcome::Failed(message(payload.as_ref()))
        }
    })
}

/// Installs, once for the process, the hook that keeps a try's panic quiet and hands every other
/// panic to the hook that was there before, so libtest's capture still holds it.
fn quiet_hook() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !INSIDE_A_TRY.with(Cell::get) {
                previous(info);
            }
        }));
    });
}

/// A panic's text, as `panic!` and `assert!` give it.
fn message(payload: &(dyn Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "the check panicked with a value that isn't text".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A check that panics with `message`, saying it returns nothing.
    fn fail(message: &str) {
        panic!("{message}");
    }

    #[test]
    fn a_try_that_returns_passes() {
        assert_eq!(attempt(|| ()), Outcome::Passed);
        assert_eq!(attempt(|| Ok::<(), String>(())), Outcome::Passed);
    }

    #[test]
    fn a_panic_fails_the_try_with_its_message() {
        assert_eq!(
            attempt(|| -> () { panic!("static") }),
            Outcome::Failed("static".into())
        );
        assert_eq!(
            attempt(|| fail("formatted")),
            Outcome::Failed("formatted".into())
        );
        let n = 3;
        assert_eq!(
            attempt(|| assert_eq!(n, 4, "n is {n}")),
            Outcome::Failed(
                "assertion `left == right` failed: n is 3\n  left: 3\n right: 4".into()
            )
        );
        assert_eq!(
            attempt(|| -> () { panic::panic_any(7) }),
            Outcome::Failed("the check panicked with a value that isn't text".into())
        );
    }

    #[test]
    fn an_err_fails_the_try_with_its_debug_text() {
        assert_eq!(
            attempt(|| Err::<(), _>("too big")),
            Outcome::Failed("\"too big\"".into())
        );
    }

    #[test]
    fn an_assumption_discards_the_try() {
        assert_eq!(attempt(|| assume(false)), Outcome::Discarded);
        assert_eq!(attempt(|| assume(true)), Outcome::Passed);
    }

    #[test]
    fn a_part_of_a_try_gives_what_it_returned_or_how_it_ended() {
        assert_eq!(caught(|| 7), Ok(7));
        assert_eq!(caught(|| assume(false)), Err(Outcome::Discarded));
        assert_eq!(
            caught(|| fail("drawn")),
            Err(Outcome::Failed("drawn".into()))
        );
        assert!(!INSIDE_A_TRY.with(Cell::get));
    }

    #[test]
    fn a_try_inside_a_try_leaves_the_outer_one_quiet() {
        let outcome = attempt(|| {
            assert_eq!(attempt(|| ()), Outcome::Passed);
            assert!(INSIDE_A_TRY.with(Cell::get));
        });
        assert_eq!(outcome, Outcome::Passed);
        assert!(!INSIDE_A_TRY.with(Cell::get));
    }

    #[test]
    fn a_panic_outside_a_try_reaches_the_hook_before() {
        quiet_hook();
        let loud = std::thread::spawn(|| panic!("loud")).join();
        assert!(loud.is_err());
    }
}
