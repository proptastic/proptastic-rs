- **Steps on tasks see inside the code's own `tokio::sync` and `spawn`.** The `tokio` feature adds
  `proptastic::tokio`, which the code under test takes in place of tokio's under `cfg(proptastic)`,
  as it takes `proptastic::sync` for std's: `sync::Mutex`, `RwLock`, `Notify`, `Semaphore`, `mpsc`,
  `oneshot` and `watch` are tokio's inside, and inside a task `.tasks(n)` plays, each operation
  that awaits is a point first, `paused before it locks at counter.rs:12`, so a race between two
  uncontended `lock().await`s is found. `spawn` there makes the future one of the executor's
  tasks, played beside the steps' on every schedule, a column of its own, `spawned 1`, named in a
  deadlock, and cut off when the steps' tasks are done; a step taken alone plays the tasks it
  spawns beside it. Anywhere else each is tokio's, at the cost of one look at a thread-local. The
  feature is never a default one, takes tokio's `sync` and `rt`, and starts no runtime.
