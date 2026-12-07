//! "Dates and times": a desk's business calendar, weekends and holidays, which the page's
//! properties check.

use std::collections::HashSet;

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};

// snippet: business-calendar
/// The days a desk doesn't trade: its weekend, and its holidays.
pub struct BusinessCalendar {
    pub weekend: HashSet<Weekday>,
    pub holidays: HashSet<Date>,
}

impl BusinessCalendar {
    pub fn is_business_day(&self, day: Date) -> bool {
        !self.weekend.contains(&day.weekday()) && !self.holidays.contains(&day)
    }

    /// The day itself if it's a business day, else the next one.
    pub fn following(&self, day: Date) -> Date {
        let mut next = day;
        while !self.is_business_day(next) {
            next += 1.day();
        }
        next
    }

    /// Following, unless that leaves the month: then the business day before.
    pub fn modified_following(&self, day: Date) -> Date {
        let next = self.following(day);
        if next.month() == day.month() {
            return next;
        }
        let mut before = day - 1.day();
        while !self.is_business_day(before) {
            before -= 1.day();
        }
        before
    }

    /// `days` business days after `day`; before it when negative.
    pub fn plus_business_days(&self, day: Date, days: i32) -> Date {
        let step = days.signum();
        let mut at = day;
        let mut left = days.unsigned_abs();
        while left > 0 {
            at += step.days();
            if self.is_business_day(at) {
                left -= 1;
            }
        }
        at
    }

    /// The business days in [from, to), negative when to is before from.
    pub fn business_days_between(&self, from: Date, to: Date) -> i32 {
        if to < from {
            return -self.business_days_between(to, from);
        }
        let mut count = 0;
        let mut day = from;
        while day < to {
            if self.is_business_day(day) {
                count += 1;
            }
            day += 1.day();
        }
        count
    }
}
// end snippet
