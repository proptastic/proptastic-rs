//! Stateful tests (decision 32): [`steps`] over a state, each [`Steps::step`] named, with a domain
//! for its arguments and what it does with them, [`Steps::when`] its precondition and
//! [`Steps::invariant`] what holds after every step; or [`steps_of`], an enum's values taken by one
//! function. `for_all(steps).check()` runs them: each try starts a new state and takes the steps it
//! draws, one after another.
//!
//! A try draws its run ahead of taking it: for each step a flag saying one more, the step's pick,
//! then its arguments, at most 50 steps, so each step is a span of the choices and shrinking
//! deletes steps and simplifies arguments as it would anything else. A step whose precondition
//! doesn't hold, or that rejects its arguments with `assume`, is skipped, its choices still read,
//! so the steps after it keep theirs. The first invariant to break, or step to fail, ends the run.
//!
//! Each step is as likely as another, wherever it's declared, but a quarter of the runs leave some
//! out, each kept or not as a coin falls: a run of deposits alone fills what an even mix seldom
//! does. No bug takes more than a third more runs than with every step in every run (decision 222).
//!
//! A failure leads with the broken invariant, `invariant "money is conserved" broke after step 3:
//! withdraw("alice", 1)`, or with the step's own failure and the line naming it under it, `step 3
//! failed: withdraw("alice", 1)`: `threw` when the step returned an `Err`, named by its `Debug`, as
//! a panic can't be told from a failed assertion (the `threw` binding). Then the steps taken,
//! numbered, the state after the last when the steps opt in with `.show()` (the `stateText`
//! binding), and the pin that replays them, `.example([proptastic::step("deposit",
//! ("alice".to_string(), 1_i64)), …])`: each step's arguments typed exactly, since the tuple erases
//! the types replay needs (the `literals` binding).
//!
//! A step's arguments can draw from what the run has done (decisions 105 and 106): the
//! [`Handles`](crate::Handles) earlier steps kept, `let account1 = open()` then `deposit(account1,
//! 1)`, pinned `proptastic::handle("account", 1)`; or a domain the state gives, `from_state(…)`.
//! Then the steps are drawn in the try's own play, from the same flag, pick and arguments, each on
//! the state and the handles the steps before it left, then taken on that state (decision 167): a
//! try makes one state with `start` and takes each step once, so a service, a server or a store
//! that outlives `start` sees each step once. A step whose precondition doesn't hold draws no
//! arguments, and one whose handle isn't live is skipped, so shrinking that deletes the step that
//! kept a handle makes the steps that drew it draw another, or skips them. Each try, and each
//! candidate shrinking tries, still begins with `start`, so what a step changes belongs in the
//! state `start` makes. Steps that draw neither are drawn ahead as before, so a seed draws them as
//! it did.
//!
//! A step that awaits is [`Steps::step_async`], or an `async fn` of a step builder's trait (R37):
//! each awaited before the next, on the runtime that awaits `for_all(steps).check_async()`, and
//! the steps are [`Awaits`], which `.check()` refuses to compile. Its future borrows the state and
//! needn't be `Send`. The try's scopes, the handles' pool among them, are entered for each poll
//! of the step (decision 138). Steps drawn as the run goes are drawn as the try plays them, each
//! async step awaited before the next is drawn. Where a run is drawn outside a try, as a corpus
//! entry read again, it's drawn on a state of its own, where a step that waits ends the run. A
//! try waiting on a step longer than a try may fails as stuck (R39).

mod play;
mod trace;

use std::any::{Any, type_name};
use std::fmt::Debug;
use std::future::ready;
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::Rc;
use std::task::Poll;

use crate::attempt::{Outcome, caught};
use crate::checker::polled_once;
pub use play::Run;
use play::{Drawn, Taking, take, take_on};
#[cfg(test)]
pub(crate) use trace::Ending;
use trace::{Again, Told};
pub(crate) use trace::{Later, Said, Taken, Trace};

use crate::argument::{Argument, Drawing, Part};
use crate::attempt::CheckResult;
use crate::form::Form;
use crate::handles::{Pool, referencing};
use crate::report::{Shown, Shows};
use crate::source_form::quoted;
use crate::spans::Label;
use crate::threads::Interleaving;
use crate::visiting::{Ends, Places};
use crate::{Domain, IntoDomain, Source, SourceForm};

/// The most steps a try takes.
pub(crate) const LONGEST: usize = 50;

/// How likely another step is, each time: a run is 8 steps long on average.
const ANOTHER: f64 = 7.0 / 8.0;

/// Steps to take on a state, each try on a new one from `start`: `steps(Accounts::new)`, then
/// `.step`, `.when` and `.invariant`, and `for_all(…).check()` to run them.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, integers, steps};
///
/// #[derive(Debug, Default)]
/// struct Purse {
///     cents: i64,
/// }
///
/// let purse = steps(Purse::default)
///     .step("pay", integers::<i64>().at_least(1).at_most(100), |purse, cents| {
///         purse.cents += cents;
///     })
///     .step("spend", integers::<i64>().at_least(1).at_most(100), |purse, cents| {
///         purse.cents -= cents;
///     })
///     .when(|purse| purse.cents >= 100)
///     .invariant("never in debt", |purse| purse.cents >= 0)
///     .show();
/// for_all(purse).id("a_purse_is_never_in_debt").check();
/// ```
pub fn steps<S: 'static>(start: impl Fn() -> S + 'static) -> Steps<S> {
    Steps {
        start: Rc::new(start),
        kinds: Vec::new(),
        invariants: Vec::new(),
        records: false,
        state: None,
        watch: None,
        ends: None,
        pins: Pins::default(),
        taken: PhantomData,
    }
}

/// Steps as an enum's values: each step one value drawn from `domain`, taken by `take`. A failure
/// prints each step as its value and pins them as themselves, `.example([Op::Pay(1_i64), …])`. A
/// step's precondition is its own: skip it with `assume(…)` in `take`.
///
/// # Examples
///
/// ```
/// use proptastic::{Domain, SourceForm, assume, for_all, integers, one_of, steps_of};
///
/// #[derive(Debug, SourceForm)]
/// enum Op {
///     Pay(u8),
///     Spend(u8),
/// }
///
/// let cents = || integers::<u8>().at_most(9);
/// let purse = steps_of(
///     || 0_i64,
///     one_of((cents().map(Op::Pay), cents().map(Op::Spend))),
///     |purse, op| match op {
///         Op::Pay(cents) => *purse += i64::from(cents),
///         Op::Spend(cents) => {
///             assume(*purse >= i64::from(cents));
///             *purse -= i64::from(cents);
///         }
///     },
/// )
/// .invariant("never in debt", |purse| *purse >= 0);
/// for_all(purse).id("an_enum_s_steps").check();
/// ```
pub fn steps_of<S: 'static, T: SourceForm + 'static, R: CheckResult>(
    start: impl Fn() -> S + 'static,
    domain: impl IntoDomain<T, Domain: 'static>,
    take: impl Fn(&mut S, T) -> R + 'static,
) -> Steps<S> {
    let domain = domain.into_domain();
    let cases = domain.cases();
    let mut steps = steps(start);
    steps.records = true;
    let said = |value: &T| Said {
        shown: value.shown(),
        source: value.pinned(),
        by_name: false,
        uses: None,
        plain: None,
    };
    let mut step = Kind::new("step", domain, said, returning(take), 0);
    step.cases = cases;
    let draw = Rc::clone(&step.draw);
    step.draw = Rc::new(move |source, drawing| {
        source.step_is_next(cases);
        draw(source, drawing)
    });
    steps.kinds.push(step);
    steps
}

/// One step for `.example([…])` on a stateful test, by its name and its arguments, typed exactly
/// as the step takes them, a tuple for several: `step("deposit", ("alice".to_string(), 1_i64))`,
/// as a failure's `pin it:` line writes it.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, integers, step, steps};
///
/// let purse = steps(|| 0_i64)
///     .step("pay", integers::<i64>().at_least(1).at_most(100), |cents: &mut i64, paid| {
///         *cents += paid;
///     })
///     .step("spend", integers::<i64>().at_least(1).at_most(100), |cents: &mut i64, spent| {
///         *cents -= spent;
///     })
///     .when(|cents| *cents >= 100)
///     .invariant("never in debt", |cents| *cents >= 0);
/// for_all(purse)
///     .id("paying_then_spending_it_all_leaves_nothing")
///     .example([step("pay", 100_i64), step("spend", 100_i64)])
///     .check();
/// ```
pub fn step<A: Any>(name: &str, arguments: A) -> Step {
    Step {
        name: name.to_string(),
        arguments: Box::new(arguments),
        gives: type_name::<A>(),
    }
}

/// One step pinned by its name, made by [`step`].
pub struct Step {
    pub(crate) name: String,
    pub(crate) arguments: Box<dyn Any>,
    pub(crate) gives: &'static str,
}

/// A stateful test's steps, its preconditions and its invariants, made by [`steps`] or
/// [`steps_of`], run by `for_all(steps).check()`; or, once one is async, `Steps<S, Awaits>`, run by
/// `for_all(steps).check_async().await` ([`Awaits`]).
pub struct Steps<S, W = Returns> {
    start: Rc<dyn Fn() -> S>,
    kinds: Vec<Kind<S>>,
    invariants: Vec<Invariant<S>>,
    /// Whether the steps are an enum's values, each shown and pinned as itself.
    records: bool,
    /// The state's text, when the steps opt in with `.show()`.
    state: Option<Text<S>>,
    /// What checks every step taken, as a spec the steps follow does.
    watch: Option<Rc<dyn Watch<S>>>,
    /// What a run's last state is told to, for `.in_every_state(…)`.
    ends: Option<Rc<dyn Ends<S>>>,
    /// How a step builder's steps, and the handles it names, pin.
    pins: Pins,
    /// How the steps are taken: [`Returns`] or [`Awaits`].
    taken: PhantomData<fn() -> W>,
}

/// How [`Steps`] are taken while every step returns, as `.check()` takes them: `Steps<S>`, which is
/// `Steps<S, Returns>`.
pub enum Returns {}

/// How [`Steps`] are taken once one is async, `.step_async(…)` or an `async fn` of a step builder's
/// trait: each awaited, so the run is checked by `.check_async().await`, and `.check()` refuses it.
/// A function that makes them returns `Steps<S, Awaits>`.
pub enum Awaits {}

/// Steps whose every step returns, so `.check()` can take them: none is async.
#[diagnostic::on_unimplemented(
    message = "these steps have an async step, so `.check()` can't take them",
    label = "a run with an async step is checked with `.check_async().await`",
    note = "write `for_all(steps).check_async().await` in an async test, such as `#[tokio::test]`"
)]
#[doc(hidden)]
pub trait EveryStepReturns {}

impl EveryStepReturns for Returns {}

/// A check of every step taken, as a spec the steps follow makes (decision 34): told when a run
/// starts, and of each step it takes.
pub(crate) trait Watch<S> {
    /// Whether a run may start from `state`, or what it fails with.
    fn start(&self, state: &S) -> Result<(), Left>;

    /// Whether the last of `taken`, which reached `state`, is a step allowed, or what the run
    /// fails with.
    fn step(&self, state: &S, taken: &[Said]) -> Result<(), Left>;

    /// The run ended, every step taken: what it fails with, if a step it took fails once it's
    /// judged, as TLC judges a spec's steps where it has no graph (decision 110).
    fn end(&self) -> Result<(), Left> {
        Ok(())
    }
}

/// What a run that left the spec it follows fails with: its message, what keys the bug, what it
/// says once it's shown, and the steps it failed at, when that was before the last.
#[derive(Debug)]
pub(crate) struct Left {
    pub message: String,
    pub key: String,
    pub more: Later,
    pub through: Option<Through>,
}

/// A run up to a step it took before the last: the steps to it, and the state's text after it,
/// when the steps have one.
#[derive(Debug, Clone)]
pub(crate) struct Through {
    pub taken: Vec<Said>,
    pub state: Option<String>,
}

/// How a step builder's steps pin (decision 105): as calls of the functions in `module`, which a
/// test brings in with `use`, and the handles it names, `handles`, as its references,
/// `account(1)`. Steps no step builder made have none.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Pins {
    pub module: &'static str,
    pub handles: &'static [&'static str],
}

/// The state's text.
pub(crate) type Text<S> = Rc<dyn Fn(&S) -> String>;

/// What a precondition or an invariant says of the state: whether it holds.
type Holds<S> = Rc<dyn Fn(&S) -> bool>;

/// How a step draws its arguments, as one step drawn, with what the run has done when the steps
/// draw as it goes.
type Draw<S> = Rc<dyn Fn(&mut Source, Option<&Drawing<'_, S>>) -> Drawn<S>>;

/// How a pin gives a step its arguments: the step drawn, or none when they aren't of its type.
type Pinned<S> = Rc<dyn Fn(Box<dyn Any>) -> Option<Drawn<S>>>;

/// How a step takes its arguments once they're its values, as a future borrowing the state: there
/// and then for a step that returns, its future ready; as the future is polled for an async one.
type Act<S, V> = Rc<dyn for<'a> Fn(&'a mut S, V) -> Taking<'a>>;

impl<S, W> Clone for Steps<S, W> {
    fn clone(&self) -> Self {
        Self {
            start: Rc::clone(&self.start),
            kinds: self.kinds.clone(),
            invariants: self.invariants.clone(),
            records: self.records,
            state: self.state.clone(),
            watch: self.watch.clone(),
            ends: self.ends.clone(),
            pins: self.pins,
            taken: PhantomData,
        }
    }
}

/// A step as `.step` gave it: its name, how it draws its arguments and how a pin gives them, what
/// it takes them as, its precondition, and whether it draws from what the run has done.
struct Kind<S> {
    name: String,
    draw: Draw<S>,
    pinned: Pinned<S>,
    takes: &'static str,
    when: Option<Holds<S>>,
    as_it_goes: bool,
    /// How many steps it counts as for the tries: 1, or the cases steps given as values pick
    /// between.
    cases: usize,
}

impl<S> Clone for Kind<S> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            draw: Rc::clone(&self.draw),
            pinned: Rc::clone(&self.pinned),
            takes: self.takes,
            when: self.when.clone(),
            as_it_goes: self.as_it_goes,
            cases: self.cases,
        }
    }
}

/// A named invariant, and where it was given.
struct Invariant<S> {
    name: String,
    holds: Holds<S>,
    at: &'static Location<'static>,
}

impl<S> Clone for Invariant<S> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            holds: Rc::clone(&self.holds),
            at: self.at,
        }
    }
}

/// `take`, a step that returns, as an [`Act`]: taken when it's called, its future ready.
fn returning<S: 'static, V, R: CheckResult>(take: impl Fn(&mut S, V) -> R + 'static) -> Act<S, V> {
    acting(move |state, arguments| Box::pin(ready(Some(take(state, arguments).failure()))))
}

/// `take`, an async step, as an [`Act`]: taken as its future is polled.
fn awaiting<S: 'static, V: 'static, R: CheckResult>(
    take: impl AsyncFn(&mut S, V) -> R + 'static,
) -> Act<S, V> {
    let take = Rc::new(take);
    acting(move |state, arguments| {
        let take = Rc::clone(&take);
        Box::pin(async move { Some(take(state, arguments).await.failure()) })
    })
}

/// `act`, as an [`Act`]: a closure whose future borrows the state it's given.
fn acting<S, V>(act: impl for<'a> Fn(&'a mut S, V) -> Taking<'a> + 'static) -> Act<S, V> {
    Rc::new(act)
}

/// What a step drawn from `arguments` says, as `said` says it, by drawing them again from the
/// choices they were drawn from: the same choices draw the same arguments.
/// A draw that's rejected this time, as only one that isn't a function of its choices is, names the
/// step alone.
fn drawn_again<S: 'static, M, X: Argument<S, M> + 'static>(
    name: &str,
    arguments: Rc<X>,
    said: Rc<impl Fn(&X::Drawn) -> Said + 'static>,
) -> Again {
    let name = name.to_string();
    Rc::new(move |choices| {
        let part = Part::new(&*arguments, None);
        let mut source = Source::replaying(choices, Vec::new());
        caught(|| said(&source.draw_in(Label::Argument, &part)))
            .unwrap_or_else(|_| unsaid(&format!("{name}(…)")))
    })
}

/// A step shown as `shown`, with nothing to pin.
fn unsaid(shown: &str) -> Said {
    Said {
        shown: Form::text(shown),
        source: None,
        by_name: false,
        uses: None,
        plain: None,
    }
}

impl<S: 'static> Kind<S> {
    /// The step at `index` that draws its arguments from `arguments`, shows them as `said` says,
    /// and takes them as `act` does, each handle among them its value.
    fn new<M, X: Argument<S, M> + 'static>(
        name: &str,
        arguments: X,
        said: impl Fn(&X::Drawn) -> Said + 'static,
        act: Act<S, X::Value>,
        index: usize,
    ) -> Self {
        let drawn = Rc::new(move |drawn: X::Drawn, told: Told| {
            let act = Rc::clone(&act);
            Drawn {
                kind: index,
                told,
                take: take(move |state, pool| match X::resolved(drawn, pool) {
                    Some(arguments) => act(state, arguments),
                    None => Box::pin(ready(None)),
                }),
            }
        });
        let pinned = Rc::clone(&drawn);
        let as_it_goes = arguments.as_it_goes();
        let (arguments, said) = (Rc::new(arguments), Rc::new(said));
        let pinned_said = Rc::clone(&said);
        let again = drawn_again(name, Rc::clone(&arguments), Rc::clone(&said));
        Self {
            name: name.to_string(),
            draw: Rc::new(
                move |source: &mut Source, drawing: Option<&Drawing<'_, S>>| {
                    let part = Part::new(&*arguments, drawing);
                    let from = source.mark();
                    let arguments = source.draw_in(Label::Argument, &part);
                    // Drawn from what the run has done, they can't be drawn again without it.
                    let told = if drawing.is_none() && source.draws_again() {
                        Told::Drawn {
                            choices: source.drawn_since(from),
                            again: Rc::clone(&again),
                        }
                    } else {
                        Told::Said(Box::new(said(&arguments)))
                    };
                    drawn(arguments, told)
                },
            ),
            pinned: Rc::new(move |given: Box<dyn Any>| {
                let given = *given.downcast::<X::Drawn>().ok()?;
                let told = Told::Said(Box::new(pinned_said(&given)));
                Some(pinned(given, told))
            }),
            takes: type_name::<X::Drawn>(),
            when: None,
            as_it_goes,
            cases: 1,
        }
    }

    /// Whether the step's precondition holds of `state`, as it does with none.
    fn allows(&self, state: &S) -> bool {
        self.when.as_ref().is_none_or(|when| when(state))
    }
}

impl<S: 'static, W> Steps<S, W> {
    /// A step named `name`, its arguments drawn from `arguments`, each an [`Argument`]: a domain,
    /// handles, `from_state(…)`, or a tuple of them; and taken by `take`: `.step("deposit",
    /// (people(), amounts()), |accounts, (to, amount)| …)`. A step with nothing to draw draws
    /// `()`. A failed assertion in it fails the step, `step 3 failed: deposit("alice", 1)`; an
    /// `Err` it returns, `step 3 threw: …`; an `assume(…)` on its arguments, before it changes
    /// anything, skips it, as a handle drawn when none is live does.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers, steps};
    ///
    /// let tally = steps(Vec::<u32>::new)
    ///     .step("push", integers::<u32>().at_most(9), |tally: &mut Vec<u32>, n| tally.push(n))
    ///     .step("pop", (), |tally: &mut Vec<u32>, ()| {
    ///         tally.pop();
    ///     })
    ///     .invariant("holds only digits", |tally| tally.iter().all(|n| *n <= 9));
    /// for_all(tally).id("a_tally_holds_only_digits").check();
    /// ```
    #[track_caller]
    pub fn step<M, X: Argument<S, M> + 'static, R: CheckResult>(
        mut self,
        name: &str,
        arguments: X,
        take: impl Fn(&mut S, X::Value) -> R + 'static,
    ) -> Self {
        self.refuse_records("a step");
        self.push(name, arguments, self.by_name(name), returning(take));
        self
    }

    /// An async step, as [`step`](Self::step) is but that `take` awaits: `.step_async("put",
    /// (keys(), values()), async |store: &mut Store, (key, value)| …)`, each awaited before the
    /// next is taken, on the runtime that awaits the property. Neither the state, the arguments nor
    /// the step's future need be `Send`. The steps are then [`Awaits`]: run by
    /// `for_all(steps).check_async().await`, and pinned as any step is. Where the steps draw as the
    /// run goes, each is drawn as the try plays it, then taken once, on the state `start` made for
    /// the try.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, steps};
    ///
    /// # let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    /// # runtime.block_on(async {
    /// let purse = steps(|| 0_i64)
    ///     .step_async("pay", 0..=9_i64, async |cents, paid| {
    ///         std::future::ready(()).await;
    ///         *cents += paid;
    ///     })
    ///     .invariant("never in debt", |cents| *cents >= 0);
    /// for_all(purse).id("an_async_purse").check_async().await;
    /// # });
    /// ```
    #[track_caller]
    pub fn step_async<M, X: Argument<S, M> + 'static, R: CheckResult>(
        mut self,
        name: &str,
        arguments: X,
        take: impl AsyncFn(&mut S, X::Value) -> R + 'static,
    ) -> Steps<S, Awaits> {
        self.refuse_records("a step");
        self.push(name, arguments, self.by_name(name), awaiting(take));
        self.awaited()
    }

    /// How a step named `name` is shown and pinned: by its name, its handles as `pins` says.
    fn by_name<D: SourceForm>(&self, name: &str) -> impl Fn(&D) -> Said + 'static {
        let named = name.to_string();
        let pins = self.pins;
        move |drawn: &D| named_said(&named, drawn, pins)
    }

    /// A step `#[step_builder]` made: as [`step`](Self::step), named `written` as its pin
    /// function is, without a raw identifier's `r#`, and pinned as that function's call with
    /// each argument apart, `deposit(account(1), 1_i64)`. `arguments` is how many the step takes,
    /// as one is drawn as itself, not as a tuple of one.
    #[doc(hidden)]
    #[track_caller]
    pub fn built<M, X: Argument<S, M> + 'static, R: CheckResult>(
        mut self,
        written: &'static str,
        arguments: usize,
        drawn: X,
        take: impl Fn(&mut S, X::Value) -> R + 'static,
    ) -> Self {
        let said = built(written, arguments, self.pins);
        self.push(unraw(written), drawn, said, returning(take));
        self
    }

    /// An async step `#[step_builder]` made of an `async fn`: as [`built`](Self::built), but that
    /// `take` awaits, as [`step_async`](Self::step_async)'s does.
    #[doc(hidden)]
    #[track_caller]
    pub fn built_async<M, X: Argument<S, M> + 'static, R: CheckResult>(
        mut self,
        written: &'static str,
        arguments: usize,
        drawn: X,
        take: impl AsyncFn(&mut S, X::Value) -> R + 'static,
    ) -> Steps<S, Awaits> {
        let said = built(written, arguments, self.pins);
        self.push(unraw(written), drawn, said, awaiting(take));
        self.awaited()
    }

    /// These steps, `#[step_builder]`'s: its steps pinned as calls of the functions in `module`,
    /// and the handles named `handles` as its references, `account(1)`.
    #[doc(hidden)]
    pub fn built_by(mut self, module: &'static str, handles: &'static [&'static str]) -> Self {
        self.pins = Pins { module, handles };
        self
    }

    /// Adds the step `name`, shown as `said` says, refused when there's one of its name already.
    #[track_caller]
    fn push<M, X: Argument<S, M> + 'static>(
        &mut self,
        name: &str,
        arguments: X,
        said: impl Fn(&X::Drawn) -> Said + 'static,
        act: Act<S, X::Value>,
    ) {
        if self.kinds.iter().any(|kind| kind.name == name) {
            panic!(
                "proptastic: there's a step called {} already: a pin names a step by its name",
                quoted(name)
            );
        }
        let index = self.kinds.len();
        self.kinds
            .push(Kind::new(name, arguments, said, act, index));
    }

    /// These steps, one of them async, so taken by awaiting each.
    fn awaited(self) -> Steps<S, Awaits> {
        Steps {
            start: self.start,
            kinds: self.kinds,
            invariants: self.invariants,
            records: self.records,
            state: self.state,
            watch: self.watch,
            ends: self.ends,
            pins: self.pins,
            taken: PhantomData,
        }
    }

    /// The step before this is taken only when `holds` says the state allows it; otherwise the run
    /// skips it, its arguments still drawn, and goes on. Where the steps draw as the run goes, as
    /// they do when one draws handles or from the state, it's checked once the step is picked,
    /// and a step it skips draws no arguments, so an argument's domain can rely on it.
    ///
    /// # Panics
    ///
    /// When no `.step(…)` comes before it.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers, steps};
    ///
    /// let purse = steps(|| 0_i64)
    ///     .step("pay", integers::<i64>().at_least(1).at_most(100), |cents: &mut i64, paid| {
    ///         *cents += paid;
    ///     })
    ///     .step("spend", integers::<i64>().at_least(1).at_most(100), |cents: &mut i64, spent| {
    ///         *cents -= spent;
    ///     })
    ///     .when(|cents| *cents >= 100)
    ///     .invariant("never in debt", |cents| *cents >= 0);
    /// for_all(purse).id("a_purse_spends_only_when_it_holds_a_hundred").check();
    /// ```
    #[track_caller]
    pub fn when(mut self, holds: impl Fn(&S) -> bool + 'static) -> Self {
        self.refuse_records("a precondition");
        match self.kinds.last_mut() {
            Some(last) => last.when = Some(Rc::new(holds)),
            None => panic!(
                "proptastic: .when(…) is the precondition of the step before it: put it after a \
                 .step(…)"
            ),
        }
        self
    }

    /// What holds at the start and after every step, whatever ran: `.invariant("money is
    /// conserved", |accounts| …)`. A failure names it, and the step after which it broke.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, integers, steps};
    ///
    /// let purse = steps(|| 0_i64)
    ///     .step("pay", integers::<i64>().at_least(1).at_most(100), |cents: &mut i64, paid| {
    ///         *cents += paid;
    ///     })
    ///     .step("spend", integers::<i64>().at_least(1).at_most(100), |cents: &mut i64, spent| {
    ///         *cents -= spent;
    ///     })
    ///     .when(|cents| *cents >= 100)
    ///     .invariant("never in debt", |cents| *cents >= 0);
    /// for_all(purse).id("a_purse_is_never_in_debt").check();
    /// ```
    #[track_caller]
    pub fn invariant(mut self, name: &str, holds: impl Fn(&S) -> bool + 'static) -> Self {
        self.invariants.push(Invariant {
            name: name.to_string(),
            holds: Rc::new(holds),
            at: Location::caller(),
        });
        self
    }

    /// The steps refuse what only named steps take: an enum's values take their steps, and their
    /// preconditions, from their own `take`.
    #[track_caller]
    fn refuse_records(&self, what: &str) {
        if self.records {
            panic!(
                "proptastic: {what} of steps_of(…) is the enum's own: add a variant, and skip it \
                 with assume(…) in the function that takes it"
            );
        }
    }

    /// The state's text, when the steps have one (`.show()`).
    pub(crate) fn text(&self) -> Option<Text<S>> {
        self.state.clone()
    }

    /// These steps, each step taken checked by `watch`.
    pub(crate) fn watched_by(mut self, watch: Rc<dyn Watch<S>>) -> Self {
        self.watch = Some(watch);
        self
    }

    /// These steps, the state each run ends at told to `ends`.
    pub(crate) fn ending_at(mut self, ends: Rc<dyn Ends<S>>) -> Self {
        self.ends = Some(ends);
        self
    }

    /// Where a run's last state is told, when it's told.
    pub(crate) fn places(&self) -> Option<Rc<dyn Places>> {
        self.ends.clone().map(Ends::places)
    }

    /// How many steps a try picks each of its steps from: each step by its name, and each case of
    /// steps given as values.
    pub(crate) fn to_pick_from(&self) -> usize {
        self.kinds.iter().map(|kind| kind.cases).sum()
    }

    /// Whether the steps are an enum's values, which have no names of their own.
    pub(crate) fn of_values(&self) -> bool {
        self.records
    }

    /// These steps, refused when there's no step to take.
    pub(crate) fn ready(&self) -> Result<Self, String> {
        if self.kinds.is_empty() {
            return Err("proptastic: steps(…) needs at least one .step(…) to take".to_string());
        }
        Ok(self.clone())
    }

    /// The run `.example([…])` pins: each a `step(name, arguments)`, or for an enum's steps a
    /// value of the enum.
    #[track_caller]
    pub(crate) fn pinned<P: Any>(&self, steps: impl IntoIterator<Item = P>) -> Run<S> {
        let steps = steps
            .into_iter()
            .map(|step| self.pin(Box::new(step), type_name::<P>()))
            .collect();
        Run { steps, lent: None }
    }

    /// One step `.example([…])` pins, given as a value of `gives`.
    #[track_caller]
    fn pin(&self, given: Box<dyn Any>, gives: &'static str) -> Drawn<S> {
        if self.records {
            let kind = &self.kinds[0];
            return (kind.pinned)(given).unwrap_or_else(|| {
                panic!(
                    "proptastic: an example of these steps is a value of {}, as their domain \
                     draws, and the example gives {}",
                    plain(kind.takes),
                    plain(gives)
                )
            });
        }
        match given.downcast::<Step>() {
            Ok(step) => self.named(*step),
            Err(_) => panic!(
                "proptastic: an example of these steps is step(name, arguments), such as \
                 step(\"deposit\", (\"alice\".to_string(), 1_i64)), and the example gives {}",
                plain(gives)
            ),
        }
    }

    /// The step `step` names, with its arguments, refused when there's none of its name or its
    /// arguments aren't of the type the step takes.
    #[track_caller]
    fn named(&self, step: Step) -> Drawn<S> {
        let Some(kind) = self.kinds.iter().find(|kind| kind.name == step.name) else {
            panic!("proptastic: there's no step called {}", quoted(&step.name));
        };
        (kind.pinned)(step.arguments).unwrap_or_else(|| {
            panic!(
                "proptastic: step {} takes {}, and the example gives {}: write each argument as \
                 its type, such as 1_i64",
                quoted(&step.name),
                plain(kind.takes),
                plain(step.gives)
            )
        })
    }
}

impl<S: Debug + 'static, W> Steps<S, W> {
    /// Failures print the state after the last step, by its `Debug`: generic code can't ask whether
    /// a state is `Debug`, so the steps opt in.
    pub fn show(mut self) -> Self {
        self.state = Some(Rc::new(|state: &S| crate::source_form::said(state)));
        self
    }
}

/// A step's run: steps drawn one after another until the flag says stop, or 50 of them, each in a
/// span holding its flag, its pick and its arguments. When a step draws from what the run has done,
/// a try's run is drawn in its play, from the try's own source, each step taken once as it's drawn;
/// drawn outside a try, as when a corpus entry is read again, it's drawn on a state of its own,
/// where a step that would wait ends the run.
impl<S: 'static, W> Domain<Run<S>> for Steps<S, W> {
    fn draw(&self, source: &mut Source) -> Run<S> {
        let span = source.open(Label::Steps);
        source.swarming();
        let steps = if self.as_it_goes() {
            self.drawn_as_it_goes(source)
        } else {
            self.drawn_ahead(source)
        };
        source.close(span);
        Run { steps, lent: None }
    }

    fn draw_for_check(&self, source: &mut Source) -> Run<S> {
        if !self.as_it_goes() && !source.followed() {
            return self.draw(source);
        }
        Run {
            steps: Vec::new(),
            lent: Some(source.lending()),
        }
    }
}

impl<S: 'static, W> Steps<S, W> {
    /// Whether a step draws from what the run has done, so the steps are drawn as the run goes.
    fn as_it_goes(&self) -> bool {
        self.kinds.iter().any(|kind| kind.as_it_goes)
    }

    /// The steps drawn before any is taken.
    fn drawn_ahead(&self, source: &mut Source) -> Vec<Drawn<S>> {
        let mut steps = Vec::new();
        while steps.len() < LONGEST {
            let flag = source.mark();
            if !source.flag(ANOTHER) {
                break;
            }
            let step = source.open_at(Label::Step, flag);
            let pick = self.picked(source);
            steps.push((self.kinds[pick].draw)(source, None));
            source.close(step);
        }
        steps
    }

    /// The steps drawn as the run takes them (decisions 105 and 106), outside a try: each taken as
    /// it's drawn on a state of its own, so the next draws from the state and the handles the run
    /// left, as a try's play draws them: the same flag, pick and arguments, but that a step whose
    /// precondition doesn't hold draws no arguments, and no step is drawn after the run ends, where
    /// a step fails, breaks an invariant, or would wait.
    fn drawn_as_it_goes(&self, source: &mut Source) -> Vec<Drawn<S>> {
        let mut state = (self.start)();
        let pool = Pool::default();
        let mut going = self.all_hold(&state);
        let mut steps = Vec::new();
        while going && steps.len() < LONGEST {
            let flag = source.mark();
            if !source.flag(ANOTHER) {
                break;
            }
            let step = source.open_at(Label::Step, flag);
            let pick = self.picked(source);
            let allowed = caught(|| self.kinds[pick].allows(&state)).unwrap_or(false);
            let drawing = Drawing {
                state: &state,
                pool: &pool,
            };
            let mark = source.mark();
            let drawn = self.drawn_on(source, pick, allowed.then_some(&drawing));
            let again = self.drawn_on(&mut source.again(mark), pick, allowed.then_some(&drawing));
            source.close(step);
            going = !allowed || self.goes_on(again, &mut state, &pool);
            steps.push(drawn);
        }
        steps
    }

    /// Which step is drawn next: its pick.
    fn picked(&self, source: &mut Source) -> usize {
        source.which_step(self.kinds.len())
    }

    /// The step `pick` drawn: its arguments, from the state and the handles `drawing` has, when
    /// there's a `drawing`; or, with none, as its precondition doesn't hold, drawn skipped.
    fn drawn_on(
        &self,
        source: &mut Source,
        pick: usize,
        drawing: Option<&Drawing<'_, S>>,
    ) -> Drawn<S> {
        let kind = &self.kinds[pick];
        match drawing {
            Some(drawing) => (kind.draw)(source, Some(drawing)),
            None => skipped(pick, &kind.name),
        }
    }

    /// Takes `drawn` on `state` outside a try, keeping its handles in `pool`: whether the run goes
    /// on after it, as it does after a step skipped, and not after one that fails, breaks an
    /// invariant, or would wait, as drawing outside a try can't.
    fn goes_on(&self, drawn: Drawn<S>, state: &mut S, pool: &Pool) -> bool {
        let (taken, _) = match polled_once(take_on(drawn.take, state, pool)) {
            Poll::Ready(taken) => taken,
            Poll::Pending => return false,
        };
        match taken {
            Ok(Some(None)) => self.all_hold(state),
            Ok(None) | Err(Outcome::Discarded(_)) => true,
            Ok(Some(Some(_))) | Err(_) => false,
        }
    }

    /// Whether every invariant holds of `state`, as one that panics doesn't.
    fn all_hold(&self, state: &S) -> bool {
        caught(|| {
            self.invariants
                .iter()
                .all(|invariant| (invariant.holds)(state))
        })
        .unwrap_or(false)
    }
}

/// The step `kind`, named `name`, drawn skipped, as its precondition didn't hold.
fn skipped<S>(kind: usize, name: &str) -> Drawn<S> {
    Drawn {
        kind,
        told: Told::Said(Box::new(unsaid(&format!("{name}()")))),
        take: take(|_, _| Box::pin(ready(None))),
    }
}

/// A run with no trace to show, as when making the state failed: how many steps it drew.
impl<S> Shows for Run<S> {
    fn showing(&self, _several: bool) -> Shown {
        Shown::described(format!("{} steps", self.len()))
    }
}

/// A named step as a failure shows it, `deposit("alice", 1)`, and pins it,
/// `proptastic::step("deposit", ("alice".to_string(), 1_i64))`: a handle as
/// `proptastic::handle("account", 1)`, or as the reference a step builder made for it,
/// `account(1)`, which `pins` names, and which the pin then uses.
pub(crate) fn named_said<A: SourceForm>(name: &str, arguments: &A, pins: Pins) -> Said {
    let shown = arguments.draws().iter().map(|draw| draw.shown()).collect();
    let (source, referenced) = referencing(pins.handles, || arguments.pinned());
    let source = source.map(|arguments| {
        Form::call(
            "proptastic::step(",
            vec![Form::text(quoted(name)), arguments],
            ")",
        )
    });
    Said {
        shown: Form::call(format!("{name}("), shown, ")"),
        source,
        by_name: true,
        uses: referenced.then_some(pins.module),
        plain: arguments.draws().iter().map(|draw| draw.plain()).collect(),
    }
}

/// A step `#[step_builder]` made as a failure shows it, `deposit("alice", 1)`, and pins it, as a
/// call of its pin function, `written`, with each of its `arguments` apart, a handle as its
/// reference: `deposit(account(1), 1_i64)`, which uses `pins`' module. One argument is the value
/// drawn, whatever its type; any other number, a tuple's parts.
pub(crate) fn built_said<A: SourceForm>(
    written: &str,
    arguments: usize,
    drawn: &A,
    pins: Pins,
) -> Said {
    let each: Vec<&dyn SourceForm> = if arguments == 1 {
        vec![drawn]
    } else {
        drawn.draws()
    };
    let shown = each.iter().map(|argument| argument.shown()).collect();
    let (source, _) = referencing(pins.handles, || {
        each.iter()
            .map(|argument| argument.pinned())
            .collect::<Option<Vec<Form>>>()
    });
    Said {
        shown: Form::call(format!("{}(", unraw(written)), shown, ")"),
        source: source.map(|arguments| Form::call(format!("{written}("), arguments, ")")),
        by_name: false,
        uses: Some(pins.module),
        plain: each.iter().map(|argument| argument.plain()).collect(),
    }
}

/// How a step `#[step_builder]` made, `written` and taking `arguments`, is shown and pinned, as
/// [`built_said`] says, its handles as `pins` says.
fn built<D: SourceForm>(
    written: &'static str,
    arguments: usize,
    pins: Pins,
) -> impl Fn(&D) -> Said + 'static {
    move |drawn: &D| built_said(written, arguments, drawn, pins)
}

/// A name as a failure shows it: `type` of `r#type`.
fn unraw(written: &str) -> &str {
    written.strip_prefix("r#").unwrap_or(written)
}

/// What a stateful test's failing run did: its steps on one thread, or how its threads interleaved
/// ([`crate::threads`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Played {
    Alone(Trace),
    Threads(Interleaving),
}

impl Played {
    /// The line naming the step whose own failure it was, under its message, if one was.
    pub(crate) fn line(&self) -> Option<String> {
        match self {
            Self::Alone(trace) => trace.line(),
            Self::Threads(interleaving) => interleaving.line.clone(),
        }
    }

    /// What the failure says once it's shown, beyond its message: on one thread, which of a spec's
    /// invariants the state keeps.
    pub(crate) fn later(&self) -> Option<String> {
        match self {
            Self::Alone(trace) => trace.later(),
            Self::Threads(_) => None,
        }
    }

    /// What keys the bug, so shrinking keeps it: the invariant that broke on one thread, or what
    /// went wrong on threads; none when it's the step's own failure.
    pub(crate) fn key(&self) -> Option<String> {
        match self {
            Self::Alone(trace) => trace.key().map(str::to_string),
            Self::Threads(interleaving) => interleaving.key.clone(),
        }
    }

    /// The steps as a failure shows and pins them.
    pub(crate) fn shown(&self) -> Shown {
        match self {
            Self::Alone(trace) => Shown::steps(trace),
            Self::Threads(interleaving) => interleaving.shown(),
        }
    }
}

/// A type's name as its code writes it, its paths taken out: `(String, i64)`, not
/// `(alloc::string::String, i64)`.
pub(crate) fn plain(type_name: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for character in type_name.chars() {
        if character.is_alphanumeric() || character == '_' || character == ':' {
            word.push(character);
        } else {
            out.push_str(word.rsplit("::").next().unwrap_or_default());
            word.clear();
            out.push(character);
        }
    }
    out.push_str(word.rsplit("::").next().unwrap_or_default());
    out
}

#[cfg(test)]
mod tests;
