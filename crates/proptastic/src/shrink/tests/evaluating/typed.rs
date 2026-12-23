//! Lambda terms drawn two ways, as a person would write them, and the choices that draw a given
//! one.

use proptastic_files::choices::Choices;

use super::draw::{read_as, replayed};
use super::stlc::{Term, Type};
use crate::{Arbitrary, Domain, Source, any, domain, integers, recursive_from};

/// How a property's term is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// Any term, by its type: the property's precondition rejects one that has no type.
    Any,
    /// Closed, well-typed terms only: a type first, then a term that has it.
    Valid,
}

/// The types as a person has them, whose `Arbitrary` draws the terms.
#[derive(Debug, Arbitrary)]
enum AnyType {
    Bool,
    Fun(Box<AnyType>, Box<AnyType>),
}

#[derive(Debug, Arbitrary)]
enum AnyTerm {
    Var(u32),
    Bool(bool),
    Abs(AnyType, Box<AnyTerm>),
    App(Box<AnyTerm>, Box<AnyTerm>),
}

impl From<AnyType> for Type {
    fn from(ty: AnyType) -> Self {
        match ty {
            AnyType::Bool => Type::Bool,
            AnyType::Fun(from, to) => Type::fun((*from).into(), (*to).into()),
        }
    }
}

impl From<AnyTerm> for Term {
    fn from(term: AnyTerm) -> Self {
        match term {
            // One past an `i32` is bound by nothing, as the most an `i32` holds isn't either.
            AnyTerm::Var(n) => Term::Var(n.try_into().unwrap_or(i32::MAX)),
            AnyTerm::Bool(b) => Term::Bool(b),
            AnyTerm::Abs(from, body) => Term::abs(from.into(), (*body).into()),
            AnyTerm::App(function, argument) => Term::app((*function).into(), (*argument).into()),
        }
    }
}

/// How many levels of functions a drawn type has at most, and how likely each goes on.
const TYPE_LEVELS: u32 = 3;
const TYPE_GROWS: f64 = 0.4;

/// How many applications inside one another a drawn term has at most.
const LEVELS: u32 = 4;

pub(super) fn terms(way: Way) -> Box<dyn Domain<Term>> {
    match way {
        Way::Any => Box::new(any::<AnyTerm>().map(Term::from)),
        Way::Valid => Box::new(domain(|source: &mut Source| {
            let ty = source.draw(valid_type());
            source.draw(valid_term(ty))
        })),
    }
}

/// A type, each branch told how many levels are left.
fn valid_type() -> impl Domain<Type> {
    recursive_from(TYPE_LEVELS, |levels, inner| {
        domain(move |source: &mut Source| {
            if levels == 0 || !source.flag(TYPE_GROWS) {
                return Type::Bool;
            }
            let from = source.draw(inner(levels - 1));
            Type::fun(from, source.draw(inner(levels - 1)))
        })
    })
}

/// What a term's top may be.
#[derive(PartialEq)]
enum Top {
    Var(i32),
    Bool(bool),
    Abs,
    App,
}

/// The tops a term of type `ty` may have where `around` are the binders' types, the simplest
/// first.
fn tops(around: &[Type], ty: &Type, levels: u32) -> Vec<Top> {
    let near = around.iter().rev().zip(0..);
    let vars = near
        .filter(|(bound, _)| *bound == ty)
        .map(|(_, n)| Top::Var(n));
    let made = match ty {
        Type::Bool => vec![Top::Bool(false), Top::Bool(true)],
        Type::Fun(..) => vec![Top::Abs],
    };
    let more = (levels > 0).then_some(Top::App);
    vars.chain(made).chain(more).collect()
}

/// A term of type `ty`, each branch told the binders' types around it, the type to have, and how
/// many levels are left.
fn valid_term(ty: Type) -> impl Domain<Term> {
    recursive_from((vec![], ty, LEVELS), |(around, ty, levels), inner| {
        domain(move |source: &mut Source| {
            let mut tops = tops(&around, &ty, levels);
            let at = source.draw(integers::<usize>().at_most(tops.len() - 1));
            match (tops.swap_remove(at), &ty) {
                (Top::Var(n), _) => Term::Var(n),
                (Top::Bool(b), _) => Term::Bool(b),
                (Top::Abs, Type::Fun(from, to)) => {
                    let within = [&around[..], &[(**from).clone()]].concat();
                    let body = source.draw(inner((within, (**to).clone(), levels)));
                    Term::abs((**from).clone(), body)
                }
                (Top::Abs, Type::Bool) => unreachable!("an abstraction is a function"),
                (Top::App, _) => {
                    let from = source.draw(valid_type());
                    let function = Type::fun(from.clone(), ty.clone());
                    let function = source.draw(inner((around.clone(), function, levels - 1)));
                    let argument = source.draw(inner((around.clone(), from, levels - 1)));
                    Term::app(function, argument)
                }
            }
        })
    })
}

/// The choices that draw `term` by `way`, if any do: there's one run of them at most.
pub(super) fn choices_of(way: Way, term: &Term) -> Option<Choices> {
    let mut spelled = Vec::new();
    match way {
        Way::Any => any_spelled(term, &mut spelled),
        Way::Valid => {
            let ty = term.type_in(&mut vec![])?;
            type_spelled(&ty, TYPE_LEVELS, &mut spelled)?;
            valid_spelled(term, (&mut vec![], &ty, LEVELS), &mut spelled)?;
        }
    }
    let (found, choices) = replayed(&terms(way), &read_as(&spelled))?;
    (found == *term).then_some(choices)
}

fn any_spelled(term: &Term, spelled: &mut Vec<u64>) {
    match term {
        Term::Var(n) => spelled.extend([0, u64::from(n.unsigned_abs())]),
        Term::Bool(b) => spelled.extend([1, u64::from(*b)]),
        Term::Abs(from, body) => {
            spelled.push(2);
            any_type_spelled(from, spelled);
            any_spelled(body, spelled);
        }
        Term::App(function, argument) => {
            spelled.push(3);
            any_spelled(function, spelled);
            any_spelled(argument, spelled);
        }
    }
}

fn any_type_spelled(ty: &Type, spelled: &mut Vec<u64>) {
    match ty {
        Type::Bool => spelled.push(0),
        Type::Fun(from, to) => {
            spelled.push(1);
            any_type_spelled(from, spelled);
            any_type_spelled(to, spelled);
        }
    }
}

/// Spells `ty`, or nothing where it has more levels than are drawn.
fn type_spelled(ty: &Type, levels: u32, spelled: &mut Vec<u64>) -> Option<()> {
    match ty {
        // At the last level there's no choice.
        Type::Bool => spelled.extend((levels > 0).then_some(0)),
        Type::Fun(from, to) => {
            let below = levels.checked_sub(1)?;
            spelled.push(1);
            type_spelled(from, below, spelled)?;
            type_spelled(to, below, spelled)?;
        }
    }
    Some(())
}

/// Spells `term`, whose type is `ty`, or nothing where it has more levels than are drawn.
fn valid_spelled(
    term: &Term,
    (around, ty, levels): (&mut Vec<Type>, &Type, u32),
    spelled: &mut Vec<u64>,
) -> Option<()> {
    let top = match term {
        Term::Var(n) => Top::Var(*n),
        Term::Bool(b) => Top::Bool(*b),
        Term::Abs(..) => Top::Abs,
        Term::App(..) => Top::App,
    };
    let at = tops(around, ty, levels)
        .iter()
        .position(|one| *one == top)?;
    spelled.push(at as u64);
    match (term, ty) {
        (Term::Abs(from, body), Type::Fun(_, to)) => {
            around.push(from.clone());
            let done = valid_spelled(body, (around, to, levels), spelled);
            around.pop();
            done
        }
        (Term::App(function, argument), _) => {
            let from = argument.type_in(around)?;
            type_spelled(&from, TYPE_LEVELS, spelled)?;
            let whole = Type::fun(from.clone(), ty.clone());
            valid_spelled(function, (around, &whole, levels - 1), spelled)?;
            valid_spelled(argument, (around, &from, levels - 1), spelled)
        }
        _ => Some(()),
    }
}
