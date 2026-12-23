- **A step that takes a map can follow a TLA+ spec.** A `HashMap` or a `BTreeMap` given to a step
  never matched the function or the record in the spec's `last`, so the spec allowed no such step.
  It now matches by its keys' text and each key's value, and an empty map matches `<<>>`, which is
  how TLC prints an empty function.
