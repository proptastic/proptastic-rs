use jiff::ToSpan;
use jiff::civil::date;

use super::*;
use crate::domains::Date as _;

/// A date's day counts from 1 January 1970, as jiff's own arithmetic does, and back, to the ends
/// of what the type holds.
#[test]
fn a_date_converts_to_its_day_and_back() {
    let epoch = date(1970, 1, 1);
    for day in [
        Date::MIN,
        date(1900, 3, 1),
        epoch,
        date(2000, 2, 29),
        Date::MAX,
    ] {
        let days = i64::from(epoch.until(day).unwrap().get_days());
        assert_eq!(day.epoch_day(), days, "{day}");
        assert_eq!(Date::of_epoch_day(days), day);
    }
    assert_eq!(Date::FIRST, Date::MIN.epoch_day());
    assert_eq!(Date::LAST, Date::MAX.epoch_day());
    assert_eq!(
        date(2001, 1, 1).checked_add(1.day()).unwrap().epoch_day(),
        11_324
    );
}

/// Monday is 0 and Sunday 6, as the calendar counts them.
#[test]
fn a_weekday_counts_from_monday() {
    assert_eq!(Date::monday_zero(Weekday::Monday), 0);
    assert_eq!(Date::monday_zero(Weekday::Sunday), 6);
}
