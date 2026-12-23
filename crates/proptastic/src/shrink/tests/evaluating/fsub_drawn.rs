//! System F terms drawn two ways, as a person would write them, and the simplest choices that
//! draw a given one.

use proptastic_files::choices::Choices;

use super::draw::{read_as, replayed};
use super::fsub::{Around, Term, Terms, Type, tshift, tsubst};
use super::typed::Way;
use crate::{Arbitrary, Domain, Source, any, domain, integers, recursive_from};

/// The types as a person has them, whose `Arbitrary` draws the terms.
#[derive(Debug, Arbitrary)]
enum AnyType {
    Top,
    Var(u32),
    Arr(Box<AnyType>, Box<AnyType>),
    All(Box<AnyType>, Box<AnyType>),
}

#[derive(Debug, Arbitrary)]
enum AnyTerm {
    Var(u32),
    Abs(AnyType, Box<AnyTerm>),
    App(Box<AnyTerm>, Box<AnyTerm>),
    TAbs(AnyType, Box<AnyTerm>),
    TApp(Box<AnyTerm>, AnyType),
}

/// One past an `i32` is bound by nothing, as the most an `i32` holds isn't either.
fn index(n: u32) -> i32 {
    n.try_into().unwrap_or(i32::MAX)
}

impl From<AnyType> for Type {
    fn from(ty: AnyType) -> Self {
        match ty {
            AnyType::Top => Type::Top,
            AnyType::Var(n) => Type::Var(index(n)),
            AnyType::Arr(from, to) => Type::arr((*from).into(), (*to).into()),
            AnyType::All(bound, body) => Type::all((*bound).into(), (*body).into()),
        }
    }
}

impl From<AnyTerm> for Term {
    fn from(term: AnyTerm) -> Self {
        match term {
            AnyTerm::Var(n) => Term::Var(index(n)),
            AnyTerm::Abs(from, body) => Term::abs(from.into(), (*body).into()),
            AnyTerm::App(function, argument) => Term::app((*function).into(), (*argument).into()),
            AnyTerm::TAbs(bound, body) => Term::tabs(bound.into(), (*body).into()),
            AnyTerm::TApp(function, ty) => Term::tapp((*function).into(), ty.into()),
        }
    }
}

/// How many levels a drawn type has below its top at most.
const TYPE_LEVELS: u32 = 2;

/// How many levels a drawn term has at most, counting applications, and abstractions where any
/// term will do: a function's own are as many as its type has.
const LEVELS: u32 = 5;

pub(super) fn terms(way: Way) -> Box<dyn Domain<Term>> {
    match way {
        Way::Any => Box::new(any::<AnyTerm>().map(Term::from)),
        Way::Valid => Box::new(domain(|source: &mut Source| {
            let around = Around::nothing("");
            let ty = wanted_type(source, &around);
            source.draw(valid_term(around, ty))
        })),
    }
}

/// One of `options`, the simplest first: no choice where there's one.
fn pick<T>(source: &mut Source, mut options: Vec<T>) -> T {
    let most = options.len() - 1;
    let at = if most == 0 {
        0
    } else {
        source.draw(integers::<usize>().at_most(most))
    };
    options.swap_remove(at)
}

/// What a type's top may be.
#[derive(Clone, Copy, PartialEq)]
enum TypeTop {
    Top,
    Var(i32),
    Arr,
    All,
}

fn type_tops(binders: i32, levels: u32) -> Vec<TypeTop> {
    let ends = [TypeTop::Top].into_iter();
    let ends = ends.chain((0..binders).map(TypeTop::Var));
    let more = (levels > 0).then_some([TypeTop::Arr, TypeTop::All]);
    ends.chain(more.into_iter().flatten()).collect()
}

/// A type whose variables are all among the `binders` around it, each branch told how many there are
/// and how many levels are left.
fn valid_type(binders: usize) -> impl Domain<Type> {
    recursive_from((binders as i32, TYPE_LEVELS), |(binders, levels), inner| {
        domain(
            move |source: &mut Source| match pick(source, type_tops(binders, levels)) {
                TypeTop::Top => Type::Top,
                TypeTop::Var(n) => Type::Var(n),
                TypeTop::Arr => {
                    let from = source.draw(inner((binders, levels - 1)));
                    Type::arr(from, source.draw(inner((binders, levels - 1))))
                }
                TypeTop::All => {
                    let bound = source.draw(inner((binders, levels - 1)));
                    Type::all(bound, source.draw(inner((binders + 1, levels - 1))))
                }
            },
        )
    })
}

/// A type to ask for a term of: the widest in place of one that no term has, as nothing makes a
/// term of a type variable's type but another variable.
fn wanted_type(source: &mut Source, around: &Around<'_>) -> Type {
    let ty = source.draw(valid_type(around.bounds.len()));
    if has_term(around, &ty) { ty } else { Type::Top }
}

/// Whether abstractions around a variable, if that, make a term of a type below `ty`.
fn has_term(around: &Around<'_>, ty: &Type) -> bool {
    around.vars.iter().any(|var| around.is_below(var, ty)) || can_abstract(around, ty)
}

/// Whether an abstraction can have a type below `ty`: what it holds needs a term too.
fn can_abstract(around: &Around<'_>, ty: &Type) -> bool {
    match ty {
        Type::Top => true,
        Type::Var(_) => false,
        Type::Arr(from, to) => has_term(&around.with_var(from), to),
        Type::All(bound, body) => has_term(&around.with_bound(bound), body),
    }
}

/// What a term's top may be.
#[derive(Clone, Copy, PartialEq)]
enum Top {
    Var(i32),
    Abs,
    TAbs,
    App,
    TApp,
}

/// The tops a term of a type below `ty` may have, the simplest first: there is one, as
/// [`has_term`] says of `ty`.
fn tops(around: &Around<'_>, ty: &Type, levels: u32) -> Vec<Top> {
    let near = around.vars.iter().rev().zip(0..);
    let vars = near.filter(|(var, _)| around.is_below(var, ty));
    let mut tops: Vec<Top> = vars.map(|(_, n)| Top::Var(n)).collect();
    match ty {
        // The way out where there's no variable yet.
        Type::Top if levels == 0 && tops.is_empty() => tops.push(Top::Abs),
        Type::Top if levels > 0 => tops.extend([Top::Abs, Top::TAbs]),
        Type::Arr(..) if can_abstract(around, ty) => tops.push(Top::Abs),
        Type::All(..) if can_abstract(around, ty) => tops.push(Top::TAbs),
        _ => (),
    }
    if levels > 0 {
        tops.extend([Top::App, Top::TApp]);
    }
    tops
}

/// A term of a type below `ty`, which has one, each branch told the binders around it, the type to
/// be below, and how many levels are left.
fn valid_term(around: Around<'static>, ty: Type) -> impl Domain<Term> {
    recursive_from((around, ty, LEVELS), |(around, ty, levels), inner| {
        domain(move |source: &mut Source| {
            let term = |around: Around<'static>, ty: &Type, levels: u32, source: &mut Source| {
                source.draw(inner((around, ty.clone(), levels)))
            };
            let types = || valid_type(around.bounds.len());
            match (pick(source, tops(&around, &ty, levels)), &ty) {
                (Top::Var(n), _) => Term::Var(n),
                (Top::Abs, Type::Arr(from, to)) => {
                    let body = term(around.with_var(from), to, levels, source);
                    Term::abs((**from).clone(), body)
                }
                (Top::Abs, _) => {
                    let from = source.draw(types());
                    let below = levels.saturating_sub(1);
                    let body = term(around.with_var(&from), &Type::Top, below, source);
                    Term::abs(from, body)
                }
                (Top::TAbs, Type::All(bound, to)) => {
                    let body = term(around.with_bound(bound), to, levels, source);
                    Term::tabs((**bound).clone(), body)
                }
                (Top::TAbs, _) => {
                    let bound = source.draw(types());
                    let within = around.with_bound(&bound);
                    Term::tabs(bound, term(within, &Type::Top, levels - 1, source))
                }
                (Top::App, _) => {
                    let from = wanted_type(source, &around);
                    let function = Type::arr(from.clone(), ty.clone());
                    let function = term(around.clone(), &function, levels - 1, source);
                    Term::app(function, term(around.clone(), &from, levels - 1, source))
                }
                (Top::TApp, _) => {
                    let argument = source.draw(types());
                    let function = pick(source, functions(&around, &argument, &ty));
                    Term::tapp(
                        term(around.clone(), &function, levels - 1, source),
                        argument,
                    )
                }
            }
        })
    })
}

/// The types of a function that gives `ty` when applied to the type `argument`: its bound the
/// widest or the argument itself, and its result `ty`, or `ty` with its variable wherever the
/// argument is; only those that have a term, as the first does where `ty` has one.
fn functions(around: &Around<'_>, argument: &Type, ty: &Type) -> Vec<Type> {
    let mut bodies = vec![tshift("", 0, ty), hidden(argument, ty, 0)];
    bodies.dedup();
    let mut bounds = vec![Type::Top, argument.clone()];
    bounds.dedup();
    let each = bounds.iter().flat_map(|bound| {
        let bodies = bodies.iter().cloned();
        bodies.map(|body| Type::all(bound.clone(), body))
    });
    each.filter(|function| has_term(around, function)).collect()
}

/// `ty` under one more binder, `under` binders further out, whose variable is wherever `argument`
/// was.
fn hidden(argument: &Type, ty: &Type, under: i32) -> Type {
    let deep = (0..under).fold(argument.clone(), |ty, _| tshift("", 0, &ty));
    if *ty == deep {
        return Type::Var(under);
    }
    match ty {
        Type::Top => Type::Top,
        Type::Var(n) => Type::Var(n + i32::from(*n >= under)),
        Type::Arr(from, to) => {
            Type::arr(hidden(argument, from, under), hidden(argument, to, under))
        }
        Type::All(bound, body) => Type::all(
            hidden(argument, bound, under),
            hidden(argument, body, under + 1),
        ),
    }
}

/// The simplest choices that draw `term` by `way`, if any do.
pub(super) fn choices_of(way: Way, term: &Term) -> Option<Choices> {
    let spelled = match way {
        Way::Any => {
            let mut spelled = Vec::new();
            any_spelled(term, &mut spelled);
            spelled
        }
        Way::Valid => {
            let around = Around::nothing("");
            let least = around.type_of(term)?;
            let mut speller = Speller::default();
            let types = speller.types(0, least.size());
            let wanted = types.iter().filter(|ty| has_term(&around, ty));
            let ways = wanted.filter_map(|ty| {
                let start = type_spelled(ty, 0, TYPE_LEVELS)?;
                let rest = speller.term(term, (&around, ty), LEVELS)?;
                Some([start, rest].concat())
            });
            simplest(ways)?
        }
    };
    let (found, choices) = replayed(&terms(way), &read_as(&spelled))?;
    (found == *term).then_some(choices)
}

fn simplest(ways: impl Iterator<Item = Vec<u64>>) -> Option<Vec<u64>> {
    ways.min_by(|one, other| (one.len(), one).cmp(&(other.len(), other)))
}

fn any_spelled(term: &Term, spelled: &mut Vec<u64>) {
    match term {
        Term::Var(n) => spelled.extend([0, u64::from(n.unsigned_abs())]),
        Term::Abs(ty, body) => {
            spelled.push(1);
            any_type_spelled(ty, spelled);
            any_spelled(body, spelled);
        }
        Term::App(function, argument) => {
            spelled.push(2);
            any_spelled(function, spelled);
            any_spelled(argument, spelled);
        }
        Term::TAbs(bound, body) => {
            spelled.push(3);
            any_type_spelled(bound, spelled);
            any_spelled(body, spelled);
        }
        Term::TApp(function, ty) => {
            spelled.push(4);
            any_spelled(function, spelled);
            any_type_spelled(ty, spelled);
        }
    }
}

fn any_type_spelled(ty: &Type, spelled: &mut Vec<u64>) {
    match ty {
        Type::Top => spelled.push(0),
        Type::Var(n) => spelled.extend([1, u64::from(n.unsigned_abs())]),
        Type::Arr(one, other) | Type::All(one, other) => {
            spelled.push(2 + u64::from(matches!(ty, Type::All(..))));
            any_type_spelled(one, spelled);
            any_type_spelled(other, spelled);
        }
    }
}

/// The choice that [`pick`]s `one` of `options`, or none where it isn't among them.
fn picked<T: PartialEq>(options: &[T], one: &T) -> Option<Vec<u64>> {
    let at = options.iter().position(|option| option == one)?;
    Some(if options.len() == 1 {
        vec![]
    } else {
        vec![at as u64]
    })
}

/// The choices that draw `ty`, or none where it has more levels than are drawn.
fn type_spelled(ty: &Type, binders: i32, levels: u32) -> Option<Vec<u64>> {
    let top = match ty {
        Type::Top => TypeTop::Top,
        Type::Var(n) => TypeTop::Var(*n),
        Type::Arr(..) => TypeTop::Arr,
        Type::All(..) => TypeTop::All,
    };
    let start = picked(&type_tops(binders, levels), &top)?;
    let (one, other, within) = match ty {
        Type::Arr(from, to) => (from, to, binders),
        Type::All(bound, body) => (bound, body, binders + 1),
        Type::Top | Type::Var(_) => return Some(start),
    };
    let one = type_spelled(one, binders, levels - 1)?;
    Some([start, one, type_spelled(other, within, levels - 1)?].concat())
}

/// Spells a term under every type it can be drawn at, as one term has several.
#[derive(Default)]
struct Speller(Terms);

impl Speller {
    /// Every type up to `size`.
    fn types(&mut self, binders: i32, size: usize) -> Vec<Type> {
        let each = (0..=size).flat_map(|size| self.0.types(binders, size).to_vec());
        each.collect()
    }

    /// The simplest choices that draw `function` and `argument`, and the type asked of the
    /// argument before them, which is any between its own and the one the function takes.
    fn applied(
        &mut self,
        (function, argument): (&Term, &Term),
        (around, ty): (&Around<'_>, &Type),
        levels: u32,
    ) -> Option<Vec<u64>> {
        let Type::Arr(from, _) = around.exposed(around.type_of(function)?)? else {
            return None;
        };
        let binders = around.bounds.len() as i32;
        let froms = self.types(binders, from.size()).into_iter();
        let wanted = froms.filter(|from| has_term(around, from));
        simplest(wanted.filter_map(|from| {
            let start = type_spelled(&from, binders, TYPE_LEVELS)?;
            let whole = Type::arr(from.clone(), ty.clone());
            let function = self.term(function, (around, &whole), levels)?;
            let argument = self.term(argument, (around, &from), levels)?;
            Some([start, function, argument].concat())
        }))
    }

    /// The simplest choices that draw `term` where a type below `ty` is asked for.
    fn term(
        &mut self,
        term: &Term,
        (around, ty): (&Around<'_>, &Type),
        levels: u32,
    ) -> Option<Vec<u64>> {
        let least = around.type_of(term)?;
        if !around.is_below(&least, ty) {
            return None;
        }
        let top = match term {
            Term::Var(n) => Top::Var(*n),
            Term::Abs(..) => Top::Abs,
            Term::TAbs(..) => Top::TAbs,
            Term::App(..) => Top::App,
            Term::TApp(..) => Top::TApp,
        };
        let start = picked(&tops(around, ty, levels), &top)?;
        let binders = around.bounds.len() as i32;
        let below = levels.saturating_sub(1);
        let rest = match (term, ty) {
            (Term::Var(_), _) => vec![],
            (Term::Abs(from, body), Type::Arr(asked, to)) => {
                let same = from == &**asked;
                same.then(|| self.term(body, (&around.with_var(from), to), levels))??
            }
            (Term::TAbs(bound, body), Type::All(asked, to)) => {
                let same = bound == &**asked;
                same.then(|| self.term(body, (&around.with_bound(bound), to), levels))??
            }
            (Term::Abs(from, body), _) => {
                let within = around.with_var(from);
                let body = self.term(body, (&within, &Type::Top), below)?;
                [type_spelled(from, binders, TYPE_LEVELS)?, body].concat()
            }
            (Term::TAbs(bound, body), _) => {
                let within = around.with_bound(bound);
                let body = self.term(body, (&within, &Type::Top), below)?;
                [type_spelled(bound, binders, TYPE_LEVELS)?, body].concat()
            }
            (Term::App(function, argument), _) => {
                self.applied((function, argument), (around, ty), below)?
            }
            (Term::TApp(function, argument), _) => {
                let start = type_spelled(argument, binders, TYPE_LEVELS)?;
                let each = functions(around, argument, ty);
                let ways = each.iter().filter_map(|whole| {
                    let function = self.term(function, (around, whole), below)?;
                    Some([start.clone(), picked(&each, whole)?, function].concat())
                });
                simplest(ways)?
            }
        };
        Some([start, rest].concat())
    }
}

#[test]
fn a_function_applied_to_its_argument_gives_the_type_asked_for() {
    let mut types = Terms::default();
    let around = Around::nothing("").with_bound(&Type::Top);
    let arguments = types.types(1, 1);
    let asked = (0..=3).flat_map(|size| types.types(1, size).to_vec());
    for ty in asked {
        let each = arguments.iter().flat_map(|argument| {
            let functions = functions(&around, argument, &ty).into_iter();
            functions.map(move |function| (argument, function))
        });
        for (argument, function) in each {
            let Type::All(_, body) = &function else {
                panic!("{function}")
            };
            assert_eq!(tsubst("", 0, argument, body), ty, "{function} {argument}");
        }
    }
}
