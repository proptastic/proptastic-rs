//! Handles and arguments drawn from the state on threads (decision 109): drawn on the state the
//! first steps leave, the first steps taken as they're drawn, a thread's steps not.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use super::*;
use crate::{from_state, handle, handles};

/// A bank of four accounts, opened in turn, each paid 100 when it opens; its withdrawals check
/// the balance, then take, letting go of the lock between.
struct Bank {
    lock: Mutex<()>,
    opened: AtomicUsize,
    balances: [AtomicI64; 4],
}

impl Bank {
    fn new() -> Self {
        Self {
            lock: lock("bank"),
            opened: AtomicUsize::new(0),
            balances: Default::default(),
        }
    }

    fn open(&self) -> usize {
        let account = self.opened.fetch_add(1, Ordering::SeqCst) % 4;
        self.balances[account].store(100, Ordering::SeqCst);
        account
    }

    fn withdraw(&self, account: usize, amount: i64) {
        let balance = &self.balances[account];
        let covered = {
            let _held = self.lock.lock().unwrap();
            balance.load(Ordering::SeqCst) >= amount
        };
        if covered {
            let _held = self.lock.lock().unwrap();
            balance.fetch_sub(amount, Ordering::SeqCst);
        }
    }
}

/// The bank's steps: `open` keeps each account; `withdraw` draws one.
fn bank() -> SharedSteps<Bank> {
    let accounts = handles::<usize>("account");
    let opened = accounts.clone();
    shared_steps(Bank::new)
        .step("open", (), move |bank: &Bank, ()| {
            opened.keep(bank.open());
        })
        .step(
            "withdraw",
            (accounts, amounts()),
            |bank: &Bank, (account, amount)| bank.withdraw(account, amount),
        )
        .invariant("never overdrawn", |bank| {
            bank.balances
                .iter()
                .all(|balance| balance.load(Ordering::SeqCst) >= 0)
        })
}

#[test]
fn a_handle_the_first_steps_kept_is_drawn_on_the_threads() {
    let failure = played(bank(), 2, |chain| chain.tries(200)).unwrap_err();
    assert!(
        failure.contains("\n    first\n    1. let account1 = open()\n"),
        "{failure}"
    );
    assert!(
        failure.contains("proptastic::thread([proptastic::step(\"withdraw\", (proptastic::handle(\"account\", 1), "),
        "{failure}"
    );
    assert!(
        failure.contains("proptastic::first([proptastic::step(\"open\", ())]),"),
        "{failure}"
    );
}

#[test]
fn a_pinned_handle_is_its_schedule_s_and_one_never_kept_is_skipped() {
    let parts = |number: usize| {
        let withdraw = move || step("withdraw", (handle("account", number), 60_i64));
        vec![
            first([step("open", ())]),
            thread([withdraw()]),
            thread([withdraw()]),
        ]
    };
    let failure = played(bank(), 2, pinned(parts(1))).unwrap_err();
    assert!(
        failure.starts_with("invariant \"never overdrawn\" broke after the threads' steps\n"),
        "{failure}"
    );
    let skipped = played(bank(), 2, pinned(parts(2)));
    assert!(skipped.is_ok(), "{skipped:?}");
}

#[test]
fn a_handle_kept_on_a_thread_is_drawn_by_no_other_step() {
    let opened = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&opened);
    let accounts = handles::<usize>("account");
    let keeping = accounts.clone();
    let threads_only = shared_steps(Bank::new)
        .step("open", (), move |bank: &Bank, ()| {
            keeping.keep(bank.open());
        })
        .step("withdraw", accounts, move |_: &Bank, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        });
    let parts = vec![
        thread([step("open", ())]),
        thread([step("withdraw", handle("account", 1))]),
    ];
    assert!(played(threads_only, 2, pinned(parts)).is_ok());
    assert_eq!(opened.load(Ordering::SeqCst), 0);
}

#[test]
fn an_argument_from_the_state_draws_on_what_the_first_steps_left() {
    let paid = shared_steps(|| Account::new(0))
        .step("deposit", amounts(), |account: &Account, amount| {
            account.balance.fetch_add(amount, Ordering::SeqCst);
        })
        .step(
            "spend",
            from_state(|account: &Account| {
                integers::<i64>().at_least(0).at_most(account.balance())
            }),
            |account: &Account, amount| {
                account.withdraw(amount);
            },
        )
        .invariant("never overdrawn", |account| account.balance() >= 0);
    assert!(played(paid, 2, |chain| chain.tries(50)).is_ok());
}

#[test]
fn a_step_whose_precondition_doesn_t_hold_draws_no_arguments_and_a_thread_s_isn_t_placed() {
    let never = shared_steps(Bank::new)
        .step("withdraw", handles::<usize>("account"), |_: &Bank, _| ())
        .when(|_| false);
    let threads = Threads::new(never, 1).unwrap();
    let mut first = 0;
    for seed in 0..10 {
        let mut source = Source::random(seed);
        let run = threads.draw(&mut source);
        // Decisions 106 and 109: checked on the state it's drawn on. A first step is drawn
        // skipped, with no handle; one on a thread isn't placed at all.
        let shown: Vec<String> = run
            .first
            .iter()
            .map(|drawn| drawn.said.shown.flat())
            .collect();
        assert_eq!(shown, vec!["withdraw()"; run.first.len()]);
        assert!(run.threads[0].is_empty(), "seed {seed}");
        // Each step drawn is its flag, its part and its pick, and a stop flag ends them: on a
        // thread too, though it isn't placed, so more were drawn than the first steps.
        let steps = (source.choices().choices().len() - 1) / 3;
        first += usize::from(steps > run.first.len() && !run.first.is_empty());
    }
    assert!(first > 0);
}

/// An account's steps whose `spend` draws an amount the balance covers, from 1, a domain that
/// relies on `spend`'s precondition, a balance above 0: each time it's asked on a balance of 0,
/// where it would refuse an empty range, counted in `emptied`.
fn spending(emptied: &Arc<AtomicUsize>) -> SharedSteps<Account> {
    let counted = Arc::clone(emptied);
    shared_steps(|| Account::new(0))
        .step(
            "spend",
            from_state(move |account: &Account| {
                if account.balance() <= 0 {
                    counted.fetch_add(1, Ordering::SeqCst);
                }
                integers::<i64>().at_least(1).at_most(account.balance())
            }),
            |account: &Account, amount| {
                account.withdraw(amount);
            },
        )
        .when(|account| account.balance() > 0)
        .step("deposit", amounts(), |account: &Account, amount| {
            account.balance.fetch_add(amount, Ordering::SeqCst);
        })
}

#[test]
fn a_thread_step_whose_precondition_doesn_t_hold_leaves_its_domain_unasked() {
    let emptied = Arc::new(AtomicUsize::new(0));
    let threads = Threads::new(spending(&emptied), 2).unwrap();
    let mut spent = 0;
    for seed in 0..40 {
        let run = threads.draw(&mut Source::random(seed));
        for drawn in run.threads.iter().flatten() {
            let shown = drawn.said.shown.flat();
            assert_ne!(shown, "spend()", "seed {seed}");
            spent += usize::from(shown.starts_with("spend("));
        }
    }
    // A spend on a thread is drawn only after a first deposit, on a balance it covers.
    assert!(spent > 0);
    assert_eq!(emptied.load(Ordering::SeqCst), 0);
}

#[test]
fn a_thread_step_skipped_at_draw_isn_t_placed_and_leaves_the_choices_after_it_to_the_next() {
    use proptastic_files::choices::Choice;
    let emptied = Arc::new(AtomicUsize::new(0));
    // A spend on thread 1, then a deposit of 42 on thread 1, then stop: the spend's precondition
    // doesn't hold of a balance of 0, so it draws nothing and isn't placed, and the deposit's
    // amount is the choice right after its pick.
    let choices: Vec<Choice> = [(1, 1), (1, 1), (0, 1), (1, 1), (1, 1), (1, 1), (41, 99)]
        .into_iter()
        .chain([(0, 1)])
        .map(|(value, bound)| Choice { value, bound })
        .collect();
    let mut source = Source::spanned(&choices);
    let run = source.draw_in(Label::Draw, &Threads::new(spending(&emptied), 1).unwrap());
    let shown: Vec<String> = run.threads[0]
        .iter()
        .map(|drawn| drawn.said.shown.flat())
        .collect();
    assert_eq!(shown, ["deposit(42)"]);
    assert_eq!(
        source.drawn().spans.text(),
        "draw[0,8){steps[0,8){step[0,3) step[3,7){argument[6,7)}}}"
    );
    assert_eq!(emptied.load(Ordering::SeqCst), 0);
}

#[test]
fn a_first_step_that_fails_while_drawing_leaves_the_rest_drawn() {
    let accounts = handles::<usize>("account");
    let keeping = accounts.clone();
    let failing = shared_steps(Bank::new)
        .step("open", (), move |bank: &Bank, ()| {
            let account = keeping.keep(bank.open());
            assert!(account > 0, "the first account is the bank's");
        })
        .step("withdraw", accounts, |_: &Bank, _| ());
    let failure = played(failing, 2, |chain| chain.tries(100)).unwrap_err();
    assert!(
        failure.starts_with(
            "the first account is the bank's\nstep 1 of the first steps failed: open()\n"
        ),
        "{failure}"
    );
    assert!(
        failure.contains("\n    first\n    1. let account1 = open()\n"),
        "{failure}"
    );
}

#[test]
fn after_a_first_step_fails_while_drawing_no_later_one_is_taken() {
    let accounts = handles::<usize>("account");
    let keeping = accounts.clone();
    let failing = shared_steps(Bank::new)
        .step("open", (), move |bank: &Bank, ()| {
            keeping.keep(bank.open());
            assert!(bank.opened.load(Ordering::SeqCst) > 9, "closed");
        })
        .step("withdraw", accounts, |_: &Bank, _| ());
    let threads = Threads::new(failing, 1).unwrap();
    let mut drawn = Vec::new();
    for seed in 0..60 {
        let run = threads.draw(&mut Source::random(seed));
        drawn.extend(run.threads[0].iter().map(|step| step.said.shown.flat()));
    }
    assert!(
        drawn.contains(&"withdraw(account1)".to_string()),
        "{drawn:?}"
    );
    assert!(
        !drawn.contains(&"withdraw(account2)".to_string()),
        "{drawn:?}"
    );
}

#[test]
fn a_first_step_skipped_is_neither_counted_nor_shown() {
    let withdraw = |number: usize| step("withdraw", (handle("account", number), 60_i64));
    let parts = vec![
        first([withdraw(1), step("open", ())]),
        thread([withdraw(1)]),
        thread([withdraw(1)]),
    ];
    let failure = played(bank(), 2, pinned(parts)).unwrap_err();
    assert!(
        failure.contains("\n    first\n    1. let account1 = open()\n    thread 1"),
        "{failure}"
    );
}

#[test]
fn steps_that_draw_only_from_domains_draw_ahead_on_threads() {
    let never = shared_steps(|| Account::new(0))
        .step("withdraw", amounts(), |_: &Account, _| ())
        .when(|_| false);
    let threads = Threads::new(never, 1).unwrap();
    let mut first = 0;
    for seed in 0..20 {
        let mut tried = Source::random(seed);
        assert!(threads.draw_for_check(&mut tried).lent.is_none());
        let mut ahead = Source::random(seed);
        let run = threads.draw(&mut ahead);
        assert_eq!(tried.choices(), ahead.choices());
        for step in &run.first {
            assert_ne!(step.said.shown.flat(), "withdraw()");
            first += 1;
        }
    }
    assert!(first > 0);
}

/// Slots opened in turn, and the starts and the takes of the steps on them counted outside them.
struct Slots {
    opened: AtomicUsize,
}

/// Steps drawn as the run goes, on slots: `open` keeps one, and fails on a state's third; `use`
/// draws one kept. Each start and each take is counted in `counted`, which outlives `start`.
fn slots(counted: &Arc<[AtomicUsize; 2]>) -> SharedSteps<Slots> {
    let kept = handles::<usize>("slot");
    let keeping = kept.clone();
    let (starts, opens, uses) = (
        Arc::clone(counted),
        Arc::clone(counted),
        Arc::clone(counted),
    );
    shared_steps(move || {
        starts[0].fetch_add(1, Ordering::SeqCst);
        Slots {
            opened: AtomicUsize::new(0),
        }
    })
    .step("open", (), move |slots: &Slots, ()| {
        opens[1].fetch_add(1, Ordering::SeqCst);
        let slot = slots.opened.fetch_add(1, Ordering::SeqCst);
        assert!(slot < 2, "a third slot");
        keeping.keep(slot);
    })
    .step("use", kept, move |_: &Slots, _slot| {
        uses[1].fetch_add(1, Ordering::SeqCst);
    })
}

/// The starts and the takes `counted` counted while `run` ran, from none, and the line naming the
/// step that failed, if one did.
fn counting(
    counted: &[AtomicUsize; 2],
    run: impl FnOnce() -> Result<(), Outcome>,
) -> (usize, usize, Option<String>) {
    counted
        .iter()
        .for_each(|count| count.store(0, Ordering::SeqCst));
    let failed = match run() {
        Ok(()) => None,
        Err(Outcome::Failed(failure)) => failure.steps.and_then(|steps| steps.line()),
        Err(other) => Some(format!("{other:?}")),
    };
    let [starts, takes] = counted;
    (
        starts.load(Ordering::SeqCst),
        takes.load(Ordering::SeqCst),
        failed,
    )
}

#[test]
fn a_try_starts_and_takes_only_what_its_schedules_do() {
    // Decision 167: the try's first schedule draws the run as it takes the first steps, so the
    // try starts and takes exactly what playing its run, drawn already, does, and no more, and
    // ends where it does, as when a first step fails.
    let counted = Arc::new([AtomicUsize::new(0), AtomicUsize::new(0)]);
    let threads = Threads::new(slots(&counted), 2).unwrap();
    let (mut first, mut failed) = (0, 0);
    for seed in 0..40 {
        let mut source = Source::random(seed);
        let tried = counting(&counted, || {
            let run = threads.draw_for_check(&mut source);
            let lent = source.lent();
            let played = caught(|| threads.play(run, &mut Searched::default()));
            source.returned(lent);
            played
        });
        let drawn = threads.draw(&mut Source::replay(&source.choices()));
        first += drawn.first.len();
        let played = counting(&counted, || {
            caught(|| threads.play(drawn, &mut Searched::default()))
        });
        failed += usize::from(
            tried
                .2
                .as_deref()
                .is_some_and(|f| f.contains("of the first")),
        );
        assert_eq!(tried, played, "seed {seed}");
    }
    assert!(
        first > 0 && failed > 0,
        "{first} first steps, {failed} failed"
    );
}
