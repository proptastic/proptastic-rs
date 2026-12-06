- **`proptastic::sync` lets steps on threads switch inside the code under test.** Its `Mutex`,
  `RwLock`, `Condvar`, `Once` and atomics read and behave as std's, at std's cost, and the code
  takes them in place of std's by a cfg, as with loom: `#[cfg(proptastic)] use
  proptastic::sync::Mutex;`, built with `RUSTFLAGS="--cfg proptastic"`, and
  `unexpected_cfgs = { level = "warn", check-cfg = ["cfg(proptastic)"] }` under `[lints.rust]`.
  On a schedule each is a point: an atomic's operation is named by its place, `paused before it
  stores at counter.rs:12`, and a lock by where it was made, `waits for Mutex made at bank.rs:9`;
  an `RwLock`'s read lock is held by many threads at once, a `Condvar`'s wait lets its lock go
  until a notify, a timed wait's time runs out when no thread could go on, and a thread waiting
  for a notify no thread will give is a deadlock. A lock a step panics holding is poisoned, as
  std's is, and the interleaving says which: `poisons Mutex made at purse.rs:14`.
