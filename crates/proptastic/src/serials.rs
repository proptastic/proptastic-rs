//! The `serials` module (decision 85), behind the feature of that name: spreadsheet serial dates.
//! `.in_serials(Serial::Excel1900)` on a `dates()` or `date_times()` domain draws each value's
//! serial in the system, an `f64`, so `.excluding`, `.every`, the calendar's edges and the anchor
//! all carry over, and a counterexample shrinks with its date, to 36,892.0 in Excel 1900 and OLE
//! Automation, 35,430.0 in Excel 1904.
//!
//! ```
//! # #[cfg(feature = "jiff")] {
//! use jiff::civil::Date;
//! use proptastic::serials::Serial;
//! use proptastic::{dates, for_all};
//!
//! for_all(dates::<Date>().in_serials(Serial::Excel1900))
//!     .id("a_serial_date_is_a_whole_day")
//!     .check(|serial| assert_eq!(serial.fract(), 0.0));
//! # }
//! ```

// With no date type's feature on, nothing makes a serial domain: `Serial` is there, the rest
// waits for `jiff`'s dates.
#![cfg_attr(
    not(feature = "jiff"),
    allow(
        dead_code,
        reason = "a serial domain draws the dates a date type's feature brings"
    )
)]

use crate::calendar::{DAY, DateTime, Day, Days, EDGE_SHARE, Time};
use crate::domains::stamps::Stamps;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes};

/// A system of spreadsheet serial dates, a date and time as a number of days.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Serial {
    /// Excel's default: serial 1 is 1 January 1900, and serial 60 is 29 February 1900, a day that
    /// never was, kept from Lotus 1-2-3; from 1 March 1900, serial 61, a serial is the days since
    /// 30 December 1899. Nothing before 1900.
    Excel1900,
    /// Excel's other system, once the Mac's default: serial 0 is 1 January 1904, 1,462 below
    /// 1900's.
    Excel1904,
    /// OLE Automation's, as .NET's `DateTime.ToOADate` writes it: the days since midnight, 30
    /// December 1899, from 1 January 100; a negative value's fraction counts forward from its
    /// day, so -1.25 is 06:00 on 29 December 1899.
    OleAutomation,
}

/// How often a serial edge is drawn: about as often as one calendar class is.
const SHARE: f64 = EDGE_SHARE / 8.0;

/// Day 0 of OLE Automation, and of Excel 1900 from 1 March 1900 on.
const OLE_ZERO: Day = Day::of(1899, 12, 30);

/// Day 0 of Excel 1904.
const EXCEL_1904_ZERO: Day = Day::of(1904, 1, 1);

/// 1 March 1900, serial 61 in Excel 1900: the day after the 29 February that never was.
const MARCH_1900: Day = Day::of(1900, 3, 1);

/// The last date every system holds: 31 December 9999, serial 2,958,465 in Excel 1900.
const LAST: Day = Day::of(9_999, 12, 31);

/// Times of day whose fractions are edges: 0, 0.5, a millisecond, and under half a millisecond
/// before 1, which rounding to milliseconds carries into the next day.
const TIMES: [Time; 4] = [Time(0), Time(DAY / 2), Time(1_000_000), Time(DAY - 400_000)];

/// The first date `system` holds.
fn first(system: Serial) -> Day {
    match system {
        Serial::Excel1900 => Day::of(1900, 1, 1),
        Serial::Excel1904 => EXCEL_1904_ZERO,
        Serial::OleAutomation => Day::of(100, 1, 1),
    }
}

/// `date`'s whole serial in `system`.
fn day(date: Day, system: Serial) -> i64 {
    match system {
        Serial::Excel1900 => date.0 - OLE_ZERO.0 - i64::from(date < MARCH_1900),
        Serial::Excel1904 => date.0 - EXCEL_1904_ZERO.0,
        Serial::OleAutomation => date.0 - OLE_ZERO.0,
    }
}

/// `at`'s serial: its date's, and its time of day as a fraction of a day, after the day, so a
/// negative OLE Automation value's fraction counts forward: 06:00 on 29 December 1899 is -1.25.
pub(crate) fn serial_of(at: DateTime, system: Serial) -> f64 {
    let day = day(at.day, system) as f64;
    let fraction = at.time.0 as f64 / DAY as f64;
    if day < 0.0 {
        day - fraction
    } else {
        day + fraction
    }
}

/// The date and time whose serial in `system` is `serial`: none where none is, as for Excel
/// 1900's 0 and 60, and none before the system's first day, which it doesn't hold: Excel 1900's 0
/// would be 31 December 1899, a day before its serial 1 (decision 85).
pub(crate) fn at(serial: f64, system: Serial) -> Option<DateTime> {
    // Not a number falls through: its date's serial is never equal to it.
    if serial.abs() > 1e7 {
        return None;
    }
    let whole = serial.trunc();
    let zero = match system {
        Serial::Excel1904 => EXCEL_1904_ZERO,
        _ => OLE_ZERO,
    };
    let mut date = zero.plus(whole as i64);
    if system == Serial::Excel1900 && date < MARCH_1900 {
        date = date.plus(1);
    }
    if date < first(system) {
        return None;
    }
    let nanos = ((serial - whole).abs() * DAY as f64).round() as u64;
    // A fraction that rounds to a whole day reads as the next day's midnight, which isn't it.
    let at = DateTime {
        day: date,
        time: Time(nanos),
    };
    (serial_of(at, system) == serial).then_some(at)
}

/// The serials `system` has that a range of dates, `(first, last)`, reaches but that no real date
/// in it gives, or that sit where systems meet, the first the one a failure shrinks to: in Excel
/// 1900 the fictitious 60, 0, then 59 and 61 either side, and 1,462, where 1904's 0 falls; in
/// OLE Automation, -1.25 for date-times, -1, and 0.
fn edges(system: Serial, (low, high): (Day, Day), times: bool) -> Vec<f64> {
    let within = |date: Day| (low..=high).contains(&date);
    let mut edges = Vec::new();
    match system {
        Serial::Excel1900 => {
            if low <= Day::of(1900, 2, 28) && high >= MARCH_1900 {
                edges.push(60.0);
            }
            if low <= Day::of(1900, 1, 1) {
                edges.push(0.0);
            }
            let others = [
                (59.0, Day::of(1900, 2, 28)),
                (61.0, MARCH_1900),
                (1_462.0, EXCEL_1904_ZERO),
            ];
            edges.extend(
                others
                    .into_iter()
                    .filter(|(_, date)| within(*date))
                    .map(|(serial, _)| serial),
            );
        }
        Serial::Excel1904 => edges.extend(within(EXCEL_1904_ZERO).then_some(0.0)),
        Serial::OleAutomation => {
            let before = OLE_ZERO.plus(-1);
            edges.extend((times && within(before)).then_some(-1.25));
            edges.extend(within(before).then_some(-1.0));
            edges.extend(within(OLE_ZERO).then_some(0.0));
        }
    }
    edges
}

/// The range a date domain from `low` to `high` takes in `system`, as `said`: refused where a
/// bound said is outside what the system holds; a lower end left unsaid moves up to its first.
#[track_caller]
pub(crate) fn range(
    said: &str,
    (low, high): (Day, Day),
    low_said: bool,
    system: Serial,
) -> (Day, Day) {
    let first = first(system);
    if high > LAST || (low_said && low < first) {
        panic!(
            "proptastic: {said}.in_serials(Serial::{system:?}) draws dates from {first} to {LAST}, \
             which {system:?} holds; bound them within it"
        );
    }
    (low.max(first), high)
}

/// What a serial domain draws the values of: dates, each at midnight, or dates and times.
#[derive(Clone)]
pub(crate) enum Values {
    Dates(Days),
    Stamps(Box<Stamps>),
}

impl Values {
    fn draw(&self, source: &mut Source) -> DateTime {
        match self {
            Self::Dates(days) => DateTime {
                day: days.draw(source),
                time: Time(0),
            },
            Self::Stamps(stamps) => stamps.draw_at(source),
        }
    }

    fn plain_choices(&self, at: DateTime) -> Option<Vec<u64>> {
        match self {
            Self::Dates(days) => (at.time == Time(0)).then(|| days.plain_choices(&at.day))?,
            Self::Stamps(stamps) => stamps.plain_choices_at(at),
        }
    }
}

/// Dates or dates and times as serial numbers in one [`Serial`] system: made by `.in_serials(…)`
/// on [`dates`](crate::dates) or [`date_times`](crate::date_times). Each drawn value, edges and
/// all, converted, so a counterexample shrinks with the date. One more class of edges joins the
/// calendar's, drawn about as often as one of them: the serials no real date gives, and, for
/// date-times, the times whose fraction of a day is 0, 0.5, a millisecond, or under half a
/// millisecond before 1.
#[derive(Clone)]
pub struct InSerials {
    values: Values,
    system: Serial,
    serials: Vec<f64>,
    times: bool,
}

impl InSerials {
    /// The serials of `values`, in the range `range`, with the times' edges if `times`.
    #[cfg_attr(
        not(feature = "jiff"),
        expect(
            dead_code,
            reason = "dates and date-times come with a date type's feature"
        )
    )]
    pub(crate) fn new(values: Values, system: Serial, range: (Day, Day), times: bool) -> Self {
        Self {
            values,
            system,
            serials: edges(system, range, times),
            times,
        }
    }

    /// How many edges it has: its serials', and the times'.
    fn edges(&self) -> usize {
        self.serials.len() + if self.times { TIMES.len() } else { 0 }
    }
}

impl Domain<f64> for InSerials {
    /// The value first, then whether to put an edge in its place: so an edge's choices are the
    /// value's and more, never fewer, and a counterexample shrinks to the anchor's serial, not to
    /// the edge a shorter path reached first.
    fn draw(&self, source: &mut Source) -> f64 {
        let mark = source.mark();
        let value = self.values.draw(source);
        let edges = self.edges();
        if edges == 0 || !source.edge(SHARE) {
            return serial_of(value, self.system);
        }
        let pick = source.even(edges as u64 - 1) as usize;
        let edge = match self.serials.get(pick) {
            Some(&serial) => serial,
            None => {
                let time = TIMES[pick - self.serials.len()];
                serial_of(
                    DateTime {
                        day: value.day,
                        time,
                    },
                    self.system,
                )
            }
        };
        source.plainly(mark, self, &edge, self.plain_choices(&edge));
        edge
    }

    /// The date and time's choices, where a real one has the serial, then no edge.
    fn plain_choices(&self, serial: &f64) -> Option<Vec<u64>> {
        let plain = self.values.plain_choices(at(*serial, self.system)?)?;
        let edge = (self.edges() > 0).then_some(0);
        Some(plain.into_iter().chain(edge).collect())
    }
}

/// Written as `f64`s are.
impl Writes<f64> for InSerials {
    writes_by_type!(self, f64);
}

#[cfg(test)]
mod tests;
