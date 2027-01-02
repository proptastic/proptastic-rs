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
    // a year is said once it's most of one ago
    assert_eq!(when(-299 * 24), "on 8 March, 299 days ago");
    assert_eq!(when(-300 * 24), "on 7 March 2026, 300 days ago");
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
    for not in ["", "UTC", "0100", "+01:00", "+1", "+01x0", "%z"] {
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

/// A checkup of just `found`.
fn checkup(found: Vec<Found>) -> Checkup {
    Checkup {
        found,
        waiting: Vec::new(),
        ran_at: None,
    }
}

fn said(found: Found, format: &str) -> String {
    let checkup = checkup(vec![found]);
    let text = Text {
        checkup: &checkup,
        edition: "java",
        clock: DAY_NOON,
        color: false,
        again: "proptastic doctor".to_string(),
    };
    text.rendered(format)
}

/// `words` of ten letters, each with a space after it but the last.
fn long(words: usize) -> String {
    vec!["abcdefghij"; words].join(" ")
}

fn lines(said: &str) -> Vec<&str> {
    said.lines().collect()
}

#[test]
fn a_long_finding_wraps_under_its_first_word() {
    let mut found = Found::new(Check::NoRun, long(10), None);
    found.detail.push(long(9));
    let said = said(found, "full");
    let ten = "abcdefghij";
    assert_eq!(
        lines(&said)[..4],
        [
            format!(" ! {}", long(8)),
            format!("   {ten} {ten}  no-run"),
            format!("     {}", long(8)),
            format!("     {ten}"),
        ]
    );
}

#[test]
fn a_checks_name_is_beside_the_finding_up_to_the_last_column() {
    // 3 before it, 2 between, and the six letters of no-run
    let fits = "a".repeat(WIDTH - 11);
    let beside = said(Found::new(Check::NoRun, fits.clone(), None), "full");
    assert_eq!(lines(&beside)[0], format!(" ! {fits}  no-run"));
    let over = said(Found::new(Check::NoRun, format!("{fits}a"), None), "full");
    assert_eq!(
        lines(&over)[..2],
        [format!(" ! {fits}a"), "   no-run".to_string()]
    );
}

#[test]
fn what_a_command_does_is_beside_it_up_to_the_last_column() {
    let fixed = |why: &str| {
        let fix = Fix::run("run", why);
        said(Found::new(Check::NoRun, "a", Some(fix)), "full")
    };
    let fits = "b".repeat(WIDTH - 16);
    assert_eq!(lines(&fixed(&fits))[1], format!("     fix  run   {fits}"));
    let over = fixed(&format!("{fits}b"));
    assert_eq!(
        lines(&over)[1..3],
        ["     fix  run".to_string(), format!("          {fits}b")]
    );
}

#[test]
fn a_long_edit_wraps_under_its_first_word() {
    let said = said(
        Found::new(Check::NoRun, "a", Some(Fix::edit(long(9)))),
        "full",
    );
    assert_eq!(
        lines(&said)[1..3],
        [
            format!("     fix  {}", long(8)),
            "          abcdefghij".to_string()
        ]
    );
}

/// A finding with everything one can have, and `files` files.
fn whole(files: usize) -> Found {
    let mut found = Found::new(Check::SlowProperties, "says", None);
    found.file = Some("a.yaml".to_string());
    found.line = Some(3);
    found.detail.push("why".to_string());
    found.files = (1..=files).map(|each| format!("{each}.java")).collect();
    found.properties.push(Measured {
        property: "p".to_string(),
        duration_ms: 1_500,
        ..Measured::default()
    });
    found
}

#[test]
fn an_agent_is_given_all_the_evidence() {
    let said = said(whole(4), "agent");
    let entry = "1. to improve slow-properties: says
   at a.yaml:3
   evidence: why
   evidence: 1.java
   evidence: 2.java
   evidence: 3.java
   evidence: p, 1.5s
   evidence: and 1 more
   done when: `proptastic doctor` no longer lists slow-properties
";
    assert!(said.contains(entry), "{said}");
}

#[test]
fn three_are_shown_with_no_more_to_count() {
    let said = said(whole(3), "full");
    assert!(said.contains("3.java"), "{said}");
    assert!(!said.contains("more"), "{said}");
}

#[test]
fn an_event_has_all_the_evidence_and_nothing_empty() {
    let event = |found: Found| -> Value {
        let said = said(found, "jsonl");
        serde_json::from_str(lines(&said)[0]).unwrap()
    };
    assert_eq!(
        event(whole(4)),
        json!({
            "schema": "proptastic.events/v1",
            "reason": "doctor-finding",
            "edition": "java",
            "check": "slow-properties",
            "level": "improve",
            "message": "says",
            "location": {"file": "a.yaml", "line": 3},
            "detail": ["why"],
            "files": ["1.java", "2.java", "3.java", "4.java"],
            "properties": [{"property": "p", "durationMs": 1_500}],
        })
    );
    assert_eq!(
        event(Found::new(Check::SettingsUnreadable, "says", None)),
        json!({
            "schema": "proptastic.events/v1",
            "reason": "doctor-finding",
            "edition": "java",
            "check": "settings-unreadable",
            "level": "broken",
            "message": "says",
        })
    );
}
