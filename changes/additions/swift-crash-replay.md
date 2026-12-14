- **`run` replays a Swift property that crashed its test.** A trap, an index out of range or a
  force unwrap of `nil`, ends a Swift test's process, so its property can't report the crash
  there. When a property's running file says its try crashed, `run` runs that test once more,
  with the same settings, and the library replays the crashing try in child processes, shrinks
  it there and reports it as any failure.
