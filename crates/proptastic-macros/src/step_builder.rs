//! `#[step_builder]`: a trait of steps read from its tokens, and what it gets beside it (decisions
//! 38 and 105). `BankingSteps`, the steps, has a typed method per step that takes an argument's
//! domain per argument and calls the trait's method on the state; `banking_step` has a function
//! per step that pins it, as a failure's `pin it:` line writes it, and a reference for each name
//! of handles, `account(1)`, which `BankingStep` has too. A method that can't be a step is
//! refused, at its own tokens.

use std::collections::HashSet;

use crate::handles::{self, Marked, Named};
use crate::tree::{Delim, Tree, split_commas, unadorned, written};

/// The most arguments a step takes, as a tuple of domains does.
const MOST_ARGUMENTS: usize = 6;

/// The names the steps type has methods of already: a step can't take one.
const TAKEN: [&str; 6] = ["steps", "step", "step_async", "when", "invariant", "show"];

/// Why the attribute can't make steps of what it's on, and the token that's why: none when it's
/// the whole item.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Refusal<'a> {
    pub at: Option<&'a Tree>,
    pub why: String,
}

impl<'a> Refusal<'a> {
    pub(crate) fn at(tree: &'a Tree, why: impl Into<String>) -> Self {
        Self {
            at: Some(tree),
            why: why.into(),
        }
    }
}

/// A trait of steps: its visibility as written, its name and its steps.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct StepTrait {
    pub visibility: String,
    pub name: String,
    pub steps: Vec<StepMethod>,
}

/// A step: the method's name, its arguments, whether it returns something, which the step returns
/// as its check does, the handles it keeps what it returns as, with `#[handle("…")]`, and whether
/// it's an `async fn`, which the step awaits.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct StepMethod {
    pub name: String,
    pub arguments: Vec<Argument>,
    pub returns: bool,
    pub keeps: Option<Keeps>,
    pub awaits: bool,
}

/// The handles a step keeps what it returns as: their name, and the type returned.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Keeps {
    pub handles: String,
    pub ty: String,
}

/// One argument of a step: its name, or `argument2` by its place for `_`, its type as written,
/// and the handles it's drawn from, when `#[handle("…")]` marks it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Argument {
    pub name: String,
    pub ty: String,
    pub handle: Option<String>,
}

/// The types `#[step_builder]` writes beside the trait `item` declares, or every reason it can't.
pub(crate) fn build<'a>(
    attribute: &'a [Tree],
    item: &'a [Tree],
) -> Result<String, Vec<Refusal<'a>>> {
    if let Some(first) = attribute.first() {
        return Err(vec![Refusal::at(
            first,
            "#[step_builder] takes no arguments: each step is named as its method",
        )]);
    }
    Ok(crate::step_sources::sources(&step_trait(item)?))
}

/// The trait `trees` declare, and its steps.
pub(crate) fn step_trait(trees: &[Tree]) -> Result<StepTrait, Vec<Refusal<'_>>> {
    let after = unadorned(trees);
    let Some(keyword) = after.iter().position(|tree| tree.is_ident("trait")) else {
        return Err(vec![Refusal {
            at: after.first(),
            why: "#[step_builder] goes on a trait: its methods are the steps".into(),
        }]);
    };
    let Some(Tree::Ident(name)) = after.get(keyword + 1) else {
        return Err(vec![Refusal::at(
            &after[keyword],
            "#[step_builder] needs the trait's name",
        )]);
    };
    if let Some(angle) = after.get(keyword + 2).filter(|tree| tree.is_punct('<')) {
        return Err(vec![Refusal::at(
            angle,
            "#[step_builder]'s trait can't be generic: a step's arguments are typed",
        )]);
    }
    let body = after[keyword..].iter().find_map(|tree| match tree {
        Tree::Group(Delim::Brace, inner) => Some(inner.as_slice()),
        _ => None,
    });
    let steps = steps(name, body.unwrap_or_default())?;
    if steps.is_empty() {
        return Err(vec![Refusal::at(
            &after[keyword + 1],
            "#[step_builder]'s trait has no required method that takes self, so no step to take",
        )]);
    }
    Ok(StepTrait {
        visibility: visibility(&trees[..trees.len() - after.len()]),
        name: name.clone(),
        steps,
    })
}

/// The visibility at the end of `before`, the tokens ahead of the item's keywords: `pub`,
/// `pub(crate)`, or none.
fn visibility(before: &[Tree]) -> String {
    match before {
        [.., public, group @ Tree::Group(Delim::Paren, _)] if public.is_ident("pub") => {
            format!("pub{}", written(std::slice::from_ref(group)))
        }
        [.., public] if public.is_ident("pub") => "pub".to_string(),
        _ => String::new(),
    }
}

/// The steps of the trait whose body is `body`: each required method that takes `&mut self` or
/// `&self`, in the order declared; or every reason one can't be a step.
fn steps<'a>(name: &str, body: &'a [Tree]) -> Result<Vec<StepMethod>, Vec<Refusal<'a>>> {
    let mut steps = Vec::new();
    let mut refusals = Vec::new();
    let mut seen = HashSet::new();
    let methods: Vec<Method<'a>> = items(body).into_iter().filter_map(method).collect();
    for method in &methods {
        let taken = !seen.insert(method.name.clone());
        match step(name, method, taken) {
            Ok(step) => steps.push(step),
            Err(refusal) => refusals.push(refusal),
        }
    }
    match named_handles(&methods) {
        Ok(named) => refusals.extend(handles::refused(&named, &seen)),
        Err(more) => refusals.extend(more),
    }
    if refusals.is_empty() {
        Ok(steps)
    } else {
        Err(refusals)
    }
}

/// The trait's items: each ends at a `;`, or at the braces of a method's body.
fn items(body: &[Tree]) -> Vec<&[Tree]> {
    let mut items = Vec::new();
    let mut start = 0;
    for (index, tree) in body.iter().enumerate() {
        if tree.is_punct(';') || matches!(tree, Tree::Group(Delim::Brace, _)) {
            items.push(&body[start..=index]);
            start = index + 1;
        }
    }
    items
}

/// A required method, as its tokens split it; a default method, or anything else, is none.
#[derive(Debug)]
struct Method<'a> {
    /// Its attributes, `#[handle("account")]` among them.
    attributes: &'a [Tree],
    /// What comes before `fn`: `async`, `unsafe`, `extern "C"`.
    qualifiers: &'a [Tree],
    name: String,
    name_token: &'a Tree,
    /// The `<` of its generics, if it has them.
    generics: Option<&'a Tree>,
    /// Its first parameter, which names `self`.
    receiver: &'a [Tree],
    /// Each parameter after it.
    parameters: Vec<&'a [Tree]>,
    /// The type it returns, as written, empty when it returns nothing.
    returned: String,
}

/// The method `item` declares, if it's one with no body that takes `self`: one without is the
/// type's, not the state's.
fn method(item: &[Tree]) -> Option<Method<'_>> {
    let attributes = handles::attributes(item);
    let item = unadorned(item);
    if matches!(item.last(), Some(Tree::Group(Delim::Brace, _))) {
        return None;
    }
    let keyword = item.iter().position(|tree| tree.is_ident("fn"))?;
    let name_token = item.get(keyword + 1)?;
    let Tree::Ident(name) = name_token else {
        return None;
    };
    let after = &item[keyword + 2..];
    let (index, parameters) = after
        .iter()
        .enumerate()
        .find_map(|(index, tree)| match tree {
            Tree::Group(Delim::Paren, inner) => Some((index, inner)),
            _ => None,
        })?;
    let rest = &after[index + 1..];
    let parameters = split_commas(parameters);
    let (receiver, parameters) = parameters.split_first()?;
    if !receiver.iter().any(|tree| tree.is_ident("self")) {
        return None;
    }
    Some(Method {
        attributes,
        qualifiers: &item[..keyword],
        name: name.clone(),
        name_token,
        generics: after.first().filter(|tree| tree.is_punct('<')),
        receiver,
        parameters: parameters.to_vec(),
        returned: handles::returned(rest),
    })
}

/// Each place `methods` name handles, with its type: a step's method that keeps what it returns,
/// and an argument drawn from them; or why one can't be read.
fn named_handles<'a>(methods: &[Method<'a>]) -> Result<Vec<Named<'a>>, Vec<Refusal<'a>>> {
    let mut named = Vec::new();
    let mut refusals = Vec::new();
    for method in methods {
        let returned = (method.returned.clone(), method.attributes);
        let arguments = method.parameters.iter().map(|parameter| {
            let ty = match parameter.iter().position(|tree| tree.is_punct(':')) {
                Some(colon) => written(&parameter[colon + 1..]),
                None => String::new(),
            };
            (ty, handles::attributes(parameter))
        });
        for (ty, attributes) in std::iter::once(returned).chain(arguments) {
            match handles::marked(attributes) {
                Some(Ok(marked)) if !ty.is_empty() => named.push(Named { marked, ty }),
                Some(Err(refusal)) => refusals.push(refusal),
                Some(Ok(_)) | None => {}
            }
        }
    }
    if refusals.is_empty() {
        Ok(named)
    } else {
        Err(refusals)
    }
}

/// `method` as a step of the trait `name`, or why it can't be one; `taken` when a step before it
/// has its name.
fn step<'a>(name: &str, method: &Method<'a>, taken: bool) -> Result<StepMethod, Refusal<'a>> {
    let at = method.name_token;
    if taken {
        let why = format!(
            "two steps called {}: a pin names a step by its name",
            method.name
        );
        return Err(Refusal::at(at, why));
    }
    if TAKEN.contains(&method.name.as_str()) {
        let why = format!(
            "a step can't be called {}: {name}Steps has a method of that name already",
            method.name
        );
        return Err(Refusal::at(at, why));
    }
    if let Some(qualifier) = method.qualifiers.iter().find_map(qualifier) {
        return Err(qualifier);
    }
    if let Some(angle) = method.generics {
        let why = "a step can't be generic: each argument is drawn from a typed domain";
        return Err(Refusal::at(angle, why));
    }
    if !by_reference(method.receiver) {
        let why = format!(
            "a step takes the state as &mut self or &self, and {} takes it as {}",
            method.name,
            written(method.receiver)
        );
        return Err(Refusal::at(at, why));
    }
    let parameters = &method.parameters;
    if let Some(past) = parameters.get(MOST_ARGUMENTS) {
        let why =
            format!("a step takes at most {MOST_ARGUMENTS} arguments, as a tuple of domains does");
        return Err(Refusal::at(past.first().unwrap_or(at), why));
    }
    let arguments = parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| argument(name, index, parameter))
        .collect::<Result<Vec<Argument>, Refusal<'a>>>()?;
    Ok(StepMethod {
        name: method.name.clone(),
        arguments,
        returns: !method.returned.is_empty(),
        keeps: keeps(method)?,
        awaits: method.qualifiers.iter().any(|tree| tree.is_ident("async")),
    })
}

/// The handles `method` keeps what it returns as, when `#[handle("…")]` marks it; refused when it
/// returns nothing to keep.
fn keeps<'a>(method: &Method<'a>) -> Result<Option<Keeps>, Refusal<'a>> {
    let Some(Ok(Marked { name, at })) = handles::marked(method.attributes) else {
        return Ok(None);
    };
    if method.returned.is_empty() {
        let why = format!(
            "#[handle({name:?})] keeps what a step returns, and {} returns nothing",
            method.name
        );
        return Err(Refusal::at(at, why));
    }
    Ok(Some(Keeps {
        handles: name,
        ty: method.returned.clone(),
    }))
}

/// Why a step can't be what `tree` makes it, if it's a qualifier that refuses it. An `async fn` is
/// a step the run awaits (R37).
fn qualifier(tree: &Tree) -> Option<Refusal<'_>> {
    if tree.is_ident("unsafe") {
        let why = "a step can't be unsafe: proptastic calls it as safe code";
        return Some(Refusal::at(tree, why));
    }
    None
}

/// Whether `receiver`, a parameter that names `self`, borrows it, `&mut self` or `&self`, however
/// written; not when it takes it by value.
fn by_reference(receiver: &[Tree]) -> bool {
    let ty = match receiver.iter().position(|tree| tree.is_punct(':')) {
        Some(colon) => &receiver[colon + 1..],
        None => receiver,
    };
    ty.first().is_some_and(|tree| tree.is_punct('&'))
}

/// The argument at `index`, `name: Type`, or why a step of the trait `trait_name` can't take it.
fn argument<'a>(
    trait_name: &str,
    index: usize,
    marked: &'a [Tree],
) -> Result<Argument, Refusal<'a>> {
    let parameter = handles::unmarked(marked);
    let handle = match handles::marked(handles::attributes(marked)) {
        Some(Ok(marked)) => Some(marked.name),
        _ => None,
    };
    let [Tree::Ident(name), colon, ty @ ..] = parameter else {
        return Err(written_as(parameter));
    };
    if !colon.is_punct(':') || ty.is_empty() {
        return Err(written_as(parameter));
    }
    if let Some(refusal) = owned(trait_name, ty) {
        return Err(refusal);
    }
    let name = if name == "_" {
        format!("argument{}", index + 1)
    } else {
        name.clone()
    };
    Ok(Argument {
        name,
        ty: written(ty),
        handle,
    })
}

/// What a parameter that isn't `name: Type` is told.
fn written_as(parameter: &[Tree]) -> Refusal<'_> {
    Refusal {
        at: parameter.first(),
        why: "a step's argument is written `name: Type`".into(),
    }
}

/// Why an argument of type `ty` can't be drawn, if it can't: it borrows, it's generic, or it
/// names `Self`, which is the state's type, not the steps'.
fn owned<'a>(trait_name: &str, ty: &'a [Tree]) -> Option<Refusal<'a>> {
    ty.iter().find_map(|tree| match tree {
        Tree::Group(_, inner) => owned(trait_name, inner),
        Tree::Punct('&' | '\'') => Some(Refusal::at(
            tree,
            "a step's arguments are drawn, so each is owned: String, not &str",
        )),
        Tree::Ident(word) if word == "impl" => Some(Refusal::at(
            tree,
            "a step can't be generic: each argument is drawn from a typed domain",
        )),
        Tree::Ident(word) if word == "Self" => Some(Refusal::at(
            tree,
            format!("a step's argument can't name Self: the steps are for any state that implements {trait_name}"),
        )),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::lexed;

    /// Each refusal `text` gets, its message and the token it's at, as written.
    fn refused(text: &str) -> Vec<(String, String)> {
        let trees = lexed(text);
        let refusals = step_trait(&trees).unwrap_err();
        refusals
            .into_iter()
            .map(|refusal| {
                let at = refusal.at.map(std::slice::from_ref).unwrap_or_default();
                (refusal.why, written(at))
            })
            .collect()
    }

    fn pair(why: &str, at: &str) -> (String, String) {
        (why.to_string(), at.to_string())
    }

    #[test]
    fn a_trait_s_required_methods_that_take_self_are_its_steps() {
        let read = step_trait(&lexed(
            "#[doc = 1] pub trait Banking: Debug where Self: Sized {
                 type Error;
                 const LIMIT: u8;
                 #[doc = 2] fn deposit(&mut self, to: String, amount: i64);
                 async fn withdraw(&self, from: String, amount: i64) -> Result<(), Self::Error>;
                 fn reset(self: &mut Self) where Self: Sized;
                 fn open(&mut self, _: Vec<u8>, _: HashMap<u8, u8>);
                 fn new() -> Self;
                 fn total(&self) -> i64 { 0 }
                 thing!();
             }",
        ))
        .unwrap();
        let argument = |name: &str, ty: &str| Argument {
            name: name.into(),
            ty: ty.into(),
            handle: None,
        };
        assert_eq!(read.visibility, "pub");
        assert_eq!(read.name, "Banking");
        assert_eq!(
            read.steps,
            [
                StepMethod {
                    name: "deposit".into(),
                    arguments: vec![argument("to", "String"), argument("amount", "i64")],
                    returns: false,
                    keeps: None,
                    awaits: false,
                },
                StepMethod {
                    name: "withdraw".into(),
                    arguments: vec![argument("from", "String"), argument("amount", "i64")],
                    returns: true,
                    keeps: None,
                    awaits: true,
                },
                StepMethod {
                    name: "reset".into(),
                    arguments: Vec::new(),
                    returns: false,
                    keeps: None,
                    awaits: false,
                },
                StepMethod {
                    name: "open".into(),
                    arguments: vec![
                        argument("argument1", "Vec<u8>"),
                        argument("argument2", "HashMap<u8, u8>")
                    ],
                    returns: false,
                    keeps: None,
                    awaits: false,
                },
            ]
        );
    }

    #[test]
    fn the_trait_s_visibility_is_the_steps() {
        let visibility = |text: &str| step_trait(&lexed(text)).unwrap().visibility;
        assert_eq!(
            visibility("pub(crate) trait T { fn a(&self); }"),
            "pub(crate)"
        );
        assert_eq!(visibility("trait T { fn a(&self); }"), "");
        assert_eq!(visibility("unsafe trait T { fn a(&self); }"), "");
        assert_eq!(visibility("#[x] trait T { fn a(&self); }"), "");
    }

    #[test]
    fn what_can_t_be_a_step_is_refused_at_its_tokens() {
        assert_eq!(
            refused(
                "trait Odd {
                     fn twice(&mut self, count: u8);
                     fn twice(&mut self, count: u64);
                     fn generic<T>(&mut self, value: T);
                     fn when(&mut self);
                     fn many(&mut self, a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8);
                     fn not_a_step(&mut self) {}
                 }"
            ),
            [
                pair(
                    "two steps called twice: a pin names a step by its name",
                    "twice"
                ),
                pair(
                    "a step can't be generic: each argument is drawn from a typed domain",
                    "<"
                ),
                pair(
                    "a step can't be called when: OddSteps has a method of that name already",
                    "when"
                ),
                pair(
                    "a step takes at most 6 arguments, as a tuple of domains does",
                    "g"
                ),
            ]
        );
    }

    #[test]
    fn each_name_the_steps_type_has_is_refused() {
        for name in TAKEN {
            let text = format!("trait T {{ fn {name}(&mut self); }}");
            let why =
                format!("a step can't be called {name}: TSteps has a method of that name already");
            assert_eq!(refused(&text), [pair(&why, name)]);
        }
        assert!(step_trait(&lexed("trait T { fn shows(&mut self); }")).is_ok());
    }

    #[test]
    fn a_step_takes_the_state_by_reference() {
        let by_value = "a step takes the state as &mut self or &self, and taken takes it as ";
        assert_eq!(
            refused(
                "trait T {
                     fn taken(self);
                     fn taken(mut self);
                     fn taken(self: Box<Self>);
                     fn kept(&'a mut self);
                     fn held(self: &'a Self);
                 }"
            ),
            [
                pair(&format!("{by_value}self"), "taken"),
                pair(
                    "two steps called taken: a pin names a step by its name",
                    "taken"
                ),
                pair(
                    "two steps called taken: a pin names a step by its name",
                    "taken"
                ),
            ]
        );
        assert_eq!(
            refused("trait T { fn taken(self: Box<Self>); }"),
            [pair(&format!("{by_value}self:Box<Self>"), "taken")]
        );
        assert_eq!(
            refused("trait T { fn taken(mut self); }"),
            [pair(&format!("{by_value}mut self"), "taken")]
        );
    }

    #[test]
    fn a_step_s_arguments_are_owned_and_named() {
        assert_eq!(
            refused(
                "trait T {
                     fn a(&mut self, name: &str);
                     fn b(&mut self, names: Vec<&'static str>);
                     fn c(&mut self, names: Vec<(u8, &u8)>);
                     fn d(&mut self, name: impl Into<String>);
                     fn e(&mut self, other: Self);
                     fn f(&mut self, item: Vec<Self::Item>);
                     fn g(&mut self, u8);
                     fn h(&mut self, name:);
                     fn i(&mut self, name u8);
                 }"
            ),
            [
                pair(
                    "a step's arguments are drawn, so each is owned: String, not &str",
                    "&"
                ),
                pair(
                    "a step's arguments are drawn, so each is owned: String, not &str",
                    "&"
                ),
                pair(
                    "a step's arguments are drawn, so each is owned: String, not &str",
                    "&"
                ),
                pair(
                    "a step can't be generic: each argument is drawn from a typed domain",
                    "impl"
                ),
                pair(
                    "a step's argument can't name Self: the steps are for any state that \
                     implements T",
                    "Self"
                ),
                pair(
                    "a step's argument can't name Self: the steps are for any state that \
                     implements T",
                    "Self"
                ),
                pair("a step's argument is written `name: Type`", "u8"),
                pair("a step's argument is written `name: Type`", "name"),
                pair("a step's argument is written `name: Type`", "name"),
            ]
        );
    }

    #[test]
    fn an_unsafe_step_is_refused_and_an_async_one_awaited() {
        assert_eq!(
            refused(
                "trait T {
                     async fn a(&mut self);
                     unsafe fn b(&mut self);
                     async unsafe fn c(&mut self);
                     extern \"C\" fn d(&mut self);
                 }"
            ),
            [
                pair(
                    "a step can't be unsafe: proptastic calls it as safe code",
                    "unsafe"
                ),
                pair(
                    "a step can't be unsafe: proptastic calls it as safe code",
                    "unsafe"
                ),
            ]
        );
        let read = step_trait(&lexed(
            "trait T { async fn a(&mut self); extern \"C\" fn b(&mut self); }",
        ))
        .unwrap();
        let awaits: Vec<bool> = read.steps.iter().map(|step| step.awaits).collect();
        assert_eq!(awaits, [true, false]);
    }

    #[test]
    fn only_a_trait_with_steps_has_them() {
        assert_eq!(
            refused("#[x] pub struct NotOne;"),
            [pair(
                "#[step_builder] goes on a trait: its methods are the steps",
                "struct"
            )]
        );
        assert_eq!(
            refused("trait Empty { fn new() -> Self; fn total(&self) -> u8 { 0 } }"),
            [pair(
                "#[step_builder]'s trait has no required method that takes self, so no step \
                 to take",
                "Empty"
            )]
        );
        assert_eq!(
            refused("trait Unfinished;"),
            [pair(
                "#[step_builder]'s trait has no required method that takes self, so no step \
                 to take",
                "Unfinished"
            )]
        );
        assert_eq!(
            refused("trait Of<T> { fn add(&mut self, value: T); }"),
            [pair(
                "#[step_builder]'s trait can't be generic: a step's arguments are typed",
                "<"
            )]
        );
        assert_eq!(
            refused("pub trait"),
            [pair("#[step_builder] needs the trait's name", "trait")]
        );
        assert_eq!(
            step_trait(&[]).unwrap_err(),
            [Refusal {
                at: None,
                why: "#[step_builder] goes on a trait: its methods are the steps".into()
            }]
        );
    }

    #[test]
    fn the_attribute_takes_no_arguments() {
        let attribute = lexed("steps");
        let item = lexed("trait T { fn a(&mut self); }");
        let refusals = build(&attribute, &item).unwrap_err();
        assert_eq!(
            refusals,
            [Refusal::at(
                &attribute[0],
                "#[step_builder] takes no arguments: each step is named as its method"
            )]
        );
        assert!(std::ptr::eq(refusals[0].at.unwrap(), &attribute[0]));
        assert!(
            build(&[], &item)
                .unwrap()
                .contains("pub fn a(self) -> Self")
        );
    }
}
