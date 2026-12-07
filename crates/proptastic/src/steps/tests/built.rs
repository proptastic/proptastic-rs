//! The steps `#[step_builder]` makes of a trait: taken, shown and pinned as their methods.

use std::collections::BTreeMap;

use super::*;
use crate::{elements, handle, handles, step_builder};

#[step_builder]
trait Banking {
    fn deposit(&mut self, to: String, amount: i64);
    fn withdraw(&mut self, from: String, amount: i64) -> Result<(), String>;
    fn reset(&mut self);
    fn pay_both(&mut self, amounts: (i64, i64));
    fn audit(&self);
}

/// A bank whose withdrawals aren't checked, so a balance can go below zero; and that says so,
/// returning an `Err`, when one is taken after it closed.
#[derive(Debug, Default)]
struct Accounts {
    balances: BTreeMap<String, i64>,
    closed: bool,
}

impl Banking for Accounts {
    fn deposit(&mut self, to: String, amount: i64) {
        *self.balances.entry(to).or_default() += amount;
    }

    fn withdraw(&mut self, from: String, amount: i64) -> Result<(), String> {
        if self.closed {
            return Err("the bank is closed".into());
        }
        *self.balances.entry(from).or_default() -= amount;
        Ok(())
    }

    fn reset(&mut self) {
        self.balances.clear();
        self.closed = true;
    }

    fn pay_both(&mut self, (alice, bob): (i64, i64)) {
        self.deposit("alice".into(), alice);
        self.deposit("bob".into(), bob);
    }

    fn audit(&self) {
        assert!(
            self.balances.len() < 2,
            "audited {} accounts",
            self.balances.len()
        );
    }
}

fn alice() -> impl Domain<String> {
    elements(["alice".to_string()])
}

fn amounts() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(5)
}

/// The bank's deposits and withdrawals, with the invariant its withdrawals break.
fn bank() -> BankingSteps<Accounts> {
    BankingSteps::steps(Accounts::default)
        .deposit(alice(), amounts())
        .withdraw(alice(), amounts())
        .invariant("no balance goes below zero", |accounts| {
            accounts.balances.values().all(|cents| *cents >= 0)
        })
}

#[test]
fn a_trait_s_methods_are_steps_pinned_as_their_own_calls() {
    let message = failure(bank().into(), |property| property);
    let (lead, report) = message.split_once("\n\n").unwrap();
    assert_eq!(
        lead,
        "invariant \"no balance goes below zero\" broke after step 1: withdraw(\"alice\", 1)"
    );
    let lines: Vec<&str> = report.lines().collect();
    assert_eq!(lines[1], "  shrunk steps: 1. withdraw(\"alice\", 1)");
    assert_eq!(
        lines[2],
        "        pin it: .example([withdraw(\"alice\".to_string(), 1_i64)])  // use \
         crate::steps::tests::built::banking_step::*"
    );
    // The invariant was given through the generated steps, and fails where it was given.
    assert!(
        lines[3].starts_with(&format!("     failed at: {}:", file!())),
        "{report}"
    );
}

#[test]
fn a_typed_pin_and_a_pin_by_name_replay_the_same_steps() {
    let typed = failure(bank().into(), |mut property| {
        property
            .example([
                BankingStep::deposit("alice".to_string(), 1),
                BankingStep::withdraw("alice".to_string(), 2),
            ])
            .tries(0)
    });
    let by_name = failure(bank().into(), |mut property| {
        property
            .example([
                step("deposit", ("alice".to_string(), 1_i64)),
                step("withdraw", ("alice".to_string(), 2_i64)),
            ])
            .tries(0)
    });
    assert!(
        typed.starts_with(
            "invariant \"no balance goes below zero\" broke after step 2: withdraw(\"alice\", 2)\n"
        ),
        "{typed}"
    );
    assert!(typed.contains("failed on example 1 of 1"), "{typed}");
    let before_saved = |message: &str| message.split("  saved:").next().unwrap().to_string();
    assert_eq!(before_saved(&typed), before_saved(&by_name));
}

#[test]
fn a_step_that_returns_an_err_threw() {
    let message = failure(bank().reset().into(), |mut property| {
        property
            .example([
                BankingStep::reset(),
                BankingStep::withdraw("alice".into(), 1),
            ])
            .tries(0)
    });
    assert!(
        message.starts_with(
            "\"the bank is closed\"\nstep 2 threw: withdraw(\"alice\", 1)\n\n\
             a_step_that_returns_an_err_threw failed on example 1 of 1\n  steps:\n    1. reset()\n    \
             2. withdraw(\"alice\", 1)\n"
        ),
        "{message}"
    );
}

#[test]
fn a_step_that_takes_one_value_or_none_or_the_state_shared_pins_as_it_takes_them() {
    let steps = BankingSteps::steps(Accounts::default)
        .pay_both((amounts(), amounts()))
        .audit();
    let message = failure(steps.into(), |property| property);
    assert!(
        message.starts_with("audited 2 accounts\nstep 2 failed: audit()\n\n"),
        "{message}"
    );
    assert!(
        message.contains(
            "  shrunk steps:\n    1. pay_both((1, 1))\n    2. audit()\n  pin it:\n    \
             .example([pay_both((1_i64, 1_i64)), audit()])\n    // use \
             crate::steps::tests::built::banking_step::*\n"
        ),
        "{message}"
    );
}

#[test]
fn steps_by_hand_mix_with_the_built_and_their_pins_note_where_typed_pins_come_from() {
    let steps = BankingSteps::steps(Accounts::default)
        .deposit(alice(), amounts())
        .step("close", (), |accounts: &mut Accounts, ()| {
            accounts.balances.insert("alice".into(), -1);
        })
        .when(|accounts| !accounts.balances.is_empty())
        .invariant("no balance goes below zero", |accounts| {
            accounts.balances.values().all(|cents| *cents >= 0)
        })
        .show();
    let message = failure(steps.into(), |property| property);
    assert!(
        message.contains(
            "  shrunk steps:\n    1. deposit(\"alice\", 1)\n    2. close()    ← Accounts { \
             balances: {\"alice\": -1}, closed: false }\n  pin it:\n    .example([deposit(\
             \"alice\".to_string(), 1_i64), proptastic::step(\"close\", ())])\n    // use \
             crate::steps::tests::built::banking_step::*\n"
        ),
        "{message}"
    );
}

#[test]
fn a_built_step_s_precondition_follows_it() {
    let never = BankingSteps::steps(Accounts::default)
        .withdraw(alice(), amounts())
        .when(|_| false)
        .deposit(alice(), amounts())
        .invariant("no balance goes below zero", |accounts| {
            accounts.balances.values().all(|cents| *cents >= 0)
        });
    assert_eq!(played(never.into(), |property| property.tries(20)), Ok(()));
}

#[test]
fn a_built_step_s_name_is_taken() {
    let message = refused(|| {
        let _ = bank().step("deposit", (), |_: &mut Accounts, ()| ());
    });
    assert_eq!(
        message,
        "proptastic: there's a step called \"deposit\" already: a pin names a step by its name"
    );
}

/// How the steps of a step builder in `bank::banking_step` pin, naming the handles `account`.
const PINS: Pins = Pins {
    module: "bank::banking_step",
    handles: &["account"],
};

#[test]
fn a_built_step_is_shown_and_pinned_with_each_argument_apart() {
    let two = built_said("deposit", 2, &("alice".to_string(), 1_i64), PINS);
    assert_eq!(two.shown.flat(), "deposit(\"alice\", 1)");
    assert_eq!(
        two.source.unwrap().flat(),
        "deposit(\"alice\".to_string(), 1_i64)"
    );
    assert!(!two.by_name);
    assert_eq!(two.uses, Some("bank::banking_step"));
    let one = built_said("pay_both", 1, &(1_i64, 2_i64), PINS);
    assert_eq!(one.shown.flat(), "pay_both((1, 2))");
    assert_eq!(one.source.unwrap().flat(), "pay_both((1_i64, 2_i64))");
    let none = built_said("reset", 0, &(), PINS);
    assert_eq!(none.shown.flat(), "reset()");
    assert_eq!(none.source.unwrap().flat(), "reset()");
    let raw = built_said("r#type", 0, &(), PINS);
    assert_eq!(raw.shown.flat(), "type()");
    assert_eq!(raw.source.unwrap().flat(), "r#type()");
}

#[test]
fn a_built_step_pins_a_handle_as_its_reference() {
    let said = built_said("deposit", 2, &(handle("account", 2), 5_i64), PINS);
    assert_eq!(said.shown.flat(), "deposit(account2, 5)");
    assert_eq!(said.source.unwrap().flat(), "deposit(account(2), 5_i64)");
    let other = built_said("move_to", 1, &handle("branch", 1), PINS);
    assert_eq!(
        other.source.unwrap().flat(),
        "move_to(proptastic::handle(\"branch\", 1))"
    );
}

#[test]
fn a_step_by_name_uses_the_step_builder_only_where_it_names_its_handle() {
    let referenced = named_said("close", &handle("account", 1), PINS);
    assert_eq!(
        referenced.source.unwrap().flat(),
        "proptastic::step(\"close\", account(1))"
    );
    assert_eq!(referenced.uses, Some("bank::banking_step"));
    assert!(referenced.by_name);
    let plain = named_said("close", &handle("branch", 1), PINS);
    assert_eq!(
        plain.source.unwrap().flat(),
        "proptastic::step(\"close\", proptastic::handle(\"branch\", 1))"
    );
    assert_eq!(plain.uses, None);
}

#[test]
fn a_built_step_with_an_argument_of_no_source_form_has_no_pin() {
    #[derive(Debug)]
    struct Opaque;
    impl SourceForm for Opaque {}
    let said = built_said("keep", 2, &(Opaque, 1_i64), PINS);
    assert_eq!(said.shown.flat(), "keep(Opaque, 1)");
    assert_eq!(said.source, None);
}

#[test]
fn a_raw_name_is_the_step_s_name_without_its_prefix() {
    assert_eq!(unraw("r#type"), "type");
    assert_eq!(unraw("deposit"), "deposit");
}

#[step_builder]
trait Branching {
    #[handle("account")]
    fn open(&mut self) -> usize;
    fn deposit(&mut self, #[handle("account")] account: usize, amount: i64);
    fn withdraw(&mut self, #[handle("account")] account: usize, amount: i64);
    fn close(&mut self, #[handle("account")] account: usize);
}

/// A branch's accounts, whose withdrawals aren't checked.
#[derive(Debug, Default)]
struct Branch {
    balances: Vec<i64>,
    closed: Vec<usize>,
}

impl Branching for Branch {
    fn open(&mut self) -> usize {
        self.balances.push(0);
        self.balances.len() - 1
    }

    fn deposit(&mut self, account: usize, amount: i64) {
        assert!(
            !self.closed.contains(&account),
            "account {account} is closed"
        );
        self.balances[account] += amount;
    }

    fn withdraw(&mut self, account: usize, amount: i64) {
        self.balances[account] -= amount;
    }

    fn close(&mut self, account: usize) {
        self.closed.push(account);
        handles::<usize>("account").drop(&account);
    }
}

/// The branch's steps, with the invariant its withdrawals break.
fn branch() -> BranchingSteps<Branch> {
    BranchingSteps::steps(Branch::default)
        .open()
        .deposit(amounts())
        .withdraw(amounts())
        .close()
        .invariant("no balance goes below zero", |branch| {
            branch.balances.iter().all(|cents| *cents >= 0)
        })
}

#[test]
fn a_trait_s_handles_are_kept_drawn_and_pinned_by_their_references() {
    let message = failure(branch().into(), |property| property);
    assert!(
        message.contains(
            "  shrunk steps:\n    1. let account1 = open()\n    2. withdraw(account1, 1)\n  \
             pin it:\n    .example([open(), withdraw(account(1), 1_i64)])\n    // use \
             crate::steps::tests::built::branching_step::*\n"
        ),
        "{message}"
    );
}

#[test]
fn a_typed_pin_of_handles_and_one_by_name_replay_the_same_steps() {
    use branching_step::*;
    let typed = failure(branch().into(), |mut property| {
        property
            .example([open(), open(), withdraw(account(2), 3)])
            .tries(0)
    });
    assert!(
        typed.starts_with(
            "invariant \"no balance goes below zero\" broke after step 3: withdraw(account2, 3)\n"
        ),
        "{typed}"
    );
    let by_name = failure(branch().into(), |mut property| {
        property
            .example([
                step("open", ()),
                step("open", ()),
                step("withdraw", (handle("account", 2), 3_i64)),
            ])
            .tries(0)
    });
    let before_saved = |message: &str| message.split("  saved:").next().unwrap().to_string();
    assert_eq!(before_saved(&typed), before_saved(&by_name));
    assert_eq!(
        BranchingStep::withdraw(BranchingStep::account(1), 1).name,
        "withdraw"
    );
}

#[test]
fn a_closed_account_s_handle_is_drawn_no_more() {
    let closing = BranchingSteps::steps(Branch::default)
        .open()
        .close()
        .deposit(amounts());
    assert_eq!(
        played(closing.into(), |property| property.tries(200)),
        Ok(())
    );
}

#[test]
fn a_step_by_hand_names_a_built_handle_by_its_reference() {
    let steps = BranchingSteps::steps(Branch::default)
        .open()
        .step(
            "drain",
            handles::<usize>("account"),
            |branch: &mut Branch, account| branch.balances[account] = -1,
        )
        .invariant("no balance goes below zero", |branch| {
            branch.balances.iter().all(|cents| *cents >= 0)
        });
    let message = failure(steps.into(), |property| property);
    assert!(
        message.contains(
            ".example([open(), proptastic::step(\"drain\", account(1))])\n    // use \
             crate::steps::tests::built::branching_step::*\n"
        ),
        "{message}"
    );
}
