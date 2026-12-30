use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::time::Duration;

use super::*;
use crate::attempt::{Outcome, caught};
use crate::how_sure::Pointed;
use crate::settings::Settings;
use crate::stuck::stuck_after;
use crate::sync::{Mutex, lock, lock_of};
use crate::{Property, assume, elements, for_all, integers, record, step};

/// An account shared by the threads that pay out of it, every read and write of its balance under
/// its lock.
struct Account {
    lock: Mutex<()>,
    balance: AtomicI64,
}

impl Account {
    fn new(balance: i64) -> Self {
        Self {
            lock: lock("account"),
            balance: AtomicI64::new(balance),
        }
    }

    fn balance(&self) -> i64 {
        self.balance.load(Ordering::SeqCst)
    }

    /// Withdraws `amount` if the balance covers it, holding the lock from the check to the take.
    fn withdraw(&self, amount: i64) -> bool {
        let _held = self.lock.lock().unwrap();
        if self.balance() < amount {
            return false;
        }
        self.balance.fetch_sub(amount, Ordering::SeqCst);
        true
    }

    /// Check then act: the balance checked under the lock, then taken under it again.
    fn withdraw_in_two(&self, amount: i64) -> bool {
        let covered = {
            let _held = self.lock.lock().unwrap();
            self.balance() >= amount
        };
        if !covered {
            return false;
        }
        let _held = self.lock.lock().unwrap();
        self.balance.fetch_sub(amount, Ordering::SeqCst);
        true
    }
}

fn amounts() -> impl Domain<i64> {
    integers::<i64>().at_least(1).at_most(100)
}

/// Withdrawals from an account of 100 that holds its lock throughout.
fn held() -> SharedSteps<Account> {
    shared_steps(|| Account::new(100))
        .step("withdraw", amounts(), |account: &Account, amount| {
            account.withdraw(amount);
        })
        .invariant("never overdrawn", |account| account.balance() >= 0)
}

/// Withdrawals from an account of 100 that checks, then takes, letting go between.
fn check_then_act() -> SharedSteps<Account> {
    shared_steps(|| Account::new(100))
        .step("withdraw", amounts(), |account: &Account, amount| {
            account.withdraw_in_two(amount);
        })
        .invariant("never overdrawn", |account| account.balance() >= 0)
}

/// A fresh directory for one test's files.
fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-threads-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The settings for a run whose files go under `dir`, with no corpus and nothing replayed, and
/// `variables`.
fn settings(dir: &Path, variables: &[(&str, &str)]) -> Result<Settings, String> {
    let mut map: HashMap<String, String> = HashMap::from([
        (
            "PROPTASTIC_DIR".into(),
            dir.join("out").display().to_string(),
        ),
        ("PROPTASTIC_CORPUS".into(), "off".into()),
        ("PROPTASTIC_REPLAY".into(), "false".into()),
    ]);
    for (name, value) in variables {
        map.insert((*name).into(), (*value).into());
    }
    Settings::read(&|name| map.get(name).cloned())
}

/// Steps on threads, as a chain makes them.
type Chain<S> = Property<Threaded<S>, Threads<S>>;

/// How `steps` on `threads` threads, seeded 0x5eed and made as `chain` says, ended: what a pass
/// claimed, or the failure.
fn played<S: Send + Sync + 'static>(
    steps: SharedSteps<S>,
    threads: usize,
    chain: impl FnOnce(Chain<S>) -> Chain<S>,
) -> Result<String, String> {
    let dir = scratch();
    let property = chain(for_all(steps).threads(threads).seed(0x5eed));
    let ended = property.played(settings(&dir, &[]), &Pointed::new());
    let _ = std::fs::remove_dir_all(&dir);
    ended
}

/// The withdrawals `amounts` on each thread, pinned.
fn withdrawals(amounts: &[&[i64]]) -> Vec<Part> {
    amounts
        .iter()
        .map(|amounts| thread(amounts.iter().map(|&amount| step("withdraw", amount))))
        .collect()
}

/// `chain`, its random tries none, with `parts` pinned.
fn pinned<S: Send + Sync + 'static>(parts: Vec<Part>) -> impl FnOnce(Chain<S>) -> Chain<S> {
    move |chain| chain.tries(0).example(parts)
}

#[test]
fn an_account_that_holds_its_lock_passes_saying_what_it_searched() {
    let claim = played(held(), 2, |chain| chain.tries(30)).unwrap();
    let (line, sure) = claim.split_once('\n').unwrap();
    let searched = line
        .strip_prefix("passed on 2 threads, 30 runs (every schedule with up to 2 preemptions: ")
        .and_then(|rest| {
            rest.strip_suffix(
                ") · no deadlock · held \"never overdrawn\" · each fits an order of its steps, one \
                 at a time",
            )
        });
    assert!(searched.is_some(), "{claim}");
    assert_eq!(
        sure,
        "  how sure: 0 of 30 runs failed, so under 9.6% of runs drawn this way fail it (95% \
         confidence)\n       why: https://docs.proptastic.io/concepts/how-sure-is-a-pass/"
    );
}

#[test]
fn a_pinned_pass_claims_no_more_than_its_example() {
    let claim = played(held(), 2, pinned(withdrawals(&[&[60], &[60]]))).unwrap();
    assert_eq!(
        claim,
        "passed on 2 threads, 1 run (every schedule with up to 2 preemptions: 6) · no deadlock · \
         held \"never overdrawn\" · each fits an order of its steps, one at a time"
    );
    let bare = shared_steps(|| Account::new(100)).step(
        "withdraw",
        amounts(),
        |account: &Account, amount| {
            account.withdraw(amount);
        },
    );
    let claim = played(bare, 1, |chain| chain.tries(1)).unwrap();
    assert!(claim.starts_with("passed on 1 thread, 1 run ("), "{claim}");
    assert!(
        claim.contains(
            ") · no deadlock · each fits an order of its steps, one at a time\n  how sure: 0 of 1 \
             run failed, so under 95% of"
        ),
        "{claim}"
    );
}

/// A lock taken and let go, again and again: many points, so many schedules.
struct Busy {
    lock: Mutex<()>,
}

fn busy() -> SharedSteps<Busy> {
    shared_steps(|| Busy { lock: lock("busy") }).step("churn", (), |busy: &Busy, ()| {
        for _ in 0..10 {
            drop(busy.lock.lock().unwrap());
        }
    })
}

#[test]
fn a_run_past_the_cap_claims_only_the_bounds_it_finished() {
    let churn = || thread((0..3).map(|_| step("churn", ())));
    let claim = played(busy(), 2, pinned(vec![churn(), churn()])).unwrap();
    assert!(
        claim.starts_with("passed on 2 threads, 1 run (every schedule with up to 1 preemption: "),
        "{claim}"
    );
}

#[test]
fn the_schedule_that_reaches_the_cap_still_runs() {
    let steps = Threads::new(held(), 1).unwrap();
    let run = steps.pinned(withdrawals(&[&[1]]));
    let searched = |mut schedules| {
        let mut checked = HashSet::new();
        steps.within(&run, 0, (&mut schedules, &mut checked), None)
    };
    assert_eq!(searched(MOST_SCHEDULES - 1), Ok(1));
    assert_eq!(searched(MOST_SCHEDULES), Err(0));
}

#[test]
fn a_history_checked_before_is_not_searched_again() {
    // Both withdrawals paid, which no order gives. Each search fails on the first such history it
    // hasn't seen, and there are a few, told apart by which steps overlapped: once every one has
    // been refused, none is left to fail on.
    let steps = Threads::new(recorded_check_then_act(), 2).unwrap();
    let run = steps.pinned(withdrawals(&[&[1], &[100]]));
    let mut checked = HashSet::new();
    let mut searched = || {
        let search = || steps.within(&run, 1, (&mut 0, &mut checked), None);
        caught(search)
    };
    let refused = (0..50).take_while(|_| searched().is_err()).count();
    assert!((1..50).contains(&refused), "{refused}");
}

#[test]
fn check_then_act_breaks_the_invariant_and_shrinks_to_a_withdrawal_on_each_thread() {
    let failure = played(check_then_act(), 2, |chain| chain.tries(30)).unwrap_err();
    assert!(
        failure.starts_with("invariant \"never overdrawn\" broke after the threads' steps\n\n"),
        "{failure}"
    );
    assert!(
        failure.contains("\n  shrunk steps:\n    thread 1 "),
        "{failure}"
    );
    assert!(
        failure.contains("paused before it takes \"account\""),
        "{failure}"
    );
    assert!(!failure.contains("2. withdraw"), "{failure}");
    assert!(
        failure.contains(
            "\n  pin it:\n    .example([\n        proptastic::thread([proptastic::step(\"withdraw\", "
        ),
        "{failure}"
    );
}

#[test]
fn a_seed_gives_the_same_report_every_time() {
    let report = || {
        let failure = played(check_then_act(), 2, |chain| chain.seed(7).tries(30)).unwrap_err();
        failure.split_once("\n  saved:").unwrap().0.to_string()
    };
    let first = report();
    for _ in 0..3 {
        assert_eq!(report(), first);
    }
}

#[test]
fn a_pinned_example_tries_every_schedule_and_prints_the_interleaving() {
    let failure = played(check_then_act(), 2, pinned(withdrawals(&[&[60], &[60]]))).unwrap_err();
    let report = failure
        .split_once("\n  saved:")
        .map_or(&*failure, |(report, _)| report);
    let expected = format!(
        "invariant \"never overdrawn\" broke after the threads' steps\n\n\
         a_pinned_example_tries_every_schedule_and_prints_the_interleaving failed on example 1 of \
         1\n  \
         steps:\n    \
         thread 1                                thread 2\n    \
         1. withdraw(60)\n         \
         locks and unlocks \"account\"\n         \
         paused before it takes \"account\"\n                                            \
         1. withdraw(60)\n                                                 \
         locks and unlocks \"account\"\n                                                 \
         locks and unlocks\n         \
         locks and unlocks\n  \
         failed at:\n    \
         {}:77:10",
        file!().replace('\\', "/")
    );
    assert_eq!(report.replace('\\', "/"), expected);
}

/// Two books, each with a lock; a move holds both, from the one it takes from.
struct Books {
    london: Mutex<()>,
    new_york: Mutex<()>,
}

impl Books {
    fn book(&self, name: &str) -> &Mutex<()> {
        if name == "London" {
            &self.london
        } else {
            &self.new_york
        }
    }
}

fn moves() -> SharedSteps<Books> {
    let books = || elements(["London", "NewYork"]).map(str::to_string);
    shared_steps(|| Books {
        london: lock("London"),
        new_york: lock("NewYork"),
    })
    .step("move", (books(), books()), |books: &Books, (from, to)| {
        assume(from != to);
        let _from = books.book(&from).lock().unwrap();
        let _to = books.book(&to).lock().unwrap();
    })
}

#[test]
fn a_deadlock_is_named_lock_by_lock_and_shrunk() {
    let failure = played(moves(), 2, |chain| chain.tries(50)).unwrap_err();
    assert!(
        failure.starts_with(
            "deadlock: thread 1 holds \"NewYork\", waits for \"London\"; thread 2 holds \
             \"London\", waits for \"NewYork\"\n\n"
        ),
        "{failure}"
    );
    assert!(
        failure.contains("\n    1. move(\"NewYork\", \"London\")\n"),
        "{failure}"
    );
    assert!(failure.contains("waits for \"NewYork\"\n"), "{failure}");
    assert!(!failure.contains("failed at:"), "{failure}");
    assert!(!failure.contains("2. move"), "{failure}");
}

#[test]
fn taking_a_lock_again_on_its_own_thread_is_a_deadlock() {
    let twice = shared_steps(|| lock("again")).step("twice", (), |again: &Mutex<()>, ()| {
        let _first = again.lock().unwrap();
        let _second = again.lock().unwrap();
    });
    let failure = played(twice, 1, pinned(vec![thread([step("twice", ())])])).unwrap_err();
    assert!(
        failure.starts_with("deadlock: thread 1 holds \"again\", waits for \"again\"\n"),
        "{failure}"
    );
}

#[test]
fn a_failure_on_threads_never_says_a_wake_may_have_been_deferred() {
    crate::threads::tasks::alone::saw_unwoken();
    let twice = shared_steps(|| lock("again")).step("twice", (), |again: &Mutex<()>, ()| {
        let _first = again.lock().unwrap();
        let _second = again.lock().unwrap();
    });
    let failure = played(twice, 1, pinned(vec![thread([step("twice", ())])])).unwrap_err();
    assert!(
        !failure.contains(crate::threads::tasks::alone::HEDGE),
        "{failure}"
    );
}

/// Withdrawals that fail on 50 or more.
fn picky() -> SharedSteps<Account> {
    shared_steps(|| Account::new(100)).step("withdraw", amounts(), |account: &Account, amount| {
        assert!(amount < 50, "too much: {amount}");
        account.withdraw(amount);
    })
}

#[test]
fn a_step_s_own_failure_names_its_thread() {
    let failure = played(picky(), 2, pinned(withdrawals(&[&[1], &[1, 60]]))).unwrap_err();
    assert!(
        failure.starts_with("too much: 60\nstep 2 of thread 2 failed: withdraw(60)\n\n"),
        "{failure}"
    );
    assert!(failure.contains(&format!("{}:", file!())), "{failure}");
}

#[test]
fn a_failing_step_on_a_thread_shrinks_keeping_its_own_failure() {
    let failure = played(picky(), 2, |chain| chain.tries(100)).unwrap_err();
    assert!(failure.starts_with("too much: 50\nstep 1 of "), "{failure}");
    assert!(failure.contains("pin it:"), "{failure}");
}

#[test]
fn the_first_steps_are_taken_before_the_threads_and_shown_above_them() {
    let deposits = shared_steps(|| Account::new(0))
        .step("deposit", amounts(), |account: &Account, amount| {
            let _held = account.lock.lock().unwrap();
            account.balance.fetch_add(amount, Ordering::SeqCst);
        })
        .step("withdraw", amounts(), |account: &Account, amount| {
            account.withdraw_in_two(amount);
        })
        .invariant("never overdrawn", |account| account.balance() >= 0);
    let failure = played(deposits, 2, |chain| chain.tries(100)).unwrap_err();
    assert!(
        failure.contains("\n    first\n    1. deposit("),
        "{failure}"
    );
    assert!(
        failure.contains("proptastic::first([proptastic::step(\"deposit\", "),
        "{failure}"
    );
}

/// Deposits, but of less than 100, and spending, which mustn't overdraw.
fn spending() -> SharedSteps<Account> {
    shared_steps(|| Account::new(0))
        .step("deposit", amounts(), |account: &Account, amount| {
            assert!(amount < 100, "too much");
            account.balance.fetch_add(amount, Ordering::SeqCst);
        })
        .when(|account| account.balance() < 1_000)
        .step("spend", amounts(), |account: &Account, amount| {
            account.balance.fetch_sub(amount, Ordering::SeqCst);
        })
        .invariant("never overdrawn", |account| account.balance() >= 0)
}

/// `chain`, with `steps` pinned first and nothing on two threads.
fn first_of(steps: Vec<Step>) -> impl FnOnce(Chain<Account>) -> Chain<Account> {
    pinned(vec![first(steps), thread([]), thread([])])
}

#[test]
fn a_first_step_that_fails_ends_the_run() {
    let deposits = vec![step("deposit", 1_i64), step("deposit", 100_i64)];
    let failed = played(spending(), 2, first_of(deposits)).unwrap_err();
    assert!(
        failed.starts_with("too much\nstep 2 of the first steps failed: deposit(100)\n\n"),
        "{failed}"
    );
    assert!(
        failed.contains("\n    first\n    1. deposit(1)\n    2. deposit(100)\n"),
        "{failed}"
    );
}

#[test]
fn a_first_step_that_breaks_an_invariant_ends_the_run() {
    let spent = vec![step("deposit", 1_i64), step("spend", 2_i64)];
    let broke = played(spending(), 2, first_of(spent)).unwrap_err();
    assert!(
        broke
            .starts_with("invariant \"never overdrawn\" broke after step 2 of the first steps\n\n"),
        "{broke}"
    );
    assert!(
        broke.contains("\n    first\n    1. deposit(1)\n    2. spend(2)\n  failed at:"),
        "{broke}"
    );
}

#[test]
fn steps_that_decide_by_more_than_their_state_are_said_to() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let fickle = shared_steps(|| lock("fickle")).step("fickle", (), |fickle: &Mutex<()>, ()| {
        if CALLS.fetch_add(1, Ordering::SeqCst) % 3 == 0 {
            drop(fickle.lock().unwrap());
        }
    });
    let fickle_thread = || thread([step("fickle", ()), step("fickle", ())]);
    let failure = played(fickle, 2, pinned(vec![fickle_thread(), fickle_thread()])).unwrap_err();
    assert!(failure.starts_with(explorer::DIFFERENTLY), "{failure}");
}

#[test]
fn how_a_step_ended_is_shown_under_it() {
    let refusing = shared_steps(|| Account::new(100))
        .step("withdraw", amounts(), |account: &Account, amount| {
            if amount > 50 {
                return Err(format!("{amount} is too much"));
            }
            assume(amount > 1);
            account.withdraw(amount);
            Ok(())
        })
        .invariant("nothing taken", |account| account.balance() == 100);
    let failure = played(refusing, 1, pinned(withdrawals(&[&[60, 1, 2]]))).unwrap_err();
    assert!(
        failure.contains(
            "    thread 1\n    1. withdraw(60)\n       → threw \"60 is too much\"\n    \
             2. withdraw(1)\n       → skipped\n    3. withdraw(2)\n         locks and unlocks \
             \"account\"\n"
        ),
        "{failure}"
    );
}

#[test]
fn a_precondition_skips_a_step_on_its_thread() {
    let once = shared_steps(|| Account::new(100))
        .step("withdraw", amounts(), |account: &Account, amount| {
            account.withdraw(amount);
        })
        .when(|account| account.balance() == 100)
        .invariant("one withdrawal", |account| account.balance() > 0);
    let claim = played(once, 1, pinned(withdrawals(&[&[60, 60]]))).unwrap();
    assert!(
        claim.starts_with("passed on 1 thread, 1 run (every schedule with up to 2 preemptions: 1)"),
        "{claim}"
    );
}

#[test]
fn a_pin_is_a_thread_for_each_thread_after_any_first() {
    let pinned = |parts: Vec<Part>| {
        let steps = Threads::new(held(), 2).unwrap();
        caught(|| {
            steps.pinned(parts);
        })
        .err()
    };
    let refused = |parts| match pinned(parts) {
        Some(Outcome::Failed(failure)) => failure.message,
        other => panic!("{:?}", other.is_none()),
    };
    assert_eq!(
        refused(withdrawals(&[&[1]])),
        "proptastic: an example of steps on 2 threads is 2 thread([…])s: 1 given"
    );
    let late = vec![thread([]), first([]), thread([])];
    assert_eq!(
        refused(late),
        "proptastic: first([…]) goes before the thread([…])s, once"
    );
    let unknown = vec![thread([step("deposit", 1_i64)]), thread([])];
    assert_eq!(
        refused(unknown),
        "proptastic: there's no step called \"deposit\""
    );
    let mistyped = vec![thread([step("withdraw", 1_i32)]), thread([])];
    assert_eq!(
        refused(mistyped),
        "proptastic: step \"withdraw\" takes i64, and the example gives i32: write each argument \
         as its type, such as 1_i64"
    );
    assert!(
        pinned(vec![
            first([step("withdraw", 1_i64)]),
            thread([]),
            thread([])
        ])
        .is_none()
    );
}

#[test]
fn threads_are_one_to_eight_over_at_least_one_step() {
    assert_eq!(
        Threads::new(held(), 0).err().unwrap(),
        "proptastic: .threads(n) takes 1 to 8 threads: 0"
    );
    assert_eq!(
        Threads::new(held(), 9).err().unwrap(),
        "proptastic: .threads(n) takes 1 to 8 threads: 9"
    );
    assert!(Threads::new(held(), 1).is_ok());
    assert!(Threads::new(held(), 8).is_ok());
    let refused = played(shared_steps(|| ()), 2, |chain| chain).unwrap_err();
    assert_eq!(
        refused,
        "proptastic: shared_steps(…) needs at least one .step(…) to take"
    );
}

#[test]
fn a_run_is_shown_as_its_counts_where_there_s_no_interleaving() {
    let steps = Threads::new(held(), 2).unwrap();
    let parts = vec![
        first([step("withdraw", 1_i64)]),
        thread([]),
        thread([step("withdraw", 2_i64)]),
    ];
    let run = steps.pinned(parts);
    assert_eq!(run.showing(false).text(100), "1 first, then 0 and 1 steps");
}

#[test]
fn each_part_takes_two_steps_on_average_and_at_most_five() {
    let steps = Threads::new(held(), 2).unwrap();
    let mut drawn = 0;
    let mut longest = 0;
    for seed in 0..400 {
        let run = steps.draw(&mut Source::random(seed));
        assert_eq!(run.threads.len(), 2);
        let parts = std::iter::once(&run.first).chain(&run.threads);
        for part in parts {
            drawn += part.len();
            longest = longest.max(part.len());
        }
    }
    assert_eq!(longest, LONGEST);
    let average = drawn as f64 / 1_200.0;
    assert!((1.5..2.2).contains(&average), "{average}");
    let one = held().draw(&mut Source::random(1));
    assert_eq!(one.threads.len(), 1);
}

#[test]
fn a_pass_on_threads_is_counted_as_runs_on_threads() {
    let dir = scratch();
    let property = for_all(held()).threads(2).seed(1).tries(3);
    let claim = property
        .played(settings(&dir, &[]), &Pointed::new())
        .unwrap();
    assert!(claim.contains("how sure: 0 of 3 runs failed"), "{claim}");
    let events = std::fs::read_dir(dir.join("out").join("events")).unwrap();
    let events: Vec<String> = events
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    assert!(
        events[0].contains("\"unit\":\"threadedRuns\""),
        "{events:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The token of the one failure under `dir`.
fn token(dir: &Path) -> String {
    let mut events = std::fs::read_dir(dir.join("out").join("events")).unwrap();
    let event = std::fs::read_to_string(events.next().unwrap().unwrap().path()).unwrap();
    proptastic_files::events::token(&event).unwrap().unwrap()
}

#[test]
fn a_replay_token_s_run_on_threads_claims_nothing() {
    let dir = scratch();
    let played = |fails: bool, variables: &[(&str, &str)]| {
        let steps = shared_steps(|| Account::new(100)).step("look", (), move |account, ()| {
            assert!(!fails || account.balance() > 100, "looked");
        });
        for_all(steps)
            .threads(2)
            .seed(1)
            .tries(3)
            .played(settings(&dir, variables), &Pointed::new())
    };
    played(true, &[]).unwrap_err();
    let replay = token(&dir);
    let ended = played(false, &[("PROPTASTIC_REPLAY", &replay)]);
    assert_eq!(ended, Ok(String::new()));
}

/// Withdrawals from an account of 100 that checks, then takes, each recording whether it paid.
fn recorded_check_then_act() -> SharedSteps<Account> {
    shared_steps(|| Account::new(100)).step("withdraw", amounts(), |account: &Account, amount| {
        record(account.withdraw_in_two(amount))
    })
}

#[test]
fn answers_no_order_gives_fail_saying_what_each_thread_saw_and_which_steps_overlapped() {
    let pins = withdrawals(&[&[1], &[100]]);
    let failure = played(recorded_check_then_act(), 2, pinned(pins)).unwrap_err();
    assert!(
        failure.starts_with(
            "no order of the threads' steps, one at a time, gives what they saw\n  \
             they saw:       thread 1: withdraw(1) → true\n                  \
             thread 2: withdraw(100) → true\n  \
             one at a time:  withdraw(100) → true, then withdraw(1) → false\n                  \
             withdraw(1) → true,   then withdraw(100) → false\n  \
             thread 1's withdraw(1) → true began before thread 2's withdraw(100) and ended after \
             it\n\n"
        ),
        "{failure}"
    );
    assert!(failure.contains("\n       → true\n"), "{failure}");
}

#[test]
fn a_race_found_at_random_shrinks_to_two_withdrawals_that_can_t_both_be_paid() {
    let failure = played(recorded_check_then_act(), 2, |chain| chain.tries(30)).unwrap_err();
    assert!(
        failure.starts_with("no order of the threads' steps, one at a time, gives what they saw\n"),
        "{failure}"
    );
    assert!(!failure.contains("2. withdraw"), "{failure}");
    assert!(!failure.contains("first"), "{failure}");
}

/// A tally whose count is read and written under separate holds of its lock, each step recording
/// the count it left.
struct Tally {
    lock: Mutex<i64>,
}

impl Tally {
    fn add(&self) -> i64 {
        let read = *self.lock.lock().unwrap();
        *self.lock.lock().unwrap() = read + 1;
        read + 1
    }
}

#[test]
fn many_orders_tried_show_the_furthest_and_count_the_rest() {
    let tally = shared_steps(|| Tally {
        lock: lock_of("tally", 0),
    })
    .step("add", (), |tally: &Tally, ()| record(tally.add()));
    let add = || step("add", ());
    let parts = vec![
        thread([add()]),
        thread([add()]),
        thread([add(), add(), add(), add(), add()]),
    ];
    let failure = played(tally, 3, pinned(parts)).unwrap_err();
    let said = [
        "no order of the threads' steps, one at a time, gives what they saw",
        "  they saw:       thread 1: add() → 1",
        "                  thread 2: add() → 2",
        "                  thread 3: add() → 2, add() → 3, add() → 4, add() → 5, add() → 6",
        "  one at a time:  add() → 1, then add() → 2, then add() → 3, then add() → 4, then add() → 5,",
        "                    then add() → 6, then add() → 7",
        "                  add() → 1, then add() → 2, then add() → 3, then add() → 4, then add() → 5,",
        "                    then add() → 6",
        "                  add() → 1, then add() → 2, then add() → 3, then add() → 4, then add() → 5",
        "                  add() → 1, then add() → 2, then add() → 3, then add() → 4",
        "                  1 more order tried, none further",
        "  thread 2's add() → 2 began before thread 3's add() (step 1) and ended after it",
        "",
    ];
    assert!(failure.starts_with(&said.join("\n")), "{failure}");
}

/// A count whose increment reads and writes under separate holds of its lock.
struct Count {
    value: Mutex<i64>,
}

impl PartialEq for Count {
    fn eq(&self, other: &Self) -> bool {
        *self.value.lock().unwrap() == *other.value.lock().unwrap()
    }
}

impl std::fmt::Debug for Count {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "count {}", *self.value.lock().unwrap())
    }
}

fn counts() -> SharedSteps<Count> {
    shared_steps(|| Count {
        value: lock_of("count", 0),
    })
    .step("increment", (), |count: &Count, ()| {
        let read = *count.value.lock().unwrap();
        *count.value.lock().unwrap() = read + 1;
    })
}

#[test]
fn a_lost_update_shows_in_the_state_even_with_no_answers() {
    let failure = played(counts().compared(), 2, |chain| chain.seed(1)).unwrap_err();
    assert!(
        failure.starts_with(
            "no order of the threads' steps, one at a time, gives what they saw\n  \
             they saw:          thread 1: increment()\n                     \
             thread 2: increment()\n  \
             one at a time:     increment(), then increment(), and the state ends as count 2\n  \
             the threads left:  count 1\n  \
             thread 1's increment() began before thread 2's increment() and ended after it\n\n"
        ),
        "{failure}"
    );
    let claim = played(counts(), 2, |chain| chain.seed(1).tries(5));
    assert!(claim.is_ok(), "{claim:?}");
}

#[test]
fn an_invariant_one_step_breaks_is_reported_as_its_own() {
    for seed in 1..=10 {
        let counted = counts()
            .compared()
            .invariant("counts every increment", |count| {
                *count.value.lock().unwrap() != 1
            });
        let failure = played(counted, 2, |chain| chain.seed(seed)).unwrap_err();
        assert!(
            failure.starts_with(
                "invariant \"counts every increment\" broke after step 1 of the first steps"
            ),
            "{failure}"
        );
        assert!(
            failure.contains("    first\n    1. increment()\n  pin it:"),
            "{failure}"
        );
    }
}

/// Steps on one lock: taking it once, and taking it twice, which no thread can.
fn relocks() -> SharedSteps<Mutex<()>> {
    shared_steps(|| lock("a"))
        .step("once", (), |a: &Mutex<()>, ()| drop(a.lock().unwrap()))
        .step("twice", (), |a: &Mutex<()>, ()| {
            let _first = a.lock().unwrap();
            let _second = a.lock().unwrap();
        })
}

#[test]
fn a_deadlock_names_only_the_threads_that_wait_and_what_each_holds() {
    let parts = vec![
        thread([step("twice", ())]),
        thread([step("once", ())]),
        thread([]),
    ];
    let failure = played(relocks(), 3, pinned(parts)).unwrap_err();
    assert!(
        failure.starts_with(
            "deadlock: thread 1 holds \"a\", waits for \"a\"; thread 2 holds nothing, waits for \
             \"a\"\n"
        ),
        "{failure}"
    );
    let parts = vec![
        thread([step("once", ())]),
        thread([step("twice", ())]),
        thread([]),
    ];
    let failure = played(relocks(), 3, pinned(parts)).unwrap_err();
    assert!(
        failure.starts_with("deadlock: thread 2 holds \"a\", waits for \"a\"\n"),
        "{failure}"
    );
}

/// Two locks: a step that holds one while it takes the other twice, a point between, and a step
/// that takes the first.
struct Pair {
    a: Mutex<()>,
    b: Mutex<()>,
}

fn pair() -> SharedSteps<Pair> {
    shared_steps(|| Pair {
        a: lock("a"),
        b: lock("b"),
    })
    .step("both", (), |pair: &Pair, ()| {
        let _b = pair.b.lock().unwrap();
        drop(pair.a.lock().unwrap());
        points::point("reads the pair");
        drop(pair.a.lock().unwrap());
    })
    .step("b", (), |pair: &Pair, ()| drop(pair.b.lock().unwrap()))
}

#[test]
fn a_thread_waiting_for_a_lock_goes_on_only_once_that_lock_is_let_go() {
    let parts = vec![thread([step("both", ())]), thread([step("b", ())])];
    let claim = played(pair(), 2, pinned(parts)).unwrap();
    assert!(
        claim.starts_with(
            "passed on 2 threads, 1 run (every schedule with up to 2 preemptions: 15) · no \
             deadlock"
        ),
        "{claim}"
    );
}

#[test]
fn a_point_in_the_code_is_one_a_preemption_names() {
    static ON_A_SCHEDULE: AtomicUsize = AtomicUsize::new(0);
    let gap = shared_steps(|| Account::new(100))
        .step("withdraw", amounts(), |account: &Account, amount| {
            let on = points::point("reads the balance");
            ON_A_SCHEDULE.fetch_add(usize::from(on), Ordering::SeqCst);
            let balance = account.balance();
            if balance >= amount {
                points::point("writes the balance");
                account.balance.fetch_sub(amount, Ordering::SeqCst);
            }
        })
        .invariant("never overdrawn", |account| account.balance() >= 0);
    let failure = played(gap, 2, pinned(withdrawals(&[&[60], &[60]]))).unwrap_err();
    assert!(
        failure.contains("paused before it writes the balance"),
        "{failure}"
    );
    assert!(ON_A_SCHEDULE.load(Ordering::SeqCst) > 0);
}

#[test]
fn a_step_s_name_is_its_own() {
    let twice = caught(|| {
        held().step("withdraw", (), |_: &Account, ()| ());
    });
    match twice {
        Err(Outcome::Failed(failure)) => assert_eq!(
            failure.message,
            "proptastic: there's a step called \"withdraw\" already: a pin names a step by its name"
        ),
        other => panic!("{:?}", other.is_ok()),
    }
    let other = caught(|| {
        held().step("deposit", (), |_: &Account, ()| ());
    });
    assert!(other.is_ok());
}

#[test]
fn a_run_draws_each_step_as_a_span_of_its_flag_part_pick_and_argument() {
    use proptastic_files::choices::Choice;
    let choices: Vec<Choice> = [(1, 1), (2, 2), (0, 0), (4, 99), (0, 1), (6, 99)]
        .into_iter()
        .map(|(value, bound)| Choice { value, bound })
        .collect();
    let mut source = Source::spanned(&choices);
    let run = source.draw_in(Label::Draw, &Threads::new(held(), 2).unwrap());
    assert_eq!(run.threads[1].len(), 1);
    assert_eq!(
        source.drawn().spans.text(),
        "draw[0,5){steps[0,5){step[0,4){argument[3,4)}}}"
    );
    // Drawn as a part of a domain of one's own, the steps' span ends where they do.
    let mut source = Source::spanned(&choices);
    source.draw(Threads::new(held(), 2).unwrap());
    source.draw_in(Label::Field, &amounts());
    assert_eq!(
        source.drawn().spans.text(),
        "steps[0,5){step[0,4){argument[3,4)}} field[5,6)"
    );
}

#[test]
fn explained_a_pass_on_threads_says_how_sure_at_length_and_points_to_the_guide_once() {
    let dir = scratch();
    let explain = [("PROPTASTIC_EXPLAIN", "on")];
    let pointed = Pointed::new();
    let first = for_all(held()).threads(2).seed(1).tries(3);
    let first = first.played(settings(&dir, &explain), &pointed).unwrap();
    let (_, told) = first
        .split_once("\n  how sure: 0 of 3 runs failed")
        .unwrap();
    let facts: Vec<&str> = told
        .lines()
        .filter(|line| !line.starts_with("      ") || line.trim_start().starts_with("why:"))
        .filter_map(|line| line.trim_start().split_once(": "))
        .map(|(key, _)| key)
        .collect();
    assert_eq!(
        facts,
        [
            "the runs",
            "the schedules",
            "the bound",
            "drawn this way",
            "edge cases",
            "shrinking",
            "why"
        ],
        "{first}"
    );
    let second = for_all(held()).threads(2).seed(1).tries(3);
    let second = second.played(settings(&dir, &[]), &pointed).unwrap();
    assert!(second.ends_with("(95% confidence)"), "{second}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn in_colour_a_pass_on_threads_is_painted() {
    let dir = scratch();
    let always = [("PROPTASTIC_COLOR", "always")];
    let property = for_all(held()).threads(2).seed(1).tries(3);
    let claim = property
        .played(settings(&dir, &always), &Pointed::new())
        .unwrap();
    assert!(
        claim.starts_with("\u{1b}[32mpassed\u{1b}[0m on "),
        "{claim}"
    );
    let plain = for_all(held()).threads(2).seed(1).tries(3);
    let plain = plain.played(settings(&dir, &[]), &Pointed::new()).unwrap();
    assert_eq!(crate::colour::stripped(&claim), plain);
    let _ = std::fs::remove_dir_all(&dir);
}

mod handles;

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;

/// Steps on threads keep 100 tries unless they say, as each try runs many schedules: the stateful
/// default, 500 for each step (decision 185), is for steps on one thread.
#[test]
fn steps_on_threads_keep_a_hundred_tries() {
    let claim = played(held(), 2, |chain| chain).unwrap();
    assert!(claim.contains("how sure: 0 of 100 runs failed"), "{claim}");
}

#[test]
fn tries_said_before_the_threads_carry_over() {
    let dir = scratch();
    let property = for_all(held()).tries(7).threads(2).seed(0x5eed);
    let claim = property
        .played(settings(&dir, &[]), &Pointed::new())
        .unwrap();
    assert!(claim.contains("how sure: 0 of 7 runs failed"), "{claim}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A till, as the code and its model both are one.
trait Till: Send + Sync {
    fn pay(&self, amount: i64) -> bool;
}

/// A till that's right, its check and its payment under one lock.
impl Till for Account {
    fn pay(&self, amount: i64) -> bool {
        self.withdraw(amount)
    }
}

/// A till that checks under the lock, then pays under it again: a race.
struct Torn(Account);

impl Till for Torn {
    fn pay(&self, amount: i64) -> bool {
        self.0.withdraw_in_two(amount)
    }
}

/// A till that pays more than it has, on any number of threads.
struct Generous;

impl Till for Generous {
    fn pay(&self, _: i64) -> bool {
        true
    }
}

/// The model: what a till with 100 in it should do, with no lock.
struct Plain(AtomicI64);

impl Till for Plain {
    fn pay(&self, amount: i64) -> bool {
        let left = self.0.load(Ordering::Relaxed) - amount;
        if left >= 0 {
            self.0.store(left, Ordering::Relaxed);
        }
        left >= 0
    }
}

fn plain() -> Box<dyn Till> {
    Box::new(Plain(AtomicI64::new(100)))
}

/// Payments out of the till `till` gives, each recording whether it paid.
fn paying(till: impl Fn() -> Box<dyn Till> + 'static) -> SharedSteps<Box<dyn Till>> {
    let amounts = integers::<i64>().at_least(1).at_most(200);
    shared_steps(till).step("pay", amounts, |till, amount| record(till.pay(amount)))
}

#[test]
fn a_till_that_keeps_the_books_follows_the_model() {
    let steps = paying(|| Box::new(Account::new(100)));
    let claim = played(steps, 2, |chain| chain.tries(30).following(plain)).unwrap();
    assert!(
        claim.contains(
            "each fits an order of its steps, one at a time, on the code and on the model"
        ),
        "{claim}"
    );
}

#[test]
fn a_step_wrong_on_one_thread_passes_alone_and_fails_on_the_model() {
    let alone = played(paying(|| Box::new(Generous)), 2, |chain| chain.tries(30)).unwrap();
    assert!(!alone.contains("on the model"), "{alone}");
    let failure = played(paying(|| Box::new(Generous)), 2, |chain| {
        chain.following(plain)
    })
    .unwrap_err();
    let said = "no order of the steps, one at a time on the model, gives what they saw\n  \
                they saw:       first: pay(101) → true\n  \
                on the model:   pay(101) → false\n  \
                not a race: one at a time, the code gives these answers too, and the model doesn't";
    assert!(failure.contains(said), "{failure}");
}

#[test]
fn a_race_is_still_said_as_a_race() {
    let torn = paying(|| Box::new(Torn(Account::new(100))));
    let failure = played(torn, 2, |chain| chain.following(plain)).unwrap_err();
    assert!(
        failure.contains("no order of the threads' steps, one at a time, gives what they saw"),
        "{failure}"
    );
}

#[test]
fn the_model_takes_the_first_steps_first_and_in_their_order() {
    let pay = |amount: i64| step("pay", amount);
    let failure = played(paying(|| Box::new(Generous)), 2, |chain| {
        pinned(vec![
            first([pay(70), pay(20)]),
            thread([pay(5)]),
            thread([pay(30)]),
        ])(chain.following(plain))
    })
    .unwrap_err();
    let saw = "first: pay(70) → true, pay(20) → true\n                  \
               thread 1: pay(5) → true\n                  \
               thread 2: pay(30) → true\n";
    assert!(failure.contains(saw), "{failure}");
    let orders = "on the model:   \
                  pay(70) → true, then pay(20) → true, then pay(5) → true, then pay(30) → false\n";
    assert!(failure.contains(orders), "{failure}");
}

/// The model keeps handles of its own: a first step's are there for the threads' steps to take.
#[test]
fn a_handle_a_first_step_kept_is_the_model_s_own_on_the_model() {
    let opened = || {
        shared_steps(|| AtomicUsize::new(0))
            .step("open", (), |count: &AtomicUsize, ()| {
                crate::handles::<usize>("page").keep(count.fetch_add(1, Ordering::SeqCst));
            })
            .step(
                "read",
                crate::handles::<usize>("page"),
                |_: &AtomicUsize, page| {
                    record(page);
                },
            )
    };
    played(opened(), 2, |chain| {
        chain.tries(30).following(|| AtomicUsize::new(0))
    })
    .unwrap();
    let failure = played(opened(), 2, |chain| chain.following(|| AtomicUsize::new(7))).unwrap_err();
    assert!(failure.contains("on the model:"), "{failure}");
}

/// A model says its state its own way: only the steps' answers are its to give, not the state.
#[test]
fn the_state_a_model_ends_in_is_not_compared() {
    let count = |value| {
        move || Count {
            value: Mutex::new(value),
        }
    };
    let held = shared_steps(count(0))
        .step("add", (), |count: &Count, ()| {
            *count.value.lock().unwrap() += 1
        })
        .compared();
    let claim = played(held, 2, |chain| chain.tries(30).following(count(7)));
    assert!(claim.is_ok(), "{claim:?}");
}

#[test]
fn steps_on_tasks_follow_a_model_too() {
    let play = |till: fn() -> Box<dyn Till>| {
        let dir = scratch();
        let tasks = for_all(paying(till)).tasks(2).seed(0x5eed).tries(100);
        let ended = tasks
            .following(plain)
            .played(settings(&dir, &[]), &Pointed::new());
        let _ = std::fs::remove_dir_all(&dir);
        ended
    };
    let claim = play(plain).unwrap();
    assert!(claim.contains("on the code and on the model"), "{claim}");
    let failure = play(|| Box::new(Generous)).unwrap_err();
    assert!(
        failure.contains("not a race: one at a time, the code gives these answers too"),
        "{failure}"
    );
}

/// Refused before a try, so it runs the public method and writes no file.
#[test]
#[should_panic(expected = "needs at least one .step(…) to take")]
fn following_a_model_on_tasks_runs_when_awaited() {
    crate::checker::now(for_all(shared_steps(plain)).tasks(2).follows_async(plain));
}

#[tokio::test(flavor = "current_thread")]
async fn steps_awaited_on_a_runtime_follow_a_model_too() {
    let dir = scratch();
    let tasks = for_all(paying(|| Box::new(Generous))).tasks(2).seed(0x5eed);
    let ended = tasks
        .following(plain)
        .awaited(settings(&dir, &[]), &Pointed::new())
        .await;
    let _ = std::fs::remove_dir_all(&dir);
    let failure = ended.unwrap_err();
    assert!(failure.contains("not a race: one at a time"), "{failure}");
}
