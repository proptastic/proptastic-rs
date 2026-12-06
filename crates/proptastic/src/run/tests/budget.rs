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
    let property = for_all(Digits).seed(1).tries(tries);
    let ended = property.run(settings(dir, variables), |digit| {
        seen.push(digit);
        if slow(digit) {
            std::thread::sleep(taking);
        }
    });
    (seen, ended)
}

#[test]
fn a_budget_that_runs_out_ends_the_tries_and_the_pass_counts_those_made() {
    let dir = scratch();
    let file = dir.join("runs.tsv");
    let log = file.display().to_string();
    let variables = [("PROPTASTIC_BUDGET", "200ms"), ("PROPTASTIC_LOG", &log)];
    let every = Duration::from_millis(5);
    let (seen, ended) = budgeted(&dir, &variables, 1_000_000, |_| true, every);
    assert_eq!(ended, Ok(()));
    let made = seen.len() as u64;
    assert!((1..=41).contains(&made), "{made} tries");
    let passed = passed(&dir);
    assert_eq!(passed.budget.as_deref(), Some("200ms"));
    assert_eq!(passed.tries, made);
    assert_eq!(passed.how_sure.unwrap().passed, made);
    let logged = logged(&file);
    assert_eq!(
        (logged[0][3].as_str(), logged[0][4].clone()),
        ("budget", made.to_string())
    );
}

#[test]
fn a_budget_that_doesn_t_run_out_leaves_the_tries_as_asked() {
    let dir = scratch();
    let variables = [("PROPTASTIC_BUDGET", "1h")];
    let (seen, ended) = budgeted(&dir, &variables, 5, |_| true, Duration::ZERO);
    assert_eq!((seen.len(), ended), (5, Ok(())));
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.budget), (5, None));
}

#[test]
fn a_budget_spent_on_the_last_value_didn_t_run_out_before_the_tries() {
    let dir = scratch();
    let variables = [("PROPTASTIC_BUDGET", "100ms")];
    let mut seen = Vec::new();
    let property = for_all(Digits).seed(1).exhaustively();
    let ended = property.run(settings(&dir, &variables), |digit| {
        seen.push(digit);
        // A discarded value leaves the tries short of their limit once every value ran.
        assume(digit != 0);
        if digit == 9 {
            std::thread::sleep(Duration::from_millis(150));
        }
    });
    assert_eq!((seen.len(), ended), (10, Ok(())));
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.budget), (9, None));
}

#[test]
fn a_budget_spent_on_a_replay_s_last_entry_didn_t_run_out_before_it() {
    let dir = scratch();
    keep(&dir, &digits_shape(), &["0/9", "3/9"]);
    let variables = [("PROPTASTIC_BUDGET", "100ms"), ("PROPTASTIC_TRIES", "0")];
    let mut seen = Vec::new();
    let property = for_all(Digits).seed(1);
    let ended = property.run(settings(&dir, &variables), |digit| {
        seen.push(digit);
        assume(digit != 0);
        std::thread::sleep(Duration::from_millis(150));
    });
    assert_eq!((seen, ended), (vec![0, 3], Ok(())));
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.budget), (1, None));
}

#[test]
fn a_budget_is_spent_once_the_time_is_past_it() {
    let budget = Some(Duration::from_secs(2));
    assert!(!spent(budget, Duration::from_millis(1_999)));
    assert!(!spent(budget, Duration::from_secs(2)));
    assert!(spent(budget, Duration::from_millis(2_001)));
    assert!(!spent(None, Duration::MAX));
}

#[test]
fn a_budget_that_runs_out_among_every_value_ends_them() {
    let dir = scratch();
    let variables = [("PROPTASTIC_BUDGET", "100ms")];
    let mut seen = Vec::new();
    let property = for_all(Digits).seed(1).exhaustively();
    let ended = property.run(settings(&dir, &variables), |digit| {
        seen.push(digit);
        if digit == 3 {
            std::thread::sleep(Duration::from_millis(150));
        }
    });
    assert_eq!((seen, ended), (vec![0, 1, 2, 3], Ok(())));
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.budget.as_deref()), (4, Some("100ms")));
}

#[test]
fn a_budget_that_runs_out_mid_replay_leaves_the_entries_after_it() {
    let dir = scratch();
    keep(&dir, &digits_shape(), &["0/9", "3/9", "5/9"]);
    let variables = [("PROPTASTIC_BUDGET", "100ms"), ("PROPTASTIC_TRIES", "0")];
    let mut seen = Vec::new();
    let property = for_all(Digits).seed(1);
    let ended = property.run(settings(&dir, &variables), |digit| {
        seen.push(digit);
        std::thread::sleep(Duration::from_millis(150));
    });
    assert_eq!((seen, ended), (vec![0], Ok(())));
    let passed = passed(&dir);
    assert_eq!((passed.tries, passed.budget.as_deref()), (1, Some("100ms")));
}
