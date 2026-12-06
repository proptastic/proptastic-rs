- **A Rust stateful test follows a TLA+ spec.** `for_all(steps).follows(spec("Reserve",
  variables, within))` in place of `.check()` reads the state graph TLC dumped,
  `models/tla/Reserve.dot`, and after every step checks the step taken reaches a state the spec's
  step for it reaches: `does not follow spec Reserve 1 (TLA+)`, then the step, what the spec
  allowed, what the code did and what differs, and which of the config's invariants the state
  keeps, as TLC says when `PROPTASTIC_TLC` is set. The state's variables are written through serde
  and compared by the spec's own values, a set with an array of its members once each. A state
  outside the constants TLC checked left the model, counted and not checked; every action must
  come up, or `.unreachable(action, reason)` says why. `proptastic::models::build()` writes each
  spec's graph beside it, adding the `last` history variable a graph needs, and builds the Lean
  models, before the tests; `proptastic::models::check()` fails while a graph there isn't the one
  TLC dumps. TLC runs on the `java` of `JAVA_HOME`, else the `PATH`.
