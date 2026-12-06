//! The built-in domains: integers and range literals, doubles, booleans,
//! strings, collections, picks, and `any::<T>()` by type.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::ops::{Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};

use crate::bounds::{SizeRange, size_connectors};
use crate::property::reject;
use crate::{Domain, IntoDomain, Source};

// ---------------------------------------------------------------- integers

/// A primitive integer type up to 64 bits wide.
pub trait Integer: Copy {
    const LOWEST: i128;
    const HIGHEST: i128;
    fn widen(self) -> i128;
    fn narrow(wide: i128) -> Self;
}

macro_rules! integer {
    ($($t:ty),*) => {$(
        impl Integer for $t {
            const LOWEST: i128 = <$t>::MIN as i128;
            const HIGHEST: i128 = <$t>::MAX as i128;
            fn widen(self) -> i128 { self as i128 }
            fn narrow(wide: i128) -> Self { wide as $t }
        }

        impl Arbitrary for $t {
            fn arbitrary() -> impl Domain<Self> {
                integers::<$t>()
            }
        }
    )*};
}

integer!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);

/// Integers of type `T`, all of them until bounded: `integers::<i64>()`,
/// `integers::<u8>().at_least(1).less_than(10)`.
pub fn integers<T: Integer>() -> Integers<T> {
    Integers {
        lo: T::LOWEST,
        hi: T::HIGHEST,
        said: Said::default(),
        of: PhantomData,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Integers<T> {
    pub(crate) lo: i128,
    pub(crate) hi: i128,
    /// How the bounds were written, so an empty domain is named as typed.
    pub(crate) said: Said,
    pub(crate) of: PhantomData<fn() -> T>,
}

/// The bound words as written: `(word, n)` for each end, and the range
/// operator when the domain came from a range literal.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Said {
    pub(crate) lo: Option<(&'static str, i128)>,
    pub(crate) hi: Option<(&'static str, i128)>,
    pub(crate) range: Option<&'static str>,
}

impl<T: Integer> Integers<T> {
    fn said_as_range(self, op: &'static str) -> Self {
        Self {
            said: Said {
                range: Some(op),
                ..self.said
            },
            ..self
        }
    }
}

impl<T: Integer> Domain<T> for Integers<T> {
    fn draw(&self, d: &mut Source) -> T {
        if self.lo > self.hi {
            crate::report::usage(crate::report::empty_integers(
                std::any::type_name::<T>(),
                self.said,
            ));
        }
        T::narrow(draw_between(d, self.lo, self.hi))
    }
}

/// An integer in `[lo, hi]`, shrinking towards zero when the range holds
/// it (positive first), else towards the bound nearer zero.
pub(crate) fn draw_between(d: &mut Source, lo: i128, hi: i128) -> i128 {
    assert!(lo <= hi, "an empty domain: no integer is in {lo}..={hi}");
    let span = u64::try_from(hi - lo).expect("integer domains up to 64 bits wide");
    let c = i128::from(d.choice(span));
    if lo >= 0 {
        lo + c
    } else if hi <= 0 {
        hi - c
    } else {
        let (below, above) = (-lo, hi);
        let both = below.min(above);
        if c <= 2 * both {
            if c % 2 == 1 { (c + 1) / 2 } else { -c / 2 }
        } else if above > below {
            c - both
        } else {
            both - c
        }
    }
}

// Range literals keep their Rust meaning: `1..=100` is closed, `0..100`
// half-open, `5..` and `..=9` open at one end.

/// A range literal becomes `integers()` bounded the same way. Ranges are
/// [`IntoDomain`], not [`Domain`], so they stay plain iterators and
/// `(0..n).map(f)` keeps its Rust meaning in a test file.
macro_rules! range_domains {
    ($($t:ty),*) => {$(
        impl IntoDomain<$t> for RangeInclusive<$t> {
            type Domain = Integers<$t>;
            fn into_domain(self) -> Integers<$t> {
                integers::<$t>()
                    .at_least(*self.start())
                    .at_most(*self.end())
                    .said_as_range("..=")
            }
        }

        impl IntoDomain<$t> for Range<$t> {
            type Domain = Integers<$t>;
            fn into_domain(self) -> Integers<$t> {
                integers::<$t>()
                    .at_least(self.start)
                    .less_than(self.end)
                    .said_as_range("..")
            }
        }

        impl IntoDomain<$t> for RangeFrom<$t> {
            type Domain = Integers<$t>;
            fn into_domain(self) -> Integers<$t> {
                integers::<$t>().at_least(self.start)
            }
        }

        impl IntoDomain<$t> for RangeToInclusive<$t> {
            type Domain = Integers<$t>;
            fn into_domain(self) -> Integers<$t> {
                integers::<$t>().at_most(self.end)
            }
        }

        impl IntoDomain<$t> for RangeTo<$t> {
            type Domain = Integers<$t>;
            fn into_domain(self) -> Integers<$t> {
                integers::<$t>().less_than(self.end)
            }
        }
    )*};
}

range_domains!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);

// --------------------------------------------------- doubles and booleans

/// Finite doubles: mostly small whole numbers and simple fractions, now
/// and then any finite bit pattern. Shrinks towards 0.0.
pub fn doubles() -> Doubles {
    Doubles
}

#[derive(Clone, Copy, Debug)]
pub struct Doubles;

impl Domain<f64> for Doubles {
    fn draw(&self, d: &mut Source) -> f64 {
        match d.choice(2) {
            0 => draw_between(d, -1000, 1000) as f64,
            1 => {
                let whole = draw_between(d, -1000, 1000) as f64;
                whole + d.choice(1023) as f64 / 1024.0
            }
            _ => {
                let x = f64::from_bits(d.choice(u64::MAX));
                if x.is_finite() {
                    x
                } else {
                    f64::MAX.copysign(x)
                }
            }
        }
    }
}

pub fn booleans() -> Booleans {
    Booleans
}

#[derive(Clone, Copy, Debug)]
pub struct Booleans;

impl Domain<bool> for Booleans {
    fn draw(&self, d: &mut Source) -> bool {
        d.choice(1) == 1
    }
}

// ------------------------------------------------------------------- sizes

/// The longest a collection gets when nothing bounds it from above.
pub const DEFAULT_MAX_SIZE: usize = 64;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Size {
    pub(crate) min: usize,
    pub(crate) max: usize,
}

impl Size {
    const ANY: Size = Size {
        min: 0,
        max: DEFAULT_MAX_SIZE,
    };

    pub(crate) fn new(range: impl SizeRange) -> Self {
        let (min, max) = range.bounds();
        assert!(min <= max, "an empty size range {min}..={max}");
        Self { min, max }
    }

    /// The chance of one more element, for an average of about eight.
    fn more(self) -> f64 {
        let average = ((self.max - self.min) as f64).min(8.0);
        average / (average + 1.0)
    }
}

/// Draws a collection: `min` elements outright, then each further one
/// behind a "more" flag, so deleting choices deletes elements.
fn collection<T>(d: &mut Source, size: Size, mut element: impl FnMut(&mut Source) -> T) -> Vec<T> {
    let more = size.more();
    let mut out = Vec::new();
    while out.len() < size.max && (out.len() < size.min || d.weighted(more)) {
        out.push(element(d));
    }
    out
}

/// Draws distinct keys the same way; a repeat is skipped, and too many
/// repeats end the collection (or discard the try below `min`).
fn distinct<K: Ord>(
    d: &mut Source,
    size: Size,
    mut add: impl FnMut(&mut Source) -> Option<K>,
) -> usize {
    let more = size.more();
    let (mut len, mut repeats) = (0, 0);
    while len < size.max && (len < size.min || d.weighted(more)) {
        if add(d).is_some() {
            len += 1;
        } else {
            repeats += 1;
            if repeats > 100 {
                if len < size.min {
                    reject();
                }
                break;
            }
        }
    }
    len
}

// ------------------------------------------------------------------ strings

/// The plain characters, simplest first; anything else is "exotic".
const PLAIN: &[u8] = b"abcdefghijklmnopqrstuvwxyz\
                       ABCDEFGHIJKLMNOPQRSTUVWXYZ\
                       0123456789 \
                       !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~\n\t";
const EXOTIC_START: u32 = 0xA0;
const SURROGATES: u32 = 0x800;

fn exotic(index: u64) -> char {
    let mut cp = EXOTIC_START + index as u32;
    if cp >= 0xD800 {
        cp += SURROGATES;
    }
    char::from_u32(cp).unwrap_or('\u{FFFD}')
}

fn draw_char(d: &mut Source) -> char {
    if d.weighted(0.1) {
        exotic(d.choice(u64::from(char::MAX as u32 - EXOTIC_START - SURROGATES)))
    } else {
        PLAIN[d.choice(PLAIN.len() as u64 - 1) as usize] as char
    }
}

/// Strings of any characters, mostly printable ASCII:
/// `strings().of_length(1..=8)`.
pub fn strings() -> Strings {
    Strings { size: Size::ANY }
}

#[derive(Clone, Copy, Debug)]
pub struct Strings {
    size: Size,
}

size_connectors!(Strings, of_length);

impl Domain<String> for Strings {
    fn draw(&self, d: &mut Source) -> String {
        collection(d, self.size, draw_char).into_iter().collect()
    }
}

// -------------------------------------------------------------- collections

/// Lists of `element`s, as a `Vec`: `lists(integers::<i32>()).of_size(0..=50)`.
pub fn lists<T, D: IntoDomain<T>>(element: D) -> Lists<D::Domain> {
    Lists {
        element: element.into_domain(),
        size: Size::ANY,
    }
}

pub struct Lists<D> {
    element: D,
    size: Size,
}

size_connectors!(Lists<D>, of_size);

impl<T, D: Domain<T>> Domain<Vec<T>> for Lists<D> {
    fn draw(&self, d: &mut Source) -> Vec<T> {
        collection(d, self.size, |d| self.element.draw(d))
    }
}

/// Sets of distinct `element`s, as a `BTreeSet` so they print in order.
pub fn sets<T, D: IntoDomain<T>>(element: D) -> Sets<D::Domain> {
    Sets {
        element: element.into_domain(),
        size: Size::ANY,
    }
}

pub struct Sets<D> {
    element: D,
    size: Size,
}

size_connectors!(Sets<D>, of_size);

impl<T: Ord, D: Domain<T>> Domain<BTreeSet<T>> for Sets<D> {
    fn draw(&self, d: &mut Source) -> BTreeSet<T> {
        let mut out = BTreeSet::new();
        distinct(d, self.size, |d| {
            let x = self.element.draw(d);
            (!out.contains(&x)).then(|| out.insert(x))
        });
        out
    }
}

/// Maps from distinct `key`s to `value`s, as a `BTreeMap`.
pub fn maps<A, B, K: IntoDomain<A>, V: IntoDomain<B>>(
    key: K,
    value: V,
) -> Maps<K::Domain, V::Domain> {
    Maps {
        key: key.into_domain(),
        value: value.into_domain(),
        size: Size::ANY,
    }
}

pub struct Maps<K, V> {
    key: K,
    value: V,
    size: Size,
}

size_connectors!(Maps<K, V>, of_size);

impl<A: Ord, B, K: Domain<A>, V: Domain<B>> Domain<BTreeMap<A, B>> for Maps<K, V> {
    fn draw(&self, d: &mut Source) -> BTreeMap<A, B> {
        let mut out = BTreeMap::new();
        distinct(d, self.size, |d| {
            let k = self.key.draw(d);
            if out.contains_key(&k) {
                return None;
            }
            let v = self.value.draw(d);
            out.insert(k, v);
            Some(())
        });
        out
    }
}

/// `Some` drawn from `inner` most of the time, else `None`.
pub fn optionals<T, D: IntoDomain<T>>(inner: D) -> Optionals<D::Domain> {
    Optionals(inner.into_domain())
}

pub struct Optionals<D>(D);

impl<T, D: Domain<T>> Domain<Option<T>> for Optionals<D> {
    fn draw(&self, d: &mut Source) -> Option<T> {
        d.weighted(0.8).then(|| self.0.draw(d))
    }
}

// -------------------------------------------------------------------- picks

/// One of the given values, the first being the simplest:
/// `elements(["AAPL", "MSFT"])`.
pub fn elements<T: Clone>(values: impl IntoIterator<Item = T>) -> Elements<T> {
    let values: Vec<T> = values.into_iter().collect();
    assert!(!values.is_empty(), "elements needs at least one value");
    Elements(values)
}

pub struct Elements<T>(Vec<T>);

impl<T: Clone> Domain<T> for Elements<T> {
    fn draw(&self, d: &mut Source) -> T {
        self.0[d.choice(self.0.len() as u64 - 1) as usize].clone()
    }
}

/// A value from one of the given domains, the first being the simplest:
/// `one_of((deposits(), withdrawals()))`.
pub fn one_of<T, Ds: Choices<T>>(domains: Ds) -> OneOf<Ds::Domains> {
    OneOf(domains.into_domains())
}

pub struct OneOf<Ds>(Ds);

/// A tuple of things that become domains of the same `T`, for `one_of`.
pub trait Choices<T> {
    type Domains;
    fn into_domains(self) -> Self::Domains;
}

macro_rules! one_of {
    ($(($n:literal; $($d:ident $i:tt),+)),*) => {$(
        impl<T, $($d: IntoDomain<T>),+> Choices<T> for ($($d,)+) {
            type Domains = ($($d::Domain,)+);
            fn into_domains(self) -> Self::Domains {
                ($(self.$i.into_domain(),)+)
            }
        }

        impl<T, $($d: Domain<T>),+> Domain<T> for OneOf<($($d,)+)> {
            fn draw(&self, d: &mut Source) -> T {
                match d.choice($n - 1) {
                    $($i => self.0.$i.draw(d),)+
                    _ => unreachable!("a choice above its bound"),
                }
            }
        }
    )*};
}

one_of!(
    (1; DA 0),
    (2; DA 0, DB 1),
    (3; DA 0, DB 1, DC 2),
    (4; DA 0, DB 1, DC 2, DD 3),
    (5; DA 0, DB 1, DC 2, DD 3, DE 4),
    (6; DA 0, DB 1, DC 2, DD 3, DE 4, DF 5)
);

// ------------------------------------------------------------------ by type

/// A type with a default domain, for `any::<T>()`. Derive it with
/// `#[derive(Arbitrary)]`, which also derives [`SourceForm`](crate::SourceForm).
pub trait Arbitrary: Sized {
    /// The type's default domain.
    fn arbitrary() -> impl Domain<Self>;
}

/// The default domain of `T`.
pub fn any<T: Arbitrary>() -> Any<T> {
    Any(PhantomData)
}

pub struct Any<T>(PhantomData<fn() -> T>);

impl<T: Arbitrary> Domain<T> for Any<T> {
    fn draw(&self, source: &mut Source) -> T {
        T::arbitrary().draw(source)
    }
}

/// Any character, mostly printable ASCII: the domain behind `any::<char>()`.
struct Chars;

impl Domain<char> for Chars {
    fn draw(&self, source: &mut Source) -> char {
        draw_char(source)
    }
}

macro_rules! arbitrary {
    ($($t:ty => $domain:expr),* $(,)?) => {$(
        impl Arbitrary for $t {
            fn arbitrary() -> impl Domain<Self> {
                $domain
            }
        }
    )*};
}

arbitrary!(
    bool => booleans(),
    f64 => doubles(),
    char => Chars,
    String => strings(),
    () => (),
);

impl<T: Arbitrary> Arbitrary for Vec<T> {
    fn arbitrary() -> impl Domain<Self> {
        lists(any::<T>())
    }
}

impl<T: Arbitrary + Ord> Arbitrary for BTreeSet<T> {
    fn arbitrary() -> impl Domain<Self> {
        sets(any::<T>())
    }
}

impl<K: Arbitrary + Ord, V: Arbitrary> Arbitrary for BTreeMap<K, V> {
    fn arbitrary() -> impl Domain<Self> {
        maps(any::<K>(), any::<V>())
    }
}

impl<T: Arbitrary> Arbitrary for Option<T> {
    fn arbitrary() -> impl Domain<Self> {
        optionals(any::<T>())
    }
}

macro_rules! arbitrary_tuples {
    ($(($($t:ident),+)),*) => {$(
        impl<$($t: Arbitrary),+> Arbitrary for ($($t,)+) {
            fn arbitrary() -> impl Domain<Self> {
                ($(any::<$t>(),)+).into_domain()
            }
        }
    )*};
}

arbitrary_tuples!(
    (A),
    (A, B),
    (A, B, C),
    (A, B, C, E),
    (A, B, C, E, F),
    (A, B, C, E, F, G)
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{at_least, at_most};

    fn replayed<T>(domain: impl IntoDomain<T>, values: &[u64]) -> T {
        Source::replay(values).draw(domain)
    }

    #[test]
    fn zero_choices_give_the_simplest_values() {
        assert_eq!(replayed(integers::<i64>(), &[]), 0);
        assert_eq!(replayed(5..=9u32, &[]), 5);
        assert_eq!(replayed(-9..=-5i32, &[]), -5);
        assert_eq!(replayed(doubles(), &[]), 0.0);
        assert!(!replayed(booleans(), &[]));
        assert_eq!(replayed(strings(), &[]), "");
        assert_eq!(replayed(lists(integers::<u8>()), &[]), Vec::<u8>::new());
        assert_eq!(replayed(optionals(integers::<u8>()), &[]), None);
        assert_eq!(replayed(elements(["AAPL", "MSFT"]), &[]), "AAPL");
        assert_eq!(replayed(any::<(u8, bool)>(), &[]), (0, false));
    }

    #[test]
    fn signed_integers_order_by_distance_from_zero() {
        let order: Vec<i32> = (0..7).map(|c| replayed(-2..=4i32, &[c])).collect();
        assert_eq!(order, [0, 1, -1, 2, -2, 3, 4]);
        let order: Vec<i32> = (0..5).map(|c| replayed(-3..=1i32, &[c])).collect();
        assert_eq!(order, [0, 1, -1, -2, -3]);
    }

    #[test]
    fn full_width_integers_reach_both_ends() {
        assert_eq!(replayed(integers::<i64>(), &[u64::MAX]), i64::MIN);
        assert_eq!(replayed(integers::<i64>(), &[u64::MAX - 2]), i64::MAX);
        assert_eq!(replayed(integers::<u64>(), &[u64::MAX]), u64::MAX);
        assert_eq!(replayed(integers::<i8>(), &[255]), i8::MIN);
    }

    #[test]
    fn the_bound_words_mean_what_they_say() {
        let mut d = Source::random(11);
        for _ in 0..1000 {
            let n = d.draw(integers::<i32>().at_least(-3).at_most(3));
            assert!((-3..=3).contains(&n));
            let n = d.draw(integers::<i32>().greater_than(-3).less_than(3));
            assert!((-2..=2).contains(&n));
        }
        assert_eq!(replayed(integers::<u8>().greater_than(4), &[]), 5);
        assert_eq!(replayed(integers::<i8>().less_than(-4), &[]), -5);
    }

    #[test]
    fn range_literals_keep_their_rust_meaning() {
        let mut d = Source::random(12);
        for _ in 0..1000 {
            assert!((1..=100).contains(&d.draw(1..=100u64)));
            assert!((0..10).contains(&d.draw(0..10i8)));
            assert!(d.draw(250u8..) >= 250);
            assert!(d.draw(..=-120i8) <= -120);
        }
        assert_eq!(replayed(0..10u8, &[u64::MAX]), 9);
    }

    #[test]
    #[should_panic(expected = "has no values")]
    fn an_empty_domain_says_so() {
        replayed(integers::<u8>().greater_than(3).less_than(4), &[]);
    }

    #[test]
    fn a_list_reads_more_flags_then_elements() {
        // more, 3, more, 1, stop
        assert_eq!(
            replayed(lists(integers::<u8>()), &[1, 3, 1, 1, 0]),
            vec![3, 1]
        );
        // at least two: no flags before the second element
        let at_least_two = lists(integers::<u8>()).of_size(2..=4);
        assert_eq!(replayed(at_least_two, &[7, 8, 0]), vec![7, 8]);
    }

    #[test]
    fn both_size_forms_bound_the_size() {
        let mut d = Source::random(5);
        for _ in 0..300 {
            let xs = d.draw(lists(integers::<u8>()).of_size(2..=5));
            assert!((2..=5).contains(&xs.len()));
            assert!(d.draw(lists(integers::<u8>()).of_size(at_most(3))).len() <= 3);
            assert!(!d.draw(lists(integers::<u8>()).non_empty()).is_empty());
            assert!(d.draw(lists(integers::<u8>()).of_size(at_least(4))).len() >= 4);
            let s = d.draw(strings().of_length(1..4));
            assert!((1..4).contains(&s.chars().count()));
        }
    }

    #[test]
    fn sets_and_maps_hold_distinct_keys() {
        let mut d = Source::random(6);
        for _ in 0..300 {
            let set = d.draw(sets(0..=3u8).of_size(2..=4));
            assert!((2..=4).contains(&set.len()));
            let map = d.draw(maps(0..=9u8, booleans()).of_size(at_most(5)));
            assert!(map.len() <= 5);
        }
    }

    #[test]
    fn one_of_picks_a_domain_then_draws_from_it() {
        let d = one_of((0..=9u8, 100..=109u8));
        assert_eq!(replayed(&d, &[0, 3]), 3);
        assert_eq!(replayed(&d, &[1, 3]), 103);
    }

    #[test]
    fn doubles_stay_finite() {
        let mut d = Source::random(8);
        for _ in 0..1000 {
            assert!(d.draw(doubles()).is_finite());
        }
    }

    #[test]
    fn exotic_chars_skip_surrogates() {
        let last = u64::from(char::MAX as u32 - EXOTIC_START - SURROGATES);
        assert_eq!(exotic(0), '\u{A0}');
        assert_eq!(exotic(last), char::MAX);
        assert_eq!(exotic(0xD800 - u64::from(EXOTIC_START)), '\u{E000}');
    }
}
