//! One worker's properties searched in turn, each for its share of the worker's time. With an end,
//! `--for` or `--tries`, a property that fails doesn't end the others' search: what it left of its
//! share goes to those still to search, and, when the last of them ends early, to those searched
//! already that found nothing, so `--for` is used in full. Without one, someone is watching, so
//! the first find stops every search, and until then each is searched a minute at a time, round
//! and round.

use std::time::{Duration, Instant};

use super::Plan;
use super::guided::{self, Shared};

/// The least share worth searching the properties again for, once each has been searched.
const LEAST: Duration = Duration::from_secs(1);

/// What a search came to for its property: whether there's any use in searching it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Went {
    /// It searched for its share, or for its tries, and found nothing: more time may find more.
    ToItsEnd,
    /// It ended there: a find, a failure it already had, a hang, or a test that can't be searched.
    Over,
}

/// How long each of a worker's searches may last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Time {
    /// What's left of `--for`; and whether `--tries` ends each search too, which are then searched
    /// once.
    Left { left: Duration, counted: bool },
    /// No time limit: `--tries` alone ends each search.
    Counted,
    /// A slice each, round after round, until stopped.
    Endless,
}

impl Time {
    /// The time each worker of `plan` has.
    pub(super) fn of(plan: &Plan<'_>) -> Time {
        match (plan.budget, plan.tries) {
            (Some(left), tries) => Time::Left {
                left,
                counted: tries.is_some(),
            },
            (None, Some(_)) => Time::Counted,
            (None, None) => Time::Endless,
        }
    }

    /// The next search's share, with `waiting` properties still to search, itself among them; none
    /// when only the tries end it.
    pub(super) fn share(self, waiting: usize) -> Option<Duration> {
        match self {
            Time::Left { left, .. } => {
                Some(left / u32::try_from(waiting.max(1)).unwrap_or(u32::MAX))
            }
            Time::Counted => None,
            Time::Endless => Some(super::SLICE),
        }
    }

    /// What's left once a search given `share` went as `went` in `took`: a search that ran to its
    /// end used its share, and one that ended early only the time it took.
    fn after(self, share: Option<Duration>, went: Went, took: Duration) -> Time {
        let Time::Left { left, counted } = self else {
            return self;
        };
        let share = share.unwrap_or_default();
        let used = match went {
            Went::ToItsEnd => share,
            Went::Over => took.min(share),
        };
        Time::Left {
            left: left.saturating_sub(used),
            counted,
        }
    }

    /// Whether the `still` properties that found nothing are searched again, each having been
    /// searched.
    fn goes_on(self, still: usize) -> bool {
        still > 0
            && match self {
                Time::Left { counted, .. } => !counted && self.share(still) >= Some(LEAST),
                Time::Counted => false,
                Time::Endless => true,
            }
    }
}

/// Has `search` search each of `jobs` in turn, given its share of `time`, until the time is spent,
/// none is left to search, or every search should stop.
pub(super) fn turns<'a, J>(
    jobs: &'a [J],
    mut time: Time,
    shared: &Shared,
    mut search: impl FnMut(&'a J, Option<Duration>) -> Went,
) {
    let mut left: Vec<&J> = jobs.iter().collect();
    loop {
        let mut waiting = left.len();
        left.retain(|job| {
            if guided::stopping(shared) {
                return false;
            }
            let share = time.share(waiting);
            waiting -= 1;
            let began = Instant::now();
            let went = search(job, share);
            time = time.after(share, went, began.elapsed());
            went == Went::ToItsEnd
        });
        if !time.goes_on(left.len()) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Duration = Duration::from_secs(3_600);

    fn minutes(minutes: u64) -> Duration {
        Duration::from_secs(minutes * 60)
    }

    fn left(left: Duration) -> Time {
        Time::Left {
            left,
            counted: false,
        }
    }

    #[test]
    fn a_property_that_ends_early_leaves_its_time_to_those_still_to_search() {
        let time = left(HOUR);
        let share = time.share(4);
        assert_eq!(share, Some(minutes(15)));
        // Each searches for its share while none ends early.
        let searched = time.after(share, Went::ToItsEnd, minutes(15));
        assert_eq!(searched.share(3), Some(minutes(15)));
        // A find after 5 minutes leaves 10 to the two after it.
        let found = searched.after(searched.share(3), Went::Over, minutes(5));
        assert_eq!(found.share(2), Some(minutes(20)));
        // One stopped past its share took no more than it from the others.
        let overran = searched.after(searched.share(3), Went::Over, minutes(40));
        assert_eq!(overran.share(2), Some(minutes(15)));
    }

    #[test]
    fn what_the_last_leaves_goes_to_those_that_found_nothing_when_its_worth_a_search() {
        assert!(left(minutes(10)).goes_on(3));
        assert!(!left(minutes(10)).goes_on(0));
        assert!(left(Duration::from_secs(3)).goes_on(3));
        assert!(!left(Duration::from_millis(2_999)).goes_on(3));
        let counted = Time::Left {
            left: HOUR,
            counted: true,
        };
        assert!(!counted.goes_on(3), "--tries searches each once");
        assert!(!Time::Counted.goes_on(3));
        assert!(Time::Endless.goes_on(3));
        assert!(!Time::Endless.goes_on(0));
    }

    #[test]
    fn a_count_alone_gives_no_time_and_without_an_end_each_has_a_slice() {
        assert_eq!(Time::Counted.share(3), None);
        assert_eq!(Time::Endless.share(3), Some(super::super::SLICE));
        let after = Time::Endless.after(Some(HOUR), Went::ToItsEnd, HOUR);
        assert_eq!(after, Time::Endless);
    }

    /// The names searched, in order, each with its share in minutes, `went` saying how each goes.
    fn searched(jobs: &[&str], time: Time, mut went: impl FnMut(&str) -> Went) -> Vec<String> {
        let shared = Shared::new(super::super::Searched::default(), 1, true);
        let mut said = Vec::new();
        turns(jobs, time, &shared, |job, share| {
            let share = share.unwrap_or_default().as_secs() / 60;
            said.push(format!("{job} {share}"));
            went(job)
        });
        said
    }

    #[test]
    fn the_properties_go_on_past_one_that_ended_until_the_time_is_spent() {
        let found_b = |job: &str| {
            if job == "b" {
                Went::Over
            } else {
                Went::ToItsEnd
            }
        };
        // b's 20 minutes go to c, which takes 40; none is left to search again with.
        let jobs = ["a", "b", "c"];
        assert_eq!(
            searched(&jobs, left(HOUR), found_b),
            ["a 20", "b 20", "c 39"]
        );
        // b was the last: its time goes back to a.
        let jobs = ["a", "b"];
        assert_eq!(
            searched(&jobs, left(HOUR), found_b),
            ["a 30", "b 30", "a 29"]
        );
        assert_eq!(searched(&jobs, Time::Counted, found_b), ["a 0", "b 0"]);
        // Without an end, the one that failed isn't searched again.
        let mut rounds = 0;
        let twice = searched(&jobs, Time::Endless, |job| {
            rounds += usize::from(job == "a");
            if rounds == 2 {
                Went::Over
            } else {
                found_b(job)
            }
        });
        assert_eq!(twice, ["a 1", "b 1", "a 1"]);
    }
}
