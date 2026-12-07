//! [`AllowedDays`], the days a date domain draws from, each by its index (decision 79).

use super::Day;

/// The days a date domain draws from, each by its index, earliest first: every day of its range,
/// worked out from its ends, or the days `.excluding` and `.on` leave, listed once. A draw picks an
/// index, so no day is filtered away and no shrink leaves them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AllowedDays {
    /// Every day from the first to the last: a range may hold billions.
    Every { first: Day, last: Day },
    /// The days a refinement left, at most 100,000, in order.
    Listed(Vec<Day>),
}

impl AllowedDays {
    /// The days from `min` to `max` that `allowed` keeps; none if it keeps none.
    pub(crate) fn listed(min: Day, max: Day, allowed: impl Fn(Day) -> bool) -> Self {
        let days = (min.0..=max.0).map(Day).filter(|&day| allowed(day));
        Self::Listed(days.collect())
    }

    /// How many days there are.
    pub(crate) fn count(&self) -> u64 {
        match self {
            Self::Every { first, last } => (last.0 - first.0 + 1) as u64,
            Self::Listed(days) => days.len() as u64,
        }
    }

    /// The day at `index`, from 0 to [`count`](Self::count) less 1.
    pub(crate) fn at(&self, index: u64) -> Day {
        match self {
            Self::Every { first, .. } => first.plus(index as i64),
            Self::Listed(days) => days[index as usize],
        }
    }

    /// The index of the day nearest `day`, the earlier of two as near.
    pub(crate) fn nearest(&self, day: Day) -> u64 {
        match self {
            Self::Every { first, last } => (day.clamp(*first, *last).0 - first.0) as u64,
            Self::Listed(days) => {
                let after = match days.binary_search(&day) {
                    Ok(found) => return found as u64,
                    Err(after) => after,
                };
                let Some(later) = days.get(after) else {
                    return days.len() as u64 - 1;
                };
                let Some(sooner) = after.checked_sub(1).map(|before| days[before]) else {
                    return 0;
                };
                if later.0 - day.0 < day.0 - sooner.0 {
                    after as u64
                } else {
                    after as u64 - 1
                }
            }
        }
    }

    /// Whether `day` is one of them.
    pub(crate) fn has(&self, day: Day) -> bool {
        match self {
            Self::Every { first, last } => (*first..=*last).contains(&day),
            Self::Listed(days) => days.binary_search(&day).is_ok(),
        }
    }

    /// The first day.
    pub(crate) fn first(&self) -> Day {
        self.at(0)
    }

    /// The last day.
    pub(crate) fn last(&self) -> Day {
        self.at(self.count() - 1)
    }
}
