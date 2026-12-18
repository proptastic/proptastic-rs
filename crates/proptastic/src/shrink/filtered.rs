//! Lowering a choice a filter drew (decision 183). A value the filter rejects reads to the other
//! passes as a pass, as the filter draws its next attempt from the choices after the candidate's
//! end, all 0: under a filter that keeps one value in ten, nearly every probe of a binary search
//! lands on a rejected value, and it stops at 150 where 110 fails. So each candidate here carries
//! the filter's attempt again after the lowered one, the choice one higher each time: where the
//! filter rejects the lowered value it reads the next one up, and one run finds the least value at
//! or above it the filter keeps.

use proptastic_files::choices::Choice;

use super::{Outcome, Ran, Shrinker, Test};
use crate::spans::{Label, Spans};
use crate::typed::Typed;

/// How many values above a lowered choice the attempts ahead try: a filter draws 100 times before
/// it gives up, so with the lowered one, all of them.
const AHEAD: u64 = 99;

/// What a filter draws each value in.
const ATTEMPTS: [Label; 1] = [Label::Attempt];

/// A candidate with the attempts ahead: the lowered attempt, from `from` up to `end`, then
/// `copies` more of it, the lowered choice at `at` one higher in each.
#[derive(Debug)]
pub(super) struct Ahead {
    pub choices: Vec<Choice>,
    pub at: usize,
    pub lowered: u64,
    pub from: usize,
    pub end: usize,
    pub copies: usize,
}

impl Ahead {
    /// Which attempt the filter kept, as `drawn` says: 0 for the lowered one, `n` for the `n`th
    /// ahead, none for none of them.
    pub(super) fn kept(&self, drawn: &Typed) -> Option<usize> {
        let spans = &drawn.spans;
        let attempt = spans.innermost(self.at, &ATTEMPTS)?;
        let last = last(spans, attempt);
        if last == attempt {
            return Some(0);
        }
        let place = spans.from(last).checked_sub(self.end)?;
        let length = self.end - self.from;
        (place % length == 0 && place / length < self.copies).then_some(place / length + 1)
    }

    /// Whether `drawn` drew past the `kept`th attempt, reading those after it as its own.
    pub(super) fn read_past(&self, drawn: &Typed, kept: usize) -> bool {
        drawn.choices.len() > self.end + kept * (self.end - self.from)
    }
}

/// The best's choices with the one at `at`, which a filter's attempt holds, lowered to `value`,
/// and that attempt drawn again after it, the choice one higher each time, up to 99 times and below
/// the best's: none where no value fits between, which is the lowered choice alone.
pub(super) fn ahead(best: &Typed, at: usize, value: u64) -> Ahead {
    let spans = &best.spans;
    // The pass lowers only a choice an attempt holds, and the choices up to it don't change while
    // it halves, so the attempt that held it still does.
    #[expect(
        clippy::expect_used,
        reason = "the pass lowers only a choice a filter's attempt holds"
    )]
    let attempt = spans
        .innermost(at, &ATTEMPTS)
        .expect("a filter's attempt holds the choice");
    let copies = copies(value, best.choices[at].value);
    let from = spans.from(attempt);
    let end = spans.to(attempt).min(best.choices.len());
    let mut lowered = best.choices[from..end].to_vec();
    let mut choices = best.choices[..from].to_vec();
    for copy in 0..=copies {
        lowered[at - from].value = value + copy as u64;
        choices.extend_from_slice(&lowered);
    }
    choices.extend_from_slice(&best.choices[end..]);
    Ahead {
        choices,
        at,
        lowered: value,
        from,
        end,
        copies,
    }
}

/// How many values above `value` and below `below` the attempts ahead try.
fn copies(value: u64, below: u64) -> usize {
    let between = below.saturating_sub(value).saturating_sub(1).min(AHEAD);
    usize::try_from(between).unwrap_or_default()
}

/// The last attempt the filter that drew `attempt` drew: the one it kept, if any.
fn last(spans: &Spans, attempt: usize) -> usize {
    (attempt + 1..spans.len())
        .rev()
        .find(|&span| {
            spans.parent(span) == spans.parent(attempt) && spans.label(span) == Label::Attempt
        })
        .unwrap_or(attempt)
}

impl<T: Test> Shrinker<'_, T> {
    /// Lowers each choice a filter drew by a binary search whose every candidate carries the
    /// attempts ahead.
    pub(super) async fn lower_filtered_each(&mut self) -> bool {
        let mut progress = false;
        let mut at = 0;
        while at < self.len() {
            let value = self.value(at);
            // A 0, or a spent budget, halves nothing.
            if self.current.spans.innermost(at, &ATTEMPTS).is_some() {
                let ahead = async |shrinker: &mut Self, mid| shrinker.try_ahead(at, mid).await;
                progress |= self.halve(value, ahead).await;
            }
            at += 1;
        }
        progress
    }

    /// The choice at `at`, which a filter's attempt holds, lowered to `value` with the attempts
    /// ahead. What the filter kept is then tried alone in the lowered value's place, unless the run
    /// passed with nothing drawn past the attempt that kept it, which the value alone would draw
    /// the same.
    async fn try_ahead(&mut self, at: usize, value: u64) -> bool {
        let mut ahead = ahead(&self.current, at, value);
        let choices = std::mem::take(&mut ahead.choices);
        let (drawn, failed) = match self.run_it(choices).await {
            Some(Outcome::Taken) => return true,
            Some(Outcome::Ran(Ran {
                drawn: Some(drawn),
                failed,
            })) => (drawn, failed),
            // Not run, or a pass by a test that doesn't say what it drew.
            _ => return false,
        };
        match ahead.kept(&drawn) {
            Some(kept) if failed || ahead.read_past(&drawn, kept) => {
                self.try_at(at, ahead.lowered + kept as u64).await
            }
            _ => false,
        }
    }
}
