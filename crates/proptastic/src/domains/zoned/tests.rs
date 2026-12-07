use jiff::civil::{DateTime, date};
use jiff::tz::Offset;

use super::*;
use crate::attempt::{Outcome, caught};
use crate::domains::replayed;
use crate::{date_times, offsets};

/// The message `.in_zones(…)` on the date-times `build` makes is refused with.
fn refused(build: impl FnOnce() -> DateTimes<DateTime>) -> String {
    match caught(|| build().in_zones(offsets::<Offset>())) {
        Err(Outcome::Failed(failure)) => failure.message,
        _ => panic!("not refused"),
    }
}

#[test]
fn the_edge_widths_are_the_contract_s() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let widths: Vec<i64> = contract["calendar"]["zoneEdgeSeconds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|width| width.as_i64().unwrap())
        .collect();
    assert_eq!(WIDTHS.to_vec(), widths);
}

/// What Java's `dateTimes().inZones(offsets())` draws from each text's choices, printed by Java's
/// edition: the date-time, then the offset, with no edge of its own and no tz database.
#[test]
fn a_date_time_in_a_fixed_offset_draws_as_java_s_edition_does_and_is_no_region() {
    let fixed = date_times::<DateTime>().in_zones(offsets::<Offset>());
    for (choices, java) in [
        ("", "2001-01-01T00:00:00+00:00[UTC]"),
        ("0 0 0 0 0 1", "2001-01-01T00:00:00+00:01[+00:01]"),
        ("0 0 3600 0 0 2160", "2001-01-01T01:00:00-18:00[-18:00]"),
    ] {
        let mut source = Source::replay(&crate::Choices::parse(choices).unwrap());
        let at = source.draw(&fixed);
        assert_eq!(at.to_string(), java, "{choices}");
        assert!(!source.drew_region_zones());
        assert!(!is_region(at.time_zone()));
    }
}

#[test]
fn days_a_zoned_date_time_cant_hold_are_refused() {
    let earliest = || date_times().at_least(date(-9_999, 1, 6).at(23, 0, 0, 0));
    assert_eq!(
        refused(earliest),
        "proptastic: date_times::<DateTime>().at_least(-009999-01-06T23:00:00).in_zones(…) reaches \
         days a zoned date-time can't hold with its zone's offset: it draws from \
         -9999-01-06T23:00 to 2100-12-31T23:59:59.999999999.\nBound it within -9999-01-07 and \
         9999-12-25, as in .at_least(date(-9999, 1, 7).at(0, 0, 0, 0))."
    );
    let latest = || date_times().at_most(date(9_999, 12, 26).at(0, 0, 0, 0));
    assert!(refused(latest).ends_with(
        "it draws from 1900-01-01T00:00 to 9999-12-26T00:00.\nBound it within -9999-01-07 and \
         9999-12-25, as in .at_most(date(9999, 12, 25).at(0, 0, 0, 0))."
    ));
    let first = date(-9_999, 1, 7).at(0, 0, 0, 0);
    let last = date(9_999, 12, 25).at(23, 59, 59, 999_999_999);
    let widest = date_times().at_least(first).at_most(last);
    // The farthest day from the anchor, at its midnight, 18 hours east: the earliest instant.
    let (at, _) = replayed(
        widest.in_zones(offsets::<Offset>()),
        &format!("0 {} 0 0 1 8", u64::MAX),
    );
    assert_eq!(at.to_string(), "-009999-01-07T00:00:00+18:00[+18:00]");
}

#[cfg(feature = "zones")]
mod region {
    use std::time::Duration;

    use jiff::civil::{DateTime, date};

    use super::super::*;
    use crate::date_times;
    use crate::domains::replayed;
    use crate::zones::{ZONES, Zones, bundled, zones};

    /// The date-times from `from` to `to`, placed in the contract's zones.
    fn between(from: DateTime, to: DateTime) -> InZones<Zones, TimeZone> {
        date_times::<DateTime>()
            .at_least(from)
            .at_most(to)
            .in_zones(zones())
    }

    /// Java's `ZonedDomain.within` for each zone and range, by reflection: how many transitions
    /// have every edge in the range, the nearest the anchor, the next, and the farthest. These
    /// zones' transitions are the same in Java's tzdb 2026e and jiff's 2026f.
    const JAVA: [&str; 16] = [
        "Europe/London 366 2000-10-29T01:00:00Z 2001-03-25T01:00:00Z 2100-10-31T01:00:00Z",
        "America/New_York 360 2000-10-29T06:00:00Z 2001-04-01T07:00:00Z 2100-11-07T06:00:00Z",
        "Europe/Dublin 352 2000-10-29T01:00:00Z 2001-03-25T01:00:00Z 2100-10-31T01:00:00Z",
        "Australia/Lord_Howe 240 2001-03-24T15:00:00Z 2000-08-26T15:30:00Z 2100-10-02T15:30:00Z",
        "America/St_Johns 363 2000-10-29T02:31:00Z 2001-04-01T03:31:00Z 2100-11-07T04:30:00Z",
        "Pacific/Chatham 254 2001-03-17T14:00:00Z 2000-09-30T14:00:00Z 2100-09-25T14:00:00Z",
        "Asia/Kolkata 5 1945-10-14T17:30:00Z 1942-08-31T18:30:00Z 1905-12-31T18:38:50Z",
        "Asia/Kathmandu 2 1985-12-31T18:30:00Z 1919-12-31T18:18:44Z 1919-12-31T18:18:44Z",
        "America/Mexico_City 68 2000-10-29T07:00:00Z 2001-05-06T08:00:00Z 1922-01-01T07:00:00Z",
        "Pacific/Apia 25 2010-09-26T11:00:00Z 2011-04-02T14:00:00Z 1911-01-01T11:26:56Z",
        "Africa/Casablanca 71 2008-06-01T00:00:00Z 2008-08-31T23:00:00Z 1913-10-26T00:30:20Z",
        // Sao Paulo's summer time began at midnight, so its nearest are February 2001's end of it
        // and October 2000's start (decision 153): jiff's, until Java's half prints its own.
        "America/Sao_Paulo 91 2001-02-18T02:00:00Z 2000-10-08T03:00:00Z 1914-01-01T03:06:28Z",
        // Apia skips 30 December 2011, from -10:00 to +14:00.
        "2011-12 Pacific/Apia 1 2011-12-30T10:00:00Z",
        // London's 27 October 1968 changes the summer-time flag, not the offset: no transition.
        "1968 Europe/London 0",
        "1968 America/New_York 1 1968-10-27T06:00:00Z",
        "1968 America/St_Johns 1 1968-10-27T04:30:00Z",
    ];

    /// What [`JAVA`] says of `zone`'s transitions: its count, nearest, next and farthest.
    fn summary(edges: &[Timestamp]) -> String {
        match edges {
            [] => "0".to_string(),
            [only] => format!("1 {only}"),
            [first, second, ..] => {
                let last = edges[edges.len() - 1];
                format!("{} {first} {second} {last}", edges.len())
            }
        }
    }

    #[test]
    fn each_zone_s_transitions_are_java_s_nearest_the_anchor_first() {
        let window = date_times::<DateTime>().in_zones(zones());
        for (zone, java) in ZONES[1..].iter().zip(JAVA) {
            let edges = window.edges_of(&bundled(zone));
            assert_eq!(format!("{zone} {}", summary(&edges)), java);
        }
        assert!(window.edges_of(&TimeZone::UTC).is_empty());
        let apia = between(
            date(2011, 12, 1).at(0, 0, 0, 0),
            date(2012, 1, 31).at(0, 0, 0, 0),
        );
        let autumn_1968 = between(
            date(1968, 9, 1).at(0, 0, 0, 0),
            date(1968, 12, 31).at(0, 0, 0, 0),
        );
        let ranged = [
            ("2011-12", &apia, "Pacific/Apia"),
            ("1968", &autumn_1968, "Europe/London"),
            ("1968", &autumn_1968, "America/New_York"),
            ("1968", &autumn_1968, "America/St_Johns"),
        ];
        for ((range, domain, zone), java) in ranged.into_iter().zip(&JAVA[12..]) {
            let edges = domain.edges_of(&bundled(zone));
            assert_eq!(format!("{range} {zone} {}", summary(&edges)), *java);
        }
    }

    /// A transition counts only when all six of its edges are wall times in the range: Apia's of
    /// 30 December 2011 at 10:00Z has a day before it at 00:00 on the 29th, at -10:00, and a day
    /// after it at midnight on 1 January, at +14:00, so a range keeps it only from the one to the
    /// other.
    #[test]
    fn a_transition_counts_only_when_every_edge_is_in_the_range() {
        let apia = bundled("Pacific/Apia");
        let from = date(2011, 12, 1).at(0, 0, 0, 0);
        let short = between(from, date(2011, 12, 31).at(23, 59, 59, 999_999_999));
        assert!(short.edges_of(&apia).is_empty());
        let long = between(from, date(2012, 1, 1).at(0, 0, 0, 0));
        assert_eq!(long.edges_of(&apia).len(), 1);
        let to = date(2012, 1, 31).at(0, 0, 0, 0);
        let late = between(date(2011, 12, 29).at(0, 0, 0, 0), to);
        assert_eq!(late.edges_of(&apia).len(), 1);
        let later = between(date(2011, 12, 29).at(0, 0, 0, 1), to);
        assert!(later.edges_of(&apia).is_empty());
    }

    #[test]
    fn a_zone_s_transitions_are_found_once_and_shared_by_a_clone() {
        let window = date_times::<DateTime>().in_zones(zones());
        let london = bundled("Europe/London");
        let found = window.edges_of(&london);
        let copy = window.clone();
        assert!(Rc::ptr_eq(&found, &copy.edges_of(&london)));
        assert_eq!(window.transitions.borrow().len(), 1);
        let dublin = copy.edges_of(&bundled("Europe/Dublin"));
        assert_eq!(window.transitions.borrow().len(), 2);
        assert!(Rc::ptr_eq(
            &dublin,
            &window.edges_of(&bundled("Europe/Dublin"))
        ));
    }

    /// The widest range a zoned date-time holds finds its transitions to the end, the farthest
    /// at the first and last day's edges.
    #[test]
    fn the_widest_range_finds_transitions_to_its_ends() {
        let first = date(-9_999, 1, 7).at(0, 0, 0, 0);
        let last = date(9_999, 12, 25).at(23, 59, 59, 999_999_999);
        let widest = date_times::<DateTime>()
            .at_least(first)
            .at_most(last)
            .in_zones(zones());
        let edges = widest.edges_of(&bundled("America/New_York"));
        let farthest = edges[edges.len() - 1];
        assert_eq!(farthest.to_string(), "9999-11-07T06:00:00Z");
        let (at, _) = replayed(&widest, &format!("0 {} 0 0 2 0", u64::MAX));
        assert_eq!(
            at.to_string(),
            "-009999-01-07T00:00:00-04:56[America/New_York]"
        );
    }

    /// On a grid, `.every(…)`, no transition is an edge, as a second either side of one is off
    /// it: no edge's choice is drawn.
    #[test]
    fn on_a_grid_there_are_no_transition_edges() {
        let grid = date_times::<DateTime>()
            .every(Duration::from_secs(3_600))
            .in_zones(zones());
        assert!(grid.edges_of(&bundled("Europe/London")).is_empty());
        let (at, choices) = replayed(&grid, "0 0 1 1 1 0 0");
        assert_eq!(at.to_string(), "2001-01-01T01:00:00+00:00[Europe/London]");
        assert_eq!(choices, "0/0 0/73413 1/23 1/12");
    }

    /// An edge's plain choices draw it by the plain path: its wall time, the zone, no edge, and
    /// the later offset where the zone repeats the wall time and the edge is at the later.
    #[test]
    fn an_edge_says_the_plain_choices_that_draw_it() {
        let window = date_times::<DateTime>().in_zones(zones());
        let earlier = "2000-10-29T01:59:59+01:00[Europe/London]"
            .parse::<ZonedDateTime>()
            .unwrap();
        let plain = window.plain_choices_of(&earlier, vec![1]).unwrap();
        assert_eq!(plain, [0, 128, 7_199, 0, 1, 0]);
        let later = "2000-10-29T01:00:01+00:00[Europe/London]"
            .parse::<ZonedDateTime>()
            .unwrap();
        let plain = window.plain_choices_of(&later, vec![1]).unwrap();
        assert_eq!(plain, [0, 128, 3_601, 0, 1, 0, 1]);
        let text: Vec<String> = plain.iter().map(u64::to_string).collect();
        assert_eq!(replayed(&window, &text.join(" ")).0, later);
        let outside = between(
            date(2026, 3, 1).at(0, 0, 0, 0),
            date(2026, 3, 2).at(0, 0, 0, 0),
        );
        assert_eq!(outside.plain_choices_of(&later, vec![1]), None);
    }
}
