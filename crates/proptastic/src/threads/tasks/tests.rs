use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;
use std::time::Duration;

use tokio::sync::{Mutex, Notify, mpsc};
use tokio::task::yield_now;

use super::super::script::Took;
use super::*;
use crate::how_sure::Pointed;
use crate::settings::Settings;
use crate::{Property, for_all, record, shared_steps, step};

/// A count behind tokio's own lock.
struct Counter(Mutex<u32>);

impl Counter {
    fn new() -> Self {
        Self(Mutex::new(0))
    }

    /// Adds one, holding the lock from the read to the write.
    async fn add(&self) {
        *self.0.lock().await += 1;
    }

    /// Reads under the lock, lets it go, awaits something that waits, then writes what it read
    /// plus one: the lost update.
    async fn read_then_write(&self) {
        let seen = *self.0.lock().await;
        yield_now().await;
        *self.0.lock().await = seen + 1;
    }

    fn value(&self) -> u32 {
        self.0.try_lock().map_or(u32::MAX, |count| *count)
    }
}

impl PartialEq for Counter {
    fn eq(&self, other: &Self) -> bool {
        self.value() == other.value()
    }
}

impl Debug for Counter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "count {}", self.value())
    }
}

/// Adds to a count, one way right, one way losing an update.
fn counting() -> SharedSteps<Counter> {
    shared_steps(Counter::new)
        .step_async("add", (), async |count: &Counter, ()| count.add().await)
        .step_async("read_then_write", (), async |count: &Counter, ()| {
            count.read_then_write().await;
        })
        .compared()
}

/// Adds to a count, each right.
fn adding() -> SharedSteps<Counter> {
    shared_steps(Counter::new)
        .step_async("add", (), async |count: &Counter, ()| count.add().await)
        .compared()
}

/// A fresh directory for one test's files.
fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-tasks-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The settings for a run whose files go under `dir`, with no corpus and nothing replayed.
fn settings(dir: &Path) -> Result<Settings, String> {
    let map: HashMap<String, String> = HashMap::from([
        (
            "PROPTASTIC_DIR".into(),
            dir.join("out").display().to_string(),
        ),
        ("PROPTASTIC_CORPUS".into(), "off".into()),
        ("PROPTASTIC_REPLAY".into(), "false".into()),
    ]);
    Settings::read(&|name| map.get(name).cloned())
}

/// Steps on tasks, as a chain makes them.
type Chain<S> = Property<Threaded<S>, Tasks<S>>;

/// How `steps` on `tasks` tasks, seeded 0x5eed and made as `chain` says, ended played alone: what
/// a pass claimed, or the failure.
fn played<S: 'static>(
    steps: SharedSteps<S>,
    tasks: usize,
    chain: impl FnOnce(Chain<S>) -> Chain<S>,
) -> Result<String, String> {
    let dir = scratch();
    let property = chain(for_all(steps).tasks(tasks).seed(0x5eed));
    let ended = property.played(settings(&dir), &Pointed::new());
    let _ = std::fs::remove_dir_all(&dir);
    ended
}

/// As [`played`], but within the runtime that awaits it, begun here.
fn awaited<S: 'static>(
    steps: SharedSteps<S>,
    tasks: usize,
    chain: impl FnOnce(Chain<S>) -> Chain<S>,
) -> impl Future<Output = Result<String, String>> {
    static POINTED: Pointed = Pointed::new();
    let dir = scratch();
    let property = chain(for_all(steps).tasks(tasks).seed(0x5eed));
    let ended = property.awaited(settings(&dir), &POINTED);
    async move {
        let ended = ended.await;
        let _ = std::fs::remove_dir_all(&dir);
        ended
    }
}

/// The steps named `names` on each task, each taking `()`, pinned.
fn named(names: &[&[&str]]) -> Vec<Part> {
    names
        .iter()
        .map(|names| task(names.iter().map(|&name| step(name, ()))))
        .collect()
}

/// `chain`, its random tries none, with `parts` pinned.
fn pinned<S: 'static>(parts: Vec<Part>) -> impl FnOnce(Chain<S>) -> Chain<S> {
    move |chain| chain.tries(0).example(parts)
}

/// `failure` up to the files it saved, which name a scratch directory.
fn unsaved(failure: &str) -> &str {
    failure
        .split_once("\n  saved:")
        .map_or(failure, |(report, _)| report)
}

/// What the lost update's failure says, up to the line that names the property, and from its
/// steps on.
const LOST: &str = "no order of the tasks' steps, one at a time, gives what they saw\n  \
                    they saw:        task 1: add()\n                   \
                    task 2: read_then_write()\n  \
                    one at a time:   add(), then read_then_write(), and the state ends as count 2\n  \
                    the tasks left:  count 1\n  \
                    task 2's read_then_write() began before task 1's add() and ended after it\n\n";

/// The lost update's interleaving and pin.
const LOST_STEPS: &str = "    task 1     task 2\n               \
                          1. read_then_write()\n                    \
                          paused at an .await\n    \
                          1. add()\n  \
                          pin it:\n    \
                          .example([\n        \
                          proptastic::task([proptastic::step(\"add\", ())]),\n        \
                          proptastic::task([proptastic::step(\"read_then_write\", ())]),\n    \
                          ])";

#[test]
fn the_lost_update_on_a_tokio_mutex_across_an_await_is_found_shrunk_and_pinned() {
    let failure = played(counting(), 2, |chain| chain).unwrap_err();
    assert_eq!(
        unsaved(&failure),
        format!(
            "{LOST}the_lost_update_on_a_tokio_mutex_across_an_await_is_found_shrunk_and_pinned \
             failed after 1 try (seed 0x5eed)\n  shrunk steps:\n{LOST_STEPS}"
        )
    );
}

#[test]
fn the_lost_update_s_pin_replays_it_every_time() {
    let pin = || pinned(named(&[&["add"], &["read_then_write"]]));
    for _ in 0..10 {
        let failure = played(counting(), 2, pin()).unwrap_err();
        let interleaving = LOST_STEPS.split_once("\n  pin it:").unwrap().0;
        assert_eq!(
            unsaved(&failure),
            format!(
                "{LOST}the_lost_update_s_pin_replays_it_every_time failed on example 1 of 1\n  \
                 steps:\n{interleaving}"
            )
        );
    }
}

#[test]
fn a_count_that_holds_its_lock_passes_saying_what_it_searched() {
    let claim = played(adding(), 2, |chain| chain.tries(20)).unwrap();
    let (line, sure) = claim.split_once('\n').unwrap();
    let searched = line
        .strip_prefix("passed on 2 tasks, 20 runs (every schedule with up to 2 preemptions: ")
        .and_then(|rest| {
            rest.strip_suffix(") · no deadlock · each fits an order of its steps, one at a time")
        });
    assert!(searched.is_some(), "{claim}");
    assert!(
        sure.starts_with("  how sure: 0 of 20 runs failed"),
        "{claim}"
    );
    let one = played(adding(), 1, pinned(named(&[&["add"]]))).unwrap();
    assert_eq!(
        one,
        "passed on 1 task, 1 run (every schedule with up to 2 preemptions: 1) · no deadlock · \
         each fits an order of its steps, one at a time"
    );
}

#[test]
fn a_seed_gives_the_same_report_every_time() {
    let report = || {
        let failure = played(counting(), 3, |chain| chain.seed(7).tries(30)).unwrap_err();
        unsaved(&failure).to_string()
    };
    let first = report();
    assert!(first.contains("failed after"), "{first}");
    for _ in 0..3 {
        assert_eq!(report(), first);
    }
}

/// A flag that the work is ready, and a `Notify` to wake those waiting for it.
#[derive(Default)]
struct Signal {
    ready: Cell<bool>,
    notify: Notify,
}

/// Waits for the work, checking the flag, then awaiting a notify, with an `.await` between the
/// check and the wait; and signals it, by `notify_waiters` when `all`, which wakes only those
/// already waiting, else by `notify_one`, which keeps a permit for one to come.
fn signalled(all: bool) -> SharedSteps<Signal> {
    shared_steps(Signal::default)
        .step_async("wait", (), async |signal: &Signal, ()| {
            if !signal.ready.get() {
                yield_now().await;
                signal.notify.notified().await;
            }
        })
        .step_async("signal", (), async move |signal: &Signal, ()| {
            signal.ready.set(true);
            if all {
                signal.notify.notify_waiters();
            } else {
                signal.notify.notify_one();
            }
        })
}

#[test]
fn a_lost_wakeup_from_notify_waiters_is_a_deadlock_naming_the_task_left_waiting() {
    let pin = || pinned(named(&[&["wait"], &["signal"]]));
    let failure = played(signalled(true), 2, pin()).unwrap_err();
    assert_eq!(
        unsaved(&failure),
        format!(
            "every task left waits for a wake no task will give: task 1\n{}\n\n\
         a_lost_wakeup_from_notify_waiters_is_a_deadlock_naming_the_task_left_waiting failed on \
         example 1 of 1\n  \
         steps:\n    \
         task 1                     task 2\n    \
         1. wait()\n         \
         paused at an .await\n                               \
         1. signal()\n         \
         waits",
            alone::HEDGE
        )
    );
    let claim = played(signalled(false), 2, pin()).unwrap();
    assert!(claim.starts_with("passed on 2 tasks, 1 run ("), "{claim}");
}

#[test]
fn a_wait_that_one_at_a_time_nothing_wakes_fits_no_order() {
    // With no flag, a notify before the wait is lost one at a time too, so a wait the signal
    // woke on the tasks ends in no order of them.
    let notified = shared_steps(Notify::new)
        .step_async("wait", (), async |notify: &Notify, ()| {
            notify.notified().await;
        })
        .step_async("signal", (), async |notify: &Notify, ()| {
            notify.notify_waiters();
        });
    let failure = played(notified, 2, pinned(named(&[&["wait"], &["signal"]]))).unwrap_err();
    assert!(
        failure.starts_with(
            "no order of the tasks' steps, one at a time, gives what they saw\n  \
             they saw:       task 1: wait()\n                  \
             task 2: signal()\n  \
             one at a time:  signal(), then wait() → waits, and nothing wakes it\n                  \
             wait() → waits, and nothing wakes it\n  \
             task 1's wait() began before task 2's signal() and ended after it\n"
        ),
        "{failure}"
    );
}

/// Two locks, each taken by one step and then the other by another, an `.await` between.
#[derive(Default)]
struct Books {
    london: Mutex<()>,
    paris: Mutex<()>,
}

fn books() -> SharedSteps<Books> {
    shared_steps(Books::default)
        .step_async("london_then_paris", (), async |books: &Books, ()| {
            let _london = books.london.lock().await;
            yield_now().await;
            let _paris = books.paris.lock().await;
        })
        .step_async("paris_then_london", (), async |books: &Books, ()| {
            let _paris = books.paris.lock().await;
            yield_now().await;
            let _london = books.london.lock().await;
        })
}

#[test]
fn two_locks_taken_in_opposite_orders_deadlock_naming_both_tasks() {
    let failure = played(books(), 2, |chain| chain).unwrap_err();
    assert!(
        failure.starts_with("every task left waits for a wake no task will give: task 1, task 2\n"),
        "{failure}"
    );
    assert!(
        failure.contains("    1. london_then_paris()\n"),
        "{failure}"
    );
    assert!(
        failure.contains("    1. paris_then_london()\n"),
        "{failure}"
    );
}

/// A channel's two ends, and what came out of it, in order.
struct Mailbox {
    sender: mpsc::UnboundedSender<&'static str>,
    receiver: RefCell<mpsc::UnboundedReceiver<&'static str>>,
    read: RefCell<Vec<&'static str>>,
}

impl Mailbox {
    fn new() -> Self {
        let (sender, receiver) = mpsc::unbounded_channel();
        Self {
            sender,
            receiver: RefCell::new(receiver),
            read: RefCell::new(Vec::new()),
        }
    }

    /// Whether what came out so far has no close before an open.
    fn opened_first(&self) -> bool {
        let mut read = self.read.borrow_mut();
        while let Ok(message) = self.receiver.borrow_mut().try_recv() {
            read.push(message);
        }
        let place = |word| read.iter().position(|message| *message == word);
        match (place("open"), place("close")) {
            (Some(open), Some(close)) => open < close,
            _ => true,
        }
    }
}

#[test]
fn messages_from_two_tasks_come_out_of_a_channel_in_either_order() {
    let mailbox = shared_steps(Mailbox::new)
        .step_async("open", (), async |mailbox: &Mailbox, ()| {
            mailbox.sender.send("open").map_err(|_| "closed")
        })
        .step_async("close", (), async |mailbox: &Mailbox, ()| {
            mailbox.sender.send("close").map_err(|_| "closed")
        })
        .invariant("opened first", Mailbox::opened_first);
    let failure = played(mailbox, 2, pinned(named(&[&["open"], &["close"]]))).unwrap_err();
    let (report, at) = unsaved(&failure)
        .split_once("\n  failed at:\n    ")
        .unwrap();
    assert_eq!(
        report,
        "invariant \"opened first\" broke after the tasks' steps\n\n\
         messages_from_two_tasks_come_out_of_a_channel_in_either_order failed on example 1 of 1\n  \
         steps:\n    \
         task 1      task 2\n                \
         1. close()\n    \
         1. open()"
    );
    // The file as rustc was given it, with the system's separators.
    let at = at.replace('\\', "/");
    assert!(
        at.starts_with("crates/proptastic/src/threads/tasks/tests.rs:"),
        "{at}"
    );
}

#[test]
fn a_step_s_own_failure_on_a_task_names_its_task() {
    let failing = shared_steps(|| ())
        .step_async("fine", (), async |(): &(), ()| {})
        .step_async("fails", (), async |(): &(), ()| -> Result<(), String> {
            yield_now().await;
            panic!("it failed")
        });
    let failure = played(failing, 2, pinned(named(&[&["fine"], &["fine", "fails"]]))).unwrap_err();
    assert!(
        failure.starts_with("it failed\nstep 2 of task 2 failed: fails()\n\n"),
        "{failure}"
    );
}

#[test]
fn a_step_that_returns_runs_on_a_task_as_an_async_one_does() {
    let mixed = shared_steps(|| Cell::new(0_i64))
        .step("give", (), |count: &Cell<i64>, ()| {
            count.set(count.get() + 1)
        })
        .step_async("take", (), async |count: &Cell<i64>, ()| {
            let seen = count.get();
            yield_now().await;
            count.set(seen - 1);
            record(seen - 1);
        });
    let failure = played(mixed, 2, |chain| chain).unwrap_err();
    assert!(
        failure.starts_with("no order of the tasks' steps, one at a time, gives what they saw\n"),
        "{failure}"
    );
    assert!(failure.contains("→ "), "{failure}");
}

#[test]
fn the_first_steps_are_taken_one_at_a_time_before_the_tasks() {
    let steps = || {
        shared_steps(|| Cell::new(0_i64))
            .step_async("add", (), async |count: &Cell<i64>, ()| {
                count.set(count.get() + 1);
            })
            .step_async("break", (), async |count: &Cell<i64>, ()| {
                count.set(-1);
            })
            .step_async("fail", (), async |_: &Cell<i64>, ()| -> Result<(), &str> {
                panic!("in the first steps")
            })
            .step_async("skip", (), async |_: &Cell<i64>, ()| crate::assume(false))
            .step_async("hang", (), async |_: &Cell<i64>, ()| {
                std::future::pending::<()>().await;
            })
            .invariant("not negative", |count| count.get() >= 0)
    };
    let first_then = |first: &[&str]| {
        let mut parts = vec![super::super::first(
            first.iter().map(|&name| step(name, ())),
        )];
        parts.extend(named(&[&["add"]]));
        pinned(parts)
    };
    let broke = played(steps(), 1, first_then(&["skip", "add", "break"])).unwrap_err();
    assert!(
        broke.starts_with("invariant \"not negative\" broke after step 2 of the first steps\n"),
        "{broke}"
    );
    assert!(
        broke.contains("    first\n    1. add()\n    2. break()"),
        "{broke}"
    );
    let failed = played(steps(), 1, first_then(&["add", "fail"])).unwrap_err();
    assert!(
        failed.starts_with("in the first steps\nstep 2 of the first steps failed: fail()\n"),
        "{failed}"
    );
    let hung = played(steps(), 1, first_then(&["hang"])).unwrap_err();
    assert!(
        hung.starts_with("step 1 of the first steps waits for a wake no step will give\n"),
        "{hung}"
    );
    let claim = played(steps(), 1, first_then(&["add", "skip"])).unwrap();
    assert!(claim.starts_with("passed on 1 task, 1 run"), "{claim}");
}

#[test]
fn a_schedule_that_can_t_be_replayed_says_so_and_why() {
    // A step that waits on every other call, by a count kept outside the state: replaying a
    // schedule, it isn't where it was.
    let calls = Rc::new(Cell::new(0_usize));
    let counted = Rc::clone(&calls);
    let fickle = shared_steps(|| ())
        .step_async("fickle", (), async move |(): &(), ()| {
            counted.set(counted.get() + 1);
            if counted.get() % 2 == 0 {
                yield_now().await;
            }
        })
        .step_async("steady", (), async |(): &(), ()| yield_now().await);
    let failure = played(fickle, 2, pinned(named(&[&["fickle"], &["steady"]]))).unwrap_err();
    assert!(
        failure.starts_with(
            "a schedule of the tasks couldn't be replayed: task 1 was ready there the first \
             time, and isn't now. A task waits on something outside the tasks, whose wakes come \
             in their own order, such as a timer, IO, a task started with tokio::spawn or an \
             actor; or a step decides by something besides its state and arguments, such as the \
             time or a count kept outside the state\n"
        ),
        "{failure}"
    );
    assert!(calls.get() > 2);
}

#[test]
fn a_point_replayed_with_other_tasks_ready_names_the_first_that_differs() {
    assert_eq!(executor::diverged(&[0, 1], &[0, 1], 4), None);
    let gone = executor::diverged(&[0, 2], &[0], 4).unwrap();
    assert!(
        gone.starts_with(
            "a schedule of the tasks couldn't be replayed: task 3 was ready there the first \
             time, and isn't now. "
        ),
        "{gone}"
    );
    let spawned = executor::diverged(&[0, 2], &[0], 2).unwrap();
    assert!(
        spawned.starts_with("a schedule of the tasks couldn't be replayed: spawned 1 was ready"),
        "{spawned}"
    );
    let came = executor::diverged(&[1], &[1, 3], 4).unwrap();
    assert!(
        came.starts_with(
            "a schedule of the tasks couldn't be replayed: task 4 is ready there now, and wasn't \
             the first time. "
        ),
        "{came}"
    );
    assert_eq!(
        executor::deadlock(&[0, 2], 4),
        "every task left waits for a wake no task will give: task 1, task 3"
    );
    assert_eq!(
        executor::deadlock(&[0, 2, 3], 2),
        "every task left waits for a wake no task will give: task 1, spawned 1, spawned 2"
    );
}

#[test]
fn a_play_stuck_within_a_runtime_names_what_it_waited_for() {
    let wait = Duration::from_millis(300);
    assert_eq!(
        play::stuck(&[1], 2, wait),
        "the tasks were still waiting after 300 ms, so they're stuck: task 2 waited for a wake \
         that never came, from another task or from outside the tasks, such as a timer, IO, a \
         task started with tokio::spawn or an actor. The play was dropped, which stopped each \
         task at the .await it was waiting on"
    );
    assert!(
        play::stuck(&[], 2, wait).contains("stuck: the first steps waited for a wake"),
        "{}",
        play::stuck(&[], 2, wait)
    );
    assert!(
        play::stuck(&[0, 2], 2, wait).contains("stuck: task 1, spawned 1 waited"),
        "{}",
        play::stuck(&[0, 2], 2, wait)
    );
}

/// Steps that wait for something only the runtime could give, and never does.
fn hanging() -> SharedSteps<()> {
    shared_steps(|| ())
        .step_async("hang", (), async |(): &(), ()| {
            std::future::pending::<()>().await;
        })
        .step_async("done", (), async |(): &(), ()| {})
}

#[tokio::test]
async fn within_a_runtime_a_play_still_waiting_after_its_wait_fails_as_stuck() {
    let pin = pinned(named(&[&["done"], &["hang"]]));
    let started = std::time::Instant::now();
    let ended =
        crate::stuck::stuck_after(Duration::from_millis(300), || awaited(hanging(), 2, pin));
    let failure = ended.await.unwrap_err();
    assert!(started.elapsed() >= Duration::from_millis(300));
    assert!(
        failure.starts_with(
            "the tasks were still waiting after 300 ms, so they're stuck: task 2 waited for a \
             wake that never came"
        ),
        "{failure}"
    );
    assert!(failure.contains("          waits\n"), "{failure}");
    let first = super::super::first([step("hang", ())]);
    let pin = pinned(vec![first, task([step("done", ())])]);
    let ended =
        crate::stuck::stuck_after(Duration::from_millis(300), || awaited(hanging(), 1, pin));
    let failure = ended.await.unwrap_err();
    assert!(
        failure.contains("so they're stuck: the first steps waited"),
        "{failure}"
    );
}

#[test]
fn played_alone_the_same_steps_deadlock_at_once() {
    let failure = played(hanging(), 2, pinned(named(&[&["done"], &["hang"]]))).unwrap_err();
    assert!(
        failure.starts_with("every task left waits for a wake no task will give: task 2\n"),
        "{failure}"
    );
}

#[tokio::test]
async fn on_a_current_thread_runtime_the_lost_update_is_found_and_pinned() {
    let failure = awaited(counting(), 2, |chain| chain).await.unwrap_err();
    assert!(failure.starts_with(LOST), "{failure}");
    assert!(
        failure.contains(
            "  pin it:\n    .example([\n        proptastic::task([proptastic::step(\"add\", ())]),"
        ),
        "{failure}"
    );
    let claim = awaited(adding(), 2, |chain| chain.tries(10)).await.unwrap();
    assert!(claim.starts_with("passed on 2 tasks, 10 runs ("), "{claim}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn on_a_multi_thread_runtime_the_lost_update_is_found_and_pinned() {
    let failure = awaited(counting(), 2, |chain| chain).await.unwrap_err();
    assert!(failure.starts_with(LOST), "{failure}");
    assert!(failure.contains(LOST_STEPS), "{failure}");
}

#[tokio::test(start_paused = true)]
async fn within_a_runtime_a_step_may_await_its_timers() {
    let sleepy = shared_steps(Counter::new)
        .step_async("add", (), async |count: &Counter, ()| {
            let seen = *count.0.lock().await;
            tokio::time::sleep(Duration::from_millis(5)).await;
            *count.0.lock().await = seen + 1;
        })
        .compared();
    let failure = awaited(sleepy, 2, pinned(named(&[&["add"], &["add"]])))
        .await
        .unwrap_err();
    assert!(
        failure.starts_with("no order of the tasks' steps, one at a time, gives what they saw\n"),
        "{failure}"
    );
}

#[test]
fn a_first_step_that_waits_while_drawn_outside_a_try_ends_the_taking_there() {
    // Drawn from the state as the run goes outside a try, the first steps are taken as they're
    // drawn on a state of their own, where nothing can wait: one that waits ends the taking, as a
    // failure does, and those after it draw on the state it left.
    let steps = shared_steps(|| Cell::new(0_u8))
        .step_async("bump", (), async |count: &Cell<u8>, ()| {
            yield_now().await;
            count.set(count.get() + 1);
        })
        .step_async("skip", (), async |_: &Cell<u8>, ()| crate::assume(false))
        .step_async("stall", (), async |_: &Cell<u8>, ()| {
            std::future::pending::<()>().await;
        });
    let drawn = steps.pinned(vec![step("bump", ()), step("skip", ()), step("stall", ())]);
    let (state, pool) = (Cell::new(0_u8), crate::handles::Pool::default());
    let drawing = crate::argument::Drawing {
        state: &state,
        pool: &pool,
    };
    assert!(super::super::taken_alone(&steps, &drawn[0], &drawing));
    assert!(super::super::taken_alone(&steps, &drawn[1], &drawing));
    assert_eq!(state.get(), 1);
    assert!(!super::super::taken_alone(&steps, &drawn[2], &drawing));
}

#[test]
fn tasks_take_one_to_eight_and_their_own_pins() {
    assert_eq!(
        Tasks::new(adding(), 0).err().unwrap(),
        "proptastic: .tasks(n) takes 1 to 8 tasks: 0"
    );
    assert_eq!(
        Tasks::new(adding(), 9).err().unwrap(),
        "proptastic: .tasks(n) takes 1 to 8 tasks: 9"
    );
    assert!(Tasks::new(adding(), 1).is_ok());
    assert!(Tasks::new(adding(), 8).is_ok());
    let tasks = Tasks::new(adding(), 2).unwrap();
    let refused = crate::attempt::caught(|| tasks.pinned(vec![super::super::thread([])]));
    assert!(matches!(
        refused,
        Err(crate::attempt::Outcome::Failed(failure)) if failure.message
            == "proptastic: an example of steps on tasks is task([…])s, not thread([…])s"
    ));
    let refused = crate::attempt::caught(|| tasks.pinned(named(&[&["add"]])));
    assert!(matches!(
        refused,
        Err(crate::attempt::Outcome::Failed(failure)) if failure.message
            == "proptastic: an example of steps on 2 tasks is 2 task([…])s: 1 given"
    ));
    let nothing = Tasks::new(shared_steps(|| ()), 1).unwrap();
    assert_eq!(
        nothing.ready().err().unwrap(),
        "proptastic: shared_steps(…) needs at least one .step(…) to take"
    );
}

#[test]
fn threads_refuse_async_steps_and_tasks_pins() {
    let refused = super::super::Threads::new(adding(), 3).err().unwrap();
    assert_eq!(
        refused,
        "proptastic: step \"add\" is async, and a thread can't await it: run the steps on tasks, \
         for_all(steps).tasks(3)"
    );
    // A thread's job of an async step, which threads never make, waits.
    let steps = adding();
    let drawn = steps.pinned(vec![step("add", ())]);
    let pool = crate::handles::Pool::default();
    let state = Counter::new();
    assert_eq!(steps.job(&drawn[0], &pool)(&state), Took::Waits);
    let plain = shared_steps(|| ()).step("one", (), |(): &(), ()| {});
    let threads = super::super::Threads::new(plain, 1).unwrap();
    let refused = crate::attempt::caught(|| threads.pinned(vec![task([])]));
    assert!(matches!(
        refused,
        Err(crate::attempt::Outcome::Failed(failure)) if failure.message
            == "proptastic: an example of steps on threads is thread([…])s, not task([…])s"
    ));
}

#[test]
fn a_future_on_its_own_is_polled_while_it_wakes_itself() {
    assert_eq!(on_its_own(async { 1 }), Some(1));
    assert_eq!(
        on_its_own(async {
            yield_now().await;
            yield_now().await;
            2
        }),
        Some(2)
    );
    assert_eq!(on_its_own(std::future::pending::<()>()), None);
    let waited = crate::checker::now(driven(async { 3 }, Mode::Alone));
    assert_eq!(waited, Some(3));
}

#[tokio::test]
async fn within_a_runtime_a_future_is_awaited_until_its_wait_is_up() {
    let wait = Mode::Within(Duration::from_millis(50));
    assert_eq!(driven(async { 4 }, wait).await, Some(4));
    assert_eq!(driven(std::future::pending::<()>(), wait).await, None);
}

/// Two flags a task sets one step at a time, and a look that fails when it sees one without the
/// other: only another task's step between two of the first's sees that.
fn halves() -> SharedSteps<(Cell<bool>, Cell<bool>)> {
    shared_steps(|| (Cell::new(false), Cell::new(false)))
        .step("open", (), |halves: &(Cell<bool>, Cell<bool>), ()| {
            halves.0.set(true);
        })
        .step("close", (), |halves: &(Cell<bool>, Cell<bool>), ()| {
            halves.1.set(true);
        })
        .step_async("skip", (), async |_: &(Cell<bool>, Cell<bool>), ()| {
            crate::assume(false);
        })
        .step_async("look", (), async |halves: &(Cell<bool>, Cell<bool>), ()| {
            yield_now().await;
            assert!(!halves.0.get() || halves.1.get(), "half done");
        })
}

#[test]
fn between_two_of_a_task_s_steps_is_a_point_that_says_nothing() {
    let pin = pinned(named(&[&["open", "close"], &["skip", "look"]]));
    let failure = played(halves(), 2, pin).unwrap_err();
    assert_eq!(
        unsaved(&failure).split_once("\n  failed at:").unwrap().0,
        "half done\nstep 2 of task 2 failed: look()\n\n\
         between_two_of_a_task_s_steps_is_a_point_that_says_nothing failed on example 1 of 1\n  \
         steps:\n    \
         task 1      task 2\n    \
         1. open()\n                \
         1. skip()\n                   \
         → skipped\n                \
         2. look()"
    );
}

#[test]
fn each_point_offers_each_ready_task_once() {
    // Two tasks of one step each, one waiting once, then two of two: as many schedules as threads'
    // explorer gives for as many points.
    let claim = played(adding(), 2, pinned(named(&[&["add"], &["add"]]))).unwrap();
    assert!(
        claim.starts_with("passed on 2 tasks, 1 run (every schedule with up to 2 preemptions: 2)"),
        "{claim}"
    );
    let claim = played(
        adding(),
        2,
        pinned(named(&[&["add", "add"], &["add", "add"]])),
    )
    .unwrap();
    assert!(
        claim.starts_with("passed on 2 tasks, 1 run (every schedule with up to 2 preemptions: 6)"),
        "{claim}"
    );
}

#[test]
fn a_try_stops_at_its_cap_of_schedules_and_says_it_searched_only_those() {
    // Seven tasks of one step each finish in 5,040 orders, with no preemption at all: more than a
    // try plays, so it stops at the cap, short of a whole bound, and says how many it played.
    let one = &["add"][..];
    let claim = played(adding(), 7, pinned(named(&[one; 7]))).unwrap();
    assert!(
        claim.starts_with("passed on 7 tasks, 1 run (the first 1,000 schedules: 1,000) · "),
        "{claim}"
    );
}

#[test]
fn a_task_woken_after_it_finished_is_no_option() {
    // A step that wakes itself as it ends leaves its task woken, and done.
    let eager = shared_steps(|| ()).step_async("eager", (), async |(): &(), ()| {
        std::future::poll_fn(|cx| {
            cx.waker().wake_by_ref();
            Poll::Ready(())
        })
        .await;
    });
    let claim = played(eager, 2, pinned(named(&[&["eager"], &["eager"]]))).unwrap();
    assert!(
        claim.starts_with("passed on 2 tasks, 1 run (every schedule with up to 2 preemptions: 2)"),
        "{claim}"
    );
}

#[test]
fn steps_with_none_to_take_are_refused_on_tasks_alone_or_awaited() {
    let refused = "proptastic: shared_steps(…) needs at least one .step(…) to take";
    assert_eq!(
        played(shared_steps(|| ()), 1, |chain| chain),
        Err(refused.into())
    );
    let awaited = crate::checker::now(awaited(shared_steps(|| ()), 1, |chain| chain));
    assert_eq!(awaited, Err(refused.into()));
}

#[test]
fn on_its_own_a_future_woken_once_then_left_waiting_ends() {
    let mut polls = 0;
    let once = std::future::poll_fn(|cx| {
        polls += 1;
        if polls == 1 {
            // Woken by value, as a waker given away is.
            let given = cx.waker().clone();
            given.wake();
        }
        Poll::<()>::Pending
    });
    // Its first poll, the one its wake asked for, and a second look.
    assert_eq!(on_its_own(once), None);
    assert_eq!(polls, 3);
}

/// A future that waits with no wake at its first poll and is ready at the next, as one whose wake
/// a runtime deferred is.
fn deferred() -> impl Future<Output = u8> {
    let mut polls = 0;
    std::future::poll_fn(move |_| {
        polls += 1;
        if polls == 1 {
            Poll::Pending
        } else {
            Poll::Ready(7)
        }
    })
}

/// A future that wakes itself and waits, every poll.
fn spinning() -> impl Future<Output = ()> {
    std::future::poll_fn(|cx| {
        cx.waker().wake_by_ref();
        Poll::Pending
    })
}

#[test]
fn on_its_own_a_future_that_goes_on_at_a_second_look_was_late() {
    alone::begun();
    alone::scheduled();
    assert_eq!(on_its_own(deferred()), Some(7));
    assert!(alone::late());
    assert!(!alone::unwoken());
    alone::begun();
    assert!(!alone::late());
}

#[test]
fn on_its_own_a_future_left_waiting_at_a_second_look_is_unwoken() {
    alone::begun();
    alone::scheduled();
    assert_eq!(on_its_own(std::future::pending::<()>()), None);
    assert!(alone::unwoken());
    assert!(!alone::late());
    alone::scheduled();
    assert!(!alone::unwoken());
}

#[test]
fn on_its_own_a_future_that_wakes_itself_with_no_end_spins() {
    alone::begun();
    let mut polls = 0;
    let counted = std::future::poll_fn(|cx| {
        polls += 1;
        cx.waker().wake_by_ref();
        Poll::<()>::Pending
    });
    assert_eq!(on_its_own(counted), None);
    assert_eq!(polls, alone::MOST_SPINS);
    assert!(alone::late());
}

#[test]
fn on_its_own_a_wait_between_self_wakes_starts_the_count_again() {
    alone::begun();
    let mut polls = 0;
    let counted = std::future::poll_fn(|cx| {
        polls += 1;
        // Every so often, a wait with no wake, which the second look finds over.
        if polls % 1_000 != 0 {
            cx.waker().wake_by_ref();
        }
        if polls == 3 * alone::MOST_SPINS {
            return Poll::Ready(polls);
        }
        Poll::Pending
    });
    assert_eq!(on_its_own(counted), Some(3 * alone::MOST_SPINS));
}

#[test]
fn spins_count_one_task_s_self_wakes_with_no_step_between() {
    let mut spins = alone::Spins::default();
    let most = alone::MOST_SPINS;
    assert!((1..most).all(|_| !spins.spun(1, 4)));
    assert!(spins.spun(1, 4));
    let mut spins = alone::Spins::default();
    assert!((1..most).all(|_| !spins.spun(1, 4)));
    assert!(
        !spins.spun(2, 4),
        "another task's spin starts the count again"
    );
    assert!(!spins.spun(1, 4));
    let mut spins = alone::Spins::default();
    assert!((1..most).all(|_| !spins.spun(1, 4)));
    assert!(!spins.spun(1, 5), "a step between starts the count again");
}

#[test]
fn a_spinning_task_is_said_to_spin() {
    assert_eq!(
        executor::spins(executor::name(1, 2)),
        "task 2 woke itself and waited 10,000 times in a row, starting and ending no step: it \
         spins, waiting for what no poll of its own changes, as a task whose budget ran out does \
         inside a runtime"
    );
}

/// A step that waits once with no wake, as one whose wake a runtime deferred does, beside one that
/// never ends.
fn late() -> SharedSteps<()> {
    shared_steps(|| ())
        .step_async("deferred", (), async |(): &(), ()| {
            deferred().await;
        })
        .step_async("spin", (), async |(): &(), ()| spinning().await)
}

#[test]
fn played_alone_a_task_that_goes_on_at_a_second_look_refuses_the_check() {
    let refused = played(late(), 2, pinned(named(&[&["deferred"], &["deferred"]])));
    assert_eq!(refused.unwrap_err(), alone::REFUSED);
    let refused = played(late(), 1, pinned(named(&[&["deferred"]])));
    assert_eq!(refused.unwrap_err(), alone::REFUSED);
}

#[test]
fn played_alone_a_spinning_task_refuses_the_check() {
    let refused = played(late(), 2, pinned(named(&[&["spin"], &[]])));
    assert_eq!(refused.unwrap_err(), alone::REFUSED);
}

#[test]
fn played_alone_a_first_step_that_goes_on_at_a_second_look_refuses_the_check() {
    let parts = vec![crate::first([step("deferred", ())]), task([]), task([])];
    let refused = played(late(), 2, pinned(parts));
    assert_eq!(refused.unwrap_err(), alone::REFUSED);
}

/// Adds to a count after a `yield_now`, whose wake tokio defers inside a runtime.
fn yielding() -> SharedSteps<Counter> {
    shared_steps(Counter::new).step_async("add", (), async |count: &Counter, ()| {
        yield_now().await;
        count.add().await;
    })
}

#[test]
fn with_no_runtime_steps_that_yield_and_lock_pass_alone() {
    let claim = played(yielding(), 2, |chain| chain.tries(20)).unwrap();
    assert!(claim.starts_with("passed on 2 tasks, 20 runs ("), "{claim}");
    let claim = played(adding(), 2, |chain| chain.tries(100)).unwrap();
    assert!(
        claim.starts_with("passed on 2 tasks, 100 runs ("),
        "{claim}"
    );
}

#[tokio::test]
async fn inside_a_runtime_a_yield_it_deferred_refuses_the_check() {
    let refused = played(yielding(), 2, |chain| chain.tries(20));
    assert_eq!(refused.unwrap_err(), alone::REFUSED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inside_a_multi_thread_runtime_a_budget_run_out_refuses_the_check() {
    let refused = played(adding(), 2, |chain| chain.tries(100));
    assert_eq!(refused.unwrap_err(), alone::REFUSED);
}

#[tokio::test]
async fn inside_a_current_thread_runtime_a_budget_run_out_says_the_wake_may_be_deferred() {
    let failure = played(adding(), 2, |chain| chain.tries(100)).unwrap_err();
    assert!(failure.contains(alone::HEDGE), "{failure}");
}

/// `tasks`, played alone on one schedule by the executor itself: how it ended, if not with every
/// task done.
fn played_alone(tasks: Vec<executor::Task<'_>>) -> Option<super::super::schedule::Ended> {
    let log = RefCell::new(executor::Log::default());
    let mut choosing = Choosing::new(Explorer::new(0), Vec::new());
    crate::checker::now(executor::Playing::new(tasks, true, &log, &mut choosing))
}

#[test]
fn played_alone_tasks_that_go_on_at_a_second_look_were_late_and_end() {
    alone::begun();
    alone::scheduled();
    let tasks: Vec<executor::Task<'_>> = vec![
        Box::pin(async {
            deferred().await;
        }),
        Box::pin(async {
            deferred().await;
        }),
    ];
    assert!(played_alone(tasks).is_none());
    assert!(alone::late());
    assert!(!alone::unwoken());
}

#[test]
fn played_alone_tasks_still_waiting_at_a_second_look_are_a_deadlock() {
    alone::begun();
    alone::scheduled();
    let tasks: Vec<executor::Task<'_>> = vec![Box::pin(std::future::pending())];
    let ended = played_alone(tasks);
    assert!(
        matches!(&ended, Some(super::super::schedule::Ended::Deadlock(_))),
        "{ended:?}"
    );
    assert!(!alone::late());
    assert!(alone::unwoken());
}

#[test]
fn a_check_after_one_that_was_late_starts_clean() {
    let refused = played(late(), 1, pinned(named(&[&["deferred"]])));
    assert_eq!(refused.unwrap_err(), alone::REFUSED);
    assert!(played(adding(), 1, |chain| chain.tries(3)).is_ok());
}

/// A future that wakes itself and waits `times` times, then is ready.
fn woken_itself(times: usize) -> impl Future<Output = ()> {
    let mut polls = 0;
    std::future::poll_fn(move |cx| {
        polls += 1;
        if polls > times {
            return Poll::Ready(());
        }
        cx.waker().wake_by_ref();
        Poll::Pending
    })
}

#[tokio::test]
async fn within_a_runtime_a_task_that_wakes_itself_often_isn_t_said_to_spin() {
    let busy = shared_steps(|| ()).step_async("busy", (), async |(): &(), ()| {
        woken_itself(alone::MOST_SPINS).await;
    });
    let claim = awaited(busy, 1, pinned(named(&[&["busy"]]))).await;
    assert!(claim.is_ok(), "{claim:?}");
}

#[tokio::test]
async fn within_a_runtime_a_failure_never_says_a_wake_may_have_been_deferred() {
    alone::scheduled();
    alone::saw_unwoken();
    let pin = pinned(named(&[&["add"], &["read_then_write"]]));
    let failure = awaited(counting(), 2, pin).await.unwrap_err();
    assert!(failure.starts_with(LOST), "{failure}");
}

/// Slots opened in turn, as a count.
struct Slots(Cell<usize>);

/// Async steps drawn as the run goes, on slots: `open` keeps one, and fails on a state's third;
/// `use` draws one kept. Each start and each take is counted in `counted`, which outlives `start`.
fn slots(counted: &Rc<[Cell<usize>; 2]>) -> SharedSteps<Slots> {
    let kept = crate::handles::<usize>("slot");
    let keeping = kept.clone();
    let (starts, opens, uses) = (Rc::clone(counted), Rc::clone(counted), Rc::clone(counted));
    shared_steps(move || {
        starts[0].set(starts[0].get() + 1);
        Slots(Cell::new(0))
    })
    .step_async("open", (), async move |slots: &Slots, ()| {
        yield_now().await;
        opens[1].set(opens[1].get() + 1);
        let slot = slots.0.replace(slots.0.get() + 1);
        assert!(slot < 2, "a third slot");
        keeping.keep(slot);
    })
    .step_async("use", kept, async move |_: &Slots, _slot| {
        yield_now().await;
        uses[1].set(uses[1].get() + 1);
    })
}

/// The starts and the takes `counted` counted while `run` ran, from none, and the line naming the
/// step that failed, if one did.
fn counted_in(
    counted: &[Cell<usize>; 2],
    run: impl FnOnce() -> Result<Bound, crate::attempt::Outcome>,
) -> (usize, usize, Option<String>) {
    counted.iter().for_each(|count| count.set(0));
    let failed = match run() {
        Ok(_) => None,
        Err(crate::attempt::Outcome::Failed(failure)) => {
            failure.steps.and_then(|steps| steps.line())
        }
        Err(other) => Some(format!("{other:?}")),
    };
    (counted[0].get(), counted[1].get(), failed)
}

#[test]
fn a_try_starts_and_takes_only_what_its_schedules_do() {
    // Decision 167: the try's first schedule draws the run as it takes the first steps, so the
    // try starts and takes exactly what playing its run, drawn already, does, and no more, and
    // ends where it does, as when a first step fails.
    let counted = Rc::new([Cell::new(0), Cell::new(0)]);
    let tasks = Tasks::new(slots(&counted), 2).unwrap();
    let played = |run| crate::attempt::caught(|| crate::checker::now(tasks.play(run, Mode::Alone)));
    let (mut first, mut failed) = (0, 0);
    for seed in 0..40 {
        let mut source = crate::Source::random(seed);
        let tried = counted_in(&counted, || {
            let run = crate::Domain::draw_for_check(&tasks, &mut source);
            let lent = source.lent();
            let tried = played(run);
            source.returned(lent);
            tried
        });
        let drawn = crate::Domain::draw(&tasks, &mut crate::Source::replay(&source.choices()));
        first += drawn.first.len();
        failed += usize::from(
            tried
                .2
                .as_deref()
                .is_some_and(|f| f.contains("of the first")),
        );
        assert_eq!(tried, counted_in(&counted, || played(drawn)), "seed {seed}");
    }
    assert!(
        first > 0 && failed > 0,
        "{first} first steps, {failed} failed"
    );
}

#[tokio::test(start_paused = true)]
async fn within_a_runtime_a_first_step_drawn_as_it_goes_may_await_its_timers() {
    let kept = crate::handles::<u8>("slot");
    let keeping = kept.clone();
    let timed = shared_steps(|| ())
        .step_async("open", (), async move |_: &(), ()| {
            tokio::time::sleep(Duration::from_millis(5)).await;
            keeping.keep(1);
        })
        .step_async("use", kept, async |_: &(), _| yield_now().await);
    let claim = awaited(timed, 2, |chain| chain.tries(10)).await.unwrap();
    assert!(claim.starts_with("passed on 2 tasks, 10 runs ("), "{claim}");
}
