//! Health checks over a run's first 100 random draws, or all of them when it draws fewer, but not
//! under 20 (decision 46): whether its domains draw what the check can use, before the tries are
//! spent. Corpus entries and examples aren't counted.
//!
//! `filter`: more than 3 in 4 of those tries discarded, by a filter or an assumption, or more than
//! 3 in 4 of the values filters drew rejected. `large`: more than 1 in 4 draws taking over 10,000
//! choices. Each fails the run, as the same seed draws the same again. `slow`: drawing those
//! values, not checking them, took over a second; it only warns, on stderr, as the same draws take
//! longer on a busier machine. `nondeterministic`: a try run again from its own choices gave
//! another outcome; it only warns, as the run's outcome stands (decision 160). `.allow(name,
//! reason)` says why one is fine, and it isn't made.

use std::cell::Cell;
use std::time::{Duration, Instant};

use crate::checker::{Scope, within};
use crate::coverage::fact;
use crate::report::{Fact, block};
use crate::shares::{grouped, one_place};

/// The checks, by the names `.allow` takes.
pub(crate) const CHECKS: [&str; 4] = ["filter", "large", "slow", "nondeterministic"];

/// How many tries, and how many shrink candidates, `nondeterministic` runs again at most.
pub(crate) const AGAIN: usize = 10;

/// How many random draws the checks look at.
const WINDOW: u64 = 100;

/// The fewest draws judged, when a run draws fewer than the window.
const FEWEST: u64 = 20;

/// A draw of more choices than this is large.
const LARGE: usize = 10_000;

/// Drawing the window's values for longer than this is slow.
const SLOW: Duration = Duration::from_secs(1);

/// What to do about draws that are too large, or too slow.
const BOUND: &str =
    "bound the sizes: .of_size(at_most(…)), .of_length(at_most(…)) or average_size(…)";

thread_local! {
    /// Whether the check running on this thread is a try run again for `nondeterministic`, which
    /// what counts the run's tries leaves out (decision 160).
    static RUNNING_AGAIN: Cell<bool> = const { Cell::new(false) };

    /// The values filters drew in the draw being measured, and those they rejected.
    static FILTERED: Cell<Option<(u64, u64)>> = const { Cell::new(None) };
}

/// What one draw took: how long, the values filters drew, and those they rejected.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Drawing {
    pub took: Duration,
    pub filter_drew: u64,
    pub filter_rejected: u64,
}

/// A value a filter drew in the draw being measured, kept or rejected.
pub(crate) fn filtered(kept: bool) {
    FILTERED.with(|filtered| {
        if let Some((drew, rejected)) = filtered.get() {
            filtered.set(Some((drew + 1, rejected + u64::from(!kept))));
        }
    });
}

/// `draw`, measured: what it returned, and what drawing took. Its filters are counted for each of
/// its polls and no longer, as the runtime may run other tasks between two.
pub(crate) async fn measured<T>(draw: impl Future<Output = T>) -> (T, Drawing) {
    let mut counting = Counting(Some((0, 0)));
    let started = Instant::now();
    let drawn = within(&mut counting, draw).await;
    let took = started.elapsed();
    let (filter_drew, filter_rejected) = counting.0.unwrap_or((0, 0));
    let drawing = Drawing {
        took,
        filter_drew,
        filter_rejected,
    };
    (drawn, drawing)
}

/// What one draw's filters drew and rejected, swapped into the thread for each of its polls.
struct Counting(Option<(u64, u64)>);

impl Scope for Counting {
    fn swap(&mut self) {
        self.0 = FILTERED.with(|filtered| filtered.replace(self.0));
    }
}

/// The name `check` gives, if it's one of the checks; else what `.allow` says to it.
pub(crate) fn named(check: &str) -> Result<&'static str, String> {
    CHECKS
        .into_iter()
        .find(|name| *name == check)
        .ok_or_else(|| {
            format!(
                "proptastic: .allow(…) names a health check, one of filter, large, slow or \
                 nondeterministic, not {check}"
            )
        })
}

/// One run's health checks: the checks allowed, each with why, and what the random draws so far
/// took.
#[derive(Debug, Default)]
pub(crate) struct Health {
    allowed: Vec<(&'static str, String)>,
    draws: u64,
    discarded: u64,
    large: u64,
    drawing: Duration,
    filter_drew: u64,
    filter_rejected: u64,
    judged: bool,
}

impl Health {
    pub(crate) fn new(allowed: Vec<(&'static str, String)>) -> Self {
        Self {
            allowed,
            ..Self::default()
        }
    }

    /// One random draw: how many choices it took, whether it was discarded, and what drawing it
    /// took. None once the checks are judged.
    pub(crate) fn count(&mut self, choices: usize, discarded: bool, drawing: Drawing) {
        if self.judged {
            return;
        }
        self.draws += 1;
        self.discarded += u64::from(discarded);
        self.large += u64::from(choices > LARGE);
        self.drawing += drawing.took;
        self.filter_drew += drawing.filter_drew;
        self.filter_rejected += drawing.filter_rejected;
    }

    /// Whether the window is full, so the checks can be judged.
    pub(crate) fn full(&self) -> bool {
        !self.judged && self.draws >= WINDOW
    }

    /// Whether the checks still wait to be judged, past the fewest draws they're judged on.
    pub(crate) fn waiting(&self) -> bool {
        !self.judged && self.draws >= FEWEST
    }

    /// The checks failed, as facts, judged once.
    pub(crate) fn judge(&mut self) -> Vec<Fact> {
        self.judged = true;
        let mut failed = Vec::new();
        if !self.allows("filter") {
            failed.extend(self.filter());
        }
        if self.large * 4 > self.draws && !self.allows("large") {
            let value = format!(
                "{} of the first {} draws took over {} choices each, over 1 in 4",
                grouped(&self.large.to_string()),
                grouped(&self.draws.to_string()),
                grouped(&LARGE.to_string()),
            );
            failed.push(fact("large", value));
        }
        failed
    }

    fn allows(&self, check: &str) -> bool {
        self.allowed.iter().any(|(allowed, _)| *allowed == check)
    }

    /// More than 3 in 4 draws discarded, or more than 3 in 4 of the values filters drew rejected:
    /// either way, most of what's drawn is thrown away.
    fn filter(&self) -> Option<Fact> {
        if self.discarded * 4 > self.draws * 3 {
            let value = format!(
                "{} of the first {} tries were discarded, over 3 in 4",
                grouped(&self.discarded.to_string()),
                grouped(&self.draws.to_string()),
            );
            return Some(fact("filter", value));
        }
        if self.filter_drew >= FEWEST && self.filter_rejected * 4 > self.filter_drew * 3 {
            let value = format!(
                "filters rejected {} of the {} values they drew in the first {} tries, over 3 in 4",
                grouped(&self.filter_rejected.to_string()),
                grouped(&self.filter_drew.to_string()),
                grouped(&self.draws.to_string()),
            );
            return Some(fact("filter", value));
        }
        None
    }

    /// The warning for a slow window, unless it's allowed: a header naming `property` and its
    /// seed, its rerun line where it has one, how long drawing took, then what to do. Slow drawing
    /// is most often costly work in a `map`, `filter` or `flat_map`, which each try and each shrink
    /// candidate pays again, so that comes first, and bounding the sizes second (decision 46).
    pub(crate) fn slow(
        &self,
        (property, seed): (&str, u64),
        rerun: Option<Fact>,
        width: usize,
    ) -> Option<String> {
        if self.drawing <= SLOW || self.allows("slow") {
            return None;
        }
        let header = format!("proptastic: {property} drew slowly (seed {seed:#x})");
        let took = format!(
            "slow: drawing the first {} tries' values took {} s, not counting the checks",
            grouped(&self.draws.to_string()),
            one_place(self.drawing.as_secs_f64()),
        );
        let bound = format!("or {BOUND}");
        let hints = [
            took.as_str(),
            "look for costly work in map, filter or flat_map: do it once, outside the domain, or \
             in the check",
            bound.as_str(),
            "or say why it's fine: .allow(\"slow\", \"…\")",
        ];
        let facts: Vec<Fact> = rerun.into_iter().collect();
        Some(block(&header, &facts, &hints, width))
    }
}

/// The warning for a try or a shrink candidate that gave another outcome when run again from its
/// own choices, `what` saying which and what it did each time: `try 6 passed, then failed when run
/// again from the same choices`, under a header naming `property` and its seed, and its rerun
/// line where it has one (decision 160).
pub(crate) fn nondeterministic(
    (property, seed): (&str, u64),
    what: &str,
    rerun: Option<Fact>,
    width: usize,
) -> String {
    let header =
        format!("proptastic: {property} ran differently from the same choices (seed {seed:#x})");
    let said = format!("nondeterministic: {what}");
    let hints = [
        said.as_str(),
        "look for a HashMap's or HashSet's order, the clock, threads of its own, or state an \
         earlier try left",
        "or say why it's fine: .allow(\"nondeterministic\", \"…\")",
    ];
    let facts: Vec<Fact> = rerun.into_iter().collect();
    block(&header, &facts, &hints, width)
}

/// How two runs of the same choices differ, if they do, `same` saying whether two failures are the
/// same bug: none when both passed, or both failed alike.
pub(crate) fn differs<F>(
    first: Option<&F>,
    then: Option<&F>,
    same: impl Fn(&F, &F) -> bool,
) -> Option<&'static str> {
    match (first, then) {
        (None, None) => None,
        (None, Some(_)) => Some("passed, then failed"),
        (Some(_), None) => Some("failed, then passed"),
        (Some(first), Some(then)) => {
            (!same(first, then)).then_some("failed, then failed otherwise")
        }
    }
}

/// The most passing tries kept to choose from: past twice this, every other one goes.
const KEPT: usize = 1_000;

/// The tries that passed, by number and choices, kept to choose up to [`AGAIN`] from: thinned to
/// at most twice [`KEPT`], every other one going each time, so a long run keeps a spread.
#[derive(Debug)]
pub(crate) struct Passed<C> {
    kept: Vec<(u32, C)>,
    stride: usize,
    seen: usize,
}

impl<C> Default for Passed<C> {
    fn default() -> Self {
        Self {
            kept: Vec::new(),
            stride: 1,
            seen: 0,
        }
    }
}

impl<C> Passed<C> {
    /// The try numbered `number`, which passed drawing `choices`, kept if it falls on the stride.
    pub(crate) fn add(&mut self, number: u32, choices: C) {
        let stride = self.stride;
        let seen = self.seen;
        self.seen += 1;
        if seen % stride != 0 {
            return;
        }
        self.kept.push((number, choices));
        if self.kept.len() >= 2 * KEPT {
            let mut at = 0;
            self.kept.retain(|_| {
                at += 1;
                at % 2 == 1
            });
            self.stride = stride * 2;
        }
    }

    /// The tries to run again: up to [`AGAIN`], spread evenly over those kept.
    pub(crate) fn chosen(&self) -> impl Iterator<Item = &(u32, C)> {
        spread(self.kept.len()).map(|at| &self.kept[at])
    }
}

thread_local! {
    /// What [`warn`] said on this thread, for a test to read back.
    #[cfg(test)]
    static WARNED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Says `warning` on stderr: a health check that only warns.
pub(crate) fn warn(warning: &str) {
    #[cfg(test)]
    WARNED.with(|warned| warned.borrow_mut().push(warning.to_string()));
    eprintln!("{warning}");
}

/// What [`warn`] said on this thread since it was last asked.
#[cfg(test)]
pub(crate) fn warned() -> Vec<String> {
    WARNED.with(|warned| warned.take())
}

/// `run`, a try run again for `nondeterministic`: what counts the run's tries, a model's outcomes
/// among them, leaves it out.
pub(crate) async fn again<T>(run: impl Future<Output = T>) -> T {
    RUNNING_AGAIN.with(|again| again.set(true));
    let ran = run.await;
    RUNNING_AGAIN.with(|again| again.set(false));
    ran
}

/// Whether the check running on this thread is a try run again for `nondeterministic`.
pub(crate) fn running_again() -> bool {
    RUNNING_AGAIN.with(Cell::get)
}

/// Up to [`AGAIN`] places spread evenly over `among`, each in the middle of its share.
pub(crate) fn spread(among: usize) -> impl Iterator<Item = usize> {
    let count = among.min(AGAIN);
    (0..count).map(move |at| (2 * at + 1) * among / (2 * count))
}

/// The failure: a fact for each check failed, the `rerun` fact when there is one, then what to do,
/// `header` naming the property.
pub(crate) fn failure(header: &str, failed: &[Fact], rerun: Option<Fact>, width: usize) -> String {
    let mut hints: Vec<String> = failed
        .iter()
        .map(|fact| {
            if fact.key == "filter" {
                "build values that meet the filter, in place of discarding the rest".to_string()
            } else {
                BOUND.to_string()
            }
        })
        .collect();
    let first = failed.first().map_or("filter", |fact| fact.key);
    hints.push(format!("or say why it's fine: .allow(\"{first}\", \"…\")"));
    let hints: Vec<&str> = hints.iter().map(String::as_str).collect();
    let facts: Vec<Fact> = failed.iter().cloned().chain(rerun).collect();
    block(header, &facts, &hints, width)
}

#[cfg(test)]
mod tests;
