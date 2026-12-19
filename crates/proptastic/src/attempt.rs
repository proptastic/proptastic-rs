//! One try of a property's check: run with its panic caught and kept quiet, then judged passed,
//! discarded by [`assume`], or failed with the assertion's message.
//!
//! The panic hook is the process's, so it's installed once and never swapped per test: it stays
//! quiet only on a thread that is inside a try, and a test failing beside this one on another
//! thread still has its panic printed (RS1).

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt::{self, Debug, Display};
use std::future::{Future, poll_fn};
use std::panic::{self, AssertUnwindSafe};
use std::pin::pin;
use std::sync::Once;
use std::task::Poll;
use std::time::Duration;

use crate::steps::Played;
use crate::stuck;

/// What `assume` and a domain that can't draw unwind with: a try the property isn't about, not a
/// failure, and what rejected it, as a give-up message names it: `assume`, `a filter`.
struct Rejected(&'static str);

/// Discards the try when `condition` is false: the input is outside what the property is about,
/// so it neither passes nor fails, and doesn't count as a try. A property whose tries are nearly
/// all discarded gives up, and says how to draw only the inputs it's about.
///
/// # Examples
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
#[diagnostic::on_unimplemented(
    message = "a check or a step returns `()` or `Result<(), E>`, not `{Self}`",
    label = "returns `{Self}`",
    note = "a check that awaits is an `async |x| …` closure, run by `.check_async(…).await`, not \
            `.check(…)`"
)]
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

/// What a failing try said: the assertion's message, where it panicked, if it did, and, for a
/// stateful test, the steps it took ([`crate::steps`]), whose last failed or after which an
/// invariant broke, or how its threads interleaved ([`crate::threads`]). A failure whose message
/// changes shape with its input, as an answer a model doesn't give prints both answers, has a key
/// that names the bug in its place ([`Bug`](crate::bug::Bug)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    pub message: String,
    pub at: Option<Place>,
    pub steps: Option<Box<Played>>,
    pub key: Option<String>,
}

impl Failure {
    /// A failure that says `message`, from no place: a check that returned its failure.
    pub(crate) fn said(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            at: None,
            steps: None,
            key: None,
        }
    }

    /// An async try's, still waiting after `wait`, and dropped (R39). It has no place, as nothing
    /// panicked, and a message that is the same shape every time, so it's its own bug: shrinking
    /// keeps only inputs that are stuck too ([`Bug`](crate::bug::Bug)).
    pub(crate) fn stuck(wait: Duration) -> Self {
        Self::said(format!(
            "the check was still waiting after {}, so it's stuck: it waits for something that \
             never comes, such as a lock never let go, a message never sent or a task that never \
             ends. It was dropped, which stopped it at the .await it was waiting on",
            stuck::shown(wait)
        ))
    }

    /// What leads the failure's panic: its message, then, for a step's own failure, the line that
    /// names the step, `step 3 failed: withdraw("alice", 1)` (decision 32).
    pub(crate) fn lead(&self) -> String {
        let later = self.steps.as_deref().and_then(Played::later);
        let message = self.message.clone() + &later.unwrap_or_default();
        // A message that says nothing leaves a blank line, which the panic's text trims.
        match self.step_line() {
            Some(line) => format!("{message}\n{line}"),
            None => message,
        }
    }

    /// What the event's `assertion` says: for a step's own failure the line that names the step,
    /// as Java's says it; else the message.
    pub(crate) fn assertion(&self) -> String {
        self.step_line().unwrap_or_else(|| self.message.clone())
    }

    fn step_line(&self) -> Option<String> {
        self.steps.as_deref().and_then(Played::line)
    }
}

/// What a stateful test's run unwinds with when it fails: the failure, its steps with it, which a
/// panic's message alone couldn't carry.
pub(crate) struct Traced(pub Failure);

/// Where a panic was raised: its file as cargo passed it to rustc, its line and its column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

impl Display for Place {
    /// `tests/cart.rs:19:21`, as a panic names its place.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.column)
    }
}

thread_local! {
    static INSIDE_A_TRY: Cell<bool> = const { Cell::new(false) };
    /// Where the try's panic was raised, as the hook saw it.
    static PANICKED_AT: RefCell<Option<Place>> = const { RefCell::new(None) };
}

/// Runs `check` as one try, its panic caught and not printed.
pub(crate) fn attempt<R: CheckResult>(check: impl FnOnce() -> R) -> Outcome {
    judged(caught(check))
}

/// How a try went, from what its check returned or how it ended.
pub(crate) fn judged<R: CheckResult>(returned: Result<R, Outcome>) -> Outcome {
    match returned {
        Ok(returned) => returned.failure().map_or(Outcome::Passed, |message| {
            Outcome::Failed(Failure::said(message))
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
    let at = PANICKED_AT.with(RefCell::take);
    result.map_err(|payload| ended(payload, at))
}

/// Runs `future` as part of a try, as [`caught`] runs a closure: inside the try for each poll, and
/// quiet if a poll panics, so it's caught on whichever poll raises it, on whichever thread.
pub(crate) async fn caught_polls<F: Future>(future: F) -> Result<F::Output, Outcome> {
    quiet_hook();
    let mut future = pin!(future);
    poll_fn(|cx| {
        let outer = INSIDE_A_TRY.with(|inside| inside.replace(true));
        let polled = panic::catch_unwind(AssertUnwindSafe(|| future.as_mut().poll(cx)));
        INSIDE_A_TRY.with(|inside| inside.set(outer));
        let at = PANICKED_AT.with(RefCell::take);
        match polled {
            Ok(Poll::Pending) => Poll::Pending,
            Ok(Poll::Ready(output)) => Poll::Ready(Ok(output)),
            Err(payload) => Poll::Ready(Err(ended(payload, at))),
        }
    })
    .await
}

/// How a try that unwound with `payload`, its panic raised `at`, ends: discarded, or failed.
fn ended(payload: Box<dyn Any + Send>, at: Option<Place>) -> Outcome {
    if let Some(Rejected(by)) = payload.downcast_ref::<Rejected>() {
        return Outcome::Discarded(by);
    }
    match payload.downcast::<Traced>() {
        Ok(traced) => Outcome::Failed(traced.0),
        Err(payload) => Outcome::Failed(Failure {
            message: message(payload.as_ref()),
            at,
            steps: None,
            key: None,
        }),
    }
}

/// Installs, once for the process, the hook that keeps a try's panic quiet, noting where it was
/// raised, and hands every other panic to the hook that was there before, so libtest's capture
/// still holds it.
fn quiet_hook() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if INSIDE_A_TRY.with(Cell::get) {
                let at = info.location().map(|location| Place {
                    file: location.file().to_string(),
                    line: location.line(),
                    column: location.column(),
                });
                PANICKED_AT.with(|place| place.replace(at));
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

    /// What a failed try said; `None` for one that didn't fail.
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
        assert_eq!(said(attempt(|| ())), None);
    }

    #[test]
    fn a_panic_s_failure_says_where_it_was_raised() {
        let three = 3;
        let line = line!() + 1;
        let outcome = attempt(|| assert!(three == 4, "sums"));
        let at = Place {
            file: file!().into(),
            line,
            column: 34,
        };
        assert_eq!(at.to_string(), format!("{}:{line}:34", file!()));
        let failure = Failure {
            message: "sums".into(),
            at: Some(at),
            steps: None,
            key: None,
        };
        assert_eq!(outcome, Outcome::Failed(failure));
        // The place is taken with the failure, so the next try starts with none.
        let outcome = attempt(|| Err::<(), _>("returned"));
        assert_eq!(outcome, Outcome::Failed(Failure::said("\"returned\"")));
        assert_eq!(caught(|| assume(false)), Err(Outcome::Discarded("assume")));
        assert_eq!(PANICKED_AT.with(RefCell::take), None);
    }

    #[test]
    fn a_stuck_try_says_how_long_it_waited_and_that_it_was_dropped() {
        let stuck = Failure::stuck(Duration::from_secs(10));
        assert_eq!(
            stuck.message,
            "the check was still waiting after 10 seconds, so it's stuck: it waits for something \
             that never comes, such as a lock never let go, a message never sent or a task that \
             never ends. It was dropped, which stopped it at the .await it was waiting on"
        );
        assert_eq!((stuck.at, stuck.steps), (None, None));
        let short = Failure::stuck(Duration::from_millis(300));
        assert!(short.message.contains("after 300 ms, so"));
    }

    #[test]
    fn an_err_fails_the_try_with_its_debug_text() {
        assert_eq!(
            attempt(|| Err::<(), _>("too big")),
            Outcome::Failed(Failure::said("\"too big\""))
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
