//! Errors: the mistakes in a property proptastic refuses, each with what it says.

mod support;

use proptastic::{for_all, integers, lists, shared_steps, strings};
use std::sync::Mutex;
use support::Failing;

#[ignore = "fails on purpose: the page shows its refusal"]
// snippet: error-bounds
#[test]
#[proptastic::property]
fn a_quantity_is_positive() {
    let lots = integers::<i32>().at_least(10).at_most(1);
    for_all(lots).check(|lot| assert!(lot > 0));
}
// end snippet

#[ignore = "fails on purpose: the page shows its refusal"]
// snippet: error-regex
#[test]
#[proptastic::property]
fn a_code_is_not_a_word() {
    let codes = strings().matching("(?!word)[a-z]{4}");
    for_all(codes).check(|code| assert_ne!(code, "word"));
}
// end snippet

#[ignore = "fails on purpose: the page shows its refusal"]
// snippet: error-allow
#[test]
#[proptastic::property]
fn sorting_keeps_the_length() {
    for_all(lists(integers::<i32>()))
        .allow("size", "long lists are the point")
        .check(|mut xs| {
            let length = xs.len();
            xs.sort();
            assert_eq!(xs.len(), length);
        });
}
// end snippet

#[ignore = "fails on purpose: the page shows its refusal"]
// snippet: error-threads
#[test]
fn many_hands_on_one_list() {
    let list = || Mutex::new(Vec::new());
    let adds = shared_steps(list).step("add", (), |list, ()| {
        list.lock().unwrap().push(1);
    });
    for_all(adds).threads(16).check();
}
// end snippet

#[test]
fn the_refusals_are_the_pages() {
    let refused = |name, test| Failing {
        name,
        test,
        seed: "0x5eed",
        under: &[],
    };
    support::failures(
        "errors",
        &[
            refused("bounds", "a_quantity_is_positive"),
            refused("regex", "a_code_is_not_a_word"),
            refused("allow", "sorting_keeps_the_length"),
            refused("threads", "many_hands_on_one_list"),
        ],
    );
}
