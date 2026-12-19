//! Targeted tries, for [`target`] (decision 62): the first quarter of a run's tries are drawn at
//! random, and the best are kept with their choices. Every try after that takes the next step of a
//! label's [`Climb`], the labels in turn. So a run climbs toward the inputs that score highest,
//! where a failure that random tries rarely reach may be. The steps come from Java's own stream,
//! keyed on the run's seed, so the random tries draw what they would without a target, and a seed
//! climbs as it does in Java.

use std::cell::RefCell;
use std::collections::BTreeMap;

use proptastic_files::choices::Choices;

use crate::checker::Scope;
use crate::splittable::Splittable;

mod climb;

use climb::Climb;

/// Mixed into the run's seed for the targeted tries' own stream, so the random tries keep theirs.
const TARGETING: u64 = 0x7A26_E7ED_5EED;

/// The scores a try said, by label, each the most said for it, in the order first said.
pub(crate) type Scores = Vec<(String, f64)>;

thread_local! {
    /// The scores the try running on this thread said, if it's one the run counts.
    static SCORES: RefCell<Option<Scores>> = const { RefCell::new(None) };
}

/// A score [`target`] takes: a number, or a number and its label, `(basket.len(), "items")`, for
/// one of several scores a property climbs. A tuple, as Rust has no overloads.
pub trait Score {
    /// The score as a number, and its label, empty for a score without one.
    fn scored(self) -> (f64, String);
}

/// Each number type is a score, as near as an `f64` holds it.
macro_rules! scores {
    ($($number:ty),*) => {$(
        impl Score for $number {
            fn scored(self) -> (f64, String) {
                (self as f64, String::new())
            }
        }

        impl Score for ($number, &str) {
            fn scored(self) -> (f64, String) {
                (self.0 as f64, self.1.to_string())
            }
        }
    )*};
}

scores!(
    f64, f32, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
);

/// Scores this try, for the run to climb toward higher scores: `target(total)`, or
/// `target((basket.len(), "items"))` for one of several, each by its label. From a quarter of the
/// way in, each try starts from the best-scoring one so far, so a failure at the far end of
/// something you can measure, the costliest basket or the longest queue, can be found (decision
/// 62). A try's score for a label is the most it said; a pass's event records each label's best.
/// Outside a property's try it does nothing.
///
/// # Panics
///
/// When the score is NaN, which fails the try.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, lists, target};
///
/// for_all(lists(0..=1_000_u32))
///     .id("delivery_is_charged_on_a_small_basket")
///     .check(|basket| {
///         let total: u32 = basket.iter().sum();
///         target(total);
///         assert!(total < 1_000_000);
///     });
/// ```
///
/// A score is a number: NaN fails the try.
#[track_caller]
pub fn target(score: impl Score) {
    let (score, label) = score.scored();
    if score.is_nan() {
        panic!("proptastic: target(…) needs a score, not NaN");
    }
    SCORES.with(|scores| {
        if let Some(scores) = scores.borrow_mut().as_mut() {
            match scores.iter_mut().find(|(said, _)| *said == label) {
                Some((_, best)) => *best = best.max(score),
                None => scores.push((label, score)),
            }
        }
    });
}

/// The scores a try whose scores count says, as it runs: a [`Scope`] the run enters around the
/// try.
pub(crate) struct Scoring(Option<Scores>);

impl Scoring {
    /// A try's, before it has said any.
    pub(crate) fn new() -> Self {
        Self(Some(Vec::new()))
    }

    /// The scores the try said.
    pub(crate) fn scores(self) -> Scores {
        self.0.unwrap_or_default()
    }
}

impl Scope for Scoring {
    fn swap(&mut self) {
        SCORES.with(|scores| std::mem::swap(&mut *scores.borrow_mut(), &mut self.0));
    }
}

/// Each label's climb, in the order first scored, and the stream their steps come from.
pub(crate) struct Targeting {
    climbs: Vec<(String, Climb)>,
    random: Splittable,
    turn: usize,
}

impl Targeting {
    /// The climb of a run seeded with `seed`.
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            climbs: Vec::new(),
            random: Splittable::new(seed ^ TARGETING),
            turn: 0,
        }
    }

    /// Whether any try has scored, so there's something to climb from.
    pub(crate) fn started(&self) -> bool {
        !self.climbs.is_empty()
    }

    /// Keeps each label's score of a try, if it's among that label's best so far, with the choices
    /// that drew it, which `drawn` gives.
    pub(crate) fn scored(&mut self, scores: Scores, drawn: impl Fn() -> Choices) {
        for (label, score) in scores {
            let at = self
                .climbs
                .iter()
                .position(|(scored, _)| *scored == label)
                .unwrap_or_else(|| {
                    self.climbs.push((label, Climb::default()));
                    self.climbs.len() - 1
                });
            self.climbs[at].1.scored(score, &drawn);
        }
    }

    /// The best scores so far, by label, as a pass's event records them; none before any.
    pub(crate) fn scores(&self) -> Option<BTreeMap<String, f64>> {
        self.started().then(|| {
            self.climbs
                .iter()
                .map(|(label, climb)| (label.clone(), climb.best()))
                .collect()
        })
    }

    /// The next try's choices: a step of a label's climb, the labels in turn. Only once a try has
    /// scored.
    pub(crate) fn next(&mut self) -> Choices {
        let label = self.turn % self.climbs.len();
        self.turn += 1;
        self.climbs[label].1.next(&mut self.random)
    }
}

#[cfg(test)]
mod tests;
