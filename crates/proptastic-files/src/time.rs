//! A moment as the events write it, ISO-8601 in UTC to the millisecond,
//! `2026-12-02T21:24:13.120Z`, read into milliseconds since the Unix epoch, so an event can be
//! compared with when the CLI started the host (decision 61) without trusting a file's time.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A moment, in milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instant(i64);

impl Instant {
    /// Reads `2026-12-02T21:24:13.120Z`; the fraction may have any number of digits, or none, and
    /// the zone must be `Z`, as every edition writes it. `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
        let [year, month, day] = fields(date, '-')?;
        let (time, fraction) = time.split_once('.').unwrap_or((time, ""));
        let [hour, minute, second] = fields(time, ':')?;
        let valid = (1..=12).contains(&month)
            && (1..=days_in(year, month)).contains(&day)
            && hour < 24
            && minute < 60
            && second < 61;
        if !valid {
            return None;
        }
        let millis = millis_of(fraction)?;
        let seconds =
            days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second;
        Some(Self(seconds * 1_000 + millis))
    }

    /// The moment `time` is, to the millisecond, `None` before 1970.
    pub fn from_system(time: SystemTime) -> Option<Self> {
        let since = time.duration_since(UNIX_EPOCH).ok()?;
        i64::try_from(since.as_millis()).ok().map(Self)
    }

    /// The moment as the events write it, `2026-12-02T21:24:13.120Z`: what [`Instant::parse`]
    /// reads.
    pub fn written(self) -> String {
        let (days, rest) = (self.0.div_euclid(86_400_000), self.0.rem_euclid(86_400_000));
        let (year, month, day) = civil_from_days(days);
        let (seconds, millis) = (rest / 1_000, rest % 1_000);
        format!(
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
            seconds / 3_600,
            seconds / 60 % 60,
            seconds % 60
        )
    }

    /// Milliseconds since the Unix epoch.
    pub fn millis(self) -> i64 {
        self.0
    }

    /// As a system time.
    pub fn to_system(self) -> SystemTime {
        let millis = self.0.unsigned_abs();
        if self.0 >= 0 {
            UNIX_EPOCH + Duration::from_millis(millis)
        } else {
            UNIX_EPOCH - Duration::from_millis(millis)
        }
    }
}

/// The three numbers of `2026-12-02` or `21:24:13`, each all digits.
fn fields(text: &str, separator: char) -> Option<[i64; 3]> {
    let mut parts = text.split(separator);
    let mut next = || {
        parts
            .next()
            .filter(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|part| part.parse::<i64>().ok())
    };
    let found = [next()?, next()?, next()?];
    parts.next().is_none().then_some(found)
}

/// The milliseconds of a fraction of a second's digits: `120` is 120, `5` is 500, `1239` is 123.
fn millis_of(fraction: &str) -> Option<i64> {
    if !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits: String = fraction.chars().chain("000".chars()).take(3).collect();
    digits.parse().ok()
}

/// The year, month and day `days` after 1970-01-01, as Howard Hinnant's `civil_from_days` works it
/// out: the inverse of `days_from_civil`.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn days_in(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since 1970-01-01 of a date in the proleptic Gregorian calendar: Howard Hinnant's
/// `days_from_civil`.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_from_march = (month + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_read_to_the_millisecond() {
        let read = |text| Instant::parse(text).map(Instant::millis);
        assert_eq!(read("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(read("1970-01-01T00:00:00.001Z"), Some(1));
        assert_eq!(read("2026-12-03T03:56:15.007Z"), Some(1_796_270_175_007));
        assert_eq!(read("2000-02-29T12:00:00.5Z"), Some(951_825_600_500));
        assert_eq!(read("2000-02-29T12:00:00.5009Z"), Some(951_825_600_500));
        assert_eq!(read("1969-12-31T23:59:59Z"), Some(-1_000));
    }

    #[test]
    fn what_isnt_a_moment_in_utc_is_none() {
        for text in [
            "",
            "2026-12-03",
            "2026-12-03T03:56:15",
            "2026-12-03T03:56:15+01:00",
            "2026-13-03T03:56:15Z",
            "2026-02-29T03:56:15Z",
            "2026-04-31T03:56:15Z",
            "2026-12-03T24:00:00Z",
            "2026-12-03T23:60:00Z",
            "2026-12-03T23:00:61Z",
            "2026-12-03T23:00:00.x1Z",
            "2026-12-03T23:00Z",
            "2026-12-03-01T23:00:00Z",
            "+2026-12-03T23:00:00Z",
        ] {
            assert_eq!(Instant::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_moment_is_a_system_time_both_ways() {
        let now = Instant::parse("2026-12-03T03:56:15.007Z").unwrap();
        assert_eq!(Instant::from_system(now.to_system()), Some(now));
        let before = Instant::parse("1969-12-31T23:59:59Z").unwrap();
        assert_eq!(Instant::from_system(before.to_system()), None);
        assert!(before < now);
    }

    #[test]
    fn february_has_its_leap_days() {
        assert_eq!(days_in(2024, 2), 29);
        assert_eq!(days_in(1900, 2), 28);
        assert_eq!(days_in(2000, 2), 29);
        assert_eq!(days_in(2026, 2), 28);
        assert_eq!(days_in(2026, 6), 30);
        assert_eq!(days_in(2026, 12), 31);
    }

    #[test]
    fn a_moment_is_written_as_it_is_read() {
        for text in [
            "2026-12-02T21:24:13.120Z",
            "1970-01-01T00:00:00.000Z",
            "2000-02-29T23:59:59.999Z",
            "2400-03-01T00:00:00.001Z",
        ] {
            assert_eq!(Instant::parse(text).unwrap().written(), text);
        }
    }
}
