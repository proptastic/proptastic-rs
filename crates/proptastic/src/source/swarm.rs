//! Which steps a fresh run picks from: in three runs of four, all of them; in the fourth, each
//! kept or left out as a coin falls, so some runs are all deposits and fill what an even mix never
//! does. It leans only where a random draw lands, and records the same choice either way, so
//! replays, shrinking and saved choices are as they'd be without it.

use super::{Origin, Source, SplitMix64};

/// The steps a run leaves out.
#[derive(Debug, Default)]
pub(super) struct Swarm {
    /// Whether this run leaves any out.
    on: bool,
    /// The steps kept, by name, once the first is picked.
    named: Option<Vec<bool>>,
    /// The cases kept of steps given as values, once the first is picked.
    cases: Option<Vec<bool>>,
    /// Whether the next pick among several cases is a step's.
    next_is_step: bool,
}

impl Source {
    /// Starts a run of steps: at random, one in four leaves some out.
    pub(crate) fn swarming(&mut self) {
        let on = match &mut self.origin {
            Origin::Random(random) => random.up_to(3) == 0,
            Origin::Replay { .. } | Origin::Branches(_) => false,
        };
        self.swarm = Swarm {
            on,
            ..Swarm::default()
        };
    }

    /// Which of `count` steps comes next, each the run keeps as likely.
    pub(crate) fn which_step(&mut self, count: usize) -> usize {
        let bound = count.saturating_sub(1) as u64;
        if let (true, Origin::Random(random)) = (self.swarm.on, &mut self.origin) {
            let kept = kept(&mut self.swarm.named, count, random);
            let place = among(kept, |_| 1, random);
            return self.record(place, bound) as usize;
        }
        self.even(bound) as usize
    }

    /// Says the value drawn next is a step, of which there are `cases`: the first pick among
    /// several cases it makes is of the ones the run keeps.
    pub(crate) fn step_is_next(&mut self, cases: usize) {
        self.swarm.next_is_step = self.swarm.on && cases > 1;
    }

    /// The step is drawn, whether or not it picked among cases.
    pub(crate) fn step_is_drawn(&mut self) {
        self.swarm.next_is_step = false;
    }

    /// A pick among `count` cases, each weighing `weight`, in `[0, total weight)`: by their
    /// weights, and, for a step, among those the run keeps.
    pub(crate) fn case(&mut self, count: usize, weight: impl Fn(usize) -> u64) -> u64 {
        let bound = (0..count).map(&weight).sum::<u64>() - 1;
        let is_step = count > 1 && std::mem::take(&mut self.swarm.next_is_step);
        if let (true, Origin::Random(random)) = (is_step, &mut self.origin) {
            let kept = kept(&mut self.swarm.cases, count, random);
            // Where the cases to pick from differ between steps, the run keeps the first's.
            if kept.len() == count {
                let pick = among(kept, weight, random);
                return self.record(pick, bound);
            }
        }
        self.even(bound)
    }
}

/// Which of `count` the run keeps, decided at its first pick: each as a coin falls, and at least
/// one.
fn kept<'a>(
    decided: &'a mut Option<Vec<bool>>,
    count: usize,
    random: &mut SplitMix64,
) -> &'a [bool] {
    decided.get_or_insert_with(|| {
        let mut kept: Vec<bool> = (0..count).map(|_| random.up_to(1) == 1).collect();
        if !kept.contains(&true) {
            kept[random.up_to(count as u64 - 1) as usize] = true;
        }
        kept
    })
}

/// A pick by weight among the `kept`, as its place among them all.
fn among(kept: &[bool], weight: impl Fn(usize) -> u64, random: &mut SplitMix64) -> u64 {
    let weighed = |at: usize| if kept[at] { weight(at) } else { 0 };
    let total: u64 = (0..kept.len()).map(weighed).sum();
    let mut left = random.up_to(total - 1);
    let mut place = 0;
    for (at, &keeps) in kept.iter().enumerate() {
        let weight = weight(at);
        if keeps {
            if left < weight {
                return place + left;
            }
            left -= weight;
        }
        place += weight;
    }
    unreachable!("a pick below the total falls in a part kept")
}

#[cfg(test)]
mod tests;
