//! A failure the run found, replayed once and shrunk as far as it goes ([`crate::shrink`]), before
//! the run saves it and reports it.

use proptastic_files::choices::Choice;

use crate::attempt::{Failure, Outcome};
use crate::branches::Branches;
use crate::bug::Bug;
use crate::checker::{Checker, within};
use crate::found::Found;
use crate::health::{self, AGAIN};
use crate::run::tried;
use crate::shrink::{BUDGET, Ran, Replaying, Shrunk, related, reshaped, shrink_relating, together};
use crate::source_form::written::Writing;
use crate::typed::Typed;
use crate::{Domain, Source};

/// What says a shrink candidate ran differently from the same choices, where the run checks it.
pub(crate) type Warn<'a> = Option<&'a dyn Fn(&str)>;

/// `found`, replayed once, then, when `shrinking`, shrunk to the smallest input that fails the same
/// way: its choices, its failure and the steps shrinking took. An input that passes when it runs
/// again is flaky and isn't shrunk, as shrinking would chase noise (decision 18); a shrunk input
/// that doesn't fail the same way when it runs again is dropped for the one found. Where `again`
/// says, every 10th candidate, up to 10, is run twice, and the first that does something else
/// the second time is warned of, `nondeterministic` (decision 160).
pub(crate) async fn shrunk<T>(
    found: Found,
    (shrinking, again): (bool, Warn<'_>),
    domain: &impl Domain<T>,
    check: &mut impl Checker<T>,
) -> Found {
    let bug = Bug::of(&found.failure);
    // Replayed keeping each draw's span, which a random try doesn't, for the shrinker: the same
    // choices however it failed this time, which the shrinker's test judges. Writing, as a
    // stateful test's failure shows the steps it took from it when it isn't shrunk.
    let replay = trial(domain, check, found.choices.choices());
    let Some((replayed, start)) = within(&mut Writing::new(), replay).await else {
        return Found {
            flaky: true,
            ..found
        };
    };
    if !shrinking {
        return written_steps(found, replayed);
    }
    let mut ran = 0;
    let mut warn = again;
    // What each candidate drew, passing or failing, as the shrinker lowers a filter's choice by
    // what a pass drew too (decision 183).
    let mut test = Replaying(async |replay: &dyn Fn() -> Source| {
        let (tried, drawn) = candidate_run(domain, check, replay()).await;
        ran += 1;
        // `nondeterministic`: every 10th candidate, up to 10, run again (decision 160).
        if let Some(warned) = warn.filter(|_| ran % AGAIN == 0 && ran <= AGAIN * AGAIN) {
            let (again, _) = candidate_run(domain, check, replay()).await;
            let first = tried.as_ref();
            let then = again.as_ref();
            let same = |one: &Failure, other: &Failure| Bug::of(one).same(&Bug::of(other));
            if let Some(what) = health::differs(first, then, same) {
                warn = None;
                warned(&format!(
                    "a candidate while shrinking {what} when run again from the same choices"
                ));
            }
        }
        let failed = tried.is_some_and(|failure| Bug::of(&failure).same(&bug));
        Ran {
            drawn: Some(drawn),
            failed,
        }
    });
    let result = shrunk_related(start, &mut test).await;
    let smallest = result.choices.kept();
    // Writing, as this is the run a stateful test's failure shows its steps from.
    let again = trial(domain, check, smallest.choices());
    match within(&mut Writing::new(), again).await {
        Some((failure, _)) if Bug::of(&failure).same(&bug) => Found {
            choices: smallest,
            failure,
            shrink_steps: u64::from(result.steps),
            shrunk: true,
            ..found
        },
        _ => found,
    }
}

/// How many times the budget a recursive value's shrink takes, as [`reshaped`] needs more.
const BRANCHING: u32 = 2;

/// The smallest failing choices from `start` within the budget: shrunk, then, while bringing the
/// property's draws together (decision 193), changing two places at once (decision 202), or
/// changing a recursive value's shape (decision 207) makes them smaller still, shrunk again from
/// there.
pub(crate) async fn shrunk_related(start: Typed, test: &mut impl crate::shrink::Test) -> Shrunk {
    let most = match Branches::of(&start) {
        Some(_) => BUDGET * BRANCHING,
        None => BUDGET,
    };
    let mut result = shrink_relating(start, test, most).await;
    loop {
        let steps = result.steps;
        let next = related(result.choices, test, left(most, result.runs)).await;
        result = next.after(result.runs, steps);
        if result.steps == steps {
            let next = together(result.choices, test, left(most, result.runs)).await;
            result = next.after(result.runs, steps);
        }
        if result.steps == steps {
            let next = reshaped(result.choices, test, left(most, result.runs)).await;
            result = next.after(result.runs, steps);
        }
        // Once the budget is spent, none tries anything, so none takes a step.
        if result.steps == steps {
            return result;
        }
        let next = shrink_relating(result.choices, test, left(most, result.runs)).await;
        result = next.after(result.runs, result.steps);
    }
}

/// The runs left of `most` once `runs` have been made.
fn left(most: u32, runs: u32) -> u32 {
    most.saturating_sub(runs)
}

/// One try of `check` on what `candidate` draws, keeping each draw's span: how it failed and what
/// it drew, if it failed.
async fn trial<T>(
    domain: &impl Domain<T>,
    check: &mut impl Checker<T>,
    candidate: &[Choice],
) -> Option<(Failure, Typed)> {
    let (failure, drawn) = candidate_run(domain, check, Source::spanned(candidate)).await;
    Some((failure?, drawn))
}

/// One try of `check` on what `source` draws, a candidate's replay: how it failed, if it
/// did, and what it drew, passing, failing or rejected, a filter that gave up with its span open
/// to the end.
async fn candidate_run<T>(
    domain: &impl Domain<T>,
    check: &mut impl Checker<T>,
    mut source: Source,
) -> (Option<Failure>, Typed) {
    match tried(&mut source, domain, check).await {
        Outcome::Failed(failure) => (Some(failure), source.drawn()),
        _ => (None, source.drawn()),
    }
}

/// `found`, a stateful test's taking the steps from `replayed`, the same run written for its pin
/// line, when it failed the same way; anything else's as it was found, its message the try's own.
fn written_steps(found: Found, replayed: Failure) -> Found {
    let stateful = found.failure.steps.is_some();
    if stateful && Bug::of(&replayed).same(&Bug::of(&found.failure)) {
        Found {
            failure: replayed,
            ..found
        }
    } else {
        found
    }
}

#[cfg(test)]
mod tests;
