//! `.in_zones(…)` on `date_times::<DateTime>()`, date-times placed in zones (decisions 81 and 91,
//! E24): a date-time, then a zone, as `jiff::ZonedDateTime`. In a region zone, about one try in
//! five is an edge instead: one of the zone's transitions whose every edge falls in the range,
//! found from the zone's rules as the run draws it, never from a list, nearest the anchor first,
//! then a second, an hour or a day before or after it. A wall time the zone skips moves later by
//! the gap; one it repeats takes the earlier offset, or, as a choice drawn at random, the later.

use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;

use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, Offset, TimeZone};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};

use super::date_times::DateTimes;
use super::stamps::{Stamped, Stamps};
use crate::calendar::{self, ANCHOR, Day, EDGE_SHARE, Time};
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, IntoDomain, Source, Writes};

/// A zone `.in_zones(…)` places a date-time in: a fixed offset, `jiff::tz::Offset`, and with the
/// `zones` feature a region zone, `jiff::tz::TimeZone`. Sealed: proptastic places its own.
pub trait Zone: sealed::Placed {}

pub(crate) mod sealed {
    use jiff::tz::TimeZone;

    /// A zone as jiff's [`TimeZone`].
    pub trait Placed {
        fn time_zone(&self) -> TimeZone;
    }
}

impl Zone for Offset {}

impl sealed::Placed for Offset {
    fn time_zone(&self) -> TimeZone {
        TimeZone::fixed(*self)
    }
}

/// How far from a transition an edge is, the nearest first: a second, an hour and a day, each
/// before and after it (the contract's `calendar.zoneEdgeSeconds`).
pub(crate) const WIDTHS: [i64; 6] = [-1, 1, -3_600, 3_600, -86_400, 86_400];

/// The first day a zoned date-time is drawn on, and the last: the days jiff's timestamps hold,
/// with room for a zone's offset, a transition's search two days around the range, and a day's
/// edge either side.
const DAYS: (Day, Day) = (Day::of(-9_999, 1, 7), Day::of(9_999, 12, 25));

/// Whether `zone`'s offset can change: a region zone's, not UTC's or a fixed offset's.
pub(crate) fn is_region(zone: &TimeZone) -> bool {
    zone.following(Timestamp::MIN).next().is_some()
}

impl DateTimes<DateTime> {
    /// Each date-time placed in a zone drawn from `zones`, after it, a `jiff::ZonedDateTime`:
    /// `.in_zones(offsets::<Offset>())`, the same on every machine, or, with the `zones` feature,
    /// `.in_zones(zones())`, whose transitions are edges. A wall time the zone skips moves later by
    /// the gap; one it repeats takes the earlier offset, or the later as a choice. Provisional
    /// (decisions 83 and 91): how a skipped or repeated wall time is drawn may change in a minor
    /// release.
    ///
    /// # Examples
    ///
    /// ```
    /// # #[cfg(feature = "jiff")] {
    /// use jiff::civil::DateTime;
    /// use jiff::tz::Offset;
    /// use proptastic::{date_times, for_all, offsets};
    ///
    /// for_all(date_times::<DateTime>().in_zones(offsets::<Offset>()))
    ///     .id("a_zoned_time_keeps_its_offset")
    ///     .check(|at| assert_eq!(at.offset(), at.time_zone().to_offset(at.timestamp())));
    /// # }
    /// ```
    #[track_caller]
    pub fn in_zones<Z: Zone, I: IntoDomain<Z>>(self, zones: I) -> InZones<I::Domain, Z> {
        InZones::new(self.stamps, zones.into_domain())
    }
}

/// Date-times placed in zones: made by [`DateTimes::in_zones`].
#[cfg_attr(docsrs, doc(cfg(feature = "jiff")))]
pub struct InZones<D, Z> {
    times: Stamps,
    zones: D,
    /// The first wall time drawn and the last, which every edge falls within.
    walls: (calendar::DateTime, calendar::DateTime),
    /// Each region zone's transitions whose every edge falls in the range, nearest the anchor
    /// first, found the first time the zone is drawn.
    transitions: Rc<RefCell<Transitions>>,
    of: PhantomData<fn() -> Z>,
}

/// Each zone drawn so far, with its transitions whose every edge falls in the range.
type Transitions = Vec<(TimeZone, Rc<[Timestamp]>)>;

// By hand, as a derive would ask `Z` to be `Clone` too.
impl<D: Clone, Z> Clone for InZones<D, Z> {
    fn clone(&self) -> Self {
        Self {
            times: self.times.clone(),
            zones: self.zones.clone(),
            walls: self.walls,
            transitions: Rc::clone(&self.transitions),
            of: PhantomData,
        }
    }
}

impl<D, Z: Zone> InZones<D, Z> {
    #[track_caller]
    fn new(times: Stamps, zones: D) -> Self {
        let walls = times.walls();
        let held = DAYS.0..=DAYS.1;
        let bound = if !held.contains(&walls.0.day) {
            Some(".at_least(date(-9999, 1, 7).at(0, 0, 0, 0))")
        } else if !held.contains(&walls.1.day) {
            Some(".at_most(date(9999, 12, 25).at(0, 0, 0, 0))")
        } else {
            None
        };
        if let Some(bound) = bound {
            panic!(
                "proptastic: {}.in_zones(…) reaches days a zoned date-time can't hold with its \
                 zone's offset: it draws from {} to {}.\nBound it within {} and {}, as in \
                 {bound}.",
                times.said(),
                walls.0,
                walls.1,
                DAYS.0,
                DAYS.1,
            );
        }
        Self {
            times,
            zones,
            walls,
            transitions: Rc::default(),
            of: PhantomData,
        }
    }

    /// `zone`'s transitions whose every edge falls in the range, nearest the anchor first: none
    /// on a grid, as a second either side of a transition is off it.
    fn edges_of(&self, zone: &TimeZone) -> Rc<[Timestamp]> {
        if self.times.on_grid() {
            return Rc::from([]);
        }
        let mut known = self.transitions.borrow_mut();
        if let Some((_, edges)) = known.iter().find(|(known, _)| known == zone) {
            return Rc::clone(edges);
        }
        let edges: Rc<[Timestamp]> = Rc::from(self.within(zone));
        known.push((zone.clone(), Rc::clone(&edges)));
        edges
    }

    /// `zone`'s transitions, the instants its offset changes, whose every edge falls in the
    /// range, nearest the anchor first, the earlier of two as near.
    fn within(&self, zone: &TimeZone) -> Vec<Timestamp> {
        let (earliest, latest) = self.walls;
        // A transition whose edges are all in the range is within a day and an offset, at most
        // 26 hours, of it: two days either side finds every one.
        let from = instant(earliest.day.plus(-2), earliest.time);
        let to = instant(latest.day.plus(2), latest.time);
        let mut found: Vec<Timestamp> = zone
            .following(from)
            .map(|transition| transition.timestamp())
            .take_while(|&at| at < to)
            .filter(|&at| offset_changes(zone, at))
            .filter(|&at| {
                WIDTHS
                    .iter()
                    .all(|&width| self.in_range(wall(zone, at + seconds(width))))
            })
            .collect();
        let anchor = instant(ANCHOR, Time(0));
        found.sort_by_key(|&at| (at.duration_since(anchor).abs(), at));
        found
    }

    fn in_range(&self, wall: calendar::DateTime) -> bool {
        (self.walls.0..=self.walls.1).contains(&wall)
    }

    /// The choices the plain path draws `edge` from: its wall time, the zone as `zone_choices`
    /// drew it, no edge, then the later offset where the zone repeats the wall time.
    fn plain_choices_of(&self, edge: &ZonedDateTime, zone_choices: Vec<u64>) -> Option<Vec<u64>> {
        let wall = self.times.plain_choices_at(stamp(edge.datetime()))?;
        let placed = wall.into_iter().chain(zone_choices).chain([0]);
        let earlier = placed_earlier(edge.datetime(), edge.time_zone());
        if earlier.timestamp() == edge.timestamp() {
            Some(placed.collect())
        } else {
            Some(placed.chain([1]).collect())
        }
    }
}

impl<D: Domain<Z>, Z: Zone> Domain<ZonedDateTime> for InZones<D, Z> {
    /// A date-time, then a zone; in a region zone, about one try in five a transition's edge,
    /// else the date-time placed there, a repeated wall time at its later offset as a choice.
    fn draw(&self, source: &mut Source) -> ZonedDateTime {
        let mark = source.mark();
        let local = civil(self.times.draw_at(source));
        let zone_mark = source.mark();
        let zone = source.draw(&self.zones).time_zone();
        if !is_region(&zone) {
            return placed_earlier(local, &zone);
        }
        source.drew_region_zone();
        let edges = self.edges_of(&zone);
        let zone_choices = source.since(zone_mark);
        if !edges.is_empty() && source.edge(EDGE_SHARE) {
            let at = edges[source.even(edges.len() as u64 - 1) as usize];
            let width = WIDTHS[source.even(WIDTHS.len() as u64 - 1) as usize];
            let edge = (at + seconds(width)).to_zoned_datetime(zone);
            source.plainly(
                mark,
                self,
                &edge,
                self.plain_choices_of(&edge, zone_choices),
            );
            return edge;
        }
        let ambiguous = zone.to_ambiguous_zoned_datetime(local);
        let repeated = matches!(ambiguous.offset(), AmbiguousOffset::Fold { .. });
        if repeated && source.flag(0.5) {
            held(ambiguous.later())
        } else {
            held(ambiguous.compatible())
        }
    }
}

impl<D: Domain<Z>, Z: Zone> Writes<ZonedDateTime> for InZones<D, Z> {
    writes_by_type!(self, ZonedDateTime);
}

/// Whether `zone`'s offset at `at` isn't the one just before: a transition where only the
/// abbreviation or the summer-time flag changes isn't one.
fn offset_changes(zone: &TimeZone, at: Timestamp) -> bool {
    zone.to_offset(at) != zone.to_offset(at - SignedDuration::from_nanos(1))
}

/// `local` in `zone`, a skipped wall time moved later by the gap, a repeated one at the earlier
/// offset.
fn placed_earlier(local: DateTime, zone: &TimeZone) -> ZonedDateTime {
    held(zone.to_ambiguous_zoned_datetime(local).compatible())
}

/// A zoned date-time within the days [`DAYS`] holds, which jiff always places.
fn held(placed: Result<ZonedDateTime, jiff::Error>) -> ZonedDateTime {
    #[expect(
        clippy::expect_used,
        reason = "a date-time within DAYS has an instant in any zone"
    )]
    placed.expect("within jiff's range")
}

fn seconds(seconds: i64) -> SignedDuration {
    SignedDuration::from_secs(seconds)
}

/// The instant `time` into `day` in UTC.
fn instant(day: Day, time: Time) -> Timestamp {
    Timestamp::of_day_and_nanos(day.0, time.0)
}

/// The wall time `at` is in `zone`.
fn wall(zone: &TimeZone, at: Timestamp) -> calendar::DateTime {
    stamp(zone.to_datetime(at))
}

/// jiff's date-time as the calendar's.
fn stamp(at: DateTime) -> calendar::DateTime {
    let (day, nanos) = at.day_and_nanos();
    calendar::DateTime {
        day: Day(day),
        time: Time(nanos),
    }
}

/// The calendar's date-time as jiff's.
fn civil(at: calendar::DateTime) -> DateTime {
    DateTime::of_day_and_nanos(at.day.0, at.time.0)
}

#[cfg(test)]
mod tests;
