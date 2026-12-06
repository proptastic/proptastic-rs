//! "Stateful testing": steps by hand, from the state, as an enum's values, from a trait, and with
//! values a step makes.

use docs::stateful::{Accounts, Banking, Branch, Branching, Operation, Purse};
use proptastic::{
    Domain, Steps, domain_of, elements, for_all, from_state, handle, handles, integers, one_of,
    step, steps, steps_of,
};

fn people() -> impl Domain<String> {
    elements(["alice", "bob"]).map(str::to_string)
}

fn amounts() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(100)
}

/// The steps written by hand.
mod by_hand {
    use super::*;

    // snippet: stateful-the-bank
    pub fn the_bank() -> Steps<Accounts> {
        steps(Accounts::default)
            .step(
                "deposit",
                (people(), amounts()),
                |accounts, (to, amount)| {
                    accounts.deposit(to, amount);
                },
            )
            .step(
                "withdraw",
                (people(), amounts()),
                |accounts, (from, amount)| {
                    accounts.withdraw(from, amount);
                },
            )
            .step(
                "transfer",
                (people(), people(), amounts()),
                |accounts: &mut Accounts, (from, to, amount)| {
                    accounts.transfer(from, to, amount);
                },
            )
            .when(|accounts| accounts.bank.total() > 0)
            .invariant("money is conserved", Accounts::money_is_conserved)
            .invariant("no balance goes below zero", Accounts::none_below_zero)
            .show()
    }
    // end snippet

    #[ignore = "fails on purpose: its page shows the failure"]
    // snippet: stateful-check
    #[test]
    fn the_bank_keeps_its_books() {
        for_all(the_bank()).check();
    }
    // end snippet

    #[ignore = "fails on purpose: its pin is the bug"]
    // snippet: stateful-pinned
    #[test]
    fn the_bank_keeps_its_books_pinned() {
        for_all(the_bank())
            .example([
                step("deposit", ("alice".to_string(), 1_i64)),
                step("transfer", ("alice".to_string(), "bob".to_string(), 1_i64)),
                step("withdraw", ("alice".to_string(), 1_i64)),
            ])
            .tries(0)
            .check();
    }
    // end snippet
}

/// A step's domain from the state.
mod purse {
    use super::*;

    // snippet: stateful-from-state
    fn a_purse() -> Steps<Purse> {
        let covered = |purse: &Purse| {
            let balance = purse.balance();
            integers::<i64>().at_least(1).at_most(balance)
        };
        steps(Purse::default)
            .step("deposit", amounts(), |purse: &mut Purse, amount| {
                purse.deposit(amount);
            })
            .step("withdraw", from_state(covered), withdraw)
            .when(|purse| purse.balance() > 0)
    }

    /// A withdrawal the purse covers, which it must pay.
    fn withdraw(purse: &mut Purse, amount: i64) {
        assert!(purse.withdraw(amount), "a covered withdrawal is paid");
    }
    // end snippet

    #[ignore = "fails on purpose: its page shows the failure"]
    // snippet: stateful-from-state-check
    #[test]
    fn a_withdrawal_the_purse_covers_is_paid() {
        for_all(a_purse()).check();
    }
    // end snippet
}

/// The steps as an enum's values.
mod as_values {
    use super::*;

    // snippet: stateful-operations
    fn deposits() -> impl Domain<Operation> {
        domain_of((people(), amounts()), |(to, amount)| Operation::Deposit {
            to,
            amount,
        })
    }

    fn withdrawals() -> impl Domain<Operation> {
        domain_of((people(), amounts()), |(from, amount)| {
            Operation::Withdrawal { from, amount }
        })
    }

    fn transfers() -> impl Domain<Operation> {
        let parts = (people(), people(), amounts());
        domain_of(parts, |(from, to, amount)| Operation::Transfer {
            from,
            to,
            amount,
        })
    }

    fn the_bank() -> Steps<Accounts> {
        steps_of(
            Accounts::default,
            one_of((deposits(), withdrawals(), transfers())),
            |accounts: &mut Accounts, operation| operation.apply_to(accounts),
        )
        .invariant("no balance goes below zero", Accounts::none_below_zero)
        .show()
    }

    #[ignore = "fails on purpose: its page shows the failure"]
    #[test]
    fn every_operation_keeps_the_books() {
        for_all(the_bank()).check();
    }
    // end snippet
}

/// The steps from a trait.
mod built {
    use super::*;
    use docs::stateful::BankingSteps;
    use docs::stateful::banking_step::*;

    // snippet: stateful-built
    fn the_bank() -> BankingSteps<Accounts> {
        BankingSteps::steps(Accounts::default)
            .deposit(people(), amounts())
            .withdraw(people(), amounts())
            .transfer(people(), people(), amounts())
            .when(|accounts| accounts.bank.total() > 0)
            .invariant("money is conserved", Accounts::money_is_conserved)
            .invariant("no balance goes below zero", Accounts::none_below_zero)
            .show()
    }
    // end snippet

    #[ignore = "fails on purpose: its page shows the failure"]
    #[test]
    fn the_bank_keeps_its_books() {
        for_all(the_bank()).check();
    }

    #[ignore = "fails on purpose: its pin is the bug"]
    // snippet: stateful-built-pinned
    #[test]
    fn the_bank_keeps_its_books_pinned() {
        for_all(the_bank())
            .example([
                // pasted from the failure, as it printed it
                deposit("alice".to_string(), 1_i64),
                transfer("alice".to_string(), "bob".to_string(), 1_i64),
                withdraw("alice".to_string(), 1_i64),
            ])
            .tries(0)
            .check();
    }
    // end snippet
}

/// Values a step makes.
mod made {
    use super::*;

    // snippet: stateful-handles
    fn the_bank() -> Steps<Branch> {
        let accounts = handles::<u64>("account");
        let (opened, closed) = (accounts.clone(), accounts.clone());
        steps(Branch::default)
            .step("open", (), move |branch: &mut Branch, ()| {
                opened.keep(branch.open());
            })
            .step(
                "deposit",
                (accounts.clone(), amounts()),
                |branch, (account, amount)| {
                    branch.deposit(account, amount);
                },
            )
            .step(
                "transfer",
                (accounts.clone(), accounts, amounts()),
                |branch: &mut Branch, (from, to, amount)| {
                    branch.transfer(from, to, amount);
                },
            )
            .step(
                "close",
                closed.clone(),
                move |branch: &mut Branch, account| {
                    branch.close(account);
                    closed.drop(&account);
                },
            )
            .invariant("money is conserved", Branch::money_is_conserved)
            .show()
    }
    // end snippet

    #[ignore = "fails on purpose: its page shows the failure"]
    // snippet: stateful-handles-check
    #[test]
    fn accounts_opened_as_needed_keep_the_books() {
        for_all(the_bank()).check();
    }
    // end snippet

    #[ignore = "fails on purpose: its pin is the bug"]
    // snippet: stateful-handles-pinned
    #[test]
    fn accounts_opened_as_needed_keep_the_books_pinned() {
        let account1 = || handle("account", 1);
        for_all(the_bank())
            .example([
                step("open", ()),
                step("deposit", (account1(), 1_i64)),
                step("transfer", (account1(), account1(), 1_i64)),
            ])
            .tries(0)
            .check();
    }
    // end snippet
}

/// Values a step makes, from a trait.
mod made_built {
    use super::*;
    use docs::stateful::BranchingSteps;
    use docs::stateful::branching_step::*;

    // snippet: stateful-handles-built
    fn the_bank() -> BranchingSteps<Branch> {
        let accounts = handles::<u64>("account");
        let closed = accounts.clone();
        BranchingSteps::steps(Branch::default)
            .open()
            .deposit(amounts())
            .transfer(amounts())
            .step("close", accounts, move |branch: &mut Branch, account| {
                branch.close(account);
                closed.drop(&account);
            })
            .invariant("money is conserved", Branch::money_is_conserved)
            .show()
    }
    // end snippet

    #[ignore = "fails on purpose: its page shows the failure"]
    #[test]
    fn accounts_opened_as_needed_keep_the_books() {
        for_all(the_bank()).check();
    }

    #[ignore = "fails on purpose: its pin is the bug"]
    // snippet: stateful-handles-built-pinned
    #[test]
    fn accounts_opened_as_needed_keep_the_books_pinned() {
        for_all(the_bank())
            .example([
                open(), // pasted from the failure, as it printed it
                deposit(account(1), 1_i64),
                transfer(account(1), account(1), 1_i64),
            ])
            .tries(0)
            .check();
    }
    // end snippet

    #[ignore = "fails on purpose: its pin is the bug"]
    // snippet: stateful-handles-by-name
    #[test]
    fn a_step_by_name_takes_the_same_reference() {
        for_all(the_bank())
            .example([
                open(),
                deposit(account(1), 1),
                open(),
                step("close", account(2)),
                transfer(account(1), account(1), 1),
            ])
            .tries(0)
            .check();
    }
    // end snippet
}

mod support;

#[test]
fn the_failures_are_the_pages() {
    use support::Failing;
    let failing = |name, test, seed| Failing {
        name,
        test,
        seed,
        under: &[],
    };
    support::failures(
        "stateful",
        &[
            failing("by-hand", "by_hand::the_bank_keeps_its_books", "0x1"),
            failing("pinned", "by_hand::the_bank_keeps_its_books_pinned", "0x1"),
            failing(
                "from-state",
                "purse::a_withdrawal_the_purse_covers_is_paid",
                "0x1",
            ),
            failing(
                "as-values",
                "as_values::every_operation_keeps_the_books",
                "0x5eed",
            ),
            failing("built", "built::the_bank_keeps_its_books", "0x1"),
            failing(
                "built-pinned",
                "built::the_bank_keeps_its_books_pinned",
                "0x1",
            ),
            failing(
                "handles",
                "made::accounts_opened_as_needed_keep_the_books",
                "0x1",
            ),
            failing(
                "handles-pinned",
                "made::accounts_opened_as_needed_keep_the_books_pinned",
                "0x1",
            ),
            failing(
                "handles-built",
                "made_built::accounts_opened_as_needed_keep_the_books",
                "0x1",
            ),
            failing(
                "handles-built-pinned",
                "made_built::accounts_opened_as_needed_keep_the_books_pinned",
                "0x1",
            ),
            failing(
                "handles-by-name",
                "made_built::a_step_by_name_takes_the_same_reference",
                "0x1",
            ),
        ],
    );
}
