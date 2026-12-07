//! A pin resolves a zone against the copy of the tz database its value was drawn from, jiff's
//! bundled copy, whatever the system's says (decision 168, R44). The case runs in a child process
//! whose `TZDIR`, the system copy jiff's global database reads first, holds a London with Tokyo's
//! rules, so a pin read through `TimeZone::get` or `.parse()` would replay another value.
#![cfg(feature = "zones")]

use std::cell::RefCell;
use std::process::Command;

use jiff::civil::DateTime;
use jiff::tz::{Offset, TimeZone};
use jiff::{Timestamp, ZonedDateTime};
use proptastic::zones::{zone, zoned, zones};
use proptastic::{date_times, for_all};

/// Midsummer 2026, when London is an hour east of UTC and Tokyo nine.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn midsummer() -> Timestamp {
    "2026-07-01T12:00:00Z".parse().unwrap()
}

#[test]
#[ignore = "run by its test in a child process, under a system copy of its own"]
fn pins_read_the_bundled_copy() {
    // jiff's global database is the system's copy here, whose London keeps Tokyo's rules.
    let system = TimeZone::get("Europe/London").unwrap();
    assert_eq!(system.to_offset(midsummer()), Offset::constant(9));
    let text = "2026-10-25T01:30:00+00:00[Europe/London]";
    assert!(text.parse::<ZonedDateTime>().is_err());
    // The pins, as a failure writes them, read the copy the values were drawn from.
    let london = zone("Europe/London");
    assert_eq!(london.to_offset(midsummer()), Offset::constant(1));
    let later = zoned(text);
    assert_eq!(later.offset(), Offset::UTC);
    let seen = RefCell::new(Vec::new());
    for_all(date_times::<DateTime>().in_zones(zones()))
        .id("a_zoned_pin_replays")
        .tries(0)
        .example(proptastic::zones::zoned(
            "2026-10-25T01:30:00+00:00[Europe/London]",
        ))
        .check(|at| seen.borrow_mut().push(at));
    assert_eq!(seen.take(), [later]);
    for_all(zones())
        .id("a_zone_pin_replays")
        .tries(0)
        .example(proptastic::zones::zone("Europe/London"))
        .check(|zone| seen_zone(&zone));
}

/// A zone a pin replays: London, an hour east of UTC at midsummer, as the bundled copy has it.
fn seen_zone(zone: &TimeZone) {
    assert_eq!(zone.iana_name(), Some("Europe/London"));
    assert_eq!(zone.to_offset(midsummer()), Offset::constant(1));
}

#[test]
fn pins_read_the_bundled_tz_database_whatever_the_system_s_copy_says() {
    let tzdir = std::env::temp_dir().join(format!("proptastic-tzdir-{}", std::process::id()));
    std::fs::create_dir_all(tzdir.join("Europe")).unwrap();
    let (_, tokyo) = jiff_tzdb::get("Asia/Tokyo").unwrap();
    std::fs::write(tzdir.join("Europe").join("London"), tokyo).unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["pins_read_the_bundled_copy", "--exact", "--ignored"])
        .env("TZDIR", &tzdir)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&tzdir);
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{printed}");
    assert!(printed.contains("1 passed"), "{printed}");
}
