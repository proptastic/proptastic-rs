//! A failure the run found, replayed once and shrunk as far as it goes ([`crate::shrink`]), before
//! the run saves it and reports it.

use proptastic_files::choices::Choice;

use crate::attempt::{CheckResult, Failure, Outcome};
use crate::bug::Bug;
use crate::found::Found;
use crate::run::tried;
use crate::shrink::{BUDGET, shrink};
use crate::source_form::written::writing;
use crate::{Domain, Source};

/// `found`, replayed once, then, when `shrinking`, shrunk to the smallest input that fails the same
/// way: its choices, its failure and the steps shrinking took. An input that passes when it runs
/// again is flaky and isn't shrunk, as shrinking would chase noise (decision 18); a shrunk input
/// that doesn't fail the same way when it runs again is dropped for the one found.
pub(crate) fn shrunk<T, R: CheckResult>(
    found: Found,
    shrinking: bool,
    domain: &impl Domain<T>,
    check: &mut impl FnMut(T) -> R,
) -> Found {
    let bug = Bug::of(&found.failure);
    let mut trial = |candidate: &[Choice]| {
        let mut source = Source::spanned(candidate);
        match tried(&mut source, domain, check) {
            Outcome::Failed(failure) => Some((failure, source.drawn())),
            _ => None,
        }
    };
    // Replayed keeping each draw's span, which a random try doesn't, for the shrinker: the same
    // choices however it failed this time, which the shrinker's test judges. Writing, as a
    // stateful test's failure shows the steps it took from it when it isn't shrunk.
    let Some((replayed, start)) = writing(|| trial(found.choices.choices())) else {
        return Found {
            flaky: true,
            ..found
        };
    };
    if !shrinking {
        return written_steps(found, replayed);
    }
    let mut test = |candidate: &[Choice]| {
        let (failed, drawn) = trial(candidate)?;
        Bug::of(&failed).same(&bug).then_some(drawn)
    };
    let result = shrink(start, &mut test, BUDGET);
    let smallest = result.choices.kept();
    // Writing, as this is the run a stateful test's failure shows its steps from.
    match writing(|| trial(smallest.choices())) {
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
