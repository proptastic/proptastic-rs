//! An input that hangs (decision 70). A check that never returns would hold the search for ever,
//! with nothing said of the input that did it, so while an armed search runs an input a thread
//! beside it looks at the time: one that has run past its limit is written, its choices, to
//! `fuzz/hang-<hash>` under proptastic's directory, and the process ends with 3, which `fuzz` reads.
//!
//! Only proptastic's own part of an input is timed, and the check: its draw, then the check, or,
//! where it waits, each of its polls. A try that's waiting has a deadline of its own, 10 seconds
//! (R39), and so has a schedule of steps on threads: either fails as stuck, which says more than a
//! hang does, so neither is timed here ([`own_deadline`]).
//!
//! The thread looks at the time first and takes a copy of the input only once it's late, so a
//! search pays for two looks at the clock an input, not for a copy of each.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use proptastic_files::choices::{Choice, Choices};
use proptastic_files::fuzz;

/// How long an input may run, unless `PROPTASTIC_FUZZ_INPUT_LIMIT` says otherwise: a second, as
/// the Java edition's worker gives one.
pub(crate) const LIMIT: Duration = Duration::from_secs(1);

/// What the process ends with when an input hangs, as a worker does.
const HUNG: i32 = 3;

/// The choices a fresh input has drawn so far, noted as it draws them.
pub(crate) type Noted = Arc<Mutex<Vec<Choice>>>;

/// The input a search runs, as it can be read from another thread.
#[derive(Debug)]
pub(crate) enum Held {
    /// The choices it's drawn from: replayed, they draw it again.
    Choices(Choices),
    /// What it has drawn, for one drawn afresh.
    Noted(Noted),
}

impl Held {
    fn choices(&self) -> Choices {
        match self {
            Self::Choices(choices) => choices.clone(),
            Self::Noted(noted) => Choices::from(locked(noted).clone()),
        }
    }
}

/// The input an armed search is running, and since when, if it's being timed.
#[derive(Debug, Default)]
pub(crate) struct Watched(Mutex<Running>);

#[derive(Debug, Default)]
struct Running {
    input: Option<Held>,
    since: Option<Instant>,
}

impl Watched {
    /// The search runs `input` from now.
    pub(crate) fn starts(&self, input: Held) {
        *locked(&self.0) = Running {
            input: Some(input),
            since: Some(Instant::now()),
        };
    }

    /// Times the input from now, or not at all until it's told to again: whether it was timed.
    pub(crate) fn timed(&self, timed: bool) -> bool {
        let since = timed.then(Instant::now);
        std::mem::replace(&mut locked(&self.0).since, since).is_some()
    }

    /// Runs `run` with the input untimed, then timed again from its end, if it was before: a
    /// schedule run to shrink a find isn't.
    fn untimed<T>(&self, run: impl FnOnce() -> T) -> T {
        let before = self.timed(false);
        let ran = run();
        if before {
            self.timed(true);
        }
        ran
    }

    /// The choices of the input that has run for `limit` or longer, if one has.
    pub(crate) fn overdue(&self, limit: Duration) -> Option<Choices> {
        let running = locked(&self.0);
        running.since?.elapsed().checked_sub(limit)?;
        running.input.as_ref().map(Held::choices)
    }
}

fn locked<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the process's one armed search runs, once one is armed.
static WATCHED: OnceLock<Arc<Watched>> = OnceLock::new();

/// Watches the search this process is armed for: an input of it that runs past `limit` is written
/// under `dir`, proptastic's directory, and ends the process.
pub(crate) fn watching(dir: PathBuf, limit: Duration) -> Arc<Watched> {
    let watched = Arc::clone(WATCHED.get_or_init(Arc::default));
    let theirs = Arc::clone(&watched);
    let _ = std::thread::Builder::new()
        .name("proptastic-fuzz-watchdog".into())
        .spawn(move || watch(&theirs, &dir, limit));
    watched
}

/// Looks until an input is late, writes it and ends the process.
fn watch(watched: &Watched, dir: &Path, limit: Duration) {
    let hung = loop {
        std::thread::sleep(look(limit));
        if let Some(choices) = watched.overdue(limit) {
            break choices;
        }
    };
    if let Err(error) = fuzz::write_hang(dir, &hung) {
        eprintln!("proptastic: an input ran past its limit, and couldn't be written: {error}");
    }
    std::process::exit(HUNG);
}

/// How long between two looks: a tenth of `limit`, but 10 ms at least.
fn look(limit: Duration) -> Duration {
    (limit / 10).max(Duration::from_millis(10))
}

/// Runs `run`, which has a deadline of its own, with the input this process's armed search is
/// running, if it is, untimed.
pub(crate) fn own_deadline<T>(run: impl FnOnce() -> T) -> T {
    match WATCHED.get() {
        Some(watched) => watched.untimed(run),
        None => run(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(text: &str) -> Held {
        Held::Choices(Choices::parse(text).unwrap())
    }

    /// The choices of the input late by now, on a limit it can't but have passed.
    fn late(watched: &Watched) -> Option<String> {
        watched
            .overdue(Duration::ZERO)
            .map(|choices| choices.text().to_string())
    }

    #[test]
    fn an_input_is_late_once_it_has_run_past_the_limit() {
        let watched = Watched::default();
        assert_eq!(late(&watched), None, "nothing runs");
        watched.starts(held("1/9 2/9"));
        assert_eq!(watched.overdue(Duration::from_secs(60)), None);
        assert_eq!(late(&watched).as_deref(), Some("1/9 2/9"));
    }

    #[test]
    fn an_input_is_timed_only_while_it_runs() {
        let watched = Watched::default();
        watched.starts(held("1/9"));
        watched.timed(false);
        assert_eq!(late(&watched), None, "it waits, or it's over");
        watched.timed(true);
        assert_eq!(watched.overdue(Duration::from_secs(60)), None, "from now");
        assert_eq!(late(&watched).as_deref(), Some("1/9"));
    }

    #[test]
    fn a_fresh_input_is_what_it_has_drawn_so_far() {
        let watched = Watched::default();
        let noted = Noted::default();
        watched.starts(Held::Noted(Arc::clone(&noted)));
        assert_eq!(late(&watched).as_deref(), Some(""));
        let mut source = crate::Source::random(0x5eed).noting(noted);
        let drawn = [source.choice(9), source.choice(99)];
        let said = format!("{}/9 {}/99", drawn[0], drawn[1]);
        assert_eq!(late(&watched), Some(said));
    }

    #[test]
    fn what_keeps_its_own_deadline_isnt_timed() {
        let watched = Watched::default();
        watched.starts(held("1/9"));
        assert_eq!(watched.untimed(|| late(&watched)), None);
        assert_eq!(late(&watched).as_deref(), Some("1/9"));
        watched.timed(false);
        watched.untimed(|| ());
        assert_eq!(late(&watched), None, "it wasn't timed before");
    }

    #[test]
    fn it_looks_ten_times_in_each_limit_but_never_more_than_a_hundred_a_second() {
        let millis = Duration::from_millis;
        assert_eq!(look(millis(1_000)), millis(100));
        assert_eq!(look(millis(20)), millis(10));
    }
}
