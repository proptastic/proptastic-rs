- **A failure no pin or seed can bring back prints a replay token.** Where the input has no source
  form, or came from a saved counterexample, the corpus or a coverage-guided search, a `replay:` line
  holds the input itself: `PROPTASTIC_REPLAY=pt1_50f2b393_1_0_1_z3 cargo test … -- --exact …`, or
  `proptastic run --only='…' --replay=pt1_…`, in every edition. It runs that one input, on any
  machine, and is refused if it's from another test or the test's domains have changed. Every
  `property-failed` event for an input has it, as `token`, and `PROPTASTIC_TOKENS=on`, or
  `proptastic run --tokens`, prints it on every one (decision 226).
