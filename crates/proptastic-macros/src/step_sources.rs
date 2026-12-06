//! The source of the two types a `#[step_builder]` trait gets beside it: `BankingSteps`, its
//! steps, and `BankingStep`, the pin of each.

use crate::step_builder::{Argument, StepMethod, StepTrait};

/// `BankingSteps` and `BankingStep`, and what makes the steps a domain of runs.
pub(crate) fn sources(steps: &StepTrait) -> String {
    let state = unused("S", &names_in(steps));
    [
        steps_type(steps, &state),
        typed_steps(steps, &state),
        hand_written(steps, &state),
        domain(steps, &state),
        pins(steps),
    ]
    .concat()
}

/// The trait's name, every name its steps' arguments are written with, and their types' words:
/// what the generated code's own names must not shadow.
fn names_in(steps: &StepTrait) -> Vec<String> {
    let mut names = vec![steps.name.clone()];
    for argument in steps.steps.iter().flat_map(|step| &step.arguments) {
        names.push(argument.name.clone());
        names.extend(words(&argument.ty));
    }
    names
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
fn steps_type(steps: &StepTrait, state: &str) -> String {
    let StepTrait {
        visibility, name, ..
    } = steps;
    format!(
        "/// The steps of [`{name}`], a typed method for each, made by `#[step_builder]`: \
         `{name}Steps::steps(start)`, then each step with a domain for each of its arguments, \
         `.when(…)` and `.invariant(…)`, and `for_all(…)` to run them.\n\
         #[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         {visibility} struct {name}Steps<{state}> {{\n\
         steps: ::proptastic::Steps<{state}>,\n\
         }}\n\
         impl<{state}> ::core::convert::From<{name}Steps<{state}>> for ::proptastic::Steps<{state}> {{\n\
         fn from(steps: {name}Steps<{state}>) -> Self {{\n\
         steps.steps\n\
         }}\n\
         }}\n"
    )
}

/// The typed method of each step, and `steps(start)`.
fn typed_steps(steps: &StepTrait, state: &str) -> String {
    let name = &steps.name;
    let methods: String = steps
        .steps
        .iter()
        .map(|step| typed_step(name, step, state))
        .collect();
    format!(
        "#[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         impl<{state}: {name} + 'static> {name}Steps<{state}> {{\n\
         /// Steps on a state from `start`, each try on a new one.\n\
         pub fn steps(start: impl Fn() -> {state} + 'static) -> Self {{\n\
         Self {{ steps: ::proptastic::steps(start) }}\n\
         }}\n\
         {methods}}}\n"
    )
}

/// `deposit(self, to: impl IntoDomain<String, …>, amount: …)`: the step, each argument drawn from
/// its domain, calling the trait's method on the state.
fn typed_step(name: &str, step: &StepMethod, state: &str) -> String {
    let arguments = &step.arguments;
    let names: Vec<String> = arguments.iter().map(|a| a.name.clone()).collect();
    let binding = unused("state", &names);
    let domains: String = arguments
        .iter()
        .map(|argument| {
            format!(
                ", {}: impl ::proptastic::IntoDomain<{}, Domain: 'static>",
                argument.name, argument.ty
            )
        })
        .collect();
    let call = format!(
        "<{state} as {name}>::{method}({binding}{each})",
        method = step.name,
        each = names.iter().map(|n| format!(", {n}")).collect::<String>(),
    );
    let body = if step.returns {
        call
    } else {
        format!("{{ {call}; }}")
    };
    format!(
        "/// The step [`{name}::{method}`], each argument drawn from its domain; a `.when(…)` after \
         it is its precondition.\n\
         #[track_caller]\n\
         pub fn {method}(self{domains}) -> Self {{\n\
         Self {{ steps: self.steps.built(\"{name}Step::{method}\", {count}, {drawn}, \
         move |{binding}: &mut {state}, {pattern}: {types}| {body}) }}\n\
         }}\n",
        method = step.name,
        count = arguments.len(),
        drawn = together(&names),
        pattern = together(&names),
        types = together(&arguments.iter().map(|a| a.ty.clone()).collect::<Vec<_>>()),
    )
}

/// `.step`, `.when`, `.invariant` and `.show` as on any steps, returning these, so the typed steps
/// follow them.
fn hand_written(steps: &StepTrait, state: &str) -> String {
    let name = &steps.name;
    format!(
        "#[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         impl<{state}: {name} + 'static> {name}Steps<{state}> {{\n\
         /// A step written by hand among these, as `Steps::step` takes it, pinned by its name.\n\
         #[track_caller]\n\
         pub fn step<A: ::proptastic::SourceForm + 'static, R: ::proptastic::CheckResult>(\
         self, name: &str, domains: impl ::proptastic::IntoDomain<A, Domain: 'static>, \
         take: impl Fn(&mut {state}, A) -> R + 'static) -> Self {{\n\
         Self {{ steps: self.steps.step(name, domains, take) }}\n\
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
         impl<{state}: {name} + ::core::fmt::Debug + 'static> {name}Steps<{state}> {{\n\
         /// Failures print the state after the last step, by its `Debug`.\n\
         pub fn show(self) -> Self {{\n\
         Self {{ steps: self.steps.show() }}\n\
         }}\n\
         }}\n"
    )
}

/// What makes the steps a domain of runs, for `for_all(…)`.
fn domain(steps: &StepTrait, state: &str) -> String {
    let name = &steps.name;
    format!(
        "impl<{state}: 'static> ::proptastic::IntoDomain<::proptastic::Run<{state}>> for \
         {name}Steps<{state}> {{\n\
         type Domain = ::proptastic::Steps<{state}>;\n\
         fn into_domain(self) -> ::proptastic::Steps<{state}> {{\n\
         self.steps\n\
         }}\n\
         }}\n"
    )
}

/// `BankingStep`, with a function for each step that pins it.
fn pins(steps: &StepTrait) -> String {
    let StepTrait {
        visibility, name, ..
    } = steps;
    let functions: String = steps.steps.iter().map(|step| pin(name, step)).collect();
    format!(
        "/// One step of [`{name}`], pinned, made by `#[step_builder]`: for `.example([…])`, as a \
         failure's `pin it:` line writes it, `{name}Step::{first}(…)`.\n\
         {visibility} enum {name}Step {{}}\n\
         #[allow(dead_code, reason = \"made for every trait, used as each test needs\")]\n\
         impl {name}Step {{\n\
         {functions}}}\n",
        first = steps.steps.first().map_or("", |step| step.name.as_str()),
    )
}

/// `deposit(to: String, amount: i64)`: the step, pinned, as `step("deposit", (to, amount))` pins
/// it by its name.
fn pin(name: &str, step: &StepMethod) -> String {
    let names: Vec<String> = step.arguments.iter().map(|a| a.name.clone()).collect();
    format!(
        "/// The step [`{name}::{method}`], pinned.\n\
         pub fn {method}({declared}) -> ::proptastic::Step {{\n\
         ::proptastic::step({named:?}, {together})\n\
         }}\n",
        method = step.name,
        declared = joined(&step.arguments, |a| format!("{}: {}", a.name, a.ty)),
        named = step.name.trim_start_matches("r#"),
        together = together(&names),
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
mod tests {
    use super::*;
    use crate::step_builder::step_trait;
    use crate::tree::lexed;

    fn sources_of(text: &str) -> String {
        sources(&step_trait(&lexed(text)).unwrap())
    }

    #[test]
    fn each_step_is_a_typed_method_that_calls_the_trait_s() {
        let code = sources_of(
            "pub trait Banking {
                 fn deposit(&mut self, to: String, amount: i64);
                 fn withdraw(&mut self, from: String, amount: i64) -> Result<(), String>;
                 fn pay(&self, cents: (u8, u8));
                 fn reset(&mut self);
             }",
        );
        assert!(code.contains("pub struct BankingSteps<S> {"), "{code}");
        assert!(
            code.contains(
                "pub fn deposit(self, to: impl ::proptastic::IntoDomain<String, Domain: 'static>, \
                 amount: impl ::proptastic::IntoDomain<i64, Domain: 'static>) -> Self {\n\
                 Self { steps: self.steps.built(\"BankingStep::deposit\", 2, (to, amount), \
                 move |state: &mut S, (to, amount): (String, i64)| \
                 { <S as Banking>::deposit(state, to, amount); }) }"
            ),
            "{code}"
        );
        assert!(
            code.contains(
                "move |state: &mut S, (from, amount): (String, i64)| \
                 <S as Banking>::withdraw(state, from, amount)) }"
            ),
            "{code}"
        );
        assert!(
            code.contains(
                "self.steps.built(\"BankingStep::pay\", 1, cents, \
                 move |state: &mut S, cents: (u8, u8)| { <S as Banking>::pay(state, cents); })"
            ),
            "{code}"
        );
        assert!(
            code.contains(
                "pub fn reset(self) -> Self {\n\
                 Self { steps: self.steps.built(\"BankingStep::reset\", 0, (), \
                 move |state: &mut S, (): ()| { <S as Banking>::reset(state); }) }"
            ),
            "{code}"
        );
        assert!(code.contains("pub enum BankingStep {}"), "{code}");
    }

    #[test]
    fn each_step_has_a_pin_that_names_it() {
        let code = sources_of(
            "trait Banking {
                 fn deposit(&mut self, to: String, amount: i64);
                 fn pay(&mut self, cents: u8);
                 fn reset(&mut self);
             }",
        );
        assert!(
            code.contains(
                "pub fn deposit(to: String, amount: i64) -> ::proptastic::Step {\n\
                 ::proptastic::step(\"deposit\", (to, amount))\n}"
            ),
            "{code}"
        );
        assert!(
            code.contains(
                "pub fn pay(cents: u8) -> ::proptastic::Step {\n\
                 ::proptastic::step(\"pay\", cents)\n}"
            ),
            "{code}"
        );
        assert!(
            code.contains(
                "pub fn reset() -> ::proptastic::Step {\n::proptastic::step(\"reset\", ())\n}"
            ),
            "{code}"
        );
        assert!(code.contains("\n enum BankingStep {}"), "{code}");
        assert!(code.contains("`BankingStep::deposit(…)`"), "{code}");
        let raw = StepMethod {
            name: "r#type".into(),
            arguments: Vec::new(),
            returns: false,
        };
        assert_eq!(
            pin("Banking", &raw),
            "/// The step [`Banking::r#type`], pinned.\n\
             pub fn r#type() -> ::proptastic::Step {\n::proptastic::step(\"type\", ())\n}\n"
        );
    }

    #[test]
    fn the_generated_names_shadow_none_of_the_trait_s() {
        let code = sources_of("trait S { fn pay(&mut self, state: S1, state1: Vec<S0>, s: S2); }");
        assert!(code.contains("struct SSteps<S3> {"), "{code}");
        assert!(
            code.contains("move |state2: &mut S3, (state, state1, s): (S1, Vec<S0>, S2)|"),
            "{code}"
        );
        assert!(
            code.contains("<S3 as S>::pay(state2, state, state1, s)"),
            "{code}"
        );
        assert_eq!(words("Vec<(u8, my_type)>"), ["Vec", "u8", "my_type"]);
        assert_eq!(unused("S", &[]), "S");
    }

    #[test]
    fn the_steps_take_hand_written_steps_and_become_a_domain() {
        let code = sources_of("pub(crate) trait Purse { fn pay(&mut self); }");
        assert!(code.contains("pub(crate) struct PurseSteps<S> {"), "{code}");
        assert!(
            code.contains("pub fn step<A: ::proptastic::SourceForm"),
            "{code}"
        );
        assert!(
            code.contains("Self { steps: self.steps.step(name, domains, take) }"),
            "{code}"
        );
        assert!(
            code.contains("Self { steps: self.steps.when(holds) }"),
            "{code}"
        );
        assert!(
            code.contains("Self { steps: self.steps.invariant(name, holds) }"),
            "{code}"
        );
        assert!(
            code.contains(
                "impl<S: Purse + ::core::fmt::Debug + 'static> PurseSteps<S> {\n\
                 /// Failures print the state after the last step, by its `Debug`.\n\
                 pub fn show(self) -> Self {\n\
                 Self { steps: self.steps.show() }"
            ),
            "{code}"
        );
        assert!(
            code.contains(
                "impl<S: 'static> ::proptastic::IntoDomain<::proptastic::Run<S>> for PurseSteps<S> {"
            ),
            "{code}"
        );
        assert!(
            code.contains(
                "impl<S> ::core::convert::From<PurseSteps<S>> for ::proptastic::Steps<S>"
            ),
            "{code}"
        );
        assert!(code.contains("pub(crate) enum PurseStep {}"), "{code}");
    }
}
