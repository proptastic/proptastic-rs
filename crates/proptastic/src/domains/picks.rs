//! `booleans`, `elements`, `one_of` and `weighted`: a value picked from those given.

use std::collections::HashSet;
use std::mem::discriminant;

use crate::domain::writes_through;
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::spans::Label;
use crate::{Domain, IntoDomain, Source, Writes};

/// `false`, then `true`, each as likely.
///
/// # Examples
///
/// ```
/// use proptastic::{booleans, for_all};
///
/// for_all((booleans(), booleans()))
///     .id("de_morgan_holds")
///     .check(|(a, b)| assert_eq!(!(a && b), !a || !b));
/// ```
pub fn booleans() -> Booleans {
    Booleans
}

/// Booleans: made by [`booleans`].
#[derive(Debug, Clone, Copy)]
pub struct Booleans;

impl Domain<bool> for Booleans {
    fn draw(&self, source: &mut Source) -> bool {
        source.flag(0.5)
    }
}

/// One of `values`, each as likely, so a value given twice is drawn twice as often; the first the
/// simplest: `elements(["buy", "sell", "hold"])`. Each value is cloned as it's drawn.
///
/// # Panics
///
/// When `values` is empty.
///
/// # Examples
///
/// ```
/// use proptastic::{elements, for_all};
///
/// for_all(elements(["buy", "sell", "hold"]))
///     .id("an_order_side_is_one_of_three")
///     .check(|side| assert!(["buy", "sell", "hold"].contains(&side)));
/// ```
#[track_caller]
pub fn elements<T: Clone>(values: impl IntoIterator<Item = T>) -> Elements<T> {
    let values: Vec<T> = values.into_iter().collect();
    if values.is_empty() {
        panic!("proptastic: elements(…) needs at least one value");
    }
    Elements(values)
}

/// One of the values given: made by [`elements`].
#[derive(Debug, Clone)]
pub struct Elements<T>(Vec<T>);

impl<T: PartialEq> Elements<T> {
    /// These values without `values`, every copy of each, so none is drawn and a shrink never lands
    /// on one: `elements(["buy", "sell", "hold"]).excluding(["hold"])`. Refused if none is left.
    ///
    /// # Panics
    ///
    /// When it leaves no value to draw.
    #[track_caller]
    pub fn excluding(self, values: impl crate::IntoExcluding<T>) -> Self {
        let out = values.into_excluded();
        let rest: Vec<T> = self
            .0
            .into_iter()
            .filter(|value| !out.leaves(value))
            .collect();
        if rest.is_empty() {
            panic!("proptastic: elements(…).excluding(…) leaves no value to draw");
        }
        Self(rest)
    }
}

impl<T: Clone> Domain<T> for Elements<T> {
    fn draw(&self, source: &mut Source) -> T {
        self.0[source.even(self.0.len() as u64 - 1) as usize].clone()
    }

    /// The variants among the values: one where they aren't an enum's.
    fn cases(&self) -> usize {
        self.0
            .iter()
            .map(discriminant)
            .collect::<HashSet<_>>()
            .len()
    }
}

/// A value from one of `domains`, a tuple, each as likely unless [`weighted`]; the first the
/// simplest: `one_of((deposits(), withdrawals()))`, as Rust has no variadics.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, integers, one_of};
///
/// let not_zero = one_of((integers::<i32>().at_most(-1), integers::<i32>().at_least(1)));
/// for_all(not_zero)
///     .id("a_number_not_zero_has_a_sign")
///     .check(|n| assert_ne!(n.signum(), 0));
/// ```
pub fn one_of<T, P: sealed::Parts<T>>(domains: P) -> OneOf<P::Domains> {
    OneOf(domains.into_domains())
}

/// A value from one of several domains: made by [`one_of`].
#[derive(Debug, Clone)]
pub struct OneOf<P>(P);

/// `domain`, weighing `weight` in a [`one_of`]: `one_of((weighted(3, elements([Buy])),
/// elements([Sell])))` draws `Buy` three times in four. A domain without a weight weighs 1. The
/// first part is still the simplest, what a counterexample shrinks to.
///
/// # Panics
///
/// When `weight` is 0.
///
/// # Examples
///
/// ```
/// use proptastic::{elements, for_all, one_of, weighted};
///
/// // Three buys for each sell.
/// let sides = one_of((weighted(3, elements(["buy"])), elements(["sell"])));
/// for_all(sides)
///     .id("an_order_is_a_buy_or_a_sell")
///     .check(|side| assert!(side == "buy" || side == "sell"));
/// ```
#[track_caller]
pub fn weighted<T, D: IntoDomain<T>>(weight: u32, domain: D) -> Weighted<D::Domain> {
    if weight < 1 {
        panic!("proptastic: weighted(…) needs a weight of 1 or more, not {weight}");
    }
    Weighted {
        weight,
        domain: domain.into_domain(),
    }
}

/// A domain with a weight in a [`one_of`]: made by [`weighted`].
#[derive(Debug, Clone)]
pub struct Weighted<D> {
    weight: u32,
    domain: D,
}

impl<T, D: Domain<T>> Domain<T> for Weighted<D> {
    fn draw(&self, source: &mut Source) -> T {
        self.domain.draw(source)
    }

    fn weight(&self) -> u64 {
        u64::from(self.weight)
    }

    fn cases(&self) -> usize {
        self.domain.cases()
    }
}

/// Written as its domain writes its values.
impl<T, D: Writes<T>> Writes<T> for Weighted<D> {
    writes_through!(self => self.domain);
}

/// A value from the part a pick in `[0, total weight)` falls in, by each part's weight.
/// Drawn in a variant's span: the pick and its value.
pub(crate) fn drawn<T>(parts: &[&dyn Domain<T>], source: &mut Source) -> T {
    let variant = source.open(Label::Variant);
    let total: u64 = parts.iter().map(|part| part.weight()).sum();
    let mut pick = source.even(total - 1);
    let mut at = 0;
    while pick >= parts[at].weight() {
        pick -= parts[at].weight();
        at += 1;
    }
    let value = parts[at].draw(source);
    source.close(variant);
    value
}

mod sealed {
    use crate::IntoDomain;

    /// A tuple of what becomes domains of one type, for `one_of`.
    pub trait Parts<T> {
        type Domains;
        fn into_domains(self) -> Self::Domains;
    }

    macro_rules! parts {
        ($(($($domain:ident $index:tt),+)),*) => {$(
            impl<T, $($domain: IntoDomain<T>),+> Parts<T> for ($($domain,)+) {
                type Domains = ($($domain::Domain,)+);

                fn into_domains(self) -> Self::Domains {
                    ($(self.$index.into_domain(),)+)
                }
            }
        )*};
    }

    parts!(
        (DA 0),
        (DA 0, DB 1),
        (DA 0, DB 1, DC 2),
        (DA 0, DB 1, DC 2, DD 3),
        (DA 0, DB 1, DC 2, DD 3, DE 4),
        (DA 0, DB 1, DC 2, DD 3, DE 4, DF 5),
        (DA 0, DB 1, DC 2, DD 3, DE 4, DF 5, DG 6),
        (DA 0, DB 1, DC 2, DD 3, DE 4, DF 5, DG 6, DH 7)
    );
}

macro_rules! one_of {
    ($(($($domain:ident $index:tt),+)),*) => {$(
        impl<T, $($domain: Domain<T>),+> Domain<T> for OneOf<($($domain,)+)> {
            fn draw(&self, source: &mut Source) -> T {
                drawn(&[$(&self.0.$index as &dyn Domain<T>),+], source)
            }

            fn cases(&self) -> usize {
                0 $(+ self.0.$index.cases())+
            }
        }

        /// Written by its type: a value doesn't say which part drew it.
        impl<T: SourceForm, $($domain: Domain<T>),+> Writes<T> for OneOf<($($domain,)+)> {
            writes_by_type!(self, T);
        }
    )*};
}

one_of!(
    (DA 0),
    (DA 0, DB 1),
    (DA 0, DB 1, DC 2),
    (DA 0, DB 1, DC 2, DD 3),
    (DA 0, DB 1, DC 2, DD 3, DE 4),
    (DA 0, DB 1, DC 2, DD 3, DE 4, DF 5),
    (DA 0, DB 1, DC 2, DD 3, DE 4, DF 5, DG 6),
    (DA 0, DB 1, DC 2, DD 3, DE 4, DF 5, DG 6, DH 7)
);

#[cfg(test)]
mod tests;
