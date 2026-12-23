//! System F with subtyping, its type variables and its term variables counted apart, each from the
//! nearest binder of its kind: its terms, their types and how one reduces, from textbook
//! definitions, each bug worked out from its name and the answer the paper prints.
//!
//! Finding a term's type moves and replaces type variables too, so a bug there is in the types as
//! well: some printed answers fail only then.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use proptastic_files::choices::Choices;

use super::benchmark::{Benchmark, Task};
use super::distance::{Labelled, Labels};
use super::fsub_drawn;
use super::typed::Way;
use crate::Domain;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Type {
    Top,
    /// How many type binders are between it and its own: below 0 only where a bug made it so.
    Var(i32),
    Arr(Rc<Type>, Rc<Type>),
    /// A bound, and a type under a variable that has it.
    All(Rc<Type>, Rc<Type>),
}

/// Shared parts, as the search builds many terms.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Term {
    /// How many term binders are between it and its own.
    Var(i32),
    Abs(Type, Rc<Term>),
    App(Rc<Term>, Rc<Term>),
    TAbs(Type, Rc<Term>),
    TApp(Rc<Term>, Type),
}

impl Type {
    pub(super) fn arr(from: Type, to: Type) -> Self {
        Type::Arr(Rc::new(from), Rc::new(to))
    }

    pub(super) fn all(bound: Type, body: Type) -> Self {
        Type::All(Rc::new(bound), Rc::new(body))
    }

    pub(super) fn size(&self) -> usize {
        match self {
            Type::Top => 0,
            Type::Var(n) => 1 + n.unsigned_abs() as usize,
            Type::Arr(one, other) | Type::All(one, other) => 1 + one.size() + other.size(),
        }
    }

    /// Whether each of its variables is bound by one of the `binders` around it, or in it.
    fn is_closed(&self, binders: usize) -> bool {
        match self {
            Type::Top => true,
            Type::Var(n) => usize::try_from(*n).is_ok_and(|n| n < binders),
            Type::Arr(from, to) => from.is_closed(binders) && to.is_closed(binders),
            Type::All(bound, body) => bound.is_closed(binders) && body.is_closed(binders + 1),
        }
    }
}

impl Term {
    pub(super) fn abs(from: Type, body: Term) -> Self {
        Term::Abs(from, Rc::new(body))
    }

    pub(super) fn app(function: Term, argument: Term) -> Self {
        Term::App(Rc::new(function), Rc::new(argument))
    }

    pub(super) fn tabs(bound: Type, body: Term) -> Self {
        Term::TAbs(bound, Rc::new(body))
    }

    pub(super) fn tapp(function: Term, argument: Type) -> Self {
        Term::TApp(Rc::new(function), argument)
    }

    /// 1 for each part that has parts, and each number, as a tree's size.
    fn size(&self) -> usize {
        match self {
            Term::Var(n) => 1 + n.unsigned_abs() as usize,
            Term::Abs(ty, term) | Term::TAbs(ty, term) | Term::TApp(term, ty) => {
                1 + ty.size() + term.size()
            }
            Term::App(function, argument) => 1 + function.size() + argument.size(),
        }
    }
}

/// `ty` with each variable bound `from` type binders out or further moved one more.
pub(super) fn tshift(bug: &str, from: i32, ty: &Type) -> Type {
    match ty {
        Type::Top => Type::Top,
        Type::Var(n) => {
            let moves = match bug {
                "tshift_tvar_all" => true,
                "tshift_tvar_no_incr" => false,
                _ => *n >= from,
            };
            Type::Var(n + i32::from(moves))
        }
        Type::Arr(one, other) => Type::arr(tshift(bug, from, one), tshift(bug, from, other)),
        Type::All(bound, body) => {
            let within = from + i32::from(bug != "tshift_all_no_incr");
            Type::all(tshift(bug, from, bound), tshift(bug, within, body))
        }
    }
}

/// `ty` with `with` in place of the variable `at`, whose binder goes.
pub(super) fn tsubst(bug: &str, at: i32, with: &Type, ty: &Type) -> Type {
    match ty {
        Type::Top => Type::Top,
        Type::Var(n) if *n == at => with.clone(),
        Type::Var(n) => {
            let moves = match bug {
                "tsubst_tvar_flip" => *n < at,
                "tsubst_tvar_no_shift" => false,
                "tsubst_tvar_over_shift" => true,
                _ => *n > at,
            };
            Type::Var(n - i32::from(moves))
        }
        Type::Arr(one, other) => {
            Type::arr(tsubst(bug, at, with, one), tsubst(bug, at, with, other))
        }
        Type::All(bound, body) => {
            let within = match bug {
                "tsubst_all_no_tshift" => with.clone(),
                _ => tshift(bug, 0, with),
            };
            Type::all(
                tsubst(bug, at, with, bound),
                tsubst(bug, at + 1, &within, body),
            )
        }
    }
}

/// `term` with each term variable bound `from` term binders out or further moved one more.
fn shift(bug: &str, from: i32, term: &Term) -> Term {
    match term {
        Term::Var(n) => {
            let moves = match bug {
                "shift_var_all" => true,
                "shift_var_no_incr" => false,
                _ => *n >= from,
            };
            Term::Var(n + i32::from(moves))
        }
        Term::Abs(ty, body) => {
            let within = from + i32::from(bug != "shift_abs_no_incr");
            Term::abs(ty.clone(), shift(bug, within, body))
        }
        Term::App(one, other) => Term::app(shift(bug, from, one), shift(bug, from, other)),
        Term::TAbs(bound, body) => Term::tabs(bound.clone(), shift(bug, from, body)),
        Term::TApp(function, ty) => Term::tapp(shift(bug, from, function), ty.clone()),
    }
}

/// `term` with each type variable bound `from` type binders out or further moved one more.
fn shift_typ(bug: &str, from: i32, term: &Term) -> Term {
    match term {
        Term::Var(n) => Term::Var(*n),
        Term::Abs(ty, body) => Term::abs(tshift(bug, from, ty), shift_typ(bug, from, body)),
        Term::App(one, other) => Term::app(shift_typ(bug, from, one), shift_typ(bug, from, other)),
        Term::TAbs(bound, body) => {
            let within = from + i32::from(bug != "shift_typ_tabs_no_incr");
            Term::tabs(tshift(bug, from, bound), shift_typ(bug, within, body))
        }
        Term::TApp(function, ty) => {
            Term::tapp(shift_typ(bug, from, function), tshift(bug, from, ty))
        }
    }
}

/// `term` with `with` in place of the term variable `at`, whose binder goes.
fn subst(bug: &str, at: i32, with: &Term, term: &Term) -> Term {
    match term {
        Term::Var(n) if *n == at => with.clone(),
        Term::Var(n) => {
            let moves = match bug {
                "subst_var_flip" => *n < at,
                "subst_var_no_decr" => false,
                _ => *n > at,
            };
            Term::Var(n - i32::from(moves))
        }
        Term::Abs(ty, body) => {
            let shifted = match bug {
                "subst_abs_no_shift" => with.clone(),
                _ => shift(bug, 0, with),
            };
            let within = at + i32::from(bug != "subst_abs_no_incr");
            Term::abs(ty.clone(), subst(bug, within, &shifted, body))
        }
        Term::App(one, other) => Term::app(subst(bug, at, with, one), subst(bug, at, with, other)),
        Term::TAbs(bound, body) => {
            let shifted = match bug {
                "subst_tabs_no_shift" => with.clone(),
                _ => shift_typ(bug, 0, with),
            };
            Term::tabs(bound.clone(), subst(bug, at, &shifted, body))
        }
        Term::TApp(function, ty) => Term::tapp(subst(bug, at, with, function), ty.clone()),
    }
}

/// `term` with `with` in place of the type variable `at`, whose binder goes.
fn subst_typ(bug: &str, at: i32, with: &Type, term: &Term) -> Term {
    match term {
        Term::Var(n) => Term::Var(*n),
        Term::Abs(ty, body) => Term::abs(tsubst(bug, at, with, ty), subst_typ(bug, at, with, body)),
        Term::App(one, other) => Term::app(
            subst_typ(bug, at, with, one),
            subst_typ(bug, at, with, other),
        ),
        Term::TAbs(bound, body) => {
            let shifted = match bug {
                "subst_typ_tabs_no_shift" => with.clone(),
                _ => tshift(bug, 0, with),
            };
            let within = at + i32::from(bug != "subst_typ_tabs_no_incr");
            Term::tabs(
                tsubst(bug, at, with, bound),
                subst_typ(bug, within, &shifted, body),
            )
        }
        Term::TApp(function, ty) => Term::tapp(
            subst_typ(bug, at, with, function),
            tsubst(bug, at, with, ty),
        ),
    }
}

/// One step: the leftmost, outermost application of an abstraction, under binders too, as the
/// printed answers need.
fn step(bug: &str, term: &Term) -> Option<Term> {
    match term {
        Term::Var(_) => None,
        Term::Abs(ty, body) => Some(Term::abs(ty.clone(), step(bug, body)?)),
        Term::TAbs(bound, body) => Some(Term::tabs(bound.clone(), step(bug, body)?)),
        Term::App(function, argument) => {
            if let Term::Abs(_, body) = &**function {
                return Some(subst(bug, 0, argument, body));
            }
            let left = step(bug, function).map(|next| Term::App(Rc::new(next), argument.clone()));
            left.or_else(|| Some(Term::App(function.clone(), Rc::new(step(bug, argument)?))))
        }
        Term::TApp(function, ty) => {
            if let Term::TAbs(_, body) = &**function {
                return Some(subst_typ(bug, 0, ty, body));
            }
            Some(Term::tapp(step(bug, function)?, ty.clone()))
        }
    }
}

/// How many comparisons a subtyping takes before it's refused: a bug can make a variable its own
/// bound, which never ends.
const COMPARISONS: u32 = 1_000;

/// The binders around a term, the nearest last, and the bug in moving their types.
#[derive(Clone, Debug)]
pub(super) struct Around<'a> {
    bug: &'a str,
    /// Each type variable's bound, as it was outside its binder.
    pub bounds: Vec<Type>,
    /// Each term variable's type, as it is here.
    pub vars: Vec<Type>,
}

impl<'a> Around<'a> {
    pub(super) fn nothing(bug: &'a str) -> Self {
        Self {
            bug,
            bounds: vec![],
            vars: vec![],
        }
    }

    pub(super) fn with_var(&self, ty: &Type) -> Self {
        let mut within = self.clone();
        within.vars.push(ty.clone());
        within
    }

    pub(super) fn with_bound(&self, bound: &Type) -> Self {
        let mut within = self.clone();
        within.bounds.push(bound.clone());
        let vars = within.vars.iter_mut();
        vars.for_each(|ty| *ty = tshift(self.bug, 0, ty));
        within
    }

    fn bound(&self, n: i32) -> Option<Type> {
        let out = usize::try_from(n).ok()?;
        let bound = self.bounds.iter().rev().nth(out)?.clone();
        Some((0..=n).fold(bound, |ty, _| tshift(self.bug, 0, &ty)))
    }

    pub(super) fn is_below(&self, one: &Type, other: &Type) -> bool {
        self.below(one, other, &mut COMPARISONS.clone())
    }

    /// Whether `one` is a subtype of `other`: the full rule, which lets the bounds of two `All`s
    /// differ. The printed answers are the smallest under the kernel rule too.
    fn below(&self, one: &Type, other: &Type, left: &mut u32) -> bool {
        let Some(less) = left.checked_sub(1) else {
            return false;
        };
        *left = less;
        match (one, other) {
            (_, Type::Top) => true,
            (Type::Var(n), Type::Var(m)) if n == m => true,
            (Type::Var(n), _) => self
                .bound(*n)
                .is_some_and(|bound| self.below(&bound, other, left)),
            (Type::Arr(from, to), Type::Arr(other_from, other_to)) => {
                self.below(other_from, from, left) && self.below(to, other_to, left)
            }
            (Type::All(bound, body), Type::All(other_bound, other_body)) => {
                self.below(other_bound, bound, left)
                    && self.with_bound(other_bound).below(body, other_body, left)
            }
            _ => false,
        }
    }

    /// `ty`, or the first of its bounds that isn't a variable.
    pub(super) fn exposed(&self, ty: Type) -> Option<Type> {
        let bounds = std::iter::successors(Some(ty), |ty| match ty {
            Type::Var(n) => self.bound(*n),
            _ => None,
        });
        let steps = self.bounds.len() + 1;
        bounds.take(steps).find(|ty| !matches!(ty, Type::Var(_)))
    }

    /// The least type `term` has here.
    pub(super) fn type_of(&self, term: &Term) -> Option<Type> {
        let binders = self.bounds.len();
        match term {
            Term::Var(n) => {
                let out = usize::try_from(*n).ok()?;
                self.vars.iter().rev().nth(out).cloned()
            }
            Term::Abs(ty, body) if ty.is_closed(binders) => {
                let to = self.with_var(ty).type_of(body)?;
                Some(Type::arr(ty.clone(), to))
            }
            Term::TAbs(bound, body) if bound.is_closed(binders) => {
                let body = self.with_bound(bound).type_of(body)?;
                Some(Type::all(bound.clone(), body))
            }
            Term::App(function, argument) => {
                let Type::Arr(from, to) = self.exposed(self.type_of(function)?)? else {
                    return None;
                };
                let argument = self.type_of(argument)?;
                self.is_below(&argument, &from).then(|| (*to).clone())
            }
            Term::TApp(function, ty) if ty.is_closed(binders) => {
                let Type::All(bound, body) = self.exposed(self.type_of(function)?)? else {
                    return None;
                };
                self.is_below(ty, &bound)
                    .then(|| tsubst(self.bug, 0, ty, &body))
            }
            Term::Abs(..) | Term::TAbs(..) | Term::TApp(..) => None,
        }
    }
}

/// The most steps `MultiPreserve` takes, and the largest term it takes another from: a step can
/// double a term.
const STEPS: usize = 40;
const LARGEST: usize = 1_000;

pub(super) struct Fsub;

impl Benchmark for Fsub {
    type Input = Term;
    type Way = Way;
    type Known = Terms;
    const EVERYDAY: usize = 2;

    fn name(&self) -> &'static str {
        "fsub"
    }

    fn tasks(&self) -> Vec<Task<Term>> {
        let lines = include_str!("fsub.txt").lines();
        lines.map(|line| Task::read(line, Term::read)).collect()
    }

    fn inputs(&'static self, way: Way, _: &Task<Term>) -> Box<dyn Domain<Term>> {
        fsub_drawn::terms(way)
    }

    fn choices_of(&'static self, way: Way, _: &Task<Term>, term: &Term) -> Option<Choices> {
        fsub_drawn::choices_of(way, term)
    }

    /// Whether the program, its bug planted, finds a type for `term`.
    fn valid(&self, task: &Task<Term>, term: &Term) -> bool {
        Around::nothing(task.bug).type_of(term).is_some()
    }

    /// Reducing a term leaves it a type below its own: by one step, or by as many as there are.
    fn holds(&self, task: &Task<Term>, term: &Term) -> bool {
        let steps = match task.property {
            "SinglePreserve" => 1,
            "MultiPreserve" => STEPS,
            other => panic!("no property is {other}"),
        };
        let mut reduced = term.clone();
        for _ in 0..steps {
            let next = (reduced.size() <= LARGEST).then(|| step(task.bug, &reduced));
            let Some(next) = next.flatten() else { break };
            reduced = next;
        }
        let around = Around::nothing(task.bug);
        let types = around.type_of(&reduced).zip(around.type_of(term));
        types.is_some_and(|(after, before)| around.is_below(&after, &before))
    }

    fn size(&self, term: &Term) -> usize {
        term.size()
    }

    fn smallest(&self, task: &Task<Term>, most: usize, known: &mut Terms) -> Option<Vec<Term>> {
        (0..=most).find_map(|size| {
            let terms = known.of((0, 0), size);
            let failing = terms
                .iter()
                .filter(|term| self.valid(task, term) && !self.holds(task, term));
            let failures: Vec<Term> = failing.cloned().collect();
            (!failures.is_empty()).then_some(failures)
        })
    }

    fn ours(&self, task: &Task<Term>) -> Vec<Term> {
        let lines = include_str!("fsub-ties.txt").lines();
        let all = lines.map(|line| Task::read(line, Term::read));
        all.filter(|one| (one.property, one.bug) == (task.property, task.bug))
            .filter_map(|one| one.printed)
            .collect()
    }
}

/// How many type binders and term binders are around a term.
type Binders = (i32, i32);

/// Every type and term of each size under each number of binders, kept, as larger ones hold them.
#[derive(Default)]
pub(super) struct Terms {
    types: HashMap<(i32, usize), Rc<Vec<Type>>>,
    terms: HashMap<(Binders, usize), Rc<Vec<Term>>>,
}

impl Terms {
    pub(super) fn types(&mut self, binders: i32, size: usize) -> Rc<Vec<Type>> {
        if let Some(known) = self.types.get(&(binders, size)) {
            return known.clone();
        }
        let vars = (0..binders).map(Type::Var);
        let mut types: Vec<Type> = vars.chain([Type::Top]).collect();
        types.retain(|ty| ty.size() == size);
        for part in 0..size {
            let (ones, rest) = (self.types(binders, part), size - 1 - part);
            let (to, bodies) = (self.types(binders, rest), self.types(binders + 1, rest));
            types.extend(pairs(&ones, &to, Type::arr));
            types.extend(pairs(&ones, &bodies, Type::all));
        }
        let types = Rc::new(types);
        self.types.insert((binders, size), Rc::clone(&types));
        types
    }

    /// All but the ones that apply a term abstraction to a type or a type abstraction to a term,
    /// which never have a type.
    fn of(&mut self, (tys, vars): Binders, size: usize) -> Rc<Vec<Term>> {
        if let Some(known) = self.terms.get(&((tys, vars), size)) {
            return known.clone();
        }
        let mut terms: Vec<Term> = (0..vars).map(Term::Var).collect();
        terms.retain(|term| term.size() == size);
        for part in 0..size {
            let (types, rest) = (self.types(tys, part), size - 1 - part);
            terms.extend(pairs(&types, &self.of((tys, vars + 1), rest), Term::abs));
            terms.extend(pairs(&types, &self.of((tys + 1, vars), rest), Term::tabs));
            let functions = self.of((tys, vars), rest);
            let to_types = functions
                .iter()
                .filter(|term| !matches!(term, Term::Abs(..)));
            let to_types: Vec<Term> = to_types.cloned().collect();
            terms.extend(pairs(&to_types, &types, Term::tapp));
            let to_terms = functions
                .iter()
                .filter(|term| !matches!(term, Term::TAbs(..)));
            let to_terms: Vec<Term> = to_terms.cloned().collect();
            terms.extend(pairs(&to_terms, &self.of((tys, vars), part), Term::app));
        }
        let terms = Rc::new(terms);
        self.terms.insert(((tys, vars), size), Rc::clone(&terms));
        terms
    }
}

/// What `make` makes of each of `ones` with each of `others`.
fn pairs<A: Clone, B: Clone, C>(
    ones: &[A],
    others: &[B],
    make: fn(A, B) -> C,
) -> impl Iterator<Item = C> {
    let with = move |one: &A| -> Vec<C> {
        let each = others.iter().cloned();
        each.map(|other| make(one.clone(), other)).collect()
    };
    ones.iter().flat_map(with)
}

impl Labels for Type {
    fn label(&self, all: &mut Labelled) {
        let word = match self {
            Type::Top => "Top",
            Type::Var(_) => "TVar",
            Type::Arr(..) => "Arr",
            Type::All(..) => "All",
        };
        all.word(word, |all| match self {
            Type::Top => (),
            Type::Var(n) => all.number(*n),
            Type::Arr(one, other) | Type::All(one, other) => {
                one.label(all);
                other.label(all);
            }
        });
    }
}

impl Labels for Term {
    fn label(&self, all: &mut Labelled) {
        match self {
            Term::Var(n) => all.word("Var", |all| all.number(*n)),
            Term::Abs(ty, body) => all.word("Abs", |all| {
                ty.label(all);
                body.label(all);
            }),
            Term::App(function, argument) => all.word("App", |all| {
                function.label(all);
                argument.label(all);
            }),
            Term::TAbs(bound, body) => all.word("TAbs", |all| {
                bound.label(all);
                body.label(all);
            }),
            Term::TApp(function, ty) => all.word("TApp", |all| {
                function.label(all);
                ty.label(all);
            }),
        }
    }
}

/// As the paper prints one: `(All Top (TVar 0))`.
impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Top => f.write_str("Top"),
            Type::Var(n) => write!(f, "(TVar {n})"),
            Type::Arr(from, to) => write!(f, "(Arr {from} {to})"),
            Type::All(bound, body) => write!(f, "(All {bound} {body})"),
        }
    }
}

/// As the paper prints one: `(TApp (TAbs Top (Abs (TVar 0) (Var 0))) Top)`.
impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Term::Var(n) => write!(f, "(Var {n})"),
            Term::Abs(ty, body) => write!(f, "(Abs {ty} {body})"),
            Term::App(function, argument) => write!(f, "(App {function} {argument})"),
            Term::TAbs(bound, body) => write!(f, "(TAbs {bound} {body})"),
            Term::TApp(function, ty) => write!(f, "(TApp {function} {ty})"),
        }
    }
}

impl fmt::Debug for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl fmt::Debug for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl Term {
    /// The term the paper prints as `text`: its brackets only group, as each word takes a set
    /// number of parts.
    fn read(text: &str) -> Self {
        let mut words = text.split(['(', ')', ' ']).filter(|word| !word.is_empty());
        let term = read_term(&mut words);
        assert_eq!(words.next(), None, "{text}");
        term
    }
}

fn read_term<'a>(words: &mut impl Iterator<Item = &'a str>) -> Term {
    match words.next().unwrap() {
        "Var" => Term::Var(words.next().unwrap().parse().unwrap()),
        "Abs" => {
            let from = read_type(words);
            Term::abs(from, read_term(words))
        }
        "App" => {
            let function = read_term(words);
            Term::app(function, read_term(words))
        }
        "TAbs" => {
            let bound = read_type(words);
            Term::tabs(bound, read_term(words))
        }
        "TApp" => {
            let function = read_term(words);
            Term::tapp(function, read_type(words))
        }
        other => panic!("no term is {other}"),
    }
}

fn read_type<'a>(words: &mut impl Iterator<Item = &'a str>) -> Type {
    match words.next().unwrap() {
        "Top" => Type::Top,
        "TVar" => Type::Var(words.next().unwrap().parse().unwrap()),
        "Arr" => {
            let from = read_type(words);
            Type::arr(from, read_type(words))
        }
        "All" => {
            let bound = read_type(words);
            Type::all(bound, read_type(words))
        }
        other => panic!("no type is {other}"),
    }
}
