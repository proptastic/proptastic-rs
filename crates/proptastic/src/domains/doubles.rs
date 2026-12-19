//! `doubles::<T>()`, floating-point numbers, `f64` and `f32`: a whole number first, then one with
//! a short fraction, then anything in range, so a counterexample shrinks to the plainest number.

use std::fmt::Debug;

use super::integers::{drawn_between, empty};
use super::written_range::WrittenRange;
use crate::{Domain, Source};

/// A floating-point type `doubles::<T>()` draws: `f64` or `f32`. Sealed: proptastic draws its own.
pub trait Float: Copy + Debug + PartialOrd + sealed::Floating {}

mod sealed {
    /// What drawing a floating-point type needs of it.
    pub trait Floating: Sized {
        /// The finite range's ends.
        const MOST: Self;
        /// NaN, the infinities, -0.0 and the smallest subnormal, in that order (decision 88).
        const SPECIALS: [Self; 5];
        /// The finite edges, in the contract's order: the amounts of money binary can't hold
        /// (decision 145), then rounding ties and the values printing turns on (decision 157).
        const EDGES: [Self; 23];
        fn to_f64(self) -> f64;
        fn from_f64(value: f64) -> Self;
        /// The least value above this one: `f64::next_up`, newer than the crate's MSRV.
        fn next_up(self) -> Self;
        fn nan(self) -> bool;
        fn negated(self) -> Self;
        /// This value with 2^`power` added, `up`, or taken away, in this type's own arithmetic.
        fn stepped(self, power: i32, up: bool) -> Self;
    }
}

/// The finite edges of `f64` or `f32`, each the nearest of its type: a float takes its own where a
/// double's would round to another edge, or to zero (decision 157).
macro_rules! finite_edges {
    (f64) => {
        edges_with!(
            0.499_999_999_999_999_94,
            9_007_199_254_740_992.0,
            f64::MIN_POSITIVE
        )
    };
    (f32) => {
        edges_with!(0.499_999_97_f32, 16_777_216.0_f32, f32::MIN_POSITIVE)
    };
}

/// The finite edges, in order, with a type's largest number below 0.5, its least whole number past
/// which only even ones are held, and its smallest normal number.
macro_rules! edges_with {
    ($below_half:expr, $evens:expr, $min_normal:expr) => {
        [
            0.1,
            -0.1,
            0.2,
            -0.2,
            0.3,
            -0.3,
            1.15,
            -1.15,
            0.29,
            -0.29,
            4.35,
            -4.35,
            0.5,
            -0.5,
            1.5,
            2.5,
            -2.5,
            $below_half,
            $evens,
            $evens + 2.0,
            $min_normal,
            1.0e7,
            0.001,
        ]
    };
}

macro_rules! floats {
    ($($float:ident),*) => {$(
        impl Float for $float {}

        impl sealed::Floating for $float {
            const MOST: Self = $float::MAX;
            const SPECIALS: [Self; 5] = [
                $float::NAN,
                $float::INFINITY,
                $float::NEG_INFINITY,
                -0.0,
                $float::from_bits(1),
            ];
            const EDGES: [Self; 23] = finite_edges!($float);

            fn to_f64(self) -> f64 {
                f64::from(self)
            }

            fn from_f64(value: f64) -> Self {
                value as $float
            }

            fn next_up(self) -> Self {
                if self == 0.0 {
                    return $float::from_bits(1);
                }
                let bits = self.to_bits();
                $float::from_bits(if self > 0.0 { bits + 1 } else { bits - 1 })
            }

            fn nan(self) -> bool {
                $float::is_nan(self)
            }

            fn negated(self) -> Self {
                -self
            }

            fn stepped(self, power: i32, up: bool) -> Self {
                // 2^power exactly, from its exponent's bits: a normal number for every power drawn.
                let exponent = ($float::MAX_EXP - 1 + power) as u64;
                let step = $float::from_bits((exponent << ($float::MANTISSA_DIGITS - 1)) as _);
                if up { self + step } else { self - step }
            }
        }
    )*};
}

floats!(f64, f32);

/// The least value below `value`.
fn next_down<T: Float>(value: T) -> T {
    value.negated().next_up().negated()
}

/// Fractions in sixteenths: short to print, exact in binary.
const SIXTEENTHS: u64 = 16;

/// The fraction's choices: its bound, the whole unit, and its ends, 0 and the unit.
const UNIT: u64 = 1 << 53;

/// How often any number's fraction is one of its ends at random.
const AT_AN_END: f64 = 1.0 / 8.0;

/// How often an unbounded number is one of the specials at random.
const SPECIAL: f64 = 1.0 / 16.0;

/// How often a number is one of the finite edges in its range at random.
const EDGE: f64 = 1.0 / 16.0;

/// Every number of the floating-point type `T`, NaN and the infinities among them, `doubles::<f64>()`
/// or `doubles::<f32>()`; `.finite()` leaves those out, and so does any bound: `.at_least(0.0)`,
/// `.less_than(1.0)`, or a range, `0.0..1.0`.
///
/// A try draws a whole number first, then one with sixteenths, then anything in range, so a
/// counterexample shrinks to the plainest number that still fails, `0.0` if it can. Unbounded, it
/// also draws NaN, the infinities, -0.0 and the smallest subnormal, one try in 16 among them,
/// in place of a number drawn first: so a special is always more choices than the number beside
/// it. `f32` is drawn by the same laws in its own range.
///
/// # Examples
///
/// ```
/// use proptastic::{doubles, for_all};
///
/// for_all(doubles::<f64>())
///     .id("an_absolute_value_is_never_below_zero")
///     .check(|x| assert!(!x.abs().is_sign_negative()));
/// ```
pub fn doubles<T: Float>() -> Doubles<T> {
    Doubles::all()
}

/// Every `f32`, NaN and the infinities among them: `doubles::<f32>()`, by the shared word (E28).
///
/// # Examples
///
/// ```
/// use proptastic::{floats, for_all};
///
/// for_all(floats().finite())
///     .id("an_f32_comes_back_from_an_f64")
///     .check(|x| assert_eq!(f64::from(x) as f32, x));
/// ```
pub fn floats() -> Doubles<f32> {
    doubles()
}

/// Floating-point numbers of type `T` in a range: made by [`doubles`] or [`floats`].
#[derive(Debug, Clone)]
pub struct Doubles<T> {
    min: T,
    max: T,
    /// Whether NaN, the infinities, -0.0 and the smallest subnormal are drawn too.
    specials: bool,
    /// How the domain was written, `doubles::<f64>().at_least(1.0)`, for an error to quote.
    said: String,
    /// The finite edges in range, in the contract's order.
    edges: Vec<T>,
}

impl<T: Float> Doubles<T> {
    pub(crate) fn all() -> Self {
        Self {
            min: T::MOST.negated(),
            max: T::MOST,
            specials: true,
            said: format!("doubles::<{}>()", std::any::type_name::<T>()),
            edges: T::EDGES.to_vec(),
        }
    }

    /// Finite numbers only: no NaN, no infinities, no -0.0 and no subnormal special. A bounded
    /// range is always finite.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{doubles, for_all};
    ///
    /// for_all(doubles::<f64>().finite())
    ///     .id("a_finite_number_comes_back_from_its_text")
    ///     .check(|x| assert_eq!(x.to_string().parse::<f64>().unwrap(), x));
    /// ```
    pub fn finite(self) -> Self {
        Self {
            specials: false,
            said: format!("{}.finite()", self.said),
            ..self
        }
    }

    /// `n` or more.
    #[track_caller]
    pub fn at_least(self, n: T) -> Self {
        let max = self.max;
        self.bounded(format!("at_least({n:?})"), n, max)
    }

    /// `n` or less.
    #[track_caller]
    pub fn at_most(self, n: T) -> Self {
        let min = self.min;
        self.bounded(format!("at_most({n:?})"), min, n)
    }

    /// More than `n`.
    #[track_caller]
    pub fn greater_than(self, n: T) -> Self {
        let max = self.max;
        self.bounded(format!("greater_than({n:?})"), n.next_up(), max)
    }

    /// Less than `n`.
    #[track_caller]
    pub fn less_than(self, n: T) -> Self {
        let min = self.min;
        self.bounded(format!("less_than({n:?})"), min, next_down(n))
    }

    /// Refuses `range` if it holds no finite number, naming it as written: `10.0..=1.0`.
    #[track_caller]
    pub(crate) fn refuse_empty(range: &WrittenRange<T>) {
        let holds = |range: &WrittenRange<T>| {
            range.holds(T::MOST.negated(), T::MOST, |end| Some(next_down(end)))
        };
        if let Some(refusal) = range.refusal(holds, std::any::type_name::<T>()) {
            panic!("{}", refusal.of_domain(range));
        }
    }

    /// This domain from `min` to `max`, finite, said with `word` after it: an empty range refused.
    #[track_caller]
    fn bounded(self, word: String, min: T, max: T) -> Self {
        let written = format!("{}.{word}", self.said);
        if min.nan() || max.nan() || min > max {
            let base = format!("doubles::<{}>()", std::any::type_name::<T>());
            panic!(
                "{}",
                empty(&written, &base, format!("{min:?}"), format!("{max:?}"))
            );
        }
        Self {
            min,
            max,
            specials: false,
            said: written,
            edges: T::EDGES
                .into_iter()
                .filter(|edge| (min..=max).contains(edge))
                .collect(),
        }
    }
}

impl<T: Float> Domain<T> for Doubles<T> {
    /// The number drawn, or, where a law's near draw hints, a neighbour of it: none for NaN or
    /// the infinities.
    fn draw(&self, source: &mut Source) -> T {
        let drawn = self.plainly(source);
        match source.hint() {
            Some(hint) if drawn.to_f64().is_finite() => {
                source.hinted();
                self.near(drawn, hint)
            }
            _ => drawn,
        }
    }
}

impl<T: Float> Doubles<T> {
    /// The neighbour of `drawn` that `hint` says, in `T`'s own arithmetic: up where its bit 0 is
    /// clear, else down; the next number that way where `(hint >> 1) % 3` is 0, else 2^k added
    /// that way, k from -60 to 60; held within the bounds (decision 171).
    pub(crate) fn near(&self, drawn: T, hint: u64) -> T {
        let up = hint & 1 == 0;
        let moved = if (hint >> 1) % 3 == 0 {
            if up {
                drawn.next_up()
            } else {
                next_down(drawn)
            }
        } else {
            let power = ((hint >> 3) % 121) as i32 - 60;
            drawn.stepped(power, up)
        };
        // By the total order, so -0.0 is below a bound of 0.0 and held to it, as Java's
        // `Math.max(0.0, -0.0)` is; exact for a float too, as each float is a double.
        let least = std::cmp::max_by(self.min.to_f64(), moved.to_f64(), f64::total_cmp);
        T::from_f64(std::cmp::min_by(least, self.max.to_f64(), f64::total_cmp))
    }

    /// The number drawn plainly: a whole one, sixteenths or any, then a special where unbounded.
    fn plainly(&self, source: &mut Source) -> T {
        let value = T::from_f64(number(source, self.min.to_f64(), self.max.to_f64()));
        // After the number, so a special is always more choices than the number beside it:
        // shrinking prefers fewer, and lowering the flag leaves that number.
        if self.specials && source.flag(SPECIAL) {
            return T::SPECIALS[source.even(4) as usize];
        }
        // Then, where any is in range, the finite edges' own flag and which, so a domain with none
        // draws as it always did (decision 145).
        if !self.edges.is_empty() && source.flag(EDGE) {
            return self.edges[source.even(self.edges.len() as u64 - 1) as usize];
        }
        value
    }
}

/// A finite number in `[min, max]`: a whole one, one with sixteenths, or any (Java's
/// `DoubleDomain.number`).
fn number(source: &mut Source, min: f64, max: f64) -> f64 {
    let lo = min.ceil();
    let hi = max.floor();
    // A range of one whole number, [0, 1), would draw it a third of the time as the whole kind:
    // it's drawn with sixteenths instead, as their 0, and still shrinks to it.
    let kind = if lo < hi {
        source.even(2)
    } else if lo == hi {
        1 + source.even(1)
    } else {
        2
    };
    if kind < 2 {
        // A cast to i64 saturates, so a range past i64's draws its whole numbers within it.
        let whole = drawn_between(lo as i64, hi as i64, source);
        let mut value = whole as f64;
        if kind == 1 {
            let fraction = source.even(SIXTEENTHS - 1) as f64 / SIXTEENTHS as f64;
            value = if whole < 0 {
                value - fraction
            } else {
                value + fraction
            };
        }
        if (min..=max).contains(&value) {
            return value;
        }
    }
    let fraction = source.even_or(UNIT, &[0, UNIT], AT_AN_END) as f64 / UNIT as f64;
    (min * (1.0 - fraction) + max * fraction).clamp(min, max)
}

#[cfg(test)]
mod tests;
