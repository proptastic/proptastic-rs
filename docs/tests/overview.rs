//! The overview page: an example test that passes over a bug, and a property.

use docs::bank::BankWithAFee;
use proptastic::{for_all, integers, lists};

// snippet: an-example-test
#[test]
fn a_transfer_of_100_keeps_the_total() {
    let mut bank = BankWithAFee::new();
    bank.open("alice", 1000);
    bank.open("bob", 0);

    bank.transfer("alice", "bob", 100);

    assert_eq!(bank.total(), 1000);
}
// end snippet

fn sort(xs: &[i32]) -> Vec<i32> {
    let mut sorted = xs.to_vec();
    sorted.sort();
    sorted
}

// snippet: sort-keeps-size
#[test]
#[proptastic::property]
fn sort_keeps_size() {
    for_all(lists(integers::<i32>()))
        .example(vec![0, 0])
        .check(|xs| assert_eq!(xs.len(), sort(&xs).len()));
}
// end snippet
