//! The simply typed lambda calculus with booleans, its variables counted from the nearest
//! binder: its terms, their types and how one reduces, from textbook definitions, each bug worked
//! out from its name and the answer the paper prints.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use proptastic_files::choices::Choices;

use super::benchmark::{Benchmark, Task};
use super::distance::{Labelled, Labels};
use super::typed::{self, Way};
use crate::Domain;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Type {
    Bool,
    Fun(Rc<Type>, Rc<Type>),
}

/// Shared parts, as the search builds many terms.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Term {
    /// How many binders are between it and its own: below 0 only where a bug made it so.
    Var(i32),
    Bool(bool),
    Abs(Type, Rc<Term>),
    App(Rc<Term>, Rc<Term>),
}

impl Type {
    pub(super) fn fun(from: Type, to: Type) -> Self {
        Type::Fun(Rc::new(from), Rc::new(to))
    }

    fn size(&self) -> usize {
        match self {
            Type::Bool => 0,
            Type::Fun(from, to) => 1 + from.size() + to.size(),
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

    /// 1 for each part that has parts, and each number, as a tree's size.
    fn size(&self) -> usize {
        match self {
            Term::Var(n) => 1 + n.unsigned_abs() as usize,
            Term::Bool(b) => 1 + usize::from(*b),
            Term::Abs(from, body) => 1 + from.size() + body.size(),
            Term::App(function, argument) => 1 + function.size() + argument.size(),
        }
    }

    /// Its type where `around` are the types of the binders around it, the nearest last.
    pub(super) fn type_in(&self, around: &mut Vec<Type>) -> Option<Type> {
        match self {
            Term::Var(n) => {
                let out = usize::try_from(*n).ok()?;
                around.iter().rev().nth(out).cloned()
            }
            Term::Bool(_) => Some(Type::Bool),
            Term::Abs(from, body) => {
                around.push(from.clone());
                let to = body.type_in(around);
                around.pop();
                Some(Type::fun(from.clone(), to?))
            }
            Term::App(function, argument) => {
                let Type::Fun(from, to) = function.type_in(around)? else {
                    return None;
                };
                (argument.type_in(around)? == *from).then(|| (*to).clone())
            }
        }
    }
}

/// `term` with each variable bound `from` binders out or further moved `by` more.
fn shift(bug: &str, (from, by): (i32, i32), term: &Term) -> Term {
    match term {
        Term::Var(n) => {
            let stays = match bug {
                "shift_var_none" => true,
                "shift_var_all" => false,
                "shift_var_leq" => *n <= from,
                _ => *n < from,
            };
            Term::Var(if stays { *n } else { n + by })
        }
        Term::Bool(b) => Term::Bool(*b),
        Term::Abs(ty, body) => {
            let within = if bug == "shift_abs_no_incr" {
                from
            } else {
                from + 1
            };
            Term::abs(ty.clone(), shift(bug, (within, by), body))
        }
        Term::App(function, argument) => Term::app(
            shift(bug, (from, by), function),
            shift(bug, (from, by), argument),
        ),
    }
}

/// `term` with `with` in place of the variable `at`.
fn subst(bug: &str, at: i32, with: &Term, term: &Term) -> Term {
    match term {
        Term::Var(n) => {
            let is_it = match bug {
                "subst_var_all" => true,
                "subst_var_none" => false,
                _ => *n == at,
            };
            if is_it { with.clone() } else { Term::Var(*n) }
        }
        Term::Bool(b) => Term::Bool(*b),
        Term::Abs(ty, body) => {
            let shifted = match bug {
                "subst_abs_no_shift" => with.clone(),
                _ => shift(bug, (0, 1), with),
            };
            let within = if bug == "subst_abs_no_incr" {
                at
            } else {
                at + 1
            };
            Term::abs(ty.clone(), subst(bug, within, &shifted, body))
        }
        Term::App(function, argument) => Term::app(
            subst(bug, at, with, function),
            subst(bug, at, with, argument),
        ),
    }
}

/// An abstraction's `body` given `argument`: moved in under the binder, put in, and the whole
/// moved back out, as the binder goes.
fn applied(bug: &str, body: &Term, argument: &Term) -> Term {
    match bug {
        // Neither move: the printed answer passes where only the first is left out.
        "substTop_no_shift" => subst(bug, 0, argument, body),
        "substTop_no_shift_back" => subst(bug, 0, &shift(bug, (0, 1), argument), body),
        _ => {
            let put = subst(bug, 0, &shift(bug, (0, 1), argument), body);
            shift(bug, (0, -1), &put)
        }
    }
}

/// One step: the leftmost, outermost application of an abstraction, under binders too, as the
/// printed answers need.
fn step(bug: &str, term: &Term) -> Option<Term> {
    match term {
        Term::Var(_) | Term::Bool(_) => None,
        Term::Abs(ty, body) => Some(Term::abs(ty.clone(), step(bug, body)?)),
        Term::App(function, argument) => {
            if let Term::Abs(_, body) = &**function {
                return Some(applied(bug, body, argument));
            }
            let left = step(bug, function).map(|next| Term::App(Rc::new(next), argument.clone()));
            left.or_else(|| Some(Term::App(function.clone(), Rc::new(step(bug, argument)?))))
        }
    }
}

/// The most steps `MultiPreserve` takes, and the largest term it takes another from: a step can
/// double a term.
const STEPS: usize = 40;
const LARGEST: usize = 1_000;

pub(super) struct Stlc;

impl Benchmark for Stlc {
    type Input = Term;
    type Way = Way;
    type Known = Terms;
    const EVERYDAY: usize = 1;
    const EVERYDAY_TRIES: u32 = 20_000;

    fn name(&self) -> &'static str {
        "stlc"
    }

    fn tasks(&self) -> Vec<Task<Term>> {
        let lines = include_str!("stlc.txt").lines();
        lines.map(|line| Task::read(line, Term::read)).collect()
    }

    fn inputs(&'static self, way: Way, _: &Task<Term>) -> Box<dyn Domain<Term>> {
        typed::terms(way)
    }

    fn choices_of(&'static self, way: Way, _: &Task<Term>, term: &Term) -> Option<Choices> {
        typed::choices_of(way, term)
    }

    fn valid(&self, _: &Task<Term>, term: &Term) -> bool {
        term.type_in(&mut vec![]).is_some()
    }

    /// Reducing a term keeps its type: by one step, or by as many as there are.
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
        reduced.type_in(&mut vec![]) == term.type_in(&mut vec![])
    }

    fn size(&self, term: &Term) -> usize {
        term.size()
    }

    fn smallest(&self, task: &Task<Term>, most: usize, known: &mut Terms) -> Option<Vec<Term>> {
        (0..=most).find_map(|size| {
            let mut failures = known.of(0, size).to_vec();
            failures.retain(|term| self.valid(task, term) && !self.holds(task, term));
            (!failures.is_empty()).then_some(failures)
        })
    }
}

/// Every term of each size under each number of binders, kept, as larger ones hold them.
#[derive(Default)]
pub(super) struct Terms(HashMap<(i32, usize), Rc<Vec<Term>>>);

impl Terms {
    fn of(&mut self, binders: i32, size: usize) -> Rc<Vec<Term>> {
        if let Some(known) = self.0.get(&(binders, size)) {
            return known.clone();
        }
        let mut terms: Vec<Term> = (0..binders).map(Term::Var).collect();
        terms.extend([false, true].map(Term::Bool));
        terms.retain(|term| term.size() == size);
        for part in 0..size {
            for from in types(part) {
                let bodies = self.of(binders + 1, size - 1 - part);
                let each = bodies.iter().cloned();
                terms.extend(each.map(|body| Term::abs(from.clone(), body)));
            }
            let functions = self.of(binders, part);
            let arguments = self.of(binders, size - 1 - part);
            for function in functions.iter() {
                let each = arguments.iter().cloned();
                terms.extend(each.map(|argument| Term::app(function.clone(), argument)));
            }
        }
        let terms = Rc::new(terms);
        self.0.insert((binders, size), Rc::clone(&terms));
        terms
    }
}

/// Every type of `size`.
fn types(size: usize) -> Vec<Type> {
    let Some(parts) = size.checked_sub(1) else {
        return vec![Type::Bool];
    };
    let split = |part: usize| {
        let to = types(parts - part);
        types(part).into_iter().flat_map(move |from| {
            to.clone()
                .into_iter()
                .map(move |to| Type::fun(from.clone(), to))
        })
    };
    (0..=parts).flat_map(split).collect()
}

impl Labels for Type {
    fn label(&self, all: &mut Labelled) {
        match self {
            Type::Bool => all.word("TBool", |_| ()),
            Type::Fun(from, to) => all.word("TFun", |all| {
                from.label(all);
                to.label(all);
            }),
        }
    }
}

impl Labels for Term {
    fn label(&self, all: &mut Labelled) {
        match self {
            Term::Var(n) => all.word("Var", |all| all.number(*n)),
            Term::Bool(b) => all.word("Bool", |all| all.number(i32::from(*b))),
            Term::Abs(from, body) => all.word("Abs", |all| {
                from.label(all);
                body.label(all);
            }),
            Term::App(function, argument) => all.word("App", |all| {
                function.label(all);
                argument.label(all);
            }),
        }
    }
}

/// As the paper prints one: `(TFun (TBool) (TBool))`.
impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Bool => f.write_str("(TBool)"),
            Type::Fun(from, to) => write!(f, "(TFun {from} {to})"),
        }
    }
}

/// As the paper prints one: `(App (Abs (TBool) (Var 0)) (Bool #f))`.
impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Term::Var(n) => write!(f, "(Var {n})"),
            Term::Bool(b) => write!(f, "(Bool #{})", if *b { 't' } else { 'f' }),
            Term::Abs(from, body) => write!(f, "(Abs {from} {body})"),
            Term::App(function, argument) => write!(f, "(App {function} {argument})"),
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
        "Bool" => Term::Bool(words.next() == Some("#t")),
        "Abs" => {
            let from = read_type(words);
            Term::abs(from, read_term(words))
        }
        "App" => {
            let function = read_term(words);
            Term::app(function, read_term(words))
        }
        other => panic!("no term is {other}"),
    }
}

fn read_type<'a>(words: &mut impl Iterator<Item = &'a str>) -> Type {
    match words.next().unwrap() {
        "TBool" => Type::Bool,
        "TFun" => {
            let from = read_type(words);
            Type::fun(from, read_type(words))
        }
        other => panic!("no type is {other}"),
    }
}
