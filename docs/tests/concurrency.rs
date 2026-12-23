//! "Concurrency": an account whose withdrawal checks, lets go of its lock, then takes, raced on
//! two threads, and its fix.

use std::sync::atomic::{AtomicI64, Ordering};

use docs::shared_account::{Account, HeldAccount, SharedAccount, TrustingAccount};
use proptastic::sync::Mutex;
use proptastic::{
    Domain, SharedSteps, for_all, integers, lock, record, shared_steps, step, thread,
};

// snippet: concurrency-tests
#[test]
fn a_withdrawal_the_balance_covers_is_taken() {
    let account = SharedAccount::new(100, Mutex::new(()));
    assert!(account.withdraw(60));
    assert_eq!(account.balance(), 40);
}

#[test]
fn a_withdrawal_past_the_balance_is_refused() {
    let account = SharedAccount::new(100, Mutex::new(()));
    assert!(account.withdraw(60));
    assert!(!account.withdraw(60));
    assert_eq!(account.balance(), 40);
}
// end snippet

// snippet: concurrency-steps
/// Steps on an account that `open` makes, guarded by `lock`.
fn an_account<A>(open: fn(Mutex<()>) -> A) -> SharedSteps<A>
where
    A: Account + Send + Sync + 'static,
{
    shared_steps(move || open(lock("account")))
        .step("deposit", amounts(), |account: &A, amount| {
            account.deposit(amount);
        })
        .step("withdraw", amounts(), withdraw)
}

/// A withdrawal, recording whether the account paid it.
fn withdraw<A: Account>(account: &A, amount: i64) {
    record(account.withdraw(amount));
}
// end snippet

fn amounts() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(100)
}

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: concurrency-check
#[test]
fn withdrawals_at_once_keep_the_books() {
    for_all(an_account(|lock| SharedAccount::new(100, lock)))
        .threads(2)
        .check();
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: concurrency-first
#[test]
fn withdrawals_from_an_empty_account_keep_the_books() {
    for_all(an_account(|lock| SharedAccount::new(0, lock)))
        .threads(2)
        .check();
}
// end snippet

#[ignore = "fails on purpose: its pin is the bug"]
// snippet: concurrency-pinned
#[test]
fn withdrawals_at_once_keep_the_books_pinned() {
    for_all(an_account(|lock| SharedAccount::new(100, lock)))
        .threads(2)
        .example([
            thread([step("withdraw", 60_i64)]),
            thread([step("withdraw", 60_i64)]),
        ])
        .tries(0)
        .check();
}
// end snippet

#[ignore = "the page shows what it prints, run by its test"]
// snippet: concurrency-fixed
#[test]
fn the_fix_keeps_the_books() {
    for_all(an_account(|lock| HeldAccount::new(100, lock)))
        .threads(2)
        .example([
            thread([step("withdraw", 60_i64)]),
            thread([step("withdraw", 60_i64)]),
        ])
        .check();
}
// end snippet

// snippet: concurrency-model
/// What an account should do, for one thread at a time. It's atomic only so
/// that `&self` can change it.
struct PlainAccount(AtomicI64);

impl Account for PlainAccount {
    fn deposit(&self, amount: i64) {
        self.0.fetch_add(amount, Ordering::Relaxed);
    }

    fn withdraw(&self, amount: i64) -> bool {
        if self.balance() < amount {
            return false;
        }
        self.0.fetch_sub(amount, Ordering::Relaxed);
        true
    }

    fn balance(&self) -> i64 {
        self.0.load(Ordering::Relaxed)
    }
}

/// The account, or its model.
type Opened = Box<dyn Account + Send + Sync>;
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: concurrency-follows
#[test]
fn withdrawals_at_once_follow_a_plain_account() {
    let open = |lock| Box::new(TrustingAccount::new(100, lock)) as Opened;
    for_all(an_account(open))
        .threads(2)
        .follows(|| Box::new(PlainAccount(100.into())));
}
// end snippet

#[ignore = "the page shows what it prints, run by its test"]
// snippet: concurrency-follows-fixed
#[test]
fn the_fix_follows_a_plain_account() {
    let open = |lock| Box::new(HeldAccount::new(100, lock)) as Opened;
    for_all(an_account(open))
        .threads(2)
        .follows(|| Box::new(PlainAccount(100.into())));
}
// end snippet

mod support;

#[test]
fn the_failures_are_the_pages() {
    use support::Failing;
    let failing = |name, test| Failing {
        name,
        test,
        seed: "0x90",
        under: &[],
    };
    support::failures(
        "concurrency",
        &[
            failing("at-once", "withdrawals_at_once_keep_the_books"),
            failing("first", "withdrawals_from_an_empty_account_keep_the_books"),
            failing("pinned", "withdrawals_at_once_keep_the_books_pinned"),
            failing("follows", "withdrawals_at_once_follow_a_plain_account"),
        ],
    );
}

#[test]
fn the_pass_is_the_pages() {
    support::passes(
        "concurrency-passes",
        &[
            support::Passing {
                name: "fixed",
                test: "the_fix_keeps_the_books",
                seed: "0x90",
                under: &[],
            },
            support::Passing {
                name: "follows",
                test: "the_fix_follows_a_plain_account",
                seed: "0x90",
                under: &[],
            },
        ],
    );
}
