//! [`Argument`], what a step's arguments are drawn from in each place (decisions 105 and 106): a
//! domain, the [`Handles`] earlier steps kept, a domain the state gives, [`from_state`], or a
//! tuple of them.
//!
//! What a step's arguments draw is what it shows and pins, an argument's `Drawn`: a domain's value
//! itself, or the handle drawn, `account1`, which the step's value is resolved from when it's
//! taken. Handles and `from_state` draw from what the run has done, so steps that take one are
//! drawn as the run takes them ([`crate::steps`]).

use std::marker::PhantomData;
use std::ops::{Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};
use std::rc::Rc;

use crate::domains::Tuple;
use crate::handles::{Handles, Kept, Pool};
use crate::{Domain, IntoDomain, Source, SourceForm};

/// What one of a step's arguments is drawn from, in `.step(name, arguments, take)` and a step
/// builder's methods: any [`Domain`]; a range, `1..=100`, its number type the step's parameter's,
/// so it needs no suffix; the [`Handles`] earlier steps kept; a domain the state gives,
/// [`from_state`]; or a tuple of them for several arguments,
/// `.step("deposit", (accounts, amounts()), …)`. `S` is the state the steps are taken on, which
/// only `from_state` sees; `M` says which of these it is, as the compiler works out, so a domain
/// and the handles can each be one.
pub trait Argument<S, M> {
    /// The value the step takes, which an async step's future holds.
    type Value: 'static;

    /// What a draw holds, which a failure shows and pins: a domain's value, or a handle.
    #[doc(hidden)]
    type Drawn: SourceForm + 'static;

    /// One draw from `source`, with what the run has done when the steps draw as it goes.
    #[doc(hidden)]
    fn drawn(&self, source: &mut Source, drawing: Option<&Drawing<'_, S>>) -> Self::Drawn;

    /// The value the step takes for `drawn`, from `pool`: none when a handle isn't live.
    #[doc(hidden)]
    fn resolved(drawn: Self::Drawn, pool: &Pool) -> Option<Self::Value>;

    /// Whether it draws from what the run has done, so the steps are drawn as the run takes them.
    #[doc(hidden)]
    fn as_it_goes(&self) -> bool {
        false
    }
}

/// What a step drawn as the run takes it draws from: the state as the run reached the step, and
/// the handles the run kept.
#[doc(hidden)]
pub struct Drawing<'a, S> {
    pub(crate) state: &'a S,
    pub(crate) pool: &'a Pool,
}

/// Which [`Argument`] a domain of `T` is.
#[doc(hidden)]
pub struct OfDomain<T>(PhantomData<fn() -> T>);

/// Which [`Argument`] a range of `T` is.
#[doc(hidden)]
pub struct OfRange<T>(PhantomData<fn() -> T>);

/// Which [`Argument`] handles are.
#[doc(hidden)]
pub enum OfHandles {}

/// Which [`Argument`] a domain the state gives is.
#[doc(hidden)]
pub enum OfState {}

impl<S, T: SourceForm + 'static, D: Domain<T>> Argument<S, OfDomain<T>> for D {
    type Value = T;
    type Drawn = T;

    fn drawn(&self, source: &mut Source, _drawing: Option<&Drawing<'_, S>>) -> T {
        self.draw(source)
    }

    fn resolved(drawn: T, _pool: &Pool) -> Option<T> {
        Some(drawn)
    }
}

/// One of the live handles, by a choice among them, the first kept the simplest; with none live,
/// a handle that names none, so the step is skipped.
impl<S, T: Clone + 'static> Argument<S, OfHandles> for Handles<T> {
    type Value = T;
    type Drawn = Kept;

    fn drawn(&self, source: &mut Source, drawing: Option<&Drawing<'_, S>>) -> Kept {
        let live = drawing.map_or_else(Vec::new, |drawing| drawing.pool.live(self.name()));
        let pick = source.choice(live.len().saturating_sub(1) as u64);
        let number = live.get(pick as usize).copied().unwrap_or_default();
        crate::handle(self.name(), number)
    }

    fn resolved(drawn: Kept, pool: &Pool) -> Option<T> {
        pool.value(&drawn)
    }

    fn as_it_goes(&self) -> bool {
        true
    }
}

/// A step's argument drawn from the domain `domain` gives for the state, as the run reaches the
/// step: `from_state(|purse: &Purse| integers::<i64>().at_least(1).at_most(purse.cents))`, so
/// every value drawn is one the step can take. A step whose precondition doesn't hold draws none,
/// so the domain can rely on it. The domain sees the state, not the step's other arguments: a
/// value that depends on another is one argument, drawn with `flat_map`.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, from_state, integers, steps};
///
/// let purse = steps(|| 0_i64)
///     .step("pay", integers::<i64>().at_least(1).at_most(100), |purse: &mut i64, cents| {
///         *purse += cents;
///     })
///     .step(
///         "spend",
///         from_state(|purse: &i64| integers::<i64>().at_least(1).at_most(*purse)),
///         |purse: &mut i64, cents| *purse -= cents,
///     )
///     .when(|purse| *purse > 0)
///     .invariant("never in debt", |purse| *purse >= 0);
/// for_all(purse).id("a_purse_spends_what_it_has").check();
/// ```
pub fn from_state<S, T, D>(domain: impl Fn(&S) -> D + 'static) -> FromState<S, T>
where
    D: IntoDomain<T>,
    D::Domain: 'static,
{
    FromState {
        domain: Rc::new(move |state: &S| Box::new(domain(state).into_domain())),
    }
}

/// A step's argument drawn from a domain the state gives, made by [`from_state`].
pub struct FromState<S, T> {
    domain: Rc<StateDomain<S, T>>,
}

/// The domain a state gives.
type StateDomain<S, T> = dyn Fn(&S) -> Box<dyn Domain<T>>;

impl<S, T> Clone for FromState<S, T> {
    fn clone(&self) -> Self {
        Self {
            domain: Rc::clone(&self.domain),
        }
    }
}

impl<S, T: SourceForm + 'static> Argument<S, OfState> for FromState<S, T> {
    type Value = T;
    type Drawn = T;

    fn drawn(&self, source: &mut Source, drawing: Option<&Drawing<'_, S>>) -> T {
        let Some(drawing) = drawing else {
            panic!("proptastic: from_state(…) draws as the run reaches its step, on its state");
        };
        (self.domain)(drawing.state).draw(source)
    }

    fn resolved(drawn: T, _pool: &Pool) -> Option<T> {
        Some(drawn)
    }

    fn as_it_goes(&self) -> bool {
        true
    }
}

/// An argument as a domain of what it draws, with what it draws from: what a tuple of arguments
/// draws each part with, so it draws as a tuple of domains does.
pub(crate) struct Part<'a, 'd, S, M, X> {
    argument: &'a X,
    drawing: Option<&'a Drawing<'d, S>>,
    which: PhantomData<fn() -> M>,
}

impl<'a, 'd, S, M, X: Argument<S, M>> Part<'a, 'd, S, M, X> {
    /// `argument`, drawn with `drawing`.
    pub(crate) fn new(argument: &'a X, drawing: Option<&'a Drawing<'d, S>>) -> Self {
        Self {
            argument,
            drawing,
            which: PhantomData,
        }
    }
}

impl<S, M, X: Argument<S, M>> Domain<X::Drawn> for Part<'_, '_, S, M, X> {
    fn draw(&self, source: &mut Source) -> X::Drawn {
        self.argument.drawn(source, self.drawing)
    }
}

/// Each range of a number type draws as the domain it becomes. One impl for each form, over every
/// number type a range becomes a domain of, so the step's parameter says the type: `deposit(1..=100)`
/// draws `i64`s for `fn deposit(&mut self, cents: i64)`, where an impl for each type would leave
/// the literal `i32`.
macro_rules! ranges {
    ($($range:ident),*) => {$(
        impl<S, T> Argument<S, OfRange<T>> for $range<T>
        where
            T: SourceForm + Clone + 'static,
            $range<T>: IntoDomain<T> + Clone,
        {
            type Value = T;
            type Drawn = T;

            #[track_caller]
            fn drawn(&self, source: &mut Source, _drawing: Option<&Drawing<'_, S>>) -> T {
                source.draw(self.clone())
            }

            fn resolved(drawn: T, _pool: &Pool) -> Option<T> {
                Some(drawn)
            }
        }
    )*};
}

ranges!(RangeInclusive, Range, RangeFrom, RangeTo, RangeToInclusive);

/// Several arguments, each drawn in its place as a tuple of domains draws its parts.
macro_rules! tuples {
    ($(($($argument:ident $which:ident $index:tt),+)),*) => {$(
        impl<S, $($which, $argument: Argument<S, $which>),+> Argument<S, ($($which,)+)>
            for ($($argument,)+)
        {
            type Value = ($($argument::Value,)+);
            type Drawn = ($($argument::Drawn,)+);

            fn drawn(&self, source: &mut Source, drawing: Option<&Drawing<'_, S>>) -> Self::Drawn {
                Tuple(($(Part::new(&self.$index, drawing),)+)).draw(source)
            }

            fn resolved(drawn: Self::Drawn, pool: &Pool) -> Option<Self::Value> {
                Some(($($argument::resolved(drawn.$index, pool)?,)+))
            }

            fn as_it_goes(&self) -> bool {
                false $(|| self.$index.as_it_goes())+
            }
        }
    )*};
}

tuples!(
    (XA MA 0),
    (XA MA 0, XB MB 1),
    (XA MA 0, XB MB 1, XC MC 2),
    (XA MA 0, XB MB 1, XC MC 2, XD MD 3),
    (XA MA 0, XB MB 1, XC MC 2, XD MD 3, XE ME 4),
    (XA MA 0, XB MB 1, XC MC 2, XD MD 3, XE ME 4, XF MF 5)
);

#[cfg(test)]
mod tests;
