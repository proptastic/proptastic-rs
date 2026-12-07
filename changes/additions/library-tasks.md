- **A Rust stateful test races its steps on tasks.** `for_all(steps).tasks(2)`, the async
  counterpart of `.threads(2)`, takes `shared_steps(…)` with `.step_async(name, arguments, async
  |state: &S, …| …)` beside `.step`, and plays each try's steps on every schedule with up to 2
  preemptions, fewest first, by proptastic's own executor: it polls one task at a time and
  switches wherever a task waits and between two of its steps, so `tokio::sync`'s locks, channels
  and `Notify` work unchanged, and the state needs neither `Send` nor `Sync`. It finds a lost
  update on a `tokio::sync::Mutex` across an `.await` that tokio's own order never shows, a
  `notify_waiters` wakeup lost, two locks taken in opposite orders, and a channel's messages in
  either order. `.check()` plays the tasks alone, so a deadlock is found at once and names each
  task left waiting; `.check_async().await` plays them within the test's runtime, so a step may
  await its timers, and a play still waiting after 10 seconds fails as stuck. A schedule that
  can't be replayed, as a task waited on something outside the tasks, says so. A failure shows a
  column for each task and pins it as `.example([proptastic::task([…]), proptastic::task([…])])`.
  A task the code under test starts with `tokio::spawn` isn't scheduled yet. `.threads(n)` refuses
  steps with an async one.
