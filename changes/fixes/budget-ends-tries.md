- **`PROPTASTIC_BUDGET` ends a property's tries.** The budget was written to the manifest but only
  the coverage-guided search stopped on it, so a test run with `PROPTASTIC_BUDGET=600ms` was still
  trying at 20 seconds, and `fuzz` in host rounds overran each round. The tries now stop once it's
  spent, as Java's do: the pass prints `proptastic: <test> passed 40 of 1,000 tries before its
  budget of 600ms ran out` on stderr, its event's `budget` says it, and its `how sure:` counts the
  tries it made.
