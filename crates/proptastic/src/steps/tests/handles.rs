//! Handles and arguments drawn from the state (decisions 105 and 106): steps drawn as the run
//! takes them, each drawing from the handles and the state the steps before it left.

use std::cell::RefCell;

use super::*;
use crate::handles::Pool;
use crate::source_form::quoted;
use crate::{from_state, handle, handles};

/// A bank of numbered accounts, which lets a withdrawal take a balance below zero.
#[derive(Debug, Default)]
struct Bank {
    balances: Vec<i64>,
    closed: Vec<usize>,
}

impl Bank {
    fn open(&mut self) -> usize {
        self.balances.push(0);
        self.balances.len() - 1
    }
}

/// The bank's steps: `open` keeps each account, `deposit` and `withdraw` draw one.
fn bank() -> Steps<Bank> {
    let accounts = handles::<usize>("account");
    let opened = accounts.clone();
    steps(Bank::default)
        .step("open", (), move |bank: &mut Bank, ()| {
            opened.keep(bank.open());
        })
        .step(
            "deposit",
            (accounts.clone(), cents()),
            |bank: &mut Bank, (account, cents)| bank.balances[account] += cents,
        )
        .step(
            "withdraw",
            (accounts, cents()),
            |bank: &mut Bank, (account, cents)| bank.balances[account] -= cents,
        )
        .invariant("no balance below zero", |bank| {
            bank.balances.iter().all(|cents| *cents >= 0)
        })
}

#[test]
fn a_step_draws_a_handle_an_earlier_step_kept_and_shows_it_made() {
    let message = failure(bank(), |property| property);
    assert!(
        message.starts_with(
            "invariant \"no balance below zero\" broke after step 2: withdraw(account1, 1)\n"
        ),
        "{message}"
    );
    assert!(
        message.contains(
            "  shrunk steps:\n    1. let account1 = open()\n    2. withdraw(account1, 1)\n  \
             pin it:\n    .example([\n        proptastic::step(\"open\", ()),\n        \
             proptastic::step(\"withdraw\", (proptastic::handle(\"account\", 1), 1_i64)),\n    \
             ])\n    // typed pins come from #[step_builder]\n"
        ),
        "{message}"
    );
}

#[test]
fn a_pinned_handle_is_its_own_run_s_and_a_step_with_none_live_is_skipped() {
    let pinned = |accounts: usize, number: usize| {
        let mut steps: Vec<Step> = (0..accounts).map(|_| step("open", ())).collect();
        steps.push(step("withdraw", (handle("account", number), 1_i64)));
        played(bank(), |mut property| property.example(steps).tries(0))
    };
    let message = pinned(2, 2).unwrap_err();
    assert!(
        message.contains(
            "  steps:\n    1. let account1 = open()\n    2. let account2 = open()\n    3. \
             withdraw(account2, 1)\n"
        ),
        "{message}"
    );
    assert_eq!(pinned(1, 2), Ok(()));
    assert_eq!(pinned(1, 0), Ok(()));
}

#[test]
fn a_step_with_no_handle_to_draw_is_skipped() {
    let taken = Rc::new(Cell::new(0));
    let counted = Rc::clone(&taken);
    let never_opened = steps(Bank::default).step(
        "withdraw",
        (handles::<usize>("account"), cents()),
        move |bank: &mut Bank, (account, cents)| {
            counted.set(counted.get() + 1);
            bank.balances[account] -= cents;
        },
    );
    assert_eq!(played(never_opened, |property| property.tries(30)), Ok(()));
    assert_eq!(taken.get(), 0);
}

#[test]
fn a_dropped_handle_is_drawn_no_more() {
    let accounts = handles::<usize>("account");
    let (opened, closing) = (accounts.clone(), accounts.clone());
    let closes = steps(Bank::default)
        .step("open", (), move |bank: &mut Bank, ()| {
            opened.keep(bank.open());
        })
        .step(
            "close",
            accounts.clone(),
            move |bank: &mut Bank, account| {
                bank.closed.push(account);
                closing.drop(&account);
            },
        )
        .step("deposit", accounts, |bank: &mut Bank, account| {
            assert!(
                !bank.closed.contains(&account),
                "account {account} is closed"
            );
        });
    assert_eq!(played(closes, |property| property.tries(200)), Ok(()));
}

#[test]
fn a_step_that_keeps_several_says_so_after_it() {
    let accounts = handles::<usize>("account");
    let opened = accounts.clone();
    let twice = steps(Bank::default)
        .step("open_two", (), move |bank: &mut Bank, ()| {
            opened.keep(bank.open());
            opened.keep(bank.open());
        })
        .step("spend", accounts, |bank: &mut Bank, account| {
            bank.balances[account] -= 1;
        })
        .invariant("no balance below zero", |bank| {
            bank.balances.iter().all(|cents| *cents >= 0)
        });
    let message = failure(twice, |property| property);
    assert!(
        message.contains(
            "  shrunk steps:\n    1. open_two()  // keeps account1, account2\n    2. \
             spend(account1)\n"
        ),
        "{message}"
    );
}

#[test]
fn a_step_s_failure_shows_what_it_kept() {
    let accounts = handles::<usize>("account");
    let opened = accounts.clone();
    let fails = steps(Bank::default).step("open", (), move |bank: &mut Bank, ()| {
        opened.keep(bank.open());
        assert!(bank.balances.is_empty(), "no more accounts");
    });
    let message = failure(fails, |property| property);
    assert!(
        message.starts_with("no more accounts\nstep 1 failed: let account1 = open()\n"),
        "{message}"
    );
}

#[test]
fn keeping_and_dropping_outside_a_step_do_nothing() {
    let accounts = handles::<usize>("account");
    assert_eq!(accounts.keep(3), 3);
    accounts.drop(&3);
    let pool = Pool::default();
    let (kept, numbers) = pool.taking(|| accounts.keep(4));
    assert_eq!((kept, numbers), (4, vec![handle("account", 1)]));
    assert_eq!(accounts.keep(5), 5);
    assert_eq!(pool.live("account"), [1]);
}

#[test]
fn an_argument_from_the_state_draws_what_the_step_can_take() {
    let drawn = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&drawn);
    let purse = steps(Purse::default)
        .step("pay", cents(), |purse: &mut Purse, cents| {
            purse.cents += cents
        })
        .step(
            "spend",
            from_state(|purse: &Purse| integers::<i64>().at_least(1).at_most(purse.cents)),
            move |purse: &mut Purse, cents| {
                seen.borrow_mut().push(cents);
                purse.cents -= cents;
            },
        )
        .when(|purse| purse.cents > 0)
        .invariant("never in debt", |purse| purse.cents >= 0);
    assert_eq!(played(purse, |property| property.tries(100)), Ok(()));
    assert!(drawn.borrow().len() > 20, "{:?}", drawn.borrow());
}

#[test]
fn a_pinned_argument_from_the_state_is_taken_as_written() {
    let purse = steps(Purse::default).step(
        "spend",
        from_state(|purse: &Purse| integers::<i64>().at_least(0).at_most(purse.cents)),
        |purse: &mut Purse, cents| purse.cents -= cents,
    );
    let purse = purse.invariant("never in debt", |purse| purse.cents >= 0);
    let message = failure(purse, |mut property| {
        property.example([step("spend", 5_i64)]).tries(0)
    });
    assert!(
        message.starts_with("invariant \"never in debt\" broke after step 1: spend(5)\n"),
        "{message}"
    );
}

/// Steps whose `open` fails at once, so a run of them ends at its first step taken.
fn failing_at_once() -> Steps<Bank> {
    let accounts = handles::<usize>("account");
    steps(Bank::default)
        .step("open", (), |bank: &mut Bank, ()| {
            assert!(bank.balances.len() > 9, "closed for the day");
        })
        .step("deposit", accounts, |_: &mut Bank, _| ())
}

#[test]
fn steps_drawn_as_the_run_goes_stop_where_it_ends() {
    let steps = failing_at_once();
    for seed in 0..20 {
        let run = steps.draw(&mut Source::random(seed));
        let opens = run.steps.iter().filter(|drawn| drawn.kind == 0).count();
        assert!(opens <= 1, "seed {seed}: {opens} opens drawn");
        if opens == 1 {
            assert_eq!(run.steps.last().map(|drawn| drawn.kind), Some(0));
        }
    }
    let broken = steps.invariant("never", |_| false);
    assert!(broken.draw(&mut Source::random(1)).is_empty());
}

#[test]
fn a_step_whose_precondition_doesn_t_hold_draws_no_arguments() {
    let skipped = steps(Purse::default)
        .step("spend", handles::<usize>("account"), |_: &mut Purse, _| ())
        .when(|_| false);
    let mut source = Source::random(3);
    let run = skipped.draw(&mut source);
    let flags = run.len() + 1;
    // A flag for each step and the one that stops, and a pick of one step, which draws nothing:
    // no choice for the handle.
    assert_eq!(source.choices().len(), flags + run.len());
}

#[test]
fn a_seed_or_its_choices_draw_the_same_run_again() {
    let steps = bank();
    let shown = |run: Run<Bank>| -> Vec<String> {
        run.steps
            .iter()
            .map(|drawn| drawn.told.said().shown.flat())
            .collect()
    };
    for seed in 0..10 {
        let mut source = Source::random(seed);
        let run = shown(steps.draw(&mut source));
        assert_eq!(shown(steps.draw(&mut Source::random(seed))), run);
        assert_eq!(
            shown(steps.draw(&mut Source::replay(&source.choices()))),
            run
        );
    }
}

#[test]
fn a_handle_drawn_as_another_type_fails_its_step_saying_so() {
    let opened = handles::<usize>("account");
    let mixed = steps(Bank::default)
        .step("open", (), move |bank: &mut Bank, ()| {
            opened.keep(bank.open());
        })
        .step("name", handles::<String>("account"), |_: &mut Bank, _| ());
    let message = failure(mixed, |property| property);
    assert!(
        message.starts_with(
            "proptastic: the handles \"account\" hold usize, and a step draws them as String: \
             give each name one type\n"
        ),
        "{message}"
    );
}

#[test]
fn handles_are_named_as_a_word_a_number_can_follow() {
    for name in ["account", "a", "Account_one", "a1b"] {
        assert_eq!(handles::<u8>(name).name(), name);
    }
    for name in ["", "1account", "account1", "an account", "_x", "über"] {
        assert_eq!(
            refused(|| {
                handles::<u8>(name);
            }),
            format!(
                "proptastic: handles are named as a word a number can follow, such as \
                 \"account\": {}",
                quoted(name)
            )
        );
    }
}

/// Choices that say another step every time, and pick the last step.
fn always_the_last() -> Source {
    let ones: Vec<Choice> = (0..400).map(|_| Choice { value: 1, bound: 1 }).collect();
    Source::replay(&Choices::from(ones))
}

/// Steps that draw handles, and `then`, which the choices of [`always_the_last`] take each time.
fn then<R: crate::CheckResult>(
    then: impl Fn(&mut Purse, ()) -> R + 'static,
    holds: bool,
) -> Steps<Purse> {
    steps(Purse::default)
        .step("spend", handles::<usize>("account"), |_: &mut Purse, _| ())
        .step("then", (), then)
        .invariant("holds", move |purse| holds || purse.cents == 0)
}

#[test]
fn steps_drawn_as_the_run_goes_are_drawn_until_the_run_ends_or_fifty() {
    let passes = then(|_: &mut Purse, ()| (), true);
    assert_eq!(always_the_last().draw(&passes).len(), LONGEST);
    let skips = then(|_: &mut Purse, ()| assume(false), true);
    assert_eq!(always_the_last().draw(&skips).len(), LONGEST);
    let fails = then(
        |purse: &mut Purse, ()| assert!(purse.cents > 0, "fails"),
        true,
    );
    assert_eq!(always_the_last().draw(&fails).len(), 1);
    let threw = then(|_: &mut Purse, ()| Err::<(), _>("threw"), true);
    assert_eq!(always_the_last().draw(&threw).len(), 1);
    let breaks = then(|purse: &mut Purse, ()| purse.cents += 1, false);
    assert_eq!(always_the_last().draw(&breaks).len(), 1);
}

#[test]
fn a_step_drawn_as_the_run_goes_is_a_span_of_its_flag_pick_and_arguments() {
    let choices: Vec<Choice> = [(1, 1), (0, 1), (0, 0), (1, 1), (1, 1), (0, 1)]
        .into_iter()
        .map(|(value, bound)| Choice { value, bound })
        .collect();
    let mut source = Source::spanned(&choices);
    source.draw(then(|_: &mut Purse, ()| (), true));
    assert_eq!(
        source.drawn().spans.text(),
        "steps[0,6){step[0,3){argument[2,3)} step[3,5){argument[5,5)}}"
    );
}
