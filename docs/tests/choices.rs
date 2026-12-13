//! Domains and choices: a wrong property over digits, and the choices its failure saves.

mod support;

use proptastic::{for_all, integers, lists};
use support::{Failing, Leaving, Left};

fn total(digits: &[u32]) -> u32 {
    digits.iter().sum()
}

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: choices-digits
#[test]
#[proptastic::property]
fn digits_add_up_to_under_ten() {
    let digits = lists(integers::<u32>().at_least(0).at_most(9));
    for_all(digits).check(|digits| {
        let sum = total(&digits);
        assert!(sum < 10, "{sum} isn't under 10");
    });
}
// end snippet

#[test]
fn the_failure_and_its_choices_are_the_pages() {
    let test = "digits_add_up_to_under_ten";
    support::failures(
        "choices",
        &[Failing {
            name: "digits",
            test,
            seed: "0x5eed",
            under: &[],
        }],
    );
    support::files(
        "choices-files",
        &[Leaving {
            name: "choices",
            test,
            seed: "0x5eed",
            file: Left::Counterexample,
            named: "docs__choices_digits_add_up_to_under_ten-7c56ef9a",
        }],
    );
}
