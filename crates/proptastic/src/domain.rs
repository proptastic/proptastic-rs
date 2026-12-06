//! [`Domain`], what a property's inputs are drawn from, and several draws at once as a tuple.

use crate::Source;

/// Draws values of `T` from a [`Source`]'s choices, laid out so that smaller choices draw simpler
/// values: then shrinking the choices shrinks the input, whatever the domain.
///
/// The value's type is a parameter, not an associated type, so the type a value is wanted as
/// flows back into the domain that draws it.
pub trait Domain<T> {
    /// One value, from the choices `source` hands out.
    fn draw(&self, source: &mut Source) -> T;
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

/// Several draws, in order: `for_all((a, b))` hands `check` a tuple `(x, y)`.
macro_rules! tuples {
    ($(($($domain:ident $value:ident $index:tt),+)),*) => {$(
        impl<$($value, $domain: Domain<$value>),+> Domain<($($value,)+)> for ($($domain,)+) {
            fn draw(&self, source: &mut Source) -> ($($value,)+) {
                ($(self.$index.draw(source),)+)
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
    use proptastic_files::choices::Choices;

    /// A digit, one choice up to 9.
    struct Digit;

    impl Domain<u64> for Digit {
        fn draw(&self, source: &mut Source) -> u64 {
            source.choice(9)
        }
    }

    fn replayed<T>(domain: &impl Domain<T>, text: &str) -> T {
        Source::replay(&Choices::parse(text).unwrap()).draw(domain)
    }

    #[test]
    fn a_tuple_draws_each_part_in_order() {
        assert_eq!(replayed(&(Digit,), "3"), (3,));
        assert_eq!(replayed(&(Digit, Digit), "1 2"), (1, 2));
        let six = (Digit, Digit, Digit, Digit, Digit, Digit);
        assert_eq!(replayed(&six, "1 2 3 4 5 6"), (1, 2, 3, 4, 5, 6));
    }

    #[test]
    fn a_domain_draws_by_reference_and_boxed() {
        let boxed: Box<dyn Domain<u64>> = Box::new(Digit);
        assert_eq!(replayed(&(&Digit, boxed), "7 8"), (7, 8));
    }
}
