//! [`Domain`], what a property's inputs are drawn from, with `.map`, `.filter`, `.flat_map`,
//! `.edges` and `.written_as`; [`IntoDomain`], what goes where a domain goes: a domain, a range or a tuple of them.

use std::ops::{Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};

use crate::Source;
use crate::domains::{Doubles, Edges, Filter, FlatMap, Integers, Map, Tuple, WrittenAs};
use crate::explain::Apart;
use crate::source_form::SourceForm;
use crate::spans::Label;

/// Draws values of `T` from a [`Source`]'s choices, laid out so that smaller choices draw simpler
/// values: then shrinking the choices shrinks the input, whatever the domain.
///
/// The value's type is a parameter, not an associated type, so the type a value is wanted as
/// flows back into the domain that draws it.
pub trait Domain<T> {
    /// One value, from the choices `source` hands out.
    fn draw(&self, source: &mut Source) -> T;

    /// Each value passed through `f`: `integers::<u32>().at_most(9).map(|n| n * 2)`. It draws as
    /// this domain does, so it shrinks as this domain does.
    ///
    /// A range stays an iterator, so `(1..=6).map(f)` is `Iterator::map`: write
    /// `integers().at_least(1).at_most(6).map(f)`.
    fn map<U, F: Fn(T) -> U>(self, f: F) -> Map<Self, F, T>
    where
        Self: Sized,
    {
        Map::new(self, f)
    }

    /// Only the values that pass `keep`. A try that can't find one within 100 draws is discarded,
    /// as [`assume`](crate::assume) discards it, and counts toward giving up.
    fn filter<P: Fn(&T) -> bool>(self, keep: P) -> Filter<Self, P>
    where
        Self: Sized,
    {
        Filter::new(self, keep)
    }

    /// A value from the domain that this one's value picks, for when one value decides another's
    /// domain (decision 7): `integers::<usize>().at_most(9).flat_map(|n|
    /// lists(booleans()).of_size(n))`.
    fn flat_map<U, E: IntoDomain<U>, F: Fn(T) -> E>(self, f: F) -> FlatMap<Self, F, T>
    where
        Self: Sized,
    {
        FlatMap::new(self, f)
    }

    /// This domain, with `values` drawn as well, one try in 8: edge values of your own, such as
    /// `integers::<i32>().at_least(1).at_most(3000).edges([1900, 2000, 2100])` for a leap-year
    /// rule. The other tries draw from this domain as before. Each value is cloned as it's drawn, and
    /// one found at an edge shrinks among the edges, then to any smaller value of this domain.
    #[track_caller]
    fn edges(self, values: impl IntoIterator<Item = T>) -> Edges<Self, T>
    where
        Self: Sized,
        T: Clone + PartialEq,
    {
        Edges::new(self, values.into_iter().collect())
    }

    /// This domain, its values written in a pin line as `form` says, for a type proptastic can't
    /// write itself, so a failure pins `.example(Cents::parse("7"))` rather than its seed. The text goes into the
    /// pin line as it is, so make it compile where the test is; the counterexample line shows the
    /// value as before (decision 95).
    ///
    /// A value keeps its form wherever it ends up: in a list or a struct another domain builds, or
    /// returned unchanged by [`map`](Domain::map). Rust's values move, so a value is followed by its
    /// type and how it's shown: a value `map` makes anew is shown otherwise, and has no form
    /// unless its own domain says, `.map(f).written_as(…)`. Say it last, after
    /// [`edges`](Domain::edges), so the edges are written too.
    ///
    /// It draws as this domain does, so no seed, corpus entry or shrink changes, and `form` is
    /// called only when a pin line is written. A `form` that panics leaves the value with no
    /// source form, and the pin line pins the seed.
    ///
    /// ```
    /// use proptastic::{Domain, SourceForm, integers};
    ///
    /// #[derive(Debug)]
    /// struct Cents(u64);
    ///
    /// impl SourceForm for Cents {}
    ///
    /// let prices = integers::<u64>()
    ///     .at_most(1_000)
    ///     .map(Cents)
    ///     .written_as(|cents| format!("Cents::parse(\"{}\")", cents.0));
    /// # let _ = prices;
    /// ```
    fn written_as<F: Fn(&T) -> String>(self, form: F) -> WrittenAs<Self, F>
    where
        Self: Sized,
        T: SourceForm,
    {
        WrittenAs::new(self, form)
    }

    /// How much this domain weighs in a [`one_of`](crate::one_of): 1, unless
    /// [`weighted`](crate::weighted) says.
    #[doc(hidden)]
    fn weight(&self) -> u64 {
        1
    }

    /// The choices this domain's plain path, edges aside, draws `value` from, so an edge drawn as
    /// one is ordered by its value and shrinking can leave it; none where the domain can't say.
    #[doc(hidden)]
    fn plain_choices(&self, value: &T) -> Option<Vec<u64>> {
        let _ = value;
        None
    }

    /// Whether this domain is several draws, a tuple of them, whose values a failure shows one
    /// after another rather than as one tuple.
    #[doc(hidden)]
    fn several(&self) -> bool {
        false
    }

    /// How many draws this domain is: a tuple's parts, else 1.
    #[doc(hidden)]
    fn draws(&self) -> usize {
        1
    }

    /// A value drawn as [`draw`](Domain::draw) draws it, each of its [`draws`](Domain::draws)
    /// from the source `apart` gives it, so one can be drawn afresh while the others are held.
    #[doc(hidden)]
    fn draw_apart(&self, apart: &mut Apart) -> T {
        self.draw(apart.source(0))
    }
}

impl<T, D: Domain<T> + ?Sized> Domain<T> for &D {
    fn draw(&self, source: &mut Source) -> T {
        (**self).draw(source)
    }

    fn weight(&self) -> u64 {
        (**self).weight()
    }

    fn plain_choices(&self, value: &T) -> Option<Vec<u64>> {
        (**self).plain_choices(value)
    }

    fn several(&self) -> bool {
        (**self).several()
    }

    fn draws(&self) -> usize {
        (**self).draws()
    }

    fn draw_apart(&self, apart: &mut Apart) -> T {
        (**self).draw_apart(apart)
    }
}

impl<T, D: Domain<T> + ?Sized> Domain<T> for Box<D> {
    fn draw(&self, source: &mut Source) -> T {
        (**self).draw(source)
    }

    fn weight(&self) -> u64 {
        (**self).weight()
    }

    fn plain_choices(&self, value: &T) -> Option<Vec<u64>> {
        (**self).plain_choices(value)
    }

    fn several(&self) -> bool {
        (**self).several()
    }

    fn draws(&self) -> usize {
        (**self).draws()
    }

    fn draw_apart(&self, apart: &mut Apart) -> T {
        (**self).draw_apart(apart)
    }
}

/// What goes where a domain goes: any [`Domain`]; a range, `1..=100` or `0..n`, with its Rust
/// meaning (decision 10); or a tuple of them for several draws, `for_all((names, 1..=120))`, which
/// hands its check `(name, age)` (R1, R3).
///
/// A range is this, not a [`Domain`], so it stays a plain iterator: `(0..n).map(f)` keeps its
/// meaning in a test file that uses proptastic.
pub trait IntoDomain<T> {
    /// The domain it becomes.
    type Domain: Domain<T>;

    /// It, as a domain.
    fn into_domain(self) -> Self::Domain;
}

impl<T, D: Domain<T>> IntoDomain<T> for D {
    type Domain = D;

    fn into_domain(self) -> D {
        self
    }
}

/// Each range of a number type becomes that type's domain, bounded by the range's ends.
macro_rules! ranges {
    ($domains:ident, $($number:ty),*) => {$(
        impl IntoDomain<$number> for RangeInclusive<$number> {
            type Domain = $domains<$number>;

            #[track_caller]
            fn into_domain(self) -> Self::Domain {
                $domains::all().at_least(*self.start()).at_most(*self.end())
            }
        }

        impl IntoDomain<$number> for Range<$number> {
            type Domain = $domains<$number>;

            #[track_caller]
            fn into_domain(self) -> Self::Domain {
                $domains::all().at_least(self.start).less_than(self.end)
            }
        }

        impl IntoDomain<$number> for RangeFrom<$number> {
            type Domain = $domains<$number>;

            #[track_caller]
            fn into_domain(self) -> Self::Domain {
                $domains::all().at_least(self.start)
            }
        }

        impl IntoDomain<$number> for RangeTo<$number> {
            type Domain = $domains<$number>;

            #[track_caller]
            fn into_domain(self) -> Self::Domain {
                $domains::all().less_than(self.end)
            }
        }

        impl IntoDomain<$number> for RangeToInclusive<$number> {
            type Domain = $domains<$number>;

            #[track_caller]
            fn into_domain(self) -> Self::Domain {
                $domains::all().at_most(self.end)
            }
        }
    )*};
}

ranges!(
    Integers, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
);
ranges!(Doubles, f64, f32);

/// Nothing to draw, as for a stateful test's step that takes no arguments: `()`, from no choices.
impl Domain<()> for () {
    fn draw(&self, _source: &mut Source) {}
}

/// Several draws, in order: `for_all((a, b))` hands `check` a tuple `(x, y)`.
macro_rules! tuples {
    ($(($($domain:ident $value:ident $index:tt),+)),*) => {$(
        impl<$($value, $domain: IntoDomain<$value>),+> IntoDomain<($($value,)+)>
            for ($($domain,)+)
        {
            type Domain = Tuple<($($domain::Domain,)+)>;

            fn into_domain(self) -> Self::Domain {
                Tuple(($(self.$index.into_domain(),)+))
            }
        }

        impl<$($value, $domain: Domain<$value>),+> Domain<($($value,)+)> for Tuple<($($domain,)+)> {
            /// Each part in a field's span, the whole in a record's; each part a draw of its own
            /// where the tuple is the property's draws.
            fn draw(&self, source: &mut Source) -> ($($value,)+) {
                let record = source.open(Label::Record);
                let draws = source.parts_are_draws();
                let value = ($(source.draw_part(draws, $index, &self.0.$index),)+);
                source.close(record);
                value
            }

            fn several(&self) -> bool {
                true
            }

            fn draws(&self) -> usize {
                [$($index),+].len()
            }

            /// Each part from its own source, in order.
            fn draw_apart(&self, apart: &mut Apart) -> ($($value,)+) {
                ($(self.0.$index.draw(apart.source($index)),)+)
            }
        }
    )*};
}

tuples!(
    (DA A 0),
    (DA A 0, DB B 1),
    (DA A 0, DB B 1, DC C 2),
    (DA A 0, DB B 1, DC C 2, DD E 3),
    (DA A 0, DB B 1, DC C 2, DD E 3, DE F 4),
    (DA A 0, DB B 1, DC C 2, DD E 3, DE F 4, DF G 5)
);

#[cfg(test)]
mod tests;
