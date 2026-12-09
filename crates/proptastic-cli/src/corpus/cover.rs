//! The cover a prune keeps of a property's measured entries (decisions 58 and 173): the fewest
//! that still catch every mutant any of them caught, found by a search, not greedily. Of the
//! covers that size it keeps the one whose names come first in order, so a corpus always keeps the
//! same entries.
//!
//! The search tries one entry, then two, and so on up to [`CAP`], each size's choices in the
//! entries' order, so the first cover it finds is the fewest. It takes at most [`STEPS`] steps;
//! past them, or when no [`CAP`] entries catch every mutant, it falls back to picking greedily and
//! says so: a cover is called the fewest only when the search showed it.

use std::collections::BTreeSet;

use super::{CAP, Caught};

/// How many steps the search for the fewest takes before it stops: a step is one choice of
/// entries looked at. A measured cover has needed at most 3 entries, which takes a few hundred.
pub const STEPS: u64 = 1_000_000;

/// The entries a prune keeps of one property's measured ones.
#[derive(Debug, PartialEq, Eq)]
pub struct Cover {
    /// The entries kept, at most [`CAP`].
    pub kept: BTreeSet<String>,
    /// The mutants some entry caught that no kept one catches: empty unless no [`CAP`] entries
    /// catch them all, or the search stopped before it found [`CAP`] that do.
    pub missed: BTreeSet<String>,
    /// Whether the search ran to its end: `kept` is then the fewest entries that catch every
    /// mutant, or `missed` is what no [`CAP`] entries could catch together.
    pub searched: bool,
    /// The steps the search took.
    pub steps: u64,
}

/// The cover of `caught`, searched for at most [`STEPS`] steps.
pub fn cover(caught: &Caught) -> Cover {
    within(caught, STEPS)
}

/// The cover of `caught`, searched for at most `steps` steps.
pub fn within(caught: &Caught, steps: u64) -> Cover {
    let sets = Sets::of(caught);
    let mut search = Search {
        sets: &sets,
        steps: 0,
        most: steps,
    };
    let mut searched = true;
    for size in 0..=CAP.min(sets.names.len()) {
        match search.first(size) {
            Ok(Some(picked)) => return sets.cover(&picked, true, search.steps),
            Ok(None) => {}
            Err(Stopped) => {
                searched = false;
                break;
            }
        }
    }
    let mut picked = sets.greedy();
    if picked.len() > CAP {
        picked.truncate(CAP);
    } else {
        sets.needed(&mut picked);
    }
    sets.cover(&picked, searched, search.steps)
}

/// The search ran out of steps.
struct Stopped;

/// Each measured entry that caught a mutant, in order, with what it caught as bits.
struct Sets {
    names: Vec<String>,
    mutants: Vec<String>,
    caught: Vec<Bits>,
    /// For each mutant, the last entry that caught it.
    last: Vec<usize>,
}

impl Sets {
    fn of(caught: &Caught) -> Sets {
        let mutants: Vec<String> = caught
            .values()
            .flatten()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .cloned()
            .collect();
        let (mut names, mut sets, mut last) = (Vec::new(), Vec::new(), vec![0; mutants.len()]);
        for (name, those) in caught.iter().filter(|(_, those)| !those.is_empty()) {
            let mut bits = Bits::empty(mutants.len());
            for mutant in those {
                let at = mutants.binary_search(mutant).unwrap_or_default();
                bits.set(at);
                last[at] = names.len();
            }
            names.push(name.clone());
            sets.push(bits);
        }
        Sets {
            names,
            mutants,
            caught: sets,
            last,
        }
    }

    /// Every mutant, as bits.
    fn every(&self) -> Bits {
        let mut bits = Bits::empty(self.mutants.len());
        (0..self.mutants.len()).for_each(|at| bits.set(at));
        bits
    }

    /// The mutants `picked` leaves uncaught.
    fn left(&self, picked: &[usize]) -> Bits {
        let mut left = self.every();
        picked.iter().for_each(|&at| left.remove(&self.caught[at]));
        left
    }

    /// Greedily, every entry needed: the one that catches the most not yet caught, the first in
    /// order on a tie, until every mutant is caught.
    fn greedy(&self) -> Vec<usize> {
        let mut left = self.every();
        let mut picked = Vec::new();
        while let Some(best) = (0..self.names.len())
            .map(|at| (self.caught[at].within(&left), at))
            .filter(|(count, _)| *count > 0)
            .max_by(|(a, at), (b, bt)| a.cmp(b).then(bt.cmp(at)))
        {
            left.remove(&self.caught[best.1]);
            picked.push(best.1);
        }
        picked
    }

    /// Drops from `picked` each entry the others catch every mutant of, the last picked first.
    fn needed(&self, picked: &mut Vec<usize>) {
        for at in (0..picked.len()).rev() {
            let mut others = picked.clone();
            others.remove(at);
            if self.left(&others).is_empty() {
                *picked = others;
            }
        }
    }

    fn cover(&self, picked: &[usize], searched: bool, steps: u64) -> Cover {
        let left = self.left(picked);
        Cover {
            kept: picked.iter().map(|&at| self.names[at].clone()).collect(),
            missed: (0..self.mutants.len())
                .filter(|&at| left.has(at))
                .map(|at| self.mutants[at].clone())
                .collect(),
            searched,
            steps,
        }
    }
}

/// A search for the first `size` entries, in order, that catch every mutant.
struct Search<'a> {
    sets: &'a Sets,
    steps: u64,
    most: u64,
}

impl Search<'_> {
    /// The first cover of `size` entries, if there is one: every smaller size has none.
    fn first(&mut self, size: usize) -> Result<Option<Vec<usize>>, Stopped> {
        let (every, mut picked) = (self.sets.every(), Vec::with_capacity(size));
        let found = self.from(0, size, &every, &mut picked)?;
        Ok(found.then_some(picked))
    }

    /// Whether `slots` more entries from `start` on catch `left`, pushing them onto `picked`. An
    /// entry that catches none of `left` is passed over: no smaller cover exists, so none of
    /// this size has an entry it doesn't need. And the mutant whose last catcher comes first
    /// must be caught by the next entry or one before that catcher.
    fn from(
        &mut self,
        start: usize,
        slots: usize,
        left: &Bits,
        picked: &mut Vec<usize>,
    ) -> Result<bool, Stopped> {
        if self.steps == self.most {
            return Err(Stopped);
        }
        self.steps += 1;
        if left.is_empty() {
            return Ok(true);
        }
        let sets = self.sets;
        let limit = (0..sets.mutants.len())
            .filter(|&at| left.has(at))
            .map(|at| sets.last[at])
            .min()
            .unwrap_or_default();
        if slots == 0 || limit < start {
            return Ok(false);
        }
        for (at, catches) in sets.caught.iter().enumerate().take(limit + 1).skip(start) {
            if catches.within(left) == 0 {
                continue;
            }
            let mut rest = left.clone();
            rest.remove(catches);
            picked.push(at);
            if self.from(at + 1, slots - 1, &rest, picked)? {
                return Ok(true);
            }
            picked.pop();
        }
        Ok(false)
    }
}

/// A set of mutants, by their place in order.
#[derive(Clone)]
struct Bits(Vec<u64>);

impl Bits {
    fn empty(size: usize) -> Bits {
        Bits(vec![0; size.div_ceil(64)])
    }

    fn set(&mut self, at: usize) {
        self.0[at / 64] |= 1 << (at % 64);
    }

    fn has(&self, at: usize) -> bool {
        self.0[at / 64] & (1 << (at % 64)) != 0
    }

    fn remove(&mut self, other: &Bits) {
        self.0
            .iter_mut()
            .zip(&other.0)
            .for_each(|(word, theirs)| *word &= !theirs);
    }

    /// How many of `self` are in `other`.
    fn within(&self, other: &Bits) -> u32 {
        self.0
            .iter()
            .zip(&other.0)
            .map(|(word, theirs)| (word & theirs).count_ones())
            .sum()
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(|&word| word == 0)
    }
}

#[cfg(test)]
mod tests;
