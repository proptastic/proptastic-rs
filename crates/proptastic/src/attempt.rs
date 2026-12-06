//! One try of a property's check: run with its panic caught and kept quiet, then judged passed,
//! discarded by [`assume`], or failed with the assertion's message.
//!
//! The panic hook is the process's, so it's installed once and never swapped per test: it stays
//! quiet only on a thread that is inside a try, and a test failing beside this one on another
//! thread still has its panic printed (RS1).

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt::Debug;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

/// What `assume` and a domain that can't draw unwind with: a try the property isn't about, not a
/// failure, and what rejected it, as a give-up message names it: `assume`, `a filter`.
struct Rejected(&'static str);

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
        reject("assume");
    }
}

/// Discards the try, `by` saying what rejected it: `a filter`, as a give-up message names it.
pub(crate) fn reject(by: &'static str) -> ! {
    panic::panic_any(Rejected(by))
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
    /// Discarded, saying what rejected it.
    Discarded(&'static str),
    Failed(Failure),
}

/// How a try failed: the assertion's message, and where it panicked, `src/lib.rs:12:5`, or none
/// for a check that returned an `Err`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    pub message: String,
    pub place: Option<String>,
}

impl Failure {
    /// A failure the check returned, which has no place.
    pub(crate) fn returned(message: String) -> Self {
        Self {
            message,
            place: None,
        }
    }
}

thread_local! {
    static INSIDE_A_TRY: Cell<bool> = const { Cell::new(false) };
    /// Where the last panic inside a try on this thread was, for the failure it becomes.
    static PANICKED_AT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Runs `check` as one try, its panic caught and not printed.
pub(crate) fn attempt<R: CheckResult>(check: impl FnOnce() -> R) -> Outcome {
    match caught(check) {
        Ok(returned) => returned.failure().map_or(Outcome::Passed, |message| {
            Outcome::Failed(Failure::returned(message))
        }),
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
    let place = PANICKED_AT.with(RefCell::take);
    result.map_err(|payload| match payload.downcast_ref::<Rejected>() {
        Some(Rejected(by)) => Outcome::Discarded(by),
        None => Outcome::Failed(Failure {
            message: message(payload.as_ref()),
            place,
        }),
    })
}

/// Installs, once for the process, the hook that keeps a try's panic quiet and hands every other
/// panic to the hook that was there before, so libtest's capture still holds it.
fn quiet_hook() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if INSIDE_A_TRY.with(Cell::get) {
                let place = info.location().map(ToString::to_string);
                PANICKED_AT.with(|at| at.replace(place));
            } else {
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

    /// The message a failed try says, and none for any other.
    fn said(outcome: Outcome) -> Option<String> {
        match outcome {
            Outcome::Failed(failure) => Some(failure.message),
            _ => None,
        }
    }

    #[test]
    fn a_panic_fails_the_try_with_its_message() {
        assert_eq!(
            said(attempt(|| -> () { panic!("static") })),
            Some("static".into())
        );
        assert_eq!(
            said(attempt(|| fail("formatted"))),
            Some("formatted".into())
        );
        let n = 3;
        assert_eq!(
            said(attempt(|| assert_eq!(n, 4, "n is {n}"))),
            Some("assertion `left == right` failed: n is 3\n  left: 3\n right: 4".into())
        );
        assert_eq!(
            said(attempt(|| -> () { panic::panic_any(7) })),
            Some("the check panicked with a value that isn't text".into())
        );
    }

    #[test]
    fn a_panic_s_failure_says_where_it_panicked() {
        let line = line!() + 1;
        let outcome = attempt(|| -> () { panic!("here") });
        let place = format!("{}:{line}:42", file!());
        assert_eq!(
            outcome,
            Outcome::Failed(Failure {
                message: "here".into(),
                place: Some(place),
            })
        );
        assert_eq!(PANICKED_AT.with(RefCell::take), None);
    }

    #[test]
    fn an_err_fails_the_try_with_its_debug_text_and_no_place() {
        assert_eq!(
            attempt(|| Err::<(), _>("too big")),
            Outcome::Failed(Failure::returned("\"too big\"".into()))
        );
    }

    #[test]
    fn an_assumption_discards_the_try_saying_so() {
        assert_eq!(attempt(|| assume(false)), Outcome::Discarded("assume"));
        assert_eq!(attempt(|| assume(true)), Outcome::Passed);
        assert_eq!(
            attempt(|| -> () { reject("a filter") }),
            Outcome::Discarded("a filter")
        );
    }

    #[test]
    fn a_part_of_a_try_gives_what_it_returned_or_how_it_ended() {
        assert_eq!(caught(|| 7), Ok(7));
        assert_eq!(caught(|| assume(false)), Err(Outcome::Discarded("assume")));
        assert_eq!(
            said(caught(|| fail("drawn")).unwrap_err()),
            Some("drawn".into())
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
