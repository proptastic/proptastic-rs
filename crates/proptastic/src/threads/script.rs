//! [`SharedSteps`], a stateful test's steps over a state the threads share (the `threads`
//! binding): each step `Fn(&S, A) + Send + Sync`, so it can run on any thread, its arguments
//! `Send`, and `Clone`, as a run is played on every schedule, each time from the same arguments.

use std::any::{Any, type_name};
use std::fmt::Debug;
use std::panic::Location;
use std::rc::Rc;
use std::sync::Arc;

use super::recorded::{Answer, recording};
use crate::attempt::{CheckResult, Failure, Outcome, caught};
use crate::source_form::quoted;
use crate::spans::Label;
use crate::steps::{Said, Step, named_said, plain};
use crate::{IntoDomain, Source, SourceForm};

/// Steps over a state the threads share, each try on a new one from `start`:
/// `shared_steps(Account::new)`, then `.step`, `.when` and `.invariant`, and
/// `for_all(…).threads(2).check()` to run them on two threads at once.
///
/// A step takes the state as `&S`, so the state guards itself, with [`lock`](crate::lock) for what
/// one step must do without another thread's step in between. The state is `Send` and `Sync`, held
/// in an `Arc`, as a thread stuck where proptastic can't see can outlive the test.
///
/// ```
/// use std::sync::atomic::{AtomicI64, Ordering};
///
/// use proptastic::sync::Mutex;
/// use proptastic::{for_all, integers, lock, shared_steps};
///
/// struct Account {
///     lock: Mutex<()>,
///     balance: AtomicI64,
/// }
///
/// impl Account {
///     /// Withdraws `amount` if the balance covers it, holding the lock from the check to the take.
///     fn withdraw(&self, amount: i64) -> bool {
///         let _held = self.lock.lock().unwrap();
///         let balance = self.balance.load(Ordering::SeqCst);
///         if balance < amount {
///             return false;
///         }
///         self.balance.store(balance - amount, Ordering::SeqCst);
///         true
///     }
/// }
///
/// let account = shared_steps(|| Account {
///     lock: lock("account"),
///     balance: AtomicI64::new(100),
/// })
/// .step("withdraw", integers::<i64>().at_least(1).at_most(100), |account, amount| {
///     account.withdraw(amount);
/// })
/// .invariant("never overdrawn", |account| account.balance.load(Ordering::SeqCst) >= 0);
/// for_all(account).threads(2).id("withdrawals_at_once").tries(10).check();
/// ```
pub fn shared_steps<S: Send + Sync + 'static>(start: impl Fn() -> S + 'static) -> SharedSteps<S> {
    SharedSteps {
        start: Rc::new(start),
        kinds: Vec::new(),
        invariants: Vec::new(),
        compared: None,
    }
}

/// Steps over a state the threads share, made by [`shared_steps`], run by
/// `for_all(steps).threads(n).check()`.
pub struct SharedSteps<S> {
    pub(super) start: Rc<dyn Fn() -> S>,
    pub(super) kinds: Vec<Kind<S>>,
    pub(super) invariants: Vec<Invariant<S>>,
    /// How final states are compared and shown, when the steps opt in with `.compared()`.
    pub(super) compared: Option<Compared<S>>,
}

/// Whether two states are equal.
type Equal<S> = dyn Fn(&S, &S) -> bool;

/// How states are compared, by `PartialEq`, and shown, by `Debug` (the `stateEquality` binding).
pub(super) struct Compared<S> {
    pub equal: Rc<Equal<S>>,
    pub text: Rc<dyn Fn(&S) -> String>,
}

impl<S> Clone for Compared<S> {
    fn clone(&self) -> Self {
        Self {
            equal: Rc::clone(&self.equal),
            text: Rc::clone(&self.text),
        }
    }
}

impl<S> Clone for SharedSteps<S> {
    fn clone(&self) -> Self {
        Self {
            start: Rc::clone(&self.start),
            kinds: self.kinds.clone(),
            invariants: self.invariants.clone(),
            compared: self.compared.clone(),
        }
    }
}

/// A precondition, checked on the thread that takes the step.
type When<S> = Arc<dyn Fn(&S) -> bool + Send + Sync>;

/// How a step draws its arguments, as one step drawn.
type Draw<S> = Rc<dyn Fn(&mut Source) -> Drawn<S>>;

/// How a pin gives a step its arguments: the step drawn, or none when they aren't of its type.
type Pin<S> = Rc<dyn Fn(Box<dyn Any>) -> Option<Drawn<S>>>;

/// A step as `.step` gave it: its name, how it draws its arguments and how a pin gives them, what
/// it takes them as, and its precondition.
pub(super) struct Kind<S> {
    name: String,
    draw: Draw<S>,
    pinned: Pin<S>,
    takes: &'static str,
    when: Option<When<S>>,
}

impl<S> Clone for Kind<S> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            draw: Rc::clone(&self.draw),
            pinned: Rc::clone(&self.pinned),
            takes: self.takes,
            when: self.when.clone(),
        }
    }
}

/// A named invariant, and where it was given.
pub(super) struct Invariant<S> {
    pub name: String,
    pub holds: Rc<dyn Fn(&S) -> bool>,
    pub at: &'static Location<'static>,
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

/// One step as drawn: which step, how a failure shows it, and how to make it again, its arguments
/// cloned, for each schedule that takes it.
pub(crate) struct Drawn<S> {
    pub kind: usize,
    pub said: Said,
    body: Rc<dyn Fn() -> Body<S>>,
}

/// A step with its arguments, taken once on some thread: what its `Err` said, if it returned one.
type Body<S> = Box<dyn FnOnce(&S) -> Option<String> + Send>;

/// A step ready to take on a thread, its precondition with it: how it went.
pub(crate) type Job<S> = Box<dyn FnOnce(&S) -> Took + Send>;

/// How taking a step went: how the steps one at a time must end too.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Took {
    Done,
    /// Done, having recorded what it saw with [`record`](crate::record).
    Answer(Answer),
    /// Skipped: its precondition didn't hold, or it called `assume`.
    Skipped,
    /// It returned an `Err`, said by its `Debug`: on threads, an ending like any other, which the
    /// steps one at a time must end with too.
    Threw(String),
    /// It panicked, as a failed assertion does: the step's own failure.
    Failed(Failure),
}

impl Took {
    /// How it ended, as an interleaving shows it under the step: `true`, `skipped`, `threw
    /// TooLittle`; nothing when it was just done.
    pub(crate) fn shown(&self) -> Option<String> {
        match self {
            Self::Done | Self::Failed(_) => None,
            Self::Answer(answer) => Some(answer.shown().to_string()),
            Self::Skipped => Some("skipped".to_string()),
            Self::Threw(error) => Some(format!("threw {error}")),
        }
    }
}

impl<S: Send + Sync + 'static> Kind<S> {
    /// The step at `index`, named `name`, that draws its arguments from `domain` and takes them with
    /// `take`.
    fn new<A, R: CheckResult>(
        name: &str,
        domain: impl IntoDomain<A, Domain: 'static>,
        take: impl Fn(&S, A) -> R + Send + Sync + 'static,
        index: usize,
    ) -> Self
    where
        A: SourceForm + Clone + Send + 'static,
    {
        let domain = domain.into_domain();
        let take = Arc::new(take);
        let named = name.to_string();
        let drawn = Rc::new(move |arguments: A| {
            let take = Arc::clone(&take);
            Drawn {
                kind: index,
                said: named_said(&named, &arguments),
                body: Rc::new(move || {
                    let take = Arc::clone(&take);
                    let arguments = arguments.clone();
                    Box::new(move |state: &S| take(state, arguments).failure())
                }),
            }
        });
        let pinned = Rc::clone(&drawn);
        Self {
            name: name.to_string(),
            draw: Rc::new(move |source: &mut Source| {
                drawn(source.draw_in(Label::Argument, &domain))
            }),
            pinned: Rc::new(move |given: Box<dyn Any>| {
                given.downcast::<A>().ok().map(|given| pinned(*given))
            }),
            takes: type_name::<A>(),
            when: None,
        }
    }
}

impl<S: Send + Sync + 'static> SharedSteps<S> {
    /// A step named `name`, its arguments drawn from `domains`, a domain or a tuple of them, and
    /// taken by `take` on whichever thread runs it: `.step("withdraw", amounts(), |account, amount|
    /// …)`. A step with nothing to draw draws `()`. A failed assertion in it fails the step, `step 1
    /// of thread 2 failed: withdraw(60)`; an `Err` it returns is how it ended, `threw`; an
    /// `assume(…)` skips it.
    #[track_caller]
    pub fn step<A, R: CheckResult>(
        mut self,
        name: &str,
        domains: impl IntoDomain<A, Domain: 'static>,
        take: impl Fn(&S, A) -> R + Send + Sync + 'static,
    ) -> Self
    where
        A: SourceForm + Clone + Send + 'static,
    {
        if self.kinds.iter().any(|kind| kind.name == name) {
            panic!(
                "proptastic: there's a step called {} already: a pin names a step by its name",
                quoted(name)
            );
        }
        let index = self.kinds.len();
        self.kinds.push(Kind::new(name, domains, take, index));
        self
    }

    /// The step before this is taken only when `holds` says the state allows it, checked on the
    /// thread that takes it; otherwise it's skipped, its arguments still drawn.
    #[track_caller]
    pub fn when(mut self, holds: impl Fn(&S) -> bool + Send + Sync + 'static) -> Self {
        match self.kinds.last_mut() {
            Some(last) => last.when = Some(Arc::new(holds)),
            None => panic!(
                "proptastic: .when(…) is the precondition of the step before it: put it after a \
                 .step(…)"
            ),
        }
        self
    }

    /// What holds after the first steps and after the threads' steps, whatever ran: `.invariant(
    /// "never overdrawn", |account| …)`. A failure names it.
    #[track_caller]
    pub fn invariant(mut self, name: &str, holds: impl Fn(&S) -> bool + 'static) -> Self {
        self.invariants.push(Invariant {
            name: name.to_string(),
            holds: Rc::new(holds),
            at: Location::caller(),
        });
        self
    }
}

impl<S: PartialEq + Debug + Send + Sync + 'static> SharedSteps<S> {
    /// The state the threads leave must equal, by its `PartialEq`, the state some order of the
    /// steps, one at a time, leaves, so a lost update is found even in steps that record nothing;
    /// a failure shows both by their `Debug`. Generic code can't ask whether a state is `PartialEq`,
    /// so the steps opt in (the `stateEquality` binding).
    pub fn compared(mut self) -> Self {
        self.compared = Some(Compared {
            equal: Rc::new(|one: &S, other: &S| one == other),
            text: Rc::new(|state: &S| format!("{state:?}")),
        });
        self
    }
}

impl<S: 'static> SharedSteps<S> {
    /// The step taken from `source`: its pick, then its arguments.
    pub(super) fn drawn(&self, source: &mut Source) -> Drawn<S> {
        let pick = source.choice(self.kinds.len().saturating_sub(1) as u64);
        (self.kinds[pick as usize].draw)(source)
    }

    /// `drawn`, ready to take: its arguments cloned, its precondition checked first, and a slot open
    /// for what it records. A panic is the step's own failure, unless it's an `assume`, which skips
    /// it.
    pub(crate) fn job(&self, drawn: &Drawn<S>) -> Job<S> {
        let when = self.kinds[drawn.kind].when.clone();
        let body = (drawn.body)();
        Box::new(move |state: &S| {
            let taken = caught(|| {
                let allowed = when.as_ref().is_none_or(|when| when(state));
                allowed.then(|| recording(|| body(state)))
            });
            match taken {
                Ok(Some((Some(error), _))) => Took::Threw(error),
                Ok(Some((None, Some(answer)))) => Took::Answer(answer),
                Ok(Some((None, None))) => Took::Done,
                Err(Outcome::Failed(failure)) => Took::Failed(failure),
                Ok(None) | Err(_) => Took::Skipped,
            }
        })
    }

    /// The steps `pinned` names, each by its name and its arguments, refused when there's no step
    /// of its name or its arguments aren't of the type the step takes.
    #[track_caller]
    pub(super) fn pinned(&self, pinned: Vec<Step>) -> Vec<Drawn<S>> {
        pinned.into_iter().map(|step| self.named(step)).collect()
    }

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
