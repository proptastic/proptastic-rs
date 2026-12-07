//! The source of what a `#[step_builder]` trait gets beside it: `BankingSteps`, its steps;
//! `banking_step`, the pin of each and the handles' references, `account(1)`, which a test brings
//! in with `use`; and `BankingStep`, the same pins and references as its functions.

use std::collections::BTreeMap;

use crate::handles::snake;
use crate::step_builder::{Argument, StepMethod, StepTrait};

/// `BankingSteps`, `banking_step` and `BankingStep`, and what makes the steps a domain of runs.
pub(crate) fn sources(steps: &StepTrait) -> String {
    let names = names_in(steps);
    let generics = Generics {
        state: unused("S", &names),
        taken: unused("W", &names),
    };
    [
        steps_type(steps, &generics),
        typed_steps(steps, &generics),
        hand_written(steps, &generics),
        domain(steps, &generics),
        pins(steps),
        module(steps),
    ]
    .concat()
}

/// The steps type's generics, each named as none of the trait's names: the state, and how the
/// steps are taken, `::proptastic::Returns` until one is async.
struct Generics {
    state: String,
    taken: String,
}

/// The trait's name, every name its steps' arguments are written with, and their types' words,
/// and those of what its steps keep: what the generated code's own names must not shadow.
fn names_in(steps: &StepTrait) -> Vec<String> {
    let mut names = vec![steps.name.clone()];
    for step in &steps.steps {
        for argument in &step.arguments {
            names.push(argument.name.clone());
            names.extend(words(&argument.ty));
        }
        names.extend(step.keeps.iter().flat_map(|keeps| words(&keeps.ty)));
    }
    names
}

/// The module of the pins: `banking_step` beside `trait Banking`.
fn module_name(steps: &StepTrait) -> String {
    format!("{}_step", snake(&steps.name))
}

/// Each name of handles the steps keep or draw, with the type of its values, in the order of
/// their names.
fn handles(steps: &StepTrait) -> BTreeMap<String, String> {
    let mut handles = BTreeMap::new();
    for step in &steps.steps {
        if let Some(keeps) = &step.keeps {
            handles.insert(keeps.handles.clone(), keeps.ty.clone());
        }
        for argument in &step.arguments {
            if let Some(name) = &argument.handle {
                handles.insert(name.clone(), argument.ty.clone());
            }
        }
    }
    handles
}

/// The words in `text`: `Vec` and `Cents` in `Vec<Cents>`.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// `base`, or `base` and a number, whichever first is none of `taken`.
fn unused(base: &str, taken: &[String]) -> String {
    (0..)
        .map(|number| match number {
            0 => base.to_string(),
            _ => format!("{base}{number}"),
        })
        .find(|name| !taken.contains(name))
        .unwrap_or_default()
}

/// `BankingSteps`, holding the steps, and how a run of them starts.
fn steps_type(steps: &StepTrait, generics: &Generics) -> String {
    let StepTrait {
        visibility, name, ..
    } = steps;
    let Generics { state, taken } = generics;
    format!(
        "/// The steps of [`{name}`], a typed method for each, made by `#[step_builder]`: \
         `{name}Steps::steps(start)`, then each step with a domain for each of its arguments, \
         `.when(…)` and `.invariant(…)`, and `for_all(…)` to run them; once a step is an \
         `async fn`, `{name}Steps<{state}, ::proptastic::Awaits>`, run by \
         `.check_async().await`.\n\
         #[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         {visibility} struct {name}Steps<{state}, {taken} = ::proptastic::Returns> {{\n\
         steps: ::proptastic::Steps<{state}, {taken}>,\n\
         }}\n\
         impl<{state}, {taken}> ::core::convert::From<{name}Steps<{state}, {taken}>> for \
         ::proptastic::Steps<{state}, {taken}> {{\n\
         fn from(steps: {name}Steps<{state}, {taken}>) -> Self {{\n\
         steps.steps\n\
         }}\n\
         }}\n"
    )
}

/// The typed method of each step, and `steps(start)`.
fn typed_steps(steps: &StepTrait, generics: &Generics) -> String {
    let name = &steps.name;
    let Generics { state, taken } = generics;
    let names = names_in(steps);
    let methods: String = steps
        .steps
        .iter()
        .map(|step| typed_step(name, step, state, &names))
        .collect();
    let handles: Vec<String> = handles(steps)
        .keys()
        .map(|name| format!("{name:?}"))
        .collect();
    format!(
        "#[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         impl<{state}: {name} + 'static> {name}Steps<{state}> {{\n\
         /// Steps on a state from `start`, each try on a new one.\n\
         pub fn steps(start: impl Fn() -> {state} + 'static) -> Self {{\n\
         Self {{ steps: ::proptastic::steps(start).built_by(\
         ::core::concat!(::core::module_path!(), \"::{module}\"), &[{handles}]) }}\n\
         }}\n\
         }}\n\
         #[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         impl<{state}: {name} + 'static, {taken}> {name}Steps<{state}, {taken}> {{\n\
         {methods}}}\n",
        module = module_name(steps),
        handles = handles.join(", "),
    )
}

/// `deposit(self, to: impl Argument<S, M1, Value = String>, amount: …)`: the step, each argument
/// drawn from its argument's domain, or from its handles, which take no domain, calling the
/// trait's method on the state, and keeping what it returns when it keeps handles. Its generics
/// are named as none of `taken`.
fn typed_step(name: &str, step: &StepMethod, state: &str, taken: &[String]) -> String {
    let arguments = &step.arguments;
    let names: Vec<String> = arguments.iter().map(|a| a.name.clone()).collect();
    let binding = unused("state", &names);
    let mut generics = Vec::new();
    let mut domains = String::new();
    let mut drawn = Vec::new();
    for argument in arguments {
        if let Some(handles) = &argument.handle {
            drawn.push(format!(
                "::proptastic::handles::<{}>({handles:?})",
                argument.ty
            ));
            continue;
        }
        let which = unused(&format!("M{}", generics.len() + 1), taken);
        domains.push_str(&format!(
            ", {}: impl ::proptastic::Argument<{state}, {which}, Value = {}> + 'static",
            argument.name, argument.ty
        ));
        generics.push(which);
        drawn.push(argument.name.clone());
    }
    let call = format!(
        "<{state} as {name}>::{method}({binding}{each}){awaited}",
        method = step.name,
        each = names.iter().map(|n| format!(", {n}")).collect::<String>(),
        awaited = if step.awaits { ".await" } else { "" },
    );
    let body = match &step.keeps {
        Some(keeps) => format!(
            "{{ ::proptastic::handles::<{}>({:?}).keep({call}); }}",
            keeps.ty, keeps.handles
        ),
        None if step.returns => call,
        None => format!("{{ {call}; }}"),
    };
    let (returned, made, built, closure) = if step.awaits {
        let steps = format!("{name}Steps");
        let returned = format!("{steps}<{state}, ::proptastic::Awaits>");
        (returned, steps, "built_async", "async move")
    } else {
        ("Self".to_string(), "Self".to_string(), "built", "move")
    };
    format!(
        "/// The step [`{name}::{method}`], each argument drawn from its domain; a `.when(…)` after \
         it is its precondition.\n\
         #[track_caller]\n\
         pub fn {method}{generics}(self{domains}) -> {returned} {{\n\
         {made} {{ steps: self.steps.{built}(\"{method}\", {count}, {drawn}, \
         {closure} |{binding}: &mut {state}, {pattern}: {types}| {body}) }}\n\
         }}\n",
        method = step.name,
        generics = angled(&generics),
        count = arguments.len(),
        drawn = together(&drawn),
        pattern = together(&names),
        types = together(&arguments.iter().map(|a| a.ty.clone()).collect::<Vec<_>>()),
    )
}

/// `<M1, M2>`, or nothing for no generics.
fn angled(generics: &[String]) -> String {
    if generics.is_empty() {
        String::new()
    } else {
        format!("<{}>", generics.join(", "))
    }
}

/// `.step`, `.step_async`, `.when`, `.invariant` and `.show` as on any steps, returning these, so
/// the typed steps follow them.
fn hand_written(steps: &StepTrait, generics: &Generics) -> String {
    let name = &steps.name;
    let Generics { state, taken } = generics;
    format!(
        "#[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         impl<{state}: {name} + 'static, {taken}> {name}Steps<{state}, {taken}> {{\n\
         /// A step written by hand among these, as `Steps::step` takes it, pinned by its name.\n\
         #[track_caller]\n\
         pub fn step<M, X: ::proptastic::Argument<{state}, M> + 'static, \
         R: ::proptastic::CheckResult>(self, name: &str, arguments: X, \
         take: impl Fn(&mut {state}, X::Value) -> R + 'static) -> Self {{\n\
         Self {{ steps: self.steps.step(name, arguments, take) }}\n\
         }}\n\
         /// An async step written by hand among these, as `Steps::step_async` takes it.\n\
         #[track_caller]\n\
         pub fn step_async<M, X: ::proptastic::Argument<{state}, M> + 'static, \
         R: ::proptastic::CheckResult>(self, name: &str, arguments: X, \
         take: impl AsyncFn(&mut {state}, X::Value) -> R + 'static) -> \
         {name}Steps<{state}, ::proptastic::Awaits> {{\n\
         {name}Steps {{ steps: self.steps.step_async(name, arguments, take) }}\n\
         }}\n\
         /// The step before this is taken only when `holds` says the state allows it.\n\
         #[track_caller]\n\
         pub fn when(self, holds: impl Fn(&{state}) -> bool + 'static) -> Self {{\n\
         Self {{ steps: self.steps.when(holds) }}\n\
         }}\n\
         /// What holds at the start and after every step, whatever ran.\n\
         #[track_caller]\n\
         pub fn invariant(self, name: &str, holds: impl Fn(&{state}) -> bool + 'static) -> Self {{\n\
         Self {{ steps: self.steps.invariant(name, holds) }}\n\
         }}\n\
         }}\n\
         #[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         impl<{state}: {name} + ::core::fmt::Debug + 'static, {taken}> \
         {name}Steps<{state}, {taken}> {{\n\
         /// Failures print the state after the last step, by its `Debug`.\n\
         pub fn show(self) -> Self {{\n\
         Self {{ steps: self.steps.show() }}\n\
         }}\n\
         }}\n"
    )
}

/// What makes the steps a domain of runs, for `for_all(…)`.
fn domain(steps: &StepTrait, generics: &Generics) -> String {
    let name = &steps.name;
    let Generics { state, taken } = generics;
    format!(
        "impl<{state}: 'static, {taken}> ::proptastic::IntoDomain<::proptastic::Run<{state}>> for \
         {name}Steps<{state}, {taken}> {{\n\
         type Domain = ::proptastic::Steps<{state}, {taken}>;\n\
         fn into_domain(self) -> ::proptastic::Steps<{state}, {taken}> {{\n\
         self.steps\n\
         }}\n\
         }}\n"
    )
}

/// `BankingStep`, with a function for each step that pins it, and each handles' reference, as
/// `banking_step` has them.
fn pins(steps: &StepTrait) -> String {
    let StepTrait {
        visibility, name, ..
    } = steps;
    let module = module_name(steps);
    let functions: String = steps
        .steps
        .iter()
        .map(|step| pin(name, step, &module))
        .chain(
            handles(steps)
                .keys()
                .map(|handles| reference(handles, &module)),
        )
        .collect();
    format!(
        "/// One step of [`{name}`], pinned, made by `#[step_builder]`: for `.example([…])`, \
         `{name}Step::{first}(…)`, as `{module}`'s functions pin it.\n\
         #[allow(clippy::pedantic, clippy::nursery, clippy::restriction, reason = \"a namespace \
         for the pins, never a value: a strict crate's lints would refuse an empty enum\")]\n\
         {visibility} enum {name}Step {{}}\n\
         #[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         impl {name}Step {{\n\
         {functions}}}\n",
        first = steps.steps.first().map_or("", |step| step.name.as_str()),
    )
}

/// `banking_step`, with a function for each step that pins it, as a failure's `pin it:` line
/// writes it, and each handles' reference, `account(1)`: `use …::banking_step::*` brings them in.
fn module(steps: &StepTrait) -> String {
    let StepTrait {
        visibility, name, ..
    } = steps;
    let module = module_name(steps);
    let functions: String = steps
        .steps
        .iter()
        .map(|step| pin(name, step, ""))
        .chain(handles(steps).keys().map(|handles| reference(handles, "")))
        .collect();
    format!(
        "/// The steps of [`{name}`], pinned, made by `#[step_builder]`: for `.example([…])`, as a \
         failure's `pin it:` line writes them, `{first}(…)`.\n\
         #[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         {visibility} mod {module} {{\n\
         #[allow(unused_imports, reason = \"the steps' types, as the trait names them\")]\n\
         use super::*;\n\
         {functions}}}\n",
        first = steps.steps.first().map_or("", |step| step.name.as_str()),
    )
}

/// `deposit(account: Kept, amount: i64)`: the step, pinned, as `step("deposit", (account,
/// amount))` pins it by its name, a handle as its reference; through `module`'s function, when
/// there's one.
fn pin(name: &str, step: &StepMethod, module: &str) -> String {
    let names: Vec<String> = step.arguments.iter().map(|a| a.name.clone()).collect();
    let body = if module.is_empty() {
        format!(
            "::proptastic::step({:?}, {})",
            step.name.trim_start_matches("r#"),
            together(&names)
        )
    } else {
        format!("{module}::{}({})", step.name, names.join(", "))
    };
    format!(
        "/// The step [`{name}::{method}`], pinned.\n\
         pub fn {method}({declared}) -> ::proptastic::Step {{\n\
         {body}\n\
         }}\n",
        method = step.name,
        declared = joined(&step.arguments, |argument| {
            let ty = match argument.handle {
                Some(_) => "::proptastic::Kept",
                None => &argument.ty,
            };
            format!("{}: {ty}", argument.name)
        }),
    )
}

/// `account(number: usize)`: the `number`th of the handles `handles`, from 1, as a pin names it;
/// through `module`'s function, when there's one.
fn reference(handles: &str, module: &str) -> String {
    let body = if module.is_empty() {
        format!("::proptastic::handle({handles:?}, number)")
    } else {
        format!("{module}::{handles}(number)")
    };
    format!(
        "/// The `number`th of the handles {handles:?} the run kept, from 1, as a pin names it.\n\
         pub fn {handles}(number: usize) -> ::proptastic::Kept {{\n\
         {body}\n\
         }}\n"
    )
}

/// `parts` as one value: `()` for none, the one itself, or a tuple of several.
fn together(parts: &[String]) -> String {
    match parts {
        [one] => one.clone(),
        _ => format!("({})", parts.join(", ")),
    }
}

/// Each argument as `each` writes it, joined by commas.
fn joined(arguments: &[Argument], each: impl Fn(&Argument) -> String) -> String {
    arguments.iter().map(each).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests;
