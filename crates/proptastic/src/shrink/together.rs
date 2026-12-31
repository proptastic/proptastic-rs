//! Two places changed in one step, tried once no pass and no relation between draws makes
//! progress (decision 202): an element deleted and the numbers past it lowered, as an index into
//! a list is one less once an element before it goes; an amount moved from a number to the next,
//! as where only their sum matters; a date-time moved to the last time of the next day nearer the
//! anchor (decision 227); and two neighbouring runs of choices swapped, as a tree's branches are.
//! Changing either place alone passes, so every other pass stops short of these.
//! Last, a number lowered while a later choice, under any bound, is raised (decision 203), as where
//! a tree's key can go to its simplest only if another takes its place; and a run of choices deleted
//! while one after it moves by one (decision 204), as a term's variable counts one binder fewer once
//! the binder goes.

use proptastic_files::choices::Choice;

use super::{LONGEST, Shrinker, Shrunk, Test, without};
use crate::spans::Label;
use crate::typed::Typed;

/// The most runs these moves take before they give up, and the most candidates one of them looks
/// at, as a long input has very many pairs.
const MOST_RUNS: u16 = 400;

/// The most runs moving amounts takes in a turn before shrinking is stuck: enough for a pair of
/// 64-bit numbers, and little of the budget where a long list has many pairs and none helps.
const MOST_MOVING: u32 = 100;

/// How far below a day's place the next day nearer the anchor is: two while places step between the
/// days either side of it, one past the end of the shorter side.
const NEARER: &[u64] = &[2, 1];

/// The last time on any day, past any time's bound, as the best's day may be a bound's own: a draw
/// holds it to the day's.
const LAST: Choice = Choice {
    value: u64::MAX,
    bound: u64::MAX,
};

/// The first simpler failure from `start`, which fails, that changing two places at once gives,
/// or `start`, within `budget` runs of `test`.
pub(crate) async fn together(start: Typed, test: &mut impl Test, budget: u32) -> Shrunk {
    let mut shrinker = Shrinker::new(start, test, budget.min(MOST_RUNS.into()));
    let progress = shrinker.delete_and_lower().await
        || shrinker.move_to_next().await
        || shrinker.end_days_nearer().await
        || shrinker.swap_neighbours().await
        || shrinker.lower_and_raise().await;
    if !progress {
        shrinker.delete_and_move().await;
    }
    shrinker.shrunk()
}

impl<T: Test> Shrinker<'_, T> {
    /// An amount moved from a number to the next, again and again while it makes progress, for at
    /// most [`MOST_MOVING`] runs: a turn before shrinking is stuck (decision 212).
    pub(super) async fn move_amounts(&mut self) {
        let budget = self.budget;
        self.budget = budget.min(self.runs + MOST_MOVING);
        while self.move_to_next().await {}
        self.budget = budget;
    }

    /// The first of `candidates` that fails and is simpler: whether one was.
    async fn first(&mut self, candidates: impl Iterator<Item = Vec<Choice>>) -> bool {
        for candidate in candidates.take(MOST_RUNS.into()) {
            if self.try_it(candidate).await {
                return true;
            }
        }
        false
    }

    /// Each element deleted, with the numbers left lowered.
    async fn delete_and_lower(&mut self) -> bool {
        let best = self.current.clone();
        let spans = &best.spans;
        let elements = (0..spans.len()).filter(|&span| spans.label(span) == Label::Element);
        let left =
            elements.map(|span| without(&best.choices, spans.from(span), spans.length(span)));
        self.first(left.flat_map(lowered_by_one)).await
    }

    /// An amount taken off each number and added to the next, where they mean alike, as
    /// under one bound, or two ranges of a type with one most, from 0 up: by twos, which keep a number's sign, then by ones.
    async fn move_to_next(&mut self) -> bool {
        let numbers: Vec<usize> = (0..self.len()).filter(|&at| self.bound(at) > 1).collect();
        for pair in numbers.windows(2) {
            let (first, next) = (pair[0], pair[1]);
            if !self.current.share_amounts(first, next) {
                continue;
            }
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

    /// Each date-time in turn moved to the next day nearer the anchor, at that day's last time: where
    /// that day fails only from some time on, its midnight passes, so neither the day nor the time
    /// goes lower alone (decision 227).
    async fn end_days_nearer(&mut self) -> bool {
        let mut progress = false;
        let mut nth = 0;
        while let Some(&day) = self.current.days.get(nth) {
            progress |= self.end_a_day_nearer(day).await;
            nth += 1;
        }
        progress
    }

    /// The day whose place is at `day` moved nearer the anchor, and the time on it to the last.
    async fn end_a_day_nearer(&mut self, day: usize) -> bool {
        let best = self.current.choices.clone();
        let places = NEARER
            .iter()
            .filter_map(|&by| best[day].value.checked_sub(by));
        let ended = places.map(|place| {
            let mut ended = best.clone();
            ended[day].value = place;
            ended[day + 1] = LAST;
            ended
        });
        self.first(ended).await
    }

    /// Each two neighbouring runs of choices swapped, where they start under one bound, as two
    /// draws of one kind do, and that puts the smaller first. A date's day and its zone don't
    /// mean alike.
    async fn swap_neighbours(&mut self) -> bool {
        let now = self.current.choices.clone();
        let alike = neighbours(now.len()).filter(|at| now[at.0].bound == now[at.1].bound);
        let swapped = alike.filter_map(|(from, middle, to)| {
            let mut swapped = now[from..to].to_vec();
            swapped.rotate_left(middle - from);
            lower(&swapped, &now[from..to]).then(|| [&now[..from], &swapped, &now[to..]].concat())
        });
        self.first(swapped).await
    }

    /// Each number that isn't 0 lowered, with each choice after it raised, within its bound.
    async fn lower_and_raise(&mut self) -> bool {
        let now = self.current.choices.clone();
        let traded = TRADES
            .iter()
            .flat_map(|trade| (0..now.len()).flat_map(|at| trade.each(&now, at)));
        self.first(traded).await
    }

    /// Each run of up to [`LONGEST`] choices deleted, the longest first, with one choice after it
    /// one lower; then each with one after it one higher.
    async fn delete_and_move(&mut self) {
        let now = self.current.choices.clone();
        let lower = |one: Choice| {
            let value = one.value.checked_sub(1)?;
            Some(Choice { value, ..one })
        };
        // Past its bound too, which what was deleted may have held down: a draw holds it to its own.
        let higher = |one: Choice| {
            let value = one.value.checked_add(1)?;
            let bound = one.bound.max(value);
            Some(Choice { value, bound })
        };
        if !self.first(deleted_and(&now, lower)).await {
            self.first(deleted_and(&now, higher)).await;
        }
    }
}

/// `choices` less each run of up to [`LONGEST`], the longest first, with each choice after it in
/// turn as `moved` makes it, where it does.
fn deleted_and(
    choices: &[Choice],
    moved: impl Fn(Choice) -> Option<Choice>,
) -> impl Iterator<Item = Vec<Choice>> {
    let count = choices.len();
    let runs = (1..=LONGEST.min(count))
        .rev()
        .flat_map(move |length| (0..=count - length).map(move |from| (from, length)));
    runs.flat_map(move |(from, length)| (from + length..count).map(move |at| (from, length, at)))
        .filter_map(move |(from, length, at)| {
            let mut left = without(choices, from, length);
            left[at - length] = moved(choices[at])?;
            (!finds_an_edge(&left, choices)).then_some(left)
        })
}

/// Whether the first choice `left` changes of `choices` was `0/0`, which nothing but an edge
/// changes: a draw that found none. An edge takes fewer choices, but reads no simpler.
fn finds_an_edge(left: &[Choice], choices: &[Choice]) -> bool {
    let same = left
        .iter()
        .zip(choices)
        .take_while(|(new, old)| new.value == old.value);
    // `left` is the shorter, so they differ within `choices`.
    choices[same.count()].bound == 0
}

/// How far a number is lowered, and a later choice raised, in one step.
struct Trade {
    to_zero: bool,
    up: u64,
}

const TRADES: &[Trade] = &[
    Trade {
        to_zero: true,
        up: 1,
    },
    Trade {
        to_zero: false,
        up: 1,
    },
    Trade {
        to_zero: false,
        up: 2,
    },
];

impl Trade {
    /// `now` with the number at `at` lowered, and one choice after it raised within its bound:
    /// none for a flag, for 0, or for 1 by one, which is to 0.
    fn each(&self, now: &[Choice], at: usize) -> impl Iterator<Item = Vec<Choice>> {
        let lowered = match now[at].value {
            _ if now[at].bound <= 1 => None,
            0 => None,
            _ if self.to_zero => Some(0),
            1 => None,
            value => Some(value - 1),
        };
        let up = self.up;
        let later = move |to| {
            let fits = move |&later: &usize| now[later].bound - now[later].value >= up;
            (at + 1..now.len()).filter(fits).map(move |later| {
                let mut traded = now.to_vec();
                traded[at].value = to;
                traded[later].value += up;
                traded
            })
        };
        lowered.into_iter().flat_map(later)
    }
}

/// Every number in `left` lowered by one, then one of them; nothing where there's none, as a pass
/// has tried a deletion alone.
fn lowered_by_one(left: Vec<Choice>) -> impl Iterator<Item = Vec<Choice>> {
    let numbers: Vec<usize> = (0..left.len())
        .filter(|&at| left[at].bound > 1 && left[at].value > 0)
        .collect();
    let all = (!numbers.is_empty()).then(|| lowered(&left, &numbers));
    all.into_iter()
        .chain(numbers.into_iter().map(move |at| lowered(&left, &[at])))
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
