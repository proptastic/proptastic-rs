//! [`Domain`], what a property's inputs are drawn from, with `.map`, `.filter`, `.flat_map`,
//! `.edges`, `.written_as` and `.named`; [`IntoDomain`], what goes where a domain goes: a domain, a range or a tuple of them.

use std::ops::{Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};

use crate::Source;
use crate::domains::{
    Doubles, Edges, Excluding, Filter, FlatMap, Integers, Labelled, Map, Tuple, WrittenAs,
    WrittenRange,
};
use crate::explain::Apart;
use crate::form::Form;
use crate::source_form::tuple;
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
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{Domain, for_all, integers};
    ///
    /// let evens = integers::<u32>().at_most(1_000).map(|n| n * 2);
    /// for_all(evens)
    ///     .id("a_doubled_number_is_even")
    ///     .check(|even| assert_eq!(even % 2, 0));
    /// ```
    fn map<U, F: Fn(T) -> U>(self, f: F) -> Map<Self, F, T>
    where
        Self: Sized,
    {
        Map::new(self, f)
    }

    /// Only the values that pass `keep`. A try that can't find one within 100 draws is discarded,
    /// as [`assume`](crate::assume) discards it, and counts toward giving up.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{Domain, for_all, integers};
    ///
    /// let odds = integers::<u32>().filter(|n| n % 2 == 1);
    /// for_all(odds)
    ///     .id("an_odd_number_is_never_even")
    ///     .check(|odd| assert_ne!(odd % 2, 0));
    /// ```
    fn filter<P: Fn(&T) -> bool>(self, keep: P) -> Filter<Self, P>
    where
        Self: Sized,
    {
        Filter::new(self, keep)
    }

    /// This domain without `values`, told apart by `PartialEq`, as an array, a slice, a `Vec` or a
    /// set ([`IntoExcluding`](crate::IntoExcluding)): `integers::<i32>().excluding([0])`. A value
    /// the domain can't draw is no matter. [`integers`](crate::integers) and
    /// [`elements`](crate::elements) step over the values by their index, so none is ever drawn and
    /// a shrink never lands on one; any other domain rejects one as [`filter`](Domain::filter)
    /// does, and the discard health check counts it.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{Domain, booleans, for_all};
    ///
    /// for_all(booleans().excluding([false]))
    ///     .id("only_true_is_left")
    ///     .check(|value| assert!(value));
    /// ```
    fn excluding(self, values: impl crate::IntoExcluding<T>) -> Excluding<Self, T>
    where
        Self: Sized,
        T: PartialEq,
    {
        Excluding::new(self, values.into_excluded())
    }

    /// A value from the domain that this one's value picks, for when one value decides another's
    /// domain: `integers::<usize>().at_most(9).flat_map(|n| lists(booleans()).of_size(n))`.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{Domain, booleans, for_all, integers, lists};
    ///
    /// // The size, then a list of that size.
    /// let sized = integers::<usize>()
    ///     .at_most(9)
    ///     .flat_map(|size| lists(booleans()).of_size(size).map(move |flags| (size, flags)));
    /// for_all(sized)
    ///     .id("a_list_has_the_size_it_was_drawn_with")
    ///     .check(|(size, flags)| assert_eq!(flags.len(), size));
    /// ```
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
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{Domain, for_all, integers};
    ///
    /// fn is_leap(year: i32) -> bool {
    ///     year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
    /// }
    ///
    /// let years = integers::<i32>()
    ///     .at_least(1)
    ///     .at_most(3000)
    ///     .edges([1900, 2000, 2100]);
    /// for_all(years)
    ///     .id("leap_years_repeat_every_400_years")
    ///     .check(|year| assert_eq!(is_leap(year), is_leap(year + 400)));
    /// ```
    #[track_caller]
    fn edges(self, values: impl IntoIterator<Item = T>) -> Edges<Self, T>
    where
        Self: Sized,
        T: Clone + PartialEq,
    {
        Edges::new(self, values.into_iter().collect())
    }

    /// This domain, its values written in a pin line as `form` says, for a type proptastic can't
    /// write itself, as another crate's, so a failure pins `.example(Cents::parse("7"))` rather
    /// than its seed. It asks nothing of the type: the domain says how its values are written, not
    /// the type, so a property over a type the orphan rule keeps from being a
    /// [`SourceForm`](trait@crate::SourceForm) compiles. The text goes into the pin line as it is,
    /// so make it compile where the test is; the counterexample line shows the value by its
    /// `Debug`, as before.
    ///
    /// A list, set, map, option or tuple of these is written through it: `lists(prices())` is
    /// written when `prices()` is. A function that returns the domain says so by returning
    /// `impl Writes<Cents>`, as `impl Domain<Cents>` hides it.
    ///
    /// A value keeps its form wherever it ends up: in a list or a struct another domain builds, or
    /// returned unchanged by [`map`](Domain::map). Rust's values move, so a value is followed by its
    /// type and its `Debug`: a value `map` makes anew is shown otherwise, and has no form
    /// unless its own domain says, `.map(f).written_as(…)`. Say it last, after
    /// [`edges`](Domain::edges), so the edges are written too.
    ///
    /// It draws as this domain does, so no seed, corpus entry or shrink changes, and `form` is
    /// called only when a pin line is written. A `form` that panics leaves the value with no
    /// source form, and the pin line pins the seed.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{Domain, Writes, for_all, integers, lists};
    ///
    /// /// Another crate's type, with no source form of its own.
    /// #[derive(Debug)]
    /// struct Cents(u64);
    ///
    /// fn prices() -> impl Writes<Cents> {
    ///     integers::<u64>()
    ///         .at_most(1_000)
    ///         .map(Cents)
    ///         .written_as(|cents| format!("Cents::parse(\"{}\")", cents.0))
    /// }
    ///
    /// for_all(lists(prices()))
    ///     .id("a_basket_costs_what_its_prices_add_up_to")
    ///     .check(|basket| assert!(basket.iter().all(|cents| cents.0 <= 1_000)));
    /// ```
    fn written_as<F: Fn(&T) -> String>(self, form: F) -> WrittenAs<Self, F>
    where
        Self: Sized,
    {
        WrittenAs::new(self, form)
    }

    /// This domain, its draw named `label` wherever a failure names a draw: the counterexample
    /// line, `amount = 100`; `fails for any`; the sizes table; and the block comment before its
    /// value in the pin line, `.example((/* amount */ 100_u32, /* note */ "".to_string()))`, when
    /// there are several draws. A label is for output only: a pin passes values by place, so it
    /// needn't be a Rust name, and it wins over the name
    /// [`#[proptastic::property]`](crate::property) reads from the check's closure.
    ///
    /// It draws as this domain does, from the same choices, so no seed, id, corpus entry or
    /// shrink changes. Say it last: [`edges`](Domain::edges), [`excluding`](Domain::excluding) and
    /// [`written_as`](Domain::written_as) keep the label, and the last label said wins, but a
    /// domain made from this one by
    /// [`map`](Domain::map), [`filter`](Domain::filter) or [`flat_map`](Domain::flat_map) draws
    /// something else and has no name. A step's arguments name nothing, as steps name their own.
    ///
    /// It panics if `label` is empty, holds `*/`, which would end the pin's comment, or `/*`,
    /// which would open another, as Rust's block comments nest, or breaks a line. A character a
    /// value's text escapes, as a bidi control, is shown escaped, `\u{202e}`.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{Domain, for_all, integers, strings};
    ///
    /// for_all((
    ///     integers::<u32>().at_most(1_000).named("amount in cents"),
    ///     strings().named("note"),
    /// ))
    /// .id("a_note_is_any_length")
    /// .check(|(cents, note)| assert!(cents <= 1_000 || note.is_empty()));
    /// ```
    #[track_caller]
    fn named(self, label: &str) -> Labelled<Self>
    where
        Self: Sized,
    {
        Labelled::new(self, label)
    }

    /// Each draw's label, as [`named`](Domain::named) gave it: one for each of its
    /// [`draws`](Domain::draws), none where none was given.
    #[doc(hidden)]
    fn labels(&self) -> Vec<Option<String>> {
        vec![None; self.draws()]
    }

    /// How much this domain weighs in a [`one_of`](crate::one_of): 1, unless
    /// [`weighted`](crate::weighted) says.
    #[doc(hidden)]
    fn weight(&self) -> u64 {
        1
    }

    /// How many cases this domain picks between, as steps given as values count them for their
    /// tries (decision 185): a derived enum's variants, a [`one_of`](crate::one_of)'s parts' added
    /// up, the variants among [`elements`](crate::elements), and otherwise 1.
    #[doc(hidden)]
    fn cases(&self) -> usize {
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

    /// A value drawn for a try's check, which may draw the rest of the try as it goes from the
    /// try's source, lent to it ([`Source::lent`]): steps that draw from what the run has done
    /// are drawn in the try's own play, so each is taken once (decision 167). Every other domain
    /// draws as [`draw`](Domain::draw) does.
    #[doc(hidden)]
    fn draw_for_check(&self, source: &mut Source) -> T {
        self.draw(source)
    }
}

impl<T, D: Domain<T> + ?Sized> Domain<T> for &D {
    fn draw(&self, source: &mut Source) -> T {
        (**self).draw(source)
    }

    fn weight(&self) -> u64 {
        (**self).weight()
    }

    fn cases(&self) -> usize {
        (**self).cases()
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

    fn labels(&self) -> Vec<Option<String>> {
        (**self).labels()
    }

    fn draw_apart(&self, apart: &mut Apart) -> T {
        (**self).draw_apart(apart)
    }

    fn draw_for_check(&self, source: &mut Source) -> T {
        (**self).draw_for_check(source)
    }
}

impl<T, D: Domain<T> + ?Sized> Domain<T> for Box<D> {
    fn draw(&self, source: &mut Source) -> T {
        (**self).draw(source)
    }

    fn weight(&self) -> u64 {
        (**self).weight()
    }

    fn cases(&self) -> usize {
        (**self).cases()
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

    fn labels(&self) -> Vec<Option<String>> {
        (**self).labels()
    }

    fn draw_apart(&self, apart: &mut Apart) -> T {
        (**self).draw_apart(apart)
    }

    fn draw_for_check(&self, source: &mut Source) -> T {
        (**self).draw_for_check(source)
    }
}

/// A domain that says how its values are written when a property fails: shown on the counterexample
/// line, and as the Rust source a pin line writes. A domain of a
/// [`SourceForm`](trait@crate::SourceForm) type writes its values by their type; [`.written_as(…)`]
/// writes them as its form says, whatever the type; and a list, set, map, option or tuple writes
/// its values through its parts' domains.
///
/// `check` asks a property's input to be a `SourceForm`, or to be `Debug` and drawn from a domain
/// that writes it, so a property over another crate's type compiles once its domain says how.
/// `impl Domain<Version>` hides that, so a function that makes such a domain returns
/// `impl Writes<Version>`, and so does one whose values go in a list or a tuple beside it,
/// `impl Writes<String>`. A domain of your own writes by its type unless you say otherwise,
/// `.written_as(…)`.
///
/// [`.written_as(…)`]: Domain::written_as
#[diagnostic::on_unimplemented(
    message = "the domain doesn't say how to write a `{T}` in a pin line",
    label = "`{Self}` doesn't write its values",
    note = "say how with `.written_as(|value| …)` on the domain, as the orphan rule keeps another \
            crate's type from being a `SourceForm`; return `impl Writes<{T}>`, not \
            `impl Domain<{T}>`, from a function that makes it"
)]
pub trait Writes<T>: Domain<T> {
    /// The value as a failure shows it to people, on the counterexample line.
    #[doc(hidden)]
    fn shown(&self, value: &T) -> Form;

    /// The Rust source that builds the value, for the pin line; none when it has none, and the
    /// pin line pins the seed.
    #[doc(hidden)]
    fn source(&self, value: &T) -> Option<Form>;

    /// Adds each type in the value whose source form doesn't name its fields (decision 35).
    #[doc(hidden)]
    fn unnamed(&self, value: &T, shapes: &mut Vec<String>) {
        let _ = (value, shapes);
    }

    /// Each draw the value holds, shown: a tuple's parts, else the value.
    #[doc(hidden)]
    fn each_shown(&self, value: &T) -> Vec<Form> {
        vec![self.shown(value)]
    }

    /// A `Vec` of these written as a literal of its own, where the type has one: bytes as a byte
    /// string (decision 93).
    #[doc(hidden)]
    fn byte_string(&self, items: &[T]) -> Option<String> {
        let _ = items;
        None
    }
}

/// The body of a [`Writes`] for a domain that writes as another does, `$inner`, which `$this`,
/// the impl's `self`, reaches: `writes_through!(self => self.domain)`.
macro_rules! writes_through {
    ($this:tt => $inner:expr) => {
        fn shown(&$this, value: &T) -> $crate::form::Form {
            $inner.shown(value)
        }

        fn source(&$this, value: &T) -> Option<$crate::form::Form> {
            $inner.source(value)
        }

        fn unnamed(&$this, value: &T, shapes: &mut Vec<String>) {
            $inner.unnamed(value, shapes);
        }

        fn each_shown(&$this, value: &T) -> Vec<$crate::form::Form> {
            $inner.each_shown(value)
        }

        fn byte_string(&$this, items: &[T]) -> Option<String> {
            $inner.byte_string(items)
        }
    };
}

pub(crate) use writes_through;

impl<T, D: Writes<T> + ?Sized> Writes<T> for &D {
    writes_through!(self => (**self));
}

impl<T, D: Writes<T> + ?Sized> Writes<T> for Box<D> {
    writes_through!(self => (**self));
}

/// What goes where a domain goes: any [`Domain`]; a range, `1..=100` or `0..n`, with its Rust
/// meaning; or a tuple of them for several draws, `for_all((names, 1..=120))`, which hands its
/// check `(name, age)`.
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

/// Each range of a number type becomes that type's domain, bounded by the range's ends. One that
/// holds no values is refused as written, `10..=1`, not as the bounds it would become.
macro_rules! ranges {
    ($domains:ident, $($number:ty),*) => {$(
        impl IntoDomain<$number> for RangeInclusive<$number> {
            type Domain = $domains<$number>;

            #[track_caller]
            fn into_domain(self) -> Self::Domain {
                $domains::refuse_empty(&WrittenRange::from(&self));
                $domains::all().at_least(*self.start()).at_most(*self.end())
            }
        }

        impl IntoDomain<$number> for Range<$number> {
            type Domain = $domains<$number>;

            #[track_caller]
            fn into_domain(self) -> Self::Domain {
                $domains::refuse_empty(&WrittenRange::from(&self));
                $domains::all().at_least(self.start).less_than(self.end)
            }
        }

        impl IntoDomain<$number> for RangeFrom<$number> {
            type Domain = $domains<$number>;

            #[track_caller]
            fn into_domain(self) -> Self::Domain {
                $domains::refuse_empty(&WrittenRange::from(&self));
                $domains::all().at_least(self.start)
            }
        }

        impl IntoDomain<$number> for RangeTo<$number> {
            type Domain = $domains<$number>;

            #[track_caller]
            fn into_domain(self) -> Self::Domain {
                $domains::refuse_empty(&WrittenRange::from(&self));
                $domains::all().less_than(self.end)
            }
        }

        impl IntoDomain<$number> for RangeToInclusive<$number> {
            type Domain = $domains<$number>;

            #[track_caller]
            fn into_domain(self) -> Self::Domain {
                $domains::refuse_empty(&WrittenRange::from(&self));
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

            /// Each part's label, the first of its own, as each part is one draw.
            fn labels(&self) -> Vec<Option<String>> {
                vec![$(self.0.$index.labels().into_iter().next().flatten()),+]
            }

            /// Each part from its own source, in order.
            fn draw_apart(&self, apart: &mut Apart) -> ($($value,)+) {
                ($(self.0.$index.draw(apart.source($index)),)+)
            }
        }

        /// Each part written by its own domain: `(a, b)`, shown one draw after another.
        impl<$($value, $domain: Writes<$value>),+> Writes<($($value,)+)> for Tuple<($($domain,)+)> {
            fn shown(&self, value: &($($value,)+)) -> Form {
                tuple(vec![$(self.0.$index.shown(&value.$index)),+])
            }

            fn source(&self, value: &($($value,)+)) -> Option<Form> {
                Some(tuple(vec![$(self.0.$index.source(&value.$index)?),+]))
            }

            fn unnamed(&self, value: &($($value,)+), shapes: &mut Vec<String>) {
                $(self.0.$index.unnamed(&value.$index, shapes);)+
            }

            fn each_shown(&self, value: &($($value,)+)) -> Vec<Form> {
                vec![$(self.0.$index.shown(&value.$index)),+]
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
