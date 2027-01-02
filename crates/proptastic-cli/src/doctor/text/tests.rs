use super::*;

const DAY_NOON: Clock = Clock {
    now: 1_798_804_800_000,
    ahead: 0,
};

const HOUR: i64 = 3_600_000;

#[test]
fn the_day_is_said_as_a_person_would() {
    let when = |hours: i64| DAY_NOON.when(DAY_NOON.now + hours * HOUR);
    assert_eq!(when(-11), "on 1 January, today");
    assert_eq!(when(-13), "on 31 December, yesterday");
    assert_eq!(when(-26_269), "on 2 January 2024, 1,095 days ago");
    // a clock put back since
    assert_eq!(when(48), "on 3 January, today");
}

#[test]
fn the_day_is_the_wall_clocks() {
    let at = DAY_NOON.now - 13 * HOUR;
    let ahead = Clock {
        ahead: HOUR,
        ..DAY_NOON
    };
    assert_eq!(ahead.when(at), "on 1 January, today");
    let behind = Clock {
        ahead: -12 * HOUR - 1,
        ..DAY_NOON
    };
    assert_eq!(behind.when(at), "on 31 December, today");
}

#[test]
fn the_zone_is_read_as_date_prints_it() {
    assert_eq!(ahead("+0530\n"), Some(19_800_000));
    assert_eq!(ahead("-0100"), Some(-3_600_000));
    assert_eq!(ahead("+0000"), Some(0));
    for not in ["", "UTC", "0100", "+01:00", "+1", "%z"] {
        assert_eq!(ahead(not), None, "{not}");
    }
}

#[test]
fn a_time_is_written_as_the_events_have_it() {
    assert_eq!(written(1_798_804_800_120), "2027-01-01T12:00:00.120Z");
    assert_eq!(written(0), "1970-01-01T00:00:00.000Z");
}

#[test]
fn how_long_is_said_in_milliseconds_seconds_or_minutes() {
    assert_eq!(duration(999), "999ms");
    assert_eq!(duration(1_050), "1.0s");
    assert_eq!(duration(59_999), "59.9s");
    assert_eq!(duration(60_000), "1m00s");
}
