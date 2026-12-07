use super::*;

#[test]
fn a_day_is_its_count_from_1970_and_back() {
    assert_eq!(Day::of(1970, 1, 1), Day(0));
    assert_eq!(Day::of(1969, 12, 31), Day(-1));
    assert_eq!(Day::of(2001, 1, 1), Day(11_323));
    assert_eq!(Day::of(1900, 1, 1), Day(-25_567));
    assert_eq!(Day::of(2100, 12, 31), Day(47_846));
    assert_eq!(Day::of(2000, 2, 29), Day(11_016));
    assert_eq!(Day::of(2000, 3, 1), Day(11_017));
    assert_eq!(Day::of(1600, 3, 1).0 - Day::of(1600, 2, 28).0, 2);
    assert_eq!(Day::of(1900, 3, 1).0 - Day::of(1900, 2, 28).0, 1);
    assert_eq!(Day::of(0, 3, 1), Day(-719_468));
    assert_eq!(Day::of(-1, 12, 31), Day(-719_529));
    assert_eq!(LATEST.0 - EARLIEST.0 + 1, 73_414);
    for number in (-800_000..800_000)
        .step_by(997)
        .chain([-719_469, -719_468, -1, 0, 1])
    {
        let civil = Day(number).civil();
        assert_eq!(Day::of(civil.year, civil.month, civil.day), Day(number));
        assert!((1..=month_length(civil.year, civil.month)).contains(&civil.day));
    }
    assert_eq!(
        Day(-719_529).civil(),
        Civil {
            year: -1,
            month: 12,
            day: 31
        }
    );
}

/// As Java's `LocalDate` writes it (decision 117): four digits at least, a sign before a year
/// before 0, and `+` before one past 9999.
#[test]
fn a_day_is_written_as_java_s_local_date_writes_it() {
    assert_eq!(ANCHOR.to_string(), "2001-01-01");
    assert_eq!(Day::of(987, 11, 5).to_string(), "0987-11-05");
    assert_eq!(Day::of(0, 1, 1).to_string(), "0000-01-01");
    assert_eq!(Day::of(9_999, 12, 31).to_string(), "9999-12-31");
    assert_eq!(Day::of(10_000, 1, 1).to_string(), "+10000-01-01");
    assert_eq!(Day::of(12_345, 6, 7).to_string(), "+12345-06-07");
    assert_eq!(Day::of(-1, 2, 28).to_string(), "-0001-02-28");
    assert_eq!(Day::of(-9_999, 1, 1).to_string(), "-9999-01-01");
    assert_eq!(Day::of(-12_345, 1, 1).to_string(), "-12345-01-01");
}

#[test]
fn the_days_of_the_week_count_from_monday() {
    assert_eq!(ANCHOR.weekday(), 0);
    assert_eq!(Day(0).weekday(), 3);
    assert_eq!(Day::of(2026, 12, 6).weekday(), 6);
    assert_eq!(Day::of(1969, 12, 28).weekday(), 6);
    assert_eq!(ANCHOR.plus(-1).weekday(), 6);
    assert_eq!(ANCHOR.plus(12).weekday(), 5);
}

#[test]
fn leap_years_month_lengths_and_week_53s_are_the_gregorian_calendar_s() {
    assert!(is_leap_year(2000) && is_leap_year(2024) && is_leap_year(1600));
    assert!(!is_leap_year(1900) && !is_leap_year(2100) && !is_leap_year(2001));
    let lengths: Vec<u32> = (1..=12).map(|month| month_length(2001, month)).collect();
    assert_eq!(lengths, [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]);
    assert_eq!(month_length(2000, 2), 29);
    let long: Vec<i64> = (1990..=2030).filter(|&year| has_week_53(year)).collect();
    assert_eq!(long, [1992, 1998, 2004, 2009, 2015, 2020, 2026]);
    assert!(Day::of(2000, 2, 29).is_leap_day());
    assert!(!Day::of(2000, 3, 29).is_leap_day());
    assert!(!Day::of(2000, 2, 28).is_leap_day());
}
