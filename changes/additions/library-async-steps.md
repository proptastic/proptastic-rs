- **A Rust stateful test's steps can await.** `.step_async(name, arguments, async |state, …| …)`
  beside `.step`, and an `async fn` in a `#[step_builder]` trait, are steps the run awaits, one
  after another, on the runtime that awaits `for_all(steps).check_async().await`. Neither the state
  nor a step's future need be `Send`. They shrink, pin and replay as a step that returns does, a
  step builder's typed pins among them, and mix with such steps in one run, drawn from handles or
  the state as the run goes. `.check()` on steps with an async step doesn't compile, and its error
  says to use `.check_async().await`. A step still waiting after 10 seconds fails as stuck.
