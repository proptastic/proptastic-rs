//! Async steps (R37): each taken by awaiting it, on the runtime that awaits the property; drawn as
//! the run goes, each awaited in the try's play before the next is drawn, or, drawn outside a try,
//! where drawing can't wait, ending the run; and stuck once it has waited as long as a try may.

use std::future::pending;
use std::time::{Duration, Instant};

use tokio::runtime::{Builder, Runtime};

use super::*;
use crate::attempt::Failure;
use crate::handles;
use crate::stuck::stuck_after;

/// A runtime of tokio's on this thread alone, as `#[tokio::test]`'s default.
fn one_thread() -> Runtime {
    Builder::new_current_thread().enable_time().build().unwrap()
}

/// How the stateful test of `steps`, seeded 0x5eed, ended, awaited on a runtime of one thread.
fn awaited<S: 'static, W>(steps: Steps<S, W>) -> Result<u32, String> {
    let dir = scratch();
    let run = for_all(steps).seed(0x5eed).awaited(settings(&dir));
    let ended = one_thread().block_on(run);
    let _ = std::fs::remove_dir_all(&dir);
    ended
}

/// A run's steps drawn outside a try, where drawing can't wait, from `choices`.
fn drawn_alone<S: 'static, W>(steps: &Steps<S, W>, choices: &str) -> usize {
    let choices = Choices::parse(choices).unwrap();
    Source::replay(&choices).draw(steps).len()
}

/// Steps drawn as the run goes, as `kept` draws them, after `open`, which keeps a handle.
fn opening<W>(open: Steps<(), W>, kept: handles::Handles<u8>) -> Steps<(), W> {
    open.step("use", kept, |_: &mut (), _| ())
}

#[test]
fn a_step_drawn_where_drawing_can_t_wait_ends_the_run_if_it_waits() {
    let kept = handles::<u8>("slot");
    let keeping = kept.clone();
    let ready = steps(|| ()).step_async("open", (), async move |_: &mut (), ()| {
        keeping.keep(1);
    });
    // A flag and a pick for each step: open, then use the slot it kept.
    let choices = "1/1 0/1 1/1 1/1 0/0 0/1";
    assert_eq!(drawn_alone(&opening(ready, kept.clone()), choices), 2);
    let waits = steps(|| ()).step_async("open", (), async |_: &mut (), ()| {
        tokio::task::yield_now().await;
    });
    assert_eq!(drawn_alone(&opening(waits, kept), choices), 1);
}

#[test]
fn a_step_kept_after_an_await_is_drawn_by_the_steps_after_it() {
    let kept = handles::<u8>("slot");
    let keeping = kept.clone();
    let open = steps(|| ()).step_async("open", (), async move |_: &mut (), ()| {
        tokio::task::yield_now().await;
        keeping.keep(1);
    });
    let steps = open.step("use", kept, |_: &mut (), slot| assert_ne!(slot, 1));
    let failure = awaited(steps).unwrap_err();
    assert!(
        failure.starts_with("assertion `left != right` failed"),
        "{failure}"
    );
    assert!(
        failure.contains("shrunk steps:\n    1. let slot1 = open()\n    2. use(slot1)\n"),
        "{failure}"
    );
}

#[test]
fn a_step_that_never_wakes_fails_the_try_as_stuck() {
    let wait = Duration::from_millis(50);
    let never = steps(|| ()).step_async("wait", (), async |_: &mut (), ()| {
        pending::<()>().await;
    });
    let start = Instant::now();
    let failure = stuck_after(wait, || awaited(never)).unwrap_err();
    assert!(
        failure.starts_with(&Failure::stuck(wait).message),
        "{failure}"
    );
    assert!(failure.contains("counterexample: 1 steps\n"), "{failure}");
    assert!(start.elapsed() >= wait);
}

#[test]
fn a_step_drawn_as_the_run_goes_that_never_wakes_fails_the_try_as_stuck() {
    let wait = Duration::from_millis(50);
    let kept = handles::<u8>("slot");
    let never = steps(|| ()).step_async("open", (), async |_: &mut (), ()| {
        pending::<()>().await;
    });
    let start = Instant::now();
    let failure = stuck_after(wait, || awaited(opening(never, kept))).unwrap_err();
    assert!(
        failure.starts_with(&Failure::stuck(wait).message),
        "{failure}"
    );
    // Drawn again to show it, outside a try, where drawing can't wait, it ends at the step that
    // waits.
    assert!(failure.contains("counterexample: 1 steps\n"), "{failure}");
    assert!(start.elapsed() >= wait);
}

#[test]
fn an_enum_s_steps_take_no_async_step() {
    let values = steps_of(
        || 0_u8,
        integers::<u8>(),
        |state: &mut u8, value| *state = value,
    );
    let refused = refused(|| {
        let _ = values.step_async("wait", (), async |_: &mut u8, ()| ());
    });
    assert_eq!(
        refused,
        "proptastic: a step of steps_of(…) is the enum's own: add a variant, and skip it with \
         assume(…) in the function that takes it"
    );
}
