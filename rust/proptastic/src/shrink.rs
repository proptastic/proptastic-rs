//! Shrinking on the choice sequence. A candidate is better when it is
//! shortlex-smaller (shorter, or as long and lexicographically smaller)
//! and the property still fails on it. The shrinker never sees an input,
//! only typed choices, so every domain shrinks for free. The bounds keep
//! it from proposing a value its choice could never take.

use std::cmp::Ordering;

use crate::source::Choice;

fn shortlex(a: &[u64], b: &[u64]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

fn values(choices: &[Choice]) -> Vec<u64> {
    choices.iter().map(|c| c.value).collect()
}

/// Shrinks `start`. `fails` replays candidate values and returns the
/// choices the run consumed if the property still fails on them.
pub fn shrink(
    start: Vec<Choice>,
    budget: u32,
    mut fails: impl FnMut(&[u64]) -> Option<Vec<Choice>>,
) -> Shrunk {
    let mut shrinker = Shrinker {
        best: start,
        runs: 0,
        steps: 0,
        budget,
        fails: &mut fails,
    };
    shrinker.run();
    Shrunk {
        choices: shrinker.best,
        steps: shrinker.steps,
        runs: shrinker.runs,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shrunk {
    pub choices: Vec<Choice>,
    /// Accepted improvements.
    pub steps: u32,
    /// Candidates tried.
    pub runs: u32,
}

struct Shrinker<'a> {
    best: Vec<Choice>,
    runs: u32,
    steps: u32,
    budget: u32,
    fails: &'a mut dyn FnMut(&[u64]) -> Option<Vec<Choice>>,
}

/// How far apart two choices may be for the pair passes.
const WINDOW: usize = 8;

impl Shrinker<'_> {
    fn exhausted(&self) -> bool {
        self.runs >= self.budget
    }

    fn value(&self, i: usize) -> Option<u64> {
        self.best.get(i).map(|c| c.value)
    }

    fn consider(&mut self, candidate: &[u64]) -> bool {
        if self.exhausted() || shortlex(candidate, &values(&self.best)) != Ordering::Less {
            return false;
        }
        self.runs += 1;
        match (self.fails)(candidate) {
            Some(used) if shortlex(&values(&used), &values(&self.best)) == Ordering::Less => {
                self.best = used;
                self.steps += 1;
                true
            }
            _ => false,
        }
    }

    fn run(&mut self) {
        loop {
            let before = self.best.clone();
            self.delete_chunks();
            self.zero_chunks();
            self.lower_each();
            self.lower_pairs();
            self.redistribute();
            if self.best == before || self.exhausted() {
                break;
            }
        }
    }

    /// Removes runs of choices: drops collection elements, and with them
    /// their "more" flags. Every width up to 8, since an element may take
    /// any number of choices.
    fn delete_chunks(&mut self) {
        for size in (1..=8).rev() {
            let mut i = 0;
            while i + size <= self.best.len() {
                let mut candidate = values(&self.best);
                candidate.drain(i..i + size);
                if !self.consider(&candidate) {
                    i += 1;
                }
            }
        }
    }

    /// Sets runs of choices to zero.
    fn zero_chunks(&mut self) {
        for size in [8, 4, 2, 1] {
            let mut i = 0;
            while i + size <= self.best.len() {
                if self.best[i..i + size].iter().any(|c| c.value != 0) {
                    let mut candidate = values(&self.best);
                    candidate[i..i + size].fill(0);
                    self.consider(&candidate);
                }
                i += 1;
            }
        }
    }

    /// Lowers each choice to the least value that still fails.
    fn lower_each(&mut self) {
        for i in 0..self.best.len() {
            let Some(hi) = self.value(i) else { return };
            self.search(hi, |best, v| {
                let mut c = (i < best.len()).then(|| values(best))?;
                c[i] = v;
                Some(c)
            });
        }
    }

    /// Lowers equal choices together: two equal elements stay equal, which
    /// is often what makes the property fail (duplicates, say).
    fn lower_pairs(&mut self) {
        for i in 0..self.best.len() {
            for j in i + 1..self.best.len().min(i + 1 + WINDOW) {
                let (Some(a), Some(b)) = (self.value(i), self.value(j)) else {
                    return;
                };
                if a == 0 || a != b {
                    continue;
                }
                self.search(a, |best, v| {
                    let mut c = (j < best.len()).then(|| values(best))?;
                    c[i] = v;
                    c[j] = v;
                    Some(c)
                });
            }
        }
    }

    /// Moves value from an earlier choice to a later one, up to the later
    /// choice's bound: `[92, 908]` becomes `[0, 1000]` when only the sum
    /// matters, and a deletion then finishes the job.
    fn redistribute(&mut self) {
        for i in 0..self.best.len() {
            for j in i + 1..self.best.len().min(i + 1 + WINDOW) {
                let (Some(a), Some(room)) =
                    (self.value(i), self.best.get(j).map(|c| c.max - c.value))
                else {
                    return;
                };
                if a == 0 || room == 0 {
                    continue;
                }
                self.search(a, |best, v| {
                    let target = best.get(j)?;
                    let mut c = values(best);
                    let moved = c[i].checked_sub(v)?;
                    if moved > target.max - target.value {
                        return None;
                    }
                    c[i] = v;
                    c[j] += moved;
                    Some(c)
                });
            }
        }
    }

    /// Binary search for the least `v` in `[0, hi]` whose candidate,
    /// built from the current best, still fails. `hi` is assumed to fail.
    /// A `None` from `build` means "too low": search higher.
    fn search(&mut self, hi: u64, build: impl Fn(&[Choice], u64) -> Option<Vec<u64>>) {
        if hi == 0 {
            return;
        }
        if let Some(c) = build(&self.best, 0)
            && self.consider(&c)
        {
            return;
        }
        let (mut lo, mut hi) = (0, hi);
        while lo + 1 < hi && !self.exhausted() {
            let mid = lo + (hi - lo) / 2;
            match build(&self.best, mid) {
                Some(c) if self.consider(&c) => hi = mid,
                _ => lo = mid,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Replays like a property over a list of "more"-flagged elements in
    /// `0..=999`, failing when `pred` holds.
    fn list_property(pred: impl Fn(&[u64]) -> bool) -> impl FnMut(&[u64]) -> Option<Vec<Choice>> {
        move |choices| {
            let mut used = Vec::new();
            let mut xs = Vec::new();
            let mut it = choices.iter().copied().chain(std::iter::repeat(0));
            loop {
                let more = it.next().unwrap().min(1);
                used.push(Choice {
                    value: more,
                    max: 1,
                });
                if more == 0 {
                    break;
                }
                let x = it.next().unwrap().min(999);
                used.push(Choice { value: x, max: 999 });
                xs.push(x);
            }
            pred(&xs).then_some(used)
        }
    }

    fn start(values: &[u64]) -> Vec<Choice> {
        // Flags and elements alternate, ending in a stop flag.
        values
            .iter()
            .enumerate()
            .map(|(i, &value)| Choice {
                value,
                max: if i % 2 == 0 { 1 } else { 999 },
            })
            .collect()
    }

    fn shrunk_values(s: &Shrunk) -> Vec<u64> {
        values(&s.choices)
    }

    #[test]
    fn a_duplicate_shrinks_to_two_zeros() {
        let has_duplicate = |xs: &[u64]| (1..xs.len()).any(|i| xs[..i].contains(&xs[i]));
        let shrunk = shrink(
            start(&[1, 97, 1, 23, 1, 42, 1, 42, 1, 16, 0]),
            10_000,
            list_property(has_duplicate),
        );
        assert_eq!(shrunk_values(&shrunk), [1, 0, 1, 0, 0]);
        assert!(shrunk.steps > 0);
    }

    #[test]
    fn a_threshold_shrinks_to_its_boundary() {
        let shrunk = shrink(
            start(&[1, 999, 0]),
            10_000,
            list_property(|xs| xs.iter().any(|&x| x >= 137)),
        );
        assert_eq!(shrunk_values(&shrunk), [1, 137, 0]);
    }

    #[test]
    fn a_sum_moves_into_one_element() {
        let shrunk = shrink(
            start(&[1, 92, 1, 908, 0]),
            10_000,
            list_property(|xs| xs.iter().sum::<u64>() >= 1000),
        );
        // 1000 is past one element's bound of 999, so two remain.
        assert_eq!(shrunk_values(&shrunk), [1, 1, 1, 999, 0]);
    }

    #[test]
    fn the_budget_is_respected() {
        let shrunk = shrink(
            start(&[1, 999, 1, 999, 0]),
            3,
            list_property(|xs| !xs.is_empty()),
        );
        assert_eq!(shrunk.runs, 3);
    }

    #[test]
    fn a_minimal_failure_stays_put() {
        let first = vec![Choice { value: 0, max: 5 }];
        let shrunk = shrink(first.clone(), 100, |c| {
            (!c.is_empty()).then(|| first.clone())
        });
        assert_eq!(shrunk.choices, first);
        assert_eq!(shrunk.steps, 0);
    }

    #[test]
    fn shortlex_prefers_shorter_then_smaller() {
        assert_eq!(shortlex(&[9], &[0, 0]), Ordering::Less);
        assert_eq!(shortlex(&[1, 2], &[1, 3]), Ordering::Less);
        assert_eq!(shortlex(&[1, 2], &[1, 2]), Ordering::Equal);
    }
}
