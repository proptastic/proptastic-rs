- **A property that fails with no counterexample is recorded as a failure.** One that failed a
  health check, gave up, or never reached a case it had to check wrote no result, so `proptastic
  run` said the build had failed and exited 3. The library now writes an event for it,
  `property-inconclusive`, with why and the whole message. `run`, `explain`, `example` and the
  reports show it as a failed property, and `run` exits 1. A library from before this still has the
  old message.
