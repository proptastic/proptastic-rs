//! AS2's prototype: steps that are `async`, taken one after another by `.await`, on the runtime
//! the test runs on.
//!
//! The library's `Steps<S>` keeps each step's take as `Rc<dyn Fn(&mut S, …) -> R>`. An async step
//! is a closure whose future borrows the state, `async |bank: &mut Bank, amount| …`, an
//! `AsyncFn(&mut S, A) -> R` (Rust 1.85). `AsyncFn` can't be a trait object, so `Takes` erases it:
//! its one method boxes the call's future for the borrow of the state and the closure together.
//! No `Send` anywhere: a run is drawn and taken on the task that awaits the property, never sent.

use std::any::Any;
use std::fmt::{self, Debug};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use proptastic::{CheckResult, Domain, IntoDomain, Source};

/// A boxed future, borrowing for `'a`.
pub type Taking<'a> = Pin<Box<dyn Future<Output = Option<String>> + 'a>>;

/// An async step's take, erased: what `#[step_builder]` writes for an `async fn`, and what
/// `.step_async(…)` keeps for a closure.
pub trait Takes<S, A> {
    fn take<'a>(&'a self, state: &'a mut S, arguments: A) -> Taking<'a>
    where
        S: 'a,
        A: 'a;
}

impl<S, A, R: CheckResult, F: AsyncFn(&mut S, A) -> R> Takes<S, A> for F {
    fn take<'a>(&'a self, state: &'a mut S, arguments: A) -> Taking<'a>
    where
        S: 'a,
        A: 'a,
    {
        Box::pin(async move { self(state, arguments).await.failure() })
    }
}

/// Async steps on a state from `start`.
pub struct AsyncSteps<S> {
    start: Rc<dyn Fn() -> S>,
    kinds: Vec<Kind<S>>,
    invariants: Vec<Invariant<S>>,
}

/// How a kind of step takes its arguments, erased.
type Take<S> = Rc<dyn for<'a> Fn(&'a mut S, Box<dyn Any>) -> Taking<'a>>;

/// How a kind of step draws its arguments: shown, and erased.
type Draw = Rc<dyn Fn(&mut Source) -> (String, Box<dyn Any>)>;

/// An invariant: its name, and whether it holds of the state.
type Invariant<S> = (String, Rc<dyn Fn(&S) -> bool>);

/// One kind of step: its name, how it draws its arguments, and how it takes them.
struct Kind<S> {
    name: String,
    draw: Draw,
    take: Take<S>,
}

impl<S> Clone for Kind<S> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            draw: Rc::clone(&self.draw),
            take: Rc::clone(&self.take),
        }
    }
}

pub fn async_steps<S: 'static>(start: impl Fn() -> S + 'static) -> AsyncSteps<S> {
    AsyncSteps {
        start: Rc::new(start),
        kinds: Vec::new(),
        invariants: Vec::new(),
    }
}

impl<S: 'static> AsyncSteps<S> {
    /// A step: `.step_async("deposit", amounts(), async |bank: &mut Bank, amount| …)`.
    pub fn step_async<A: Debug + 'static>(
        mut self,
        name: &str,
        domain: impl IntoDomain<A, Domain: 'static>,
        take: impl Takes<S, A> + 'static,
    ) -> Self {
        let domain = domain.into_domain();
        let take = Rc::new(take);
        let erased: Take<S> = Rc::new(move |state: &mut S, arguments: Box<dyn Any>| {
            let take = Rc::clone(&take);
            Box::pin(async move {
                match arguments.downcast::<A>() {
                    Ok(arguments) => take.take(state, *arguments).await,
                    Err(_) => Some("a step's arguments weren't its own".to_string()),
                }
            })
        });
        self.kinds.push(Kind {
            name: name.to_string(),
            draw: Rc::new(move |source: &mut Source| {
                let arguments = domain.draw(source);
                (
                    format!("{arguments:?}"),
                    Box::new(arguments) as Box<dyn Any>,
                )
            }),
            take: erased,
        });
        self
    }

    pub fn invariant(mut self, name: &str, holds: impl Fn(&S) -> bool + 'static) -> Self {
        self.invariants.push((name.to_string(), Rc::new(holds)));
        self
    }
}

/// A run of steps drawn: each step's kind and its arguments.
pub struct Run<S> {
    start: Rc<dyn Fn() -> S>,
    /// Each step: its kind, its arguments shown, and its arguments.
    steps: Vec<(Kind<S>, String, Box<dyn Any>)>,
    invariants: Vec<Invariant<S>>,
}

impl<S> Debug for Run<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown: Vec<String> = self
            .steps
            .iter()
            .map(|(kind, arguments, _)| format!("{}{arguments}", kind.name))
            .collect();
        write!(f, "[{}]", shown.join(", "))
    }
}

impl<S: 'static> Domain<Run<S>> for AsyncSteps<S> {
    fn draw(&self, source: &mut Source) -> Run<S> {
        let mut steps = Vec::new();
        // The library's: a flag before each step, so shrinking deletes steps by lowering one.
        while steps.len() < 50 && source.flag(7.0 / 8.0) {
            let pick = source.choice(self.kinds.len() as u64 - 1);
            let kind = self.kinds[usize::try_from(pick).unwrap_or(0)].clone();
            let (shown, arguments) = (kind.draw)(source);
            steps.push((kind, shown, arguments));
        }
        Run {
            start: Rc::clone(&self.start),
            steps,
            invariants: self.invariants.clone(),
        }
    }
}

impl<S> Run<S> {
    /// Takes the run on a new state, each step awaited before the next, the invariants checked
    /// after each: what failed, naming the step, if anything did.
    pub async fn play(self) -> Result<(), String> {
        let mut state = (self.start)();
        for (at, (kind, shown, arguments)) in self.steps.into_iter().enumerate() {
            if let Some(failure) = (kind.take)(&mut state, arguments).await {
                return Err(format!(
                    "step {} failed: {}{shown}: {failure}",
                    at + 1,
                    kind.name
                ));
            }
            let broken = self.invariants.iter().find(|(_, holds)| !holds(&state));
            if let Some((name, _)) = broken {
                return Err(format!(
                    "invariant {name:?} broke after step {}: {}{shown}",
                    at + 1,
                    kind.name
                ));
            }
        }
        Ok(())
    }
}
