//! How a failure writes a number at or near its type's bound, `u64::MAX`, and that number's pin
//! line, compared with the contract's own model of the rule (decision 188): a program whose
//! promises are proved, which `scripts/fetch-serve.sh` fetches and `contract/serve/SHA256SUMS`
//! pins.
//!
//! There's no such program for Windows or an Intel Mac, so these pass with nothing run where
//! `PROPTASTIC_TEST_SERVE` doesn't give its path, saying so. CI on Linux gives it, and there one
//! that isn't given fails them.

use proptastic::{Domain, SourceForm, command, elements, for_all, integers, one_of};

/// The model's program, `PROPTASTIC_TEST_SERVE`; none where these tests skip. `off` is no path: a
/// mutation run says it, as asking a model again for every mutant is slow.
fn serve() -> Option<String> {
    let given = std::env::var("PROPTASTIC_TEST_SERVE").unwrap_or_default();
    let required = cfg!(target_os = "linux") && std::env::var_os("CI").is_some();
    assert!(
        !(given.is_empty() && required),
        "CI on Linux gives PROPTASTIC_TEST_SERVE, the path scripts/fetch-serve.sh prints"
    );
    if given.is_empty() || given == "off" {
        eprintln!(
            "skipped: PROPTASTIC_TEST_SERVE names no serve: sh scripts/fetch-serve.sh \
             contract/serve/SHA256SUMS"
        );
        return None;
    }
    Some(given)
}

/// How a failure shows `number`, and how its pin line writes it.
fn written(number: &impl SourceForm) -> [String; 2] {
    let pin = number.source_form().map(|form| form.flat());
    [number.shown().flat(), pin.unwrap_or_default()]
}

/// Numbers of a type, half of them where a mistake hides: each bound and 120 past it, three either
/// side of each power of two from 2^14, with either sign, and where five digits become six. Drawn
/// evenly, a number almost never lands on one.
macro_rules! numbers {
    ($whole:ident) => {{
        let mut edges: Vec<$whole> = Vec::new();
        for away in 0..=120 {
            edges.extend([$whole::MAX - away, $whole::MIN + away]);
        }
        for power in 14..$whole::BITS.max(14) {
            for away in 0..=3 {
                let number: $whole = 1 << power;
                for near in [number.wrapping_add(away), number.wrapping_sub(away)] {
                    edges.extend([near, near.wrapping_neg()]);
                }
            }
        }
        for number in 99_990..=100_010_i64 {
            edges.extend($whole::try_from(number));
            edges.extend($whole::try_from(-number));
        }
        one_of((integers::<$whole>(), elements(edges)))
    }};
}

/// The tests that start a process: the end-to-end tier.
#[path = "bound_names/e2e.rs"]
mod e2e;

#[test]
#[ignore = "run by its test in a child process, as it fails"]
fn a_number_is_named_from_a_hundred_away() {
    let Some(serve) = serve() else { return };
    let model = command([serve.as_str(), "decision-188", "rust", "i32"]);
    for_all(numbers!(i32).named("n"))
        .seed(1)
        .tries(10_000)
        .follows(model, |number: i32| {
            if number == i32::MAX - 100 {
                return ["i32::MAX - 100", "i32::MAX - 100"].map(String::from);
            }
            written(&number)
        });
}
