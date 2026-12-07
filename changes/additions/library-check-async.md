- **A Rust property's check can await.** `.check_async(async |x| …)` returns a future the test's
  own runtime awaits, inside `#[tokio::test]` of either flavour or any other runtime's test
  attribute, and panics with the same report as `.check` when it fails: the same counterexample
  from the same seed, the same pin and rerun line. The check may borrow what it captures across
  its `.await`s. proptastic depends on no runtime. `classify`, `require` and `target` count for
  the try being polled, so a task the check spawns isn't counted. A try still waiting after 10
  seconds of the wall clock is dropped and fails as stuck, which a paused clock can't hide. A
  stateful test is awaited with `for_all(steps).check_async().await`. An async check given to
  `.check` doesn't compile, and its error says to use `.check_async`.
