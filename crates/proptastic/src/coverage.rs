//! Whether the tries held each label `require` asked for often enough (decision 107, amending 45):
//! a sequential test that calls a share enough or too rare only when the tries make it sure, and
//! otherwise says it can't tell, the Java edition's `Coverage`.
//!
//! **The band.** `require(10, …)` asks for 10% of tries. A share drawn at exactly 10% would look
//! short half the time by chance alone, so the test has a tolerance: the threshold is nine tenths
//! of the share asked, 9% here. A label is too rare only when the tries make sure its share is
//! below the threshold, and enough only when they make sure it's at or above it.
//!
//! **How sure.** After `n` tries a label held `k` times, a share `q = k/n`. If the true share were
//! `t`, the chance of a count as far from `t·n` as `k`, or farther, is at most `exp(-n·D(q‖t))`,
//! `D` the relative entropy of the two shares: the Chernoff–Hoeffding bound, which holds for every
//! `n`. A call is made when that chance is at most the level.
//!
//! **Looks, and the cap.** The run judges after the tries asked for, and while a label is unsure
//! draws as many again, doubling up to 64 times the tries: at most 7 looks, each at the level
//! `certainty / 7`, so by the union bound a label is wrongly called at most the certainty of the
//! time in a run. A label once called enough stays so. Still unsure at the cap, it is incomplete:
//! never a silent pass.

use proptastic_files::events::{Incomplete, Leans};

use crate::report::Fact;
use crate::shares::{exact, grouped, times};
use crate::statistics::Labels;

/// The threshold, as a share of the share asked: a tenth below it is still fine.
const TOLERANCE: f64 = 0.9;

/// At most this many times the tries asked for, drawn while a share is unsure.
pub(crate) const MORE: u32 = 64;

/// The most times a run judges: after the tries, then each doubling up to [`MORE`].
const LOOKS: u32 = MORE.trailing_zeros() + 1;

/// A lean wrong more often than this is no lean.
const EVEN: f64 = 0.5;

/// The `!` line under a label too rare: how to draw it more often, or, for one input known to be
/// that case, an example, which runs every time. Never a seed: it pins one run's draws, and
/// silently stops reaching the case once any domain changes.
pub(crate) const HINT: &str = "draw it more often: weighted(…), .edges(…), average_size(…) or a \
                               domain of its own\nor check one input you know every run: \
                               .example(…), in place of require";

/// The `!` line under an incomplete label: what settles it.
pub(crate) const SETTLE: &str = "more tries settle it, .tries(…), and so does drawing it more \
                                 often: weighted(…), .edges(…),\naverage_size(…), or a share \
                                 asked for that the tries clear";

/// The `!` line when an incomplete label passes: how to fail on it.
pub(crate) const TO_FAIL: &str = "PROPTASTIC_INCOMPLETE=fail fails the property on it, as for CI";

/// Whether a label's share is told: too rare, enough, or not yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Enough,
    TooRare,
    Unsure,
}

/// A label the tries can't yet tell: its count, what was asked, which way it leans, and `chance`,
/// the most the lean could be wrong, as the run's certainty counts it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Unsure {
    pub label: String,
    pub held: u64,
    pub tries: u64,
    pub asked: f64,
    pub leans_short: bool,
    pub chance: f64,
}

impl Unsure {
    /// Which way it leans, as an event says it: neither past even odds.
    fn leans(&self) -> Leans {
        if self.chance > EVEN {
            Leans::Neither
        } else if self.leans_short {
            Leans::TooRare
        } else {
            Leans::Enough
        }
    }
}

/// What the tries say of the labels asked for: those surely too rare, and those still unsure.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Verdict {
    pub too_rare: Vec<String>,
    pub unsure: Vec<Unsure>,
}

/// One run's judging: how sure a call must be, whether the tries were every value the draws can
/// take, and the labels already called enough, which stay so.
pub(crate) struct Judge {
    certainty: f64,
    exact: bool,
    enough: Vec<String>,
}

impl Judge {
    /// `exact` when the tries are every value the draws can take: a share below what was asked is
    /// then too rare, with no bound, as nothing was sampled (decision 47).
    pub(crate) fn new(certainty: f64, exact: bool) -> Self {
        Self {
            certainty,
            exact,
            enough: Vec::new(),
        }
    }

    /// Each label `labels` asks for, judged on its count in `tries`.
    pub(crate) fn look(&mut self, labels: &Labels, tries: u64) -> Verdict {
        let mut verdict = Verdict::default();
        if tries == 0 {
            return verdict;
        }
        for (label, asked) in &labels.required {
            if self.enough.contains(label) {
                continue;
            }
            let held = labels.count(label);
            match self.standing(held, tries, asked / 100.0) {
                Standing::Enough => self.enough.push(label.clone()),
                Standing::TooRare => verdict.too_rare.push(label.clone()),
                Standing::Unsure => verdict.unsure.push(unsure(label, held, tries, *asked)),
            }
        }
        verdict
    }
}

impl Judge {
    /// `held` of `tries` against `share` asked: exactly, over every value, else at one look.
    fn standing(&self, held: u64, tries: u64, share: f64) -> Standing {
        if !self.exact {
            standing(held, tries, share, self.certainty)
        } else if (held as f64 / tries as f64) < share {
            Standing::TooRare
        } else {
            Standing::Enough
        }
    }
}

/// A label the tries can't tell: which way it leans, and the chance the lean is wrong, as the
/// run's certainty counts it, over all its looks.
fn unsure(label: &str, held: u64, tries: u64, asked: f64) -> Unsure {
    let threshold = TOLERANCE * asked / 100.0;
    Unsure {
        label: label.to_string(),
        held,
        tries,
        asked,
        leans_short: (held as f64) < threshold * tries as f64,
        chance: (f64::from(LOOKS) * chance(held, tries, threshold)).min(1.0),
    }
}

/// `held` of `tries` against `share` asked, at one look of a run whose calls are each wrong at
/// most `certainty` of the time.
fn standing(held: u64, tries: u64, share: f64, certainty: f64) -> Standing {
    let threshold = TOLERANCE * share;
    if chance(held, tries, threshold) > certainty / f64::from(LOOKS) {
        Standing::Unsure
    } else if (held as f64) < threshold * tries as f64 {
        Standing::TooRare
    } else {
        Standing::Enough
    }
}

/// The most chance that a true share on the far side of `threshold` gives a count as far to this
/// side as `held` of `tries`: `exp(-n·D(q‖t))`, Chernoff–Hoeffding's bound; 1 at the threshold.
fn chance(held: u64, tries: u64, threshold: f64) -> f64 {
    (-(tries as f64) * divergence(held as f64 / tries as f64, threshold)).exp()
}

/// The relative entropy `D(q‖t)` of a share `q` from `t`, in nats.
fn divergence(observed: f64, threshold: f64) -> f64 {
    part(observed, threshold) + part(1.0 - observed, 1.0 - threshold)
}

/// `a·ln(a/b)`, 0 when `a` is.
fn part(share: f64, against: f64) -> f64 {
    if share == 0.0 {
        0.0
    } else {
        share * (share / against).ln()
    }
}

/// `"a full basket" in 3 of 1,600 tries (0.188%), needs 10%`: a label's count, as a failure or an
/// incomplete pass says it.
pub(crate) fn told(label: &str, held: u64, tries: u64, asked: f64) -> String {
    format!(
        "\"{label}\" in {} of {} tries ({}%), needs {}%",
        grouped(&held.to_string()),
        grouped(&tries.to_string()),
        exact(held as f64 / tries as f64),
        exact(asked / 100.0),
    )
}

/// The labels still unsure at the cap as a pass's event records them, under `incomplete`.
pub(crate) fn recorded(labels: &[Unsure], certainty: f64) -> Vec<Incomplete> {
    labels
        .iter()
        .map(|unsure| Incomplete {
            label: unsure.label.clone(),
            held: unsure.held,
            tries: unsure.tries,
            needs: unsure.asked,
            leans: unsure.leans(),
            chance: unsure.chance,
            certainty,
        })
        .collect()
}

/// The facts for labels still unsure at the cap: what each held, and which way it leans.
pub(crate) fn incomplete(labels: &[Unsure], certainty: f64) -> Vec<Fact> {
    let mut facts = Vec::new();
    for unsure in labels {
        let counted = told(&unsure.label, unsure.held, unsure.tries, unsure.asked);
        facts.push(fact("incomplete", counted));
        facts.push(fact(
            "leaning",
            leaning(unsure.leans(), unsure.chance, certainty),
        ));
    }
    facts
}

/// `too rare, wrong at most 1 time in 2,100; a call needs 1 in 1,000,000,000`: which way an
/// incomplete label leans, and how sure the tries got of it.
fn leaning(leans: Leans, chance: f64, certainty: f64) -> String {
    let needs = format!("a call needs 1 in {}", times(certainty));
    match leans {
        Leans::TooRare => format!(
            "too rare, wrong at most 1 time in {}; {needs}",
            times(chance)
        ),
        Leans::Enough => format!("enough, wrong at most 1 time in {}; {needs}", times(chance)),
        Leans::Neither => format!("neither way yet; {needs}"),
    }
}

/// A fact with no note.
pub(crate) fn fact(key: &'static str, value: String) -> Fact {
    Fact {
        key,
        value,
        note: String::new(),
    }
}

#[cfg(test)]
mod tests;
