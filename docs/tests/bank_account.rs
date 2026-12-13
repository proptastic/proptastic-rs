//! "A bank account": one property built up in four steps.

use docs::bank::{Bank, BankWithAFee, Operation, Transfer};
use proptastic::{Domain, at_most, domain_of, elements, for_all, integers, lists, one_of};

// snippet: step-1
#[test]
#[proptastic::property]
fn a_transfer_keeps_the_total() {
    let drawn = (balances(), balances(), amounts());
    for_all(drawn).check(|(alice_has, bob_has, amount)| {
        let mut bank = Bank::new();
        bank.open("alice", alice_has);
        bank.open("bob", bob_has);
        let total_before = bank.total();

        bank.transfer("alice", "bob", amount);

        assert_eq!(bank.total(), total_before);
    });
}
// end snippet

// snippet: balances-and-amounts
fn balances() -> impl Domain<i64> {
    integers::<i64>().at_least(0).at_most(1_000_000)
}

fn amounts() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(1_000_000)
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: step-2
#[test]
#[proptastic::property]
fn a_transfer_with_a_fee_keeps_the_total() {
    let drawn = (balances(), balances(), amounts());
    for_all(drawn).check(|(alice_has, bob_has, amount)| {
        let mut bank = BankWithAFee::new();
        bank.open("alice", alice_has);
        bank.open("bob", bob_has);
        let total_before = bank.total();

        bank.transfer("alice", "bob", amount);

        assert_eq!(bank.total(), total_before);
    });
}
// end snippet

// snippet: step-3
#[test]
#[proptastic::property]
fn transfers_keep_the_total() {
    for_all(lists(transfers()).of_size(at_most(20))).check(|transfers| {
        let mut bank = Bank::new();
        bank.open("alice", 100);
        bank.open("bob", 100);
        let total_before = bank.total();

        for transfer in &transfers {
            transfer.apply_to(&mut bank);
        }

        assert_eq!(bank.total(), total_before);
    });
}
// end snippet

// snippet: transfers
fn transfers() -> impl Domain<Transfer> {
    let parts = (people(), people(), small_amounts());
    domain_of(parts, |(from, to, amount)| Transfer { from, to, amount })
}

fn people() -> impl Domain<String> {
    elements(["alice", "bob"]).map(str::to_string)
}

fn small_amounts() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(200)
}
// end snippet

// snippet: step-4
#[test]
#[proptastic::property]
fn no_balance_goes_below_zero() {
    for_all(lists(operations()).of_size(at_most(20))).check(|operations| {
        let mut bank = Bank::new();
        bank.open("alice", 100);
        bank.open("bob", 100);

        for operation in &operations {
            operation.apply_to(&mut bank);

            assert!(bank.balance("alice") >= 0);
            assert!(bank.balance("bob") >= 0);
        }
    });
}
// end snippet

// snippet: operations
fn operations() -> impl Domain<Operation> {
    one_of((
        deposits(),
        withdrawals(),
        transfers().map(Operation::Transfer),
    ))
}

fn deposits() -> impl Domain<Operation> {
    domain_of((people(), small_amounts()), |(to, amount)| {
        Operation::Deposit { to, amount }
    })
}

fn withdrawals() -> impl Domain<Operation> {
    domain_of((people(), small_amounts()), |(from, amount)| {
        Operation::Withdrawal { from, amount }
    })
}
// end snippet

mod support;

#[test]
fn the_failure_is_the_pages() {
    support::failures(
        "bank-account",
        &[support::Failing {
            name: "step-2",
            test: "a_transfer_with_a_fee_keeps_the_total",
            seed: "0x4f1c2a9e7b3d5f60",
            under: &[],
        }],
    );
}

/// What the fee's failure leaves: its counterexample, the manifest, its event, and the input a
/// nightly run adds to the corpus, which the files, counterexamples and corpus pages show.
#[test]
fn the_files_it_leaves_are_the_pages() {
    use support::{Leaving, Left};
    let named = "docs__bank_account_a_transfer_with_a_fee_keeps_the_total-504b6540";
    support::files(
        "bank-account-files",
        &[
            Leaving {
                name: "counterexample",
                test: "a_transfer_with_a_fee_keeps_the_total",
                seed: "0x4f1c2a9e7b3d5f60",
                file: Left::Counterexample,
                named,
            },
            Leaving {
                name: "manifest",
                test: "a_transfer_with_a_fee_keeps_the_total",
                seed: "0x4f1c2a9e7b3d5f60",
                file: Left::Manifest,
                named: "properties.json",
            },
            Leaving {
                name: "event",
                test: "a_transfer_with_a_fee_keeps_the_total",
                seed: "0x4f1c2a9e7b3d5f60",
                file: Left::Event,
                named: "docs__bank_account_a_transfer_with_a_fee_keeps_the_total-504b6540.json",
            },
            Leaving {
                name: "corpus-entry",
                test: "a_transfer_with_a_fee_keeps_the_total",
                seed: "0x4f1c2a9e7b3d5f60",
                file: Left::CorpusEntry,
                named,
            },
        ],
    );
}
