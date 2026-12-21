//! The property's draws brought together once shrinking is stuck (decision 193): where two of its
//! draws are drawn alike, the same choices under the same bounds, the later of the two made equal
//! to the lower, or one or two choices above it, and both lowered together, the same amount off
//! each, where that still fails. A failure that needs `b = a + 1` stops, lowering one at a time,
//! wherever the search found it, `a = 37, b = 38`; lowered together it goes on to `a = 0, b = 1`.
//! Each candidate is simpler than the best so far, as every candidate kept is, so a relation is
//! preferred only among inputs no larger than the one shrinking found.

use std::cmp::Ordering;
use std::collections::HashSet;

use proptastic_files::choices::Choice;

use super::{Shrinker, Shrunk, Test};
use crate::spans::Label;
use crate::typed::{Typed, shortlex};

/// How far above the lower of two draws the higher is set, after equal to it: a number one more
/// is a choice or two above, as a number's choices step between its signs.
const ABOVE: [u64; 2] = [1, 2];

/// The best from `start`, which fails, with the property's draws brought together, within
/// `budget` runs of `test`: what [`crate::shrinking`] runs once a shrink is stuck.
pub(crate) async fn related(start: Typed, test: &mut impl Test, budget: u32) -> Shrunk {
    let mut shrinker = Shrinker {
        test,
        budget,
        current: start,
        tried: HashSet::new(),
        nested: true,
        runs: 0,
        steps: 0,
    };
    while !shrinker.spent() && shrinker.relate_draws().await {}
    Shrunk {
        choices: shrinker.current,
        steps: shrinker.steps,
        runs: shrinker.runs,
    }
}

impl<T: Test> Shrinker<'_, T> {
    /// Brings each two of the property's draws together, as [`related`] says.
    async fn relate_draws(&mut self) -> bool {
        let mut progress = false;
        let count = self.draws().len();
        let pairs = (1..count).flat_map(|later| (0..later).map(move |earlier| (earlier, later)));
        for (earlier, later) in pairs {
            if self.spent() {
                return progress;
            }
            progress |= self.relate(earlier, later).await;
        }
        progress
    }

    /// Where each of the property's draws is in the best so far: the fields of the record it draws
    /// at its top, each from its first choice to the place past its last.
    fn draws(&self) -> Vec<(usize, usize)> {
        let spans = &self.current.spans;
        if spans.len() == 0 || spans.label(0) != Label::Draw {
            return Vec::new();
        }
        let Some(&record) = spans.inside(Some(0), &[Label::Record]).first() else {
            return Vec::new();
        };
        spans
            .inside(Some(record), &[Label::Field])
            .into_iter()
            .map(|field| (spans.from(field), spans.to(field)))
            .collect()
    }

    /// The draws at `earlier` and `later`, if they're drawn alike but not the same, the higher
    /// made equal to the lower, then one or two above it, else both lowered together.
    async fn relate(&mut self, earlier: usize, later: usize) -> bool {
        let draws = self.draws();
        let (Some(&one), Some(&two)) = (draws.get(earlier), draws.get(later)) else {
            return false;
        };
        let (first, second) = (self.segment(one), self.segment(two));
        let bounds = |choices: &[Choice]| {
            choices
                .iter()
                .map(|choice| choice.bound)
                .collect::<Vec<_>>()
        };
        if first == second || first.is_empty() || bounds(&first) != bounds(&second) {
            return false;
        }
        let ((low, low_at), high) = match shortlex(&first, &second) {
            Ordering::Less => ((first, one), two),
            _ => ((second, two), one),
        };
        for above in [0].into_iter().chain(ABOVE) {
            let Some(raised) = raised(&low, above) else {
                continue;
            };
            let lower = shortlex(&raised, &self.segment(high)) == Ordering::Less;
            if lower && self.try_segments(&[(high, raised)]).await {
                return true;
            }
        }
        // A lower already at its simplest was raised from above, so the higher is zeroed:
        // `b = a - 1` from `a = 1, b = 0` reaches `a = 0, b = -1`.
        let (zeroed, raised) = if low.iter().all(|choice| choice.value == 0) {
            (high, low_at)
        } else {
            (low_at, high)
        };
        self.lower_both(one.1 - 1, two.1 - 1).await || self.zeroed_and_raised(zeroed, raised).await
    }

    /// One of two draws at `low`, its choices all 0, and the other at `high` equal to it, then
    /// one or two choices above it: where lowering both together can't reach the least pair, as a
    /// number's choices step between its signs, `a = 1, b = 2` to `a = 0, b = 1`.
    async fn zeroed_and_raised(&mut self, low: (usize, usize), high: (usize, usize)) -> bool {
        let zeroed: Vec<Choice> = self
            .segment(low)
            .iter()
            .map(|choice| Choice {
                value: 0,
                ..*choice
            })
            .collect();
        for above in [0].into_iter().chain(ABOVE) {
            let Some(raised) = raised(&zeroed, above) else {
                continue;
            };
            if self
                .try_segments(&[(low, zeroed.clone()), (high, raised)])
                .await
            {
                return true;
            }
        }
        false
    }

    /// The best's choices from `from` up to `to`.
    fn segment(&self, (from, to): (usize, usize)) -> Vec<Choice> {
        self.current.choices[from..to].to_vec()
    }

    /// The best with each run of choices from `from` up to `to` replaced by its segment, as long.
    async fn try_segments(&mut self, segments: &[((usize, usize), Vec<Choice>)]) -> bool {
        let mut candidate = self.current.choices.clone();
        for ((from, to), segment) in segments {
            candidate.splice(*from..*to, segment.iter().copied());
        }
        self.try_it(candidate).await
    }

    /// The choices at `first` and `second` lowered by the same amount, as far as still fails: by
    /// twos first, which keep a number's sign where its choices step between signs, then by ones.
    async fn lower_both(&mut self, first: usize, second: usize) -> bool {
        let (one, two) = (self.value(first), self.value(second));
        let least = one.min(two);
        for step in [2, 1] {
            let most = least / step;
            if most == 0 {
                continue;
            }
            // `kept` of the most steps kept back: 0 lowers both by every step, `most` by none.
            let lowered = async |shrinker: &mut Self, kept: u64| {
                let by = (most - kept) * step;
                shrinker
                    .try_values(&[(first, one - by), (second, two - by)])
                    .await
            };
            if lowered(self, 0).await || self.halve(most, lowered).await {
                return true;
            }
        }
        false
    }
}

/// `low` with its last choice `above` higher, if that's within its bound.
fn raised(low: &[Choice], above: u64) -> Option<Vec<Choice>> {
    let mut raised = low.to_vec();
    let last = raised.last_mut()?;
    last.value = last
        .value
        .checked_add(above)
        .filter(|&value| value <= last.bound)?;
    Some(raised)
}

#[cfg(test)]
mod tests;
