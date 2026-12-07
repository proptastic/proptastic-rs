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
            "pub fn deposit<M1, M2>(self, to: impl ::proptastic::Argument<S, M1, Value = String> \
             + 'static, amount: impl ::proptastic::Argument<S, M2, Value = i64> + 'static) -> \
             Self {\nSelf { steps: self.steps.built(\"deposit\", 2, (to, amount), \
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
            "self.steps.built(\"pay\", 1, cents, \
             move |state: &mut S, cents: (u8, u8)| { <S as Banking>::pay(state, cents); })"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "pub fn reset(self) -> Self {\n\
             Self { steps: self.steps.built(\"reset\", 0, (), \
             move |state: &mut S, (): ()| { <S as Banking>::reset(state); }) }"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "Self { steps: ::proptastic::steps(start).built_by(::core::concat!(\
             ::core::module_path!(), \"::banking_step\"), &[]) }"
        ),
        "{code}"
    );
    assert!(code.contains("pub enum BankingStep {}"), "{code}");
    assert!(
        code.contains(
            "#[allow(clippy::pedantic, clippy::nursery, clippy::restriction, reason = \"a \
             namespace for the pins, never a value: a strict crate's lints would refuse an empty \
             enum\")]\npub enum BankingStep {}"
        ),
        "{code}"
    );
    assert!(code.contains("pub mod banking_step {"), "{code}");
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
            "pub fn deposit(to: String, amount: i64) -> ::proptastic::Step {\n\
             banking_step::deposit(to, amount)\n}"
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
    assert!(code.contains("\n mod banking_step {\n"), "{code}");
    assert!(code.contains("use super::*;"), "{code}");
    assert!(code.contains("`BankingStep::deposit(…)`"), "{code}");
    assert!(
        code.contains("pin it:` line writes them, `deposit(…)`"),
        "{code}"
    );
    let raw = StepMethod {
        name: "r#type".into(),
        arguments: Vec::new(),
        returns: false,
        keeps: None,
    };
    assert_eq!(
        pin("Banking", &raw, ""),
        "/// The step [`Banking::r#type`], pinned.\n\
         pub fn r#type() -> ::proptastic::Step {\n::proptastic::step(\"type\", ())\n}\n"
    );
    assert_eq!(
        pin("Banking", &raw, "banking_step"),
        "/// The step [`Banking::r#type`], pinned.\n\
         pub fn r#type() -> ::proptastic::Step {\nbanking_step::r#type()\n}\n"
    );
}

#[test]
fn a_step_keeps_and_draws_the_handles_its_trait_marks() {
    let code = sources_of(
        "pub(crate) trait Branching {
             #[handle(\"account\")]
             fn open(&mut self, name: String) -> AccountId;
             fn deposit(&mut self, #[handle(\"account\")] account: AccountId, amount: i64);
             fn audit(&self, #[handle(\"branch\")] branch: u8);
         }",
    );
    assert!(
        code.contains(
            "move |state: &mut S, name: String| { ::proptastic::handles::<AccountId>(\"account\")\
             .keep(<S as Branching>::open(state, name)); }"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "pub fn deposit<M1>(self, amount: impl ::proptastic::Argument<S, M1, Value = i64> + \
             'static) -> Self {\nSelf { steps: self.steps.built(\"deposit\", 2, \
             (::proptastic::handles::<AccountId>(\"account\"), amount), move |state: &mut S, \
             (account, amount): (AccountId, i64)|"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "pub fn audit(self) -> Self {\nSelf { steps: self.steps.built(\"audit\", 1, \
             ::proptastic::handles::<u8>(\"branch\"), move |state: &mut S, branch: u8|"
        ),
        "{code}"
    );
    assert!(code.contains("&[\"account\", \"branch\"]) }"), "{code}");
    assert!(
        code.contains(
            "pub fn deposit(account: ::proptastic::Kept, amount: i64) -> ::proptastic::Step {\n\
             ::proptastic::step(\"deposit\", (account, amount))\n}"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "pub fn account(number: usize) -> ::proptastic::Kept {\n\
             ::proptastic::handle(\"account\", number)\n}"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "pub fn account(number: usize) -> ::proptastic::Kept {\n\
             branching_step::account(number)\n}"
        ),
        "{code}"
    );
    assert!(code.contains("pub(crate) mod branching_step {"), "{code}");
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
    let marked = sources_of(
        "trait T { fn pay(&mut self, m: M1, n: u8); #[handle(\"k\")] fn keep(&self) -> M2; }",
    );
    assert!(marked.contains("pub fn pay<M11, M21>(self, m:"), "{marked}");
    assert_eq!(words("Vec<(u8, my_type)>"), ["Vec", "u8", "my_type"]);
    assert_eq!(unused("S", &[]), "S");
    assert_eq!(angled(&[]), "");
}

#[test]
fn the_steps_take_hand_written_steps_and_become_a_domain() {
    let code = sources_of("pub(crate) trait Purse { fn pay(&mut self); }");
    assert!(code.contains("pub(crate) struct PurseSteps<S> {"), "{code}");
    assert!(
        code.contains("pub fn step<M, X: ::proptastic::Argument<S, M> + 'static"),
        "{code}"
    );
    assert!(
        code.contains("Self { steps: self.steps.step(name, arguments, take) }"),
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
        code.contains("impl<S> ::core::convert::From<PurseSteps<S>> for ::proptastic::Steps<S>"),
        "{code}"
    );
    assert!(code.contains("pub(crate) enum PurseStep {}"), "{code}");
}
