# Async properties, steps and task interleavings (AS0)

The spike for 1.1.0's async cards, AS1 to AS4: how the Rust edition runs a property, a stateful
model and a race search on Tokio and Actix, proved on real tokio and actix-web before the slices
build it into the library. Run on 6 December 2026, on Linux, against `main` at 2d14b54 (#80),
with toolchain 1.100.0, tokio 1.54.1, actix-web 4.21.0, actix 0.13.6 and actix-rt 2.16.0.

The prototypes are in this directory, a workspace of its own as RS1's and RS2's are, so the
library's builds, coverage, mutants and `Cargo.lock` never see them; tokio and actix are
dev-dependencies of this crate alone. `sh spikes/as0-async/run.sh` runs the tests, clippy and
rustfmt on the pinned toolchain, then builds the prototypes on 1.85. Nothing here merges into the
library.

| File | What it proves |
|---|---|
| `src/engine.rs` | AS1: one engine written `async`, driven by `.check` with no runtime and awaited by `.check_async` on the test's |
| `src/tried.rs` | AS1: a try's scope entered for each poll, so the quiet panic hook, its place and `classify` work wherever and whenever the future is polled; a wall-clock deadline that needs no runtime |
| `src/steps.rs` | AS2: async steps, `AsyncFn(&mut S, A)` erased behind one trait, taken by `.await` |
| `src/tasks.rs` | AS3: proptastic's own executor for tasks, a schedule as the task picked at each point, every schedule within a preemption bound, and a schedule drawn as choices |
| `tests/as1_tokio.rs` | 9 tests: both tokio flavours, timers, spawned tasks, shrinking, identity, labels across threads, timeouts, paused time, and why blocking is refused |
| `tests/as1_actix.rs` | 2 tests: an actix-web handler property through `init_service` and `call_service` |
| `tests/as2_steps.rs` | 2 tests: a tokio service through a trait of `async fn`s, an actix actor through its messages |
| `tests/as3_tasks.rs` | 10 tests: a lost update, a lost wakeup, a deadlock, a channel's order, the limit, on tokio and inside actix's system |
| `tests/pins.rs` | 1 test: `example`'s pin inserter in an `async fn` test |

All 24 pass. The engine is the library's run cut to what the questions need: random tries drawn
by the library's own domains from its `Source`, and a failure shrunk by replaying its choices with
a few greedy passes, not the library's shrinker. Where this report says "the engine", it means
that cut, unless it says the library's.

## AS1: async properties

### The shape: `check_async`, inherent, awaited

```rust
#[tokio::test]
async fn totals_add_up() {
    let app = start().await;
    for_all(lists(integers::<u32>()))
        .check_async(async |values| {
            assert_eq!(app.total(&values).await, values.iter().sum());
        })
        .await;
}
```

Of the three shapes, `check_async` is the one that works:

- **`check` accepting `impl Future`** can't be written. A sync `check` would have to block on each
  try's future, and inside a runtime every way to block is refused or deadlocks:
  `Handle::block_on` panics with "Cannot start a runtime from within a runtime",
  `block_in_place` panics on the current-thread flavour, the default for `#[tokio::test]` and
  the only one actix has (`fact_a_sync_check_that_blocks_on_its_future_panics_inside_a_runtime`),
  and a private `block_on` starves the one thread tokio's timers and IO are driven on. And a
  closure returning a future is also an `FnMut(T) -> impl Future`, so one generic `check` can't
  tell the two apart; a forgotten `.await` would pass silently.
- **An extension trait** fits a separate crate, `proptastic-tokio`, adding a method to a type it
  doesn't own. With no runtime dependency (below) there is no such crate, and an inherent method
  needs no `use`.
- **`check_async`** is a plain method that returns `impl Future<Output = ()>`, awaited where
  `check` is called, and panics with the same report when it fails. It takes an
  `impl AsyncFnMut(T) -> R`: an async closure (stable in 1.85, the MSRV) may borrow what it
  captures across its `.await`s, so `&app` works in the check, as
  `a_handler_property_runs_inside_actix_web_s_test_system` shows; a closure returning a future
  can't.

It's a plain `fn` with `#[track_caller]`, not an `async fn`: `#[track_caller]` on an `async fn`
isn't stable, and the test's identity must be read at the call, on the test's thread, before the
future is polled anywhere (below).

### Runtime-agnostic, no features

proptastic depends on no runtime. `check_async`'s future is polled by whichever runtime awaits it,
and each try's future is polled inside it, so tokio's timers, IO, `spawn` and actix's actors work
in the check as they do in the test. There are no `tokio` or `actix-rt` features to pick, nothing
to keep in step with their releases, and no runtime of proptastic's to nest. The prototype's
`src` has no dependency but `proptastic`.

### One engine, two drivers

The library's run calls the check in 27 signatures across 9 files: examples, the saved
counterexample, the corpus, the tries, the search, shrinking, `explain`'s redraws and following.
The design makes the run `async` once, over a `Checker` trait whose one method runs a try:

```rust
trait Checker<T> {
    fn attempt(&mut self, value: T) -> impl Future<Output = Outcome<Option<String>>>;
}
```

`.check(|x| …)` gives it a `Synchronous` checker, whose futures are ready on their first poll, and
drives the whole run with one poll under `Waker::noop()` (`engine::now`; a run that waits there is
proptastic's bug and panics saying so). `.check_async(async |x| …)` gives it an `Asynchronous` one
and returns the run's future. So sync and async share every line of the run, and a seed finds the
same counterexample either way: `a_sync_check_runs_on_the_same_engine_with_no_runtime` and
`a_failure_shrinks_on_a_multi_thread_runtime_through_spawned_tasks` shrink seed 7's failure to the
same `[12, 28, 60]`, one with no runtime, one through tasks spawned onto tokio's workers.

The other design was a bridge: the library's run unchanged on a thread of its own, sending each
input to the test's task and waiting for the outcome. It was rejected on what the code showed:

- Every value, domain and the property itself would have to be `Send + 'static` to cross to that
  thread, and `Steps<S>` keeps its steps in `Rc`s (`steps.rs`), so no stateful test could cross
  at all; AS2 would need a second, `Arc`-based steps type.
- The try's context is in thread-locals on the run's thread (`attempt`, `statistics`,
  `targeting`, `handles`, `recorded`), while the check runs on the runtime's: each would have to
  be shipped across and back for every try.
- A panic re-raised on the run's thread with `resume_unwind` doesn't reach the hook, so `failed
  at` and the bug's place are lost.

The async engine has none of these: nothing is sent, nothing needs `Send`, and the context is the
future's (below). Its cost is the conversion, the largest piece of the plan.

### Inside `#[tokio::test]` and `#[actix_web::test]`

`#[tokio::test]` of either flavour, and `#[actix_web::test]` and `#[actix_rt::test]`, expand to a
plain `#[test]` that blocks on the body on libtest's own thread. The run is a future in that body,
so nothing nests:

- current-thread: tokio's timers fire between the try's polls, which a blocking bridge would
  deadlock (`an_async_check_awaits_tokio_timers_on_a_current_thread_runtime`);
- multi-thread: the check spawns onto the workers and awaits them, and shrinking reruns it
  (`a_failure_shrinks_on_a_multi_thread_runtime_through_spawned_tasks`);
- actix-web: `init_service` once, `call_service` and `read_body` in each try, a handler's bug
  shrunk to `"aaaaaaaaaaaaaaaaaaaaa"`, the shortest name past 20
  (`a_handler_property_runs_inside_actix_web_s_test_system`);
- paused time: `start_paused = true` runs an hour's sleep in each of 10 tries at once
  (`paused_time_runs_a_long_sleep_at_once_and_the_deadline_is_real_time`).

### The try's scope, per poll

A sync try runs start to finish on one thread, so the library marks the thread as inside a try
for that long. A future doesn't: on a current-thread runtime other tasks run on the same thread
between its polls, and on a multi-thread one its next poll may be on another thread. So `Tried`
enters the scope for each poll and leaves it after, and what the try gathered travels in the
future:

```rust
fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let outer_inside = INSIDE_A_TRY.with(|inside| inside.replace(true));
    let outer_labels = LABELS.with(|labels| labels.replace(this.labels.take()));
    let polled = panic::catch_unwind(AssertUnwindSafe(|| this.future.as_mut().poll(cx)));
    this.labels = LABELS.with(|labels| labels.replace(outer_labels));
    INSIDE_A_TRY.with(|inside| inside.set(outer_inside));
    // … the place the hook noted, and the outcome
}
```

Proved: the quiet hook notes the assertion's own `failed at` in an async check; `classify` counts
every try's label when the whole property runs on a worker with its polls hopping threads
(`a_property_spawned_onto_a_worker_keeps_its_labels_per_try`); and a task the check spawned
panics loudly, as the runtime's, reaching the check as a `JoinError`
(`a_panic_in_a_task_the_check_spawned_stays_the_runtime_s`). The library's port swaps every
try-scoped thread-local this way: `attempt`'s two, `statistics`' labels and `require`,
`targeting`'s scores, `handles`' pool, `recorded`'s slot. A `classify` called from a task the check
spawned is outside every poll of the try, so it isn't counted.

### Shrinking, budget and timeouts

- **Shrinking reruns a future** by calling the check again: a future runs once, so every candidate
  is a fresh future from the `AsyncFnMut`, polled to the end before the next. Nothing else about
  shrinking changes.
- **Budget.** The tries, `PROPTASTIC_TRIES` and `fuzz`'s `PROPTASTIC_BUDGET` are counted between
  tries, as now; an `.await` inside a try doesn't touch them.
- **Timeouts.** The library has no try timeout today: a sync try that never returns hangs the
  test, and a thread that reaches no point in 10 s is called stuck and left running, as a thread
  can't be stopped. An async try can be: dropping its future stops it at its last `.await`. The
  prototype's deadline is a parked thread that wakes the try, so it needs no runtime, and it's the
  wall clock's, so tokio's paused clock can't hide a try that never finishes
  (`a_try_that_never_finishes_times_out_and_is_dropped`). The proposal: an async try still pending
  after threads' 10 s is dropped and fails as stuck, its bug keyed on being stuck. A try that
  blocks its thread without an `.await` can't be stopped, as a sync one can't.

### Identity, `RL29` and the CLI's commands

The binary id (RL29, decision 125) comes from the environment and the test binary's name, and
`at` from `for_all`'s `#[track_caller]`: neither depends on a thread. The test's name comes from
libtest's thread, which is where the test body is blocked on in every runtime's test attribute, so
it's read in `check_async` itself, at the call, never inside the future. Every AS1 test asserts the
identity is its own name, including the one whose property runs on a tokio worker. A chain built
inside a task spawned onto a worker sees the worker's name, `tokio-rt-worker`
(`a_failing_check_panics_the_test_with_the_report`), and needs `.id(…)`, as a chain on a thread
the test started does today.

So `run --only`, `explain`, `example` and the rerun line need no change: an async test is a
`#[test]` like any other, run by `--exact <path>`. `example`'s pin goes after the `for_all(…)` line
of a chain ending `.check_async(…).await` in an `async fn` under `#[tokio::test]`
(`a_pin_goes_into_a_chain_awaited_in_an_async_test`, run through `proptastic-pin` itself), and
is found again to remove.

## AS2: async steps

### How they're written and generated

A step whose take is async is an async closure over `&mut S`, an `AsyncFn(&mut S, A) -> R`. That
trait can't be a trait object, so one hidden trait erases it, boxing the call's future for the
borrow of the state and the closure together:

```rust
pub trait Takes<S, A> {
    fn take<'a>(&'a self, state: &'a mut S, arguments: A) -> Taking<'a>
    where S: 'a, A: 'a;
}

impl<S, A, R: CheckResult, F: AsyncFn(&mut S, A) -> R> Takes<S, A> for F {
    fn take<'a>(&'a self, state: &'a mut S, arguments: A) -> Taking<'a>
    where S: 'a, A: 'a,
    {
        Box::pin(async move { self(state, arguments).await.failure() })
    }
}
```

`Steps<S>` gains `.step_async(name, arguments, async |state, …| …)` beside `.step`, keeping the
take as `Rc<dyn for<'a> Fn(&'a mut S, Box<dyn Any>) -> Taking<'a>>`, and `play` awaits each
step. `#[step_builder]` stops refusing `async fn` and writes, for each one, what
`tests/as2_steps.rs`'s `StoreSteps` writes by hand:

```rust
#[step_builder]
trait Store {
    async fn put(&mut self, key: u8, value: u32);
    async fn remove(&mut self, key: u8);
}

// written beside it, for `put`:
fn put(self, key: impl IntoDomain<u8>, value: impl IntoDomain<u32>) -> Self {
    Self(self.0.step_async(
        "put",
        (key, value),
        async |state: &mut S, (key, value): (u8, u32)| state.put(key, value).await,
    ))
}
```

Its pins are unchanged: `put(1_u8, 0_u32)` pins the step, async or not. A run with an async step
needs `.check_async().await`; `.check()` refuses it at run time, saying to.

### How they're driven, and `Send`

A run is drawn and taken on the task that awaits the property, never sent, so nothing needs
`Send`: not the state, not the arguments, not a step's future. `async fn` in a trait gives futures
with no `Send` bound, and that's fine here, with no `trait_variant` or return-type notation: the
tokio test's state holds an `Rc` across an `.await` inside an `async fn` step, on a multi-thread
runtime (`a_tokio_service_s_count_is_found_wrong_through_async_steps`). The steps found the
service's miscount, shrunk to `[put(1, 0), remove0]`.

Actors are driven through their messages, each step a `send(…).await`, each try starting its
actor in the steps' `start`, which runs inside the try's poll on actix's system
(`an_actor_driven_by_its_messages_is_found_letting_an_overdraft_through`, shrunk to
`[withdraw1]`).

## AS3: task interleavings

### The four approaches

| Approach | Races it finds | Real `tokio::sync` and `tokio::spawn`? | Shrinking and pinning | Unstable flags |
|---|---|---|---|---|
| **proptastic's own executor** (prototyped) | A lost update, a lost wakeup, a deadlock from a lock held across `.await`, a channel's order: any race whose window spans a point where a task waits | `tokio::sync`, `Notify`, channels and any runtime-agnostic primitive, unchanged, as they wake through the waker they're given. `tokio::spawn` inside the code under test goes to tokio and isn't scheduled | proptastic's: a schedule is the task picked at each point, explored fewest preemptions first and pinned by the tasks' names, or drawn as choices the shrinker shrinks | None |
| **tokio's current-thread runtime with yields** | Only orders reachable by inserting `yield_now` around tasks; the order among ready tasks is tokio's FIFO | Yes, both, since it's tokio | A schedule is a count of yields per task: shrinkable, but it replays only on the same tokio version, as it depends on the scheduler's internals | None |
| **tokio's test-util and unstable features** | None by themselves: `test-util` pauses and advances time; `--cfg tokio_unstable`'s `rng_seed` seeds `select!`, not task order | Yes | None | `tokio_unstable` is a `RUSTFLAGS` cfg, which users can't be asked to set; `test-util` is a plain feature and composes with the first approach |
| **A model checker for async, loom or shuttle** | Everything their own primitives see, including races between operations that never wait | No: loom needs its `loom::sync` and tokio's `--cfg loom` is tokio's own test setup, not a user's; shuttle needs its own primitives and executor | Theirs: an opaque schedule string, not proptastic's shrinking, pins or words | loom: `--cfg loom` |

The first is the one that fits: it works with the code as written, on stable, and its schedules
are proptastic's to shrink and pin, as threads' are. It's what `threads` already is for threads:
its scheduler decides who runs next at a point, here a poll that returned `Pending`.

### What the prototype found

`tasks.rs` polls each task itself, one poll at a time; a task's waker marks it ready; at each point
where more than one is ready the schedule picks. `explore` plays every schedule within 2
preemptions, fewest first, up to 1,000, as `threads::explorer` does. The race the card names, two
tasks reading and writing a `tokio::sync::Mutex`-guarded counter across an `.await`:

```rust
async fn read_then_write(counter: Arc<Mutex<u32>>) {
    let seen = *counter.lock().await;
    tokio::task::yield_now().await;
    *counter.lock().await = seen + 1;
}

async fn add_one(counter: Arc<Mutex<u32>>) {
    *counter.lock().await += 1;
}
```

Spawned in that order on tokio, it passes 200 times out of 200
(`fact_tokio_s_own_order_never_shows_the_lost_update`). The executor finds it on its third
schedule, with one preemption, and its pin replays it every time:

```text
two adds left the counter at 1
  pin: ["read_then_write", "add_one"]

add_one       read_then_write
              ran, waits
ran, finished
              ran, finished
```

And, each a test in `tests/as3_tasks.rs`:

- **A lost wakeup**: `notify_waiters()` run before the waiter's first poll is lost, and the waiter
  waits for ever. Played alone, no task ready and one unfinished is a deadlock, found exactly:
  `every task left waits for a wake no task will give: waiter`, pinned `["notifier"]`. With
  `notify_one`, which keeps a permit, both schedules pass.
- **A lock held across `.await`**: two tasks taking two mutexes in opposite orders deadlock on a
  schedule with one preemption.
- **A channel's order**: two senders' messages arrive in either order, found with no preemption.
- **Within tokio**: the executor is itself a future, so a task can wait on tokio's timer and be
  woken by the runtime; under `start_paused` the wakes come in the same order every play, and the
  race with a `sleep` in its window is found and replays (`diverged` stays false). The same on a
  multi-thread runtime: the executor is one future there, so it still decides.
- **Within actix**: two clients of an actor, each reading by one message and writing by another,
  lose an update; the tasks hold an `Rc`, so aren't `Send`; the actor runs on actix's own
  scheduler outside the executor and wakes the client it answers. Found, its play never
  diverging.
- **A schedule as choices**: `Schedule::Picks` takes a pick among the ready tasks at each point,
  the one that ran last first, so a pick of 0 never preempts. A property over the picks finds the
  lost update and shrinks them to `[1, 1]`: the library's shrinker and pin line, unchanged.

### Its limits

- **A point is a real wait.** An uncontended `lock().await` is ready at once, so it isn't a point:
  on one thread, nothing can run between two such awaits
  (`a_race_between_two_awaits_that_never_suspend_is_not_found`, which explores both schedules
  and finds nothing). On a multi-thread runtime, two workers can, so that race is real there.
  Finding it needs a point before every operation, as `proptastic::sync` gives threads: wrappers
  of `tokio::sync`'s types under `cfg(proptastic)` that yield to the executor first. That's a
  second slice, not 1.1.0's, and the docs say what the executor doesn't search.
- **Only the tasks given to proptastic are scheduled.** A `tokio::spawn` inside the code under
  test runs on tokio's scheduler, really, but in tokio's order. Scheduling those needs a
  `cfg(proptastic)` spawn, the same second slice.
- **Within a runtime, a deadlock is a timeout.** Played alone, every wake is the tasks', so none
  ready is a deadlock at once. Within a runtime a task may be waiting on a timer, IO or an actor,
  so none ready means wait; a play that waits 10 s with no wake is stuck, as threads' is.
  `start_paused` makes timers immediate and their order fixed.
- **Replays need the outside to answer the same way.** A schedule is replayed by the picks; if a
  pick's task isn't ready where it was, the play notes it `diverged`, and the failure must say the
  schedule couldn't be replayed, naming the waits outside the tasks.

### What the library would make of it

`.tasks(n)` is the async counterpart of `.threads(n)`: shared async steps, each `async |state: &S,
…|`, drawn onto n tasks after the first steps, every try played on every schedule within
decision 39's bounds by the executor, `threads`' explorer, interleaving view, linearizer and
`noorder` reused, and pinned `[first([…]), task([…]), task([…])]`. The state is shared by `&S`
among tasks on one thread, so it needs neither `Send` nor `Sync`, where threads' needs both. Under
`.check()`, with no runtime, the tasks are played alone and a deadlock is exact; under
`.check_async().await` they're played within the runtime.

## Actix

- **`init_service` and `call_service` in an AS1 property**: yes. The service is built once before
  the chain and borrowed by the async closure in every try (`tests/as1_actix.rs`).
- **Actors as AS2 steps**: yes, through their messages, each try starting its own actor
  (`tests/as2_steps.rs`).
- **actix-rt's system and the AS3 executor**: compatible. The executor is a future on the
  system's one thread, its tasks needn't be `Send`, and actors answer through wakers. What actix
  itself spawns, an actor's own futures included, runs in actix's order, outside the executor.

## Dependencies

### cargo-deny

`cargo deny check` (0.22.3, the repository's `deny.toml`), run in this worktree with the crates
added and then reverted:

| Where the crates were added | Resolved | Result |
|---|---|---|
| `tokio`, `actix-web`, `actix`, `actix-rt` as optional dependencies of `proptastic` | actix-web 4.12.1, actix-http 3.11.2, actix-rt 2.11.0, actix 0.13.5, tokio 1.54.1 | **Fails**: 8 advisories on actix-http 3.11.2 (request smuggling, decompression limits, the keep-alive header timeout, RUSTSEC-2026-0554 among them), and `encoding_rs`'s `BSD-3-Clause` isn't in the licence list |
| `tokio` optional in `proptastic`, the actix crates as dev-dependencies of `docs` | the same old actix | **Fails**: the same 8 advisories, and `time` 0.3.45's RUSTSEC-2026-0009; licences pass |
| The same, after `cargo update --ignore-rust-version` for actix and `time` | actix-web 4.21.0, actix-http 3.22.3, actix-rt 2.16.0, actix 0.13.6, time 0.3.55 | **Passes**: advisories, bans, licences and sources all ok |

The cause is the MSRV. The workspace's resolver (`resolver = "3"`) picks the newest versions every
member's `rust-version` allows, and `proptastic`'s is 1.85. Every actix-web, actix-http and
actix-rt release that fixes those advisories needs 1.89, and `time` 0.3.47 on needs 1.88, so the
workspace's lock falls back to the vulnerable ones even for a member at 1.100. tokio is fine:
1.54.1, the newest, needs exactly 1.85.

### Which are features, and which only examples'

- **`proptastic`: none.** No runtime feature, as the design needs none. tokio as a
  dev-dependency of `proptastic`'s own tests is fine at 1.85.
- **actix-web, actix and actix-rt: only in an examples workspace of their own**, like this spike,
  with its own `Cargo.lock` and a `rust-version` of 1.89 or later, built and run in CI, and checked
  by cargo-deny against its own lock: `audit.yml` runs on the root manifest only today, so it
  needs a second run. In the main workspace they'd either hold the lock to vulnerable releases or
  need `incompatible-rust-versions = "allow"` for the whole workspace, which would let the
  library's other dependencies drift past its MSRV unnoticed.
- `encoding_rs`'s `(Apache-2.0 OR MIT) AND BSD-3-Clause` fails the licence list only as a
  dependency of a published crate; as an example's dev-dependency it passed. Adding
  `BSD-3-Clause` to `allow` is the choice if one ever ships with it.

### MSRV 1.85

The prototypes in `src` build on 1.85.0 (`run.sh`): async closures, `AsyncFnMut` bounds and
`Waker::noop` are all 1.85. Let chains (1.88) were avoided. The tests need 1.89, as actix-web does,
so on 1.85 they weren't run.

## Proposed contract decisions

For the coordinator's contract agent. Java is synchronous: it has threads, which decision 39's
words already cover, and no async checks, steps or tasks, so every one of these is Rust-only, and
the contract records them as `differences` of the Rust edition, from R33.

1. **R33, language, chain: `.check_async(async |x| …).await`**, beside `.check(…)`, and
   `for_all(steps).check_async().await`. Reason: a sync check can't run a future inside a
   runtime: blocking on one there panics or deadlocks, and a closure returning a future is also
   an `FnMut`, so one `check` can't take both. Word: `checkAsync`, on `chain`.
2. **R34, language, steps: async steps.** `async fn` in a `#[step_builder]` trait, and
   `.step_async(name, arguments, async |state, …| …)` beside `.step`; a run with one needs
   `check_async`. Pins unchanged. Word: `stepAsync`, on `steps`.
3. **R35, language, steps on tasks: `.tasks(n)`**, the async counterpart of `.threads(n)`, and
   the pin function `task([…])` beside `thread([…])`. Steps over a shared state on n tasks,
   played on every schedule within decision 39's bounds by proptastic's own executor, a point
   wherever a task waits. The state needs neither `Send` nor `Sync`. Words: `tasks` on `chain`,
   `task` a `function`.
4. **A decision, Rust-only: no runtime.** The library depends on no async runtime and has no
   runtime features: a property's future, its tries' and its tasks' are polled by the runtime
   that awaits it. Examples of tokio and actix are built in their own workspace.
5. **A decision, Rust-only: a try's scope is each poll of its future.** `classify`, `require`,
   `target`, `keep`, `drop` and `record` count for the try whose future is being polled; from a
   task the check spawned they aren't counted. A panic outside a try's poll is the runtime's and
   is printed.
6. **R36, output, failure: an async try or a play of tasks still waiting after 10 s is dropped
   and fails as stuck**, which threads' decision 39 can only leave running; its bug is keyed on
   being stuck. Real time, never a runtime's paused clock.
7. **R37, output, steps on tasks: a deadlock among tasks** (played without a runtime) names the
   tasks waiting; a schedule that couldn't be replayed, because a task wasn't ready where its pin
   says, says so and why.
8. **R38, absent: races between operations that never wait.** The executor's points are where a
   task waits; races that need two workers at once, and tasks the code under test spawns itself,
   aren't searched in 1.1.0. Substitute: steps on threads over `proptastic::sync` for sync code.
9. **The identity binding**, amended: the test's name is libtest's thread's, read where the chain
   is called; a chain called inside a task on another thread, as on a thread the test started,
   needs `.id(…)`.

## The slice plan

| Slice | What | Size | After |
|---|---|---|---|
| **AS1a** | The run made `async` over a `Checker`; `.check` drives it with `now`. No public change: today's tests prove nothing moved | L: run, shrinking, explain, search, following, counted, written, stateful and follows, the 27 signatures and what they call | the contract's R33 and the no-runtime decision |
| **AS1b** | `.check_async` on `Property` and `Chain`, `Tried`'s per-poll scope over every try-scoped thread-local, the stuck deadline, the `CheckResult` diagnostic naming `check_async`; tokio tests as `proptastic`'s dev-dependency | M | AS1a |
| **AS1c** | The CLI end to end on a fixture crate of async tests: `run`, `run --only`, `explain`, `example`, the rerun line, nextest | S, most likely no CLI code | AS1b |
| **AS2** | `.step_async`, `play` awaiting, `#[step_builder]` taking `async fn`, `check_async` for steps, `.check()` refusing async steps | M | AS1b |
| **AS3** | The executor, `.tasks(n)` and `task([…])`, played alone or within, threads' explorer, interleaving, linearizer and `noorder` reused, stuck and diverged | L | AS2 |
| **AS4** | `examples/async`, its own workspace: an actix-web handler property, an actix actor as a stateful model, a tokio channel and mutex race; CI's job to build and run it, cargo-deny on its lock; the docs' guide | M | AS2 for the first two, AS3 for the race |

AS1a is the critical path: everything waits on it, and it touches the most lines, each of which
mutastic's gate mutates. AS1c and AS2 can run side by side after AS1b, and AS4's actix examples
can start once AS2 lands.

## What the prototypes didn't prove

- **The library's run, converted.** The engine is a cut of it; that the real run converts
  mechanically, and that `now` drives it with every test unchanged, is argued from the code's
  shape, not done. `fuzz`'s search, `explain`'s redraws and following a model weren't run async.
  The model's process is read by blocking IO, which on a current-thread runtime stalls the
  runtime's other tasks while it answers.
- **Every thread-local.** The per-poll swap is shown for the panic hook and `classify`; `target`,
  `require`, the handles pool and `record` are the same pattern, not run.
- **`.tasks(n)` as steps.** The executor was driven by hand-built tasks, not by shared steps, and
  without the linearizer.
- **A real project.** The examples are small, written for the spike. AS4's examples and the
  release train's corpus should hold a Tokio service and an actix-web app of real size.
- **macOS and Windows**, and the tests on 1.85.

## What threatens 1.1.0's timeline

- **AS1a's size.** The engine's conversion touches nearly every path of a run, so its review and
  its mutants on changed lines are the plan's biggest cost. Everything else waits on it.
- **actix against the MSRV.** actix's fixed releases need 1.89, so its examples can't be in the
  main workspace without holding its lock to eight advisories; they need their own workspace, CI
  job and cargo-deny run (AS4).
- **What AS3 can't search.** Races that need true parallelism, or tasks the code spawns itself,
  aren't found without `cfg(proptastic)` wrappers of `tokio::sync` and `spawn`. If 1.1.0 must find
  those too, that's another L slice; this plan says what the executor doesn't search instead.
- **The contract.** R33 to R38 and the two decisions merge in proptastic/proptastic first; AS1b
  can't move the pin until they have.
