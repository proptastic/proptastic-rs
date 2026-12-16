- **A property whose Lean model isn't built is skipped, not failed, off CI.** Where Lean isn't
  installed or `lake build` hasn't run, a property following `lean(…)` makes no tries and writes
  no event, so `run` lists it among those that didn't run. libtest can't skip a test once it has
  started, so the test passes, and one line naming the model, its program and `lake build` goes
  to the process's stderr, past libtest's capture, where `cargo test` shows it beside the test's
  `ok`. Under `CI` it fails as before, so a pipeline can't go green with a model unchecked;
  `PROPTASTIC_MODEL_UNAVAILABLE_SKIP=on` or `off` chooses either way. A model that starts and
  then goes wrong, and a `command(…)` model that can't start, still fail.
