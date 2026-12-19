//! `durations::<T>()`, lengths of time (decision 81, E24): with no feature, std's [`Duration`],
//! which is unsigned, so from zero up only. Each is drawn as its whole seconds, then one try in 8 a
//! fraction of a second, and about one try in five an edge: zero, a nanosecond, a second, 23 hours,
//! a day or 25 hours.

use std::fmt::Debug;
use std::time::Duration;

use super::integers::Integers;
use crate::arbitrary::{Arbitrary, ByType};
use crate::form::Form;
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes, integers};

/// How often a draw is an edge: the contract's `calendar.edgeShare`.
const EDGE_SHARE: f64 = 0.2;

/// How often a length has a fraction of a second: one try in 8.
const FRACTION: f64 = 1.0 / 8.0;

/// Nanoseconds in a second.
const NANOS: u32 = 1_000_000_000;

/// Seconds in a day.
const DAY: i128 = 86_400;

/// The longest a length is unless bounded: the dates' window, 73,414 days, less a nanosecond, so
/// any two instants of the window are at most this far apart.
const LONGEST: Parts = Parts {
    seconds: 73_414 * DAY - 1,
    nanos: NANOS - 1,
};

/// The edges, each either way where the type has both, the shortest first: zero, a nanosecond, a
/// second, 23 hours, a day and 25 hours.
const EDGES: [Parts; 6] = [
    Parts::whole(0),
    Parts {
        seconds: 0,
        nanos: 1,
    },
    Parts::whole(1),
    Parts::whole(23 * 3_600),
    Parts::whole(DAY),
    Parts::whole(25 * 3_600),
];

/// A length of time as its whole seconds, toward negative infinity, and the nanoseconds after them,
/// from 0 to 999,999,999: so every type's lengths, signed or not, compare as these do.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Parts {
    seconds: i128,
    nanos: u32,
}

impl Parts {
    /// `seconds`, toward negative infinity, and `nanos` after them.
    #[cfg(feature = "jiff")]
    pub(crate) const fn of(seconds: i128, nanos: u32) -> Self {
        Self { seconds, nanos }
    }

    /// As Java's `Duration` writes it (decision 117): `PT0S`; the hours, minutes and seconds there
    /// are, `PT25H` or `PT1M30.5S`, the seconds' fraction without its trailing zeros; and each part
    /// of a negative length negative, `PT-1M-30S` or `PT-0.5S`.
    pub(crate) fn shown(self) -> String {
        let (seconds, nanos) = (self.seconds, self.nanos);
        if seconds == 0 && nanos == 0 {
            return "PT0S".to_string();
        }
        // Toward zero, as the parts are written: -1.5 seconds is -1 and half a second.
        let toward_zero = if seconds < 0 && nanos > 0 {
            seconds + 1
        } else {
            seconds
        };
        let (hours, minutes, rest) = (
            toward_zero / 3_600,
            toward_zero % 3_600 / 60,
            toward_zero % 60,
        );
        let mut out = String::from("PT");
        if hours != 0 {
            out.push_str(&format!("{hours}H"));
        }
        if minutes != 0 {
            out.push_str(&format!("{minutes}M"));
        }
        if rest == 0 && nanos == 0 {
            return out;
        }
        if seconds < 0 && rest == 0 {
            out.push('-');
        }
        out.push_str(&rest.to_string());
        if nanos > 0 {
            let fraction = if seconds < 0 { NANOS - nanos } else { nanos };
            out.push_str(format!(".{fraction:09}").trim_end_matches('0'));
        }
        out.push('S');
        out
    }

    /// A whole number of seconds.
    const fn whole(seconds: i128) -> Self {
        Self { seconds, nanos: 0 }
    }

    /// The length a nanosecond longer, or shorter.
    fn step(self, longer: bool) -> Self {
        match (longer, self.nanos) {
            (true, nanos) if nanos == NANOS - 1 => Self::whole(self.seconds + 1),
            (true, nanos) => Self {
                nanos: nanos + 1,
                ..self
            },
            (false, 0) => Self {
                seconds: self.seconds - 1,
                nanos: NANOS - 1,
            },
            (false, nanos) => Self {
                nanos: nanos - 1,
                ..self
            },
        }
    }

    /// The whole length in nanoseconds: a grid's step.
    pub(crate) fn nanos_in(self) -> i128 {
        self.seconds * i128::from(NANOS) + i128::from(self.nanos)
    }

    /// The same length the other way.
    fn negated(self) -> Self {
        match self.nanos {
            0 => Self::whole(-self.seconds),
            nanos => Self {
                seconds: -self.seconds - 1,
                nanos: NANOS - nanos,
            },
        }
    }
}

/// A type of length of time `durations::<T>()` draws: std's [`Duration`], and with a feature, that
/// crate's. Sealed: proptastic draws its own.
pub trait Length: Copy + Debug + PartialEq + sealed::Parted {}

pub(crate) mod sealed {
    use super::Parts;

    /// A length by its parts.
    pub trait Parted: Sized {
        /// The shortest the type holds.
        const LEAST: Parts;
        /// The longest the type holds.
        const MOST: Parts;
        fn parts(self) -> Parts;
        /// The length of `parts`, which is between [`LEAST`](Self::LEAST) and
        /// [`MOST`](Self::MOST).
        fn from_parts(parts: Parts) -> Self;
    }
}

/// std's lengths, which are unsigned: zero is the shortest.
impl Length for Duration {}

impl sealed::Parted for Duration {
    const LEAST: Parts = Parts::whole(0);
    const MOST: Parts = Parts {
        seconds: u64::MAX as i128,
        nanos: NANOS - 1,
    };

    fn parts(self) -> Parts {
        Parts {
            seconds: i128::from(self.as_secs()),
            nanos: self.subsec_nanos(),
        }
    }

    fn from_parts(parts: Parts) -> Self {
        Duration::new(parts.seconds as u64, parts.nanos)
    }
}

/// Lengths of time of type `T`, within any two instants of the dates' window, 73,414 days, unless
/// bounded with `.at_least`, `.at_most`, `.greater_than` and `.less_than`: whole seconds most
/// tries, a fraction of a second one try in 8, and about one try in five an edge, zero, a
/// nanosecond, a second, 23 hours, a day or 25 hours. A counterexample shrinks toward zero, or the
/// bound nearest it (decision 81).
///
/// std's [`Duration`] is unsigned, so `durations::<Duration>()` draws from zero up only: where
/// Java's edition draws a length either way, this draws its half from zero.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use proptastic::{durations, for_all};
///
/// for_all(durations::<Duration>().at_most(Duration::from_secs(3_600)))
///     .id("a_timeout_fits_in_an_hour")
///     .check(|timeout| assert!(timeout.as_secs() <= 3_600));
/// ```
pub fn durations<T: Length>() -> Durations<T> {
    let low = T::LEAST.max(LONGEST.negated());
    let high = T::MOST.min(LONGEST);
    let said = format!("durations::<{}>()", short_name::<T>());
    Durations::between(said, low, high)
}

/// The edges within `[low, high]`, each either way, the shortest first, as [`EDGES`] are.
fn edges_within(low: Parts, high: Parts) -> Vec<Parts> {
    let either_way = EDGES.into_iter().flat_map(|edge| [edge, edge.negated()]);
    let mut edges: Vec<Parts> = Vec::new();
    for signed in either_way.filter(|signed| low <= *signed && *signed <= high) {
        if !edges.contains(&signed) {
            edges.push(signed);
        }
    }
    edges
}

/// The type's name without its path, as a turbofish names it: `Duration`.
pub(crate) fn short_name<T>() -> &'static str {
    let name = std::any::type_name::<T>();
    name.rsplit("::").next().unwrap_or(name)
}

/// Lengths of time of type `T`: made by [`durations`].
#[derive(Debug, Clone)]
pub struct Durations<T> {
    /// How the domain was written, `durations::<Duration>().at_least(…)`, for an error to quote.
    said: String,
    low: Parts,
    high: Parts,
    /// The whole seconds, each counted from the nearest second to zero.
    seconds: Integers<i128>,
    /// The edges within the bounds, the shortest first.
    edges: Vec<Parts>,
    of: std::marker::PhantomData<fn() -> T>,
}

impl<T: Length> Durations<T> {
    #[track_caller]
    fn between(said: String, low: Parts, high: Parts) -> Self {
        if low > high {
            panic!(
                "proptastic: {said} has no values, because {:?} is after {:?}.\nSwap the bounds, \
                 or drop one.",
                T::from_parts(low),
                T::from_parts(high)
            );
        }
        Self {
            said,
            low,
            high,
            seconds: integers::<i128>()
                .without_widths()
                .at_least(low.seconds)
                .at_most(high.seconds),
            edges: edges_within(low, high),
            of: std::marker::PhantomData,
        }
    }

    /// `length` or longer.
    #[track_caller]
    pub fn at_least(self, length: T) -> Self {
        let said = self.word("at_least", length);
        Self::between(said, length.parts(), self.high)
    }

    /// `length` or shorter.
    #[track_caller]
    pub fn at_most(self, length: T) -> Self {
        let said = self.word("at_most", length);
        Self::between(said, self.low, length.parts())
    }

    /// Longer than `length`.
    ///
    /// # Panics
    ///
    /// When no length is longer than `length`, or the bounds leave none to draw.
    #[track_caller]
    pub fn greater_than(self, length: T) -> Self {
        let said = self.word("greater_than", length);
        if length.parts() == T::MOST {
            panic!(
                "proptastic: {said} has no values, because no length is longer than {length:?}."
            );
        }
        Self::between(said, length.parts().step(true), self.high)
    }

    /// Shorter than `length`.
    ///
    /// # Panics
    ///
    /// When no length is shorter than `length`, or the bounds leave none to draw.
    #[track_caller]
    pub fn less_than(self, length: T) -> Self {
        let said = self.word("less_than", length);
        if length.parts() == T::LEAST {
            panic!(
                "proptastic: {said} has no values, because no length is shorter than {length:?}."
            );
        }
        Self::between(said, self.low, length.parts().step(false))
    }

    /// How this domain is written with `word(length)` after it.
    fn word(&self, word: &str, length: T) -> String {
        format!("{}.{word}({length:?})", self.said)
    }

    /// The nanoseconds a length of `second` whole seconds can have: from the low bound's, on its
    /// second, to the high bound's, on its.
    fn nanos_on(&self, second: i128) -> (u32, u32) {
        let least = if second == self.low.seconds {
            self.low.nanos
        } else {
            0
        };
        let most = if second == self.high.seconds {
            self.high.nanos
        } else {
            NANOS - 1
        };
        (least, most)
    }

    /// A length drawn plainly: a whole second within the range, then its fraction, if it has one.
    fn plainly(&self, source: &mut Source) -> Parts {
        let seconds = self.seconds.draw(source);
        let (least, most) = self.nanos_on(seconds);
        if least == most || !source.flag(FRACTION) {
            return Parts {
                seconds,
                nanos: least,
            };
        }
        let nanos = least + source.choice(u64::from(most - least)) as u32;
        Parts { seconds, nanos }
    }
}

impl<T: Length> Domain<T> for Durations<T> {
    fn draw(&self, source: &mut Source) -> T {
        let mark = source.mark();
        if !self.edges.is_empty() && source.edge(EDGE_SHARE) {
            let at = source.even(self.edges.len() as u64 - 1) as usize;
            let edge = T::from_parts(self.edges[at]);
            source.plainly(mark, self, &edge, self.plain_choices(&edge));
            return edge;
        }
        T::from_parts(self.plainly(source))
    }

    /// Whether there's an edge, then the length's seconds and any fraction.
    fn plain_choices(&self, length: &T) -> Option<Vec<u64>> {
        let Parts { seconds, nanos } = length.parts();
        let (least, most) = self.nanos_on(seconds);
        let index = self.seconds.plain_choices(&seconds)?;
        if nanos < least || nanos > most {
            return None;
        }
        let fraction = match (least == most, nanos == least) {
            (true, _) => vec![],
            (false, true) => vec![0],
            (false, false) => vec![1, u64::from(nanos - least)],
        };
        let edge = (!self.edges.is_empty()).then_some(0);
        Some(edge.into_iter().chain(index).chain(fraction).collect())
    }
}

impl<T: Length + SourceForm> Writes<T> for Durations<T> {
    writes_by_type!(self, T);
}

/// As [`durations`] draws them: from zero up to the dates' window, 73,414 days.
impl Arbitrary for Duration {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        durations::<Duration>().draw(source)
    }
}

/// `Duration::from_secs(5)`, `Duration::from_nanos(1)` or `Duration::new(5, 300)`, the shortest
/// that says it; shown as Java's `Duration` writes it, `PT5.0000003S`.
impl SourceForm for Duration {
    fn source_form(&self) -> Option<Form> {
        Some(Form::text(written(*self)))
    }

    fn shown(&self) -> Form {
        Form::text(sealed::Parted::parts(*self).shown())
    }
}

/// `length` as the shortest constructor that says it: `Duration::from_secs(5)`.
pub(crate) fn written(length: Duration) -> String {
    match (length.as_secs(), length.subsec_nanos()) {
        (seconds, 0) => format!("Duration::from_secs({seconds})"),
        (0, nanos) => format!("Duration::from_nanos({nanos})"),
        (seconds, nanos) => format!("Duration::new({seconds}, {nanos})"),
    }
}

#[cfg(test)]
mod tests;
