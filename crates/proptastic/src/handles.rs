//! Handles (decision 105): values a step makes that later steps use, such as an account it opens.
//! [`handles`] names them; inside a step, [`Handles::keep`] keeps one and [`Handles::drop`] is
//! done with one; in an argument's place, the handles draw one the run kept and hasn't dropped,
//! a choice among the live ones in the order they were kept, the first the simplest.
//!
//! A step's argument holds the handle drawn, a [`Kept`]: its name and its number, `account1`,
//! resolved to the value when the step is taken, from the [`Pool`] of the run taking it. So a pin,
//! `proptastic::handle("account", 1)`, replays on its own run's first account, and a step whose
//! handle isn't live, as when shrinking deleted the step that kept it, is skipped.

use std::any::{Any, type_name};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::marker::PhantomData;
use std::rc::Rc;

use crate::checker::Scope;
use crate::form::Form;
use crate::source_form::{SourceForm, quoted};
use crate::steps::plain;

/// Values a step makes that later steps use, named `name`, a word a number can follow:
/// `handles::<AccountId>("account")`. A step keeps one with [`keep`](Handles::keep); in another
/// step's arguments, `.step("deposit", (accounts.clone(), amounts()), …)`, the handles draw one
/// the run kept and hasn't dropped. A step with none to draw is skipped, as one whose
/// precondition doesn't hold.
///
/// A failure names each by its name and its order, `let account1 = open()` then
/// `deposit(account1, 1)`, and pins it `proptastic::handle("account", 1)`.
///
/// # Panics
///
/// When `name` isn't a word a number can follow, as `"account"` is and `"account1"` isn't.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, handles, integers, steps};
///
/// #[derive(Debug, Default)]
/// struct Bank {
///     balances: Vec<i64>,
/// }
///
/// let accounts = handles::<usize>("account");
/// let opened = accounts.clone();
/// let bank = steps(Bank::default)
///     .step("open", (), move |bank: &mut Bank, ()| {
///         bank.balances.push(0);
///         opened.keep(bank.balances.len() - 1);
///     })
///     .step(
///         "deposit",
///         (accounts, integers::<i64>().at_least(1).at_most(100)),
///         |bank: &mut Bank, (account, amount)| bank.balances[account] += amount,
///     )
///     .invariant("no balance below zero", |bank| bank.balances.iter().all(|b| *b >= 0));
/// for_all(bank).id("deposits_keep_balances_up").check();
/// ```
#[track_caller]
pub fn handles<T: Clone + 'static>(name: &str) -> Handles<T> {
    if !is_word(name) {
        panic!(
            "proptastic: handles are named as a word a number can follow, such as \"account\": {}",
            quoted(name)
        );
    }
    Handles {
        name: name.to_string(),
        values: PhantomData,
    }
}

/// The handle `name` names `number`th, from 1, in the order its run kept them, as a pin names an
/// argument a step drew from handles: `step("deposit", (handle("account", 1), 1_i64))`.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, handle, handles, integers, step, steps};
///
/// let accounts = handles::<usize>("account");
/// let opened = accounts.clone();
/// let bank = steps(Vec::<i64>::new)
///     .step("open", (), move |balances: &mut Vec<i64>, ()| {
///         balances.push(0);
///         opened.keep(balances.len() - 1);
///     })
///     .step(
///         "deposit",
///         (accounts, integers::<i64>().at_least(1).at_most(100)),
///         |balances: &mut Vec<i64>, (account, amount)| balances[account] += amount,
///     )
///     .invariant("no balance below zero", |balances| balances.iter().all(|cents| *cents >= 0));
/// for_all(bank)
///     .id("a_deposit_reaches_the_account_opened")
///     .example([step("open", ()), step("deposit", (handle("account", 1), 5_i64))])
///     .check();
/// ```
pub fn handle(name: &str, number: usize) -> Kept {
    Kept {
        name: name.to_string(),
        number,
    }
}

/// Whether `name` reads as one word with a number after it: a letter, then letters, digits or
/// underscores, not ending in a digit.
pub(crate) fn is_word(name: &str) -> bool {
    let mut characters = name.chars();
    let starts = characters.next().is_some_and(|c| c.is_ascii_alphabetic());
    let rest = characters.all(|c| c.is_ascii_alphanumeric() || c == '_');
    starts && rest && !name.ends_with(|c: char| c.is_ascii_digit())
}

/// Values steps make that later steps use, made by [`handles`].
pub struct Handles<T> {
    name: String,
    /// What it holds: a function's return, so the handles are `Send` and `Sync` whatever `T` is,
    /// as they hold no value of it.
    values: PhantomData<fn() -> T>,
}

impl<T> Clone for Handles<T> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            values: PhantomData,
        }
    }
}

impl<T> Handles<T> {
    /// The name each handle is printed with, before its number: `account`.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

impl<T: Clone + 'static> Handles<T> {
    /// Keeps `value`, which the step being taken made, for later steps to draw:
    /// `accounts.keep(bank.open())`. Returns it. Outside a step, or in a step on a thread, it keeps
    /// nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, handles, integers, steps};
    ///
    /// let accounts = handles::<usize>("account");
    /// let opened = accounts.clone();
    /// let bank = steps(Vec::<i64>::new)
    ///     .step("open", (), move |balances: &mut Vec<i64>, ()| {
    ///         balances.push(0);
    ///         opened.keep(balances.len() - 1);
    ///     })
    ///     .step(
    ///         "deposit",
    ///         (accounts, integers::<i64>().at_least(1).at_most(100)),
    ///         |balances: &mut Vec<i64>, (account, amount)| balances[account] += amount,
    ///     )
    ///     .invariant("no balance below zero", |balances| balances.iter().all(|cents| *cents >= 0));
    /// for_all(bank).id("deposits_reach_the_accounts_opened").check();
    /// ```
    pub fn keep(&self, value: T) -> T {
        if let Some(pool) = Pool::current() {
            pool.keep(&self.name, Box::new(value.clone()), type_name::<T>());
        }
        value
    }
}

impl<T: PartialEq + 'static> Handles<T> {
    /// The step being taken is done with `value`, such as an account it closed: each live handle
    /// holding a value equal to it goes, and no later step draws it. Outside a step, or in a step
    /// on a thread, it does nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use proptastic::{for_all, handles, integers, steps};
    ///
    /// let accounts = handles::<usize>("account");
    /// let (opened, closed) = (accounts.clone(), accounts.clone());
    /// let bank = steps(Vec::<Option<i64>>::new)
    ///     .step("open", (), move |balances: &mut Vec<Option<i64>>, ()| {
    ///         balances.push(Some(0));
    ///         opened.keep(balances.len() - 1);
    ///     })
    ///     .step("close", accounts.clone(), move |balances: &mut Vec<Option<i64>>, account| {
    ///         balances[account] = None;
    ///         closed.drop(&account);
    ///     })
    ///     .step(
    ///         "deposit",
    ///         (accounts, integers::<i64>().at_least(1).at_most(100)),
    ///         |balances: &mut Vec<Option<i64>>, (account, amount)| {
    ///             assert!(balances[account].is_some(), "account {account} is closed");
    ///             balances[account] = balances[account].map(|cents| cents + amount);
    ///         },
    ///     );
    /// for_all(bank).id("no_deposit_reaches_a_closed_account").check();
    /// ```
    pub fn drop(&self, value: &T) {
        if let Some(pool) = Pool::current() {
            pool.drop_equal(&self.name, &|kept| kept.downcast_ref::<T>() == Some(value));
        }
    }
}

/// A handle a step drew, or a pin names: the `number`th its handles named `name` kept in the run,
/// from 1. Shown `account1`; pinned `proptastic::handle("account", 1)`, or `account(1)` where a
/// step builder made that reference.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Kept {
    name: String,
    number: usize,
}

impl SourceForm for Kept {
    fn source_form(&self) -> Option<Form> {
        let referenced = REFERENCES.with(|references| {
            let mut references = references.borrow_mut();
            let named = references.names.contains(&self.name);
            references.used |= named;
            named
        });
        Some(Form::text(if referenced {
            format!("{}({})", self.name, self.number)
        } else {
            format!(
                "proptastic::handle({}, {})",
                quoted(&self.name),
                self.number
            )
        }))
    }

    fn shown(&self) -> Form {
        Form::text(format!("{}{}", self.name, self.number))
    }
}

/// The names a step builder made a reference for, `account(1)`, while a step's pin is written,
/// and whether the pin used one.
#[derive(Default)]
struct References {
    names: Vec<String>,
    used: bool,
}

thread_local! {
    static REFERENCES: RefCell<References> = RefCell::new(References::default());
    /// The pool of the step being taken on this thread, if one is.
    static CURRENT: RefCell<Option<Pool>> = const { RefCell::new(None) };
}

/// What `write` returns, written where the handles named `names` pin as a step builder's
/// references, `account(1)`: and whether it wrote one.
pub(crate) fn referencing<R>(names: &[&str], write: impl FnOnce() -> R) -> (R, bool) {
    let given = References {
        names: names.iter().map(|name| name.to_string()).collect(),
        used: false,
    };
    let before = REFERENCES.with(|references| references.replace(given));
    let written = write();
    let after = REFERENCES.with(|references| references.replace(before));
    (written, after.used)
}

/// The values one run of steps kept, by their handles' name, numbered in the order kept, from 1,
/// and which are live: a step drops one with [`Handles::drop`]. Each run has its own, so a replay
/// keeps its own values under the same numbers. A clone is the same pool.
#[doc(hidden)]
#[derive(Clone, Default)]
pub struct Pool(Rc<RefCell<Store>>);

/// What a pool holds.
#[derive(Default)]
struct Store {
    kept: HashMap<String, Vec<Value>>,
    dropped: HashSet<Kept>,
    /// What the step being taken kept, in order.
    by_the_step: Vec<Kept>,
}

/// A value kept, and its type's name.
struct Value {
    value: Box<dyn Any>,
    type_name: &'static str,
}

impl Pool {
    /// The pool of the step being taken on this thread.
    fn current() -> Option<Self> {
        CURRENT.with(|current| current.borrow().clone())
    }

    /// Takes a step, `take`, keeping what it keeps here: what it returned, and the handles it
    /// kept, in order. Nothing keeps outside a step, so none is left from before it.
    pub(crate) fn taking<R>(&self, take: impl FnOnce() -> R) -> (R, Vec<Kept>) {
        let mut taking = self.taking_polls();
        taking.swap();
        let returned = take();
        taking.swap();
        (returned, taking.kept())
    }

    /// A step that waits, taken with this pool: the pool set on the thread for each poll of the
    /// step by [`within`](crate::checker::within), and left after it, as the runtime may run other
    /// tasks on the thread between two polls (decision 138).
    pub(crate) fn taking_polls(&self) -> Taking {
        Taking {
            pool: self.clone(),
            swapped: Some(self.clone()),
        }
    }

    /// Keeps `value`, of the type `type_name`, as the next of `name`'s handles.
    fn keep(&self, name: &str, value: Box<dyn Any>, type_name: &'static str) {
        let mut store = self.0.borrow_mut();
        let values = store.kept.entry(name.to_string()).or_default();
        values.push(Value { value, type_name });
        let kept = handle(name, values.len());
        store.by_the_step.push(kept);
    }

    /// Drops each of `name`'s handles whose value is `equal`.
    fn drop_equal(&self, name: &str, equal: &dyn Fn(&dyn Any) -> bool) {
        let mut store = self.0.borrow_mut();
        let numbers: Vec<usize> = store.kept.get(name).map_or_else(Vec::new, |values| {
            (1..=values.len())
                .filter(|number| equal(values[number - 1].value.as_ref()))
                .collect()
        });
        for number in numbers {
            store.dropped.insert(handle(name, number));
        }
    }

    /// The numbers of `name`'s live handles, in the order they were kept.
    pub(crate) fn live(&self, name: &str) -> Vec<usize> {
        let store = self.0.borrow();
        let count = store.kept.get(name).map_or(0, Vec::len);
        (1..=count)
            .filter(|number| !store.dropped.contains(&handle(name, *number)))
            .collect()
    }

    /// The value `kept` names, while it's live; refused when its handles hold another type.
    pub(crate) fn value<T: Clone + 'static>(&self, kept: &Kept) -> Option<T> {
        let store = self.0.borrow();
        if store.dropped.contains(kept) {
            return None;
        }
        let at = kept.number.checked_sub(1)?;
        let value = store.kept.get(&kept.name)?.get(at)?;
        let Some(typed) = value.value.downcast_ref::<T>() else {
            panic!(
                "proptastic: the handles {} hold {}, and a step draws them as {}: give each name \
                 one type",
                quoted(&kept.name),
                plain(value.type_name),
                plain(type_name::<T>())
            );
        };
        Some(typed.clone())
    }
}

/// A step being taken with a pool, made by [`Pool::taking_polls`]: a [`Scope`] that sets the pool
/// on the thread while the step runs, and the handles it kept once it's done.
pub(crate) struct Taking {
    pool: Pool,
    /// The pool set on the thread while the step runs, and what was set there before while it does.
    swapped: Option<Pool>,
}

impl Taking {
    /// The handles the step kept, in order.
    pub(crate) fn kept(self) -> Vec<Kept> {
        std::mem::take(&mut self.pool.0.borrow_mut().by_the_step)
    }
}

impl Scope for Taking {
    fn swap(&mut self) {
        self.swapped = CURRENT.with(|current| current.replace(self.swapped.take()));
    }
}

#[cfg(test)]
mod tests;
