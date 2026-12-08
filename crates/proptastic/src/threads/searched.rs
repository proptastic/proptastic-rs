//! [`Searched`]: what a pass of steps on threads searched (decision 40): for each run, the most
//! preemptions within which it ran every schedule, and how many schedules that is. A run cut short
//! by the cap on schedules claims only the bounds it finished.

use std::collections::BTreeMap;

use super::MOST_SCHEDULES;
use crate::run::grouped;

/// What the runs of a pass searched.
#[derive(Debug, Default)]
pub(crate) struct Searched {
    runs: Vec<Bound>,
}

/// One run's search: every schedule with up to `bound` preemptions, `schedules` of them; no bound
/// for a run that finished none, whose first schedules are all it ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bound {
    pub bound: Option<usize>,
    pub schedules: u64,
}

impl Searched {
    /// One run's search, unless it's a try run again for `nondeterministic`, which is no run of
    /// the property's (decision 160).
    pub(crate) fn add(&mut self, run: Bound) {
        if !crate::health::running_again() {
            self.runs.push(run);
        }
    }

    /// How many runs it searched.
    pub(crate) fn runs(&self) -> u64 {
        self.runs.len() as u64
    }

    /// `every schedule with up to 2 preemptions: 4,812`, or where some runs were cut short, `every
    /// schedule with up to 2 preemptions on 97 runs, up to 1 on 3 runs: 7,700`.
    pub(crate) fn said(&self) -> String {
        let mut by_bound: BTreeMap<Option<usize>, u64> = BTreeMap::new();
        for run in &self.runs {
            *by_bound.entry(run.bound).or_default() += 1;
        }
        let schedules: u64 = self.runs.iter().map(|run| run.schedules).sum();
        let only = by_bound.len() == 1;
        let parts: Vec<String> = by_bound
            .iter()
            .rev()
            .enumerate()
            .map(|(index, (bound, runs))| part(*bound, *runs, index == 0, only))
            .collect();
        format!("{}: {}", parts.join(", "), grouped(schedules))
    }
}

/// One bound's share of the runs, worded as the first part or a later one.
fn part(bound: Option<usize>, runs: u64, first: bool, only: bool) -> String {
    let on_runs = if only {
        String::new()
    } else {
        format!(
            " on {} {}",
            grouped(runs),
            if runs == 1 { "run" } else { "runs" }
        )
    };
    let Some(bound) = bound else {
        return format!(
            "the first {} schedules{on_runs}",
            grouped(MOST_SCHEDULES as u64)
        );
    };
    let preemptions = if bound == 1 {
        "preemption"
    } else {
        "preemptions"
    };
    if first {
        format!("every schedule with up to {bound} {preemptions}{on_runs}")
    } else {
        format!("up to {bound}{on_runs}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn searched(runs: &[(Option<usize>, u64)]) -> Searched {
        let mut searched = Searched::default();
        for &(bound, schedules) in runs {
            searched.add(Bound { bound, schedules });
        }
        searched
    }

    #[test]
    fn every_run_within_one_bound_says_it_once() {
        let one = searched(&[(Some(1), 7)]);
        assert_eq!(one.said(), "every schedule with up to 1 preemption: 7");
        assert_eq!(one.runs(), 1);
        let two = searched(&[(Some(2), 3_000), (Some(2), 1_000)]);
        assert_eq!(two.said(), "every schedule with up to 2 preemptions: 4,000");
        assert_eq!(two.runs(), 2);
        let none = searched(&[(Some(0), 1)]);
        assert_eq!(none.said(), "every schedule with up to 0 preemptions: 1");
    }

    #[test]
    fn a_run_cut_short_claims_only_the_bounds_it_finished() {
        let cut = searched(&[(Some(2), 40), (Some(2), 60), (Some(1), 900)]);
        assert_eq!(
            cut.said(),
            "every schedule with up to 2 preemptions on 2 runs, up to 1 on 1 run: 1,000"
        );
        let first = searched(&[(None, 1_000)]);
        assert_eq!(first.said(), "the first 1,000 schedules: 1,000");
        let mixed = searched(&[(Some(1), 10), (None, 1_000)]);
        assert_eq!(
            mixed.said(),
            "every schedule with up to 1 preemption on 1 run, the first 1,000 schedules on 1 run: \
             1,010"
        );
    }
}
