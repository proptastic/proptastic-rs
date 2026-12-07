- **`.tasks(n).check()` inside a `#[tokio::test]` no longer reports a deadlock that isn't one.**
  Inside a runtime, tokio defers the wake of a `yield_now` or of a task whose budget ran out until
  the test's own task waits, which `.check()` never does, so the executor saw a task waiting with
  no wake, and on a multi-thread runtime a task waking itself with no end. A task left waiting is
  now polled once more: one that goes on had its wake deferred, and the check is refused, as is one
  that wakes itself 10,000 times in a row, both saying to run it there with `.check_async().await`.
  A deadlock it can't tell from a deferred wake says that it may be one. proptastic still depends
  on no runtime.
