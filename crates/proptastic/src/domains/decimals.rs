//! `decimals()`, behind the `rust_decimal` feature: the `rust_decimal` crate's exact `Decimal`s,
//! from two choices, the places after the point and then the unscaled whole number at them
//! (decision 82, E24). Drawn by type too, `any::<Decimal>()`, and written in a pin line as the
//! text it parses from, so its places are kept.

use rust_decimal::Decimal;

use super::integers::Integers;
use crate::arbitrary::{Arbitrary, ByType};
use crate::form::Form;
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes, integers};

/// How often a draw is an edge: the contract's `calendar.edgeShare`.
const EDGE_SHARE: f64 = 0.2;

/// The most places after the point unless `.places(n)` says.
const PLACES: u32 = 10;

/// The most places a `Decimal` holds, past which `.places(n)` is refused (R33).
const MOST_PLACES: u32 = Decimal::MAX_SCALE;

/// The kinds of edge, in the order a choice picks them: zero at the most places, a tie, the value
/// at the most places, the value at one place more (decision 82); a tie further along, just below
/// a tie, a negative tie, and the value's unscaled digits at a scale of -2 (decision 158).
const EDGE_KINDS: u64 = 8;

/// The kind of edge that's a tie further along, whose place is a choice of its own.
const FURTHER_TIE: u64 = 4;

/// Exact decimals, the `rust_decimal` crate's [`Decimal`]s: `decimals().at_least(Decimal::ZERO)
/// .places(2)` for an amount in cents. Each is drawn as its places after the point, from 0 to
/// [`places`](Decimals::places)' most, 10 unless said, then its unscaled whole number in one 64-bit
/// choice, from 0 outwards as integers are; so a counterexample shrinks toward fewer places, then
/// toward zero, or the bound nearest it. About one try in five is an edge: zero at the most places,
/// a tie halfway between two values, the drawn value's digits at the most places, the drawn
/// value at one place more, equal but written apart, as `1.0` and `1.00` are; a tie at a place
/// further along, `1.2005` from `1.2`, or just below one, `1.2499`; a negative tie, `-1.25`; or the
/// value's digits a hundred times over at no places, `1200` from `1.2`, which Java writes at a
/// negative scale and `Decimal` can't hold (decision 158). Rounding twice, to three places and then
/// two, turns `0.4445` into `0.45`: ties at every place find it.
///
/// # Examples
///
/// ```
/// use proptastic::{decimals, for_all};
/// use rust_decimal::Decimal;
///
/// for_all(decimals().at_least(Decimal::ZERO).places(2))
///     .id("an_amount_has_at_most_two_places")
///     .check(|amount| assert!(amount.scale() <= 2 && amount >= Decimal::ZERO));
/// ```
#[cfg_attr(docsrs, doc(cfg(feature = "rust_decimal")))]
pub fn decimals() -> Decimals {
    Decimals::new("decimals()".to_string(), None, None, PLACES)
}

/// One end of a range of decimals: a value, and whether it's in the range.
#[derive(Debug, Clone, Copy)]
struct End {
    value: Decimal,
    inclusive: bool,
}

/// Decimals, the `rust_decimal` crate's [`Decimal`]: made by [`decimals`].
#[cfg_attr(docsrs, doc(cfg(feature = "rust_decimal")))]
#[derive(Debug, Clone)]
pub struct Decimals {
    /// How the domain was written, `decimals().places(2)`, for an error to quote.
    said: String,
    low: Option<End>,
    high: Option<End>,
    places: u32,
    /// The fewest places with a value in the range.
    fewest: u32,
    /// The unscaled values at each number of places from the fewest: a range with values at some
    /// places has them at every place after, on a finer grid.
    unscaled: Vec<Integers<i64>>,
}

impl Decimals {
    #[track_caller]
    fn new(said: String, low: Option<End>, high: Option<End>, places: u32) -> Self {
        if places > MOST_PLACES {
            panic!(
                "proptastic: {said} draws more places than a Decimal holds: at most {MOST_PLACES}"
            );
        }
        let at_each: Vec<Option<Integers<i64>>> = (0..=places)
            .map(|scale| unscaled(&said, low, high, scale))
            .collect();
        let Some(fewest) = at_each.iter().position(Option::is_some) else {
            panic!("proptastic: {said} has no values with at most {places} places");
        };
        Self {
            said,
            low,
            high,
            places,
            fewest: fewest as u32,
            unscaled: at_each.into_iter().flatten().collect(),
        }
    }

    /// `value` or more.
    #[track_caller]
    pub fn at_least(self, value: Decimal) -> Self {
        let low = End {
            value,
            inclusive: true,
        };
        Self::new(
            self.word("at_least", value),
            Some(low),
            self.high,
            self.places,
        )
    }

    /// `value` or less.
    #[track_caller]
    pub fn at_most(self, value: Decimal) -> Self {
        let high = End {
            value,
            inclusive: true,
        };
        Self::new(
            self.word("at_most", value),
            self.low,
            Some(high),
            self.places,
        )
    }

    /// More than `value`.
    #[track_caller]
    pub fn greater_than(self, value: Decimal) -> Self {
        let low = End {
            value,
            inclusive: false,
        };
        Self::new(
            self.word("greater_than", value),
            Some(low),
            self.high,
            self.places,
        )
    }

    /// Less than `value`.
    #[track_caller]
    pub fn less_than(self, value: Decimal) -> Self {
        let high = End {
            value,
            inclusive: false,
        };
        Self::new(
            self.word("less_than", value),
            self.low,
            Some(high),
            self.places,
        )
    }

    /// At most `most` places after the point, `.places(2)` for cents; refused past 28, the most a
    /// `Decimal` holds (R33).
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{decimals, for_all};
    ///
    /// for_all(decimals().places(2))
    ///     .id("an_amount_in_cents_has_two_places_at_most")
    ///     .check(|amount| assert!(amount.scale() <= 2));
    /// ```
    #[track_caller]
    pub fn places(self, most: u32) -> Self {
        Self::new(
            format!("{}.places({most})", self.said),
            self.low,
            self.high,
            most,
        )
    }

    /// How this domain is written with `word(value)` after it.
    fn word(&self, word: &str, value: Decimal) -> String {
        format!(
            "{}.{word}(\"{value}\".parse::<Decimal>().unwrap())",
            self.said
        )
    }

    /// `value`'s unscaled value, when it's within the bounds and the places and fits 64 bits.
    fn held(&self, value: Decimal) -> Option<i64> {
        let above = self.low.is_none_or(|low| {
            if low.inclusive {
                value >= low.value
            } else {
                value > low.value
            }
        });
        let below = self.high.is_none_or(|high| {
            if high.inclusive {
                value <= high.value
            } else {
                value < high.value
            }
        });
        let unscaled = i64::try_from(value.mantissa()).ok();
        unscaled.filter(|_| value.scale() <= self.places && above && below)
    }

    /// The edge of kind `kind` made from `drawn`, or `drawn` where the domain can't hold it.
    fn edge(&self, kind: u64, drawn: Decimal, further: u32) -> Decimal {
        let unscaled = drawn.mantissa();
        let scale = drawn.scale();
        let at = |unscaled: Option<i128>, scale: u32| {
            unscaled.and_then(|unscaled| Decimal::try_from_i128_with_scale(unscaled, scale).ok())
        };
        let shifted = |places: u32| unscaled.checked_mul(10_i128.pow(places));
        let tie = unscaled * 10 + 5;
        let edge = match kind {
            0 => at(Some(0), self.places),
            1 => at(Some(tie), scale + 1),
            2 => at(Some(unscaled), self.places),
            3 => at(Some(unscaled * 10), scale + 1),
            FURTHER_TIE => at(shifted(further - scale).map(|digits| digits + 5), further),
            5 => at(
                (self.places.checked_sub(scale + 1)).and_then(|more| just_below(tie, more)),
                self.places,
            ),
            6 => at(Some(-tie), scale + 1),
            _ => at(shifted(2), 0),
        };
        edge.filter(|&edge| self.held(edge).is_some())
            .unwrap_or(drawn)
    }
}

/// The unscaled value just below the unscaled `tie` once `more` places come after it: `12499` from
/// `125`, two places more, so `1.2499` just below `1.25`, its digits, a 4, then 9s; `more` is at
/// most 28, a `Decimal`'s most places. None past 128 bits.
fn just_below(tie: i128, more: u32) -> Option<i128> {
    Some(tie.checked_mul(10_i128.pow(more))? - 1)
}

/// The unscaled values at `scale` the bounds allow, none when there are none. Refused when one
/// needs more than 64 bits: a choice holds no more.
#[track_caller]
fn unscaled(said: &str, low: Option<End>, high: Option<End>, scale: u32) -> Option<Integers<i64>> {
    let least = low.map_or(i128::from(i64::MIN), |low| scaled(low, scale, true));
    let most = high.map_or(i128::from(i64::MAX), |high| scaled(high, scale, false));
    if least > most {
        return None;
    }
    let (Ok(least), Ok(most)) = (i64::try_from(least), i64::try_from(most)) else {
        panic!(
            "proptastic: {said} needs an unscaled value past 64 bits at {scale} places, the most \
             one choice holds: bound it within ±9,223,372,036,854,775,807 at that scale, or draw \
             fewer places"
        );
    };
    Some(
        integers::<i64>()
            .without_widths()
            .at_least(least)
            .at_most(most),
    )
}

/// An end's value at `scale` as an unscaled whole number, rounded into the range; held at 128 bits'
/// ends past them, which are past 64 bits too.
fn scaled(end: End, scale: u32, lower: bool) -> i128 {
    let mantissa = end.value.mantissa();
    let from = end.value.scale();
    // A `Decimal` has at most 28 places, so a power of ten here is at most 10^28, in 94 bits.
    let (whole, exact) = match scale.checked_sub(from) {
        Some(more) => (mantissa.saturating_mul(10_i128.pow(more)), true),
        None => {
            let divisor = 10_i128.pow(from - scale);
            let floor = mantissa.div_euclid(divisor);
            let exact = mantissa.rem_euclid(divisor) == 0;
            (if lower && !exact { floor + 1 } else { floor }, exact)
        }
    };
    match (exact && !end.inclusive, lower) {
        (true, true) => whole.saturating_add(1),
        (true, false) => whole.saturating_sub(1),
        _ => whole,
    }
}

impl Domain<Decimal> for Decimals {
    fn draw(&self, source: &mut Source) -> Decimal {
        let mark = source.mark();
        let edge = source.edge(EDGE_SHARE);
        let kind = if edge { source.even(EDGE_KINDS - 1) } else { 0 };
        let more = source.choice(u64::from(self.places - self.fewest)) as u32;
        let unscaled = self.unscaled[more as usize].draw(source);
        let drawn = Decimal::new(unscaled, self.fewest + more);
        if !edge {
            return drawn;
        }
        // A tie further along takes its place, from two past the value's own to the most, the
        // nearest first; where there's none, the value drawn is the edge.
        let nearest = drawn.scale() + 2;
        let further = if kind == FURTHER_TIE && nearest <= self.places {
            nearest + source.even(u64::from(self.places - nearest)) as u32
        } else {
            nearest
        };
        let value = self.edge(kind, drawn, further);
        source.plainly(mark, self, &value, self.plain_choices(&value));
        value
    }

    /// No edge, then the value's places and its unscaled value at them. A value the domain holds
    /// has at least the fewest places, as the range has a value at its own.
    fn plain_choices(&self, value: &Decimal) -> Option<Vec<u64>> {
        let unscaled = self.held(*value)?;
        let more = value.scale() - self.fewest;
        let index = self.unscaled[more as usize].plain_choices(&unscaled);
        index.map(|index| [0, u64::from(more)].into_iter().chain(index).collect())
    }
}

impl Writes<Decimal> for Decimals {
    writes_by_type!(self, Decimal);
}

/// As [`decimals`] draws them.
impl Arbitrary for Decimal {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        decimals().draw(source)
    }
}

/// `"1.50".parse::<Decimal>().unwrap()`, shown as written, `1.50`: the text keeps its places, as
/// a number literal can't.
impl SourceForm for Decimal {
    fn source_form(&self) -> Option<Form> {
        Some(Form::text(format!(
            "\"{self}\".parse::<Decimal>().unwrap()"
        )))
    }

    fn shown(&self) -> Form {
        Form::text(self.to_string())
    }
}

#[cfg(test)]
mod tests;
