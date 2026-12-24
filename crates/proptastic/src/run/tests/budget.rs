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

/// Decision 213: a pass has always checked something.
#[test]
fn a_budget_spent_before_the_first_try_still_runs_it() {
    let dir = scratch();
    let spent = [("PROPTASTIC_BUDGET", "0s")];
    let property = for_all(Digits).seed(1);
    let ended = property.run(settings(&dir, &spent), |digit| {
        assert!(digit > 9, "always fails");
    });
    let said = ended.unwrap_err();
    assert!(said.contains("after 1 try"), "{said}");
}

#[test]
fn a_discarded_try_isn_t_the_one_a_budget_leaves() {
    let dir = scratch();
    let spent = [("PROPTASTIC_BUDGET", "0s")];
    let mut seen = 0;
    let property = for_all(Digits)
        .seed(1)
        .allow("nondeterministic", "counts its checks");
    let ended = property.run(settings(&dir, &spent), |_| {
        seen += 1;
        assume(seen > 3);
    });
    assert_eq!((seen, ended), (4, Ok(())));
    assert_eq!(passed(&dir).tries, 1);
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
#[path = "budget/e2e.rs"]
mod e2e;
