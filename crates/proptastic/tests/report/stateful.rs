//! The cases `report.rs` runs in child processes for what a stateful test's failure says (decision
//! 32): kept in a file of their own, so the lines their failures name move only when a case does.

use std::collections::BTreeMap;

use proptastic::{
    Domain, SourceForm, Steps, domain_of, elements, for_all, integers, one_of, step, steps,
    steps_of,
};

/// This file, as the failures name it.
pub const FILE: &str = file!();

/// A bank's accounts, and what was paid into them.
#[derive(Debug, Default)]
struct Bank {
    balances: BTreeMap<String, i64>,
    paid_in: i64,
}

impl Bank {
    fn balance(&mut self, person: &str) -> &mut i64 {
        self.balances.entry(person.to_string()).or_default()
    }

    fn deposit(&mut self, to: &str, amount: i64) {
        *self.balance(to) += amount;
        self.paid_in += amount;
    }

    /// Pays out what there is, but takes the whole amount off what was paid in.
    fn withdraw(&mut self, from: &str, amount: i64) {
        let paid = amount.min(*self.balance(from));
        *self.balance(from) -= paid;
        self.paid_in -= amount;
    }

    /// Moves `amount`, but to oneself it adds it before taking it off a copy.
    fn transfer(&mut self, from: &str, to: &str, amount: i64) {
        let held = *self.balance(from);
        *self.balance(to) += amount;
        if from != to {
            *self.balance(from) = held - amount;
        }
    }

    fn total(&self) -> i64 {
        self.balances.values().sum()
    }
}

fn people() -> impl Domain<String> {
    elements(["alice", "bob"]).map(str::to_string)
}

fn amounts() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(100)
}

/// The bank's steps, but for withdrawing.
fn banking() -> Steps<Bank> {
    steps(Bank::default)
        .step(
            "deposit",
            (people(), amounts()),
            |bank: &mut Bank, (to, amount)| {
                bank.deposit(&to, amount);
            },
        )
        .step(
            "transfer",
            (people(), people(), amounts()),
            |bank: &mut Bank, (from, to, amount)| bank.transfer(&from, &to, amount),
        )
        .when(|bank| bank.total() > 0)
        .invariant("money is conserved", |bank| bank.total() == bank.paid_in)
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn steps_shrunk() {
    let banking = banking().step(
        "withdraw",
        (people(), amounts()),
        |bank: &mut Bank, (from, amount)| {
            bank.withdraw(&from, amount);
        },
    );
    for_all(banking.show()).seed(0x5eed).check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn steps_stacked() {
    for_all(banking()).seed(0x5eed).check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn step_threw() {
    let banking = banking().step(
        "withdraw",
        (people(), amounts()),
        |bank: &mut Bank, (from, amount)| {
            if amount > *bank.balance(&from) {
                return Err(format!("{from} has too little"));
            }
            bank.withdraw(&from, amount);
            Ok(())
        },
    );
    for_all(banking).seed(0x5eed).check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn step_failed() {
    let banking = banking().step(
        "withdraw",
        (people(), amounts()),
        |bank: &mut Bank, (from, amount)| {
            let balance = *bank.balance(&from);
            assert!(amount <= balance, "{from} has {balance}, not {amount}");
        },
    );
    for_all(banking).seed(0x5eed).check();
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn steps_example() {
    let banking = banking().step(
        "withdraw",
        (people(), amounts()),
        |bank: &mut Bank, (from, amount)| {
            bank.withdraw(&from, amount);
        },
    );
    for_all(banking)
        .example([
            step("deposit", ("bob".to_string(), 5_i64)),
            step("withdraw", ("bob".to_string(), 6_i64)),
        ])
        .via("issue 7")
        .check();
}

/// What the bank does, as an enum's values.
#[derive(Debug, SourceForm)]
enum Banking {
    Deposit { to: String, amount: i64 },
    Withdraw { from: String, amount: i64 },
}

#[test]
#[ignore = "a golden's case, run by its test in a child process"]
fn enum_steps() {
    let deposits = domain_of((people(), amounts()), |(to, amount)| Banking::Deposit {
        to,
        amount,
    });
    let withdrawals = domain_of((people(), amounts()), |(from, amount)| Banking::Withdraw {
        from,
        amount,
    });
    let banking = steps_of(
        Bank::default,
        one_of((deposits, withdrawals)),
        |bank: &mut Bank, step| match step {
            Banking::Deposit { to, amount } => bank.deposit(&to, amount),
            Banking::Withdraw { from, amount } => bank.withdraw(&from, amount),
        },
    )
    .invariant("money is conserved", |bank| bank.total() == bank.paid_in);
    for_all(banking).seed(0x5eed).check();
}
