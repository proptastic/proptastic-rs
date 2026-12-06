//! `Domain<T>`, the producer of drawn values, with `.map`, `.filter` and
//! `.flat_map`; custom domains in both forms, named and combined; several
//! draws as a tuple.

use std::marker::PhantomData;

use crate::Source;
use crate::property::reject;

/// Produces values of `T`, laid out so smaller choices mean simpler values.
/// Build new ones with [`domain`] (or [`domain_of`]), `.map`, `.filter`
/// and `.flat_map`; there is nothing to implement by hand.
///
/// The value type is a parameter, not an associated type, so the expected
/// type flows back into the domain: in `quantity: d.draw(1..=1_000_000)`
/// with `quantity: u64`, the range's literals become `u64`.
pub trait Domain<T> {
    /// One value from the choice sequence. Inside `domain(|d| …)`, write
    /// `d.draw(domain)` instead.
    fn draw(&self, source: &mut Source) -> T;

    /// Transforms each drawn value; shrinking still works on the choices.
    ///
    /// A range literal stays an iterator, so `(1..=6).map(f)` is
    /// `Iterator::map`: write `integers().at_least(1).at_most(6).map(f)`.
    fn map<U, F>(self, f: F) -> Map<Self, F, T>
    where
        Self: Sized,
        F: Fn(T) -> U,
    {
        Map {
            domain: self,
            f,
            from: PhantomData,
        }
    }

    /// Keeps only values that pass `keep`. It redraws a few times, then
    /// discards the try, as `assume` does.
    fn filter<P>(self, keep: P) -> Filter<Self, P>
    where
        Self: Sized,
        P: Fn(&T) -> bool,
    {
        Filter { domain: self, keep }
    }

    /// Dependent values: draws a value, then draws from the domain it
    /// decides. Use it only when one value decides another's domain, e.g.
    /// a size, then a list of that size.
    fn flat_map<U, E, F>(self, f: F) -> FlatMap<Self, F, T>
    where
        Self: Sized,
        E: IntoDomain<U>,
        F: Fn(T) -> E,
    {
        FlatMap {
            domain: self,
            f,
            from: PhantomData,
        }
    }
}

impl<T, D: Domain<T> + ?Sized> Domain<T> for &D {
    fn draw(&self, source: &mut Source) -> T {
        (**self).draw(source)
    }
}

impl<T, D: Domain<T> + ?Sized> Domain<T> for Box<D> {
    fn draw(&self, source: &mut Source) -> T {
        (**self).draw(source)
    }
}

/// No draws at all: `domain_of((), |()| Side::Buy)`.
impl Domain<()> for () {
    fn draw(&self, _: &mut Source) {}
}

pub struct Map<D, F, T> {
    domain: D,
    f: F,
    from: PhantomData<fn(T)>,
}

impl<T, U, D: Domain<T>, F: Fn(T) -> U> Domain<U> for Map<D, F, T> {
    fn draw(&self, source: &mut Source) -> U {
        (self.f)(self.domain.draw(source))
    }
}

pub struct Filter<D, P> {
    domain: D,
    keep: P,
}

/// Redraws per filtered value before the try is discarded.
const FILTER_ATTEMPTS: usize = 100;

impl<T, D: Domain<T>, P: Fn(&T) -> bool> Domain<T> for Filter<D, P> {
    fn draw(&self, source: &mut Source) -> T {
        for _ in 0..FILTER_ATTEMPTS {
            let value = self.domain.draw(source);
            if (self.keep)(&value) {
                return value;
            }
        }
        reject()
    }
}

pub struct FlatMap<D, F, T> {
    domain: D,
    f: F,
    from: PhantomData<fn(T)>,
}

impl<T, U, E: IntoDomain<U>, D: Domain<T>, F: Fn(T) -> E> Domain<U> for FlatMap<D, F, T> {
    fn draw(&self, source: &mut Source) -> U {
        let first = self.domain.draw(source);
        (self.f)(first).into_domain().draw(source)
    }
}

/// A custom domain, named: each field sits beside its domain, drawn in
/// order from the [`Source`] the closure is handed.
///
/// ```
/// # use proptastic::*;
/// # #[derive(Debug)] struct Trade { symbol: String, quantity: u64, buy: bool }
/// let trades = domain(|d| Trade {
///     symbol: d.draw(elements(["AAPL", "MSFT"])).into(),
///     quantity: d.draw(1..=1_000_000),
///     buy: d.draw(booleans()),
/// });
/// # let _ = trades;
/// ```
pub fn domain<T, F: Fn(&mut Source) -> T>(f: F) -> Custom<F> {
    Custom(f)
}

pub struct Custom<F>(F);

impl<T, F: Fn(&mut Source) -> T> Domain<T> for Custom<F> {
    fn draw(&self, source: &mut Source) -> T {
        (self.0)(source)
    }
}

/// A custom domain, combined: draws from each of `domains`, then builds
/// one value from them, as `for_all` hands several draws to `check`.
/// (Rust has no overloads, so this form needs a name of its own; the
/// name is a placeholder until the vocabulary settles it.)
///
/// ```
/// # use proptastic::*;
/// # #[derive(Debug)] struct Trade { symbol: String, quantity: u64, buy: bool }
/// let trades = domain_of(
///     (elements(["AAPL", "MSFT"]), 1..=1_000_000, booleans()),
///     |(symbol, quantity, buy)| Trade { symbol: symbol.into(), quantity, buy },
/// );
/// # let _ = trades;
/// ```
pub fn domain_of<T, U, Ds, F>(domains: Ds, build: F) -> Map<Ds::Domain, F, T>
where
    Ds: IntoDomain<T>,
    F: Fn(T) -> U,
{
    domains.into_domain().map(build)
}

/// Anything that becomes a domain where one goes: every [`Domain`], range
/// literals (`1..=100`, `0..100`) and tuples of them for several draws.
pub trait IntoDomain<T> {
    type Domain: Domain<T>;
    fn into_domain(self) -> Self::Domain;
}

impl<T, D: Domain<T>> IntoDomain<T> for D {
    type Domain = D;
    fn into_domain(self) -> D {
        self
    }
}

/// Several draws: `for_all((a, b))` draws `(x, y)`.
pub struct Tuple<Ds>(Ds);

macro_rules! tuples {
    ($(($($d:ident $t:ident $i:tt),+)),*) => {$(
        impl<$($t, $d: IntoDomain<$t>),+> IntoDomain<($($t,)+)> for ($($d,)+) {
            type Domain = Tuple<($($d::Domain,)+)>;
            fn into_domain(self) -> Self::Domain {
                Tuple(($(self.$i.into_domain(),)+))
            }
        }

        impl<$($t, $d: Domain<$t>),+> Domain<($($t,)+)> for Tuple<($($d,)+)> {
            fn draw(&self, source: &mut Source) -> ($($t,)+) {
                ($(self.0.$i.draw(source),)+)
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
mod tests {
    use super::*;
    use crate::{booleans, elements, integers, lists};

    fn replayed<T>(domain: impl IntoDomain<T>, values: &[u64]) -> T {
        Source::replay(values).draw(domain)
    }

    #[test]
    fn map_transforms_values() {
        let doubled = integers::<u32>().at_most(10).map(|n| n * 2);
        assert_eq!(replayed(doubled, &[4]), 8);
    }

    #[test]
    fn filter_redraws_until_a_value_passes() {
        let odd = integers::<u32>().at_most(10).filter(|n| n % 2 == 1);
        assert_eq!(replayed(odd, &[4, 6, 3]), 3);
    }

    #[test]
    fn a_named_domain_draws_in_order() {
        let pair = domain(|d| (d.draw(0..=9u8), d.draw(10..=19u8)));
        assert_eq!(replayed(pair, &[3, 4]), (3, 14));
    }

    #[test]
    fn a_combined_domain_draws_in_order() {
        let sum = domain_of((0..=9u8, 0..=9u8), |(a, b)| a + b);
        assert_eq!(replayed(sum, &[3, 4]), 7);
        let just = domain_of((), |()| "fixed");
        assert_eq!(replayed(just, &[]), "fixed");
        let one = domain_of(0..=9u8, |n| n * 10);
        assert_eq!(replayed(one, &[2]), 20);
    }

    #[test]
    fn both_forms_read_the_same_choices_the_same_way() {
        let named = domain(|d| (d.draw(0..=9u8), d.draw(booleans()), d.draw(lists(0..=3u8))));
        let combined = domain_of((0..=9u8, booleans(), lists(0..=3u8)), |t| t);
        let mut source = Source::random(9);
        for _ in 0..200 {
            let values: Vec<u64> = {
                let mut s = Source::random(source.choice(u64::MAX));
                s.draw(&named);
                s.choices().iter().map(|c| c.value).collect()
            };
            assert_eq!(replayed(&named, &values), replayed(&combined, &values));
        }
    }

    #[test]
    fn a_domain_can_be_drawn_by_reference() {
        let digit = elements([0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let pair = domain(|d| (d.draw(&digit), d.draw(&digit)));
        assert_eq!(replayed(pair, &[7, 8]), (7, 8));
    }

    #[test]
    fn flat_map_lets_one_value_decide_the_next_domain() {
        let sized = integers::<usize>()
            .at_most(5)
            .flat_map(|n| lists(booleans()).of_size(n));
        // size 2, then two booleans with no "more" flags
        assert_eq!(replayed(&sized, &[2, 1, 0]), vec![true, false]);
        let mut source = Source::random(4);
        for _ in 0..200 {
            assert!(source.draw(&sized).len() <= 5);
        }
    }

    #[test]
    fn a_tuple_draws_each_part() {
        assert_eq!(replayed((0..=9u8, 10..=19u8), &[1, 2]), (1, 12));
    }
}
