//! [`Found`], a failure the run found, replayed once and shrunk as far as it goes: what the run
//! saves, writes to the event, and makes its report from.

use proptastic_files::choices::{Choice, Choices};

use crate::attempt::{CheckResult, Failure, Outcome, caught};
use crate::bug::Bug;
use crate::run::tried;
use crate::shrink::{BUDGET, shrink};
use crate::typed::Typed;
use crate::{Domain, Source};

/// A failing input, as small as shrinking made it.
#[derive(Debug)]
pub(crate) struct Found<T> {
    /// The input, drawn again from its choices, as the check may have changed the values it was
    /// handed; none if drawing it again panicked.
    #[cfg_attr(not(test), expect(dead_code, reason = "the report shows it, from RL7"))]
    pub value: Option<T>,
    /// Its choices, saved to replay first next time.
    pub choices: Choices,
    /// How it failed.
    pub failure: Failure,
    /// How the input failed as it was found, before shrinking.
    #[cfg_attr(not(test), expect(dead_code, reason = "the report says it, from RL7"))]
    pub original: Failure,
    /// How many times shrinking kept a smaller input.
    pub steps: u32,
    /// Whether shrinking ran and kept the same failure: the report's `shrunk counterexample`.
    pub shrunk: bool,
    /// Whether the input passed when it ran again (decision 18).
    pub flaky: bool,
}

/// The input `choices` drew, which failed with `failure`, replayed once, then, when `shrinking`,
/// shrunk to the smallest input that fails the same way. An input that passes when it runs again
/// is flaky and isn't shrunk, as shrinking would chase noise (decision 18); a shrunk input that
/// doesn't fail the same way when it runs again is dropped for the one found.
pub(crate) fn shrunk<T, R: CheckResult>(
    failure: Failure,
    choices: &Choices,
    shrinking: bool,
    domain: &impl Domain<T>,
    check: &mut impl FnMut(T) -> R,
) -> Found<T> {
    let bug = Bug::of(&failure);
    let mut trial = |candidate: &[Choice]| {
        let mut source = Source::spanned(candidate);
        let outcome = tried(&mut source, domain, check);
        match outcome {
            Outcome::Failed(failure) => Some((failure, source.drawn())),
            _ => None,
        }
    };
    let Some((again, drawn)) = trial(choices.choices()) else {
        return unshrunk(failure, choices, domain, true);
    };
    if !shrinking {
        return unshrunk(failure, choices, domain, false);
    }
    // Replayed keeping each draw's span, which a random try doesn't, for the shrinker.
    let start = if Bug::of(&again).same(&bug) {
        drawn
    } else {
        Typed::bare(choices.choices().to_vec())
    };
    let mut test = |candidate: &[Choice]| {
        let (failed, drawn) = trial(candidate)?;
        Bug::of(&failed).same(&bug).then_some(drawn)
    };
    let result = shrink(start, &mut test, BUDGET);
    let smallest = result.choices.kept();
    match trial(smallest.choices()) {
        Some((last, _)) if Bug::of(&last).same(&bug) => Found {
            value: redrawn(domain, &smallest),
            choices: smallest,
            failure: last,
            original: failure,
            steps: result.steps,
            shrunk: true,
            flaky: false,
        },
        _ => unshrunk(failure, choices, domain, false),
    }
}

/// The input `choices` drew, as it was found: not shrunk, and `flaky` if it passed when it ran
/// again.
fn unshrunk<T>(
    failure: Failure,
    choices: &Choices,
    domain: &impl Domain<T>,
    flaky: bool,
) -> Found<T> {
    Found {
        value: redrawn(domain, choices),
        choices: choices.clone(),
        original: failure.clone(),
        failure,
        steps: 0,
        shrunk: false,
        flaky,
    }
}

/// What `choices` draw from `domain` again, if drawing doesn't panic.
fn redrawn<T>(domain: &impl Domain<T>, choices: &Choices) -> Option<T> {
    caught(|| Source::replay(choices).draw(domain)).ok()
}

#[cfg(test)]
mod tests;
