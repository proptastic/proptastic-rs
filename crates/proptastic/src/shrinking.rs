//! A failure the run found, replayed once and shrunk as far as it goes ([`crate::shrink`]), before
//! the run saves it and reports it.

use proptastic_files::choices::Choice;

use crate::attempt::{Failure, Outcome};
use crate::bug::Bug;
use crate::checker::{Checker, within};
use crate::found::Found;
use crate::health::{self, AGAIN};
use crate::run::tried;
use crate::shrink::{BUDGET, shrink};
use crate::source_form::written::Writing;
use crate::typed::Typed;
use crate::{Domain, Source};

/// `found`, replayed once, then, when `shrinking`, shrunk to the smallest input that fails the same
/// way: its choices, its failure and the steps shrinking took. An input that passes when it runs
/// again is flaky and isn't shrunk, as shrinking would chase noise (decision 18); a shrunk input
/// that doesn't fail the same way when it runs again is dropped for the one found. Where `again`
/// says, every 10th candidate, up to 10, is run twice, and the first that does something else
/// the second time is warned of, `nondeterministic` (decision 160).
pub(crate) async fn shrunk<T>(
    found: Found,
    (shrinking, again): (bool, bool),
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
    let mut warned = !again;
    let mut test = async |candidate: &[Choice]| {
        let tried = trial(domain, check, candidate).await;
        let outcome = said(tried.as_ref().map(|(failed, _)| failed), &bug);
        ran += 1;
        // `nondeterministic`: every 10th candidate, up to 10, run again (decision 160).
        if !warned && ran % AGAIN == 0 && ran <= AGAIN * AGAIN {
            let again = trial(domain, check, candidate).await;
            let then = said(again.as_ref().map(|(failed, _)| failed), &bug);
            if then != outcome {
                warned = true;
                let what = format!("shrink candidate {ran}");
                eprintln!("{}", health::nondeterministic(&what, outcome, then));
            }
        }
        let (failed, drawn) = tried?;
        Bug::of(&failed).same(&bug).then_some(drawn)
    };
    let result = shrink(start, &mut test, BUDGET).await;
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

/// What a candidate did, as a warning says it: passed, failed as `bug` did, or failed another way.
fn said(failed: Option<&Failure>, bug: &Bug) -> &'static str {
    match failed {
        None => "passed",
        Some(failed) if Bug::of(failed).same(bug) => "failed",
        Some(_) => "failed another way",
    }
}

/// One try of `check` on what `candidate` draws, keeping each draw's span: how it failed and what
/// it drew, if it failed.
async fn trial<T>(
    domain: &impl Domain<T>,
    check: &mut impl Checker<T>,
    candidate: &[Choice],
) -> Option<(Failure, Typed)> {
    let mut source = Source::spanned(candidate);
    match tried(&mut source, domain, check).await {
        Outcome::Failed(failure) => Some((failure, source.drawn())),
        _ => None,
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
