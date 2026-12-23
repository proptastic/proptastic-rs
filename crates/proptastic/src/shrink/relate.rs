//! The property's draws brought together once shrinking is stuck (decision 193): where two of its
//! draws are drawn alike, the same choices under the same bounds, the later of the two made equal
//! to the lower, or one or two choices above it, and both lowered together, the same amount off
//! each, where that still fails. A failure that needs `b = a + 1` stops, lowering one at a time,
//! wherever the search found it, `a = 37, b = 38`; lowered together it goes on to `a = 0, b = 1`.
//! Each candidate is simpler than the best so far, as every candidate kept is, so a relation is
//! preferred only among inputs no larger than the one shrinking found.

use std::cmp::Ordering;

use proptastic_files::choices::Choice;

use super::{Shrinker, Shrunk, Test};
use crate::spans::Label;
use crate::typed::{Typed, shortlex};

/// How far above the lower of two draws the higher is set: equal to it, then one or two choices
/// above, as a number's choices step between its signs, so one more is a choice or two above.
// Slices of consts, and the code below that isn't generic, keep std's code for std's types out of
// the generic shrinker, which is compiled into the crate under test and counted there as the
// person's branches (decision 165).
const RAISES: &[u64] = &[0, 1, 2];

/// The steps two draws are lowered by together: twos, which keep a number's sign, then ones.
const STEPS: &[u64] = &[2, 1];

/// The best from `start`, which fails, with the property's draws brought together, within
/// `budget` runs of `test`: what [`crate::shrinking`] runs once a shrink is stuck.
pub(crate) async fn related(start: Typed, test: &mut impl Test, budget: u32) -> Shrunk {
    let mut shrinker = Shrinker::new(start, test, budget);
    while !shrinker.spent() && shrinker.relate_draws().await {}
    shrinker.shrunk()
}

impl<T: Test> Shrinker<'_, T> {
    /// Brings each two of the property's draws together, as [`related`] says.
    pub(super) async fn relate_draws(&mut self) -> bool {
        let mut progress = false;
        let count = draw_count(&self.current);
        let pairs = (1..count).flat_map(|later| (0..later).map(move |earlier| (earlier, later)));
        // Once the budget is spent, every try declines without a run.
        for (earlier, later) in pairs {
            progress |= self.relate(earlier, later).await;
        }
        progress
    }

    /// The draws at `earlier` and `later`, if they're drawn alike but not the same, the higher
    /// made equal to the lower, then one or two above it, else both lowered together.
    async fn relate(&mut self, earlier: usize, later: usize) -> bool {
        let Some(alike) = Alike::of(&self.current, earlier, later) else {
            return false;
        };
        for &above in RAISES {
            let Some(raised) = alike.raised_below_high(&self.current, above) else {
                continue;
            };
            if self.try_segments(&[(alike.high, raised)]).await {
                return true;
            }
        }
        self.lower_both(alike.one.0 + alike.at, alike.two.0 + alike.at)
            .await
            || self.zeroed_and_raised(&alike).await
    }

    /// Each pair [`Alike::at_simplest`] gives, until one is kept.
    async fn zeroed_and_raised(&mut self, alike: &Alike) -> bool {
        for both in alike.at_simplest() {
            if self.try_segments(&both).await {
                return true;
            }
        }
        false
    }

    /// The best with each run of choices from `from` up to `to` replaced by its segment, as long.
    async fn try_segments(&mut self, segments: &[Segment]) -> bool {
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
        for &step in STEPS {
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

/// Where each of the property's draws is in `current`: the fields of the record it draws at its
/// top, each from its first choice to the place past its last.
fn draws(current: &Typed) -> Vec<(usize, usize)> {
    let spans = &current.spans;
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

/// How many draws `current` draws, as [`draws`] finds them.
fn draw_count(current: &Typed) -> usize {
    draws(current).len()
}

/// A draw's choices to write in, and where: from its first to the place past its last.
type Segment = ((usize, usize), Vec<Choice>);

/// Two draws drawn alike, the same number of choices under the same bounds, but not the same:
/// where each is, and which is the lower.
struct Alike {
    one: (usize, usize),
    two: (usize, usize),
    low: Vec<Choice>,
    low_at: (usize, usize),
    high: (usize, usize),
    /// Where in each draw the choices are worked: the last at which the two differ.
    at: usize,
}

impl Alike {
    /// The draws at `earlier` and `later` in `current`, if they're alike.
    fn of(current: &Typed, earlier: usize, later: usize) -> Option<Self> {
        let draws = draws(current);
        let (one, two) = (draws[earlier], draws[later]);
        let segment = |(from, to): (usize, usize)| current.choices[from..to].to_vec();
        let (first, second) = (segment(one), segment(two));
        let bounds = |choices: &[Choice]| {
            choices
                .iter()
                .map(|choice| choice.bound)
                .collect::<Vec<_>>()
        };
        if bounds(&first) != bounds(&second) {
            return None;
        }
        // The last choice where they differ; none where they're the same.
        let at = (0..first.len()).rfind(|&at| first[at] != second[at])?;
        let ((low, low_at), high) = match shortlex(&first, &second) {
            Ordering::Less => ((first, one), two),
            _ => ((second, two), one),
        };
        Some(Self {
            one,
            two,
            low,
            low_at,
            high,
            at,
        })
    }

    /// The lower draw, its choices all 0, else only the one where the two differ, as a list all 0
    /// is empty; and the higher equal to it, then one or two above it at that choice: where
    /// lowering both together can't reach the least pair, as a number's choices step between its
    /// signs, `a = 1, b = 2` to `a = 0, b = 1`.
    fn at_simplest(&self) -> Vec<[Segment; 2]> {
        let mut simplest = self.low.clone();
        for choice in &mut simplest {
            choice.value = 0;
        }
        let mut there = self.low.clone();
        there[self.at].value = 0;
        let mut pairs = Vec::new();
        for zeroed in [simplest, there] {
            for raised in RAISES.iter().filter_map(|&up| raised(&zeroed, self.at, up)) {
                pairs.push([(self.low_at, zeroed.clone()), (self.high, raised)]);
            }
        }
        pairs
    }

    /// The lower draw's choices, its last `above` higher, if that's within its bound and below
    /// where the higher is in `current`.
    fn raised_below_high(&self, current: &Typed, above: u64) -> Option<Vec<Choice>> {
        let raised = raised(&self.low, self.at, above)?;
        let (from, to) = self.high;
        (shortlex(&raised, &current.choices[from..to]) == Ordering::Less).then_some(raised)
    }
}

/// `low` with its choice at `at` `above` higher, if that's within its bound.
fn raised(low: &[Choice], at: usize, above: u64) -> Option<Vec<Choice>> {
    let mut raised = low.to_vec();
    let last = raised.get_mut(at)?;
    last.value = last
        .value
        .checked_add(above)
        .filter(|&value| value <= last.bound)?;
    Some(raised)
}

#[cfg(test)]
mod tests;
