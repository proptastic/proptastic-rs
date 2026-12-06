//! proptastic.io's threads example: two withdrawals at once from an account that checks, lets
//! go of its lock, then takes.

use docs::shared_account::SharedAccount;
use proptastic::sync::Mutex;
use proptastic::{Domain, SharedSteps, for_all, integers, lock, record, shared_steps};

/// Steps on an account that `open` makes, guarded by a lock named "account".
fn an_account(open: fn(Mutex<()>) -> SharedAccount) -> SharedSteps<SharedAccount> {
    shared_steps(move || open(lock("account")))
        .step("deposit", amounts(), |account: &SharedAccount, amount| {
            account.deposit(amount);
        })
        .step("withdraw", amounts(), |account: &SharedAccount, amount| {
            record(account.withdraw(amount));
        })
}

fn amounts() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(100)
}

#[ignore = "fails on purpose: the site shows its failure"]
#[test]
fn withdrawals_at_once_keep_the_books() {
    // snippet: threads
    for_all(an_account(|lock| SharedAccount::new(100, lock)))
        .threads(2)
        .check();
    // end snippet
}

mod support;

#[test]
fn the_failure_is_the_sites() {
    support::failures(
        "shared-account",
        &[support::Failing {
            name: "withdrawals",
            test: "withdrawals_at_once_keep_the_books",
            seed: "0x90",
            under: &[("PROPTASTIC_COLOR", "always")],
        }],
    );
}
