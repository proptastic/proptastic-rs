//! A range of numbers as it was written, `10..=1`, so the error for one that holds nothing names
//! the range, not the bounds it became, and offers the range that does hold some.

use std::fmt::{self, Debug};
use std::ops::{Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};

/// A range's ends as written, either of them left out: `10..=1`, `5..5`, `..0`, `2..`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WrittenRange<T> {
    start: Option<T>,
    end: Option<T>,
    /// Whether the end is in the range, `..=`, rather than just past it, `..`.
    inclusive: bool,
}

/// Why a range holds no values, and the range to write in its place, if one is near: swapping
/// the ends of `10..=1`, or taking in the end of `5..5`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refusal<T> {
    pub(crate) reason: String,
    /// What to do, `Swap the bounds`, and the range that does it.
    pub(crate) fix: Option<(&'static str, WrittenRange<T>)>,
}

impl<T: Copy + PartialOrd + Debug> WrittenRange<T> {
    /// Whether the range holds a value of a domain from `least` to `most`, where `below` is the
    /// value before another, if there's one.
    pub(crate) fn holds(&self, least: T, most: T, below: impl Fn(T) -> Option<T>) -> bool {
        let min = self.start.unwrap_or(least);
        let max = match self.end {
            Some(end) if !self.inclusive => below(end),
            end => Some(end.unwrap_or(most)),
        };
        max.is_some_and(|max| min <= max)
    }

    /// Why this range holds no values, or `None` when `holds` says it holds some. `noun` names one
    /// of its values, `i32` or `size`, for the range that stops before the least of them.
    pub(crate) fn refusal(&self, holds: impl Fn(&Self) -> bool, noun: &str) -> Option<Refusal<T>> {
        if holds(self) {
            return None;
        }
        let refusal = |reason: String, fix| Some(Refusal { reason, fix });
        // An inclusive range that holds nothing holds nothing taken in either, so only one
        // that stops before its end is offered it.
        let taken_in = Self {
            inclusive: true,
            ..*self
        };
        match (self.start, self.end) {
            (Some(start), Some(end)) if start > end => {
                let swapped = Self {
                    start: Some(end),
                    end: Some(start),
                    ..*self
                };
                refusal(
                    format!("{start:?} is above {end:?}"),
                    Some(("Swap the bounds, or drop one", swapped)),
                )
            }
            (Some(start), Some(end)) if start == end => refusal(
                format!("it stops before {end:?}, where it starts"),
                Some(("Take its end in", taken_in)),
            ),
            (None, Some(end)) if holds(&taken_in) => refusal(
                format!("no {noun} is below {end:?}"),
                Some(("Take its end in", taken_in)),
            ),
            _ => refusal(format!("no {noun} is between its bounds"), None),
        }
    }
}

impl<T: Debug> fmt::Display for WrittenRange<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(start) = &self.start {
            write!(f, "{start:?}")?;
        }
        f.write_str(if self.inclusive { "..=" } else { ".." })?;
        if let Some(end) = &self.end {
            write!(f, "{end:?}")?;
        }
        Ok(())
    }
}

impl<T: Debug> Refusal<T> {
    /// The error for a domain written as `range` that holds no values.
    pub(crate) fn of_domain(&self, range: &WrittenRange<T>) -> String {
        let fix = self
            .fix
            .as_ref()
            .map_or_else(String::new, |(what, range)| format!("\n{what}:\n  {range}"));
        format!(
            "proptastic: {range} has no values, because {}.{fix}",
            self.reason
        )
    }
}

impl<T: Copy> From<&RangeInclusive<T>> for WrittenRange<T> {
    fn from(range: &RangeInclusive<T>) -> Self {
        Self {
            start: Some(*range.start()),
            end: Some(*range.end()),
            inclusive: true,
        }
    }
}

impl<T: Copy> From<&Range<T>> for WrittenRange<T> {
    fn from(range: &Range<T>) -> Self {
        Self {
            start: Some(range.start),
            end: Some(range.end),
            inclusive: false,
        }
    }
}

impl<T: Copy> From<&RangeFrom<T>> for WrittenRange<T> {
    fn from(range: &RangeFrom<T>) -> Self {
        Self {
            start: Some(range.start),
            end: None,
            inclusive: false,
        }
    }
}

impl<T: Copy> From<&RangeTo<T>> for WrittenRange<T> {
    fn from(range: &RangeTo<T>) -> Self {
        Self {
            start: None,
            end: Some(range.end),
            inclusive: false,
        }
    }
}

impl<T: Copy> From<&RangeToInclusive<T>> for WrittenRange<T> {
    fn from(range: &RangeToInclusive<T>) -> Self {
        Self {
            start: None,
            end: Some(range.end),
            inclusive: true,
        }
    }
}

#[cfg(test)]
mod tests;
