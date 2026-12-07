- **A named lock can guard a value: `lock_of("balance", 100)`.** It returns a
  `proptastic::sync::Mutex<T>` holding the value, which steps on threads see taken and let go as
  they see `lock(name)`'s, and a failure names it by its name, `waits for "balance"`, not by where
  it was made. Off a schedule it's a plain lock, and it's poisoned as std's is. `lock(name)` is now
  `lock_of(name, ())`, and works as it did (decision 129, R32).
