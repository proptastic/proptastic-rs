//! Domains made from others: `.map`, `.filter`, `.flat_map`, `.edges` and `.written_as`, several
//! draws as a tuple, and your own, named, `domain(|source| …)`, or combined, `domain_of((a, b), |(x, y)| …)`.

use std::fmt::Debug;
use std::marker::PhantomData;

use crate::attempt::reject;
use crate::domain::writes_through;
use crate::explain::Apart;
use crate::form::Form;
use crate::source_form::by_domain::writes_by_type;
use crate::source_form::{SourceForm, written};
use crate::spans::Label;
use crate::{Domain, IntoDomain, Source, Writes};

/// How many values a filter draws before it discards the try.
const FILTER_ATTEMPTS: usize = 100;

/// How often `.edges(…)` draws one of its values: one try in this many.
const EDGES_ONE_IN: u64 = 8;

/// The part `.edges(…)` picks to draw one of its values, the last of its eight.
const LAST: u64 = EDGES_ONE_IN - 1;

/// A domain's values passed through a function: made by [`Domain::map`] and [`domain_of`].
pub struct Map<D, F, T> {
    domain: D,
    f: F,
    from: PhantomData<fn(T)>,
}

// By hand, as a derive would ask the values drawn to be `Clone` too.
impl<D: Clone, F: Clone, T> Clone for Map<D, F, T> {
    fn clone(&self) -> Self {
        Self::new(self.domain.clone(), self.f.clone())
    }
}

impl<D, F, T> Map<D, F, T> {
    pub(crate) fn new(domain: D, f: F) -> Self {
        Self {
            domain,
            f,
            from: PhantomData,
        }
    }
}

impl<T, U, D: Domain<T>, F: Fn(T) -> U> Domain<U> for Map<D, F, T> {
    fn draw(&self, source: &mut Source) -> U {
        (self.f)(self.domain.draw(source))
    }
}

/// A value `map` makes is written by its type, as `map` can't know how to write a value it makes
/// anew: `.map(f).written_as(…)` says how when its type can't.
impl<T, U: SourceForm, D: Domain<T>, F: Fn(T) -> U> Writes<U> for Map<D, F, T> {
    writes_by_type!(self, U);
}

/// A domain's values that pass a test: made by [`Domain::filter`].
#[derive(Clone)]
pub struct Filter<D, P> {
    domain: D,
    keep: P,
}

impl<D, P> Filter<D, P> {
    pub(crate) fn new(domain: D, keep: P) -> Self {
        Self { domain, keep }
    }
}

impl<T, D: Domain<T>, P: Fn(&T) -> bool> Domain<T> for Filter<D, P> {
    /// In a filter's span, each value drawn in an attempt's.
    fn draw(&self, source: &mut Source) -> T {
        filtered(source, &self.domain, &self.keep, "a filter")
    }

    fn cases(&self) -> usize {
        self.domain.cases()
    }
}

/// A filter's values, written as its domain writes them.
impl<T, D: Writes<T>, P: Fn(&T) -> bool> Writes<T> for Filter<D, P> {
    writes_through!(self => self.domain);
}

/// A value of `domain` that `keep` keeps, in a filter's span, each drawn in an attempt's; the try
/// rejected after [`FILTER_ATTEMPTS`] that don't, `by` saying what rejected it.
pub(crate) fn filtered<T>(
    source: &mut Source,
    domain: &impl Domain<T>,
    keep: &impl Fn(&T) -> bool,
    by: &'static str,
) -> T {
    let filter = source.open(Label::Filter);
    for _ in 0..FILTER_ATTEMPTS {
        let value = source.draw_in(Label::Attempt, domain);
        if kept(keep, &value) {
            source.close(filter);
            return value;
        }
    }
    reject(by)
}

/// Whether `keep` keeps `value`, counted for the health checks.
fn kept<T>(keep: &impl Fn(&T) -> bool, value: &T) -> bool {
    let kept = keep(value);
    crate::health::filtered(kept);
    kept
}

/// A value from the domain another value picks: made by [`Domain::flat_map`].
pub struct FlatMap<D, F, T> {
    domain: D,
    f: F,
    from: PhantomData<fn(T)>,
}

// By hand, as a derive would ask the values drawn to be `Clone` too.
impl<D: Clone, F: Clone, T> Clone for FlatMap<D, F, T> {
    fn clone(&self) -> Self {
        Self::new(self.domain.clone(), self.f.clone())
    }
}

impl<D, F, T> FlatMap<D, F, T> {
    pub(crate) fn new(domain: D, f: F) -> Self {
        Self {
            domain,
            f,
            from: PhantomData,
        }
    }
}

impl<T, U, E: IntoDomain<U>, D: Domain<T>, F: Fn(T) -> E> Domain<U> for FlatMap<D, F, T> {
    fn draw(&self, source: &mut Source) -> U {
        let first = self.domain.draw(source);
        source.draw((self.f)(first))
    }
}

/// A value `flat_map` draws is written by its type: the domain that drew it is gone by then.
impl<T, U: SourceForm, E: IntoDomain<U>, D: Domain<T>, F: Fn(T) -> E> Writes<U>
    for FlatMap<D, F, T>
{
    writes_by_type!(self, U);
}

/// A domain with edge values of your own: made by [`Domain::edges`]. It draws as
/// `one_of((weighted(7, domain), elements(values)))` draws, a part, then its value.
#[derive(Clone)]
pub struct Edges<D, T> {
    domain: D,
    values: Vec<T>,
}

impl<D, T> Edges<D, T> {
    #[track_caller]
    pub(crate) fn new(domain: D, values: Vec<T>) -> Self {
        if values.is_empty() {
            panic!("proptastic: .edges(…) needs at least one value");
        }
        Self { domain, values }
    }
}

impl<T: Clone + PartialEq, D: Domain<T>> Domain<T> for Edges<D, T> {
    /// A part, then its value. An edge says the choices the domain draws it from plainly, and a
    /// plain value that is an edge says its edge's, so a counterexample shrinks to the smallest
    /// value that fails, among the edges first.
    fn draw(&self, source: &mut Source) -> T {
        let mark = source.mark();
        if source.even(LAST) < LAST {
            let value = self.domain.draw(source);
            let edge = self.values.iter().position(|edge| *edge == value);
            source.as_edge(mark, self, &value, edge.map(|at| vec![LAST, at as u64]));
            return value;
        }
        let value = self.values[source.even(self.values.len() as u64 - 1) as usize].clone();
        source.plainly(mark, self, &value, self.plain_choices(&value));
        value
    }

    /// The domain's part, then its choices for `value`.
    fn plain_choices(&self, value: &T) -> Option<Vec<u64>> {
        let plain = self.domain.plain_choices(value)?;
        Some([0].into_iter().chain(plain).collect())
    }

    fn cases(&self) -> usize {
        self.domain.cases()
    }

    /// The domain's label: its edges are its values.
    fn labels(&self) -> Vec<Option<String>> {
        self.domain.labels()
    }
}

/// An edge is a value of the domain's, written as the domain writes it.
impl<T: Clone + PartialEq, D: Writes<T>> Writes<T> for Edges<D, T> {
    writes_through!(self => self.domain);
}

/// A domain whose values a pin line writes as `form` says: made by [`Domain::written_as`]. It draws
/// as its domain does, from the same choices, so it shrinks as its domain does and changes no seed,
/// corpus entry or fingerprint.
#[derive(Clone)]
pub struct WrittenAs<D, F> {
    domain: D,
    form: F,
}

impl<D, F> WrittenAs<D, F> {
    pub(crate) fn new(domain: D, form: F) -> Self {
        Self { domain, form }
    }
}

impl<T: Debug, D: Domain<T>, F: Fn(&T) -> String> Domain<T> for WrittenAs<D, F> {
    /// The domain's value, noted with its form when a pin line is being written.
    fn draw(&self, source: &mut Source) -> T {
        let value = self.domain.draw(source);
        written::note(&value, &self.form);
        value
    }

    fn weight(&self) -> u64 {
        self.domain.weight()
    }

    fn cases(&self) -> usize {
        self.domain.cases()
    }

    fn plain_choices(&self, value: &T) -> Option<Vec<u64>> {
        self.domain.plain_choices(value)
    }

    fn several(&self) -> bool {
        self.domain.several()
    }

    fn draws(&self) -> usize {
        self.domain.draws()
    }

    /// The domain's value, unnoted: drawn apart only to explain a failure, never for its pin.
    fn draw_apart(&self, apart: &mut Apart) -> T {
        self.domain.draw_apart(apart)
    }

    fn labels(&self) -> Vec<Option<String>> {
        self.domain.labels()
    }
}

/// Its values shown by their `Debug` and written as `form` says, whatever their type: what lets a
/// property over another crate's type compile.
impl<T: Debug, D: Domain<T>, F: Fn(&T) -> String> Writes<T> for WrittenAs<D, F> {
    fn shown(&self, value: &T) -> Form {
        Form::text(crate::source_form::said(value))
    }

    /// As `form` writes it; none when it panics.
    fn source(&self, value: &T) -> Option<Form> {
        written::formed(value, &self.form)
    }
}

/// Several draws, in order: what a tuple of domains becomes, `for_all((a, b))`.
#[derive(Clone)]
pub struct Tuple<P>(pub(crate) P);

/// Your own domain, named: each value drawn from the [`Source`] the closure is handed, in the order
/// written. Rust's docs lead with this form.
///
/// # Examples
///
/// ```
/// use proptastic::{booleans, domain, elements};
///
/// struct Trade {
///     symbol: String,
///     quantity: u64,
///     buy: bool,
/// }
///
/// let trades = domain(|source| Trade {
///     symbol: source.draw(elements(["AAPL", "MSFT"])).to_string(),
///     quantity: source.draw(1..=1_000_000),
///     buy: source.draw(booleans()),
/// });
/// # let _ = trades;
/// ```
pub fn domain<T, F: Fn(&mut Source) -> T>(body: F) -> Named<F> {
    Named(body)
}

/// Your own domain, named: made by [`domain`].
#[derive(Clone)]
pub struct Named<F>(F);

impl<T, F: Fn(&mut Source) -> T> Domain<T> for Named<F> {
    fn draw(&self, source: &mut Source) -> T {
        (self.0)(source)
    }
}

/// Your own domain, combined: a value made from one drawn from each of `domains`, in order, by
/// `make`. Rust has no overloads, so this form has a name of its own.
///
/// # Examples
///
/// ```
/// use proptastic::{booleans, domain_of, elements};
///
/// struct Trade {
///     symbol: &'static str,
///     quantity: u64,
///     buy: bool,
/// }
///
/// let trades = domain_of(
///     (elements(["AAPL", "MSFT"]), 1..=1_000_000, booleans()),
///     |(symbol, quantity, buy)| Trade { symbol, quantity, buy },
/// );
/// # let _ = trades;
/// ```
pub fn domain_of<T, U, I: IntoDomain<T>, F: Fn(T) -> U>(
    domains: I,
    make: F,
) -> Map<I::Domain, F, T> {
    Map::new(domains.into_domain(), make)
}

#[cfg(test)]
mod tests;
