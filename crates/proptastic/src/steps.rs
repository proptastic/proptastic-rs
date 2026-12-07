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
//! Then the steps are drawn as the run takes them, each on the state and the handles the steps
//! before it left, from the same flag, pick and arguments; a step whose precondition doesn't hold
//! draws no arguments, and one whose handle isn't live is skipped, so shrinking that deletes the
//! step that kept a handle makes the steps that drew it draw another, or skips them. Drawing takes
//! each step on a state of its own, so such steps are taken twice a try: once as drawn, then by the
//! try. Steps that draw neither are drawn ahead as before, so a seed draws them as it did.

mod play;
mod trace;

use std::any::{Any, type_name};
use std::fmt::Debug;
use std::panic::Location;
use std::rc::Rc;

use crate::attempt::{Outcome, caught};
use play::Drawn;
pub use play::Run;
#[cfg(test)]
pub(crate) use trace::Ending;
pub(crate) use trace::{Later, Said, TYPED_PINS, Trace};

use crate::argument::{Argument, Drawing, Part};
use crate::attempt::CheckResult;
use crate::form::Form;
use crate::handles::{Pool, referencing};
use crate::report::{Shown, Shows};
use crate::source_form::quoted;
use crate::spans::Label;
use crate::threads::Interleaving;
use crate::{Domain, IntoDomain, Source, SourceForm};

/// The most steps a try takes.
pub(crate) const LONGEST: usize = 50;

/// How likely another step is, each time: a run is 8 steps long on average.
const ANOTHER: f64 = 7.0 / 8.0;

/// Steps to take on a state, each try on a new one from `start`: `steps(Accounts::new)`, then
/// `.step`, `.when` and `.invariant`, and `for_all(…).check()` to run them.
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
        pins: Pins::default(),
    }
}

/// Steps as an enum's values: each step one value drawn from `domain`, taken by `take`. A failure
/// prints each step as its value and pins them as themselves, `.example([Op::Pay(1_i64), …])`. A
/// step's precondition is its own: skip it with `assume(…)` in `take`.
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
    let mut steps = steps(start);
    steps.records = true;
    let said = |value: &T| Said {
        shown: value.shown(),
        source: value.pinned(),
        by_name: false,
        uses: None,
        plain: None,
    };
    steps
        .kinds
        .push(Kind::new("step", domain.into_domain(), said, take, 0));
    steps
}

/// One step for `.example([…])` on a stateful test, by its name and its arguments, typed exactly
/// as the step takes them, a tuple for several: `step("deposit", ("alice".to_string(), 1_i64))`,
/// as a failure's `pin it:` line writes it.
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
/// [`steps_of`], run by `for_all(steps).check()`.
pub struct Steps<S> {
    start: Rc<dyn Fn() -> S>,
    kinds: Vec<Kind<S>>,
    invariants: Vec<Invariant<S>>,
    /// Whether the steps are an enum's values, each shown and pinned as itself.
    records: bool,
    /// The state's text, when the steps opt in with `.show()`.
    state: Option<Text<S>>,
    /// What checks every step taken, as a spec the steps follow does.
    watch: Option<Rc<dyn Watch<S>>>,
    /// How a step builder's steps, and the handles it names, pin.
    pins: Pins,
}

/// A check of every step taken, as a spec the steps follow makes (decision 34): told when a run
/// starts, and of each step it takes.
pub(crate) trait Watch<S> {
    /// Whether a run may start from `state`, or what it fails with.
    fn start(&self, state: &S) -> Result<(), Left>;

    /// Whether the last of `taken`, which reached `state`, is a step allowed, or what the run
    /// fails with.
    fn step(&self, state: &S, taken: &[Said]) -> Result<(), Left>;
}

/// What a run that left the spec it follows fails with: its message, what keys the bug, and what
/// it says once it's shown.
#[derive(Debug)]
pub(crate) struct Left {
    pub message: String,
    pub key: String,
    pub more: Later,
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
type Text<S> = Rc<dyn Fn(&S) -> String>;

/// What a precondition or an invariant says of the state: whether it holds.
type Holds<S> = Rc<dyn Fn(&S) -> bool>;

/// How a step draws its arguments, as one step drawn, with what the run has done when the steps
/// draw as it goes.
type Draw<S> = Rc<dyn Fn(&mut Source, Option<&Drawing<'_, S>>) -> Drawn<S>>;

/// How a pin gives a step its arguments: the step drawn, or none when they aren't of its type.
type Pin<S> = Rc<dyn Fn(Box<dyn Any>) -> Option<Drawn<S>>>;

impl<S> Clone for Steps<S> {
    fn clone(&self) -> Self {
        Self {
            start: Rc::clone(&self.start),
            kinds: self.kinds.clone(),
            invariants: self.invariants.clone(),
            records: self.records,
            state: self.state.clone(),
            watch: self.watch.clone(),
            pins: self.pins,
        }
    }
}

/// A step as `.step` gave it: its name, how it draws its arguments and how a pin gives them, what
/// it takes them as, its precondition, and whether it draws from what the run has done.
struct Kind<S> {
    name: String,
    draw: Draw<S>,
    pinned: Pin<S>,
    takes: &'static str,
    when: Option<Holds<S>>,
    as_it_goes: bool,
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

impl<S: 'static> Kind<S> {
    /// The step at `index` that draws its arguments from `arguments`, shows them as `said` says,
    /// and takes them with `take`, each handle among them its value.
    fn new<M, X: Argument<S, M> + 'static, R: CheckResult>(
        name: &str,
        arguments: X,
        said: impl Fn(&X::Drawn) -> Said + 'static,
        take: impl Fn(&mut S, X::Value) -> R + 'static,
        index: usize,
    ) -> Self {
        let take = Rc::new(take);
        let drawn = Rc::new(move |drawn: X::Drawn| {
            let take = Rc::clone(&take);
            Drawn {
                kind: index,
                said: said(&drawn),
                take: Box::new(move |state: &mut S, pool: &Pool| {
                    let arguments = X::resolved(drawn, pool)?;
                    Some(take(state, arguments).failure())
                }),
            }
        });
        let pinned = Rc::clone(&drawn);
        let as_it_goes = arguments.as_it_goes();
        Self {
            name: name.to_string(),
            draw: Rc::new(
                move |source: &mut Source, drawing: Option<&Drawing<'_, S>>| {
                    let part = Part::new(&arguments, drawing);
                    drawn(source.draw_in(Label::Argument, &part))
                },
            ),
            pinned: Rc::new(move |given: Box<dyn Any>| {
                given
                    .downcast::<X::Drawn>()
                    .ok()
                    .map(|given| pinned(*given))
            }),
            takes: type_name::<X::Drawn>(),
            when: None,
            as_it_goes,
        }
    }

    /// Whether the step's precondition holds of `state`, as it does with none.
    fn allows(&self, state: &S) -> bool {
        self.when.as_ref().is_none_or(|when| when(state))
    }
}

impl<S: 'static> Steps<S> {
    /// A step named `name`, its arguments drawn from `arguments`, each an [`Argument`]: a domain,
    /// handles, `from_state(…)`, or a tuple of them; and taken by `take`: `.step("deposit",
    /// (people(), amounts()), |accounts, (to, amount)| …)`. A step with nothing to draw draws
    /// `()`. A failed assertion in it fails the step, `step 3 failed: deposit("alice", 1)`; an
    /// `Err` it returns, `step 3 threw: …`; an `assume(…)` on its arguments, before it changes
    /// anything, skips it, as a handle drawn when none is live does.
    #[track_caller]
    pub fn step<M, X: Argument<S, M> + 'static, R: CheckResult>(
        mut self,
        name: &str,
        arguments: X,
        take: impl Fn(&mut S, X::Value) -> R + 'static,
    ) -> Self {
        self.refuse_records("a step");
        let named = name.to_string();
        let pins = self.pins;
        let said = move |drawn: &X::Drawn| named_said(&named, drawn, pins);
        self.push(name, arguments, said, take);
        self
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
        let pins = self.pins;
        let said = move |drawn: &X::Drawn| built_said(written, arguments, drawn, pins);
        self.push(unraw(written), drawn, said, take);
        self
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
    fn push<M, X: Argument<S, M> + 'static, R: CheckResult>(
        &mut self,
        name: &str,
        arguments: X,
        said: impl Fn(&X::Drawn) -> Said + 'static,
        take: impl Fn(&mut S, X::Value) -> R + 'static,
    ) {
        if self.kinds.iter().any(|kind| kind.name == name) {
            panic!(
                "proptastic: there's a step called {} already: a pin names a step by its name",
                quoted(name)
            );
        }
        let index = self.kinds.len();
        self.kinds
            .push(Kind::new(name, arguments, said, take, index));
    }

    /// The step before this is taken only when `holds` says the state allows it; otherwise the run
    /// skips it, its arguments still drawn, and goes on. Where the steps draw as the run goes, as
    /// they do when one draws handles or from the state, it's checked once the step is picked,
    /// and a step it skips draws no arguments, so an argument's domain can rely on it.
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

    /// These steps, each step taken checked by `watch`.
    pub(crate) fn watched_by(mut self, watch: Rc<dyn Watch<S>>) -> Self {
        self.watch = Some(watch);
        self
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
        Run { steps }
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

impl<S: Debug + 'static> Steps<S> {
    /// Failures print the state after the last step, by its `Debug` (R11): generic code can't ask
    /// whether a state is `Debug`, so the steps opt in.
    pub fn show(mut self) -> Self {
        self.state = Some(Rc::new(|state: &S| format!("{state:?}")));
        self
    }
}

/// A step's run: steps drawn one after another until the flag says stop, or 50 of them, each in a
/// span holding its flag, its pick and its arguments; drawn as the run takes them when a step
/// draws from what the run has done.
impl<S: 'static> Domain<Run<S>> for Steps<S> {
    fn draw(&self, source: &mut Source) -> Run<S> {
        let span = source.open(Label::Steps);
        let steps = if self.kinds.iter().any(|kind| kind.as_it_goes) {
            self.drawn_as_it_goes(source)
        } else {
            self.drawn_ahead(source)
        };
        source.close(span);
        Run { steps }
    }
}

impl<S: 'static> Steps<S> {
    /// The steps drawn before any is taken.
    fn drawn_ahead(&self, source: &mut Source) -> Vec<Drawn<S>> {
        let mut steps = Vec::new();
        while steps.len() < LONGEST {
            let flag = source.mark();
            if !source.flag(ANOTHER) {
                break;
            }
            let step = source.open_at(Label::Step, flag);
            let pick = source.choice(self.kinds.len().saturating_sub(1) as u64);
            steps.push((self.kinds[pick as usize].draw)(source, None));
            source.close(step);
        }
        steps
    }

    /// The steps drawn as the run takes them (decisions 105 and 106), each taken as it's drawn on
    /// a state of its own, so the next draws from the state and the handles the run left: the
    /// same flag, pick and arguments as drawn ahead, but that a step whose precondition doesn't
    /// hold draws no arguments, and no step is drawn after the run ends, where a step fails or
    /// an invariant breaks. The try then takes the steps again on a new state, as drawn.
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
            let (drawn, again) = self.drawn_on(source, &state, &pool);
            source.close(step);
            going = again.is_none_or(|again| self.goes_on(again, &mut state, &pool));
            steps.push(drawn);
        }
        steps
    }

    /// One step drawn on `state`: its pick, then, when its precondition holds, its arguments, from
    /// `state` and the handles in `pool`; and the same step again, from the same choices, to take
    /// on `state` while drawing. A step whose precondition doesn't hold is drawn skipped.
    fn drawn_on(
        &self,
        source: &mut Source,
        state: &S,
        pool: &Pool,
    ) -> (Drawn<S>, Option<Drawn<S>>) {
        let pick = source.choice(self.kinds.len().saturating_sub(1) as u64) as usize;
        let kind = &self.kinds[pick];
        if !caught(|| kind.allows(state)).unwrap_or(false) {
            return (skipped(pick, &kind.name), None);
        }
        let drawing = Drawing { state, pool };
        let mark = source.mark();
        let drawn = (kind.draw)(source, Some(&drawing));
        let again = (kind.draw)(&mut source.again(mark), Some(&drawing));
        (drawn, Some(again))
    }

    /// Takes `drawn` on `state` while drawing, keeping its handles in `pool`: whether the run goes
    /// on after it, as it does after a step skipped, and not after one that fails or breaks an
    /// invariant.
    fn goes_on(&self, drawn: Drawn<S>, state: &mut S, pool: &Pool) -> bool {
        let (taken, _) = pool.taking(|| caught(|| (drawn.take)(state, pool)));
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
        said: Said {
            shown: Form::text(format!("{name}()")),
            source: None,
            by_name: false,
            uses: None,
            plain: None,
        },
        take: Box::new(|_, _| None),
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
