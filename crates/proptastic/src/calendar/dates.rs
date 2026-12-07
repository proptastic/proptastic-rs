//! [`Days`], what every date domain draws by: the days in its range that its refinements allow,
//! each by its index from the anchor's, and about one try in five a calendar edge (decisions 79 and
//! 80). A crate's date domain converts what this draws.

use std::collections::HashMap;
use std::rc::Rc;

use super::{ANCHOR, AllowedDays, Day, EARLIEST, EDGE_SHARE, LATEST, edges};
use crate::domains::Whole;
use crate::{Domain, Source};

/// The most days a refined domain's range spans: as many as `.exhaustively()` runs at most.
const MOST_DAYS: u64 = crate::exhaustive::MOST as u64;

/// A signed number's key, as [`Whole`] orders them: the top bit flipped, so the least is 0.
const SIGN: u128 = 1 << 127;

/// Days a refinement leaves out: true for each day it leaves out.
pub(crate) type Leave = Rc<dyn Fn(Day) -> bool>;

/// The days a date domain draws from, and how: made once, when the domain is.
#[derive(Clone)]
pub(crate) struct Days {
    days: Rc<AllowedDays>,
    /// Each edge class's members, nearest the anchor first.
    edges: Rc<Vec<Vec<Day>>>,
    /// Each day that's an edge, with its choices as one: its class's, then its own, the first
    /// class it's in.
    as_edges: Rc<HashMap<Day, [u64; 3]>>,
    /// Each draw's offset from the anchor's index, from 0 outwards.
    offsets: Whole,
    /// The index of the allowed day nearest the anchor.
    anchor: u64,
    /// The first and last days of its range, allowed or not.
    #[cfg_attr(
        not(all(feature = "serials", feature = "jiff")),
        allow(dead_code, reason = "only a serial domain reads a range's bounds")
    )]
    bounds: (Day, Day),
}

impl Days {
    /// The days from `low` to `high` that none of `leaving` leaves out, a domain written as
    /// `said`. A bound not said is the window's end, or a window's length past the other bound
    /// where it has left the window, within `limits`, the first and last days the type holds: so
    /// `dates().at_least(2200-01-01)` still draws. Refused with no day, or listing more than
    /// `.exhaustively()` runs.
    #[track_caller]
    pub(crate) fn new(
        said: &str,
        (low, high): (Option<Day>, Option<Day>),
        leaving: &[Leave],
        limits: (Day, Day),
    ) -> Self {
        let past = |bound: Day, direction: i64| {
            bound
                .plus(direction * (LATEST.0 - EARLIEST.0))
                .clamp(limits.0, limits.1)
        };
        let min = low.unwrap_or(match high {
            Some(high) if high < EARLIEST => past(high, -1),
            _ => EARLIEST,
        });
        let max = high.unwrap_or(match low {
            Some(low) if low > LATEST => past(low, 1),
            _ => LATEST,
        });
        let days = allowed(said, min, max, leaving);
        Self::drawing(days, (min, max))
    }

    /// What a draw needs, worked out from the allowed days.
    fn drawing(days: AllowedDays, bounds: (Day, Day)) -> Self {
        let anchor = days.nearest(ANCHOR);
        let below = -(anchor as i64);
        let above = (days.count() - 1 - anchor) as i64;
        let offsets = Whole::new(key(below), key(above), SIGN);
        let edges = edges::of(&days, ANCHOR);
        let mut as_edges = HashMap::new();
        for (class, members) in edges.iter().enumerate() {
            for (member, &day) in members.iter().enumerate() {
                as_edges
                    .entry(day)
                    .or_insert([1, class as u64, member as u64]);
            }
        }
        Self {
            days: Rc::new(days),
            edges: Rc::new(edges),
            as_edges: Rc::new(as_edges),
            offsets,
            anchor,
            bounds,
        }
    }

    /// The first and last days it draws.
    pub(crate) fn range(&self) -> (Day, Day) {
        (self.days.first(), self.days.last())
    }

    /// The first and last days of its range, allowed or not.
    #[cfg(all(feature = "serials", feature = "jiff"))]
    pub(crate) fn bounds(&self) -> (Day, Day) {
        self.bounds
    }
}

/// The allowed days from `min` to `max`, refused when there are none, or a refined range is wider
/// than `.exhaustively()` runs.
#[track_caller]
fn allowed(said: &str, min: Day, max: Day, leaving: &[Leave]) -> AllowedDays {
    if min > max {
        panic!(
            "proptastic: {said} has no values, because {min} is after {max}.\nSwap the bounds, or \
             drop one."
        );
    }
    if leaving.is_empty() {
        return AllowedDays::Every {
            first: min,
            last: max,
        };
    }
    if (max.0 - min.0) as u64 + 1 > MOST_DAYS {
        panic!(
            "proptastic: {said} lists the days it draws from, but its range has more than \
             100,000: bound it within 100,000 days"
        );
    }
    let days = AllowedDays::listed(min, max, |day| !leaving.iter().any(|leave| leave(day)));
    if days.count() == 0 {
        panic!("proptastic: {said} leaves no day to draw between {min} and {max}");
    }
    days
}

/// A signed offset's key.
fn key(offset: i64) -> u128 {
    (i128::from(offset) as u128) ^ SIGN
}

impl Domain<Day> for Days {
    /// Whether it's an edge; an edge's class and its member; else its offset from the anchor,
    /// each as likely as another, as the calendar's edges are its own.
    fn draw(&self, source: &mut Source) -> Day {
        let mark = source.mark();
        if source.edge(EDGE_SHARE) {
            let members = &self.edges[source.even(self.edges.len() as u64 - 1) as usize];
            let day = members[source.even(members.len() as u64 - 1) as usize];
            source.plainly(mark, self, &day, self.plain_choices(&day));
            return day;
        }
        let offset = ((self.offsets.evenly(source) ^ SIGN) as i128) as i64;
        let day = self.days.at((self.anchor as i64 + offset) as u64);
        let edge = self.as_edges.get(&day).map(|choices| choices.to_vec());
        source.as_edge(mark, self, &day, edge);
        day
    }

    /// No edge, then the day's offset from the anchor among the allowed days.
    fn plain_choices(&self, day: &Day) -> Option<Vec<u64>> {
        let index = self.days.nearest(*day);
        if self.days.at(index) != *day {
            return None;
        }
        let offset = self
            .offsets
            .choices_of(key(index as i64 - self.anchor as i64));
        offset.map(|offset| [0].into_iter().chain(offset).collect())
    }
}

#[cfg(test)]
mod tests;
