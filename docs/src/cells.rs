//! "Dates and times": a spreadsheet's cells, their dates as serials, read in and written out.

use jiff::civil::{Date, DateTime, date, datetime};
use jiff::{SignedDuration, ToSpan};
use proptastic::SourceForm;

// snippet: import-export
const MARCH_1900: Date = date(1900, 3, 1);

/// The date of a 1900-system cell: Excel's serial 1 is 1 January 1900.
pub fn import_date(serial: f64) -> Date {
    let day = serial.floor() as i64;
    if day < 61 {
        date(1899, 12, 31) + day.days()
    } else {
        date(1899, 12, 30) + day.days()
    }
}

/// A date's 1900-system serial, a day lower before March 1900.
pub fn export_date(day: Date) -> f64 {
    let mut zero = date(1899, 12, 30);
    if day < MARCH_1900 {
        zero += 1.day();
    }
    f64::from((day - zero).get_days())
}
// end snippet

/// The spreadsheet's two systems of serials: Excel's default, and the old Mac's.
#[derive(Debug, Clone, Copy, PartialEq, SourceForm)]
pub enum DateSystem {
    Excel1900,
    Excel1904,
}

/// Nanoseconds in a day.
const DAY: f64 = 86_400e9;

impl DateSystem {
    /// The moment serial 0 stands for; Excel 1900's from 1 March 1900 on.
    fn zero(self) -> DateTime {
        match self {
            Self::Excel1900 => datetime(1899, 12, 30, 0, 0, 0, 0),
            Self::Excel1904 => datetime(1904, 1, 1, 0, 0, 0, 0),
        }
    }
}

/// A date and time from 1 March 1900 as a serial: days, and the time as a fraction of one.
pub fn to_serial(time: DateTime, system: DateSystem) -> f64 {
    let since = time.duration_since(system.zero());
    since.as_nanos() as f64 / DAY
}

/// The date and time of a serial from 1 March 1900, to the millisecond a cell keeps.
pub fn from_serial(serial: f64, system: DateSystem) -> DateTime {
    let millis = (serial * DAY / 1e6).round() as i64;
    system.zero() + SignedDuration::from_millis(millis)
}
