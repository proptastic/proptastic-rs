use std::collections::HashMap;

use jiff::civil::{DateTime, date};
use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};
use proptastic_files::choices::Choices;
use proptastic_files::counterexamples;

use super::*;
use crate::domains::{InZones, Measure, replayed, sampled, shares_held};
use crate::settings::Settings;
use crate::{IntoDomain, any, date_times, elements, for_all, offsets};

/// The pinned contract's `calendar` section.
fn calendar() -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    contract["calendar"].clone()
}

#[test]
fn the_zones_are_the_contract_s_utc_first_each_from_the_bundled_database() {
    let listed: Vec<String> = calendar()["zones"]
        .as_array()
        .unwrap()
        .iter()
        .map(|zone| zone.as_str().unwrap().to_string())
        .collect();
    // Decision 153 adds Sao Paulo last with each edition's half, before the pinned list has it.
    let added = ["America/Sao_Paulo".to_string()];
    assert_eq!(ZONES.to_vec(), [listed, added.to_vec()].concat());
    let drawn = zones();
    assert_eq!(drawn.zones[0], TimeZone::UTC);
    assert_eq!(drawn.zones.len(), ZONES.len());
    for (zone, name) in drawn.zones.iter().zip(ZONES) {
        assert_eq!(zone.iana_name(), Some(name));
    }
}

#[test]
fn the_tzdb_is_the_bundled_copy_s_version() {
    assert_eq!(tzdb(), jiff_tzdb::VERSION);
    let (year, release) = tzdb().split_at(4);
    assert!(year.parse::<u32>().unwrap() >= 2026, "{}", tzdb());
    assert!(
        release.len() == 1 && release.chars().all(|c| c.is_ascii_lowercase()),
        "{}",
        tzdb()
    );
}

/// What `text`'s choices draw from `domain`, as `shown` writes it, and ` region` after it when a
/// value drawn was in a region zone.
fn drawn<T>(domain: impl IntoDomain<T>, text: &str, shown: impl Fn(T) -> String) -> String {
    let mut source = Source::replay(&Choices::parse(text).unwrap());
    let value = source.draw(domain);
    let region = if source.drew_region_zones() {
        " region"
    } else {
        ""
    };
    format!("{}{region}", shown(value))
}

/// The date-times from `from` to `to`, placed in the contract's zones.
fn between(from: DateTime, to: DateTime) -> InZones<Zones, TimeZone> {
    date_times::<DateTime>()
        .at_least(from)
        .at_most(to)
        .in_zones(zones())
}

/// An offset as Java's `ZoneOffset` writes it, `+05:45`, with its seconds where it has them, as a
/// zone's local mean time has, `+05:41:16`, which jiff's zoned text leaves out.
fn java_offset(offset: Offset) -> String {
    let seconds = offset.seconds();
    let sign = if seconds < 0 { '-' } else { '+' };
    let (hours, minutes, rest) = (
        seconds.abs() / 3_600,
        seconds.abs() / 60 % 60,
        seconds.abs() % 60,
    );
    let whole = format!("{sign}{hours:02}:{minutes:02}");
    if rest == 0 {
        whole
    } else {
        format!("{whole}:{rest:02}")
    }
}

/// A zoned date-time as the goldens print it: its wall time, its offset as Java writes it, and
/// its zone's name.
fn java_written(at: ZonedDateTime) -> String {
    let zone = at.time_zone().iana_name().unwrap_or_default().to_string();
    format!("{}{}[{zone}]", at.datetime(), java_offset(at.offset()))
}

/// A zoned date-time in a fixed offset as the goldens print it: Java names its zone by the
/// offset, `Z` for UTC.
fn java_fixed(at: ZonedDateTime) -> String {
    let zone = if at.offset() == Offset::UTC {
        "Z".to_string()
    } else {
        java_offset(at.offset())
    };
    format!("{}{}[{zone}]", at.datetime(), java_offset(at.offset()))
}

/// What Java's edition draws from the same choices, `java-goldens.txt`, printed by its
/// `ZonedDomain` and `ZoneDomain`: each zone at the anchor and its transitions' edges, a skipped
/// wall time moved later by the gap and a repeated one at either offset, around Apia's skipped
/// day, Dublin's negative summer time, Lord Howe's half hour and Casablanca's Ramadan; on a grid,
/// no edges; and fixed offsets, whose zone Java names by the offset, `[Z]` for UTC.
#[test]
fn a_zoned_date_time_draws_from_its_choices_as_java_s_edition_does() {
    let in_2026 = between(
        date(2026, 3, 1).at(0, 0, 0, 0),
        date(2026, 11, 30).at(0, 0, 0, 0),
    );
    let in_2019 = between(
        date(2019, 4, 1).at(0, 0, 0, 0),
        date(2019, 6, 30).at(0, 0, 0, 0),
    );
    let apia = between(
        date(2011, 12, 1).at(0, 0, 0, 0),
        date(2012, 1, 31).at(0, 0, 0, 0),
    );
    let all = date_times::<DateTime>().in_zones(zones());
    let grid = date_times::<DateTime>()
        .every(SignedDuration::from_hours(1))
        .in_zones(zones());
    let london = date_times::<DateTime>().in_zones(elements(vec![zone("Europe/London")]));
    let fixed = date_times::<DateTime>().in_zones(offsets::<Offset>());
    let written = java_written;
    let mut group = "";
    let mut checked = 0;
    for line in include_str!("java-goldens.txt").lines() {
        if let Some(name) = line.strip_prefix("== ") {
            group = name;
            continue;
        }
        let Some((choices, java)) = line
            .strip_prefix('[')
            .and_then(|line| line.split_once("] => "))
        else {
            continue;
        };
        let rust = match group {
            "zones by choice" => drawn(zones(), choices, |zone| zone.shown().flat()),
            "apia" => drawn(&apia, choices, written),
            "dublin 2026" | "lord howe 2026" | "new york 2026" | "london 2026" => {
                drawn(&in_2026, choices, written)
            }
            "casablanca 2019" => drawn(&in_2019, choices, written),
            "grid" => drawn(&grid, choices, written),
            "elements london" => drawn(&london, choices, written),
            "offsets" => drawn(&fixed, choices, java_fixed),
            _ => drawn(&all, choices, written),
        };
        assert_eq!(rust, java, "{group}: {choices}");
        checked += 1;
    }
    assert_eq!(checked, 314);
}

/// The counterexample line of a property over `domain` that fails when `fails` says, and its pin
/// line, each without its label: from a saved counterexample, `saved`'s choices, when there is
/// one, so it's shrunk from there whatever the random stream draws.
fn smallest_from<T: SourceForm>(
    domain: impl IntoDomain<T>,
    (id, saved): (&str, Option<&str>),
    fails: impl Fn(&T) -> bool,
) -> (String, String) {
    let dir = std::env::temp_dir().join(format!("proptastic-zones-{}-{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    if let Some(saved) = saved {
        let choices = Choices::parse(saved).unwrap();
        let binary = crate::binary::binary_id(&crate::binary::Seen::here(), file!()).unwrap();
        let exact = format!("{binary} {}", std::thread::current().name().unwrap());
        counterexamples::save(&dir, &exact, 1, &choices, None).unwrap();
    }
    let variables = HashMap::from([
        ("PROPTASTIC_DIR", dir.display().to_string()),
        ("PROPTASTIC_CORPUS", "off".to_string()),
        ("PROPTASTIC_SEED", "0x5eed".to_string()),
        ("COLUMNS", "200".to_string()),
    ]);
    let settings = Settings::read(&|name| variables.get(name).cloned());
    let ended = for_all(domain)
        .id(id)
        .tries(2_000)
        .run(
            settings,
            |value: T| {
                if fails(&value) { Err("fails") } else { Ok(()) }
            },
        );
    let _ = std::fs::remove_dir_all(dir);
    let message = ended.unwrap_err();
    if saved.is_some() {
        assert!(
            message.contains("failed on its saved counterexample"),
            "{message}"
        );
    }
    let line = |label: &str| {
        let found = message.lines().find_map(|line| line.split_once(label));
        found.unwrap().1.trim().to_string()
    };
    (line("counterexample:"), line("pin it:"))
}

/// As [`smallest_from`], from the random tries.
fn smallest<T: SourceForm>(
    domain: impl IntoDomain<T>,
    id: &str,
    fails: impl Fn(&T) -> bool,
) -> (String, String) {
    smallest_from(domain, (id, None), fails)
}

/// Whether `at` is within `width` of one of its zone's transitions, an instant its offset
/// changes.
fn near_a_transition(at: &ZonedDateTime, width: SignedDuration) -> bool {
    let zone = at.time_zone();
    let changes = |next: &Timestamp| {
        zone.to_offset(*next) != zone.to_offset(*next - SignedDuration::from_nanos(1))
    };
    let next = zone
        .following(at.timestamp() - width)
        .map(|transition| transition.timestamp())
        .find(changes);
    next.is_some_and(|next| next <= at.timestamp() + width)
}

/// What a property fails on.
type Fails<'a> = &'a dyn Fn(&ZonedDateTime) -> bool;

/// Whether `at` is a second before one of its zone's transitions.
fn a_second_before_a_transition(at: &ZonedDateTime) -> bool {
    let zone = at.time_zone();
    let next = zone.following(at.timestamp()).next().unwrap().timestamp();
    next == at.timestamp() + SignedDuration::from_secs(1)
}

/// A failure found at an edge shrinks as Java's edition shrinks it from the same choices: among
/// the edges, then the wall times around them. From London's transition nearest 2001-01-01,
/// 2000-10-29T01:00Z, a failure an hour either side causes goes on to the earliest wall time
/// within the hour, 01:00 BST; from one further out, both editions stop at the transition of 25
/// March 2001, as no single step from its wall times reaches October's.
#[test]
fn a_failure_at_a_transition_s_edge_shrinks_as_java_s_edition_shrinks_it() {
    let in_london = || date_times::<DateTime>().in_zones(elements(vec![zone("Europe/London")]));
    let within_an_hour = |at: &ZonedDateTime| near_a_transition(at, SignedDuration::from_hours(1));
    let goldens: [(&str, &str, Fails<'_>); 5] = [
        ("0 0 0 0 0 1 0 0", "2000-10-29T01:00+01:00", &within_an_hour),
        ("0 0 0 0 0 1 1 0", "2001-03-25T00:00Z", &within_an_hour),
        ("0 0 0 0 0 1 5 0", "2001-03-25T00:00Z", &within_an_hour),
        (
            "0 0 0 0 0 1 5 0",
            "2001-03-25T00:59:59Z",
            &a_second_before_a_transition,
        ),
        (
            "7 9 3 1 0 1 200 0",
            "2000-10-29T01:59:59+01:00",
            &a_second_before_a_transition,
        ),
    ];
    for (at, (found, java, fails)) in goldens.into_iter().enumerate() {
        let id = format!("edge_{at}");
        let (counterexample, _) = smallest_from(in_london(), (&id, Some(found)), fails);
        assert_eq!(counterexample, format!("{java}[Europe/London]"), "{found}");
    }
}

#[test]
fn a_wall_time_a_zone_repeats_takes_the_later_offset_as_a_choice_and_shrinks_to_the_earlier() {
    let repeated = date(2026, 10, 25).at(1, 30, 0, 0);
    let in_london = date_times::<DateTime>()
        .at_least(repeated)
        .at_most(repeated)
        .in_zones(elements(vec![zone("Europe/London")]));
    let offsets: Vec<Offset> = sampled(&in_london, 0x5eed, 50)
        .iter()
        .map(ZonedDateTime::offset)
        .collect();
    assert!(offsets.contains(&Offset::constant(1)) && offsets.contains(&Offset::UTC));
    let (counterexample, _) = smallest(&in_london, "repeated", |_| true);
    assert_eq!(counterexample, "2026-10-25T01:30+01:00[Europe/London]");
    let (later, pin) = smallest(&in_london, "the_later", |at| at.offset() == Offset::UTC);
    assert_eq!(later, "2026-10-25T01:30Z[Europe/London]");
    assert_eq!(
        pin,
        ".example(proptastic::zones::zoned(\"2026-10-25T01:30:00+00:00[Europe/London]\"))"
    );
}

/// The pin line's text compiles, and a pin at the later offset of a repeated wall time replays
/// at that offset, as Java's `.withLaterOffsetAtOverlap()` does.
#[test]
fn a_pin_at_the_later_offset_of_a_repeated_wall_time_replays_at_it() {
    let later = zoned("2026-10-25T01:30:00+00:00[Europe/London]");
    let earlier = zoned("2026-10-25T01:30:00+01:00[Europe/London]");
    assert_eq!(later.datetime(), earlier.datetime());
    assert_eq!(
        later.source_form().unwrap().flat(),
        "proptastic::zones::zoned(\"2026-10-25T01:30:00+00:00[Europe/London]\")"
    );
    assert_eq!(later.shown().flat(), "2026-10-25T01:30Z[Europe/London]");
    let seen = std::cell::RefCell::new(Vec::new());
    for_all(date_times::<DateTime>().in_zones(zones()))
        .id("a_pin_replays")
        .tries(0)
        .example(later)
        .example(earlier)
        .check(|at| seen.borrow_mut().push(at.offset()));
    assert_eq!(seen.into_inner(), [Offset::UTC, Offset::constant(1)]);
}

#[test]
fn a_zone_is_pinned_by_its_name_and_shown_by_it() {
    let london = zone("Europe/London");
    assert_eq!(
        london.source_form().unwrap().flat(),
        "proptastic::zones::zone(\"Europe/London\")"
    );
    assert_eq!(london.shown().flat(), "Europe/London");
    assert_eq!(TimeZone::UTC.source_form().unwrap().flat(), "TimeZone::UTC");
    assert_eq!(TimeZone::UTC.shown().flat(), "UTC");
    let fixed = TimeZone::fixed(Offset::constant(5));
    assert_eq!(
        fixed.source_form().unwrap().flat(),
        "TimeZone::fixed(Offset::constant(5))"
    );
    assert_eq!(fixed.shown().flat(), "+05:00");
    let posix = TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    assert_eq!(posix.source_form(), None);
    assert_eq!(posix.shown().flat(), format!("{posix:?}"));
}

#[test]
fn a_failure_in_any_zone_shrinks_to_utc_and_pins_it() {
    let (counterexample, pin) = smallest(zones(), "any_zone", |_| true);
    assert_eq!(counterexample, "UTC");
    assert_eq!(pin, ".example(TimeZone::UTC)");
}

#[test]
fn a_zone_says_its_place_in_the_list_and_by_type_is_drawn_as_zones_draws_it() {
    let listed = zones();
    assert_eq!(listed.plain_choices(&TimeZone::UTC), Some(vec![0]));
    let casablanca = zone("Africa/Casablanca");
    assert_eq!(listed.plain_choices(&casablanca), Some(vec![11]));
    assert_eq!(listed.plain_choices(&zone("Asia/Tokyo")), None);
    let all = date_times::<DateTime>().in_zones(zones());
    for choices in ["", "1", "11", "0 1 3600 0 1 1 0 0", "0 238 5400 0 1 0 1"] {
        let by_type = drawn(any::<TimeZone>(), choices, |zone| zone.shown().flat());
        assert_eq!(by_type, drawn(zones(), choices, |zone| zone.shown().flat()));
        let at = drawn(any::<ZonedDateTime>(), choices, |at| at.to_string());
        assert_eq!(at, drawn(&all, choices, |at| at.to_string()));
    }
}

/// Java's edition's shares of `zones()` over 40,000 draws from `0x5eed`: UTC 13.1%, a zone not a
/// whole hour from UTC 20.6% (by its standard offset at 1970, as Java measures it: St John's,
/// Chatham, Kolkata and Kathmandu), any other 66.3%, with twelve zones. With Sao Paulo the
/// thirteenth (decision 153), the choice's laws give UTC 12.6%, those four 19.2% and the rest
/// 68.2%, which Java's catalogue measures once its half lands.
#[test]
fn a_zone_s_shares_are_java_s() {
    let not_whole = [
        "America/St_Johns",
        "Pacific/Chatham",
        "Asia/Kolkata",
        "Asia/Kathmandu",
    ];
    let measures: [Measure<'_, TimeZone>; 3] = [
        (&|zone| *zone == TimeZone::UTC, 12.6),
        (
            &|zone| not_whole.iter().any(|name| zone.iana_name() == Some(name)),
            19.2,
        ),
        (&|_| true, 68.2),
    ];
    shares_held(&sampled(zones(), 0x5eed, 40_000), &measures);
}

/// Java's edition's shares of `dateTimes().inZones(zones())` over 40,000 draws from `0x5eed`: the
/// later offset of a repeated hour 1.4%, another within a day of a transition 13.4%, any other
/// 85.2%.
#[test]
fn a_zoned_date_time_s_shares_are_java_s() {
    let later = |at: &ZonedDateTime| {
        let placed = at.time_zone().to_ambiguous_zoned_datetime(at.datetime());
        placed.earlier().unwrap().timestamp() != at.timestamp()
    };
    let near = |at: &ZonedDateTime| near_a_transition(at, SignedDuration::from_hours(24));
    let measures: [Measure<'_, ZonedDateTime>; 3] =
        [(&later, 1.4), (&near, 13.4), (&|_| true, 85.2)];
    let all = date_times::<DateTime>().in_zones(zones());
    shares_held(&sampled(all, 0x5eed, 40_000), &measures);
}

/// Java's edition's shares of `dateTimes().inZones(offsets())` over 40,000 draws from `0x5eed`:
/// in UTC 2.0%, in another offset 98.0%.
#[test]
fn a_date_time_in_fixed_offsets_shares_are_java_s() {
    let measures: [Measure<'_, ZonedDateTime>; 2] =
        [(&|at| at.offset() == Offset::UTC, 2.0), (&|_| true, 98.0)];
    let fixed = date_times::<DateTime>().in_zones(offsets::<Offset>());
    shares_held(&sampled(fixed, 0x5eed, 40_000), &measures);
}

/// A transition where only the abbreviation or the summer-time flag changes isn't one: jiff lists
/// London's of 27 October 1968, when British Standard Time began at the summer's offset, and
/// Java's rules don't, so autumn 1968 has no edge in London, and no edge's choice is drawn.
#[test]
fn a_transition_is_an_instant_the_offset_changes() {
    let london = zone("Europe/London");
    let from: Timestamp = "1968-10-26T00:00:00Z".parse().unwrap();
    let listed = london.following(from).next().unwrap().timestamp();
    assert_eq!(listed.to_string(), "1968-10-26T23:00:00Z");
    let autumn_1968 = between(
        date(1968, 9, 1).at(0, 0, 0, 0),
        date(1968, 12, 31).at(0, 0, 0, 0),
    );
    // The high bound's own day first, at its one time, then London: no edge's choice after it.
    let (_, choices) = replayed(&autumn_1968, "0 0 0 1 1 0 0");
    assert_eq!(choices, "0/0 0/121 0/0 1/12");
}

/// A name or a text the bundled copy can't resolve panics, saying which, as `unwrap()` did.
#[test]
fn a_pin_the_bundled_copy_can_t_resolve_says_which() {
    let unnamed = std::panic::catch_unwind(|| zone("Europe/Atlantis")).unwrap_err();
    let said = unnamed.downcast_ref::<String>().unwrap();
    assert!(
        said.starts_with(&format!(
            "the bundled tz database, {}, has no zone \"Europe/Atlantis\": ",
            tzdb()
        )),
        "{said}"
    );
    // London is never 5 hours east, so the text names no instant there.
    for text in [
        "2026-10-25T01:30:00+05:00[Europe/London]",
        "2026-10-25T01:30:00+00:00[Europe/Atlantis]",
        "no time",
    ] {
        let unread = std::panic::catch_unwind(|| zoned(text)).unwrap_err();
        let said = unread.downcast_ref::<String>().unwrap();
        assert!(
            said.starts_with(&format!(
                "the bundled tz database, {}, can't read {text:?}: ",
                tzdb()
            )),
            "{said}"
        );
    }
}

/// UTC's zoned values are pinned through the bundled copy like any named zone's; a fixed offset's,
/// which no database holds, as before.
#[test]
fn a_zoned_value_in_a_fixed_offset_is_pinned_as_before() {
    let in_utc = zoned("2026-01-01T00:00:00+00:00[UTC]");
    assert_eq!(in_utc.time_zone(), &TimeZone::UTC);
    assert_eq!(
        in_utc.source_form().unwrap().flat(),
        "proptastic::zones::zoned(\"2026-01-01T00:00:00+00:00[UTC]\")"
    );
    let fixed = date(2026, 1, 1)
        .at(0, 0, 0, 0)
        .to_zoned_datetime(TimeZone::fixed(Offset::from_seconds(19_800).unwrap()))
        .unwrap();
    let pinned = "\"2026-01-01T00:00:00+05:30[+05:30]\".parse::<ZonedDateTime>().unwrap()";
    assert_eq!(fixed.source_form().unwrap().flat(), pinned);
    assert_eq!(
        "2026-01-01T00:00:00+05:30[+05:30]"
            .parse::<ZonedDateTime>()
            .unwrap(),
        fixed
    );
}

/// A zoned value in a region zone is shown as Java's `ZonedDateTime` writes it (decision 117),
/// UTC's offset `Z` and a local mean time's offset with its seconds, `+05:41:16`, where jiff's text
/// writes `+05:41`.
#[test]
fn a_zoned_value_in_a_region_zone_is_shown_as_java_writes_it() {
    let in_zone = |name: &str, at: DateTime| at.to_zoned_datetime(zone(name)).unwrap();
    let winter = in_zone("Europe/London", date(2026, 1, 1).at(0, 0, 0, 0));
    assert_eq!(winter.shown().flat(), "2026-01-01T00:00Z[Europe/London]");
    let summer = in_zone("Europe/London", date(2026, 7, 1).at(9, 30, 15, 0));
    assert_eq!(
        summer.shown().flat(),
        "2026-07-01T09:30:15+01:00[Europe/London]"
    );
    let mean_time = in_zone("Asia/Kathmandu", date(1910, 1, 1).at(0, 0, 0, 0));
    assert_eq!(
        mean_time.shown().flat(),
        "1910-01-01T00:00+05:41:16[Asia/Kathmandu]"
    );
    assert_eq!(
        mean_time.to_string(),
        "1910-01-01T00:00:00+05:41[Asia/Kathmandu]"
    );
}

/// R46: jiff's `==` on zoned values compares the instant alone, where Java's `equals` compares the
/// date-time, the offset and the zone: the same instant in two zones is equal here.
#[test]
fn the_same_instant_in_two_zones_is_equal_by_jiff_s_eq() {
    let instant = Timestamp::from_second(1_800_000_000).unwrap();
    let london = instant.to_zoned_datetime(zone("Europe/London"));
    let tokyo = instant.to_zoned_datetime(zone("Asia/Tokyo"));
    assert_ne!(london.datetime(), tokyo.datetime());
    assert_eq!(london, tokyo);
}

/// Decision 153: Sao Paulo, the thirteenth zone, had days with no midnight, as its summer time
/// began at it: 8 October 2000 went from 23:59:59 to 01:00.
#[test]
fn sao_paulo_had_days_with_no_midnight() {
    assert_eq!(ZONES[12], "America/Sao_Paulo");
    let sao_paulo = bundled("America/Sao_Paulo");
    let midnight = date(2000, 10, 8).at(0, 0, 0, 0);
    let placed = sao_paulo.to_ambiguous_zoned_datetime(midnight);
    assert!(
        matches!(placed.offset(), jiff::tz::AmbiguousOffset::Gap { .. }),
        "{placed:?}"
    );
    let start = midnight.to_zoned_datetime(sao_paulo).unwrap();
    assert_eq!(start.datetime(), date(2000, 10, 8).at(1, 0, 0, 0));
}
