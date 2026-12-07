//! [`Explorer`]: every schedule with at most a bound of preemptions, one after another, depth
//! first. Each schedule is the picks made at its points, and the next changes the last pick that
//! has another option within the bound. A preemption is going on with another thread when the
//! running one could have gone on; when it's done or waiting, any thread may go on for free. Most
//! concurrency bugs need two preemptions or fewer (CHESS's iterative context bounding, Musuvathi
//! and Qadeer, 2007).

/// What a schedule that took another path at a point than the same picks did before says: the
/// steps decide by something besides their state and arguments.
pub(crate) const DIFFERENTLY: &str = "the steps ran differently on the same schedule: they must \
                                      decide the same way each time, by their state and arguments \
                                      alone, not by time or by threads of their own";

/// Every schedule within a bound of preemptions, as the picks at each point.
#[derive(Debug, Default)]
pub(crate) struct Explorer {
    bound: usize,
    path: Vec<Pick>,
    at: usize,
}

/// A point's pick: which option, of how many, and whether any but the first preempts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pick {
    chosen: usize,
    options: usize,
    preempts: bool,
}

impl Explorer {
    /// The schedules with at most `bound` preemptions, starting with the first.
    pub(crate) fn new(bound: usize) -> Self {
        Self {
            bound,
            ..Self::default()
        }
    }

    /// Which of `options` threads goes on, from 0; the first is the one that was running when
    /// `preempts`, so any other is a preemption. Refused when this point has another number of
    /// options than the same picks met before.
    pub(crate) fn pick(&mut self, options: usize, preempts: bool) -> Result<usize, &'static str> {
        if let Some(pick) = self.path.get(self.at) {
            self.at += 1;
            return if pick.options == options {
                Ok(pick.chosen)
            } else {
                Err(DIFFERENTLY)
            };
        }
        self.path.push(Pick {
            chosen: 0,
            options,
            preempts,
        });
        self.at += 1;
        Ok(0)
    }

    /// How many points the schedule now begun replays the picks of: up to the one whose pick it
    /// changed, met with the same options as before.
    pub(crate) fn depth(&self) -> usize {
        self.path.len()
    }

    /// Moves to the next schedule, if there's one within the bound.
    pub(crate) fn next(&mut self) -> bool {
        self.at = 0;
        for index in (0..self.path.len()).rev() {
            let pick = self.path[index];
            let cost = usize::from(pick.preempts);
            if pick.chosen + 1 < pick.options && self.preemptions(index) + cost <= self.bound {
                self.path[index].chosen += 1;
                self.path.truncate(index + 1);
                return true;
            }
        }
        false
    }

    /// The preemptions the picks before `end` make.
    fn preemptions(&self, end: usize) -> usize {
        self.path[..end]
            .iter()
            .filter(|pick| pick.preempts && pick.chosen > 0)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every schedule `explorer` gives, as the picks made, when each point has `options` threads
    /// to go on with, `points` points deep, the first of them running.
    fn every(mut explorer: Explorer, options: usize, points: usize) -> Vec<Vec<usize>> {
        let mut schedules = Vec::new();
        loop {
            let picks = (0..points)
                .map(|_| explorer.pick(options, true).unwrap())
                .collect();
            schedules.push(picks);
            if !explorer.next() {
                return schedules;
            }
        }
    }

    #[test]
    fn no_preemption_is_the_one_schedule_that_never_switches() {
        assert_eq!(every(Explorer::new(0), 2, 3), [[0, 0, 0]]);
    }

    #[test]
    fn each_bound_adds_the_schedules_with_one_more_preemption_depth_first() {
        assert_eq!(
            every(Explorer::new(1), 2, 3),
            [[0, 0, 0], [0, 0, 1], [0, 1, 0], [1, 0, 0]]
        );
        assert_eq!(every(Explorer::new(2), 2, 3).len(), 7);
        assert_eq!(every(Explorer::new(2), 3, 2).len(), 9);
    }

    #[test]
    fn a_switch_that_isn_t_a_preemption_costs_nothing() {
        let mut explorer = Explorer::new(0);
        let mut schedules = Vec::new();
        loop {
            schedules.push(explorer.pick(2, false).unwrap());
            if !explorer.next() {
                break;
            }
        }
        assert_eq!(schedules, [0, 1]);
    }

    #[test]
    fn the_next_schedule_replays_the_points_up_to_the_pick_it_changed() {
        let mut explorer = Explorer::new(1);
        assert_eq!(explorer.depth(), 0);
        for _ in 0..3 {
            explorer.pick(2, true).unwrap();
        }
        assert_eq!(explorer.depth(), 3);
        assert!(explorer.next());
        assert_eq!(explorer.depth(), 3);
        assert!(explorer.next());
        assert_eq!(explorer.depth(), 2);
    }

    #[test]
    fn a_point_with_other_options_than_before_is_refused() {
        let mut explorer = Explorer::new(1);
        assert_eq!(explorer.pick(2, true), Ok(0));
        assert_eq!(explorer.pick(2, true), Ok(0));
        assert!(explorer.next());
        assert_eq!(explorer.pick(2, true), Ok(0));
        assert_eq!(explorer.pick(3, true), Err(DIFFERENTLY));
    }
}
