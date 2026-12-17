//! AS3: races between tokio tasks found by proptastic's own executor, with real `tokio::sync`.

use std::sync::Arc;
use std::time::Duration;

use as0_async::engine::for_all;
use as0_async::tasks::{End, Mode, Schedule, Tasks, Verdict, explore, explore_alone};
use proptastic::{integers, lists};
use tokio::sync::{Mutex, Notify, mpsc};

/// Reads the counter, lets go of the lock, awaits something that suspends, then writes what it
/// read plus one: the lost update.
async fn read_then_write(counter: Arc<Mutex<u32>>) {
    let seen = *counter.lock().await;
    tokio::task::yield_now().await;
    *counter.lock().await = seen + 1;
}

/// Adds one under the lock: right on its own.
async fn add_one(counter: Arc<Mutex<u32>>) {
    *counter.lock().await += 1;
}

/// The two tasks on a fresh counter, `add_one` spawned first, played under `schedule`.
fn counter_race(schedule: Schedule) -> Verdict {
    let counter = Arc::new(Mutex::new(0));
    let mut tasks = Tasks::new();
    tasks.spawn("add_one", add_one(Arc::clone(&counter)));
    tasks.spawn("read_then_write", read_then_write(Arc::clone(&counter)));
    let played = tasks.play_alone(&schedule);
    let total = *counter.try_lock().expect("no task holds it");
    let wrong = (total != 2).then(|| format!("two adds left the counter at {total}"));
    Verdict { played, wrong }
}

#[tokio::test]
async fn fact_tokio_s_own_order_never_shows_the_lost_update() {
    // The race the explorer finds below, run as a test would run it: spawned in the same order on
    // the default runtime, it passes every time, so a test suite never sees it.
    for _ in 0..200 {
        let counter = Arc::new(Mutex::new(0));
        let first = tokio::spawn(add_one(Arc::clone(&counter)));
        let second = tokio::spawn(read_then_write(Arc::clone(&counter)));
        first.await.expect("joined");
        second.await.expect("joined");
        assert_eq!(*counter.lock().await, 2);
    }
}

#[test]
fn the_lost_update_on_a_tokio_mutex_is_found_with_one_preemption() {
    let explored = explore_alone(2, 1000, counter_race);
    let found = explored.failed.expect("the lost update");
    assert_eq!(found.failure, "two adds left the counter at 1");
    assert_eq!(found.played.preemptions(), 1);
    assert_eq!(found.at, 3);
    assert!(!explored.diverged);
    // Its pin replays it, every time.
    for _ in 0..10 {
        let replayed = counter_race(found.played.schedule());
        assert_eq!(replayed.failure(), Some(found.failure.clone()));
    }
    assert_eq!(found.played.pin(), r#"["read_then_write", "add_one"]"#);
    assert_eq!(
        found.played.interleaving(),
        "add_one       read_then_write\n\
         \x20             ran, waits\n\
         ran, finished\n\
         \x20             ran, finished\n"
    );
}

#[test]
fn a_lost_wakeup_from_notify_waiters_is_found_as_a_deadlock() {
    // `notify_waiters` wakes only the waiters already registered: run before the waiter has
    // polled, its wake is lost, and the waiter waits for ever.
    let play = |schedule: Schedule, notify_one: bool| {
        let notify = Arc::new(Notify::new());
        let mut tasks = Tasks::new();
        let waiter = Arc::clone(&notify);
        tasks.spawn("waiter", async move { waiter.notified().await });
        tasks.spawn("notifier", async move {
            if notify_one {
                notify.notify_one();
            } else {
                notify.notify_waiters();
            }
        });
        Verdict {
            played: tasks.play_alone(&schedule),
            wrong: None,
        }
    };
    let explored = explore_alone(2, 1000, |schedule| play(schedule, false));
    let found = explored.failed.expect("the lost wakeup");
    assert_eq!(found.played.end, End::Deadlock(vec!["waiter".to_string()]));
    assert_eq!(found.played.pin(), r#"["notifier"]"#);
    // `notify_one` keeps a permit for a waiter to come: every schedule passes.
    let fixed = explore_alone(2, 1000, |schedule| play(schedule, true));
    assert_eq!(fixed.failed, None);
    assert_eq!(fixed.schedules, 2);
}

#[test]
fn a_lock_held_across_an_await_deadlocks_on_some_schedule() {
    let explored = explore_alone(2, 1000, |schedule| {
        let first = Arc::new(Mutex::new(()));
        let second = Arc::new(Mutex::new(()));
        let mut tasks = Tasks::new();
        let (a1, a2) = (Arc::clone(&first), Arc::clone(&second));
        tasks.spawn("a", async move {
            let _held = a1.lock().await;
            tokio::task::yield_now().await;
            let _also = a2.lock().await;
        });
        tasks.spawn("b", async move {
            let _held = second.lock().await;
            tokio::task::yield_now().await;
            let _also = first.lock().await;
        });
        Verdict {
            played: tasks.play_alone(&schedule),
            wrong: None,
        }
    });
    let found = explored.failed.expect("the deadlock");
    assert_eq!(
        found.played.end,
        End::Deadlock(vec!["a".to_string(), "b".to_string()])
    );
    assert_eq!(found.played.preemptions(), 1);
}

#[test]
fn messages_on_a_channel_from_two_tasks_come_in_either_order() {
    let explored = explore_alone(2, 1000, |schedule| {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let mut tasks = Tasks::new();
        let other = sender.clone();
        tasks.spawn("opens", async move {
            sender.send("open").expect("sent");
        });
        tasks.spawn("closes", async move {
            other.send("close").expect("sent");
        });
        let played = tasks.play_alone(&schedule);
        let first = receiver.try_recv().ok();
        let wrong = (first != Some("open")).then(|| format!("{first:?} came first"));
        Verdict { played, wrong }
    });
    let found = explored.failed.expect("the other order");
    assert_eq!(found.failure, r#"Some("close") came first"#);
    assert_eq!(found.played.preemptions(), 0);
}

#[test]
fn a_race_between_two_awaits_that_never_suspend_is_not_found() {
    // The limit of real primitives: an uncontended `lock().await` is ready at once, so it's no
    // point, and on one thread no other task can run between the read and the write. On a
    // multi-thread runtime they can, so this race is real there; finding it needs points before
    // each operation, as `proptastic::sync` gives threads.
    let explored = explore_alone(2, 1000, |schedule| {
        let counter = Arc::new(Mutex::new(0_u32));
        let mut tasks = Tasks::new();
        for name in ["a", "b"] {
            let counter = Arc::clone(&counter);
            tasks.spawn(name, async move {
                let seen = *counter.lock().await;
                *counter.lock().await = seen + 1;
            });
        }
        let played = tasks.play_alone(&schedule);
        let total = *counter.try_lock().expect("free");
        Verdict {
            played,
            wrong: (total != 2).then(|| "lost".to_string()),
        }
    });
    assert_eq!(explored.failed, None);
    assert_eq!(explored.schedules, 2);
}

#[tokio::test(start_paused = true)]
async fn within_tokio_tasks_may_sleep_on_its_timers_and_the_race_is_still_found() {
    // The executor as a future on the test's runtime: a task waiting on tokio's timer is woken by
    // the runtime, and paused time keeps the order of wakes the same every play.
    let explored = explore(2, 1000, async |schedule| {
        let counter = Arc::new(Mutex::new(0));
        let mut tasks = Tasks::new();
        let theirs = Arc::clone(&counter);
        tasks.spawn("add_one", add_one(Arc::clone(&counter)));
        tasks.spawn("reads_sleeps_writes", async move {
            let seen = *theirs.lock().await;
            tokio::time::sleep(Duration::from_millis(5)).await;
            *theirs.lock().await = seen + 1;
        });
        let played = tasks.play(&schedule, Mode::Within).await;
        let total = *counter.lock().await;
        Verdict {
            played,
            wrong: (total != 2).then(|| format!("left at {total}")),
        }
    })
    .await;
    let found = explored.failed.expect("found within tokio");
    assert_eq!(found.failure, "left at 1");
    assert!(!explored.diverged);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn within_a_multi_thread_runtime_the_executor_is_one_future_and_still_decides() {
    let explored = explore(2, 1000, async |schedule| {
        let counter = Arc::new(Mutex::new(0));
        let mut tasks = Tasks::new();
        tasks.spawn("add_one", add_one(Arc::clone(&counter)));
        tasks.spawn("read_then_write", read_then_write(Arc::clone(&counter)));
        let played = tasks.play(&schedule, Mode::Within).await;
        let total = *counter.lock().await;
        Verdict {
            played,
            wrong: (total != 2).then(|| format!("left at {total}")),
        }
    })
    .await;
    assert_eq!(explored.failed.expect("found").played.preemptions(), 1);
}

#[test]
fn a_schedule_drawn_as_choices_is_shrunk_by_the_engine() {
    // The other way to search: a schedule's picks drawn by a property, so the library's shrinker
    // shrinks them and the library's pin line pins them. A pick of 0 never preempts.
    let ran = for_all(lists(integers::<u64>().at_most(1)))
        .seed(11)
        .ran(|picks: Vec<u64>| {
            let verdict = counter_race(Schedule::Picks(picks));
            assert_eq!(verdict.failure(), None);
        });
    let failed = ran.failed.expect("found by random picks");
    // One preemption, after the reader's first wait: everything else shrank to 0.
    assert_eq!(failed.counterexample, "[1, 1]");
    assert_eq!(
        failed.message,
        "assertion `left == right` failed\n  left: Some(\"two adds left the counter at 1\")\n right: None"
    );
}

// --- Within actix: clients of an actor, interleaved ------------------------------------------

mod actix_clients {
    use std::cell::RefCell;
    use std::rc::Rc;

    use actix::{Actor, Addr, Context, Handler, Message};
    use as0_async::tasks::{Mode, Tasks, Verdict, explore};

    /// A counter kept by an actor, read and written by separate messages.
    struct Counter(u32);

    impl Actor for Counter {
        type Context = Context<Self>;
    }

    #[derive(Message)]
    #[rtype(result = "u32")]
    struct Get;

    #[derive(Message)]
    #[rtype(result = "()")]
    struct Set(u32);

    impl Handler<Get> for Counter {
        type Result = u32;

        fn handle(&mut self, _: Get, _: &mut Context<Self>) -> u32 {
            self.0
        }
    }

    impl Handler<Set> for Counter {
        type Result = ();

        fn handle(&mut self, Set(value): Set, _: &mut Context<Self>) {
            self.0 = value;
        }
    }

    /// Reads through one message and writes through another: each `.send(…).await` waits for the
    /// actor, which actix runs, so each is a point.
    async fn add_one(
        counter: Addr<Counter>,
        done: Rc<RefCell<Vec<&'static str>>>,
        name: &'static str,
    ) {
        let seen = counter.send(Get).await.expect("delivered");
        counter.send(Set(seen + 1)).await.expect("delivered");
        done.borrow_mut().push(name);
    }

    #[actix_rt::test]
    async fn two_clients_of_an_actor_lose_an_update_and_the_executor_runs_inside_the_system() {
        // Tasks that aren't `Send` (an `Rc`), on actix's single-threaded system; the actor runs on
        // actix's own scheduler, outside the executor, and wakes the client it answers.
        let explored = explore(2, 1000, async |schedule| {
            let counter = Counter(0).start();
            let done = Rc::new(RefCell::new(Vec::new()));
            let mut tasks = Tasks::new();
            for name in ["first", "second"] {
                tasks.spawn(name, add_one(counter.clone(), Rc::clone(&done), name));
            }
            let played = tasks.play(&schedule, Mode::Within).await;
            let total = counter.send(Get).await.expect("delivered");
            Verdict {
                played,
                wrong: (total != 2).then(|| format!("two clients left the count at {total}")),
            }
        })
        .await;
        let found = explored.failed.expect("the lost update across messages");
        assert_eq!(found.failure, "two clients left the count at 1");
        assert!(!explored.diverged);
    }
}
