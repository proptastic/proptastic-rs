//! The `zones` module (decisions 91 and 135), behind the feature of that name: region zones, as
//! `jiff::tz::TimeZone`s, whose offsets change. `zones()` draws them from the contract's list,
//! `calendar.zones`, UTC first, so a counterexample shrinks toward UTC; in
//! `date_times::<DateTime>().in_zones(zones())`, a zone's transitions are edges.
//!
//! The rules always come from jiff's bundled copy of the tz database, the `jiff-tzdb` crate read
//! through `TimeZoneDatabase::bundled()`, never the system's: so the version a failure names, in
//! its `tzdb` fact and its counterexample file's `tzdb=` line, is the copy its zones were drawn
//! from, and `Cargo.lock` pins it. A `cargo update` that moves `jiff-tzdb` may change the values a
//! seed draws in a region zone, as a JDK update does in Java; fixed offsets,
//! [`offsets`](crate::offsets), never change. A counterexample saved under one version and
//! replayed under another says so.
//!
//! ```
//! use jiff::civil::DateTime;
//! use proptastic::zones::zones;
//! use proptastic::{date_times, for_all};
//!
//! for_all(date_times::<DateTime>().in_zones(zones()))
//!     .id("a_zoned_time_is_its_wall_time")
//!     .check(|at| assert_eq!(at.time_zone().to_datetime(at.timestamp()), at.datetime()));
//! ```
//!
//! `in_zones` is provisional (decision 83): how a wall time a region zone skips or repeats is
//! drawn may change in a minor release.

use std::rc::Rc;

use jiff::ZonedDateTime;
use jiff::civil::DateTime;
use jiff::tz::{TimeZone, TimeZoneDatabase};

use crate::arbitrary::{Arbitrary, ByType};
use crate::domains::{Placed, Zone, is_region};
use crate::form::Form;
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes};

/// The zones, as the contract's `calendar.zones` lists them: UTC; zones whose summer and winter
/// offsets differ by an hour, half an hour, or where standard time is the summer's (Dublin);
/// zones that aren't a whole hour from UTC; zones whose rules changed lately (Mexico City,
/// Apia, Casablanca); and a zone where some days had no midnight, as summer time began at it (Sao
/// Paulo, decision 153).
pub(crate) const ZONES: [&str; 13] = [
    "UTC",
    "Europe/London",
    "America/New_York",
    "Europe/Dublin",
    "Australia/Lord_Howe",
    "America/St_Johns",
    "Pacific/Chatham",
    "Asia/Kolkata",
    "Asia/Kathmandu",
    "America/Mexico_City",
    "Pacific/Apia",
    "Africa/Casablanca",
    "America/Sao_Paulo",
];

/// The version of the tz database the zones' rules come from, `2026f`: the bundled copy's, which
/// the project's `Cargo.lock` pins.
pub(crate) fn tzdb() -> &'static str {
    jiff_tzdb::VERSION
}

/// The zone `name` from the bundled tz database.
pub(crate) fn bundled(name: &str) -> TimeZone {
    #[expect(
        clippy::expect_used,
        reason = "the bundled database holds every zone in the contract's list, as a test checks"
    )]
    TimeZoneDatabase::bundled()
        .get(name)
        .expect("a zone in the bundled tz database")
}

/// Region zones from the contract's list, `calendar.zones`, UTC first, so a counterexample shrinks
/// toward UTC: zones with summer time an hour, half an hour, or, as Dublin's rules say, the
/// winter's way round; zones that aren't a whole hour from UTC; and zones whose rules changed
/// lately. Their rules are jiff's bundled copy of the tz database, never the system's. In
/// `date_times::<DateTime>().in_zones(zones())`, a zone's transitions are edges, and a failure
/// names the database's version.
///
/// ```
/// use proptastic::for_all;
/// use proptastic::zones::zones;
///
/// for_all(zones())
///     .id("a_zone_has_a_name")
///     .check(|zone| assert!(zone.iana_name().is_some()));
/// ```
pub fn zones() -> Zones {
    Zones {
        zones: ZONES.iter().map(|name| bundled(name)).collect(),
    }
}

/// Region zones: made by [`zones`].
#[derive(Debug, Clone)]
pub struct Zones {
    zones: Rc<[TimeZone]>,
}

impl Domain<TimeZone> for Zones {
    /// One of the list, the first the simplest.
    fn draw(&self, source: &mut Source) -> TimeZone {
        let zone = self.zones[source.choice(self.zones.len() as u64 - 1) as usize].clone();
        if is_region(&zone) {
            source.drew_region_zone();
        }
        zone
    }

    /// Its place in the list.
    fn plain_choices(&self, zone: &TimeZone) -> Option<Vec<u64>> {
        let place = self.zones.iter().position(|listed| listed == zone)?;
        Some(vec![place as u64])
    }
}

impl Writes<TimeZone> for Zones {
    writes_by_type!(self, TimeZone);
}

impl Zone for TimeZone {}

impl Placed for TimeZone {
    fn time_zone(&self) -> TimeZone {
        self.clone()
    }
}

/// As [`zones`] draws them: one of the contract's list.
impl Arbitrary for TimeZone {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        zones().draw(source)
    }
}

/// `TimeZone::get("Europe/London").unwrap()`, `TimeZone::UTC`, or a fixed offset,
/// `TimeZone::fixed(Offset::constant(5))`; shown by its name, `Europe/London`, or its offset.
impl SourceForm for TimeZone {
    fn source_form(&self) -> Option<Form> {
        if *self == TimeZone::UTC {
            return Some(Form::text("TimeZone::UTC".to_string()));
        }
        if let Some(name) = self.iana_name() {
            return Some(Form::text(format!(
                "TimeZone::get({}).unwrap()",
                crate::source_form::quoted(name)
            )));
        }
        let offset = self.to_fixed_offset().ok()?;
        let written = offset.source_form();
        written.map(|offset| Form::call("TimeZone::fixed(", vec![offset], ")"))
    }

    fn shown(&self) -> Form {
        match (self.iana_name(), self.to_fixed_offset()) {
            (Some(name), _) => Form::text(name.to_string()),
            (None, Ok(offset)) => Form::text(crate::calendar::offset_text(offset.seconds())),
            (None, Err(_)) => Form::text(format!("{self:?}")),
        }
    }
}

/// As `date_times::<DateTime>().in_zones(zones())` draws them: from 1900 to 2100, in the
/// contract's zones.
impl Arbitrary for ZonedDateTime {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        crate::date_times::<DateTime>()
            .in_zones(zones())
            .draw(source)
    }
}

#[cfg(test)]
mod tests;
