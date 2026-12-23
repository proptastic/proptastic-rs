//! Two places changed in one step, tried once no pass and no relation between draws makes
//! progress (decision 202): an element deleted and the numbers past it lowered, as an index into
//! a list is one less once an element before it goes; an amount moved from a number to the next,
//! as where only their sum matters; and two neighbouring runs of choices swapped, as a tree's
//! branches are. Changing either place alone passes, so every other pass stops short of these.

use std::iter::once;

use proptastic_files::choices::Choice;

use super::{LONGEST, Shrinker, Shrunk, Test, without};
use crate::spans::Label;
use crate::typed::Typed;

/// The most runs these moves take before they give up, as a long input has very many pairs.
const MOST_RUNS: u32 = 400;

/// The first simpler failure from `start`, which fails, that changing two places at once gives,
/// or `start`, within `budget` runs of `test`.
pub(crate) async fn together(start: Typed, test: &mut impl Test, budget: u32) -> Shrunk {
    let mut shrinker = Shrinker::new(start, test, budget.min(MOST_RUNS));
    let _ = shrinker.delete_and_lower().await
        || shrinker.move_to_next().await
        || shrinker.swap_neighbours().await;
    shrinker.shrunk()
}

impl<T: Test> Shrinker<'_, T> {
    /// Each element deleted, with the numbers left lowered.
    async fn delete_and_lower(&mut self) -> bool {
        for span in 0..self.current.spans.len() {
            if self.current.spans.label(span) == Label::Element && self.delete_lowering(span).await
            {
                return true;
            }
        }
        false
    }

    /// The element `span` deleted, with every number left lowered by one, then with one of them.
    async fn delete_lowering(&mut self, span: usize) -> bool {
        if self.spent() {
            return false;
        }
        let spans = &self.current.spans;
        let left = without(&self.current.choices, spans.from(span), spans.length(span));
        let numbers: Vec<usize> = (0..left.len())
            .filter(|&at| left[at].bound > 1 && left[at].value > 0)
            .collect();
        // With none to lower, it's a deletion alone, which a pass has tried.
        if numbers.is_empty() {
            return false;
        }
        for places in once(&numbers[..]).chain(numbers.chunks(1)) {
            if self.try_it(lowered(&left, places)).await {
                return true;
            }
        }
        false
    }

    /// An amount taken off each number and added to the next, by twos, which keep a
    /// number's sign, then by ones.
    async fn move_to_next(&mut self) -> bool {
        let numbers: Vec<usize> = (0..self.len()).filter(|&at| self.bound(at) > 1).collect();
        for pair in numbers.windows(2) {
            let (first, next) = (pair[0], pair[1]);
            if self.move_between(first, next, 2).await || self.move_between(first, next, 1).await {
                return true;
            }
        }
        false
    }

    /// As many times `step` taken off the choice at `first` and added to the one at `next` as
    /// still fails; `next` stops at its bound, which an amount past it reaches.
    async fn move_between(&mut self, first: usize, next: usize, step: u64) -> bool {
        let (one, two, bound) = (self.value(first), self.value(next), self.bound(next));
        let most = one / step;
        if most == 0 {
            return false;
        }
        // `kept` of the most steps kept back: 0 moves every step, `most` none.
        let moved = async |shrinker: &mut Self, kept: u64| {
            let by = (most - kept) * step;
            let raised = two.saturating_add(by).min(bound);
            shrinker
                .try_values(&[(first, one - by), (next, raised)])
                .await
        };
        moved(self, 0).await || self.halve(most, moved).await
    }

    /// Each two runs of choices, one right after the other, swapped where that puts the smaller
    /// first.
    async fn swap_neighbours(&mut self) -> bool {
        for (from, middle, to) in neighbours(self.len()) {
            if self.spent() {
                return false;
            }
            let now = &self.current.choices;
            let mut swapped = now[from..to].to_vec();
            swapped.rotate_left(middle - from);
            if !lower(&swapped, &now[from..to]) {
                continue;
            }
            let candidate = [&now[..from], &swapped, &now[to..]].concat();
            if self.try_it(candidate).await {
                return true;
            }
        }
        false
    }
}

/// Where each two neighbouring runs of up to [`LONGEST`] of `count` choices are: where the first
/// starts, where the second does, and the place past its last.
fn neighbours(count: usize) -> impl Iterator<Item = (usize, usize, usize)> {
    (0..count).flat_map(move |from| {
        let middles = from + 1..count.min(from + LONGEST + 1);
        middles.flat_map(move |middle| {
            (middle + 1..=count.min(middle + LONGEST)).map(move |to| (from, middle, to))
        })
    })
}

/// `choices` with each at `places` one lower.
fn lowered(choices: &[Choice], places: &[usize]) -> Vec<Choice> {
    let mut lowered = choices.to_vec();
    for &at in places {
        lowered[at].value -= 1;
    }
    lowered
}

/// Whether `one`'s values, as many as `other`'s, come first.
fn lower(one: &[Choice], other: &[Choice]) -> bool {
    let first = one.iter().zip(other).find(|(a, b)| a.value != b.value);
    first.is_some_and(|(a, b)| a.value < b.value)
}

#[cfg(test)]
mod tests;
