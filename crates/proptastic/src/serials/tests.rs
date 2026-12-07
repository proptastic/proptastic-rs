use super::*;

/// `text`, `2001-01-01T12:00`, as the calendar's day and time.
fn parsed(text: &str) -> DateTime {
    let (date, time) = text.split_once('T').unwrap();
    let parts: Vec<i64> = date.split('-').map(|part| part.parse().unwrap()).collect();
    let (hour, minute) = time.split_once(':').unwrap();
    let seconds = hour.parse::<u64>().unwrap() * 3_600 + minute.parse::<u64>().unwrap() * 60;
    DateTime {
        day: Day::of(parts[0], parts[1] as u32, parts[2] as u32),
        time: Time(seconds * 1_000_000_000),
    }
}

/// The contract's `calendar.serials.golden`: each system's serial for each date and time, and
/// back.
#[test]
fn each_serial_is_the_contract_s() {
    let contract: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../contract/v1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let golden = contract["calendar"]["serials"]["golden"]
        .as_object()
        .unwrap();
    let systems = [
        ("EXCEL_1900", Serial::Excel1900),
        ("EXCEL_1904", Serial::Excel1904),
        ("OLE_AUTOMATION", Serial::OleAutomation),
    ];
    assert_eq!(golden.len(), systems.len());
    for (name, system) in systems {
        for pair in golden[name].as_array().unwrap() {
            let when = parsed(pair["at"].as_str().unwrap());
            let serial = pair["serial"].as_f64().unwrap();
            assert_eq!(serial_of(when, system), serial, "{name} {when}");
            assert_eq!(at(serial, system), Some(when), "{name} {serial}");
        }
    }
}

/// A serial no date gives has none: Excel 1900's 60, a fraction past a day, and one that's not a
/// number; and Excel 1900's 0, a day before its first, 1 January 1900 (decision 85).
#[test]
fn a_serial_no_date_gives_has_none() {
    assert_eq!(at(0.0, Serial::Excel1900), None);
    assert_eq!(at(0.5, Serial::Excel1900), None);
    assert_eq!(at(1.0, Serial::Excel1900), Some(parsed("1900-01-01T00:00")));
    assert_eq!(at(60.0, Serial::Excel1900), None);
    assert_eq!(
        at(61.0, Serial::Excel1900),
        Some(parsed("1900-03-01T00:00"))
    );
    assert_eq!(
        at(59.0, Serial::Excel1900),
        Some(parsed("1900-02-28T00:00"))
    );
    assert_eq!(at(0.0, Serial::Excel1904), Some(parsed("1904-01-01T00:00")));
    // Nor does any other system's serial before its first day.
    assert_eq!(at(-1.0, Serial::Excel1904), None);
    assert_eq!(
        at(-657_434.0, Serial::OleAutomation),
        Some(parsed("0100-01-01T00:00"))
    );
    assert_eq!(at(-657_435.0, Serial::OleAutomation), None);
    assert_eq!(at(f64::NAN, Serial::OleAutomation), None);
    assert_eq!(
        at(1e7, Serial::OleAutomation).map(|at| at.day),
        Some(OLE_ZERO.plus(10_000_000))
    );
    assert_eq!(
        serial_of(parsed("1899-12-30T06:00"), Serial::OleAutomation),
        0.25
    );
    assert_eq!(at(f64::INFINITY, Serial::OleAutomation), None);
    assert_eq!(at(1e8, Serial::OleAutomation), None);
    assert_eq!(at(-1e8, Serial::OleAutomation), None);
    assert_eq!(at(2.9999999999999996, Serial::OleAutomation), None);
}

/// Each system's edges, within a range and without.
#[test]
fn the_edges_are_the_ones_the_range_reaches() {
    let wide = (Day::of(1899, 12, 1), Day::of(1905, 1, 1));
    assert_eq!(
        edges(Serial::Excel1900, wide, false),
        [60.0, 0.0, 59.0, 61.0, 1_462.0]
    );
    assert_eq!(edges(Serial::Excel1904, wide, false), [0.0]);
    assert_eq!(edges(Serial::OleAutomation, wide, true), [-1.25, -1.0, 0.0]);
    assert_eq!(edges(Serial::OleAutomation, wide, false), [-1.0, 0.0]);
    let march = (MARCH_1900, Day::of(1900, 3, 31));
    assert_eq!(edges(Serial::Excel1900, march, false), [61.0]);
    let leap = (Day::of(1900, 2, 28), MARCH_1900);
    assert_eq!(edges(Serial::Excel1900, leap, false), [60.0, 59.0, 61.0]);
    let february = (Day::of(1900, 2, 28), Day::of(1900, 2, 28));
    assert_eq!(edges(Serial::Excel1900, february, false), [59.0]);
    let later = (Day::of(1904, 1, 2), Day::of(2000, 1, 1));
    assert!(edges(Serial::Excel1900, later, true).is_empty());
    assert!(edges(Serial::Excel1904, later, true).is_empty());
    let zero = (OLE_ZERO, OLE_ZERO);
    assert_eq!(edges(Serial::OleAutomation, zero, true), [0.0]);
    let before = (OLE_ZERO.plus(-1), OLE_ZERO.plus(-1));
    assert_eq!(edges(Serial::OleAutomation, before, true), [-1.25, -1.0]);
}

#[test]
fn a_range_past_what_the_system_holds_is_refused_and_an_unsaid_low_end_moves_up() {
    let window = (Day::of(1900, 1, 1), Day::of(2100, 12, 31));
    assert_eq!(
        range("d", window, false, Serial::Excel1904).0,
        EXCEL_1904_ZERO
    );
    assert_eq!(range("d", window, true, Serial::Excel1900), window);
    let early = (Day::of(99, 12, 31), Day::of(2000, 1, 1));
    assert_eq!(
        range("d", early, false, Serial::OleAutomation).0,
        Day::of(100, 1, 1)
    );
    let refused = std::panic::catch_unwind(|| range("d", early, true, Serial::OleAutomation));
    assert_eq!(
        refused.unwrap_err().downcast_ref::<String>().unwrap(),
        "proptastic: d.in_serials(Serial::OleAutomation) draws dates from 0100-01-01 to \
         9999-12-31, which OleAutomation holds; bound them within it"
    );
    let late = (Day::of(2000, 1, 1), LAST.plus(1));
    assert!(std::panic::catch_unwind(|| range("d", late, false, Serial::Excel1900)).is_err());
    assert_eq!(
        range("d", (EXCEL_1904_ZERO, LAST), true, Serial::Excel1904).1,
        LAST
    );
}

#[cfg(feature = "jiff")]
mod drawn {
    use jiff::civil::{Date, DateTime, Weekday, date};

    use super::*;
    use crate::Source;
    use crate::domains::replayed;
    use crate::{date_times, dates};

    const MAX: &str = "18446744073709551615";

    /// What each golden's choices draw from `domain`, `max` for the largest choice, as Java's
    /// edition printed them.
    fn draws(domain: &InSerials, goldens: &[(&str, f64)]) {
        for (choices, wanted) in goldens {
            let choices = choices.replace("max", MAX);
            assert_eq!(replayed(domain, &choices).0, *wanted, "{choices}");
        }
    }

    /// What Java's `dates().inSerials(…)` draws from each text's choices: the date's choices,
    /// then whether a serial edge takes its place, and which.
    #[test]
    fn a_date_s_serial_draws_from_its_choices_as_java_s_edition_does() {
        let excel = dates::<Date>().in_serials(Serial::Excel1900);
        draws(
            &excel,
            &[
                ("", 36_892.0),
                ("0 1", 36_893.0),
                ("0 2 0", 36_891.0),
                ("0 0 1 0", 60.0),
                ("0 0 1 1", 0.0),
                ("0 0 1 2", 59.0),
                ("0 0 1 3", 61.0),
                ("0 0 1 4", 1_462.0),
                ("1 0 1 1", 60.0),
                ("0 max", 1.0),
            ],
        );
        let mac = dates::<Date>().in_serials(Serial::Excel1904);
        draws(
            &mac,
            &[
                ("", 35_430.0),
                ("0 1", 35_431.0),
                ("0 0 1 0", 0.0),
                ("0 max", 71_953.0),
            ],
        );
        let ole = dates::<Date>().in_serials(Serial::OleAutomation);
        draws(
            &ole,
            &[("", 36_892.0), ("0 0 1 0", 36_892.0), ("0 max", 2.0)],
        );
        let later = dates::<Date>()
            .at_least(date(2000, 1, 1))
            .in_serials(Serial::Excel1900);
        draws(&later, &[("", 36_892.0), ("0 1", 36_893.0)]);
        let refined = dates::<Date>()
            .excluding([Weekday::Saturday])
            .in_serials(Serial::Excel1900);
        draws(
            &refined,
            &[("", 36_892.0), ("0 2 0", 36_891.0), ("0 0 1 0", 60.0)],
        );
        let near = dates::<Date>()
            .at_least(date(1899, 12, 1))
            .at_most(date(1900, 2, 1));
        let near = near.in_serials(Serial::OleAutomation);
        draws(
            &near,
            &[
                ("", 33.0),
                ("0 0 1 0", -1.0),
                ("0 0 1 1", 0.0),
                ("0 3 0", 30.0),
            ],
        );
    }

    /// What Java's `dateTimes().inSerials(…)` draws, its times' edges too.
    #[test]
    fn a_date_time_s_serial_draws_from_its_choices_as_java_s_edition_does() {
        let ole = date_times::<DateTime>().in_serials(Serial::OleAutomation);
        draws(
            &ole,
            &[
                ("", 36_892.0),
                ("0 0 43200 0", 36_892.5),
                ("0 max 0 0", 2.0),
            ],
        );
        let near = date_times::<DateTime>()
            .at_least(date(1899, 12, 29).at(0, 0, 0, 0))
            .at_most(date(1900, 1, 2).at(0, 0, 0, 0))
            .in_serials(Serial::OleAutomation);
        draws(
            &near,
            &[
                ("", 3.0),
                ("0 1 0 0 1 0", -1.25),
                ("0 1 0 0 1 1", -1.0),
                ("0 1 0 0 1 2", 0.0),
                ("0 1 0 0 1 3", 2.0),
                ("0 1 0 0 1 4", 2.5),
                ("0 1 0 0 1 5", 2.000000011574074),
                ("0 1 0 0 1 6", 2.9999999953703704),
                ("0 1 21600 0 0", 2.25),
                ("0 4 21600 0 0", -1.25),
                ("0 4 0 0 0", -1.0),
            ],
        );
        let excel = date_times::<DateTime>()
            .at_most(date(1900, 3, 5).at(0, 0, 0, 0))
            .in_serials(Serial::Excel1900);
        draws(
            &excel,
            &[
                ("", 65.0),
                ("0 1 0 0 1 0", 60.0),
                ("0 1 0 0 1 4", 64.0),
                ("0 1 0 0 1 6", 64.00000001157407),
                ("0 1 0 0 1 7", 64.99999999537037),
                ("0 1 43200 0 0", 64.5),
            ],
        );
        let from = date_times::<DateTime>()
            .at_least(date(1950, 6, 1).at(6, 0, 0, 0))
            .in_serials(Serial::Excel1904);
        draws(&from, &[("", 35_430.0)]);
    }

    /// A serial's plain choices are its date's, then no edge; one no date gives has none, and a
    /// date's serial at a time other than midnight has none either.
    #[test]
    fn a_serial_s_plain_choices_are_its_date_s_then_no_edge() {
        let excel = dates::<Date>().in_serials(Serial::Excel1900);
        assert_eq!(excel.plain_choices(&36_893.0), Some(vec![0, 1, 0]));
        assert_eq!(excel.plain_choices(&60.0), None);
        assert_eq!(excel.plain_choices(&0.0), None);
        assert_eq!(excel.plain_choices(&36_893.5), None);
        let ole = dates::<Date>().in_serials(Serial::OleAutomation);
        assert_eq!(ole.plain_choices(&36_893.0), Some(vec![0, 1]));
        let times = date_times::<DateTime>().in_serials(Serial::OleAutomation);
        assert_eq!(
            times.plain_choices(&36_892.5),
            Some(vec![0, 0, 43_200, 0, 0])
        );
    }

    /// An edge says its choices, the date's then the pick among the edges, and its plain ones
    /// where a real date has it.
    #[test]
    fn an_edge_says_its_pick_and_its_plain_choices() {
        let near = dates::<Date>()
            .at_least(date(1900, 1, 1))
            .at_most(date(1904, 1, 1));
        let excel = near.in_serials(Serial::Excel1900);
        let mut source =
            Source::replay(&proptastic_files::choices::Choices::parse("0 0 1 2").unwrap());
        assert_eq!(source.draw(&excel), 59.0);
        let plain = proptastic_files::choices::Choices::from(source.drawn().plain.unwrap());
        assert_eq!(plain.text(), "0/0 1402/1460 0/0");
        assert_eq!(replayed(&excel, "0 0 1 2").1, "0/0 0/1460 1/1 2/4");
    }

    /// A low bound said with a time keeps the time where the system holds its day.
    #[test]
    fn a_low_bound_s_time_is_kept_where_the_system_holds_its_day() {
        let morning = date_times::<DateTime>()
            .at_least(date(1950, 6, 1).at(6, 0, 0, 0))
            .at_most(date(1950, 6, 3).at(0, 0, 0, 0))
            .in_serials(Serial::Excel1904);
        draws(&morning, &[("0 max 0 0 0", 16_953.25)]);
        let unsaid = date_times::<DateTime>().in_serials(Serial::Excel1904);
        draws(
            &unsaid,
            &[("0 70860 0 0 0", 0.0), ("0 70862 0 0 0", 70_862.0)],
        );
    }

    #[test]
    fn a_said_bound_before_the_system_s_first_day_is_refused() {
        let refused = std::panic::catch_unwind(|| {
            dates::<Date>()
                .at_least(date(1899, 1, 1))
                .in_serials(Serial::Excel1900)
        });
        assert_eq!(
            refused.err().unwrap().downcast_ref::<String>().unwrap(),
            "proptastic: dates::<Date>().at_least(1899-01-01).in_serials(Serial::Excel1900) draws \
             dates from 1900-01-01 to 9999-12-31, which Excel1900 holds; bound them within it"
        );
        let times = std::panic::catch_unwind(|| {
            date_times::<DateTime>()
                .at_least(date(1899, 1, 1).at(0, 0, 0, 0))
                .in_serials(Serial::Excel1904)
        });
        assert!(times.is_err());
    }
}
