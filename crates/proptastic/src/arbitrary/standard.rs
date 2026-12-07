//! The standard types by type, each drawn as its word draws it: numbers as `integers` and
//! `doubles`, `bool` as `booleans`, `String` as `strings`, `Option` as `optionals`, tuples as a
//! tuple of domains, a `Result` as `one_of` its two, `Ok` first; and those with no word of their
//! own, `char`, arrays, the pointers and the `NonZero` integers.

use std::num::{
    NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroIsize, NonZeroU8,
    NonZeroU16, NonZeroU32, NonZeroU64, NonZeroU128, NonZeroUsize,
};
use std::rc::Rc;
use std::sync::Arc;

use super::{Arbitrary, ByType, Parts};
use crate::attempt::reject;
use crate::domains::Characters;
use crate::spans::Label;
use crate::{Domain, Source, booleans, doubles, integers, strings};

/// Each number type, as `integers::<T>()` or `doubles::<T>()` draws it.
macro_rules! numbers {
    ($word:ident: $($number:ty),*) => {$(
        impl Arbitrary for $number {
            fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
                $word::<$number>().draw(source)
            }
        }
    )*};
}

numbers!(integers: i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
numbers!(doubles: f32, f64);

impl Arbitrary for bool {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        booleans().draw(source)
    }
}

/// As `strings()` draws: everyday characters first, the shortest first.
impl Arbitrary for String {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        strings().draw(source)
    }
}

/// One character, a Unicode scalar value, as `strings()` draws each of its own (E26): one choice,
/// its place in strings' order, so `a` is the simplest, then the rest of the letters, the digits,
/// printable ASCII, the controls and the rest of Unicode; at random, an edge character one time in
/// four. No word draws a character alone: a `char` comes by its type.
impl Arbitrary for char {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        Characters::all().draw(source)
    }
}

/// Nothing, from no choices.
impl Arbitrary for () {
    fn arbitrary(_source: &mut Source, _by_type: &ByType<'_>) -> Self {}
}

/// As `optionals(…)` draws: `None` first, then `Some`, three tries in four. Past 4 levels deep
/// in a type that holds itself through it, `None`, from no choice, so the draw ends.
impl<T: Arbitrary> Arbitrary for Option<T> {
    fn arbitrary(source: &mut Source, by_type: &ByType<'_>) -> Self {
        if by_type.too_deep::<T>() {
            return None;
        }
        let optional = source.open(Label::Optional);
        let value = source.flag(0.75).then(|| by_type.draw(source));
        source.close(optional);
        value
    }

    fn holds(parts: &mut Parts) {
        parts.holds::<T>();
    }
}

/// `Ok` or `Err`, as `one_of` picks between two, `Ok` the simplest.
impl<T: Arbitrary, E: Arbitrary> Arbitrary for Result<T, E> {
    fn arbitrary(source: &mut Source, by_type: &ByType<'_>) -> Self {
        let variant = source.open(Label::Variant);
        let value = if source.even(1) == 0 {
            Ok(by_type.draw(source))
        } else {
            Err(by_type.draw(source))
        };
        source.close(variant);
        value
    }

    fn holds(parts: &mut Parts) {
        parts.holds::<T>();
        parts.holds::<E>();
    }
}

/// As `big_integers()` draws: -2^127 to 2^127-1, as `i128` does, behind the `num-bigint` feature.
#[cfg(feature = "num-bigint")]
#[cfg_attr(docsrs, doc(cfg(feature = "num-bigint")))]
impl Arbitrary for num_bigint::BigInt {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        crate::big_integers().draw(source)
    }
}

/// Each pointer, as the value it points to.
macro_rules! pointers {
    ($($pointer:ident),*) => {$(
        impl<T: Arbitrary> Arbitrary for $pointer<T> {
            fn arbitrary(source: &mut Source, by_type: &ByType<'_>) -> Self {
                $pointer::new(by_type.draw(source))
            }

            fn holds(parts: &mut Parts) {
                parts.holds::<T>();
            }
        }
    )*};
}

pointers!(Box, Rc, Arc);

/// `N` values, as a tuple of `N` draws: each in a field's span, the whole in a record's.
impl<T: Arbitrary, const N: usize> Arbitrary for [T; N] {
    fn arbitrary(source: &mut Source, by_type: &ByType<'_>) -> Self {
        by_type.fields(source, |source| {
            std::array::from_fn(|_| by_type.part::<T>(source))
        })
    }

    fn holds(parts: &mut Parts) {
        parts.holds::<T>();
    }
}

/// Several values, as a tuple of domains draws them: each in a field's span, the whole in a
/// record's.
macro_rules! tuples {
    ($(($($part:ident),+)),*) => {$(
        impl<$($part: Arbitrary),+> Arbitrary for ($($part,)+) {
            fn arbitrary(source: &mut Source, by_type: &ByType<'_>) -> Self {
                by_type.fields(source, |source| ($(by_type.part::<$part>(source),)+))
            }

            fn holds(parts: &mut Parts) {
                $(parts.holds::<$part>();)+
            }
        }
    )*};
}

tuples!(
    (A),
    (A, B),
    (A, B, C),
    (A, B, C, D),
    (A, B, C, D, E),
    (A, B, C, D, E, F)
);

/// Each signed `NonZero` integer: every value of its integer but 0, from one choice whose 0 draws
/// 1, then 2, -1, 3, -2…, so it shrinks toward 1, and both ends are drawn often.
macro_rules! signed_non_zero {
    ($($non_zero:ident $number:ident),*) => {$(
        impl Arbitrary for $non_zero {
            fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
                // One short of the top, so the values from 0 up move one up past 0, and none is lost.
                let below = integers::<$number>().less_than($number::MAX).draw(source);
                non_zero(if below < 0 { below } else { below + 1 })
            }
        }
    )*};
}

signed_non_zero!(
    NonZeroI8 i8,
    NonZeroI16 i16,
    NonZeroI32 i32,
    NonZeroI64 i64,
    NonZeroI128 i128,
    NonZeroIsize isize
);

/// Each unsigned `NonZero` integer, as `integers::<T>().at_least(1)` draws it.
macro_rules! unsigned_non_zero {
    ($($non_zero:ident $number:ident),*) => {$(
        impl Arbitrary for $non_zero {
            fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
                non_zero(integers::<$number>().at_least(1).draw(source))
            }
        }
    )*};
}

unsigned_non_zero!(
    NonZeroU8 u8,
    NonZeroU16 u16,
    NonZeroU32 u32,
    NonZeroU64 u64,
    NonZeroU128 u128,
    NonZeroUsize usize
);

/// `value`, which isn't 0, as its `NonZero`.
fn non_zero<T: TryInto<N>, N>(value: T) -> N {
    match value.try_into() {
        Ok(value) => value,
        Err(_) => reject("a NonZero"),
    }
}
