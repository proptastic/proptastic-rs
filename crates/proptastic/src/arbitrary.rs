//! [`Arbitrary`], a type that says how it's drawn, behind [`any::<T>()`](any) (R5): every number
//! type, `bool`, `char`, `String`, `Option`, `Vec`, the sets and maps, tuples, arrays, `Box`,
//! `Rc`, `Arc`, `Result` and the `NonZero` integers, and a struct or an enum of yours with
//! `#[derive(Arbitrary)]`. [`Any::with`] gives one field its own domain wherever its type is drawn,
//! named by the field token the derive makes, `Trade::QUANTITY` (E25).

use std::any::{Any as Erased, TypeId};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::rc::Rc;

use crate::{Domain, IntoDomain, Source};

mod by_type;
mod collections;
mod standard;

pub use by_type::{ByType, Parts, Variant};

/// A type `any::<T>()` can draw: each value from the choices a [`Source`] hands out, laid out as
/// proptastic's own domains lay theirs, so a smaller choice draws a simpler value.
///
/// `#[derive(Arbitrary)]` makes a struct or an enum one: each field drawn by its type in the
/// order declared, an enum's variants in the order declared, the first the simplest, each as
/// likely as another unless `#[proptastic(weighted = 3)]` says. An enum that holds itself, as a
/// tree does, draws only the variants that don't once it's 4 levels deep, and a collection of it
/// draws fewer elements the deeper it is, so every draw ends.
///
/// # Examples
///
/// ```
/// use proptastic::{Arbitrary, SourceForm, any, for_all};
///
/// #[derive(Debug, Arbitrary, SourceForm)]
/// enum Side {
///     Buy,
///     Sell,
/// }
///
/// #[derive(Debug, Arbitrary, SourceForm)]
/// struct Trade {
///     side: Side,
///     quantity: u32,
/// }
///
/// for_all(any::<Trade>().with(Trade::QUANTITY, 1..=100))
///     .id("a_trade_has_a_quantity")
///     .check(|trade| assert!(trade.quantity >= 1));
/// ```
///
/// A type of your own that the derive can't read is drawn by hand, from the [`Source`]:
///
/// ```
/// use proptastic::{Arbitrary, ByType, Source};
///
/// struct Cents(u64);
///
/// impl Arbitrary for Cents {
///     fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
///         Cents(source.draw(0..=1_000_000))
///     }
/// }
/// ```
pub trait Arbitrary: Sized + 'static {
    /// One value, from the choices `source` hands out. `by_type` draws a part by its type, as
    /// `by_type.draw::<u32>(source)`, so a [`with`](Any::with) reaches it.
    fn arbitrary(source: &mut Source, by_type: &ByType<'_>) -> Self;

    /// Adds the types a value holds, `parts.holds::<Line>()` for each, so a
    /// [`with`](Any::with) knows its field is drawn and a type that holds itself knows how deep
    /// it is. A type that holds nothing drawn by type leaves it as it is.
    fn holds(parts: &mut Parts) {
        let _ = parts;
    }
}

/// Every value of `T` by its type, as its [`Arbitrary`] says: `any::<u8>()`,
/// `any::<BTreeSet<u32>>()`, `any::<Trade>()`.
///
/// # Examples
///
/// ```
/// use std::collections::BTreeSet;
///
/// use proptastic::{any, for_all};
///
/// for_all(any::<BTreeSet<u8>>())
///     .id("a_set_holds_no_value_twice")
///     .check(|set| {
///         let mut values: Vec<u8> = set.iter().copied().collect();
///         values.dedup();
///         assert_eq!(values.len(), set.len());
///     });
/// ```
///
/// ```
/// use proptastic::{Arbitrary, SourceForm, any, for_all};
///
/// // A struct of yours, by its derive: each field by its own type.
/// #[derive(Arbitrary, Debug, SourceForm)]
/// struct Line {
///     quantity: u32,
///     gift: bool,
/// }
///
/// for_all(any::<Line>())
///     .id("a_line_costs_no_less_than_one_of_it")
///     .check(|line| assert!(u64::from(line.quantity) * 2 >= u64::from(line.quantity)));
/// ```
pub fn any<T: Arbitrary>() -> Any<T> {
    Any {
        overrides: Rc::new(HashMap::new()),
        of: PhantomData,
    }
}

/// The domain each field given its own, by its owner's type and its place.
type Overrides = HashMap<(TypeId, usize), Rc<dyn Erased>>;

/// Values of a type by its type: made by [`any`].
pub struct Any<T> {
    overrides: Rc<Overrides>,
    of: PhantomData<fn() -> T>,
}

impl<T> Clone for Any<T> {
    fn clone(&self) -> Self {
        Self {
            overrides: Rc::clone(&self.overrides),
            of: PhantomData,
        }
    }
}

impl<T: Arbitrary> Any<T> {
    /// This domain with `field` drawn from `domain`, wherever its struct is drawn, however deep:
    /// `any::<Order>().with(Line::QUANTITY, 1..=9)` reaches every `Line` of every `Order`. The
    /// token is the derive's, typed by the struct and the field, so a field renamed or retyped
    /// breaks at compile time. A field `T` never holds is refused.
    ///
    /// # Panics
    ///
    /// When `T` holds no `S`, so the field is never drawn.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{Arbitrary, Domain, Source, any};
    ///
    /// #[derive(Arbitrary)]
    /// struct Line {
    ///     quantity: u32,
    /// }
    ///
    /// #[derive(Arbitrary)]
    /// struct Order {
    ///     lines: Vec<Line>,
    /// }
    ///
    /// let orders = any::<Order>().with(Line::QUANTITY, 1..=9);
    /// let order = orders.draw(&mut Source::random(1));
    /// assert!(order.lines.iter().all(|line| (1..=9).contains(&line.quantity)));
    /// ```
    ///
    /// A domain of another type than the field's doesn't compile:
    ///
    /// ```compile_fail,E0277
    /// # use proptastic::{Arbitrary, any};
    /// # #[derive(Arbitrary)]
    /// # struct Line {
    /// #     quantity: u32,
    /// # }
    /// let lines = any::<Line>().with(Line::QUANTITY, 1..=9_i64);
    /// ```
    ///
    /// Nor does a field that isn't there, renamed since:
    ///
    /// ```compile_fail,E0599
    /// # use proptastic::{Arbitrary, any};
    /// # #[derive(Arbitrary)]
    /// # struct Line {
    /// #     count: u32,
    /// # }
    /// let lines = any::<Line>().with(Line::QUANTITY, 1..=9);
    /// ```
    #[track_caller]
    pub fn with<S: Arbitrary, F: Arbitrary>(
        self,
        field: Field<S, F>,
        domain: impl IntoDomain<F, Domain: 'static>,
    ) -> Self {
        let mut parts = Parts::default();
        parts.holds::<T>();
        if !parts.reached(TypeId::of::<S>()) {
            panic!(
                "proptastic: {} is never drawn, because {} holds no {}",
                field.name,
                short(std::any::type_name::<T>()),
                short(std::any::type_name::<S>()),
            );
        }
        let drawn: Box<dyn Domain<F>> = Box::new(domain.into_domain());
        let mut overrides = (*self.overrides).clone();
        overrides.insert((TypeId::of::<S>(), field.index), Rc::new(drawn));
        Self {
            overrides: Rc::new(overrides),
            of: PhantomData,
        }
    }
}

impl<T: Arbitrary> Domain<T> for Any<T> {
    fn draw(&self, source: &mut Source) -> T {
        ByType::new(&self.overrides).draw::<T>(source)
    }

    fn cases(&self) -> usize {
        let mut parts = Parts::default();
        T::holds(&mut parts);
        parts.cases.max(1)
    }
}

/// A field of the struct `S`, of type `F`: the token `#[derive(Arbitrary)]` makes for each, named
/// as the field in upper snake case, `Trade::QUANTITY`, or by its place in a tuple struct,
/// `Pair::_0`, for [`Any::with`].
pub struct Field<S, F> {
    index: usize,
    name: &'static str,
    of: PhantomData<fn(&S) -> F>,
}

impl<S, F> Field<S, F> {
    /// The field at `index` in its struct's declaration, named `name` (`Trade::QUANTITY`): what
    /// the derive writes.
    #[doc(hidden)]
    pub const fn new(index: usize, name: &'static str) -> Self {
        Self {
            index,
            name,
            of: PhantomData,
        }
    }
}

impl<S, F> Clone for Field<S, F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S, F> Copy for Field<S, F> {}

impl<S, F> std::fmt::Debug for Field<S, F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

/// A type's name without its paths: `Vec<Line>` for `alloc::vec::Vec<shop::Line>`.
fn short(name: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ':' && chars.peek() == Some(&':') {
            chars.next();
            word.clear();
        } else if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            out.push_str(&word);
            word.clear();
            out.push(c);
        }
    }
    out + &word
}

#[cfg(test)]
mod tests;
