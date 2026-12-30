use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};

use super::sync::{Mutex, Notify, RwLock, Semaphore, mpsc, oneshot, watch};
use super::task::{JoinError, JoinHandle};
use super::{Point, spawn};
use crate::how_sure::Pointed;
use crate::settings::Settings;
use crate::threads::tasks::executor::Task;
use crate::threads::tasks::{alone, hooks, on_its_own};
use crate::threads::{SharedSteps, Tasks, Threaded};
use crate::{Property, for_all, shared_steps, step, task};

/// A fresh directory for one test's files.
fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-tokio-{}-{}",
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

/// The step `name` on each of `tasks` tasks, pinned, with no random tries.
fn each<S: 'static>(name: &'static str, tasks: usize) -> impl FnOnce(Chain<S>) -> Chain<S> {
    move |chain| {
        let parts: Vec<_> = (0..tasks).map(|_| task([step(name, ())])).collect();
        chain.tries(0).example(parts)
    }
}

/// What a point waits before, as the executor hears it, polling `future` once as a task: none
/// when it didn't wait at one.
fn before<F: Future>(future: F) -> Option<String> {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    let (_, heard) = hooks::heard(|| future.as_mut().poll(&mut cx));
    heard.before
}

/// A count behind the shim's lock, shared with the tasks it spawns.
struct Count(Arc<Mutex<u32>>);

impl Count {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(0)))
    }

    fn value(&self) -> u32 {
        self.0.try_lock().map_or(u32::MAX, |count| *count)
    }
}

impl PartialEq for Count {
    fn eq(&self, other: &Self) -> bool {
        self.value() == other.value()
    }
}

impl Debug for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "count {}", self.value())
    }
}

/// A count behind tokio's own lock.
struct Plain(::tokio::sync::Mutex<u32>);

impl PartialEq for Plain {
    fn eq(&self, other: &Self) -> bool {
        self.0.try_lock().map(|count| *count).ok() == other.0.try_lock().map(|count| *count).ok()
    }
}

impl Debug for Plain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "count {:?}", self.0.try_lock().map(|count| *count).ok())
    }
}

#[test]
fn a_race_between_two_uncontended_locks_is_found_through_the_shims_and_not_tokio_s() {
    let shimmed = shared_steps(Count::new)
        .step_async("add", (), async |count: &Count, ()| {
            let seen = *count.0.lock().await;
            *count.0.lock().await = seen + 1;
        })
        .compared();
    let failure = played(shimmed, 2, each("add", 2)).unwrap_err();
    assert!(
        failure.starts_with("no order of the tasks' steps, one at a time, gives what they saw\n"),
        "{failure}"
    );
    assert!(
        failure.contains("paused before it locks at tests.rs:"),
        "{failure}"
    );
    let plain = shared_steps(|| Plain(::tokio::sync::Mutex::new(0)))
        .step_async("add", (), async |count: &Plain, ()| {
            let seen = *count.0.lock().await;
            *count.0.lock().await = seen + 1;
        })
        .compared();
    let claim = played(plain, 2, each("add", 2)).unwrap();
    assert!(claim.starts_with("passed on 2 tasks, 1 run ("), "{claim}");
}

#[test]
fn a_race_between_two_spawned_tasks_is_found_in_columns_of_their_own() {
    let spawning = shared_steps(Count::new)
        .step_async("add", (), async |count: &Count, ()| {
            let count = Arc::clone(&count.0);
            let added = spawn(async move {
                let seen = *count.lock().await;
                *count.lock().await = seen + 1;
            });
            added.await.unwrap();
        })
        .compared();
    let failure = played(spawning, 2, each("add", 2)).unwrap_err();
    assert!(
        failure.starts_with("no order of the tasks' steps, one at a time, gives what they saw\n"),
        "{failure}"
    );
    let steps = failure.split_once("  steps:\n").unwrap().1;
    let headers: Vec<&str> = steps.lines().next().unwrap().split_whitespace().collect();
    assert_eq!(
        headers,
        ["task", "1", "task", "2", "spawned", "1", "spawned", "2"],
        "{failure}"
    );
    assert!(steps.contains("spawned by task 1"), "{failure}");
    assert!(steps.contains("spawned by task 2"), "{failure}");
}

#[test]
fn a_deadlock_with_a_spawned_task_names_it() {
    let waiting = shared_steps(|| Arc::new(Notify::new())).step_async(
        "wait",
        (),
        async |notify: &Arc<Notify>, ()| {
            let notify = Arc::clone(notify);
            spawn(async move { notify.notified().await }).await.unwrap();
        },
    );
    let failure = played(waiting, 1, each("wait", 1)).unwrap_err();
    assert!(
        failure
            .starts_with("every task left waits for a wake no task will give: task 1, spawned 1\n"),
        "{failure}"
    );
}

#[test]
fn a_spawned_task_left_when_the_steps_are_done_is_cut_off() {
    let leaving = shared_steps(|| ()).step_async("leave", (), async |(): &(), ()| {
        drop(spawn(std::future::pending::<()>()));
    });
    let claim = played(leaving, 2, each("leave", 2)).unwrap();
    assert!(claim.starts_with("passed on 2 tasks, 1 run ("), "{claim}");
}

#[test]
fn a_replay_token_s_run_on_tasks_claims_nothing() {
    let dir = scratch();
    let look = |fails: bool, settings: Result<Settings, String>| {
        let steps = shared_steps(|| ()).step_async("look", (), async move |(): &(), ()| {
            assert!(!fails, "looked");
        });
        let property = for_all(steps).tasks(2).seed(0x5eed).tries(3);
        property.played(settings, &Pointed::new())
    };
    look(true, settings(&dir)).unwrap_err();
    let mut events = std::fs::read_dir(dir.join("out").join("events")).unwrap();
    let event = std::fs::read_to_string(events.next().unwrap().unwrap().path()).unwrap();
    let token = proptastic_files::events::token(&event).unwrap().unwrap();
    let mut replaying = settings(&dir).unwrap();
    replaying.token = Some(proptastic_files::token::Token::parse(&token).unwrap());
    assert_eq!(look(false, Ok(replaying)), Ok(String::new()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_task_at_many_points_in_a_row_isn_t_said_to_spin() {
    let busy = shared_steps(|| Mutex::new(0_usize)).step_async(
        "busy",
        (),
        async |count: &Mutex<usize>, ()| {
            for _ in 0..=alone::MOST_SPINS {
                *count.lock().await += 1;
            }
        },
    );
    let claim = played(busy, 1, each("busy", 1)).unwrap();
    assert!(claim.starts_with("passed on 1 task, 1 run ("), "{claim}");
}

#[test]
fn each_operation_that_awaits_is_a_point_named_by_its_place() {
    let named = |before: Option<String>, verb: &str, line: u32| {
        assert_eq!(before, Some(format!("{verb} at tests.rs:{line}")));
    };
    let mutex = Mutex::new(0);
    named(before(mutex.lock()), "locks", line!());
    let rwlock = RwLock::new(0);
    named(before(rwlock.read()), "reads", line!());
    named(before(rwlock.write()), "writes", line!());
    let notify = Notify::new();
    named(before(notify.notified()), "waits for a notify", line!());
    let permits = Semaphore::new(2);
    named(before(permits.acquire()), "acquires a permit", line!());
    named(before(permits.acquire_many(2)), "acquires permits", line!());
    let (sender, mut receiver) = mpsc::channel::<u8>(1);
    named(before(sender.send(1)), "sends", line!());
    named(before(sender.reserve()), "reserves", line!());
    named(before(receiver.recv()), "receives", line!());
    let (_unbounded, mut unbounded) = mpsc::unbounded_channel::<u8>();
    named(before(unbounded.recv()), "receives", line!());
    let (_once, once) = oneshot::channel::<u8>();
    let made = line!() - 1;
    named(before(once), "receives from the channel made", made);
    let (_watched, mut watching) = watch::channel(0);
    named(before(watching.changed()), "waits for a change", line!());
}

#[test]
fn a_point_waits_once_inside_a_task_and_not_at_all_outside_one() {
    let mut cx = Context::from_waker(Waker::noop());
    let mut point = Point::new("locks", std::panic::Location::caller());
    let (first, _) = hooks::heard(|| Pin::new(&mut point).poll(&mut cx));
    assert_eq!(first, Poll::Pending);
    let (second, heard) = hooks::heard(|| Pin::new(&mut point).poll(&mut cx));
    assert_eq!(second, Poll::Ready(()));
    assert_eq!(heard.before, None);
    let mut outside = Point::new("locks", std::panic::Location::caller());
    assert_eq!(Pin::new(&mut outside).poll(&mut cx), Poll::Ready(()));
}

#[test]
fn outside_a_task_the_locks_are_tokio_s_with_no_runtime() {
    let mutex = Mutex::new(1);
    *on_its_own(mutex.lock()).unwrap() += 1;
    assert_eq!(*mutex.try_lock().unwrap(), 2);
    let mut mutex = mutex;
    *mutex.get_mut() += 1;
    assert_eq!(mutex.into_inner(), 3);
    assert_eq!(Mutex::<u8>::default().into_inner(), 0);
    let rwlock = RwLock::new(4);
    assert_eq!(*on_its_own(rwlock.read()).unwrap(), 4);
    *on_its_own(rwlock.write()).unwrap() += 1;
    let mut rwlock = rwlock;
    *rwlock.get_mut() += 1;
    assert_eq!(rwlock.into_inner(), 6);
    assert_eq!(RwLock::<u8>::default().into_inner(), 0);
    let semaphore = Semaphore::new(3);
    drop(on_its_own(semaphore.acquire()).unwrap().unwrap());
    let many = on_its_own(semaphore.acquire_many(3)).unwrap().unwrap();
    assert_eq!(many.num_permits(), 3);
    assert_eq!(semaphore.available_permits(), 0);
    assert_eq!(
        Semaphore::MAX_PERMITS,
        ::tokio::sync::Semaphore::MAX_PERMITS
    );
}

#[test]
fn outside_a_task_a_notify_and_the_channels_are_tokio_s_with_no_runtime() {
    let notify = Notify::new();
    let mut notified = pin!(notify.notified());
    assert!(!notified.as_mut().enable());
    notify.notify_one();
    assert_eq!(on_its_own(notified), Some(()));
    let default = Notify::default();
    default.notify_one();
    assert_eq!(on_its_own(default.notified()), Some(()));
    let (sender, mut receiver) = mpsc::channel(2);
    let copy = sender.clone();
    on_its_own(sender.send(1)).unwrap().unwrap();
    on_its_own(copy.reserve()).unwrap().unwrap().send(2);
    assert_eq!(on_its_own(receiver.recv()), Some(Some(1)));
    assert_eq!(receiver.try_recv(), Ok(2));
    let (unbounded, mut received) = mpsc::unbounded_channel();
    unbounded.send(3).unwrap();
    assert_eq!(on_its_own(received.recv()), Some(Some(3)));
    assert!(received.try_recv().is_err());
    let (once, mut answer) = oneshot::channel();
    assert!(answer.try_recv().is_err());
    once.send(4).unwrap();
    assert_eq!(on_its_own(answer), Some(Ok(4)));
    let (watched, mut watching) = watch::channel(5);
    let mut subscribed = watched.subscribe();
    let mut cloned = watching.clone();
    watched.send(6).unwrap();
    on_its_own(watching.changed()).unwrap().unwrap();
    on_its_own(subscribed.changed()).unwrap().unwrap();
    assert_eq!(*cloned.borrow_and_update(), 6);
    assert_eq!(*watching.borrow(), 6);
}

/// `future`, spawned as though inside a task proptastic plays: its handle, and the task the
/// executor would play.
fn spawned<F>(future: F) -> (JoinHandle<F::Output>, Task<'static>)
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    let (handle, mut heard) = hooks::heard(|| spawn(future));
    assert_eq!(heard.spawned.len(), 1);
    (handle, heard.spawned.remove(0))
}

/// How many times it was woken.
#[derive(Default)]
struct Woken(AtomicUsize);

impl std::task::Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_played_task_s_handle_gives_its_output_once_it_ends() {
    let (handle, task) = spawned(async { 7 });
    assert!(!handle.is_finished());
    assert_eq!(on_its_own(task), Some(()));
    assert!(handle.is_finished());
    assert_eq!(on_its_own(handle).unwrap().unwrap(), 7);
}

#[test]
fn a_played_task_s_handle_waits_for_it_and_is_woken_when_it_ends() {
    let (handle, task) = spawned(async { 8 });
    let mut handle = pin!(handle);
    let woken = Arc::new(Woken::default());
    let waker = Waker::from(Arc::clone(&woken));
    let mut cx = Context::from_waker(&waker);
    assert!(handle.as_mut().poll(&mut cx).is_pending());
    assert_eq!(on_its_own(task), Some(()));
    assert_eq!(woken.0.load(Ordering::SeqCst), 1);
    assert!(matches!(handle.as_mut().poll(&mut cx), Poll::Ready(Ok(8))));
}

#[test]
fn a_played_task_that_panics_gives_its_panic() {
    let (handle, task) = spawned(async { panic!("boom") });
    let quiet = crate::attempt::caught(|| on_its_own(task));
    assert_eq!(quiet.ok(), Some(Some(())));
    let error = on_its_own(handle).unwrap().unwrap_err();
    assert!(error.is_panic());
    assert!(!error.is_cancelled());
    assert_eq!(error.to_string(), "task panicked");
    assert_eq!(format!("{error:?}"), "JoinError::Panic(..)");
    let payload = error.into_panic();
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"boom"));
}

#[test]
fn a_played_task_aborted_or_cut_off_is_cancelled() {
    let (handle, mut task) = spawned(std::future::pending::<()>());
    let mut cx = Context::from_waker(Waker::noop());
    assert!(task.as_mut().poll(&mut cx).is_pending());
    handle.abort();
    assert!(task.as_mut().poll(&mut cx).is_ready());
    assert!(
        task.as_mut().poll(&mut cx).is_ready(),
        "a task ended stays so"
    );
    assert!(handle.is_finished());
    let aborted = on_its_own(handle).unwrap().unwrap_err();
    assert!(aborted.is_cancelled());
    assert!(!aborted.is_panic());
    assert_eq!(aborted.to_string(), "task was cancelled");
    assert_eq!(format!("{aborted:?}"), "JoinError::Cancelled");
    let back = aborted.try_into_panic().unwrap_err();
    assert!(back.is_cancelled());
    let (handle, task) = spawned(std::future::pending::<()>());
    drop(task);
    assert!(on_its_own(handle).unwrap().unwrap_err().is_cancelled());
}

#[test]
fn an_abort_wakes_the_played_task_to_cancel_it() {
    let (handle, mut task) = spawned(std::future::pending::<()>());
    let woken = Arc::new(Woken::default());
    let waker = Waker::from(Arc::clone(&woken));
    let mut cx = Context::from_waker(&waker);
    assert!(task.as_mut().poll(&mut cx).is_pending());
    handle.abort();
    assert_eq!(woken.0.load(Ordering::SeqCst), 1);
    handle.abort();
    assert_eq!(
        woken.0.load(Ordering::SeqCst),
        1,
        "woken once, its waker taken"
    );
}

#[test]
#[should_panic(expected = "`JoinError` reason is not a panic: task was cancelled")]
fn a_cancelled_task_s_error_has_no_panic_to_give() {
    let (handle, task) = spawned(std::future::pending::<()>());
    drop(task);
    let _ = on_its_own(handle).unwrap().unwrap_err().into_panic();
}

#[tokio::test]
async fn outside_a_task_spawn_is_tokio_s() {
    assert_eq!(spawn(async { 9 }).await.unwrap(), 9);
    let panicked: JoinError = spawn(async { panic!("tokio's") }).await.unwrap_err();
    assert!(panicked.is_panic());
    assert!(!panicked.is_cancelled());
    assert!(panicked.to_string().contains("panicked"), "{panicked}");
    assert!(format!("{panicked:?}").contains("Panic"), "{panicked:?}");
    let payload = panicked.try_into_panic().unwrap();
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"tokio's"));
    let pending = spawn(std::future::pending::<()>());
    assert!(!pending.is_finished());
    pending.abort();
    let cancelled = pending.await.unwrap_err();
    assert!(cancelled.is_cancelled());
    assert!(!cancelled.is_panic());
    assert!(cancelled.try_into_panic().unwrap_err().is_cancelled());
    let finished = spawn(async {});
    while !finished.is_finished() {
        ::tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn outside_a_task_the_shims_are_tokio_s_in_a_runtime() {
    let count = Arc::new(Mutex::new(0));
    let adds: Vec<_> = (0..4)
        .map(|_| {
            let count = Arc::clone(&count);
            ::tokio::spawn(async move { *count.lock().await += 1 })
        })
        .collect();
    for add in adds {
        add.await.unwrap();
    }
    assert_eq!(*count.lock().await, 4);
}

/// A task that spawns one, which spawns another that sends it a value, which it gives: each
/// spawned task waits for one spawned after it.
async fn relayed() -> u8 {
    let (sender, receiver) = oneshot::channel();
    let relay = spawn(async move {
        spawn(async move { sender.send(5).unwrap() });
        receiver.await.unwrap()
    });
    relay.await.unwrap()
}

#[test]
fn a_step_taken_alone_plays_the_tasks_it_spawns_beside_it() {
    assert_eq!(on_its_own(relayed()), Some(5));
    let relaying = shared_steps(|| ()).step_async("relay", (), async |(): &(), ()| {
        assert_eq!(relayed().await, 5);
    });
    let first = |chain: Chain<()>| {
        chain
            .tries(0)
            .example([crate::first([step("relay", ())]), task([])])
    };
    let claim = played(relaying, 1, first).unwrap();
    assert!(claim.starts_with("passed on 1 task, 1 run ("), "{claim}");
}

#[tokio::test]
async fn within_a_runtime_a_step_taken_alone_plays_the_tasks_it_spawns_beside_it() {
    let wait = crate::threads::Mode::Within(std::time::Duration::from_secs(5));
    let relayed = crate::threads::tasks::driven(relayed(), wait).await;
    assert_eq!(relayed, Some(5));
}

#[test]
fn a_step_taken_alone_is_at_no_point() {
    let mutex = Mutex::new(0);
    let mut locking = pin!(hooks::Accompanied::new(async {
        *mutex.lock().await += 1;
    }));
    let mut cx = Context::from_waker(Waker::noop());
    assert_eq!(locking.as_mut().poll(&mut cx), Poll::Ready(()));
}

#[test]
fn a_task_spawned_beside_a_step_and_left_is_cut_off() {
    // A handle in an `Option`, as a future that gives a future reads as a forgotten `.await`.
    let step = async { Some(spawn(std::future::pending::<()>())) };
    let (handle, heard) = hooks::heard(|| on_its_own(step).flatten());
    assert!(
        heard.spawned.is_empty(),
        "the step's own spawns stay with it"
    );
    assert!(
        on_its_own(handle.unwrap())
            .unwrap()
            .unwrap_err()
            .is_cancelled()
    );
}

#[test]
fn a_notify_s_wait_enabled_after_a_notify_has_it_already() {
    let notify = Notify::new();
    notify.notify_one();
    let mut notified = pin!(notify.notified());
    assert!(notified.as_mut().enable());
}

/// A task beside a step, by hand: how many times it was polled, and its waker once it has one.
#[derive(Default)]
struct Watched {
    polls: AtomicUsize,
    waker: std::sync::Mutex<Option<Waker>>,
}

impl Watched {
    /// A task that notes each poll and its waker, ready once `ready` says so.
    fn task(self: &Arc<Self>, ready: bool) -> Task<'static> {
        let watched = Arc::clone(self);
        Box::pin(std::future::poll_fn(move |cx| {
            watched.polls.fetch_add(1, Ordering::SeqCst);
            *watched.waker.lock().unwrap() = Some(cx.waker().clone());
            if ready {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        }))
    }

    fn polls(&self) -> usize {
        self.polls.load(Ordering::SeqCst)
    }

    fn waker(&self) -> Waker {
        self.waker.lock().unwrap().clone().unwrap()
    }
}

/// A step that joins `task` beside it at its first poll, then waits with no wake each poll after.
fn joining(task: Task<'static>) -> impl Future<Output = ()> {
    let mut task = Some(task);
    std::future::poll_fn(move |_| {
        if let Some(task) = task.take() {
            hooks::join(task);
        }
        Poll::Pending
    })
}

#[test]
fn a_task_beside_a_step_is_polled_only_when_woken() {
    let watched = Arc::new(Watched::default());
    let mut step = pin!(hooks::Accompanied::new(joining(watched.task(false))));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(step.as_mut().poll(&mut cx).is_pending());
    assert_eq!(watched.polls(), 1);
    assert!(step.as_mut().poll(&mut cx).is_pending());
    assert_eq!(watched.polls(), 1, "not woken, so not polled");
    watched.waker().wake();
    assert!(step.as_mut().poll(&mut cx).is_pending());
    assert_eq!(watched.polls(), 2);
}

#[test]
fn a_task_beside_a_step_that_ended_is_never_polled_again() {
    let watched = Arc::new(Watched::default());
    let mut step = pin!(hooks::Accompanied::new(joining(watched.task(true))));
    let woken = Arc::new(Woken::default());
    let outer = Waker::from(Arc::clone(&woken));
    let mut cx = Context::from_waker(&outer);
    assert!(step.as_mut().poll(&mut cx).is_pending());
    assert_eq!(watched.polls(), 1);
    watched.waker().wake_by_ref();
    assert_eq!(
        woken.0.load(Ordering::SeqCst),
        1,
        "its wake wakes the step's"
    );
    assert!(step.as_mut().poll(&mut cx).is_pending());
    assert_eq!(watched.polls(), 1);
}
