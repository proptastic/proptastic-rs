//! `PROPTASTIC_BUDGET`, as the random tries take it: they stop once it's spent, and the pass says
//! so, counting the tries it made.

use std::time::Duration;

use super::*;

/// The digits a property seeded 1 checks under `variables`, asking for `tries`, each check taking
/// `taking` when `slow` says of its digit; and how it ended.
fn budgeted(
    dir: &Path,
    variables: &[(&str, &str)],
    tries: u32,
    slow: impl Fn(u64) -> bool,
    taking: Duration,
) -> (Vec<u64>, Result<(), String>) {
    let mut seen = Vec::new();
    let property = for_all(Digits)
        .seed(1)
        .tries(tries)
        .allow("nondeterministic", "counts its checks");
    let ended = property.run(settings(dir, variables), |digit| {
        seen.push(digit);
        if slow(digit) {
            std::thread::sleep(taking);
        }
    });
    (seen, ended)
}

#[test]
fn a_budget_is_spent_once_the_time_is_past_it() {
    let budget = Some(Duration::from_secs(2));
    assert!(!spent(budget, Duration::from_millis(1_999)));
    assert!(!spent(budget, Duration::from_secs(2)));
    assert!(spent(budget, Duration::from_millis(2_001)));
    assert!(!spent(None, Duration::MAX));
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
#[path = "budget/e2e.rs"]
mod e2e;
