//! `recursive` and `recursive_from`: values that hold others like them, each branch drawn in a span
//! of its own, so the shrinker can change the shape and keep the branches (decision 207).

use std::fmt::Debug;
use std::rc::Rc;

use crate::spans::Label;
use crate::{Domain, IntoDomain, Source};

/// How likely a value goes on past a leaf, at each level, the top first: less the deeper it is, so
/// a list of branches has tens of leaves, not thousands. Past the last, there are only leaves.
const GOES_ON: [f64; 4] = [0.75, 0.5, 0.25, 0.125];

/// How many branches deep a rule that never ends is stopped, with a message, rather than by the
/// stack.
const DEEPEST: usize = 100;

/// A value that may hold others like it, as JSON, folders and expressions do: one from `leaf`, or
/// one from the domain `inner` makes out of the branches it's handed. It shrinks toward a leaf, and
/// a branch toward one inside it. At most four branches are nested, so every draw ends.
///
/// `inner` is called as the domain is made, not for each value drawn. Clone the domain it's handed
/// to draw more than one branch.
///
/// # Examples
///
/// ```
/// use proptastic::{Domain, SourceForm, domain_of, for_all, integers, recursive};
///
/// #[derive(Debug, SourceForm)]
/// enum Expr {
///     Num(i32),
///     Add(Box<Expr>, Box<Expr>),
/// }
///
/// let numbers = integers::<i32>().map(Expr::Num);
/// let exprs = recursive(numbers, |inner| {
///     domain_of((inner.clone(), inner), |(left, right)| {
///         Expr::Add(Box::new(left), Box::new(right))
///     })
/// });
/// for_all(exprs)
///     .id("an_expression_is_a_number_or_a_sum")
///     .check(|expr| assert!(matches!(expr, Expr::Num(_) | Expr::Add(..))));
/// ```
pub fn recursive<T, L, D>(leaf: L, inner: impl Fn(Recursive<T>) -> D) -> Recursive<T>
where
    T: 'static,
    L: IntoDomain<T>,
    L::Domain: 'static,
    D: IntoDomain<T>,
    D::Domain: 'static,
{
    let leaf = Rc::new(leaf.into_domain());
    let mut level = Recursive(Rc::clone(&leaf) as Rc<dyn Domain<T>>);
    for chance in GOES_ON.into_iter().rev() {
        let (goes_on, leaf) = (inner(level).into_domain(), Rc::clone(&leaf));
        level = Recursive::new(move |source| {
            if source.flag(chance) {
                goes_on.draw(source)
            } else {
                leaf.draw(source)
            }
        });
    }
    level
}

/// A value whose branches are each told what they may be: how high a balanced tree still is, or
/// which keys are left. `branch` makes the domain for what it's told, `top` first, and draws each
/// branch inside from `inner(next)`. What it's told has to end it, as a height of 0 does. Rust has
/// no overloads, so this form of [`recursive`] has a name of its own.
///
/// # Panics
///
/// When it's drawn and goes 100 branches deep, as a rule that never ends would.
///
/// # Examples
///
/// ```
/// use proptastic::{SourceForm, domain, for_all, recursive_from};
///
/// #[derive(Debug, SourceForm)]
/// struct Tree {
///     height: u32,
///     branches: Vec<Tree>,
/// }
///
/// let trees = recursive_from(3, |height, inner| {
///     domain(move |source| Tree {
///         height,
///         branches: match height {
///             0 => vec![],
///             _ => vec![source.draw(inner(height - 1)), source.draw(inner(height - 1))],
///         },
///     })
/// });
/// for_all(trees)
///     .id("each_branch_is_one_lower")
///     .check(|tree| assert!(tree.branches.iter().all(|each| each.height + 1 == tree.height)));
/// ```
pub fn recursive_from<S, T, D, F>(top: S, branch: F) -> Recursive<T>
where
    S: Clone + Debug + 'static,
    T: 'static,
    D: IntoDomain<T>,
    D::Domain: 'static,
    F: Fn(S, Rc<dyn Fn(S) -> Recursive<T>>) -> D + 'static,
{
    let branch: Rc<Branch<S, T>> = Rc::new(move |told, inner| {
        let domain = branch(told, inner).into_domain();
        Rc::new(domain)
    });
    told(&branch, top, 0)
}

/// What a branch draws from, for what it's told and what tells the branches in it.
type Branch<S, T> = dyn Fn(S, Rc<dyn Fn(S) -> Recursive<T>>) -> Rc<dyn Domain<T>>;

/// The branch told `now`, `depth` branches inside the top.
fn told<S, T>(branch: &Rc<Branch<S, T>>, now: S, depth: usize) -> Recursive<T>
where
    S: Clone + Debug + 'static,
    T: 'static,
{
    if depth == DEEPEST {
        panic!(
            "proptastic: recursive_from() went {DEEPEST} branches deep, and was told {now:?} there: \
             draw a value with no branches once what it's told runs out"
        );
    }
    let branch = Rc::clone(branch);
    Recursive::new(move |source| {
        let within = Rc::clone(&branch);
        let inner = Rc::new(move |next| told(&within, next, depth + 1));
        branch(now.clone(), inner).draw(source)
    })
}

/// A value that may hold others like it, or a branch of one: made by [`recursive`] and
/// [`recursive_from`], which hand one to your closure for its branches.
pub struct Recursive<T>(Rc<dyn Domain<T>>);

impl<T> Clone for Recursive<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> Recursive<T> {
    fn new(draw: impl Fn(&mut Source) -> T + 'static) -> Self {
        Self(Rc::new(super::domain(draw)))
    }
}

impl<T> Domain<T> for Recursive<T> {
    fn draw(&self, source: &mut Source) -> T {
        let span = source.open(Label::Branch);
        let value = self.0.draw(source);
        source.close(span);
        value
    }
}

#[cfg(test)]
mod tests;
