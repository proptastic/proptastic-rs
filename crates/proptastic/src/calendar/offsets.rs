//! [`Offsets`], what every fixed-offset domain draws by: offsets from UTC in whole minutes from
//! -18:00 to +18:00, the ones the editions all hold, and about one try in five an edge, nearest
//! UTC first, so a counterexample shrinks toward UTC (decision 81).

use super::EDGE_SHARE;
use crate::domains::Whole;
use crate::{Domain, Source};

/// The most minutes from UTC an offset is, either way.
const MOST_MINUTES: i64 = 18 * 60;

/// A signed number's key, as [`Whole`] orders them.
const SIGN: u128 = 1 << 127;

/// The edges, in seconds east of UTC, nearest UTC first, east before west where as near: UTC,
/// half and quarter hours, and the extremes in use and allowed.
const EDGES: [i32; 10] = [
    0,
    -(3 * 3_600 + 30 * 60),
    5 * 3_600 + 30 * 60,
    5 * 3_600 + 45 * 60,
    -(9 * 3_600 + 30 * 60),
    -12 * 3_600,
    12 * 3_600 + 45 * 60,
    14 * 3_600,
    18 * 3_600,
    -18 * 3_600,
];

/// An offset `seconds` east of UTC as Java's `ZoneOffset` writes it (decision 117): UTC's `Z`,
/// another its sign, hours and minutes, `+05:30` or `-03:00`, and its seconds where it has any, as a
/// zone's local mean time does, `+05:41:16`. Only a date type's feature draws an offset to show.
#[cfg(feature = "jiff")]
pub(crate) fn offset_text(seconds: i32) -> String {
    if seconds == 0 {
        return "Z".to_string();
    }
    let sign = if seconds < 0 { '-' } else { '+' };
    let east = seconds.unsigned_abs();
    let (hours, minutes, rest) = (east / 3_600, east / 60 % 60, east % 60);
    let text = format!("{sign}{hours:02}:{minutes:02}");
    match rest {
        0 => text,
        _ => format!("{text}:{rest:02}"),
    }
}

/// Fixed offsets from UTC, as seconds east of it, each a whole number of minutes.
#[derive(Debug, Clone)]
pub(crate) struct Offsets {
    minutes: Whole,
}

impl Offsets {
    pub(crate) fn new() -> Self {
        Self {
            minutes: Whole::new(key(-MOST_MINUTES), key(MOST_MINUTES), SIGN),
        }
    }
}

/// A signed number's key.
fn key(minutes: i64) -> u128 {
    (i128::from(minutes) as u128) ^ SIGN
}

impl Domain<i32> for Offsets {
    /// Whether it's an edge, and which; else its minutes, each as likely as another.
    fn draw(&self, source: &mut Source) -> i32 {
        let mark = source.mark();
        if source.edge(EDGE_SHARE) {
            let edge = EDGES[source.even(EDGES.len() as u64 - 1) as usize];
            source.plainly(mark, self, &edge, self.plain_choices(&edge));
            return edge;
        }
        let minutes = ((self.minutes.evenly(source) ^ SIGN) as i128) as i32;
        minutes * 60
    }

    /// No edge, then the offset's whole minutes.
    fn plain_choices(&self, seconds: &i32) -> Option<Vec<u64>> {
        let minutes = (seconds % 60 == 0).then_some(i64::from(seconds / 60))?;
        let index = self.minutes.choices_of(key(minutes))?;
        Some([0].into_iter().chain(index).collect())
    }
}

#[cfg(test)]
mod tests;
